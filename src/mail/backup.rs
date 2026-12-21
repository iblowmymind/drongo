//! Mail Service backups (Set Backup Parameters, Force Backup, automatic
//! backups and the restore): a copy of the database and the message
//! files in a file drawer of a File Service.  The copy is written beside
//! the old one and then takes its place, so a failed backup leaves the
//! last good copy, as the Mail Service booklet says the real one does.

use super::{Result, Store};
use crate::prefix::Error;
use rusqlite::{params, OptionalExtension};
use std::path::Path;

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS backup (
    k TEXT PRIMARY KEY,
    v TEXT NOT NULL
);
";

/// The folder a backup is kept in, inside the drawer.
pub const FOLDER: &str = "Mail Service Backup";

/// Where and when backups go.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parameters {
    pub file_service: String,
    pub drawer: String,
    /// Automatic backups: every `days` days at `hour` (0..24).
    pub automatic: Option<(u8, u8)>,
}

/// How the last backups went (Unix seconds).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub last_success: Option<i64>,
    pub last_attempt: Option<i64>,
    pub failure: Option<String>,
}

impl Store {
    fn get(&self, k: &str) -> Option<String> {
        self.db().lock().query_row("SELECT v FROM backup WHERE k = ?1", [k], |r| r.get(0)).optional().ok().flatten()
    }

    fn put(&self, k: &str, v: Option<&str>) -> Result<()> {
        let c = self.db().lock();
        match v {
            Some(v) => c.execute("INSERT INTO backup (k, v) VALUES (?1, ?2) ON CONFLICT(k) DO UPDATE SET v = ?2", params![k, v])?,
            None => c.execute("DELETE FROM backup WHERE k = ?1", [k])?,
        };
        Ok(())
    }

    pub fn backup_parameters(&self) -> Option<Parameters> {
        let file_service = self.get("file_service")?;
        let drawer = self.get("drawer")?;
        let automatic = self.get("automatic").and_then(|a| {
            let (d, h) = a.split_once(' ')?;
            Some((d.parse().ok()?, h.parse().ok()?))
        });
        Some(Parameters { file_service, drawer, automatic })
    }

    pub fn set_backup_parameters(&self, p: &Parameters) -> Result<()> {
        self.put("file_service", Some(&p.file_service))?;
        self.put("drawer", Some(&p.drawer))?;
        self.put("automatic", p.automatic.map(|(d, h)| format!("{d} {h}")).as_deref())
    }

    pub fn backup_status(&self) -> Status {
        let t = |k| self.get(k).and_then(|v| v.parse().ok());
        Status { last_success: t("last_success"), last_attempt: t("last_attempt"), failure: self.get("failure") }
    }

    /// Whether an automatic backup is due at `now` (local hour `hour`), or
    /// network management asked for one.
    pub fn backup_due(&self, now: i64, hour: u8) -> bool {
        if self.asked.backup.swap(false, std::sync::atomic::Ordering::AcqRel) {
            return true;
        }
        let Some(Parameters { automatic: Some((days, at)), .. }) = self.backup_parameters() else { return false };
        if hour != at {
            return false;
        }
        let since = self.backup_status().last_attempt.map_or(i64::MAX, |t| now - t);
        // Within the hour of the day, once every `days` days.
        since > i64::from(days.max(1)) * 86_400 - 3600
    }

    /// Back up into the drawer folder `drawer`.
    pub fn backup_to(&self, drawer: &Path) -> Result<()> {
        let now = crate::store::now_unix();
        self.put("last_attempt", Some(&now.to_string()))?;
        let r = self.copy_out(drawer);
        match &r {
            Ok(()) => {
                self.put("last_success", Some(&now.to_string()))?;
                self.put("failure", None)?;
            }
            Err(e) => self.put("failure", Some(&e.to_string()))?,
        }
        r
    }

    fn copy_out(&self, drawer: &Path) -> Result<()> {
        if !drawer.is_dir() {
            return Err(Error::Io(std::io::Error::other("File drawer not found.")));
        }
        let new = drawer.join(format!("{FOLDER}.new"));
        let _ = std::fs::remove_dir_all(&new);
        std::fs::create_dir_all(&new)?;
        let db = new.join("config.db");
        self.db().lock().execute("VACUUM INTO ?1", [db.to_string_lossy()])?;
        crate::fs::copy_tree(&self.root().join("msg"), &new.join("msg"))?;
        let done = drawer.join(FOLDER);
        let _ = std::fs::remove_dir_all(&done);
        std::fs::rename(&new, &done)?;
        Ok(())
    }

    /// Put back the database and messages of the backup in `drawer`.
    pub fn restore_from(&self, drawer: &Path) -> Result<()> {
        let from = drawer.join(FOLDER);
        let db = from.join("config.db");
        if !db.is_file() {
            return Err(Error::Io(std::io::Error::other("Backup database not found.")));
        }
        {
            let c = self.db().lock();
            c.execute("ATTACH DATABASE ?1 AS b", [db.to_string_lossy()])?;
            // A backup made before body parts had their own deletions has
            // no table of them.
            let parts = c.query_row("SELECT 1 FROM b.sqlite_master WHERE name = 'deleted_parts'", [], |_| Ok(())).is_ok();
            let parts = if parts { "INSERT INTO deleted_parts SELECT * FROM b.deleted_parts;" } else { "" };
            let r = c.execute_batch(&format!(
                "BEGIN;
                 DELETE FROM forward_queue; DELETE FROM pending_queue; DELETE FROM gateway_queue;
                 DELETE FROM deliveries; DELETE FROM messages; DELETE FROM mailboxes;
                 INSERT INTO mailboxes SELECT * FROM b.mailboxes;
                 INSERT INTO messages SELECT * FROM b.messages;
                 INSERT INTO deliveries SELECT * FROM b.deliveries;
                 {parts}
                 COMMIT;",
            ));
            if r.is_err() {
                let _ = c.execute_batch("ROLLBACK;");
            }
            c.execute("DETACH DATABASE b", [])?;
            r.map_err(|_| Error::Io(std::io::Error::other("Backup database is damaged or in wrong format.")))?;
        }
        let msg = self.root().join("msg");
        let _ = std::fs::remove_dir_all(&msg);
        crate::fs::copy_tree(&from.join("msg"), &msg)?;
        Ok(())
    }
}

