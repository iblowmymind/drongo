//! The event recipients this server's Event Site Registration keeps
//! (`esr/config.db`): for each client entity, the servers that asked to
//! be sent its event reports.  Services 11.2 keeps the same in
//! `EventRecipients.database` (`ESRStableDataImpl`), written after every
//! change; the Courier side is `crate::xns::esr`.
//!
//! The limits are `ESRImpl`'s: entity ids 1-6, at most 5 entities with a
//! slot and 5 recipients in each.  A recipient is known by its network and
//! host alone (`ESRImpl` entry 17); when an entity is full, a new
//! recipient takes the place of the first one that is not privileged
//! (entry 12).

use crate::chs::Name;
use crate::prefix::{Db, Error};
use crate::xns::idp::Addr;
use rusqlite::{params, OptionalExtension};
use std::path::Path;

/// The highest client entity id (`ESRImpl` entry 1: 0 and 7 up are invalid).
pub const MAX_ENTITY: u16 = 6;
/// Entities with a slot, and recipients in each (`ESRImpl` global 21 and
/// catch 23).
pub const MAX_ENTITIES: usize = 5;
pub const MAX_RECIPIENTS: usize = 5;

/// An event recipient, as `ESRRegisterSupport` entry 2 describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipient {
    pub name: Name,
    /// 1 when the server that registered it administers this server's
    /// domain, else 0.
    pub privileged: u16,
    pub server_name: Name,
    /// Where its event reports go.
    pub address: Addr,
}

/// ESR's own errors, by their number (`ESRImpl.2`; error 1 on the wire).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    AlreadyRegistered = 0,
    InvalidClientEntityId = 1,
    NoSuchEventRecipient = 2,
    NoSuchClientEntity = 3,
    TooManyEventRecipients = 4,
    TooManyClientEntities = 5,
    InvalidAddress = 6,
}

/// A change to the store failed: ESR's own problem, or the database.
#[derive(Debug)]
pub enum Failed {
    Problem(Problem),
    Store(Error),
}

impl From<rusqlite::Error> for Failed {
    fn from(e: rusqlite::Error) -> Failed {
        Failed::Store(e.into())
    }
}

impl From<Problem> for Failed {
    fn from(p: Problem) -> Failed {
        Failed::Problem(p)
    }
}

pub type Result<T> = std::result::Result<T, Failed>;

