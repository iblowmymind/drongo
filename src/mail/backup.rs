//! Mail Service backups (SDS 14 `MSBackupImpl`): where and when they are
//! made, how the last ones went, and the backup itself, one file that
//! holds the whole database and every message.  `xns::mail::backup` puts
//! the file on a File Service and gets it back.

use super::{Result, Store};
use crate::prefix::Error;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS backup (
    k TEXT PRIMARY KEY,
    v TEXT NOT NULL
);
";

/// The messages' body parts, as a backup carries them beside the
/// database's own tables.
const CONTENT: &str = "CREATE TABLE content (message INTEGER NOT NULL, part INTEGER NOT NULL, bytes BLOB NOT NULL, PRIMARY KEY (message, part));";

/// How long after an automatic backup failed for want of the File Service
/// it is tried once more.
const RETRY: i64 = 20 * 60;

/// Where and when backups go.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parameters {
    pub file_service: String,
    pub drawer: String,
    pub automatic: Option<Automatic>,
}

/// Automatic backups: every `days` days at `hour` (0..24, local time).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Automatic {
    pub days: u8,
    pub hour: u8,
}

impl Automatic {
    /// The next one after `now` (`CalculateNextHour`): the next time it is
    /// `hour`, and `days` - 1 days on.
    fn next(self, now: i64, offset: i64) -> i64 {
        let local = now + offset;
        let today = local - local.rem_euclid(86_400) + i64::from(self.hour) * 3600;
        let first = if today > local { today } else { today + 86_400 };
        first + i64::from(self.days.max(1) - 1) * 86_400 - offset
    }
}

/// Why a backup is made now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Someone asked for it.
    Forced,
    /// Its hour has come.
    Automatic,
}

/// When the next automatic backup is.
#[derive(Clone, Copy, Debug, Default)]
enum Next {
    /// Not worked out since the service started or the parameters changed.
    #[default]
    Unset,
    At(i64),
    /// The second try of one that failed.
    Again(i64),
}

/// The backups' state while the server runs.
#[derive(Default)]
pub struct Runtime {
    next: Mutex<Next>,
    /// Held while a backup or a restore runs: one at a time.
    running: Mutex<()>,
    /// When the backup now under way was started.
    started: Mutex<Option<i64>>,
}

impl Runtime {
    fn next(&self) -> MutexGuard<'_, Next> {
        self.next.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Work out the next automatic backup afresh.
    pub fn reset(&self) {
        *self.next() = Next::Unset;
    }

    /// Note when a backup starts, or that it has ended.
    pub fn set_started(&self, at: Option<i64>) {
        *self.started.lock().unwrap_or_else(PoisonError::into_inner) = at;
    }

    /// Take the turn to back up or restore; None while another does.
    pub fn begin(&self) -> Option<MutexGuard<'_, ()>> {
        match self.running.try_lock() {
            Ok(g) => Some(g),
            Err(std::sync::TryLockError::Poisoned(p)) => Some(p.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        }
    }
}

/// How the last backups went (Unix seconds).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub last_success: Option<i64>,
    pub last_attempt: Option<i64>,
    pub failure: Option<String>,
    /// When the one under way was started.
    pub started: Option<i64>,
}

impl Store {
    fn get(&self, k: &str) -> Option<String> {
        self.db().lock().query_row("SELECT v FROM backup WHERE k = ?1", [k], |r| r.get(0)).optional().ok().flatten()
    }

    fn put(&self, k: &str, v: Option<&str>) -> Result<()> {
        let c = self.db().lock();
        match v {
            Some(v) => c.execute("INSERT INTO backup (k, v) VALUES (?1, ?2) ON CONFLICT(k) DO UPDATE SET v = ?2", params![k, v])?,
            None => c.execute("DELETE FROM backup WHERE k = ?1", [k])?,
        };
        Ok(())
    }

    pub fn backup_parameters(&self) -> Option<Parameters> {
        let file_service = self.get("file_service")?;
        let drawer = self.get("drawer")?;
        let automatic = self.get("automatic").and_then(|a| {
            let (d, h) = a.split_once(' ')?;
            Some(Automatic { days: d.parse().ok()?, hour: h.parse().ok()? })
        });
        Some(Parameters { file_service, drawer, automatic })
    }

    pub fn set_backup_parameters(&self, p: &Parameters) -> Result<()> {
        self.put("file_service", Some(&p.file_service))?;
        self.put("drawer", Some(&p.drawer))?;
        self.put("automatic", p.automatic.map(|a| format!("{} {}", a.days, a.hour)).as_deref())?;
        self.backup.reset();
        Ok(())
    }

    pub fn backup_status(&self) -> Status {
        let t = |k| self.get(k).and_then(|v| v.parse().ok());
        Status { last_success: t("last_success"), last_attempt: t("last_attempt"), failure: self.get("failure"), started: *self.backup.started.lock().unwrap_or_else(PoisonError::into_inner) }
    }

    /// Whether a backup is to be made at `now`, `offset` seconds behind
    /// local time.
    pub fn backup_due(&self, now: i64, offset: i64) -> Option<Why> {
        if self.asked.backup.swap(false, std::sync::atomic::Ordering::AcqRel) {
            return Some(Why::Forced);
        }
        let automatic = self.backup_parameters()?.automatic?;
        let mut next = self.backup.next();
        match *next {
            Next::Unset => {
                *next = Next::At(automatic.next(now, offset));
                None
            }
            Next::At(t) | Next::Again(t) => (now >= t).then_some(Why::Automatic),
        }
    }

