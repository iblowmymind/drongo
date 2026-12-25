//! The PC File Service (PCFS): directories of the server's volumes as
//! disks of IBM PCs on the network.  A PC connects a drive to a net share,
//! `\\service\share`, and DOS reads and writes the files there.
//!
//! From Services 11.0's disks (`PCFileServiceConfig`, `PCProtocolConfig`,
//! `PCFileOpsConfig`) and the 1988 Services Maintenance Guide, chapter 7.
//! The PCs run the IBM PC LAN Program or the Microsoft Networks redirector
//! over XNS, as Xerox sold them for its Ethernet; see docs/COVERAGE.md.
//!
//! [`Store`] keeps the service's name, its limit of sessions and the net
//! shares (`pcfs/config.db`); [`service::Service`] is it while it runs;
//! [`wire`] is how PCs find and reach it.

pub mod names;
pub mod service;
mod sharing;
pub mod smb;
pub(crate) mod wire;

use crate::prefix::secret::Sealer;
use crate::prefix::{Db, Error, SETTINGS};
use crate::server::Server;
use crate::xns::filing::local::{As, Local};
use rusqlite::{params, OptionalExtension};
use service::Service;
use crate::xns::filing::tree::{Child, Node, Tree};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The sessions there may be at once: a number the administrator picks up
/// to this one, which is also what is suggested.
pub const MOST_SESSIONS: usize = 20;
pub const USUAL_SESSIONS: usize = 15;
/// The longest password DOS can send.
pub const MAX_PASSWORD: usize = 8;
const MAX_SHARES: i64 = 1000;

/// What a net share lets PCs do with the files under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rights {
    Read,
    Write,
    ReadWrite,
    WriteCreate,
    ReadWriteCreate,
}

impl Rights {
    pub const ALL: [Rights; 5] = [Rights::Read, Rights::Write, Rights::ReadWrite, Rights::WriteCreate, Rights::ReadWriteCreate];

    pub const fn name(self) -> &'static str {
        match self {
            Rights::Read => "Read",
            Rights::Write => "Write",
            Rights::ReadWrite => "Read, Write",
            Rights::WriteCreate => "Write, Create",
            Rights::ReadWriteCreate => "Read, Write, Create",
        }
    }

    pub fn parse(name: &str) -> Option<Rights> {
        Rights::ALL.into_iter().find(|r| r.name().eq_ignore_ascii_case(name))
    }

    pub fn reads(self) -> bool {
        matches!(self, Rights::Read | Rights::ReadWrite | Rights::ReadWriteCreate)
    }

    pub fn writes(self) -> bool {
        self != Rights::Read
    }

    /// Whether files may be made, renamed and deleted.
    pub fn creates(self) -> bool {
        matches!(self, Rights::WriteCreate | Rights::ReadWriteCreate)
    }
}

/// A directory offered to PCs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetShare {
    /// What PCs call it, in capitals.
    pub name: String,
    pub volume: String,
    /// The directory, from its drawer down.
    pub pathname: String,
    /// Empty if none is needed.
    pub password: String,
    pub rights: Rights,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS shares (
    name TEXT PRIMARY KEY COLLATE NOCASE,
    volume TEXT NOT NULL,
    pathname TEXT NOT NULL,
    password BLOB NOT NULL,
    rights TEXT NOT NULL
);
";

/// The net share list.
pub struct Shares {
    db: Db,
    sealer: Arc<Sealer>,
}

/// What came of adding a net share.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    Yes,
    /// The name is in the list.
    Exists,
    Full,
}

impl Shares {
    fn read(&self, r: &rusqlite::Row) -> rusqlite::Result<NetShare> {
        let rights: String = r.get(4)?;
        let sealed: Vec<u8> = r.get(3)?;
        let password = self.sealer.open(&sealed).ok_or(rusqlite::Error::InvalidQuery)?;
        Ok(NetShare {
            name: r.get(0)?,
            volume: r.get(1)?,
            pathname: r.get(2)?,
            password: String::from_utf8_lossy(&password).into_owned(),
            rights: Rights::parse(&rights).unwrap_or(Rights::Read),
        })
    }

