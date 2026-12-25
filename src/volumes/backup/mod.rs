//! The File Service's incremental backup, as the Services 11.0 Backup and
//! Restore Guide (610E09060, chapter 5) describes it: a volume has backup
//! parameters (medium, epoch, days in cycle, automatic start and stop
//! times and frequency); each run makes a backup increment holding every
//! file new or changed since it was last backed up, or not backed up for a
//! cycle (a cycle of 0: every file), and none older than the epoch, with
//! a list of all the files there were; the increments log says what each
//! increment holds and where it is; obsolete increments (a cycle older
//! than the latest complete one) can be deleted; files are restored from
//! the increments, newest first.
//!
//! The media are an archive file (.tar.gz) anywhere on the server's
//! computer, where the Services had floppy disks and tapes, and rigid
//! disk: a folder `<volume> Increment <n>` in the backup file drawer of
//! another volume.  Drongo can also back up one file drawer on a schedule
//! of its own.  `store` writes and reads both media; `restore` puts files
//! back.

use super::{Result, Volumes};
use rusqlite::{params, Connection, Row};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

mod restore;
mod store;
pub use restore::{Existing, Found, Restore, Verdict};
pub use store::{contents, manifest, put_file, Listed, Manifest, Place, Sink, DATA};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS backup_jobs (
    volume TEXT NOT NULL COLLATE NOCASE,
    drawer TEXT NOT NULL COLLATE NOCASE,
    archive TEXT,
    vgroup TEXT NOT NULL,
    vdrawer TEXT NOT NULL,
    user TEXT NOT NULL,
    password BLOB NOT NULL,
    epoch INTEGER,
    cycle INTEGER NOT NULL,
    automatic INTEGER NOT NULL,
    start TEXT NOT NULL,
    stop TEXT NOT NULL,
    hours INTEGER NOT NULL,
    set_on INTEGER NOT NULL,
    PRIMARY KEY (volume, drawer)
);
CREATE TABLE IF NOT EXISTS backup_log (
    id INTEGER PRIMARY KEY,
    volume TEXT NOT NULL COLLATE NOCASE,
    drawer TEXT NOT NULL COLLATE NOCASE,
    number INTEGER NOT NULL,
    started INTEGER NOT NULL,
    finished INTEGER,
    complete INTEGER NOT NULL,
    is_full INTEGER NOT NULL,
    cycle INTEGER NOT NULL DEFAULT 7,
    archive TEXT,
    backup_volume TEXT NOT NULL,
    backup_drawer TEXT NOT NULL,
    files INTEGER NOT NULL,
    bytes INTEGER NOT NULL,
    problem TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS backup_dates (
    volume TEXT NOT NULL COLLATE NOCASE,
    drawer TEXT NOT NULL COLLATE NOCASE,
    path TEXT NOT NULL,
    backed_up_on INTEGER NOT NULL,
    PRIMARY KEY (volume, drawer, path)
);
";

/// Where backups go, as the backup parameters say it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Medium {
    /// An archive file: its path, in which `{date}` stands for the day.
    Archive { path: String },
    /// A file drawer on another volume.
    Rigid {
        /// The backup volume group (a Clearinghouse group of volumes), or
        /// a volume's own name.
        group: String,
        drawer: String,
        user: String,
        /// Sealed with the prefix key.
        password: Vec<u8>,
    },
}

impl Medium {
    /// The media's names, as Select Backup Medium lists them.
    pub const NAMES: [&'static str; 2] = ["Archive file", "Rigid disk"];

    pub fn name(&self) -> &'static str {
        match self {
            Medium::Archive { .. } => Medium::NAMES[0],
            Medium::Rigid { .. } => Medium::NAMES[1],
        }
    }
}

/// The backup parameters of a volume, or of one of its file drawers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Params {
    pub medium: Medium,
    /// Files last changed before then are not backed up (Unix seconds).
    pub epoch: Option<i64>,
    /// Days within which every file is backed up again; 0 backs up every
    /// file every time.
    pub cycle: u32,
    pub automatic: bool,
    /// `hh:mm`, local time; empty for none.
    pub start: String,
    pub stop: String,
    /// Hours between automatic backups.
    pub hours: u32,
    /// When they were last set (Unix seconds); setting them notes it.
    pub set_on: i64,
}

/// The most days in a cycle, as the Services allow.
pub const MAX_CYCLE: u32 = 90;

