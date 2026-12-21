//! What a manager lists of the File Service: many volumes with hundreds
//! of drawers each, so counts and one-line facts come from one query and
//! access lists are searched where they are kept.

use super::{Result, Volumes};
use rusqlite::params;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long a drawer's counted pages stand before its files are walked again.
const COUNTED: Duration = Duration::from_secs(60);

/// The access list member that is everyone, in any domain.
pub const EVERYONE: &str = "*:*:*";

/// A drawer without its access list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub name: String,
    pub owner: String,
    pub page_limit: u32,
    pub host: Option<PathBuf>,
    /// How many members its access list has.
    pub entries: usize,
    /// `EVERYONE`'s rights.
    pub everyone: u8,
}

/// One access list entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    pub volume: String,
    pub drawer: String,
    pub member: String,
    pub rights: u8,
}

/// Which access list entries to find.
#[derive(Clone, Debug, Default)]
pub struct Entries {
    /// Part of a member's name; `*` is the character itself, since a
    /// member may be a pattern.
    pub member: String,
    /// Only a member of exactly this name.
    pub exactly: bool,
    /// Only entries with every one of these rights.
    pub rights: u8,
    /// Empty: any volume.
    pub volume: String,
    pub offset: usize,
    pub limit: usize,
}

pub(super) type Counted = HashMap<(String, String), (Instant, u64)>;

impl Volumes {
    /// A volume's drawers in name order, without their access lists.
    pub fn summaries(&self, volume: &str) -> Result<Vec<Summary>> {
        let c = self.db.lock();
        let mut q = c.prepare(
            "SELECT d.name, d.owner, d.page_limit, d.host,
                (SELECT COUNT(*) FROM access a WHERE a.volume = d.volume AND a.drawer = d.name),
                (SELECT a.rights FROM access a WHERE a.volume = d.volume AND a.drawer = d.name AND a.member = ?2)
             FROM drawers d WHERE d.volume = ?1 ORDER BY d.name",
        )?;
        let v = q
            .query_map(params![volume, EVERYONE], |r| {
                Ok(Summary {
                    name: r.get(0)?,
                    owner: r.get(1)?,
                    page_limit: r.get(2)?,
                    host: r.get::<_, Option<String>>(3)?.map(PathBuf::from),
                    entries: usize::try_from(r.get::<_, i64>(4)?).unwrap_or(0),
                    everyone: r.get::<_, Option<u8>>(5)?.unwrap_or(0),
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// How many drawers each volume has, by volume.
    pub fn drawer_counts(&self) -> Result<HashMap<String, usize>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT v.name, (SELECT COUNT(*) FROM drawers d WHERE d.volume = v.name) FROM volumes v")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, usize::try_from(r.get::<_, i64>(1)?).unwrap_or(0))))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// The drawers with a page limit: volume, drawer, limit.
    pub fn limited(&self) -> Result<Vec<(String, String, u32)>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT volume, name, page_limit FROM drawers WHERE page_limit > 0 ORDER BY volume, name")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// `pages`, counted within the last minute: a list of drawers read
    /// every few seconds must not walk every file each time.
    pub fn pages_lately(&self, volume: &str, drawer: &str) -> u64 {
        let key = (volume.to_ascii_lowercase(), drawer.to_ascii_lowercase());
        let counted = || self.counted.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((_, n)) = counted().get(&key).filter(|(at, _)| at.elapsed() < COUNTED) {
            return *n;
        }
        // Not held while the files are walked.
        let n = self.pages(volume, drawer);
        let mut c = counted();
        c.retain(|_, (at, _)| at.elapsed() < COUNTED);
        c.insert(key, (Instant::now(), n));
        n
    }

    /// The access list entries wanted, by volume and drawer, and how many
    /// there are in all.
    pub fn entries(&self, q: &Entries) -> Result<(usize, Vec<Grant>)> {
        let found = "FROM access WHERE (?1 = '' OR (?2 AND member = ?1) OR (NOT ?2 AND instr(lower(member), lower(?1)) > 0)) AND rights & ?3 = ?3 AND (?4 = '' OR volume = ?4)";
        let c = self.db.lock();
        let member = q.member.trim();
        let total = c.query_row(&format!("SELECT COUNT(*) {found}"), params![member, q.exactly, q.rights, q.volume], |r| r.get::<_, i64>(0))?;
        let mut s = c.prepare(&format!("SELECT volume, drawer, member, rights {found} ORDER BY volume, drawer, rowid LIMIT ?5 OFFSET ?6"))?;
        let limit = i64::try_from(q.limit).unwrap_or(i64::MAX);
        let offset = i64::try_from(q.offset).unwrap_or(i64::MAX);
        let v = s
            .query_map(params![member, q.exactly, q.rights, q.volume, limit, offset], |r| Ok(Grant { volume: r.get(0)?, drawer: r.get(1)?, member: r.get(2)?, rights: r.get(3)? }))?
            .collect::<std::result::Result<_, _>>()?;
        Ok((usize::try_from(total).unwrap_or(0), v))
    }

    /// How many access lists name `name` itself, and how many drawers it owns.
    pub fn named(&self, name: &str) -> Result<(usize, usize)> {
        let c = self.db.lock();
        let n = |sql: &str| c.query_row(sql, [name], |r| r.get::<_, i64>(0)).map(|n| usize::try_from(n).unwrap_or(0));
        Ok((n("SELECT COUNT(*) FROM access WHERE member = ?1")?, n("SELECT COUNT(*) FROM drawers WHERE owner = ?1 COLLATE NOCASE")?))
    }

    /// The drawers `name` owns: volume and drawer.
    pub fn owned(&self, name: &str) -> Result<Vec<(String, String)>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT volume, name FROM drawers WHERE owner = ?1 COLLATE NOCASE ORDER BY volume, name")?;
        let v = q.query_map([name], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
}

#[cfg(test)]
mod tests;