    pub fn list(&self) -> Result<Vec<NetShare>, Error> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT name, volume, pathname, password, rights FROM shares ORDER BY name")?;
        let rows = q.query_map([], |r| self.read(r))?.collect::<Result<_, _>>()?;
        Ok(rows)
    }

    pub fn named(&self, name: &str) -> Option<NetShare> {
        self.db.lock().query_row("SELECT name, volume, pathname, password, rights FROM shares WHERE name = ?1", params![name], |r| self.read(r)).optional().ok().flatten()
    }

    pub fn add(&self, s: &NetShare) -> Result<Added, Error> {
        let c = self.db.lock();
        let n: i64 = c.query_row("SELECT count(*) FROM shares", [], |r| r.get(0))?;
        if n >= MAX_SHARES {
            return Ok(Added::Full);
        }
        let made = c.execute(
            "INSERT OR IGNORE INTO shares (name, volume, pathname, password, rights) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![s.name.to_ascii_uppercase(), s.volume, s.pathname, self.sealer.seal(s.password.as_bytes()), s.rights.name()],
        )?;
        Ok(if made == 0 { Added::Exists } else { Added::Yes })
    }

    /// Change a net share's password and rights, for PCs that connect from
    /// now on; false if there is none of that name.
    pub fn change(&self, name: &str, password: &str, rights: Rights) -> Result<bool, Error> {
        Ok(self.db.lock().execute("UPDATE shares SET password = ?2, rights = ?3 WHERE name = ?1", params![name, self.sealer.seal(password.as_bytes()), rights.name()])? > 0)
    }

    pub fn remove(&self, name: &str) -> Result<bool, Error> {
        Ok(self.db.lock().execute("DELETE FROM shares WHERE name = ?1", params![name])? > 0)
    }

    /// Follow a volume to its new name.
    pub fn volume_renamed(&self, was: &str, new: &str) -> Result<(), Error> {
        self.db.lock().execute("UPDATE shares SET volume = ?2 WHERE volume = ?1 COLLATE NOCASE", params![was, new])?;
        Ok(())
    }

    /// Forget those of a volume, of all volumes for None.
    pub fn clear(&self, volume: Option<&str>) -> Result<(), Error> {
        self.db.lock().execute("DELETE FROM shares WHERE ?1 IS NULL OR volume = ?1 COLLATE NOCASE", params![volume])?;
        Ok(())
    }
}

/// Why the service cannot start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    NoName,
    NoLimit,
    NameInUse,
}

impl Trouble {
    pub const fn text(self) -> &'static str {
        match self {
            Trouble::NoName => "Service name not found or invalid.",
            Trouble::NoLimit => "Remote session limit not found or invalid.",
            Trouble::NameInUse => "PC File Service name in use.",
        }
    }
}

/// The files of a volume that is online, reached as `by`, and the
/// volume's number.
pub fn files(server: &Server, by: As, volume: &str) -> Option<(Local, u16)> {
    let filing = crate::exec::remote::filing_over(server, Tree::new(Vec::new())).with_activity(server.filing_activity.clone());
    let volume = filing.tree().volume_fully_named(volume)?;
    Some((Local::new(filing, by, volume), volume))
}

/// The name of a net share taken from its directory's pathname, versions
/// left out (`PCFileTTYExecAImpl` entry 27).
pub fn share_name(pathname: &str) -> String {
    let parts = crate::xns::filing::parse_pathname(&names::latin(pathname)).unwrap_or_default();
    let shown: Vec<String> = parts.iter().map(|(name, _)| name.iter().map(|&b| char::from(b)).collect()).collect();
    shown.join("\\").to_ascii_uppercase()
}

/// Whether PCs are offered the directory `n` or one in it.
pub fn offered_under(server: &Server, files: &Local, volume: &str, at: u16, n: &Node) -> bool {
    let shares = server.pcfs.shares.list().unwrap_or_default();
    shares.iter().filter(|s| s.volume.eq_ignore_ascii_case(volume)).any(|s| files.named(at, &s.pathname).is_ok_and(|d| d.is_in(n)))
}

/// The path PCs reach `n` by from a net share's directory `root`; None if
/// they cannot.
pub fn translated_path(files: &Local, root: &Node, n: &Node) -> Option<String> {
    let mut parts = Vec::new();
    let mut at = n.clone();
    while at != *root {
        let above = files.tree().parent(&at)?;
        let (_, _, shown) = service::listed(files.children(&above)).into_iter().find(|(m, _, _)| *m == at)?;
        parts.push(shown.iter().map(|&b| char::from(b)).collect::<String>());
        at = above;
    }
    parts.reverse();
    Some(parts.join("\\"))
}

/// The most files looked for by a translated pathname.
const MAX_FOUND: usize = 1000;

