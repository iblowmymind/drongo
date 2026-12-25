//! Looking after one database: checking it, copying it while it is in use,
//! and giving back the space of what was deleted.
//!
//! Rule: guests' calls wait for a database's lock, so nothing here holds it
//! for longer than one small step.  Checks and copies read through a
//! connection of their own, which in WAL mode holds up nobody; what writes
//! goes through the server's own connection, because a second writer makes
//! a transaction that reads before it writes fail (SQLITE_BUSY_SNAPSHOT).

use super::{Db, Error, Result, SCHEMA};
use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// SQLite's `auto_vacuum` = INCREMENTAL: free pages can be given back a few
/// at a time.
const INCREMENTAL: i64 = 2;
/// The pages (4 KB) given back in one step, and the rest between steps for
/// those waiting.
const STEP: i64 = 256;
const REST: Duration = Duration::from_millis(5);
/// The most problems of one database told.
const PROBLEMS: u32 = 3;

fn number(c: &Connection, pragma: &str) -> rusqlite::Result<i64> {
    c.pragma_query_value(None, pragma, |r| r.get(0))
}

/// Let a database give space back a little at a time.  A new one only has
/// to be told.  One with tables already is rebuilt for it, once; if that
/// can't be done now, it is used as it is and rebuilt another time.
pub(super) fn keep_compactable(c: &Connection) -> rusqlite::Result<()> {
    if number(c, "auto_vacuum")? != INCREMENTAL {
        let new = number(c, "page_count")? == 0;
        c.pragma_update(None, "auto_vacuum", INCREMENTAL)?;
        if !new {
            let _ = c.execute_batch("VACUUM;");
        }
    }
    Ok(())
}

/// The schema version a database was written with, if it says.
pub(super) fn schema(c: &Connection) -> rusqlite::Result<Option<i64>> {
    Ok(c.query_row("SELECT value FROM meta WHERE key = 'schema'", [], |r| r.get::<_, String>(0)).optional()?.and_then(|s| s.parse().ok()))
}

/// A connection that only reads the database `path`.
fn reader(path: &Path) -> rusqlite::Result<Connection> {
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    c.create_collation(c"XEROX", crate::xns::xchar::compare)?;
    c.busy_timeout(Duration::from_secs(5))?;
    Ok(c)
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Error {
        match e.sqlite_error_code() {
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => Error::Damaged(e.to_string()),
            _ => Error::Db(e),
        }
    }
}

/// Whether the database `path` is whole, and one this Drongo can use.
pub fn check(path: &Path) -> Result<()> {
    let read = || -> rusqlite::Result<(Vec<String>, Option<i64>)> {
        let c = reader(path)?;
        let found = c.prepare(&format!("PRAGMA integrity_check({PROBLEMS})"))?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok((found, schema(&c)?))
    };
    match read()? {
        (found, _) if found != ["ok"] => Err(Error::Damaged(found.join("; "))),
        (_, Some(v)) if v > SCHEMA => Err(Error::Newer(v)),
        _ => Ok(()),
    }
}

/// Copy the database `from`, in use or not, to the new file `to`: as it is
/// at one moment, without what was deleted from it, and on the disk when
/// this returns.
pub fn copy(from: &Path, to: &Path) -> Result<()> {
    copy_from(&reader(from)?, to)
}

fn copy_from(c: &Connection, to: &Path) -> Result<()> {
    match std::fs::remove_file(to) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        Ok(()) | Err(_) => {}
    }
    c.execute("VACUUM INTO ?1", [to.to_string_lossy()])?;
    // SQLite leaves this to its caller; Windows syncs only a file open for writing.
    std::fs::OpenOptions::new().write(true).open(to)?.sync_all()?;
    Ok(())
}

/// Bring the closed database `path` into its one file, without a write-ahead
/// log beside it.  Err if another program has it open; a damaged one is
/// left as it is.
pub fn release(path: &Path) -> Result<()> {
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    match c.pragma_update_and_check(None, "journal_mode", "DELETE", |r| r.get::<_, String>(0)) {
        Err(e) if matches!(e.sqlite_error_code(), Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)) => Err(Error::Io(std::io::Error::other("another program has the databases open"))),
        Ok(_) | Err(_) => Ok(()),
    }
}

impl Db {
    /// The database's file; none for one in memory.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Copy it to the new file `to`, as [`copy`] does.
    pub fn copy_to(&self, to: &Path) -> Result<()> {
        match &self.path {
            Some(p) => copy(p, to),
            None => copy_from(&self.lock(), to),
        }
    }

    /// Whether a restore put it back from a backup (`crate::maintenance`)
    /// and what goes with it has not been put right yet.  Whoever does that
    /// says so with [`Db::settled`].
    pub fn restored(&self) -> Result<bool> {
        Ok(self.lock().query_row("SELECT 1 FROM meta WHERE key = 'restored'", [], |_| Ok(())).optional()?.is_some())
    }

    pub fn settled(&self) -> Result<()> {
        self.lock().execute("DELETE FROM meta WHERE key = 'restored'", [])?;
        Ok(())
    }

    /// Give the space of deleted rows back to the disk, and empty the
    /// write-ahead log: the bytes given back.  It goes in small steps and
    /// ends early once `stop` is set.
    pub fn compact(&self, stop: &AtomicBool) -> Result<u64> {
        let mut freed = 0;
        while !stop.load(Ordering::Relaxed) {
            {
                let c = self.lock();
                let free = number(&c, "freelist_count")?;
                c.execute_batch(&format!("PRAGMA incremental_vacuum({STEP});"))?;
                let gone = free - number(&c, "freelist_count")?;
                if gone <= 0 {
                    break;
                }
                freed += (gone * number(&c, "page_size")?).unsigned_abs();
            }
            std::thread::sleep(REST);
        }
        self.lock().query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(freed)
    }
}

#[cfg(test)]
mod tests;
