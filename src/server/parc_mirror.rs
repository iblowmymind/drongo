//! Mirror from PARC Archive: fetch files of the museum's archive
//! (`crate::parc`) into the prefix and restore them, one mirror at a time.
//! What was fetched is deleted once all of it is restored, and kept when
//! something went wrong: the same paths then go on where it ended.

use super::file_backups::{Kind, Restored};
use super::Server;
use crate::parc::{self, Entry, Museum, Totals, Wanted};
use crate::store::now_unix;
use crate::volumes::{volume_name_problem, Added, Existing, Progress, State, Stopped, Target, MAX_VOLUMES};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// Where it is in the prefix.
const FOLDER: &str = "parc-mirror";

/// How far a mirror is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Reading the museum's lists.
    Finding,
    Downloading,
    /// The restores are listed with the others (`file_backups`), and how
    /// they went is the last restore's result.  The volume restored to;
    /// none while a backup or restore of it ends first.
    Restoring(Option<String>),
    Ended,
    /// It ended before anything was restored, and why.
    Failed(String),
}

/// The mirror under way, or the last.
pub struct Mirror {
    pub id: u64,
    stage: Mutex<Stage>,
    pub totals: Totals,
    pub progress: Progress,
    /// Cancelled, not ended by the server's stop: the download goes too.
    cancelled: AtomicBool,
}

impl Mirror {
    pub fn stage(&self) -> Stage {
        self.stage.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn at(&self, stage: Stage) {
        *self.stage.lock().unwrap_or_else(PoisonError::into_inner) = stage;
    }

    fn running(&self) -> bool {
        match self.stage() {
            Stage::Finding | Stage::Downloading | Stage::Restoring(_) => true,
            Stage::Ended | Stage::Failed(_) => false,
        }
    }
}

/// The last mirror, if there was one.
#[derive(Default)]
pub struct Mirrors(Mutex<Option<Arc<Mirror>>>);

/// The object part of a volume's name.
fn short(volume: &str) -> &str {
    volume.split(':').next().unwrap_or(volume)
}

/// Two files that would be one on a single volume.
fn clash(files: &[Entry]) -> Option<(&Entry, &Entry)> {
    let mut there: HashMap<_, &Entry> = HashMap::new();
    files.iter().find_map(|e| {
        let lower = |s: &String| s.to_ascii_lowercase();
        let first = there.insert((e.folders.iter().map(lower).collect::<Vec<_>>(), lower(&e.name), e.version), e)?;
        let same = |a: &Entry, b: &Entry| a.records.iter().any(|r| b.records.iter().any(|s| (r.size, r.crc) == (s.size, s.crc)));
        (!same(first, e)).then_some((first, e))
    })
}

impl Server {
    /// Start mirroring `paths` onto `volume`, or each file onto the volume
    /// named as PARC's, made if there is none; its number.  Err says why
    /// not.
    pub fn start_parc_mirror(&self, museum: Arc<dyn Museum>, paths: &str, volume: Option<String>, existing: Existing) -> Result<u64, String> {
        let wanted = Wanted::parse(paths)?;
        let server = self.me.upgrade().ok_or("Server is stopping.")?;
        let mut last = self.parc_mirrors.0.lock().unwrap_or_else(PoisonError::into_inner);
        if last.as_ref().is_some_and(|m| m.running()) {
            return Err("Files of the PARC archive are being mirrored already.".into());
        }
        let id = last.as_ref().map_or(1, |m| m.id + 1);
        let mirror = Arc::new(Mirror { id, stage: Mutex::new(Stage::Finding), totals: Totals::default(), progress: Progress::default(), cancelled: AtomicBool::new(false) });
        *last = Some(mirror.clone());
        drop(last);
        std::thread::spawn(move || {
            let dir = server.prefix.path(FOLDER);
            let r = server.mirror(&*museum, &wanted, volume.as_deref(), existing, &dir, &mirror);
            if mirror.cancelled.load(Ordering::Relaxed) {
                let _ = std::fs::remove_dir_all(&dir);
            }
            mirror.at(match r {
                Ok(()) | Err(Stopped::Interrupted) => Stage::Ended,
                Err(Stopped::Failed(why)) => {
                    server.log_failure("File Service", &format!("Mirror from the PARC archive failed: {why}"));
                    Stage::Failed(why)
                }
            });
        });
        Ok(id)
    }