/// What is backed up: a volume, or one of its file drawers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Target {
    pub volume: String,
    /// Empty for the whole volume.
    pub drawer: String,
}

impl Target {
    pub fn volume(name: &str) -> Target {
        Target { volume: name.into(), drawer: String::new() }
    }

    fn holds(&self, drawer: &str) -> bool {
        self.drawer.is_empty() || self.drawer.eq_ignore_ascii_case(drawer)
    }
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.drawer.is_empty() {
            write!(f, "{}", self.volume)
        } else {
            write!(f, "{} on {}", self.drawer, self.volume)
        }
    }
}

/// Where an increment is written, once the medium's particulars are
/// settled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    Archive(PathBuf),
    Drawer { volume: String, drawer: String },
}

impl std::fmt::Display for Destination {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Destination::Archive(p) => write!(f, "{}", p.display()),
            Destination::Drawer { volume, drawer } => write!(f, "{volume} <{drawer}>"),
        }
    }
}

/// One backup increment, as the increments log keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Increment {
    pub id: i64,
    pub target: Target,
    pub number: u32,
    pub started: i64,
    pub finished: Option<i64>,
    pub complete: bool,
    /// Every file, not only those changed.
    pub full: bool,
    /// The days in its cycle: what it leaves out was backed up within them.
    pub cycle: u32,
    pub to: Destination,
    pub files: u64,
    pub bytes: u64,
    /// Why it stopped short; empty if it did not.
    pub problem: String,
}

/// Why a backup stopped short.
#[derive(Debug)]
pub enum Stopped {
    /// Stop Backup, or the stop time.
    Interrupted,
    Failed(String),
}

impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Stopped::Interrupted => write!(f, "stopped"),
            Stopped::Failed(e) => write!(f, "{e}"),
        }
    }
}

impl From<std::io::Error> for Stopped {
    fn from(e: std::io::Error) -> Stopped {
        Stopped::Failed(e.to_string())
    }
}

impl From<crate::prefix::Error> for Stopped {
    fn from(e: crate::prefix::Error) -> Stopped {
        Stopped::Failed(e.to_string())
    }
}

impl From<rusqlite::Error> for Stopped {
    fn from(e: rusqlite::Error) -> Stopped {
        crate::prefix::Error::from(e).into()
    }
}

/// How far a running backup or restore is, and the way to stop it.
#[derive(Debug, Default)]
pub struct Progress {
    pub stop: AtomicBool,
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    /// The files that could not be read, by their paths in the backup;
    /// they are passed over.
    unread: std::sync::Mutex<Vec<String>>,
}

impl Progress {
    pub fn check(&self) -> std::result::Result<(), Stopped> {
        if self.stop.load(Ordering::Relaxed) { Err(Stopped::Interrupted) } else { Ok(()) }
    }

