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

use crate::prefix::{Db, Error};
use rusqlite::params;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

pub type Result<T> = std::result::Result<T, Error>;

/// The name of the configuration file (the booklet's "Server Monitor
/// database"), as Backup Server Monitor stores it.
pub const BACKUP_FILE: &str = "Server Monitor database";

/// The longest sampling rate taken, in minutes (a day).
pub const MAX_RATE: u32 = 1440;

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

/// A user told when a server goes up or down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub server: String,
    pub user: String,
    /// The workstation told at once ("Immediate Notification"), as typed.
    pub workstation: String,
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

    /// Up, down, or no different from before (unknown, not sure yet).
    const fn up(self) -> Option<bool> {
        match self {
            Health::Responding => Some(true),
            Health::NotResponding => Some(false),
            Health::Unknown | Health::NotSure => None,
        }
    }
}

/// A monitored server's record since the monitoring session started.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub health: Health,
    /// Up or down as last known for sure; None until a poll settles it.
    pub up: Option<bool>,
    /// When the session started, the health last changed between up and
    /// down, and the server was last polled and last answered.
    pub session_start: i64,
    pub since: i64,
    pub last_checked: Option<i64>,
    pub last_response: Option<i64>,
    pub up_down_count: u32,
    /// When the server last started, as it last answered ("Last
    /// restart").
    pub last_restart: Option<i64>,
    /// Seconds up and down before `since`.
    pub up_before: i64,
    pub down_before: i64,
}

impl Record {
    /// Total seconds up and down as of `now`.
    pub fn totals(&self, now: i64) -> (i64, i64) {
        let span = (now - self.since).max(0);
        match self.up {
            Some(true) => (self.up_before + span, self.down_before),
            Some(false) => (self.up_before, self.down_before + span),
            None => (self.up_before, self.down_before),
        }
    }
}

/// A change worth telling the server's users about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub server: String,
    pub up: bool,
    pub at: i64,
}

