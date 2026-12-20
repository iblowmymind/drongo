//! The File Service's incremental backup, as the File Service 10.0
//! booklet describes it: each volume has backup parameters (medium,
//! backup volume group, backup file drawer, backup user, epoch, days in
//! cycle, automatic start and stop times and frequency); each run makes
//! a backup increment holding every file new or changed since it was
//! last backed up, or not backed up for a cycle, or none older than the
//! epoch; the increments log says what each increment holds and where
//! it is; obsolete increments (a cycle older than the latest complete
//! one) can be deleted; files are restored from the increments, newest
//! first.
//!
//! An increment is a folder `<volume> Increment <n>` in the backup file
//! drawer, holding `Index` (one line a file: its path in the volume and
//! its size) and `Data/<drawer>/<path>`, each directory's sidecar with
//! it, so Filing attributes come back on restore.

use super::{Result, Volumes};
use crate::xns::filing::tree::SIDECAR;
use rusqlite::{params, OptionalExtension};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS backup_params (
    volume TEXT PRIMARY KEY COLLATE NOCASE,
    medium TEXT NOT NULL,
    vgroup TEXT NOT NULL,
    drawer TEXT NOT NULL,
    user TEXT NOT NULL,
    password BLOB,
    epoch INTEGER,
    cycle INTEGER NOT NULL,
    automatic INTEGER NOT NULL,
    start TEXT NOT NULL,
    stop TEXT NOT NULL,
    frequency INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS backup_increments (
    id INTEGER PRIMARY KEY,
    volume TEXT NOT NULL COLLATE NOCASE,
    number INTEGER NOT NULL,
    started INTEGER NOT NULL,
    finished INTEGER,
    complete INTEGER NOT NULL,
    backup_volume TEXT NOT NULL,
    drawer TEXT NOT NULL,
    files INTEGER NOT NULL,
    bytes INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS backup_marks (
    volume TEXT NOT NULL COLLATE NOCASE,
    path TEXT NOT NULL,
    backed_up_on INTEGER NOT NULL,
    PRIMARY KEY (volume, path)
);
";

/// The backup media a File Service offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medium {
    Floppy,
    Rigid,
}

impl Medium {
    pub const ALL: [Medium; 2] = [Medium::Floppy, Medium::Rigid];

    pub fn text(self) -> &'static str {
        match self {
            Medium::Floppy => "Floppy disk",
            Medium::Rigid => "Rigid disk",
        }
    }

    fn parse(s: &str) -> Medium {
        if s == Medium::Floppy.text() { Medium::Floppy } else { Medium::Rigid }
    }
}

/// A volume's backup parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Params {
    pub medium: Medium,
    /// The backup volume group (a Clearinghouse group of volumes), or a
    /// volume's own name.
    pub group: String,
    pub drawer: String,
    pub user: String,
    /// Sealed with the prefix key.
    pub password: Vec<u8>,
    /// Files not changed since then are not backed up (Unix seconds).
    pub epoch: Option<i64>,
    pub cycle: u32,
    pub automatic: bool,
    /// `hh:mm`, local time.
    pub start: String,
    pub stop: String,
    pub frequency: u32,
}

impl Default for Params {
    fn default() -> Params {
        Params {
            medium: Medium::Rigid,
            group: String::new(),
            drawer: "FSBackup".into(),
            user: String::new(),
            password: Vec::new(),
            epoch: None,
            cycle: 7,
            automatic: false,
            start: String::new(),
            stop: String::new(),
            frequency: 1,
        }
    }
}

/// One backup increment, as the increments log keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Increment {
    pub id: i64,
    pub volume: String,
    pub number: u32,
    pub started: i64,
    pub finished: Option<i64>,
    pub complete: bool,
    pub backup_volume: String,
    pub drawer: String,
    pub files: u64,
    pub bytes: u64,
}

/// Why a backup stopped short.
#[derive(Debug)]
pub enum Stopped {
    /// Stop Backup, or the stop time.
    Interrupted,
    Failed(String),
}