    /// The files passed over so far because they could not be read.
    pub fn unread(&self) -> Vec<String> {
        self.unread.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    pub fn add(&self, bytes: u64) {
        self.files.fetch_add(1, Ordering::Relaxed);
        self.bytes.fetch_add(bytes, Ordering::Relaxed);
    }
}

/// The endings an archive's name may have.
const ENDINGS: [&str; 2] = [".tar.gz", ".tgz"];

/// The file a backup starting at `now` (Unix seconds) writes for the
/// archive path `pattern`: `{date}` is the day, and a file already there
/// is kept, the new one numbered -2, -3 and so on.  Err says what is wrong
/// with the path.
pub fn archive_file(pattern: &str, now: i64) -> std::result::Result<PathBuf, String> {
    let day = crate::time::DateTime::from_unix(now + crate::time::host_utc_offset());
    let path = pattern.trim().replace("{date}", &format!("{:04}-{:02}-{:02}", day.year, day.month, day.day));
    let p = Path::new(&path);
    if !p.is_absolute() {
        return Err("Type the whole path of the archive file, from the top folder.".into());
    }
    let Some((stem, end)) = ENDINGS.iter().find_map(|e| Some((path.strip_suffix(e)?, e))).filter(|(s, _)| !s.ends_with(['/', '\\'])) else {
        return Err("The archive file's name must end in .tar.gz.".into());
    };
    if let Some(dir) = p.parent().filter(|d| !d.is_dir()) {
        return Err(format!("There is no folder {} on the server.", dir.display()));
    }
    if !p.exists() {
        return Ok(p.to_path_buf());
    }
    (2..10_000).map(|n| PathBuf::from(format!("{stem}-{n}{end}"))).find(|p| !p.exists()).ok_or_else(|| "There are too many archives of that name.".into())
}

fn increment_dir_name(volume: &str, number: u32) -> String {
    format!("{} Increment {number}", crate::xns::filing::tree::host_name(volume.split(':').next().unwrap_or(volume).as_bytes()))
}

fn increment(r: &Row) -> rusqlite::Result<Increment> {
    Ok(Increment {
        id: r.get(0)?,
        target: Target { volume: r.get(1)?, drawer: r.get(2)? },
        number: r.get(3)?,
        started: r.get(4)?,
        finished: r.get(5)?,
        complete: r.get(6)?,
        full: r.get(7)?,
        to: match r.get::<_, Option<String>>(8)? {
            Some(p) => Destination::Archive(p.into()),
            None => Destination::Drawer { volume: r.get(9)?, drawer: r.get(10)? },
        },
        files: r.get::<_, i64>(11)? as u64,
        bytes: r.get::<_, i64>(12)? as u64,
        problem: r.get(13)?,
        cycle: r.get(14)?,
    })
}

const JOB: &str = "volume, drawer, archive, vgroup, vdrawer, user, password, epoch, cycle, automatic, start, stop, hours, set_on";

fn job(r: &Row) -> rusqlite::Result<(Target, Params)> {
    let medium = match r.get::<_, Option<String>>(2)? {
        Some(path) => Medium::Archive { path },
        None => Medium::Rigid { group: r.get(3)?, drawer: r.get(4)?, user: r.get(5)?, password: r.get(6)? },
    };
    let p = Params { medium, epoch: r.get(7)?, cycle: r.get(8)?, automatic: r.get(9)?, start: r.get(10)?, stop: r.get(11)?, hours: r.get(12)?, set_on: r.get(13)? };
    Ok((Target { volume: r.get(0)?, drawer: r.get(1)? }, p))
}

impl Volumes {
    /// Every volume's and file drawer's backup parameters.
    pub fn backup_jobs(&self) -> Result<Vec<(Target, Params)>> {
        let c = self.db.lock();
        let mut q = c.prepare(&format!("SELECT {JOB} FROM backup_jobs ORDER BY volume, drawer"))?;
        let v = q.query_map([], job)?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    pub fn backup_params(&self, t: &Target) -> Option<Params> {
        self.backup_jobs().unwrap_or_default().into_iter().find(|(x, _)| x.volume.eq_ignore_ascii_case(&t.volume) && x.drawer.eq_ignore_ascii_case(&t.drawer)).map(|(_, p)| p)
    }

    pub fn set_backup_params(&self, t: &Target, p: &Params) -> Result<()> {
        let none = Medium::Rigid { group: String::new(), drawer: String::new(), user: String::new(), password: Vec::new() };
        let (archive, rigid) = match &p.medium {
            Medium::Archive { path } => (Some(path), &none),
            Medium::Rigid { .. } => (None, &p.medium),
        };
        let Medium::Rigid { group, drawer, user, password } = rigid else { return Ok(()) };
        self.db.lock().execute(
            &format!("INSERT OR REPLACE INTO backup_jobs ({JOB}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"),
            params![t.volume, t.drawer, archive, group, drawer, user, password, p.epoch, p.cycle, p.automatic, p.start, p.stop, p.hours, crate::store::now_unix()],
        )?;
        Ok(())
    }

    /// Forget a volume's or drawer's backup parameters; false if it has
    /// none.
    pub fn delete_backup_params(&self, t: &Target) -> Result<bool> {
        Ok(self.db.lock().execute("DELETE FROM backup_jobs WHERE volume = ?1 AND drawer = ?2", params![t.volume, t.drawer])? > 0)
    }

    /// The increments log of a volume and its drawers (every volume's if
    /// empty), oldest first.
    pub fn increments(&self, volume: &str) -> Vec<Increment> {
        let read = || -> Result<Vec<Increment>> {
            let c = self.db.lock();
            let mut q = c.prepare(
                "SELECT id, volume, drawer, number, started, finished, complete, is_full, archive, backup_volume, backup_drawer, files, bytes, problem, cycle FROM backup_log WHERE ?1 = '' OR volume = ?1 ORDER BY started, id",
            )?;
            let v = q.query_map([volume], increment)?.collect::<rusqlite::Result<_>>()?;
            Ok(v)
        };
        read().unwrap_or_default()
    }

    /// Where an increment's files are.
    pub fn increment_place(&self, i: &Increment) -> Place {
        match &i.to {
            Destination::Archive(p) => Place::Archive(p.clone()),
            Destination::Drawer { volume, drawer } => Place::Folder(self.drawer_dir(volume, drawer).join(increment_dir_name(&i.target.volume, i.number))),
        }
    }

    /// The rigid disk increments of `volume` in a backup file drawer, for
    /// a volume whose increments log is lost; oldest first.
    pub fn increments_in(&self, volume: &str, backup_volume: &str, drawer: &str) -> Vec<(i64, Place)> {
        let name = increment_dir_name(volume, 0);
        let stem = name.trim_end_matches('0');
        let mut v: Vec<(i64, Place)> = std::fs::read_dir(self.drawer_dir(backup_volume, drawer))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().strip_prefix(stem).is_some_and(|n| n.parse::<u32>().is_ok()))
            .filter_map(|e| {
                let place = Place::Folder(e.path());
                let m = manifest(&place).ok()?;
                let made = || Some(e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64);
                Some((m.map(|m| m.started).or_else(made)?, place))
            })
            .collect();
        v.sort_by_key(|(t, _)| *t);
        v
    }

