//! The File Service's backups and restores: starting one, one at a time
//! on a volume, following and stopping it, and starting the automatic
//! ones.  `crate::volumes` does the work.

use super::Server;
use crate::chs::Name;
use crate::store::now_unix;
use crate::volumes::{archive_file, BackupParams, Destination, Existing, Increment, Medium, Place, Progress, Restore, State, Stopped, Target, Verdict};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc, Mutex, MutexGuard};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Backup,
    /// Started by the clock, so stopped by it too.
    Automatic,
    Restore,
    /// Copy Container.
    Copy,
}

/// A backup or restore under way.
#[derive(Clone)]
pub struct Run {
    pub target: Target,
    pub kind: Kind,
    pub started: i64,
    pub progress: Arc<Progress>,
}

/// How the last restore started here went.
#[derive(Clone, Debug)]
pub struct Restored {
    pub volume: String,
    pub from: String,
    pub finished: i64,
    pub files: u64,
    /// Why it stopped short, if it did.
    pub problem: Option<String>,
}

#[derive(Default)]
struct Inner {
    running: Vec<Run>,
    restored: Option<Restored>,
    /// Automatic backups that could not start: when, and why.
    refused: HashMap<Target, (i64, String)>,
}

#[derive(Default)]
pub struct Backups(Mutex<Inner>);

impl Backups {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// Holds a volume for one backup or restore.
pub struct Held {
    server: Arc<Server>,
    pub run: Run,
}

impl Drop for Held {
    fn drop(&mut self) {
        self.server.file_backups.lock().running.retain(|r| !Arc::ptr_eq(&r.progress, &self.run.progress));
    }
}

/// The minute of the day a time as typed (`hh:mm`) is.
pub fn minute(t: &str) -> Option<i64> {
    crate::xtime::parse_clock(t).map(|t| i64::from(t / 60))
}

/// Whether an automatic backup may run at `now`, a minute of the day.
fn in_window(p: &BackupParams, now: i64) -> bool {
    match (minute(&p.start), minute(&p.stop)) {
        (Some(a), Some(b)) if a <= b => (a..b).contains(&now),
        (Some(a), Some(b)) => now >= a || now < b,
        (Some(a), None) => now >= a,
        (None, Some(b)) => now < b,
        (None, None) => true,
    }
}

/// The minute of the day here at `now`.
fn minute_of_day(now: i64) -> i64 {
    (now + crate::time::host_utc_offset()).rem_euclid(86_400) / 60
}

/// What stopped a backup at `now`, a minute of the day: an automatic one
/// past its stop time ran out of time.
fn stopped_by(kind: Kind, p: &BackupParams, now: i64) -> &'static str {
    if kind == Kind::Automatic && !in_window(p, now) { "ran out of time before completion" } else { "was cancelled by the user" }
}

/// Whether an automatic backup is due at `now` when the last began at
/// `last`.  One every so many days with a start time keeps to it: days are
/// counted from start time to start time, and one just set waits for the
/// next.
fn due(p: &BackupParams, last: Option<i64>, now: i64) -> bool {
    let since = |t: i64| now - t >= i64::from(p.hours.max(1)) * 3600 - 300;
    match minute(&p.start).filter(|_| p.hours.is_multiple_of(24)) {
        Some(start) => {
            let day = |t: i64| crate::time::day_from(start * 60, t);
            match last.filter(|l| *l >= p.set_on) {
                Some(l) => day(now) - day(l) >= i64::from(p.hours / 24).max(1),
                None => day(now) > day(p.set_on),
            }
        }
        None => last.is_none_or(since),
    }
}