impl From<std::io::Error> for Stopped {
    fn from(e: std::io::Error) -> Stopped {
        Stopped::Failed(e.to_string())
    }
}

impl From<crate::prefix::Error> for Stopped {
    fn from(e: crate::prefix::Error) -> Stopped {
        Stopped::Failed(e.to_string())
    }
}

/// The most files one increment or one restore takes, and the deepest
/// directory followed.
const MAX_FILES: usize = 200_000;
const MAX_DEPTH: usize = 64;

fn increment_dir_name(volume: &str, number: u32) -> String {
    format!("{} Increment {number}", crate::xns::filing::tree::host_name(volume.split(':').next().unwrap_or(volume).as_bytes()))
}

impl Volumes {
    pub fn backup_params(&self, volume: &str) -> Option<Params> {
        let c = self.db.lock();
        c.query_row(
            "SELECT medium, vgroup, drawer, user, password, epoch, cycle, automatic, start, stop, frequency FROM backup_params WHERE volume = ?1",
            [volume],
            |r| {
                Ok(Params {
                    medium: Medium::parse(&r.get::<_, String>(0)?),
                    group: r.get(1)?,
                    drawer: r.get(2)?,
                    user: r.get(3)?,
                    password: r.get::<_, Option<Vec<u8>>>(4)?.unwrap_or_default(),
                    epoch: r.get(5)?,
                    cycle: r.get(6)?,
                    automatic: r.get::<_, i64>(7)? != 0,
                    start: r.get(8)?,
                    stop: r.get(9)?,
                    frequency: r.get(10)?,
                })
            },
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn set_backup_params(&self, volume: &str, p: &Params) -> Result<()> {
        self.db.lock().execute(
            "INSERT OR REPLACE INTO backup_params (volume, medium, vgroup, drawer, user, password, epoch, cycle, automatic, start, stop, frequency) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![volume, p.medium.text(), p.group, p.drawer, p.user, p.password, p.epoch, p.cycle, i64::from(p.automatic), p.start, p.stop, p.frequency],
        )?;
        Ok(())
    }

    /// The increments log of a volume (every volume's if empty), oldest
    /// first.
    pub fn increments(&self, volume: &str) -> Vec<Increment> {
        let c = self.db.lock();
        let Ok(mut q) = c.prepare(
            "SELECT id, volume, number, started, finished, complete, backup_volume, drawer, files, bytes FROM backup_increments WHERE ?1 = '' OR volume = ?1 ORDER BY started, id",
        ) else {
            return Vec::new();
        };
        q.query_map([volume], |r| {
            Ok(Increment {
                id: r.get(0)?,
                volume: r.get(1)?,
                number: r.get(2)?,
                started: r.get(3)?,
                finished: r.get(4)?,
                complete: r.get::<_, i64>(5)? != 0,
                backup_volume: r.get(6)?,
                drawer: r.get(7)?,
                files: r.get::<_, i64>(8)? as u64,
                bytes: r.get::<_, i64>(9)? as u64,
            })
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    }

    /// Where an increment's folder is.
    pub fn increment_dir(&self, i: &Increment) -> PathBuf {
        self.drawer_dir(&i.backup_volume, &i.drawer).join(increment_dir_name(&i.volume, i.number))
    }

    /// The files an increment holds: their paths in the volume and sizes.
    pub fn increment_index(&self, i: &Increment) -> Vec<(String, u64)> {
        let text = super::read_log(&self.increment_dir(i).join("Index")).unwrap_or_default();
        text.lines().filter_map(|l| l.rsplit_once('\t').and_then(|(p, n)| Some((p.to_string(), n.parse().ok()?)))).collect()
    }

    /// Run one backup increment of `volume` into `drawer` on the volume
    /// `to`: every file changed since its last backup, or not backed up
    /// for `cycle` days, and none unchanged since `epoch`.  `stop` ends it
    /// early (the increment is then incomplete).  The increment's log
    /// entry, complete or not, and why it stopped short if it did.
    pub fn back_up(&self, volume: &str, to: &str, drawer: &str, epoch: Option<i64>, cycle: u32, stop: &AtomicBool) -> (Increment, std::result::Result<(), Stopped>) {
        let started = crate::store::now_unix();
        let number = self.increments(volume).iter().map(|i| i.number).max().unwrap_or(0) + 1;
        let mut inc = Increment { id: 0, volume: volume.into(), number, started, finished: None, complete: false, backup_volume: to.into(), drawer: drawer.into(), files: 0, bytes: 0 };
        let r = (|| -> std::result::Result<(), Stopped> {
            {
                let c = self.db.lock();
                c.execute(
                    "INSERT INTO backup_increments (volume, number, started, complete, backup_volume, drawer, files, bytes) VALUES (?1, ?2, ?3, 0, ?4, ?5, 0, 0)",
                    params![volume, number, started, to, drawer],
                )
                .map_err(crate::prefix::Error::from)?;
                inc.id = c.last_insert_rowid();
            }
            let dir = self.increment_dir(&inc);
            std::fs::create_dir_all(dir.join("Data"))?;
            let mut index = String::new();
            let due = |path: &str, mtime: i64| -> bool {
                if epoch.is_some_and(|e| mtime <= e) {
                    return false;
                }
                match self.backed_up_on(volume, path) {
                    None => true,
                    Some(b) => mtime > b || started - b >= i64::from(cycle) * 86_400,
                }
            };
            let mut files = Vec::new();
            for d in self.drawers(volume)? {
                collect(&self.drawer_dir(volume, &d.name), &d.name, 0, &mut files);
            }
            for (path, src) in files {
                if stop.load(Ordering::Relaxed) {
                    return Err(Stopped::Interrupted);
                }
                let md = std::fs::metadata(&src)?;
                let mtime = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
                if !due(&path, mtime) {
                    continue;
                }
                let dst = dir.join("Data").join(&path);
                if let Some(p) = dst.parent() {
                    std::fs::create_dir_all(p)?;
                    if let Some(side) = src.parent().map(|p| p.join(SIDECAR)).filter(|s| s.is_file()) {
                        std::fs::copy(side, p.join(SIDECAR))?;
                    }
                }
                inc.bytes += std::fs::copy(&src, &dst)?;
                inc.files += 1;
                index.push_str(&format!("{path}\t{}\n", md.len()));
                self.db
                    .lock()
                    .execute("INSERT OR REPLACE INTO backup_marks (volume, path, backed_up_on) VALUES (?1, ?2, ?3)", params![volume, path, started])
                    .map_err(crate::prefix::Error::from)?;
            }
            crate::fs::write_atomic(&dir.join("Index"), index.as_bytes())?;
            Ok(())
        })();
        let finished = crate::store::now_unix();
        inc.finished = Some(finished);
        inc.complete = r.is_ok();
        let _ = self.db.lock().execute(
            "UPDATE backup_increments SET finished = ?2, complete = ?3, files = ?4, bytes = ?5 WHERE id = ?1",
            params![inc.id, finished, i64::from(inc.complete), inc.files as i64, inc.bytes as i64],
        );
        (inc, r)
    }

    fn backed_up_on(&self, volume: &str, path: &str) -> Option<i64> {
        self.db.lock().query_row("SELECT backed_up_on FROM backup_marks WHERE volume = ?1 AND path = ?2", params![volume, path], |r| r.get(0)).optional().ok().flatten()
    }

    /// Delete Obsolete Backup Increments: those started a cycle or more
    /// before the latest complete increment.  The ones deleted.
    pub fn delete_obsolete_increments(&self, volume: &str, cycle: u32) -> Result<Vec<Increment>> {
        let all = self.increments(volume);
        let Some(latest) = all.iter().filter(|i| i.complete).map(|i| i.started).max() else { return Ok(Vec::new()) };
        let limit = latest - i64::from(cycle) * 86_400;
        let old: Vec<Increment> = all.into_iter().filter(|i| i.started <= limit).collect();
        for i in &old {
            let d = self.increment_dir(i);
            if d.exists() {
                std::fs::remove_dir_all(d)?;
            }
            self.db.lock().execute("DELETE FROM backup_increments WHERE id = ?1", [i.id])?;
        }
        Ok(old)
    }

    /// Restore what is under `container` (a path in the volume such as
    /// `Drawer/Folder`; empty for everything) from the increments of
    /// `volume`, newest first: each file not yet restored by this run is
    /// put back if it is missing or older on the volume.  The files
    /// restored.
    pub fn restore(&self, volume: &str, container: &str) -> Result<Vec<String>> {
        let want = container.trim().trim_matches('/');
        let mut done: Vec<String> = Vec::new();
        let mut restored = Vec::new();
        for inc in self.increments(volume).into_iter().rev() {
            let data = self.increment_dir(&inc).join("Data");
            for (path, _) in self.increment_index(&inc) {
                let inside = want.is_empty() || path.eq_ignore_ascii_case(want) || path.to_ascii_lowercase().starts_with(&format!("{}/", want.to_ascii_lowercase()));
                if !inside || done.iter().any(|d| d == &path) || done.len() >= MAX_FILES {
                    continue;
                }
                done.push(path.clone());
                let Some((drawer, rel)) = path.split_once('/') else { continue };
                if self.drawer(volume, drawer)?.is_none() {
                    self.add_drawer(volume, drawer, "", 0)?;
                }
                let dst = self.drawer_dir(volume, drawer).join(rel);
                let src = data.join(&path);
                let newer = |a: &Path, b: &Path| {
                    let t = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
                    t(a) > t(b)
                };
                if !dst.exists() || newer(&src, &dst) {
                    if let Some(p) = dst.parent() {
                        std::fs::create_dir_all(p)?;
                        let side = src.parent().map(|p| p.join(SIDECAR)).filter(|s| s.is_file());
                        if let Some(side) = side.filter(|_| !p.join(SIDECAR).exists()) {
                            std::fs::copy(side, p.join(SIDECAR))?;
                        }
                    }
                    std::fs::copy(&src, &dst)?;
                    restored.push(path);
                }
            }
        }
        Ok(restored)
    }
}

/// Every file under `dir`, with its path in the volume (`drawer/...`).
fn collect(dir: &Path, path: &str, depth: usize, out: &mut Vec<(String, PathBuf)>) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().filter(|e| !crate::xns::filing::tree::is_clutter(&e.file_name().to_string_lossy())).collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for e in entries {
        let p = format!("{path}/{}", e.file_name().to_string_lossy());
        if e.path().is_dir() {
            collect(&e.path(), &p, depth + 1, out);
        } else if out.len() < MAX_FILES {
            out.push((p, e.path()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn increments_a_cycle_older_than_the_latest_complete_one_are_obsolete() {
        let d = std::env::temp_dir().join(format!("drongo-backup-obsolete-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let v = Volumes::open(&d).unwrap();
        v.create("A:D:O").unwrap();
        v.create("B:D:O").unwrap();
        v.add_drawer("B:D:O", "FSBackup", "", 0).unwrap();
        let stop = AtomicBool::new(false);
        for _ in 0..3 {
            v.back_up("A:D:O", "B:D:O", "FSBackup", None, 7, &stop).1.unwrap();
        }
        // Increment 1 is 10 days old, 2 is 7: both a cycle before 3.
        let now = crate::store::now_unix();
        for (n, days) in [(1, 10), (2, 7)] {
            v.db.lock().execute("UPDATE backup_increments SET started = ?2 WHERE number = ?1", params![n, now - days * 86_400]).unwrap();
        }
        let gone: Vec<u32> = v.delete_obsolete_increments("A:D:O", 7).unwrap().iter().map(|i| i.number).collect();
        assert_eq!(gone, vec![1, 2]);
        assert_eq!(v.increments("A:D:O").len(), 1);
        assert!(!v.drawer_dir("B:D:O", "FSBackup").join("A Increment 1").exists());
    }
}