    /// A backup has ended: note how it went, and when the next is
    /// (`BackupProcess`).  An automatic one that failed for something that
    /// passes, such as a File Service that is down, is tried once more.
    pub fn backed_up(&self, why: Why, failure: Option<(&str, bool)>, now: i64, offset: i64) -> Result<()> {
        let mut next = self.backup.next();
        *next = match (why, failure, *next) {
            (Why::Automatic, Some((_, true)), Next::Unset | Next::At(_)) => Next::Again(now + RETRY),
            _ => self.backup_parameters().and_then(|p| p.automatic).map_or(Next::Unset, |a| Next::At(a.next(now, offset))),
        };
        drop(next);
        self.put("last_attempt", Some(&now.to_string()))?;
        self.put("failure", failure.map(|f| f.0))?;
        match failure {
            None => self.put("last_success", Some(&now.to_string())),
            Some(_) => Ok(()),
        }
    }

    /// Write the backup, the file `to`: the database, and the messages.
    pub fn write_backup(&self, to: &Path) -> Result<()> {
        let _ = std::fs::remove_file(to);
        self.db().lock().execute("VACUUM INTO ?1", [to.to_string_lossy()])?;
        let mut c = Connection::open(to)?;
        let t = c.transaction()?;
        t.execute_batch(CONTENT)?;
        {
            let ids: Vec<i64> = t.prepare("SELECT id FROM messages")?.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
            let mut put = t.prepare("INSERT INTO content (message, part, bytes) VALUES (?1, ?2, ?3)")?;
            for id in ids {
                let mut part = 0;
                loop {
                    match std::fs::read(self.part_file(id, part)) {
                        Ok(b) => put.execute(params![id, part as i64, b])?,
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
                        Err(e) => return Err(Error::Io(e)),
                    };
                    part += 1;
                }
            }
        }
        t.commit()?;
        Ok(())
    }

    /// Put back everything the backup `from` holds: mailboxes, messages,
    /// the queues and the gateway, and where backups go if that is not set
    /// here.  How the last ones went stays as it is.
    pub fn restore_from(&self, from: &Path) -> Result<()> {
        let damaged = |e: rusqlite::Error| match Error::from(e) {
            e if e.is_full() => e,
            _ => Error::Io(std::io::Error::other("Backup database is damaged or in wrong format.")),
        };
        let b = Connection::open_with_flags(from, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(damaged)?;
        b.query_row("SELECT COUNT(*) FROM content", [], |r| r.get::<_, i64>(0)).map_err(damaged)?;
        {
            let c = self.db().lock();
            c.execute("ATTACH DATABASE ?1 AS b", [from.to_string_lossy()]).map_err(damaged)?;
            let r = copy_tables(&c);
            if r.is_err() {
                let _ = c.execute_batch("ROLLBACK;");
            }
            c.execute("DETACH DATABASE b", [])?;
            r.map_err(damaged)?;
        }
        self.remove_parts()?;
        let mut q = b.prepare("SELECT message, part, bytes FROM content")?;
        let mut rows = q.query([])?;
        while let Some(r) = rows.next()? {
            let (id, part, bytes): (i64, i64, Vec<u8>) = (r.get(0)?, r.get(1)?, r.get(2)?);
            let file = self.part_file(id, usize::try_from(part).unwrap_or_default());
            if let Some(d) = file.parent() {
                std::fs::create_dir_all(d)?;
            }
            crate::fs::write_atomic(&file, &bytes)?;
        }
        Ok(())
    }

    /// Delete all the service keeps, for Expunge Service: mailboxes, queued
    /// mail, the gateway's setting and the backup parameters
    /// (`MSScavengeImpl` entry 5 deletes the whole database).
    pub fn erase(&self) -> Result<()> {
        {
            let c = self.db().lock();
            if let Err(e) = begin_empty(&c).and_then(|_| c.execute_batch("DELETE FROM main.backup; COMMIT;")) {
                let _ = c.execute_batch("ROLLBACK;");
                return Err(e.into());
            }
        }
        self.backup.reset();
        self.remove_parts()
    }

    fn remove_parts(&self) -> Result<()> {
        let msg = self.root().join("msg");
        std::fs::remove_dir_all(&msg)?;
        std::fs::create_dir_all(&msg)?;
        Ok(())
    }
}

/// Begin by emptying every table of the Mail Service's but `backup`: the
/// tables' names.
fn begin_empty(c: &Connection) -> rusqlite::Result<Vec<String>> {
    let tables: Vec<String> = c
        .prepare("SELECT name FROM main.sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name <> 'backup'")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    c.execute_batch("BEGIN; PRAGMA defer_foreign_keys = ON;")?;
    for t in &tables {
        c.execute(&format!("DELETE FROM main.\"{t}\""), [])?;
    }
    Ok(tables)
}

/// Replace the rows of every table of the Mail Service's but `backup` with
/// those of the attached backup `b`.
fn copy_tables(c: &Connection) -> rusqlite::Result<()> {
    let tables = begin_empty(c)?;
    for t in &tables {
        c.execute(&format!("INSERT INTO main.\"{t}\" SELECT * FROM b.\"{t}\""), [])?;
    }
    c.execute_batch(
        "INSERT INTO main.backup SELECT * FROM b.backup WHERE k IN ('file_service', 'drawer', 'automatic') AND NOT EXISTS (SELECT 1 FROM main.backup WHERE k = 'drawer');
         COMMIT;",
    )
}
