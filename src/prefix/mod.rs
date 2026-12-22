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
//!   mail/  ecs/  irs/  sms/  boot/  time/  log/
//! ```
//!
//! An empty or missing folder is initialized: the folders, the databases
//! with their tables, and a fresh key.  The server profile is the Services
//! Server.profile: named sections of entries, shown and changed with the
//! Executive's Show Profile and Change Profile.

pub mod profile;
pub mod secret;

use crate::catalog::Service;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

pub use secret::Sealer;

/// The folders every prefix has.
pub const FOLDERS: [&str; 16] = ["chs", "fs", "print", "mail", "ecs", "irs", "sms", "its", "rbs", "gws", "lib", "adobe", "boot", "time", "log", "spool"];

/// The schema version this build writes.
pub const SCHEMA: i64 = 1;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Db(rusqlite::Error),
    /// The prefix was made by a newer Drongo.
    Newer(i64),
    Key(String),
    /// Genesis has not named the prefix's server yet.
    NotSetUp,
}

impl Error {
    /// Whether the disk has no room for it.
    pub fn is_full(&self) -> bool {
        use std::io::ErrorKind;
        match self {
            Error::Io(e) => matches!(e.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded),
            Error::Db(e) => e.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull),
            Error::Newer(_) | Error::Key(_) | Error::NotSetUp => false,
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Db(e) => write!(f, "database: {e}"),
            Error::Newer(v) => write!(f, "the prefix has schema {v}; this Drongo knows up to {SCHEMA}"),
            Error::Key(e) => write!(f, "secret key: {e}"),
            Error::NotSetUp => write!(f, "the prefix is not set up: genesis has not named its server"),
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
        c.create_collation(c"XEROX", crate::xns::xchar::compare)?;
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
        c.create_collation(c"XEROX", crate::xns::xchar::compare)?;
        c.execute_batch(schema)?;
        Ok(Db(Mutex::new(c)))
    }

