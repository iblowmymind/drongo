//! The Server Monitor Service (`sms/config.db`): the servers it watches,
//! how often it polls each, and who hears when one goes up or down.
//!
//! What it says comes from Services 11.2 (`SMS.messages`); its commands
//! and behaviour from the Server Monitor Service 10.0 booklet.  A server
//! is polled every sampling period with Network Management's procedure 1
//! (`crate::xns::netmgt`), which answers its boot time, as Services 11.2
//! `ServerMonitorImpl` polls (entry 16).  How a poll moves the state is
//! `ServerMonitorImpl` entry 23's: an answer is responding; a miss after
//! responding is "not sure yet", and otherwise "not responding".  Add
//! Monitored Server and Verify also register this server as an event
//! recipient (entity 2, the IRS phone-line events) with the monitored
//! server's Event Site Registration (Courier program 139,
//! `crate::xns::esr`), as Services does (`ServerMonitorImpl` entry 32);
//! reports then come back on program 140.  A server without it is only
//! polled.

pub mod notice;

use crate::prefix::{Db, Error};
use rusqlite::params;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

pub type Result<T> = std::result::Result<T, Error>;

/// The name of the configuration file (the booklet's "Server Monitor
/// database"), as Backup Server Monitor stores it.
pub const BACKUP_FILE: &str = "Server Monitor database";

/// The sampling rates taken, in minutes, and the one offered
/// (`SMOperatorImpl` entries 46 and 25).
pub const RATES: std::ops::RangeInclusive<u32> = 15..=32_767;
pub const USUAL_RATE: u32 = 15;

/// A server that missed one poll is polled again after this many seconds,
/// whatever its sampling rate (`ServerMonitorImpl` entry 18).
const NOT_SURE_AGAIN: i64 = 300;

/// A monitored server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watched {
    /// Its Clearinghouse name, "object:domain:organization".
    pub name: String,
    /// Its XNS network and processor numbers.
    pub net: u32,
    pub host: [u8; 6],
    /// Minutes between polls.
    pub rate: u32,
}

/// A workstation as the Server Monitor keeps it: its name, or its address
/// as typed, and where it was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workstation {
    pub name: String,
    pub net: u32,
    pub host: [u8; 6],
}

/// A user told when a server goes up or down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub server: String,
    pub user: String,
    /// The workstation told at once ("Immediate Notification").
    pub workstation: Option<Workstation>,
}

/// What the last polls found (SMS.messages 57-60).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Health {
    #[default]
    Unknown,
    Responding,
    NotSure,
    NotResponding,
}

impl Health {
    pub const fn text(self) -> &'static str {
        match self {
            Health::Unknown => "unknown",
            Health::Responding => "responding",
            Health::NotSure => "not sure yet",
            Health::NotResponding => "not responding",
        }
    }

    /// After a poll that was or was not answered: a miss after an answer
    /// is not sure yet; any other miss, the first of a session included,
    /// is not responding (`ServerMonitorImpl` entry 23).
    pub const fn next(self, answered: bool) -> Health {
        match (self, answered) {
            (_, true) => Health::Responding,
            (Health::Responding, false) => Health::NotSure,
            (Health::Unknown | Health::NotSure | Health::NotResponding, false) => Health::NotResponding,
        }
    }

    /// Up or down as last known for sure; None before the first poll.
    pub const fn up(self) -> Option<bool> {
        match self {
            Health::Responding | Health::NotSure => Some(true),
            Health::NotResponding => Some(false),
            Health::Unknown => None,
        }
    }
}

/// A monitored server's record since the monitoring session started, kept
/// as `ServerMonitorImpl` entry 23 keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub health: Health,
    /// When the server was first polled this session, last polled and last
    /// answered.
    pub session_start: Option<i64>,
    pub last_checked: Option<i64>,
    pub last_response: Option<i64>,
    /// How often the server went down, or restarted between two answers.
    pub up_down_count: u32,
    /// When the server last started, as it last answered ("Last
    /// restart").
    pub last_restart: Option<i64>,
    /// Seconds up and down, as of the last poll.
    pub up_time: i64,
    pub down_time: i64,
}

/// Seconds from `from`, if it is known, to `to`.
fn since(from: Option<i64>, to: i64) -> i64 {
    from.map_or(0, |t| (to - t).max(0))
}

