//! A prefix: the folder one Drongo server keeps everything in.
//!
//! ```text
//! <prefix>/
//!   config.db          the server profile, active services, API tokens, log
//!   secret.key         the key secrets are sealed with (owner-only)
//!   chs/config.db      the Clearinghouse database
//!   fs/config.db       file service volumes
//!   fs/<volume>/       a volume's files
//!   print/config.db    printers
//!   print/<printer>/   fnt/ (Interpress fonts), spool/, hist/ (PDFs)
//!   mail/  ecs/  boot/  time/  log/
//! ```
//!
//! An empty or missing folder is initialized: the folders, the databases
//! with their tables, and a fresh key.  The server profile is the Services
//! Server.profile: named sections of entries, shown and changed with the
//! Executive's Show Profile and Change Profile.

pub mod secret;

use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

pub use secret::Sealer;

/// The folders every prefix has.
pub const FOLDERS: [&str; 9] = ["chs", "fs", "print", "mail", "ecs", "boot", "time", "log", "spool"];

/// The schema version this build writes.
pub const SCHEMA: i64 = 1;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Db(rusqlite::Error),
    /// The prefix was made by a newer Drongo.
    Newer(i64),
    Key(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Db(e) => write!(f, "database: {e}"),
            Error::Newer(v) => write!(f, "the prefix has schema {v}; this Drongo knows up to {SCHEMA}"),
            Error::Key(e) => write!(f, "secret key: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Error {
        Error::Io(e)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Error {
        Error::Db(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// An open database: one connection, used by one thread at a time.
pub struct Db(Mutex<Connection>);

impl Db {
    /// Open (creating) `path` and bring its tables up to `schema`.
    pub fn open(path: &Path, schema: &str) -> Result<Db> {
        let c = Connection::open(path)?;
        c.pragma_update(None, "journal_mode", "WAL")?;
        c.pragma_update(None, "foreign_keys", "ON")?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        c.execute_batch("CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);")?;
        let v: Option<i64> = c.query_row("SELECT value FROM meta WHERE key = 'schema'", [], |r| r.get::<_, String>(0)).optional()?.and_then(|s| s.parse().ok());
        match v {
            Some(v) if v > SCHEMA => return Err(Error::Newer(v)),
            _ => {
                c.execute_batch(schema)?;
                c.execute("INSERT OR REPLACE INTO meta (key, value) VALUES ('schema', ?1)", params![SCHEMA.to_string()])?;
            }
        }
        Ok(Db(Mutex::new(c)))
    }

    /// An in-memory database, for tests.
    pub fn memory(schema: &str) -> Result<Db> {
        let c = Connection::open_in_memory()?;
        c.execute_batch(schema)?;
        Ok(Db(Mutex::new(c)))
    }

    pub fn lock(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

const CONFIG_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS profile (
    section TEXT NOT NULL,
    entry TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (section, entry)
);
CREATE TABLE IF NOT EXISTS services (
    name TEXT PRIMARY KEY,
    active INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS api_tokens (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    hash BLOB NOT NULL,
    scope TEXT NOT NULL,
    created INTEGER NOT NULL,
    last_used INTEGER
);
CREATE TABLE IF NOT EXISTS log (
    id INTEGER PRIMARY KEY,
    time INTEGER NOT NULL,
    source TEXT NOT NULL,
    message TEXT NOT NULL
);
";

/// A prefix, open.
pub struct Prefix {
    pub root: PathBuf,
    pub config: Db,
    pub sealer: Sealer,
}

impl Prefix {
    /// Open the prefix at `root`, initializing whatever is missing.
    pub fn open(root: &Path) -> Result<Prefix> {
        std::fs::create_dir_all(root)?;
        for f in FOLDERS {
            std::fs::create_dir_all(root.join(f))?;
        }
        let sealer = Sealer::load_or_create(&root.join("secret.key")).map_err(|e| Error::Key(e.to_string()))?;
        let config = Db::open(&root.join("config.db"), CONFIG_SCHEMA)?;
        let p = Prefix { root: root.to_path_buf(), config, sealer };
        p.defaults()?;
        Ok(p)
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    /// The profile entries a new prefix starts with; existing ones stand.
    fn defaults(&self) -> Result<()> {
        for (s, e, v) in DEFAULT_PROFILE {
            self.config.lock().execute("INSERT OR IGNORE INTO profile (section, entry, value) VALUES (?1, ?2, ?3)", params![s, e, v])?;
        }
        for (name, active) in DEFAULT_SERVICES {
            self.config.lock().execute("INSERT OR IGNORE INTO services (name, active) VALUES (?1, ?2)", params![name, active])?;
        }
        Ok(())
    }

    pub fn get(&self, section: &str, entry: &str) -> Option<String> {
        self.config
            .lock()
            .query_row("SELECT value FROM profile WHERE section = ?1 COLLATE NOCASE AND entry = ?2 COLLATE NOCASE", params![section, entry], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn get_or(&self, section: &str, entry: &str, default: &str) -> String {
        self.get(section, entry).unwrap_or_else(|| default.to_string())
    }

    /// Set an entry; an existing one keeps the spelling it has.
    pub fn set(&self, section: &str, entry: &str, value: &str) -> Result<()> {
        let c = self.config.lock();
        let n = c.execute("UPDATE profile SET value = ?3 WHERE section = ?1 COLLATE NOCASE AND entry = ?2 COLLATE NOCASE", params![section, entry, value])?;
        if n == 0 {
            c.execute("INSERT INTO profile (section, entry, value) VALUES (?1, ?2, ?3)", params![section, entry, value])?;
        }
        Ok(())
    }

    pub fn remove(&self, section: &str, entry: &str) -> Result<bool> {
        Ok(self.config.lock().execute("DELETE FROM profile WHERE section = ?1 COLLATE NOCASE AND entry = ?2 COLLATE NOCASE", params![section, entry])? > 0)
    }

    /// The profile's sections, in order.
    pub fn sections(&self) -> Result<Vec<String>> {
        let c = self.config.lock();
        let mut q = c.prepare("SELECT DISTINCT section FROM profile ORDER BY section")?;
        let v = q.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub fn section(&self, section: &str) -> Result<Vec<(String, String)>> {
        let c = self.config.lock();
        let mut q = c.prepare("SELECT entry, value FROM profile WHERE section = ?1 COLLATE NOCASE ORDER BY entry")?;
        let v = q.query_map(params![section], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Services and whether each is on the active list.
    pub fn services(&self) -> Result<Vec<(String, bool)>> {
        let c = self.config.lock();
        let mut q = c.prepare("SELECT name, active FROM services ORDER BY name")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub fn set_active(&self, name: &str, active: bool) -> Result<()> {
        self.config.lock().execute("UPDATE services SET active = ?2 WHERE name = ?1", params![name, i64::from(active)])?;
        Ok(())
    }

    /// Record a line in the server log.
    pub fn log(&self, source: &str, message: &str) {
        let _ = self.config.lock().execute("INSERT INTO log (time, source, message) VALUES (?1, ?2, ?3)", params![crate::store::now_unix(), source, message]);
    }
}

/// What a new prefix's profile holds: (section, entry, value).
pub const DEFAULT_PROFILE: [(&str, &str, &str); 14] = [
    ("Server", "Name", "Drongo:Drongo:Xerox"),
    ("Server", "Description", "Drongo server"),
    ("Server", "Network Number", "1"),
    ("Server", "Processor Number", "00-00-AA-00-00-86"),
    ("NetHub", "Mode", "Host"),
    ("NetHub", "Address", "localhost:3333"),
    ("Pcap", "Device", ""),
    ("Executive", "Address", "localhost:3334"),
    ("Executive", "Number of Remote Execs", "8"),
    ("API", "Address", "localhost:3335"),
    ("Time", "Offset", ""),
    ("Time", "Zone", "0"),
    ("Pup", "Network Number", "5"),
    ("Pup", "Client Name", "Workstation"),
];

/// The services a new prefix knows, and which run at first.
pub const DEFAULT_SERVICES: [(&str, bool); 9] = [
    ("Clearinghouse Service", true),
    ("Authentication Service", true),
    ("File Service", true),
    ("Print Service", true),
    ("Mail Service", true),
    ("External Communication Service", true),
    ("Boot Service", true),
    ("Time Service", true),
    ("Pup Services", true),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("drongo-prefix-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn an_empty_folder_becomes_a_prefix_with_its_folders_databases_and_key() {
        let d = temp("init");
        let p = Prefix::open(&d).unwrap();
        for f in FOLDERS {
            assert!(d.join(f).is_dir(), "{f}");
        }
        assert!(d.join("config.db").is_file() && d.join("secret.key").is_file());
        assert_eq!(p.get("Server", "Name").as_deref(), Some("Drongo:Drongo:Xerox"));
        assert!(p.services().unwrap().iter().any(|(n, a)| n == "Clearinghouse Service" && *a));
    }

    #[test]
    fn profile_changes_persist_and_defaults_do_not_overwrite_them() {
        let d = temp("persist");
        {
            let p = Prefix::open(&d).unwrap();
            p.set("server", "description", "Ours").unwrap();
            p.set("NetHub", "Mode", "Client").unwrap();
        }
        let p = Prefix::open(&d).unwrap();
        assert_eq!(p.get("Server", "Description").as_deref(), Some("Ours"));
        assert_eq!(p.get("NETHUB", "mode").as_deref(), Some("Client"));
    }
}
