//! Database Maintenance: every night the server looks after its own SQLite
//! databases, unseen.
//!
//! In order: what nothing refers to any more is cleaned up, the space of
//! what was deleted goes back to the disk, and a backup of every database
//! is made and checked, after which older ones go.  A server that was not
//! running at the time does it soon after it next starts.
//!
//! Rules:
//! - People see nothing of it: no setting, no page, no line in the log.  Only
//!   what they must know is told, as [`Trouble`], which the Manager shows as
//!   alarms: a damaged database, and backups that keep failing.
//! - A server that a damaged database keeps from starting puts its last good
//!   copy back by itself ([`mend`]), since nobody could ask it to.  While it
//!   runs, it asks first: what changed since the copy is lost.
//! - Clean up only what nobody could miss: rows and files nothing refers to.
//!   What has an owner (mail, files, printed documents, Clearinghouse
//!   entries) stays until its owner deletes it.  `chs/config.db`
//!   is never cleaned: other servers' copies of a domain may still need what
//!   looks spent there.
//! - A new store's database goes in `Server::each_database`; a test finds
//!   one that is left out.
//! - The Clearinghouse, Mail, Librarian and File Services' own backups are
//!   the real Services' and are apart from these.

mod restore;
pub mod sets;

pub use restore::{mend, parse_request, request, requested, restore, waits as restore_waits, Item, Request, Restored};

use crate::prefix::{check, Db, Error, Result};
use crate::server::Server;
use crate::store::now_unix;
use sets::{Database, Kind, Set};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

const SOURCE: &str = "Database Maintenance";
/// When it runs: seconds after midnight, by the host's clock.
const START: i64 = 3 * 3600;
/// The backups kept.
const KEEP: usize = 7;
/// How old the last backup gets before people hear that new ones fail.  A
/// disk that is full for one night is no alarm.
const PATIENCE: i64 = 2 * 86_400 + 3600;

/// How the last maintenance since the server started went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub started: i64,
    pub damaged: Vec<Database>,
    /// The backup made, or why none was.
    pub backup: std::result::Result<Set, String>,
}

/// What people must know about a server's databases.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trouble {
    pub damaged: Vec<Damaged>,
    pub unsaved: Option<Unsaved>,
    /// Those found damaged when the server started and put back, with when
    /// the copy was made; told for as long as the damaged ones are kept.
    pub mended: Vec<(Database, i64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Damaged {
    pub database: Database,
    /// When its last good copy was made.
    pub copy: Option<i64>,
    /// The copy is put back when the server next starts.
    pub waits: bool,
}

/// Backups keep failing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsaved {
    pub why: String,
    /// When the last one was made.
    pub last: Option<i64>,
}

#[derive(Default)]
struct Inner {
    /// Since when it runs, if it does.
    running: Option<i64>,
    last: Option<Report>,
}

/// The state of a server's maintenance.
#[derive(Default)]
pub struct Maintenance {
    inner: Mutex<Inner>,
    /// The server is shutting down.
    stop: AtomicBool,
}

impl Maintenance {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Since when maintenance runs, if it does.
    pub fn running(&self) -> Option<i64> {
        self.lock().running
    }

    pub fn last(&self) -> Option<Report> {
        self.lock().last.clone()
    }

    /// Have it end soon, for good.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Whether maintenance is due at `now`, when it was last done at `last`.
fn due(last: Option<i64>, now: i64) -> bool {
    let day = |t| crate::time::day_from(START, t);
    last.is_none_or(|l| day(now) > day(l))
}

/// A run under way.
struct Run<'a> {
    server: &'a Server,
    damaged: Vec<Database>,
}

impl Run<'_> {
    /// Say in the log what went wrong; that the server is stopping is not.
    fn failed(&self, what: &str, e: &Error) {
        if !self.stopping() {
            self.server.log_failure(SOURCE, &format!("{what}: {e}"));
        }
    }

    fn stopping(&self) -> bool {
        self.server.maintenance.stop.load(Ordering::Relaxed)
    }

    fn clean_up(&self) {
        let s = self.server;
        if let Err(e) = s.fs.forget_gone_files() {
            self.failed("File Service could not be cleaned up", &e);
        }
        // What a restore replaced may still have the messages.
        if sets::list(&s.prefix.root).iter().any(|b| b.kind == Kind::BeforeRestore) {
            return;
        }
        if let Err(e) = s.mail.remove_stray_messages() {
            self.failed("Mail Service could not be cleaned up", &e);
        }
    }

    fn compact(&self) {
        self.server.each_database(&mut |d, db| match db.and_then(|db| db.compact(&self.server.maintenance.stop)) {
            // The backup, next, tells of damage.
            Ok(_) | Err(Error::Damaged(_)) => {}
            Err(e) => self.failed(&format!("{} could not be compacted", d.title), &e),
        });
    }

    fn back_up(&mut self, started: i64) -> Result<Set> {
        let root = &self.server.prefix.root;
        sets::sweep(root)?;
        let set = sets::create(root, started, |dir| self.copy_all(dir))?;
        if let Err(e) = sets::prune(root, KEEP) {
            self.failed("Older backups could not be deleted", &e);
        }
        Ok(set)
    }

    /// Copy every database into `dir`: those copied, and the damaged ones.
    /// Any other failure, such as a full disk, ends the backup.
    fn copy_all(&mut self, dir: &std::path::Path) -> Result<(Vec<Database>, Vec<Database>)> {
        let s = self.server;
        let (mut copied, mut failed) = (Vec::new(), None);
        s.each_database(&mut |d, db| {
            if failed.is_some() {
                return;
            }
            if self.stopping() {
                failed = Some(Error::Io(std::io::Error::other("the server is stopping")));
                return;
            }
            let copy = |db: &Db| {
                check(&s.prefix.path(&d.path))?;
                sets::save(dir, &d.path, |to| db.copy_to(to))
            };
            match db.and_then(copy) {
                Ok(()) => copied.push(d.clone()),
                Err(e @ Error::Damaged(_)) => {
                    self.failed(&d.title, &e);
                    self.damaged.push(d.clone());
                }
                Err(e) => failed = Some(e),
            }
        });
        failed.map_or(Ok((copied, self.damaged.clone())), Err)
    }
}