pub struct Store {
    db: Db,
}

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS entities (entity INTEGER PRIMARY KEY, seq INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS recipients (
    entity INTEGER NOT NULL, seq INTEGER NOT NULL,
    object TEXT NOT NULL, domain TEXT NOT NULL, organization TEXT NOT NULL, privileged INTEGER NOT NULL,
    server_object TEXT NOT NULL, server_domain TEXT NOT NULL, server_organization TEXT NOT NULL,
    net INTEGER NOT NULL, host BLOB NOT NULL, socket INTEGER NOT NULL,
    PRIMARY KEY (entity, net, host));";

/// Whether an entity id is one ESR takes.
pub const fn valid_entity(entity: u16) -> bool {
    entity >= 1 && entity <= MAX_ENTITY
}

fn net(a: &Addr) -> i64 {
    i64::from(u32::from_be_bytes(a.net))
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Recipient> {
    let host: Vec<u8> = r.get(9)?;
    let net: i64 = r.get(8)?;
    Ok(Recipient {
        name: Name::new(&r.get::<_, String>(0)?, &r.get::<_, String>(1)?, &r.get::<_, String>(2)?),
        privileged: r.get(3)?,
        server_name: Name::new(&r.get::<_, String>(4)?, &r.get::<_, String>(5)?, &r.get::<_, String>(6)?),
        address: Addr { net: (net as u32).to_be_bytes(), host: host.try_into().unwrap_or_default(), socket: r.get(10)? },
    })
}

const COLUMNS: &str = "object, domain, organization, privileged, server_object, server_domain, server_organization, seq, net, host, socket";

impl Store {
    pub(crate) fn db(&self) -> &Db {
        &self.db
    }

    pub fn open(dir: &Path) -> crate::prefix::Result<Store> {
        std::fs::create_dir_all(dir)?;
        Ok(Store { db: Db::open(&dir.join("config.db"), SCHEMA)? })
    }

    /// A store kept in memory, for tests.
    pub fn memory() -> crate::prefix::Result<Store> {
        Ok(Store { db: Db::memory(SCHEMA)? })
    }

    /// The entities that have a slot, by their ids (`ESRImpl` entry 5).
    pub fn entities(&self) -> Result<Vec<u16>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT entity FROM entities ORDER BY entity")?;
        let v = q.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    fn check(c: &rusqlite::Connection, entity: u16) -> Result<()> {
        if !valid_entity(entity) {
            return Err(Problem::InvalidClientEntityId.into());
        }
        let has: Option<i64> = c.query_row("SELECT seq FROM entities WHERE entity = ?1", params![entity], |r| r.get(0)).optional()?;
        has.map(|_| ()).ok_or(Failed::Problem(Problem::NoSuchClientEntity))
    }

    /// An entity's recipients by server name, then host and network
    /// (`ESRImpl` entries 41 and 7).
    pub fn recipients(&self, entity: u16) -> Result<Vec<Recipient>> {
        let c = self.db.lock();
        Store::check(&c, entity)?;
        let mut q = c.prepare(&format!(
            "SELECT {COLUMNS} FROM recipients WHERE entity = ?1
             ORDER BY server_organization COLLATE XEROX, server_domain COLLATE XEROX, server_object COLLATE XEROX, host, net"
        ))?;
        let v = q.query_map(params![entity], row)?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }

    /// The recipient at an address's network and host.
    pub fn find(&self, entity: u16, at: &Addr) -> Result<Recipient> {
        let c = self.db.lock();
        Store::check(&c, entity)?;
        c.query_row(&format!("SELECT {COLUMNS} FROM recipients WHERE entity = ?1 AND net = ?2 AND host = ?3"), params![entity, net(at), at.host.to_vec()], row).optional()?.ok_or(Failed::Problem(Problem::NoSuchEventRecipient))
    }

    /// Add a recipient (`ESRImpl` entry 29), making the entity's slot if
    /// it has none.  When the entity is full the first recipient that is
    /// not privileged makes way, and is returned.
    pub fn register(&self, entity: u16, r: &Recipient) -> Result<Option<Recipient>> {
        if !valid_entity(entity) {
            return Err(Problem::InvalidClientEntityId.into());
        }
        let mut c = self.db.lock();
        let t = c.transaction()?;
        let slot: Option<i64> = t.query_row("SELECT seq FROM entities WHERE entity = ?1", params![entity], |r| r.get(0)).optional()?;
        if slot.is_none() {
            let n: i64 = t.query_row("SELECT COUNT(*) FROM entities", [], |r| r.get(0))?;
            if n as usize >= MAX_ENTITIES {
                return Err(Problem::TooManyClientEntities.into());
            }
            t.execute("INSERT INTO entities (entity, seq) VALUES (?1, (SELECT COALESCE(MAX(seq), 0) + 1 FROM entities))", params![entity])?;
        }
        let there: Option<i64> = t.query_row("SELECT seq FROM recipients WHERE entity = ?1 AND net = ?2 AND host = ?3", params![entity, net(&r.address), r.address.host.to_vec()], |r| r.get(0)).optional()?;
        if there.is_some() {
            return Err(Problem::AlreadyRegistered.into());
        }
        let all: Vec<Recipient> = {
            let mut q = t.prepare(&format!("SELECT {COLUMNS} FROM recipients WHERE entity = ?1 ORDER BY seq"))?;
            let v = q.query_map(params![entity], row)?.collect::<rusqlite::Result<_>>()?;
            v
        };
        let seqs: Vec<i64> = {
            let mut q = t.prepare("SELECT seq FROM recipients WHERE entity = ?1 ORDER BY seq")?;
            let v = q.query_map(params![entity], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            v
        };
        let (seq, replaced) = if all.len() < MAX_RECIPIENTS {
            (seqs.last().map_or(1, |s| s + 1), None)
        } else {
            let Some(i) = all.iter().position(|x| x.privileged != 1) else { return Err(Problem::TooManyEventRecipients.into()) };
            t.execute("DELETE FROM recipients WHERE entity = ?1 AND seq = ?2", params![entity, seqs[i]])?;
            (seqs[i], Some(all[i].clone()))
        };
        t.execute(
            "INSERT INTO recipients (entity, seq, object, domain, organization, privileged, server_object, server_domain, server_organization, net, host, socket) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![entity, seq, r.name.object, r.name.domain, r.name.organization, r.privileged, r.server_name.object, r.server_name.domain, r.server_name.organization, net(&r.address), r.address.host.to_vec(), r.address.socket],
        )?;
        t.commit()?;
        Ok(replaced)
    }

    /// Take away the recipient at an address's network and host.
    pub fn unregister(&self, entity: u16, at: &Addr) -> Result<()> {
        let c = self.db.lock();
        Store::check(&c, entity)?;
        match c.execute("DELETE FROM recipients WHERE entity = ?1 AND net = ?2 AND host = ?3", params![entity, net(at), at.host.to_vec()])? {
            0 => Err(Problem::NoSuchEventRecipient.into()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