    /// Run one backup increment of `target`: every file changed since its
    /// last backup or not backed up for `cycle` days (every file, for a
    /// cycle of 0), and none last changed before `epoch`.  If an increment the
    /// others build on is gone, this one holds every file.  The
    /// increment's log entry, and why it stopped short if it did; a rigid
    /// disk increment keeps the files it got to, an archive cut short is
    /// not kept.
    pub fn back_up(&self, target: &Target, to: &Destination, epoch: Option<i64>, cycle: u32, progress: &Progress) -> (Increment, std::result::Result<(), Stopped>) {
        let started = crate::store::now_unix();
        let log = self.increments(&target.volume);
        let number = log.iter().map(|i| i.number).max().unwrap_or(0) + 1;
        let gone: Vec<&Increment> = log.iter().filter(|i| i.complete && i.target == *target && !self.increment_place(i).path().exists()).collect();
        let full = cycle == 0 || !gone.is_empty() || !log.iter().any(|i| i.complete && i.target == *target);
        let mut inc = Increment { id: 0, target: target.clone(), number, started, finished: None, complete: false, full, cycle, to: to.clone(), files: 0, bytes: 0, problem: String::new() };
        let r = self.write_increment(&mut inc, epoch, progress);
        if r.is_ok() {
            for i in gone {
                let _ = self.db.lock().execute("DELETE FROM backup_log WHERE id = ?1", [i.id]);
            }
        }
        let finished = crate::store::now_unix();
        inc.finished = Some(finished);
        inc.complete = r.is_ok();
        inc.problem = r.as_ref().err().map(ToString::to_string).unwrap_or_default();
        let _ = self.db.lock().execute(
            "UPDATE backup_log SET finished = ?2, complete = ?3, files = ?4, bytes = ?5, problem = ?6 WHERE id = ?1",
            params![inc.id, finished, inc.complete, inc.files as i64, inc.bytes as i64, inc.problem],
        );
        (inc, r)
    }