impl Server {
    /// Take a volume for a backup or restore; Err if one is under way.
    pub fn hold_volume(&self, target: Target, kind: Kind) -> Result<Held, String> {
        let server = self.me.upgrade().ok_or("Server is stopping.")?;
        let mut b = self.file_backups.lock();
        if let Some(r) = b.running.iter().find(|r| r.target.volume.eq_ignore_ascii_case(&target.volume)) {
            return Err(match r.kind {
                Kind::Backup | Kind::Automatic => "Backup is already running.",
                Kind::Copy => "A container of this volume is being copied.",
                Kind::Restore => "This volume is being restored.",
            }
            .into());
        }
        let run = Run { target, kind, started: now_unix(), progress: Arc::default() };
        b.running.push(run.clone());
        drop(b);
        Ok(Held { server, run })
    }

    /// The backups and restores under way.
    pub fn file_backups(&self) -> Vec<Run> {
        self.file_backups.lock().running.clone()
    }

    /// Stop Backup: ask what runs on a volume to stop; false if nothing
    /// does.
    pub fn stop_file_backup(&self, volume: &str) -> bool {
        self.file_backups().iter().filter(|r| r.target.volume.eq_ignore_ascii_case(volume)).map(|r| r.progress.stop.store(true, Ordering::Relaxed)).count() > 0
    }

    pub fn last_restore(&self) -> Option<Restored> {
        self.file_backups.lock().restored.clone()
    }

    /// Why the last automatic backup of `target` could not start, if it
    /// could not.
    pub fn backup_refused(&self, target: &Target) -> Option<(i64, String)> {
        self.file_backups.lock().refused.get(target).cloned()
    }

    /// The volume a rigid disk backup goes to: the first (by name) member
    /// of the backup volume group (or the volume named) that is one of
    /// this server's, not `from`, not closed, with the backup file drawer.
    fn backup_volume(&self, from: &str, group: &str, drawer: &str) -> Result<String, String> {
        let here = Name::parse(&self.name(), &Name::default());
        let group = Name::parse(group, &here);
        let mut names: Vec<Name> = self.chs.retrieve_members(&group, crate::chs::property::MEMBERS).map(|(_, m)| m).unwrap_or_else(|_| vec![group.clone()]);
        names.sort_by_key(|n| n.to_string().to_ascii_lowercase());
        let vols = self.fs.volumes().unwrap_or_default();
        for n in names {
            let Some(v) = vols.iter().find(|v| Name::parse(&v.name, &here).same(&n)) else { continue };
            if v.name.eq_ignore_ascii_case(from) || v.state == State::Closed {
                continue;
            }
            if self.fs.drawer(&v.name, drawer).ok().flatten().is_some() {
                return Ok(v.name.clone());
            }
        }
        Err("Backup cancelled.  The backup volume(s) are unavailable.".into())
    }

    /// The archive a path as typed means now, refused inside the File
    /// Service's own folders, which it would be backed up with.
    pub fn archive_for(&self, path: &str) -> Result<std::path::PathBuf, String> {
        let p = archive_file(path, now_unix())?;
        let whole = |p: &std::path::Path| p.canonicalize().ok();
        let dir = p.parent().and_then(whole);
        let served = self.fs.volumes().unwrap_or_default().into_iter().flat_map(|v| {
            let drawers = self.fs.drawers(&v.name).unwrap_or_default();
            drawers.into_iter().map(move |d| self.fs.drawer_dir(&v.name, &d.name))
        });
        for d in served {
            if whole(&d).zip(dir.as_ref()).is_some_and(|(d, dir)| dir.starts_with(d)) {
                return Err("Choose a folder outside the File Service's own file drawers.".into());
            }
        }
        Ok(p)
    }

    fn backup_destination(&self, target: &Target, p: &BackupParams) -> Result<Destination, String> {
        match &p.medium {
            Medium::Archive { path } => self.archive_for(path).map(Destination::Archive),
            Medium::Rigid { group, drawer, user, password } => {
                let volume = self.backup_volume(&target.volume, group, drawer)?;
                if !user.is_empty() {
                    let pw = self.prefix.sealer.open(password).unwrap_or_default();
                    let user = Name::parse(user, &Name::parse(&self.name(), &Name::default()));
                    if self.chs.lookup(&user).is_err() {
                        return Err("Backup cancelled.  The user name is invalid.".into());
                    }
                    if !self.chs.check_password(&user, &String::from_utf8_lossy(&pw)) {
                        return Err("Backup cancelled.  The user password is invalid.".into());
                    }
                }
                Ok(Destination::Drawer { volume, drawer: drawer.clone() })
            }
        }
    }