pub struct Monitor {
    db: Db,
    records: Mutex<HashMap<String, Record>>,
}

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS servers (
    name TEXT PRIMARY KEY COLLATE NOCASE, net INTEGER NOT NULL, host BLOB NOT NULL, rate INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS notifications (
    server TEXT NOT NULL COLLATE NOCASE, user TEXT NOT NULL COLLATE NOCASE, workstation TEXT NOT NULL, PRIMARY KEY (server, user));";

fn key(name: &str) -> String {
    name.to_ascii_lowercase()
}

impl Monitor {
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
    pub fn add(&self, w: &Watched, now: i64) -> Result<bool> {
        let n = self.db.lock().execute("INSERT OR IGNORE INTO servers (name, net, host, rate) VALUES (?1, ?2, ?3, ?4)", params![w.name, w.net, w.host.to_vec(), w.rate.clamp(1, MAX_RATE)])?;
        if n == 1 {
            self.records().insert(key(&w.name), Record { session_start: now, since: now, ..Record::default() });
        }
        Ok(n == 1)
    }

    /// Remove a server and its notifications; false if it was not monitored.
    pub fn remove(&self, name: &str) -> Result<bool> {
        let c = self.db.lock();
        let n = c.execute("DELETE FROM servers WHERE name = ?1", params![name])?;
        c.execute("DELETE FROM notifications WHERE server = ?1", params![name])?;
        drop(c);
        self.records().remove(&key(name));
        Ok(n == 1)
    }

    pub fn set_rate(&self, name: &str, rate: u32) -> Result<bool> {
        Ok(self.db.lock().execute("UPDATE servers SET rate = ?2 WHERE name = ?1", params![name, rate.clamp(1, MAX_RATE)])? == 1)
    }

    pub fn notifications(&self, server: &str) -> Result<Vec<Notification>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT server, user, workstation FROM notifications WHERE server = ?1 ORDER BY user COLLATE NOCASE")?;
        let v = q.query_map(params![server], |r| Ok(Notification { server: r.get(0)?, user: r.get(1)?, workstation: r.get(2)? }))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Add a user to a server's list; false if they are on it already.
    pub fn add_notification(&self, n: &Notification) -> Result<bool> {
        Ok(self.db.lock().execute("INSERT OR IGNORE INTO notifications (server, user, workstation) VALUES (?1, ?2, ?3)", params![n.server, n.user, n.workstation])? == 1)
    }

    pub fn remove_notification(&self, n: &Notification) -> Result<bool> {
        Ok(self.db.lock().execute("DELETE FROM notifications WHERE server = ?1 AND user = ?2", params![n.server, n.user])? == 1)
    }

    /// A monitoring session starts: every server's record begins again.
    pub fn start_session(&self, now: i64) {
        let mut r = self.records();
        r.clear();
        for w in self.servers().unwrap_or_default() {
            r.insert(key(&w.name), Record { session_start: now, since: now, ..Record::default() });
        }
    }

    pub fn record(&self, name: &str) -> Option<Record> {
        self.records().get(&key(name)).cloned()
    }

    /// The servers whose sampling period has passed since they were last
    /// polled.
    pub fn due(&self, now: i64) -> Vec<Watched> {
        let r = self.records();
        self.servers()
            .unwrap_or_default()
            .into_iter()
            .filter(|w| r.get(&key(&w.name)).and_then(|x| x.last_checked).is_none_or(|t| now - t >= i64::from(w.rate) * 60))
            .collect()
    }

    /// Take a poll's result: the server's boot time when it answered.  A
    /// change between up and down is returned for the users to hear of
    /// (the first answer of a session is not one).
    pub fn polled(&self, name: &str, booted: Option<i64>, now: i64) -> Option<Change> {
        let mut all = self.records();
        let r = all.entry(key(name)).or_insert_with(|| Record { session_start: now, since: now, ..Record::default() });
        r.health = r.health.next(booted.is_some());
        r.last_checked = Some(now);
        if let Some(b) = booted {
            r.last_response = Some(now);
            r.last_restart = Some(b);
        }
        let up = r.health.up().filter(|&u| r.up != Some(u))?;
        let (up_total, down_total) = r.totals(now);
        r.up_before = up_total;
        r.down_before = down_total;
        r.since = now;
        let was = r.up.replace(up);
        was.map(|_| {
            r.up_down_count += 1;
            Change { server: name.to_string(), up, at: now }
        })
    }

    /// The configuration as Backup Server Monitor stores it: one line a
    /// server ("server", name, net, host, rate) or notification ("user",
    /// server, user), tab-separated.
    pub fn backup(&self) -> Result<Vec<u8>> {
        let mut out = String::new();
        for w in self.servers()? {
            let host: Vec<String> = w.host.iter().map(|b| format!("{b:02X}")).collect();
            out.push_str(&format!("server\t{}\t{}\t{}\t{}\n", w.name, w.net, host.join("-"), w.rate));
            for n in self.notifications(&w.name)? {
                out.push_str(&format!("user\t{}\t{}\t{}\n", n.server, n.user, n.workstation));
            }
        }
        Ok(out.into_bytes())
    }

    /// Replace the configuration with a backup; Err names what is wrong.
    pub fn restore(&self, data: &[u8], now: i64) -> std::result::Result<(), String> {
        let text = std::str::from_utf8(data).map_err(|_| "The file is not a Server Monitor backup.".to_string())?;
        let mut servers = Vec::new();
        let mut users = Vec::new();
        for line in text.lines().filter(|l| !l.is_empty()).take(10_000) {
            let f: Vec<&str> = line.split('\t').collect();
            match f.as_slice() {
                ["server", name, net, host, rate] => {
                    let host: Vec<u8> = host.split('-').filter_map(|h| u8::from_str_radix(h, 16).ok()).collect();
                    let (Ok(net), Ok(host), Ok(rate)) = (net.parse(), <[u8; 6]>::try_from(host), rate.parse()) else { return Err("The file is not a Server Monitor backup.".into()) };
                    servers.push(Watched { name: (*name).to_string(), net, host, rate });
                }
                ["user", server, user, workstation] => users.push(Notification { server: (*server).to_string(), user: (*user).to_string(), workstation: (*workstation).to_string() }),
                _ => return Err("The file is not a Server Monitor backup.".into()),
            }
        }
        {
            let c = self.db.lock();
            c.execute("DELETE FROM servers", []).map_err(|e| e.to_string())?;
            c.execute("DELETE FROM notifications", []).map_err(|e| e.to_string())?;
        }
        for w in &servers {
            self.add(w, now).map_err(|e| e.to_string())?;
        }
        for n in &users {
            self.add_notification(n).map_err(|e| e.to_string())?;
        }
        self.start_session(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