    fn write_increment(&self, inc: &mut Increment, epoch: Option<i64>, progress: &Progress) -> std::result::Result<(), Stopped> {
        let (archive, volume, drawer) = match &inc.to {
            Destination::Archive(p) => (Some(p.to_string_lossy().into_owned()), "", ""),
            Destination::Drawer { volume, drawer } => (None, volume.as_str(), drawer.as_str()),
        };
        {
            let c = self.db.lock();
            c.execute(
                "INSERT INTO backup_log (volume, drawer, number, started, complete, is_full, archive, backup_volume, backup_drawer, files, bytes, problem, cycle) VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6, ?7, ?8, 0, 0, '', ?9)",
                params![inc.target.volume, inc.target.drawer, inc.number, inc.started, inc.full, archive, volume, drawer, inc.cycle],
            )?;
            inc.id = c.last_insert_rowid();
        }
        let dates = self.backed_up_on(&inc.target)?;
        let (full, started, cycle) = (inc.full, inc.started, inc.cycle);
        // Services 11.0 BackupEnumerate2Impl, entry 15; a file backed up in
        // the very second of its change goes again, and one dated later
        // than now is not left out.
        let due = |path: &str, modified: i64| -> bool {
            if epoch.is_some_and(|e| modified < e) {
                return false;
            }
            full || dates.get(path).is_none_or(|&b| modified >= b || started - b > i64::from(cycle) * 86_400)
        };
        let drawers: Vec<_> = self.drawers(&inc.target.volume)?.into_iter().filter(|d| inc.target.holds(&d.name)).collect();
        let mut items = Vec::new();
        for d in &drawers {
            let dir = self.drawer_dir(&inc.target.volume, &d.name);
            // A drawer whose folder has gone would look like an empty one.
            store::collect(&dir, &crate::xns::filing::tree::host_name(d.name.as_bytes()), &mut items).map_err(|e| Stopped::Failed(format!("file drawer {}: {e}", d.name)))?;
        }
        let all: Vec<String> = items.iter().map(|i| i.path.clone()).collect();
        items.retain(|i| i.is_dir || due(&i.path, i.modified));
        let files = items.iter().filter(|i| !i.is_dir).count() as u64;
        let m = Manifest { volume: inc.target.volume.clone(), container: inc.target.drawer.clone(), started, full, files, drawers };
        let mut sink = store::Sink::create(&self.increment_place(inc))?;
        sink.manifest(&m)?;
        sink.index(&all, started)?;
        let mut held = Vec::new();
        let r = write_items(&mut sink, &items, progress, &mut held);
        let keep = match (&r, &inc.to) {
            (Ok(()), _) => sink.finish().map(|()| true)?,
            (Err(_), Destination::Archive(_)) => false,
            (Err(_), Destination::Drawer { .. }) => true,
        };
        if keep {
            inc.files = held.len() as u64;
            inc.bytes = held.iter().map(|(_, n)| n).sum();
            let mut c = self.db.lock();
            let t = c.transaction()?;
            for (path, _) in held {
                t.execute("INSERT OR REPLACE INTO backup_dates (volume, drawer, path, backed_up_on) VALUES (?1, ?2, ?3, ?4)", params![inc.target.volume, inc.target.drawer, path, started])?;
            }
            t.commit()?;
        }
        r
    }

    /// Forget when files that are gone were last backed up: how many.  A
    /// file made anew at the same place is then backed up whatever its date.
    /// A drawer whose folder is not there, as on a disk that is not mounted,
    /// is left alone.
    pub fn forget_gone_files(&self) -> Result<u64> {
        let kept: Vec<(String, String, String)> = {
            let c = self.db.lock();
            let mut q = c.prepare("SELECT volume, drawer, path FROM backup_dates")?;
            let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
            v
        };
        let mut folders: std::collections::HashMap<(String, String), PathBuf> = std::collections::HashMap::new();
        for v in self.volumes()? {
            for d in self.drawers(&v.name)? {
                let host = crate::xns::filing::tree::host_name(d.name.as_bytes());
                folders.insert((v.name.to_lowercase(), host), self.drawer_dir(&v.name, &d.name));
            }
        }
        let missing = |p: &Path| std::fs::metadata(p).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
        let gone: Vec<_> = kept
            .into_iter()
            .filter(|(volume, _, path)| {
                let (host, rest) = path.split_once('/').unwrap_or((path, ""));
                folders.get(&(volume.to_lowercase(), host.to_string())).is_none_or(|dir| dir.is_dir() && missing(&dir.join(rest)))
            })
            .collect();
        for some in gone.chunks(500) {
            let mut c = self.db.lock();
            let t = c.transaction()?;
            for (volume, drawer, path) in some {
                t.execute("DELETE FROM backup_dates WHERE volume = ?1 AND drawer = ?2 AND path = ?3", params![volume, drawer, path])?;
            }
            t.commit()?;
        }
        Ok(gone.len() as u64)
    }