    /// Start a backup increment in the background; Err says why not.  How
    /// it ended comes on the channel, for whoever waits.
    pub fn start_file_backup(&self, target: &Target, p: &BackupParams, kind: Kind) -> Result<mpsc::Receiver<(Increment, Result<(), Stopped>)>, String> {
        if self.fs.volume(&target.volume).ok().flatten().is_none_or(|v| v.state == State::Closed) {
            return Err(format!("Volume {} is closed.", target.volume));
        }
        let to = self.backup_destination(target, p)?;
        let held = self.hold_volume(target.clone(), kind)?;
        let (done, wait) = mpsc::channel();
        let p = p.clone();
        std::thread::spawn(move || {
            let s = held.server.clone();
            let (i, r) = s.fs.back_up(&held.run.target, &to, p.epoch, p.cycle, &held.run.progress);
            let what = format!("Backup of {}: increment {}", i.target, i.number);
            for path in held.run.progress.unread() {
                s.log_failure("File Service", &format!("{what}: {path} cannot be read and was passed over."));
            }
            match &r {
                Ok(()) => s.log("File Service", &format!("{what} complete, {} files to {to}.", i.files)),
                Err(Stopped::Interrupted) => {
                    let why = stopped_by(kind, &p, minute_of_day(now_unix()));
                    s.log("File Service", &format!("{what} {why}, {} files to {to}.", i.files));
                }
                Err(Stopped::Failed(e)) => s.log_failure("File Service", &format!("{what} failed: {e}")),
            }
            drop(held);
            let _ = done.send((i, r));
        });
        Ok(wait)
    }

    /// Start restoring `container` (everything if empty) onto `volume`
    /// from backups, newest first, in the background; Err says why not.
    pub fn start_file_restore(&self, volume: &str, places: Vec<Place>, from: String, container: &str, existing: Existing) -> Result<(), String> {
        let held = self.hold_volume(Target::volume(volume), Kind::Restore)?;
        self.set_last_restore(None);
        let container = container.to_string();
        std::thread::spawn(move || {
            let r = held.server.restore_held(&held, &places, &from, &container, existing);
            held.server.set_last_restore(Some(r));
        });
        Ok(())
    }

    /// Restore onto a volume that is held, and log how it went.
    pub(super) fn restore_held(&self, held: &Held, places: &[Place], from: &str, container: &str, existing: Existing) -> Restored {
        let volume = &held.run.target.volume;
        let mut restore = Restore::new(&self.fs, volume, container, existing);
        let r = places.iter().try_for_each(|p| restore.from(p, &held.run.progress, &mut |_| Verdict::Restore).map(drop));
        let files = restore.files;
        let problem = r.err().map(|e| e.to_string());
        self.restored(volume, from, files, problem.as_deref());
        Restored { volume: volume.clone(), from: from.into(), finished: now_unix(), files, problem }
    }

    /// Note how a restore went; none as one begins.
    pub(super) fn set_last_restore(&self, r: Option<Restored>) {
        self.file_backups.lock().restored = r;
    }

    /// Note a restore in the log, and serve drawers it brought back.
    pub fn restored(&self, volume: &str, from: &str, files: u64, problem: Option<&str>) {
        match problem {
            None => self.log("File Service", &format!("Restore of {volume}: {files} files from {from}.")),
            Some(e) => self.log_failure("File Service", &format!("Restore of {volume} from {from} ended after {files} files: {e}")),
        }
        self.refresh_services();
    }