impl Record {
    /// Take a poll's result: the server's boot time when it answered.
    fn polled(&mut self, booted: Option<i64>, now: i64) -> Option<News> {
        let was = self.health;
        self.health = was.next(booted.is_some());
        if was == Health::Unknown {
            self.session_start = Some(now);
        }
        let news = match (was, booted) {
            (Health::Unknown, Some(b)) => {
                self.up_time = since(Some(b), now);
                None
            }
            (Health::Unknown | Health::Responding, None) => None,
            (Health::Responding | Health::NotSure, Some(b)) if self.last_restart == Some(b) => {
                self.up_time += since(self.last_response, now);
                None
            }
            (Health::Responding | Health::NotSure, Some(b)) => {
                self.up_down_count += 1;
                self.down_time += since(self.last_response, b);
                self.up_time += since(Some(b), now);
                Some(News::Restarted { answered: self.last_response, booted: b })
            }
            (Health::NotSure, None) => {
                self.up_down_count += 1;
                self.down_time += since(self.last_response, now);
                Some(News::Down { answered: self.last_response, missed: now })
            }
            (Health::NotResponding, None) => {
                self.down_time += since(self.last_checked, now);
                None
            }
            (Health::NotResponding, Some(b)) if self.last_restart == Some(b) => {
                self.down_time += since(self.last_checked, now);
                Some(News::Back)
            }
            (Health::NotResponding, Some(b)) => {
                if self.last_checked.is_some_and(|t| t > b) {
                    self.down_time += since(self.last_checked, now);
                } else {
                    self.down_time += since(self.last_checked, b);
                    self.up_time += since(Some(b), now);
                }
                Some(News::BackAt { booted: b })
            }
        };
        self.last_checked = Some(now);
        if booted.is_some() {
            self.last_response = Some(now);
            self.last_restart = booted;
        }
        news
    }
}

/// What a poll found that a server's users are told of
/// (`ServerMonitorNotify` entry 12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// It stopped answering, some time after `answered`.
    Down { answered: Option<i64>, missed: i64 },
    /// It answers again and had not restarted.
    Back,
    /// It answers again after a restart.
    BackAt { booted: i64 },
    /// It restarted between two polls it answered.
    Restarted { answered: Option<i64>, booted: i64 },
}

/// A change worth telling the server's users about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub server: Watched,
    pub news: News,
    pub record: Record,
}