    pub fn parc_mirror(&self) -> Option<Arc<Mirror>> {
        self.parc_mirrors.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Cancel the mirror under way, whether it still downloads or restores
    /// already, and delete what was fetched; false if there is none.
    pub fn cancel_parc_mirror(&self) -> bool {
        let Some(m) = self.parc_mirror().filter(|m| m.running()) else { return false };
        m.cancelled.store(true, Ordering::Relaxed);
        m.progress.stop.store(true, Ordering::Relaxed);
        if let Stage::Restoring(Some(volume)) = m.stage() {
            self.stop_file_backup(&volume);
        }
        true
    }

    /// End the download, as the server stops; what was fetched stays.
    pub(super) fn end_parc_mirror(&self) {
        if let Some(m) = self.parc_mirror() {
            m.progress.stop.store(true, Ordering::Relaxed);
        }
    }

    fn mirror(&self, museum: &dyn Museum, wanted: &Wanted, volume: Option<&str>, existing: Existing, dir: &Path, mirror: &Mirror) -> Result<(), Stopped> {
        let files = parc::plan(museum, wanted, &mirror.progress)?;
        let to = self.mirrored_to(&files, volume)?;
        mirror.at(Stage::Downloading);
        let missing = parc::download(museum, &files, dir, &mirror.totals, &mirror.progress).map_err(|e| match e {
            Stopped::Interrupted => Stopped::Interrupted,
            Stopped::Failed(why) => Stopped::Failed(format!("{why} What was downloaded is kept in {}.", dir.display())),
        })?;
        mirror.progress.check()?;
        self.set_last_restore(None);

        let chosen = volume.is_some();
        let mut restored = 0;
        let mut problem = missing.first().map(|n| format!("{} of the files could not be downloaded, such as {}.", missing.len(), files[*n].shown()));
        for (from, volume) in to.iter().filter(|(v, _)| parc::place(dir, v).path().is_dir()) {
            mirror.at(Stage::Restoring(None));
            let held = loop {
                match self.hold_volume(Target::volume(volume), Kind::Restore) {
                    Ok(held) => break held,
                    // A backup of it comes first.
                    Err(_) => {
                        mirror.progress.check()?;
                        std::thread::sleep(std::time::Duration::from_millis(200));
                    }
                }
            };
            mirror.at(Stage::Restoring(Some(volume.clone())));
            mirror.progress.check()?;
            // Not before: a mirror that ends earlier leaves no empty volume.
            let made = match if chosen { Ok(Added::Exists) } else { self.fs.create(volume) } {
                Ok(Added::Yes) => true,
                Ok(Added::Exists) => false,
                Ok(Added::Full) => {
                    problem = Some("Volume limit exceeded.".into());
                    break;
                }
                Err(e) => {
                    problem = Some(format!("Volume {} could not be created: {e}.", short(volume)));
                    break;
                }
            };
            let r = self.restore_held(&held, &[parc::place(dir, from)], &format!("[{from}] of the PARC archive"), "", existing);
            if made && r.files > 0 {
                self.log("File Service", &format!("Created volume {volume} for files of the PARC archive."));
            } else if made {
                if let Err(e) = self.delete_volume(volume) {
                    self.log_failure("File Service", &format!("Volume {volume} was left empty: {e}"));
                }
            }
            restored += r.files;
            if let Some(why) = r.problem {
                problem = Some(format!("{}: {why}.", short(volume)));
                break;
            }
        }
        match &mut problem {
            None => std::fs::remove_dir_all(dir)?,
            Some(_) if mirror.cancelled.load(Ordering::Relaxed) => {}
            Some(why) => why.push_str(&format!(" The download is kept in {}.", dir.display())),
        }
        let mut volumes: Vec<&str> = to.values().map(|v| short(v)).collect();
        volumes.dedup();
        self.set_last_restore(Some(Restored { volume: volumes.join(", "), from: "the PARC archive".into(), finished: now_unix(), files: restored, problem }));
        Ok(())
    }

    /// The volume here that each of PARC's goes to, whether it is there or
    /// still to be made.
    fn mirrored_to(&self, files: &[Entry], volume: Option<&str>) -> Result<BTreeMap<String, String>, Stopped> {
        let failed = |why: String| Err(Stopped::Failed(why));
        let mut to = BTreeMap::new();
        let here = self.fs.volumes()?;
        let mut new = 0;
        for e in files {
            if to.contains_key(&e.volume) {
                continue;
            }
            let name = match here.iter().find(|v| volume.map_or_else(|| short(&v.name).eq_ignore_ascii_case(&e.volume), |to| v.name.eq_ignore_ascii_case(to))) {
                Some(v) if v.state == State::Closed => return failed(format!("Volume {} is closed.", short(&v.name))),
                Some(v) => v.name.clone(),
                // The one chosen was there as the mirror started.
                None if volume.is_some() => return failed(format!("There is no volume {} here.", volume.map_or("", short))),
                None => {
                    let name = self.qualify(&e.volume);
                    if let Some(why) = volume_name_problem(&name) {
                        return failed(format!("Volume {} cannot be created: {why}", e.volume));
                    }
                    new += 1;
                    name
                }
            };
            to.insert(e.volume.clone(), name);
        }
        if here.len() + new > MAX_VOLUMES {
            return failed("Volume limit exceeded.".into());
        }
        if let Some((a, b)) = clash(files).filter(|_| volume.is_some()) {
            return failed(format!("{} and {} would be the same file on one volume.", a.shown(), b.shown()));
        }
        Ok(to)
    }
}