impl Server {
    /// Every database the server keeps.
    pub fn each_database(&self, f: &mut dyn FnMut(&Database, Result<&Db>)) {
        use crate::catalog::Service;
        let service = |s: Service| s.name();
        let database = |title: &str, file: Option<&std::path::Path>| {
            let parts: Vec<&str> = file.and_then(|f| f.strip_prefix(&self.prefix.root).ok()).into_iter().flatten().filter_map(|p| p.to_str()).collect();
            Database { title: title.to_string(), path: parts.join("/") }
        };
        for (title, db) in [
            ("Server", &self.prefix.config),
            (service(Service::Clearinghouse), self.chs.db()),
            (service(Service::File), self.fs.db()),
            (service(Service::PcFile), self.pcfs.db()),
            (service(Service::Print), self.spool.db()),
            (service(Service::Mail), self.mail.db()),
            (service(Service::ExternalCommunication), self.ecs.db()),
            (service(Service::InternetworkRouting), self.irs.db()),
            (service(Service::ServerMonitor), self.sms.db()),
            ("Event Site Registration", self.esr.db()),
            (service(Service::InteractiveTerminal), self.its.db()),
            (service(Service::RemoteBatch), self.rbs.db()),
            (service(Service::Gateway), self.gws.db()),
            (service(Service::CommunicationsMonitoring), self.cms.db()),
            (service(Service::Librarian), self.librarian.db()),
            (service(Service::Adobe), self.adobe.db()),
            (service(Service::Web), self.web.db()),
        ] {
            f(&database(title, db.path()), Ok(db));
        }
        for d in self.librarian.databases() {
            let db = self.librarian.libjects_db(&d.name);
            let which = database(&format!("Librarian database {}", d.name), Some(&self.librarian.file(&d.name)));
            match db {
                Ok(db) => f(&which, Ok(&db)),
                Err(e) => f(&which, Err(e)),
            }
        }
    }

    /// Clean up, compact and back up the databases, now and on this thread;
    /// none if that is under way already.
    pub fn maintain_databases(&self) -> Option<Report> {
        let started = now_unix();
        {
            let mut m = self.maintenance.lock();
            if m.running.is_some() || self.maintenance.stop.load(Ordering::Relaxed) {
                return None;
            }
            m.running = Some(started);
        }
        let mut run = Run { server: self, damaged: Vec::new() };
        run.clean_up();
        run.compact();
        let backup = run.back_up(started).map_err(|e| {
            run.failed("No backup of the databases was made", &e);
            e.to_string()
        });
        let report = Report { started, damaged: run.damaged, backup };
        let mut m = self.maintenance.lock();
        m.running = None;
        m.last = Some(report.clone());
        Some(report)
    }

    /// Start maintenance in the background when it is due.
    pub(crate) fn keep_databases(self: &Arc<Self>, now: i64) {
        // One that failed is not tried again before the next day, or restart.
        let tried = self.maintenance.last().map(|r| r.started);
        // One that found damage does not count after a restart, so that
        // people hear of it soon, or that it was mended.
        let made = sets::list(&self.prefix.root).into_iter().find(|b| b.kind == Kind::Maintenance && b.made <= now).filter(|b| b.damaged.is_empty()).map(|b| b.made);
        if self.maintenance.running().is_none() && due(tried.max(made), now) {
            let s = self.clone();
            let _ = std::thread::Builder::new().name("database maintenance".into()).spawn(move || s.maintain_databases());
        }
    }

    /// What people must know about the databases.
    pub fn database_trouble(&self, now: i64) -> Trouble {
        let root = &self.prefix.root;
        let all = sets::list(root);
        let wanted = requested(root);
        let last = self.maintenance.last();
        let damaged = last.iter().flat_map(|r| &r.damaged).map(|d| Damaged {
            database: d.clone(),
            copy: sets::last_good(&all, &d.path, now).map(|b| b.made),
            waits: wanted.iter().flat_map(|r| &r.items).any(|i| i.database.path == d.path),
        });
        let saved = all.iter().find(|b| b.kind == Kind::Maintenance).map(|b| b.made);
        let unsaved = last.as_ref().and_then(|r| r.backup.as_ref().err()).filter(|_| saved.is_none_or(|t| now - t > PATIENCE));
        let mut mended: Vec<(Database, i64)> = Vec::new();
        for (b, d) in all.iter().flat_map(|b| b.damaged.iter().map(move |d| (b, d))).filter(|(b, _)| b.kind == Kind::BeforeRestore) {
            if let Some(copy) = sets::last_good(&all, &d.path, b.made).filter(|_| mended.iter().all(|(m, _)| m.path != d.path)) {
                mended.push((d.clone(), copy.made));
            }
        }
        Trouble { damaged: damaged.collect(), unsaved: unsaved.map(|why| Unsaved { why: why.clone(), last: saved }), mended }
    }

    /// Put right what restored databases say of files that are gone.
    pub(crate) fn after_restore(&self) -> Result<()> {
        self.fs.after_restore()?;
        let lost = self.mail.after_restore()?;
        if lost > 0 {
            self.log(SOURCE, &format!("{lost} restored mail messages were left out: they had been deleted since the backup."));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