    fn backed_up_on(&self, t: &Target) -> Result<std::collections::HashMap<String, i64>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT path, backed_up_on FROM backup_dates WHERE volume = ?1 AND drawer = ?2")?;
        let v = q.query_map([&t.volume, &t.drawer], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// Copy Container: write a file drawer, or a folder or file in one
    /// (`Drawer/Folder/File`), to an archive, whenever its files were last
    /// changed or backed up.  It leaves the incremental backup as it is.
    /// The files copied; none if there is no such container.
    pub fn copy_container(&self, volume: &str, container: &str, to: &Path, progress: &Progress) -> std::result::Result<Option<u64>, Stopped> {
        let want = restore::wanted(container);
        let Some(first) = want.first() else { return Ok(None) };
        let Some(d) = self.drawers(volume)?.into_iter().find(|d| crate::xns::filing::tree::host_name(d.name.as_bytes()).eq_ignore_ascii_case(first)) else { return Ok(None) };
        let mut items = Vec::new();
        store::collect(&self.drawer_dir(volume, &d.name), &crate::xns::filing::tree::host_name(d.name.as_bytes()), &mut items)?;
        let path = |i: &store::Item| i.path.split('/').map(str::to_string).collect::<Vec<_>>();
        if !items.iter().any(|i| restore::inside(&path(i), &want)) {
            return Ok(None);
        }
        items.retain(|i| if i.is_dir { restore::on_the_way(&path(i), &want) } else { restore::inside(&path(i), &want) });
        let files = items.iter().filter(|i| !i.is_dir).count() as u64;
        let mut sink = store::Sink::create(&Place::Archive(to.to_path_buf()))?;
        sink.manifest(&Manifest { volume: volume.into(), container: container.trim().trim_matches('/').into(), started: crate::store::now_unix(), full: true, files, drawers: vec![d] })?;
        let mut held = Vec::new();
        write_items(&mut sink, &items, progress, &mut held)?;
        sink.finish()?;
        Ok(Some(held.len() as u64))
    }

    /// The obsolete increments of a volume and its drawers, oldest first:
    /// a complete increment needs those before it that began within its own
    /// cycle, so from the latest complete one back, those before the latest
    /// time any needs are obsolete (Services 11.0 BkTTYExecC2Impl, entry 8).
    pub fn obsolete_increments(&self, volume: &str) -> Vec<Increment> {
        let all = self.increments(volume);
        let mut targets: Vec<&Target> = all.iter().map(|i| &i.target).collect();
        targets.sort_by_key(|t| t.drawer.to_lowercase());
        targets.dedup();
        let mut old: Vec<Increment> = Vec::new();
        for t in targets {
            let own: Vec<&Increment> = all.iter().rev().filter(|i| i.target == *t).collect();
            let mut needed: Option<i64> = None;
            let first = own.iter().position(|i| {
                let later = needed.is_some();
                if i.complete {
                    needed = needed.max(Some(i.started - i64::from(i.cycle) * 86_400));
                }
                later && needed.is_some_and(|n| i.started < n)
            });
            old.extend(own.into_iter().skip(first.unwrap_or(all.len())).filter(|i| i.finished.is_some()).cloned());
        }
        old.sort_by_key(|i| (i.started, i.id));
        old
    }

    /// Delete an increment: its files and its entry in the log.
    pub fn delete_increment(&self, i: &Increment) -> Result<()> {
        let r = match self.increment_place(i) {
            Place::Archive(p) => std::fs::remove_file(p),
            Place::Folder(d) => std::fs::remove_dir_all(d),
        };
        match r {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            Ok(()) | Err(_) => {}
        }
        self.db.lock().execute("DELETE FROM backup_log WHERE id = ?1", [i.id])?;
        Ok(())
    }

    /// Carry a volume's backup parameters and log over to its new name.
    pub(super) fn rename_backups(c: &Connection, name: &str, new_name: &str) -> rusqlite::Result<()> {
        for table in ["backup_jobs", "backup_log", "backup_dates"] {
            c.execute(&format!("UPDATE {table} SET volume = ?2 WHERE volume = ?1"), [name, new_name])?;
        }
        c.execute("UPDATE backup_log SET backup_volume = ?2 WHERE backup_volume = ?1", [name, new_name])?;
        Ok(())
    }
}

/// Write the items, `held` those written with their bytes.
fn write_items(sink: &mut store::Sink, items: &[store::Item], progress: &Progress, held: &mut Vec<(String, u64)>) -> std::result::Result<(), Stopped> {
    for i in items {
        progress.check()?;
        if i.is_dir {
            sink.directory(i)?;
        } else {
            match sink.file(i)? {
                store::Put::Held(n) => {
                    progress.add(n);
                    held.push((i.path.clone(), n));
                }
                store::Put::Gone => {}
                store::Put::Unread => progress.unread.lock().unwrap_or_else(|p| p.into_inner()).push(i.path.clone()),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
