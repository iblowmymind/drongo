//! The Librarian Service (LS): databases of libjects (library objects,
//! the files XDE's Librarian checks out and in) that the Services 11.2
//! LibrarianService configuration serves.  Its Executive commands and
//! texts are those of `LibrarianService.messages` and LibServControl.
//!
//! The service's Courier program (20, versions 1 and 2) is answered by
//! `crate::xns::librarian`.  A libject is a name with a property list:
//! each property is an atom (a number standing for a property name, kept
//! in `lib/config.db`'s atom table) and a value, kept as the bytes of its
//! Courier CHOICE.  Checking a libject out locks it and sets its
//! CheckOutUser property; checking it in unlocks it and sets ChangeTime.
//!
//! Each database is a SQLite file `lib/<name>.LibDB` holding its
//! libjects; `lib/config.db` holds the databases' settings, the atoms and
//! the name the service is registered under.

use crate::prefix::{Db, Error, SETTINGS};
use rusqlite::{params, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// The Librarian's Courier program and the versions it serves.
pub const PROGRAM: u32 = 20;
pub const VERSIONS: [u16; 2] = [1, 2];

/// The longest database name.
pub const MAX_NAME: usize = 40;
/// The most backup versions a database keeps.
pub const MAX_VERSIONS: u32 = 100;
/// What a database's file and its backups are called after its name.
pub const FILE_TYPE: &str = "LibDB";

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS databases (
    name TEXT PRIMARY KEY COLLATE NOCASE,
    readers TEXT NOT NULL DEFAULT '*',
    writers TEXT NOT NULL DEFAULT '*',
    strong INTEGER NOT NULL DEFAULT 0,
    backup_path TEXT NOT NULL DEFAULT '',
    versions INTEGER NOT NULL DEFAULT 2,
    registered INTEGER NOT NULL DEFAULT 0,
    changed INTEGER NOT NULL DEFAULT 0,
    backed_up INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS atoms (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE
);
INSERT OR IGNORE INTO atoms (id, name) VALUES (1, 'ChangeTime'), (2, 'CheckOutUser');
";

/// The atoms LibServUtils registers at start: the time a libject last
/// changed (a LONG CARDINAL) and who checked it out (an XString).
pub const CHANGE_TIME: u16 = 1;
pub const CHECK_OUT_USER: u16 = 2;
/// The most atoms (each a CARDINAL).
pub const MAX_ATOMS: i64 = 0xFFFF;

const LIBJECTS: &str = "
CREATE TABLE IF NOT EXISTS libjects (
    name TEXT PRIMARY KEY COLLATE NOCASE,
    checked_out_by TEXT,
    properties BLOB NOT NULL DEFAULT x''
);
";

/// A database's settings, as List Databases shows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Database {
    pub name: String,
    /// The group allowed to read, or `*` for anyone.
    pub readers: String,
    pub writers: String,
    /// Strong authentication needed to open a session (else simple).
    pub strong: bool,
    /// Where backups go (`(File Service)Directory`); empty: no backups.
    pub backup_path: String,
    pub versions: u32,
    pub registered: bool,
}

/// A libject, as Checkin Libject sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Libject {
    pub name: String,
    pub checked_out_by: Option<String>,
}

/// Which libjects a list shows.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shown<'a> {
    /// Part of the name, or of who has it checked out; empty for any.
    pub matching: &'a str,
    /// Only those checked out.
    pub checked_out: bool,
    pub offset: usize,
    pub limit: usize,
}

/// A libject in a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub libject: Libject,
    /// When it last changed (Unix time), if its properties say.
    pub changed: Option<i64>,
}

pub struct Store {
    dir: PathBuf,
    db: Db,
    tracing: AtomicBool,
    round: Mutex<Round>,
    changing: Mutex<()>,
}

/// The rounds of backups (LibBackupImpl entry 16): one a day, as soon as
/// the day has changed, and one whenever Backup Databases asks.  A round
/// some database failed in comes again half an hour later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Round {
    /// None yet: the server has just started, and waits for the next day.
    Fresh,
    /// The last one ended well on this day (days since 1970).
    Done { day: i64 },
    /// One is to come at this time (Unix).
    Due { at: i64 },
    /// One is being made.
    Running,
}

/// How long a failed round of backups waits to be tried again.
pub const BACKUP_RETRY: i64 = 1800;

/// What a database's name may not have in it (LibServControl entry 41).
pub const SPECIAL: [char; 8] = [')', '(', '*', '#', '\'', '/', '!', ':'];