pub struct Monitor {
    db: Db,
    records: Mutex<HashMap<String, Record>>,
}

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS servers (
    name TEXT PRIMARY KEY COLLATE NOCASE, net INTEGER NOT NULL, host BLOB NOT NULL, rate INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS notifications (
    server TEXT NOT NULL COLLATE NOCASE, user TEXT NOT NULL COLLATE NOCASE, workstation TEXT NOT NULL, PRIMARY KEY (server, user));
CREATE TABLE IF NOT EXISTS workstations (
    name TEXT PRIMARY KEY COLLATE NOCASE, net INTEGER NOT NULL, host BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS registered (server TEXT PRIMARY KEY COLLATE NOCASE);
CREATE TABLE IF NOT EXISTS backup_location (only INTEGER PRIMARY KEY CHECK (only = 0), path TEXT NOT NULL);";

fn host_text(host: [u8; 6]) -> String {
    host.map(|b| format!("{b:02X}")).join("-")
}

fn read_host(s: &str) -> Option<[u8; 6]> {
    s.split('-').map(|h| u8::from_str_radix(h, 16).ok()).collect::<Option<Vec<u8>>>()?.try_into().ok()
}

fn key(name: &str) -> String {
    name.to_ascii_lowercase()
}

impl Monitor {
    pub(crate) fn db(&self) -> &Db {
        &self.db
    }

    pub fn open(dir: &Path) -> Result<Monitor> {
        std::fs::create_dir_all(dir)?;
        Ok(Monitor { db: Db::open(&dir.join("config.db"), SCHEMA)?, records: Mutex::new(HashMap::new()) })
    }

    fn records(&self) -> std::sync::MutexGuard<'_, HashMap<String, Record>> {
        self.records.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn servers(&self) -> Result<Vec<Watched>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT name, net, host, rate FROM servers ORDER BY name COLLATE NOCASE")?;
        let v = q
            .query_map([], |r| {
                let host: Vec<u8> = r.get(2)?;
                Ok(Watched { name: r.get(0)?, net: r.get(1)?, host: host.try_into().unwrap_or_default(), rate: r.get(3)? })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub fn server(&self, name: &str) -> Option<Watched> {
        self.servers().ok()?.into_iter().find(|w| w.name.eq_ignore_ascii_case(name))
    }

    /// Add a server; false if it is monitored already.
    pub fn add(&self, w: &Watched) -> Result<bool> {
        let n = self.db.lock().execute("INSERT OR IGNORE INTO servers (name, net, host, rate) VALUES (?1, ?2, ?3, ?4)", params![w.name, w.net, w.host.to_vec(), w.rate.clamp(*RATES.start(), *RATES.end())])?;
        if n == 1 {
            self.records().insert(key(&w.name), Record::default());
        }
        Ok(n == 1)
    }

    /// Remove a server and its notifications; false if it was not monitored.
    pub fn remove(&self, name: &str) -> Result<bool> {
        let c = self.db.lock();
        let n = c.execute("DELETE FROM servers WHERE name = ?1", params![name])?;
        c.execute("DELETE FROM notifications WHERE server = ?1", params![name])?;
        c.execute("DELETE FROM registered WHERE server = ?1", params![name])?;
        drop(c);
        self.records().remove(&key(name));
        Ok(n == 1)
    }

    pub fn set_rate(&self, name: &str, rate: u32) -> Result<bool> {
        Ok(self.db.lock().execute("UPDATE servers SET rate = ?2 WHERE name = ?1", params![name, rate.clamp(*RATES.start(), *RATES.end())])? == 1)
    }

    /// Whether this server is an event recipient of the monitored one,
    /// which the lists mark with a star.
    pub fn registered(&self, server: &str) -> bool {
        self.db.lock().query_row("SELECT 1 FROM registered WHERE server = ?1", params![server], |_| Ok(())).is_ok()
    }

    pub fn set_registered(&self, server: &str, on: bool) -> Result<()> {
        let sql = if on { "INSERT OR IGNORE INTO registered (server) VALUES (?1)" } else { "DELETE FROM registered WHERE server = ?1" };
        self.db.lock().execute(sql, params![server])?;
        Ok(())
    }

    /// Where the configuration was last backed up to or restored from.
    pub fn backup_location(&self) -> String {
        self.db.lock().query_row("SELECT path FROM backup_location", [], |r| r.get(0)).unwrap_or_default()
    }

    pub fn set_backup_location(&self, path: &str) -> Result<()> {
        self.db.lock().execute("INSERT OR REPLACE INTO backup_location (only, path) VALUES (0, ?1)", params![path])?;
        Ok(())
    }

    pub fn notifications(&self, server: &str) -> Result<Vec<Notification>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT n.server, n.user, w.name, w.net, w.host FROM notifications n LEFT JOIN workstations w ON w.name = n.workstation WHERE n.server = ?1 ORDER BY n.user COLLATE NOCASE")?;
        let v = q
            .query_map(params![server], |r| {
                let workstation = match r.get::<_, Option<String>>(2)? {
                    None => None,
                    Some(name) => Some(Workstation { name, net: r.get(3)?, host: r.get::<_, Vec<u8>>(4)?.try_into().unwrap_or_default() }),
                };
                Ok(Notification { server: r.get(0)?, user: r.get(1)?, workstation })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Add a user to a server's list; false if they are on it already.
    pub fn add_notification(&self, n: &Notification) -> Result<bool> {
        let c = self.db.lock();
        if let Some(w) = &n.workstation {
            c.execute("INSERT OR REPLACE INTO workstations (name, net, host) VALUES (?1, ?2, ?3)", params![w.name, w.net, w.host.to_vec()])?;
        }
        let workstation = n.workstation.as_ref().map_or("", |w| w.name.as_str());
        Ok(c.execute("INSERT OR IGNORE INTO notifications (server, user, workstation) VALUES (?1, ?2, ?3)", params![n.server, n.user, workstation])? == 1)
    }

    pub fn remove_notification(&self, n: &Notification) -> Result<bool> {
        Ok(self.db.lock().execute("DELETE FROM notifications WHERE server = ?1 AND user = ?2", params![n.server, n.user])? == 1)
    }

    /// A monitoring session starts: every server's record begins again.
    pub fn start_session(&self) {
        let mut r = self.records();
        r.clear();
        for w in self.servers().unwrap_or_default() {
            r.insert(key(&w.name), Record::default());
        }
    }

    pub fn record(&self, name: &str) -> Option<Record> {
        self.records().get(&key(name)).cloned()
    }

    /// The servers to poll: those not polled yet, those whose sampling
    /// period has passed, and those not sure yet after five minutes.
    pub fn due(&self, now: i64) -> Vec<Watched> {
        let r = self.records();
        self.servers()
            .unwrap_or_default()
            .into_iter()
            .filter(|w| {
                r.get(&key(&w.name)).is_none_or(|x| {
                    let period = if x.health == Health::NotSure { NOT_SURE_AGAIN } else { i64::from(w.rate) * 60 };
                    x.last_checked.is_none_or(|t| now - t >= period)
                })
            })
            .collect()
    }

    /// Take a poll's result: the server's boot time when it answered.
    /// What its users are to hear of, if anything, is returned.
    pub fn polled(&self, w: &Watched, booted: Option<i64>, now: i64) -> Option<Change> {
        let mut all = self.records();
        let r = all.entry(key(&w.name)).or_default();
        let news = r.polled(booted, now)?;
        Some(Change { server: w.clone(), news, record: r.clone() })
    }

    fn clear(&self) -> Result<()> {
        Ok(self.db.lock().execute_batch("DELETE FROM servers; DELETE FROM notifications; DELETE FROM workstations; DELETE FROM registered;")?)
    }

    /// Forget everything: the configuration and where it was backed up.
    pub fn erase(&self) -> Result<()> {
        self.clear()?;
        self.db.lock().execute("DELETE FROM backup_location", [])?;
        self.start_session();
        Ok(())
    }

    /// The configuration as Backup Server Monitor stores it: one line a
    /// server ("server", name, net, host, rate) or notification ("user",
    /// server, user, and the workstation's name, net and host if one is
    /// told at once), tab-separated.
    pub fn backup(&self) -> Result<Vec<u8>> {
        let mut out = String::new();
        for w in self.servers()? {
            out.push_str(&format!("server\t{}\t{}\t{}\t{}\n", w.name, w.net, host_text(w.host), w.rate));
            for n in self.notifications(&w.name)? {
                let at = n.workstation.map(|t| format!("\t{}\t{}\t{}", t.name, t.net, host_text(t.host))).unwrap_or_default();
                out.push_str(&format!("user\t{}\t{}{at}\n", n.server, n.user));
            }
        }
        Ok(out.into_bytes())
    }

    /// Replace the configuration with a backup; Err names what is wrong.
    pub fn restore(&self, data: &[u8]) -> std::result::Result<(), String> {
        let text = std::str::from_utf8(data).map_err(|_| "The file is not a Server Monitor backup.".to_string())?;
        let mut servers = Vec::new();
        let mut users = Vec::new();
        for line in text.lines().filter(|l| !l.is_empty()).take(10_000) {
            let f: Vec<&str> = line.split('\t').collect();
            let read = match f.as_slice() {
                ["server", name, net, host, rate] => read_host(host).zip(net.parse().ok()).zip(rate.parse().ok()).map(|((host, net), rate)| {
                    servers.push(Watched { name: (*name).to_string(), net, host, rate });
                }),
                ["user", server, user] => {
                    users.push(Notification { server: (*server).to_string(), user: (*user).to_string(), workstation: None });
                    Some(())
                }
                ["user", server, user, name, net, host] => read_host(host).zip(net.parse().ok()).map(|(host, net)| {
                    users.push(Notification { server: (*server).to_string(), user: (*user).to_string(), workstation: Some(Workstation { name: (*name).to_string(), net, host }) });
                }),
                _ => None,
            };
            read.ok_or("The file is not a Server Monitor backup.")?;
        }
        self.clear().map_err(|e| e.to_string())?;
        for w in &servers {
            self.add(w).map_err(|e| e.to_string())?;
        }
        for n in &users {
            self.add_notification(n).map_err(|e| e.to_string())?;
        }
        self.start_session();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