    /// Automatic backups: start each when its start time has come and its
    /// frequency has passed since the last; stop it at its stop time.
    pub(super) fn keep_file_backups(&self, now: i64) {
        let today = minute_of_day(now);
        for (target, p) in self.fs.backup_jobs().unwrap_or_default().into_iter().filter(|(_, p)| p.automatic) {
            if !in_window(&p, today) {
                if !p.stop.is_empty() {
                    self.file_backups().iter().filter(|r| r.kind == Kind::Automatic && r.target == target).for_each(|r| r.progress.stop.store(true, Ordering::Relaxed));
                }
                continue;
            }
            let last = self.fs.increments(&target.volume).iter().filter(|i| i.target == target).map(|i| i.started).max();
            // One that cannot start is tried again after an hour.
            let waiting = self.backup_refused(&target).is_some_and(|(at, _)| now - at < 3600);
            let busy = self.file_backups().iter().any(|r| r.target.volume == target.volume);
            if waiting || busy || !due(&p, last, now) {
                continue;
            }
            let r = self.start_file_backup(&target, &p, Kind::Automatic);
            match r {
                Ok(_) => drop(self.file_backups.lock().refused.remove(&target)),
                Err(why) => {
                    self.log_failure("File Service", &format!("Automatic backup of {target} could not start: {why}"));
                    self.file_backups.lock().refused.insert(target, (now, why));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(hours: u32, start: &str, stop: &str) -> BackupParams {
        BackupParams { medium: Medium::Archive { path: "/b.tar.gz".into() }, epoch: None, cycle: 0, automatic: true, start: start.into(), stop: stop.into(), hours, set_on: 0 }
    }

    #[test]
    fn an_automatic_backup_runs_between_its_start_and_stop_times_even_past_midnight() {
        let night = params(24, "22:00", "2:00");
        assert!(in_window(&night, 23 * 60) && in_window(&night, 60) && !in_window(&night, 12 * 60));
        assert!(in_window(&params(24, "2:00", ""), 23 * 60) && !in_window(&params(24, "2:00", ""), 60));
        assert!(in_window(&params(6, "", ""), 0));
    }

    #[test]
    fn an_automatic_backup_stopped_at_its_stop_time_ran_out_of_time() {
        let p = params(24, "22:00", "06:00");
        assert_eq!(stopped_by(Kind::Automatic, &p, 6 * 60), "ran out of time before completion");
        assert_eq!(stopped_by(Kind::Automatic, &p, 5 * 60), "was cancelled by the user");
        assert_eq!(stopped_by(Kind::Backup, &p, 6 * 60), "was cancelled by the user");
    }

    #[test]
    fn a_daily_backup_waits_for_its_start_time_and_goes_back_to_it_after_a_late_one() {
        const HOUR: i64 = 3600;
        // 3:00 of some day, local time.
        let three = 100 * 24 * HOUR + 3 * HOUR - crate::time::host_utc_offset();
        let daily = BackupParams { set_on: three - 6 * HOUR, ..params(24, "3:00", "") };
        assert!(!due(&daily, None, three - 5 * HOUR), "set at 21:00, it waits for 3:00");
        assert!(due(&daily, None, three));
        let late = three + 17 * HOUR;
        assert!(!due(&daily, Some(late), late + HOUR));
        assert!(due(&daily, Some(late), three + 24 * HOUR), "one made late does not move the next");
        assert!(!due(&BackupParams { hours: 48, ..daily.clone() }, Some(three), three + 24 * HOUR));
        // Its time changed, it runs at the next of the new time.
        let moved = BackupParams { start: "22:00".into(), set_on: three + 5 * HOUR, ..daily };
        assert!(!due(&moved, Some(three), three + 6 * HOUR) && due(&moved, Some(three), three + 19 * HOUR));
    }

    #[test]
    fn a_backup_every_six_hours_keeps_its_interval() {
        let often = params(6, "", "");
        assert!(due(&often, None, 0) && due(&often, Some(0), 6 * 3600 - 300) && !due(&often, Some(0), 5 * 3600));
    }
}