/// Every file under `root` that PCs may mean by `path`, and whether some
/// may have been left out for want of access.
pub fn translated_from(files: &Local, root: &Node, path: &[Vec<u8>]) -> (Vec<Node>, bool) {
    let mut found = vec![root.clone()];
    let mut skipped = false;
    for part in path {
        let mut inside = Vec::new();
        for dir in found.iter().filter(|n| files.tree().is_dir(n)) {
            if files.may_list(dir).is_err() {
                skipped = true;
                continue;
            }
            inside.extend(service::listed(files.children(dir)).into_iter().filter(|(_, c, shown)| shown == part || c.name().eq_ignore_ascii_case(part)).map(|(n, _, _)| n));
        }
        inside.truncate(MAX_FOUND);
        found = inside;
    }
    (found, skipped)
}

/// When a file was made, in a Xerox machine's seconds.
fn created_on(c: &Child) -> u32 {
    c.meta.created_on.unwrap_or(c.mtime)
}

/// When a file was made, in Unix seconds.
pub fn created(c: &Child) -> i64 {
    i64::from(created_on(c)) - crate::xns::filing::tree::XEROX_EPOCH
}

/// Whether another machine on the network answers to `name`.
pub fn is_taken(server: &Server, name: &str) -> bool {
    wire::is_taken(&server.client, server.processor(), name, server.pcfs.running().as_deref())
}

pub struct Store {
    pub shares: Arc<Shares>,
    running: Mutex<Option<Arc<Service>>>,
}

impl Store {
    pub fn open(dir: &Path, sealer: Arc<Sealer>) -> Result<Store, Error> {
        std::fs::create_dir_all(dir)?;
        let db = Db::open(&dir.join("config.db"), &format!("{SETTINGS}{SCHEMA}"))?;
        Ok(Store { shares: Arc::new(Shares { db, sealer }), running: Mutex::default() })
    }

    pub(crate) fn db(&self) -> &Db {
        &self.shares.db
    }

    /// The name PCs call the service by, in capitals.
    pub fn name(&self) -> Option<String> {
        self.db().setting("name").filter(|n| names::is_service_name(n))
    }

    pub fn set_name(&self, name: &str) -> Result<(), Error> {
        self.db().set_setting("name", Some(&name.to_ascii_uppercase()))
    }

    /// How many sessions there may be at once.
    pub fn most_sessions(&self) -> Option<usize> {
        self.db().setting("sessions")?.parse().ok().filter(|n| (1..=MOST_SESSIONS).contains(n))
    }

    pub fn set_most_sessions(&self, n: usize) -> Result<(), Error> {
        self.db().set_setting("sessions", Some(&n.to_string()))
    }

    /// The PCs that use a net share.
    pub fn users(&self, share: &str) -> Vec<String> {
        self.running().map(|r| r.users(share)).unwrap_or_default()
    }

    /// Take a net share off the list and away from the PCs that use it;
    /// false if there is none of that name.
    pub fn remove(&self, share: &str) -> Result<bool, Error> {
        let was = self.shares.remove(share)?;
        if let (true, Some(r)) = (was, self.running()) {
            r.disconnect(share);
        }
        Ok(was)
    }

    /// Forget everything (Expunge Service).
    pub fn clear(&self) -> Result<(), Error> {
        self.shares.clear(None)?;
        self.db().set_setting("name", None)?;
        self.db().set_setting("sessions", None)
    }

    fn slot(&self) -> MutexGuard<'_, Option<Arc<Service>>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The service, while it runs.
    pub fn running(&self) -> Option<Arc<Service>> {
        self.slot().clone()
    }

    /// Start, unless something is missing.
    /// PCs reach it once the server puts its services on the network again.
    pub fn start(&self, server: &Server) -> Result<(), Trouble> {
        let name = self.name().ok_or(Trouble::NoName)?;
        let most = self.most_sessions().ok_or(Trouble::NoLimit)?;
        let me = crate::chs::Name::parse(&server.name(), &crate::chs::Name::default());
        let filing = crate::exec::remote::filing_over(server, Tree::new(Vec::new())).with_activity(server.filing_activity.clone());
        let files = Local::new(filing, As::Service([me.organization, me.domain, me.object]), 0);
        *self.slot() = Some(Arc::new(Service::new(name, most, self.shares.clone(), files)));
        Ok(())
    }

    pub fn stop(&self) {
        self.slot().take();
    }
}

#[cfg(test)]
pub(crate) mod tests;