    pub fn lock(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// A service's setting (a store whose schema has `SETTINGS`).
    pub fn setting(&self, key: &str) -> Option<String> {
        self.lock().query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn set_setting(&self, key: &str, value: Option<&str>) -> Result<()> {
        let c = self.lock();
        match value {
            Some(v) => c.execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)", params![key, v])?,
            None => c.execute("DELETE FROM settings WHERE key = ?1", params![key])?,
        };
        Ok(())
    }

    /// The name and description a service is registered under, if it has
    /// been given one of its own.
    pub fn service_name(&self) -> Option<(String, String)> {
        Some((self.setting("name")?, self.setting("description").unwrap_or_default()))
    }

    pub fn set_service_name(&self, name: &str, description: &str) -> Result<()> {
        self.set_setting("name", Some(name))?;
        self.set_setting("description", Some(description))
    }
}

/// The table of a service's settings, for its store's schema.
pub const SETTINGS: &str = "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);";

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
CREATE TABLE IF NOT EXISTS expunged (
    name TEXT PRIMARY KEY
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
CREATE TABLE IF NOT EXISTS log_failures (
    line INTEGER PRIMARY KEY
);
";

/// The lines the server log keeps: the oldest go as new ones come, as in
/// the logs of Services and SDS (SDS 14 `ServerLogImpl` ShiftLogs drops the
/// oldest of three files, SDS 12 writes over the oldest line).
const LOG_LINES: i64 = 100_000;

/// A prefix, open.
pub struct Prefix {
    pub root: PathBuf,
    pub config: Db,
    pub sealer: std::sync::Arc<Sealer>,
    /// Who else hears each line of the server log.
    watcher: OnceLock<LogWatcher>,
}

type LogWatcher = Box<dyn Fn(i64, &str, &str) + Send + Sync>;

impl Prefix {
    /// Open the prefix at `root`, initializing whatever is missing.
    pub fn open(root: &Path) -> Result<Prefix> {
        std::fs::create_dir_all(root)?;
        for f in FOLDERS {
            std::fs::create_dir_all(root.join(f))?;
        }
        let sealer = Sealer::load_or_create(&root.join("secret.key")).map_err(|e| Error::Key(e.to_string()))?;
        let config = Db::open(&root.join("config.db"), CONFIG_SCHEMA)?;
        let p = Prefix { root: root.to_path_buf(), config, sealer: std::sync::Arc::new(sealer), watcher: OnceLock::new() };
        p.defaults()?;
        Ok(p)
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    /// The profile entries a new prefix starts with; existing ones stand.
    fn defaults(&self) -> Result<()> {
        let c = self.config.lock();
        for e in profile::PROFILE {
            c.execute("INSERT OR IGNORE INTO profile (section, entry, value) VALUES (?1, ?2, ?3)", params![e.section, e.entry, e.default])?;
        }
        for s in Service::ALL {
            // Every service starts off: an administrator starts each one.
            c.execute("INSERT OR IGNORE INTO services (name, active) VALUES (?1, 0)", params![s.name()])?;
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

    /// The entries of `section`, in the order the profile knows them.
    pub fn section(&self, section: &str) -> Vec<(&'static str, String)> {
        profile::entries(section).map(|e| (e.entry, self.get_or(e.section, e.entry, e.default))).collect()
    }

    /// The services on the active list, which run when the server starts.
    pub fn active(&self) -> Vec<Service> {
        let c = self.config.lock();
        let Ok(mut q) = c.prepare("SELECT name FROM services WHERE active != 0") else { return Vec::new() };
        let names: Vec<String> = q.query_map([], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default();
        let mut v: Vec<Service> = names.iter().filter_map(|n| Service::parse(n)).collect();
        v.sort();
        v
    }

    pub fn set_active(&self, s: Service, active: bool) -> Result<()> {
        self.config.lock().execute("UPDATE services SET active = ?2 WHERE name = ?1", params![s.name(), i64::from(active)])?;
        Ok(())
    }

    /// Whether a service is installed: every service is until Expunge
    /// Service removes it, and again once Install Service puts it back.
    pub fn installed(&self, s: Service) -> bool {
        self.config.lock().query_row("SELECT COUNT(*) FROM expunged WHERE name = ?1", params![s.name()], |r| r.get::<_, i64>(0)).map_or(true, |n| n == 0)
    }

    pub fn set_installed(&self, s: Service, installed: bool) -> Result<()> {
        let c = self.config.lock();
        if installed {
            c.execute("DELETE FROM expunged WHERE name = ?1", params![s.name()])?;
        } else {
            c.execute("INSERT OR IGNORE INTO expunged (name) VALUES (?1)", params![s.name()])?;
        }
        Ok(())
    }

    /// Record a line in the server log.
    pub fn log(&self, source: &str, message: &str) {
        let now = crate::store::now_unix();
        {
            let c = self.config.lock();
            if c.execute("INSERT INTO log (time, source, message) VALUES (?1, ?2, ?3)", params![now, source, message]).is_ok() {
                let gone = c.last_insert_rowid() - LOG_LINES;
                let _ = c.execute("DELETE FROM log WHERE id <= ?1", [gone]);
                let _ = c.execute("DELETE FROM log_failures WHERE line <= ?1", [gone]);
            }
        }
        if let Some(w) = self.watcher.get() {
            w(now, source, message);
        }
    }

    /// Have `f` told each line (time, source, message) the server log is given
    /// from now on.  The program running the server on its own shows them;
    /// embedded (Dunnock), nothing is printed.  The first watcher stands.
    pub fn watch_log(&self, f: impl Fn(i64, &str, &str) + Send + Sync + 'static) {
        let _ = self.watcher.set(Box::new(f));
    }

    /// Record a line that says something failed.
    pub fn log_failure(&self, source: &str, message: &str) {
        self.log(source, message);
        let c = self.config.lock();
        // Another line may have come in between: mark this one.
        let _ = c.execute("INSERT OR IGNORE INTO log_failures SELECT MAX(id) FROM log WHERE source = ?1 AND message = ?2", params![source, message]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("drongo-prefix-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn the_oldest_lines_of_the_server_log_go_as_new_ones_come() {
        let p = Prefix::open(&temp("log-lines")).unwrap();
        p.log_failure("Mail Service", "the oldest");
        p.log("Mail Service", "the next");
        let first: i64 = p.config.lock().query_row("SELECT MIN(id) FROM log", [], |r| r.get(0)).unwrap();
        p.config.lock().execute("INSERT INTO log (id, time, source, message) VALUES (?1, 0, 'Mail Service', 'much later')", [first + LOG_LINES - 1]).unwrap();
        p.log("Mail Service", "the newest");
        let c = p.config.lock();
        let kept: Vec<String> = c.prepare("SELECT message FROM log ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().flatten().collect();
        assert_eq!(kept, ["the next", "much later", "the newest"]);
        assert_eq!(c.query_row("SELECT count(*) FROM log_failures", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn an_empty_folder_becomes_a_prefix_with_its_folders_databases_and_key() {
        let d = temp("init");
        let p = Prefix::open(&d).unwrap();
        for f in FOLDERS {
            assert!(d.join(f).is_dir(), "{f}");
        }
        assert!(d.join("config.db").is_file() && d.join("secret.key").is_file());
        assert_eq!(p.get("Server", "Server Name").as_deref(), Some(""), "genesis names the server");
        assert!(p.active().is_empty(), "every service starts off");
    }

    #[test]
    fn profile_changes_persist_and_defaults_do_not_overwrite_them() {
        let d = temp("persist");
        {
            let p = Prefix::open(&d).unwrap();
            p.set("server", "server description", "Ours").unwrap();
            p.set("Network", "Attachment", "Join NetHub").unwrap();
            p.set_active(Service::Mail, false).unwrap();
        }
        let p = Prefix::open(&d).unwrap();
        assert_eq!(p.get("Server", "Server Description").as_deref(), Some("Ours"));
        assert_eq!(p.get("NETWORK", "attachment").as_deref(), Some("Join NetHub"));
        assert!(!p.active().contains(&Service::Mail));
    }
}