/// "Special characters not allowed", nor any that can't be typed.
pub fn name_ok(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= MAX_NAME && !name.contains(SPECIAL) && !name.chars().any(char::is_control)
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store, Error> {
        std::fs::create_dir_all(dir)?;
        Ok(Store { dir: dir.to_path_buf(), db: Db::open(&dir.join("config.db"), &format!("{SCHEMA}{SETTINGS}"))?, tracing: AtomicBool::new(true), round: Mutex::new(Round::Fresh), changing: Mutex::new(()) })
    }

    /// Held while a libject is read and changed, so that of two who check
    /// one out at the same moment only one has it (LibServImpl entry 32's
    /// single writer).
    pub fn change(&self) -> std::sync::MutexGuard<'_, ()> {
        self.changing.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The name and description the service is registered under.
    pub fn name(&self) -> Option<(String, String)> {
        self.db.service_name()
    }

    pub fn set_name(&self, name: &str, description: &str) -> Result<(), Error> {
        self.db.set_service_name(name, description)
    }

    pub fn forget_name(&self) -> Result<(), Error> {
        self.db.set_setting("name", None)
    }

    pub fn databases(&self) -> Vec<Database> {
        let c = self.db.lock();
        let Ok(mut q) = c.prepare("SELECT name, readers, writers, strong, backup_path, versions, registered FROM databases ORDER BY name COLLATE NOCASE") else { return Vec::new() };
        q.query_map([], |r| Ok(Database { name: r.get(0)?, readers: r.get(1)?, writers: r.get(2)?, strong: r.get(3)?, backup_path: r.get(4)?, versions: r.get(5)?, registered: r.get(6)? }))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    pub fn database(&self, name: &str) -> Option<Database> {
        self.databases().into_iter().find(|d| d.name.eq_ignore_ascii_case(name))
    }

    /// The file a database's libjects are kept in.
    pub fn file(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{}.{FILE_TYPE}", crate::xns::filing::tree::host_name(name.to_lowercase().as_bytes())))
    }

    /// Create a database: false if one of that name exists.
    pub fn create(&self, name: &str) -> Result<bool, Error> {
        if self.database(name).is_some() {
            return Ok(false);
        }
        Db::open(&self.file(name), LIBJECTS)?;
        self.db.lock().execute("INSERT INTO databases (name, changed) VALUES (?1, ?2)", params![name, crate::store::now_unix()])?;
        Ok(true)
    }

    /// Destroy a database and its libjects.
    pub fn destroy(&self, name: &str) -> Result<(), Error> {
        self.db.lock().execute("DELETE FROM databases WHERE name = ?1", params![name])?;
        let f = self.file(name);
        for ext in ["", "-journal", "-wal", "-shm"] {
            let _ = std::fs::remove_file(PathBuf::from(format!("{}{ext}", f.display())));
        }
        Ok(())
    }

    fn set(&self, name: &str, column: &str, value: &dyn rusqlite::ToSql) -> Result<(), Error> {
        self.db.lock().execute(&format!("UPDATE databases SET {column} = ?2, changed = ?3 WHERE name = ?1"), params![name, value, crate::store::now_unix()])?;
        Ok(())
    }

    pub fn set_readers(&self, name: &str, group: &str) -> Result<(), Error> {
        self.set(name, "readers", &group)
    }

    pub fn set_writers(&self, name: &str, group: &str) -> Result<(), Error> {
        self.set(name, "writers", &group)
    }

    pub fn set_strong(&self, name: &str, strong: bool) -> Result<(), Error> {
        self.set(name, "strong", &strong)
    }

    pub fn set_backup(&self, name: &str, path: &str, versions: u32) -> Result<(), Error> {
        self.set(name, "backup_path", &path)?;
        self.set(name, "versions", &versions.clamp(1, MAX_VERSIONS))
    }

    pub fn set_registered(&self, name: &str, registered: bool) -> Result<(), Error> {
        self.set(name, "registered", &registered)
    }

    /// Note that a database's libjects have changed, for its next backup.
    fn touch(&self, name: &str) -> Result<(), Error> {
        self.db.lock().execute("UPDATE databases SET changed = ?2 WHERE name = ?1", params![name, crate::store::now_unix()])?;
        Ok(())
    }

    fn libjects_db(&self, name: &str) -> Result<Db, Error> {
        Db::open(&self.file(name), LIBJECTS)
    }

    pub fn libject(&self, database: &str, name: &str) -> Result<Option<Libject>, Error> {
        let db = self.libjects_db(database)?;
        let c = db.lock();
        Ok(c.query_row("SELECT name, checked_out_by FROM libjects WHERE name = ?1", params![name], |r| Ok(Libject { name: r.get(0)?, checked_out_by: r.get(1)? })).optional()?)
    }

    /// The atom standing for a property name, made if new; None when the
    /// table is full.
    pub fn atom(&self, name: &str) -> Result<Option<u16>, Error> {
        let c = self.db.lock();
        if let Some(id) = c.query_row("SELECT id FROM atoms WHERE name = ?1", params![name], |r| r.get::<_, i64>(0)).optional()? {
            return Ok(u16::try_from(id).ok());
        }
        let top: i64 = c.query_row("SELECT COALESCE(MAX(id), 0) FROM atoms", [], |r| r.get(0))?;
        if top >= MAX_ATOMS {
            return Ok(None);
        }
        c.execute("INSERT INTO atoms (id, name) VALUES (?1, ?2)", params![top + 1, name])?;
        Ok(u16::try_from(top + 1).ok())
    }

    /// The property name an atom stands for.
    pub fn atom_name(&self, atom: u16) -> Result<Option<String>, Error> {
        Ok(self.db.lock().query_row("SELECT name FROM atoms WHERE id = ?1", params![atom], |r| r.get(0)).optional()?)
    }

    /// Make a libject with the given properties, checked out by whoever
    /// makes it: false if one of that name exists.
    pub fn create_libject(&self, database: &str, name: &str, properties: &[u8], checked_out_by: &str) -> Result<bool, Error> {
        let db = self.libjects_db(database)?;
        let n = db.lock().execute("INSERT OR IGNORE INTO libjects (name, properties, checked_out_by) VALUES (?1, ?2, ?3)", params![name, properties, checked_out_by])?;
        self.touch(database)?;
        Ok(n == 1)
    }

    /// Destroy a libject: false if there is none.
    pub fn destroy_libject(&self, database: &str, name: &str) -> Result<bool, Error> {
        let db = self.libjects_db(database)?;
        let n = db.lock().execute("DELETE FROM libjects WHERE name = ?1", params![name])?;
        self.touch(database)?;
        Ok(n == 1)
    }

    /// A libject's property list (Courier bytes) and who has it checked
    /// out.
    pub fn properties(&self, database: &str, name: &str) -> Result<Option<(Vec<u8>, Option<String>)>, Error> {
        let db = self.libjects_db(database)?;
        let c = db.lock();
        Ok(c.query_row("SELECT properties, checked_out_by FROM libjects WHERE name = ?1", params![name], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    /// Replace a libject's property list and who has it checked out.
    pub fn set_properties(&self, database: &str, name: &str, properties: &[u8], checked_out_by: Option<&str>) -> Result<(), Error> {
        let db = self.libjects_db(database)?;
        db.lock().execute("UPDATE libjects SET properties = ?2, checked_out_by = ?3 WHERE name = ?1", params![name, properties, checked_out_by])?;
        self.touch(database)
    }

    /// The first libject name after `after` (by name, case ignored) that
    /// `keep` accepts, with its checkout.
    pub fn next_libject(&self, database: &str, after: &str, keep: &mut dyn FnMut(&str, Option<&str>, &[u8]) -> bool) -> Result<Option<String>, Error> {
        let db = self.libjects_db(database)?;
        let c = db.lock();
        let mut q = c.prepare("SELECT name, checked_out_by, properties FROM libjects WHERE name > ?1 COLLATE NOCASE ORDER BY name COLLATE NOCASE")?;
        let mut rows = q.query(params![after])?;
        while let Some(r) = rows.next()? {
            let (n, by, p): (String, Option<String>, Vec<u8>) = (r.get(0)?, r.get(1)?, r.get(2)?);
            if keep(&n, by.as_deref(), &p) {
                return Ok(Some(n));
            }
        }
        Ok(None)
    }

    /// The libjects a list shows, by name, and how many there are in all.
    pub fn listed(&self, database: &str, shown: &Shown) -> Result<(Vec<Listed>, usize), Error> {
        const FOUND: &str = "FROM libjects WHERE (?1 = '' OR instr(lower(name), lower(?1)) > 0 OR instr(lower(checked_out_by), lower(?1)) > 0) AND (NOT ?2 OR checked_out_by IS NOT NULL)";
        let db = self.libjects_db(database)?;
        let c = db.lock();
        let total: i64 = c.query_row(&format!("SELECT COUNT(*) {FOUND}"), params![shown.matching, shown.checked_out], |r| r.get(0))?;
        let mut q = c.prepare(&format!("SELECT name, checked_out_by, properties {FOUND} ORDER BY name COLLATE NOCASE LIMIT ?3 OFFSET ?4"))?;
        let whole = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
        let rows = q.query_map(params![shown.matching, shown.checked_out, whole(shown.limit), whole(shown.offset)], |r| {
            let properties: Vec<u8> = r.get(2)?;
            Ok(Listed { libject: Libject { name: r.get(0)?, checked_out_by: r.get(1)? }, changed: crate::xns::librarian::changed(&properties) })
        })?;
        Ok((rows.collect::<rusqlite::Result<_>>()?, usize::try_from(total).unwrap_or(0)))
    }

    /// How many libjects a database has checked out.
    pub fn checked_out(&self, database: &str) -> Result<u64, Error> {
        let db = self.libjects_db(database)?;
        let n: i64 = db.lock().query_row("SELECT COUNT(*) FROM libjects WHERE checked_out_by IS NOT NULL", [], |r| r.get(0))?;
        Ok(n.unsigned_abs())
    }

    /// A database's file as one block, for a backup.
    pub fn snapshot(&self, name: &str) -> Result<Vec<u8>, Error> {
        let tmp = self.dir.join(format!("{}.backup", crate::xns::filing::tree::host_name(name.as_bytes())));
        let _ = std::fs::remove_file(&tmp);
        self.libjects_db(name)?.lock().execute("VACUUM INTO ?1", params![tmp.to_string_lossy()])?;
        let data = std::fs::read(&tmp)?;
        let _ = std::fs::remove_file(&tmp);
        Ok(data)
    }

    /// Recover a database from a backup: its libjects are replaced, or
    /// left as they are if the backup is no good.
    pub fn recover(&self, name: &str, data: &[u8]) -> Result<(), Error> {
        let bad = || Error::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, "not a Librarian database backup"));
        let _one = self.change();
        if !data.starts_with(b"SQLite format 3\0") {
            return Err(bad());
        }
        let file = self.file(name);
        let new = file.with_extension("recovered");
        crate::fs::write_atomic(&new, data)?;
        let whole = Db::open(&new, "").is_ok_and(|db| db.lock().query_row("SELECT COUNT(checked_out_by) + COUNT(properties) FROM libjects", [], |r| r.get::<_, i64>(0)).is_ok());
        let clear = |of: &Path, exts: &[&str]| {
            for ext in exts {
                let _ = std::fs::remove_file(PathBuf::from(format!("{}{ext}", of.display())));
            }
        };
        if !whole {
            clear(&new, &["", "-wal", "-shm"]);
            return Err(bad());
        }
        clear(&new, &["-wal", "-shm"]);
        clear(&file, &["-wal", "-shm"]);
        std::fs::rename(&new, &file)?;
        self.touch(name)
    }

    /// Backup Databases: a round is due at once, unless one is being made.
    pub fn ask_round(&self, now: i64) {
        let mut round = self.round.lock().unwrap_or_else(|p| p.into_inner());
        if *round != Round::Running {
            *round = Round::Due { at: now };
        }
    }

    /// Begin a round of backups if one is due at `now`; `offset` is how
    /// far the server's zone is from Greenwich, in seconds.
    pub fn begin_round(&self, now: i64, offset: i64) -> bool {
        let today = (now + offset).div_euclid(24 * 3600);
        let mut round = self.round.lock().unwrap_or_else(|p| p.into_inner());
        let due = match *round {
            Round::Fresh => {
                *round = Round::Done { day: today };
                false
            }
            Round::Done { day } => day != today,
            Round::Due { at } => at <= now,
            Round::Running => false,
        };
        if due {
            *round = Round::Running;
        }
        due
    }

    /// Note how a round of backups went.
    pub fn round_ended(&self, ok: bool, now: i64, offset: i64) {
        *self.round.lock().unwrap_or_else(|p| p.into_inner()) = if ok { Round::Done { day: (now + offset).div_euclid(24 * 3600) } } else { Round::Due { at: now + BACKUP_RETRY } };
    }

    /// The databases a round backs up: those with a backup path that have
    /// changed since their last backup.
    pub fn to_back_up(&self) -> Vec<Database> {
        let changed: Vec<String> = {
            let c = self.db.lock();
            let Ok(mut q) = c.prepare("SELECT name FROM databases WHERE backup_path <> '' AND changed >= backed_up") else { return Vec::new() };
            q.query_map([], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
        };
        self.databases().into_iter().filter(|d| changed.contains(&d.name)).collect()
    }

    /// Note that a database's backup, begun at `began`, was stored.
    pub fn backed_up(&self, name: &str, began: i64) -> Result<(), Error> {
        self.db.lock().execute("UPDATE databases SET backed_up = ?2 WHERE name = ?1", params![name, began])?;
        Ok(())
    }

    /// Toggle Tracing: true if tracing is now on.
    pub fn toggle_tracing(&self) -> bool {
        !self.tracing.fetch_xor(true, Ordering::Relaxed)
    }

    pub fn tracing(&self) -> bool {
        self.tracing.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests;
