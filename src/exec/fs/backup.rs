//! The File Service's backup commands, as Services 11.0's program
//! (BkTTYExecA2 to D2Impl) and its Backup and Restore Guide (610E09060,
//! chapter 5) have them: Set and Show Backup Parameters, Backup File
//! System, Stop Backup, Show Backup Index, Delete Obsolete Backup
//! Increments, Restore File System, Copy Container and Restore Container.
//! Archive files (.tar.gz) take the place of its floppy disks and tapes, so
//! a path is asked for where it has a disk inserted.  The backup itself is `volumes::backup`.

use super::super::{format, Command, Outcome, Session, Stop};
use super::select_volume;
use crate::chs::Name;
use crate::server::file_backups::Kind;
use crate::volumes::{backup_contents, backup_manifest, BackupParams, Destination, Existing, Found, Increment, Listed, Medium, Place, Progress, Restore, State, Stopped, Target, Verdict, MAX_CYCLE};
use std::path::PathBuf;

pub static COMMANDS: &[Command] = &[
    super::cmd("Backup File System", super::Access::Enabled, backup_file_system),
    super::cmd("Copy Container", super::Access::Enabled, copy_container),
    super::cmd("Delete Obsolete Backup Increments", super::Access::Enabled, delete_obsolete),
    super::cmd("Restore Container", super::Access::Enabled, restore_container),
    super::cmd("Restore File System", super::Access::Enabled, restore_file_system),
    super::cmd("Set Backup Parameters", super::Access::Enabled, set_backup_parameters),
    super::cmd("Show Backup Index", super::Access::Enabled, show_backup_index),
    super::cmd("Show Backup Parameters", super::Access::Enabled, show_backup_parameters),
    super::cmd("Stop Backup", super::Access::Enabled, stop_backup),
];

const ANY: &[State] = &[State::Open, State::Online];
const CANCELLED: &str = "Command cancelled";
const NO_LOG: &str = "Backup increment information for the volume is unavailable.";
const CONTAINER: &str = "Enter full container name, beginning with file drawer name.";
/// Where Show Backup Parameters puts its values.
const VALUES: usize = 28;
/// Where Show Backup Index puts its dates.
const DATES: usize = 50;

fn date(unix: i64) -> String {
    format::pilot_date(unix)
}

fn cancelled(s: &mut Session) -> Outcome {
    s.say(CANCELLED).map_err(Stop::from)
}

fn ask_time(s: &mut Session, prompt: &str, was: &str) -> Result<String, Stop> {
    Ok(s.ask_clock(prompt, was)?.map(|t| format!("{:02}:{:02}", t / 3600, t / 60 % 60)).unwrap_or_default())
}

fn ask_days(s: &mut Session, prompt: &str, range: std::ops::RangeInclusive<u32>, was: Option<u32>) -> Result<u32, Stop> {
    let shown = format!("{prompt} ({} .. {})", range.start(), range.end());
    s.ask_number(&shown, range, was)
}

/// Ask for an archive file to write, until it can be; none if nothing is
/// typed.  The path as typed, and the file it means now.
fn ask_new_archive(s: &mut Session, was: &str) -> Result<Option<(String, PathBuf)>, Stop> {
    loop {
        let path = s.ask_default("Archive path (.tar.gz)", was)?;
        if path.trim().is_empty() {
            return Ok(None);
        }
        match s.server.archive_for(&path) {
            Ok(p) => return Ok(Some((path.trim().to_string(), p))),
            Err(why) => s.say(&why)?,
        }
    }
}

/// Ask for an archive to read; none if nothing is typed.
fn ask_archive(s: &mut Session, prompt: &str) -> Result<Option<Place>, Stop> {
    loop {
        let path = s.ask(prompt)?;
        if path.trim().is_empty() {
            return Ok(None);
        }
        let place = Place::Archive(path.trim().into());
        match backup_manifest(&place) {
            Ok(_) => return Ok(Some(place)),
            Err(e) => s.say(&e.to_string())?,
        }
    }
}

fn choose_medium(s: &mut Session, was: Option<&Medium>) -> Result<Option<usize>, Stop> {
    s.choose_or_none("Select Backup Medium", &Medium::NAMES.map(str::to_string), was.and_then(|m| Medium::NAMES.iter().position(|n| *n == m.name())))
}

/// Ask who the backup file drawer is written as until they can log on;
/// nobody if no name is given.
fn ask_backup_user(s: &mut Session, user: &str, password: Vec<u8>) -> Result<(String, Vec<u8>), Stop> {
    let mut offered = user.to_string();
    loop {
        offered = s.ask_default("User name", &offered)?;
        let typed = s.ask_with("User password", super::super::Echo::Hidden)?;
        if offered.trim().is_empty() {
            return Ok((String::new(), Vec::new()));
        }
        let sealed = if typed.is_empty() { password.clone() } else { s.server.prefix.sealer.seal(typed.as_bytes()) };
        let clear = s.server.prefix.sealer.open(&sealed).unwrap_or_default();
        let name = Name::parse(&offered, &Name::parse(&s.server.name(), &Name::default()));
        if s.server.chs.check_password(&name, &String::from_utf8_lossy(&clear)) {
            return Ok((name.to_string(), sealed));
        }
        s.say("Invalid name and password.\ncontinuing...")?;
    }
}

/// Ask for backup parameters, the current ones offered.  `all` asks for
/// those of an automatic backup too (Set Backup Parameters does; Backup
/// File System, for one run, does not).
fn ask_params(s: &mut Session, was: Option<&BackupParams>, all: bool) -> Result<Option<BackupParams>, Stop> {
    let medium = match choose_medium(s, was.map(|w| &w.medium))? {
        None => return Ok(None),
        Some(0) => {
            let old = match was.map(|w| &w.medium) {
                Some(Medium::Archive { path }) => path.as_str(),
                Some(Medium::Rigid { .. }) | None => "",
            };
            let Some((path, _)) = ask_new_archive(s, old)? else { return Ok(None) };
            Medium::Archive { path }
        }
        Some(_) => {
            let (group, drawer, user, password) = match was.map(|w| w.medium.clone()) {
                Some(Medium::Rigid { group, drawer, user, password }) => (group, drawer, user, password),
                Some(Medium::Archive { .. }) | None => Default::default(),
            };
            let group = s.ask_default("Backup volume group", &group)?;
            let drawer = s.ask_default("Backup file drawer", &drawer)?;
            let (user, password) = ask_backup_user(s, &user, password)?;
            Medium::Rigid { group, drawer, user, password }
        }
    };
    let epoch = loop {
        let epoch = s.ask_date("Backup epoch", was.and_then(|w| w.epoch))?;
        if epoch.is_none_or(|e| e <= crate::store::now_unix()) {
            break epoch;
        }
        s.say("Epoch time may not be later than current time.")?;
    };
    let cycle = ask_days(s, "Days in cycle", 0..=MAX_CYCLE, was.map(|w| w.cycle))?;
    let mut p = BackupParams { medium, epoch, cycle, automatic: false, start: String::new(), stop: String::new(), hours: 24, set_on: 0 };
    if let Some(w) = was {
        (p.start, p.stop, p.hours) = (w.start.clone(), w.stop.clone(), w.hours);
    }
    // With no days in cycle every backup holds everything: none runs by
    // itself.
    if all && cycle > 0 && s.confirm_default("Run backup automatically?", true)? {
        p.automatic = true;
        p.start = ask_time(s, "Start time", &p.start)?;
        p.stop = ask_time(s, "Stop time", &p.stop)?;
        p.hours = ask_days(s, "Frequency", 1..=cycle, was.map(|w| w.hours.div_ceil(24).clamp(1, cycle)))? * 24;
    }
    Ok(Some(p))
}

fn starts(p: Option<&BackupParams>) -> Option<&str> {
    p.filter(|p| p.automatic && !p.start.is_empty()).map(|p| p.start.as_str())
}

fn running(s: &Session, volume: &str) -> bool {
    s.server.file_backups().iter().any(|r| r.kind != Kind::Restore && r.target.volume == volume)
}

fn set_backup_parameters(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let target = Target::volume(&v);
    let was = s.server.fs.backup_params(&target);
    let runs = running(s, &v);
    if runs {
        s.say("Backup is running.")?;
    }
    if let Some(at) = starts(was.as_ref()) {
        s.say(&format!("Automatic Backup is {} to run at: {at}", if runs { "set" } else { "waiting" }))?;
    }
    let Some(p) = ask_params(s, was.as_ref(), true)? else { return Ok(()) };
    if let Err(e) = s.server.fs.set_backup_params(&target, &p) {
        return super::problem(s, &e);
    }
    if let Some(at) = starts(Some(&p)) {
        s.say(&format!("Automatic Backup is set to run at: {at}"))?;
    }
    s.indented(super::DONE).map_err(Stop::from)
}

fn show_backup_parameters(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let Some(p) = s.server.fs.backup_params(&Target::volume(&v)) else { return s.say("Parameters are not set.").map_err(Stop::from) };
    let mut out = format!("Backup parameters for volume  {v}\n");
    let mut line = |label: &str, value: &str| {
        out.push_str(label);
        super::to_column(&mut out, VALUES);
        out.push_str(value);
        out.push('\n');
    };
    line("Backup medium", p.medium.name());
    match &p.medium {
        Medium::Archive { path } => line("Archive path", path),
        Medium::Rigid { group, drawer, user, .. } => {
            line("Backup volume group", group);
            line("Backup file drawer", drawer);
            line("User name", user);
        }
    }
    line("Backup epoch", &p.epoch.map_or_else(|| "(not set)".into(), date));
    line("Days in cycle", &p.cycle.to_string());
    if p.automatic {
        for (label, time) in [("Start time", &p.start), ("Stop time", &p.stop)] {
            if !time.is_empty() {
                line(label, time);
            }
        }
        line("Frequency", &if p.hours.is_multiple_of(24) { (p.hours / 24).to_string() } else { format!("{} hours", p.hours) });
    }
    s.term.put(&out).map_err(Stop::from)
}

fn backup_file_system(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    if running(s, &v) {
        return s.say("Backup is already running.").map_err(Stop::from);
    }
    let target = Target::volume(&v);
    let set = s.server.fs.backup_params(&target);
    if let Some(at) = starts(set.as_ref()) {
        s.say(&format!("Automatic Backup is waiting to run at: {at}"))?;
    }
    let p = match set {
        Some(p) if s.confirm_default("Use parameters that have been set for this volume?", true)? => p,
        was => {
            if was.is_none() {
                s.say("Parameters are not set.")?;
            }
            let Some(p) = ask_params(s, was.as_ref(), false)? else { return Ok(()) };
            p
        }
    };
    s.say("Backup will be started immediately.")?;
    let background = s.confirm("Run in background?")?;
    if s.server.fs.increments(&v).iter().rev().find(|i| i.target == target).is_some_and(|i| !i.complete) {
        s.say("The previous Backup was not complete.")?;
    }
    let from = if background { "FS: " } else { "" };
    s.say(&format!("{from}Backup is starting..."))?;
    let ended = match s.server.start_file_backup(&target, &p, Kind::Backup) {
        Ok(ended) => ended,
        Err(why) => return s.say(&why).map_err(Stop::from),
    };
    if background {
        return Ok(());
    }
    let progress = s.server.file_backups().into_iter().find(|r| r.target == target).map(|r| r.progress);
    let Ok((inc, r)) = ended.recv() else { return cancelled(s) };
    for path in progress.iter().flat_map(|p| p.unread()) {
        s.say(&format!("Warning: Cannot backup file.\n  file:  {path}"))?;
    }
    match r {
        Ok(()) => s.say("Backup completed normally.")?,
        Err(Stopped::Interrupted) => s.say("Backup was cancelled by the user.")?,
        Err(Stopped::Failed(e)) => s.say(&format!("Backup cancelled.  {e}"))?,
    }
    s.say(&format!("Source volume {v}\n{} files to {}", inc.files, medium_of(&inc))).map_err(Stop::from)
}

fn stop_backup(s: &mut Session) -> Outcome {
    let running: Vec<String> = s.server.file_backups().into_iter().filter(|r| r.kind != Kind::Restore).map(|r| r.target.volume).collect();
    if running.is_empty() {
        return s.say("Backup is not running.").map_err(Stop::from);
    }
    let short: Vec<String> = running.iter().map(|v| v.split(':').next().unwrap_or(v).to_string()).collect();
    let Some(i) = s.choose_or_none("Select Volume", &short, Some(0))? else { return Ok(()) };
    s.say("Stopping backup...")?;
    s.server.stop_file_backup(&running[i]);
    Ok(())
}

fn medium_of(i: &Increment) -> String {
    match &i.to {
        Destination::Archive(p) => format!("{} {}", Medium::NAMES[0], p.display()),
        Destination::Drawer { volume, .. } => format!("{} {volume}", Medium::NAMES[1]),
    }
}

fn increment_name(i: &Increment) -> String {
    format!("{} on {}", date(i.started), medium_of(i))
}

fn completeness(i: &Increment) -> &'static str {
    if i.complete { " (complete)" } else { " (incomplete)" }
}

/// The lines of a backup's index (Services 11.0 BkCommand2Impl, entry
/// 37): everything there was, or only what is named as `pattern` with the
/// directory each is in; a file of an earlier increment has no date.
fn index_lines(listed: &[Listed], pattern: &str) -> String {
    let all = pattern == "*";
    let mut out = format!("\n{:51}Last Modified On\n", "");
    let mut found = false;
    for l in listed {
        let (dir, entry) = l.shown.rsplit_once('/').unwrap_or(("", &l.shown));
        if !crate::xns::filing::attributes::matches(pattern.as_bytes(), entry.rsplit_once('!').map_or(entry, |(name, _)| name).as_bytes()) {
            continue;
        }
        found = true;
        if !all && !dir.is_empty() {
            out.push_str(&format!("{dir}/\n"));
        }
        let depth = if all { l.shown.matches('/').count() } else { 1 };
        let start = out.len();
        out.push_str(&format!("{}{entry}{}", "  ".repeat(depth), if l.is_dir { "/" } else { "" }));
        if let Some(modified) = l.modified {
            if out[start..].chars().count() >= DATES {
                out.push('\n');
            }
            super::to_column(&mut out, DATES);
            out.push_str(&date(modified));
        }
        out.push_str(if all { "\n" } else { "\n\n" });
    }
    if found { out } else { "\nFile name not found in this increment\n".into() }
}

fn show_contents(s: &mut Session, place: &Place, pattern: &str) -> Outcome {
    let listed = backup_contents(place);
    if let Ok(Some(m)) = backup_manifest(place) {
        let medium = match place {
            Place::Archive(p) => format!("{} {}", Medium::NAMES[0], p.display()),
            Place::Folder(_) => Medium::NAMES[1].to_string(),
        };
        s.say(&format!("\nSource volume {}\nBackup of {} on {medium}", m.volume, date(m.started)))?;
    }
    match listed {
        Ok(listed) => s.term.put(&index_lines(&listed, pattern)).map_err(Stop::from),
        Err(e) => super::problem(s, &e),
    }
}

fn show_backup_index(s: &mut Session) -> Outcome {
    let which = ["Show Backup increments of a local volume", "Show increment from a specific archive file"].map(str::to_string);
    let Some(which) = s.choose_or_none("Select", &which, Some(0))? else { return Ok(()) };
    if which == 1 {
        let Some(place) = ask_archive(s, "Archive file")? else { return Ok(()) };
        let pattern = s.ask_default("File name", "*")?;
        return show_contents(s, &place, &pattern);
    }
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let mut incs = s.server.fs.increments(&v);
    incs.reverse();
    if incs.is_empty() {
        return s.say(NO_LOG).map_err(Stop::from);
    }
    let lines: Vec<String> = incs.iter().map(|i| format!("{}{}", increment_name(i), completeness(i))).collect();
    let chosen = s.choose_many_as("Show Backup increment of", &lines)?;
    if chosen.is_empty() {
        return Ok(());
    }
    let pattern = s.ask_default("File name", "*")?;
    for n in chosen {
        let i = &incs[n];
        s.say(&format!("\nShow Backup increment of {}\nCreated by incremental Backup{}", increment_name(i), completeness(i)))?;
        let place = s.server.fs.increment_place(i);
        if place.path().exists() {
            show_contents(s, &place, &pattern)?;
        } else {
            s.say("The backup increment information is not available.")?;
        }
    }
    Ok(())
}

fn delete_obsolete(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let mut old = s.server.fs.obsolete_increments(&v);
    old.reverse();
    if old.is_empty() {
        return s.say("No obsolete increments on this volume.").map_err(Stop::from);
    }
    let each = s.confirm_default("Confirm each delete", true)?;
    for i in &old {
        let name = increment_name(i);
        if each {
            if !s.confirm_default(&name, true)? {
                s.say("Not deleted.")?;
                continue;
            }
        } else {
            s.say(&name)?;
        }
        s.say("Deleting...")?;
        match s.server.fs.delete_increment(i) {
            Ok(()) => s.indented(super::DONE)?,
            Err(e) => super::problem(s, &e)?,
        }
    }
    Ok(())
}

/// How a restore goes about its files: whether it asks for each, and
/// whether it says nothing of them.
struct Asked {
    each: bool,
    quiet: bool,
}

impl Asked {
    /// Tell of a file, or ask for it.
    fn about(&self, s: &mut Session, file: Found) -> Result<Verdict, Stop> {
        match file {
            Found::Duplicate(name) => {
                s.say(&format!("Warning: Duplicate file skipped.\n  file:  {name}"))?;
                return Ok(Verdict::Skip);
            }
            Found::File(name) if !self.quiet => s.say(name)?,
            Found::File(_) => {}
        }
        Ok(if !self.each || s.confirm_default("Restore file", true)? { Verdict::Restore } else { Verdict::Skip })
    }
}

/// Restore one increment, telling of or asking for each file; whether to
/// go on.
fn restore_one(s: &mut Session, r: &mut Restore, place: &Place, progress: &Progress, a: &Asked) -> Result<bool, Stop> {
    let mut lost = None;
    let ended = r.from(place, progress, &mut |file| {
        a.about(s, file).unwrap_or_else(|e| {
            lost = Some(e);
            Verdict::Stop
        })
    });
    match (lost, ended) {
        (Some(e), _) => Err(e),
        (None, Ok(go)) => Ok(go),
        (None, Err(e)) => {
            super::problem(s, &e)?;
            Ok(false)
        }
    }
}

/// The time files are restored through: a day alone is the whole of it.
fn ask_through(s: &mut Session) -> Result<i64, Stop> {
    loop {
        let now = crate::store::now_unix();
        let t = s.ask_date("Restore files through date", Some(now))?.unwrap_or(now);
        if t > now {
            s.say("Restore time may not be later than current time.")?;
            continue;
        }
        let midnight = (t + crate::time::host_utc_offset()).rem_euclid(86_400) == 0;
        return Ok(if midnight { t + 86_399 } else { t });
    }
}

/// The increments a restore through `through` goes back over, newest
/// first: from the first made after it, whose files last changed before it
/// are as they were then (Services 11.0 BkStateImpl, entry 15).
fn increments_from<T>(mut newest_first: Vec<T>, started: impl Fn(&T) -> i64, through: i64) -> Vec<T> {
    let after = newest_first.iter().take_while(|i| started(i) > through).count();
    let then = newest_first.get(after).is_some_and(|i| started(i) == through);
    newest_first.drain(..if then { after } else { after.saturating_sub(1) });
    newest_first
}

fn restore(s: &mut Session, container: bool) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let mut inside = String::new();
    if container {
        s.say(&format!("Restoring to volume {}\n{CONTAINER}", v.split(':').next().unwrap_or(&v)))?;
        inside = s.ask_needed("Container", "")?;
    }
    let logged = s.confirm_default("Restore using increment data from this volume?", true)?;
    if logged && !container {
        s.say("Backup information will be retrieved from the volume.")?;
    }
    let through = ask_through(s)?;
    let each = s.confirm_default("Confirm each restore", true)?;
    let quiet = !each && s.confirm_default("Suppress feedback", true)?;
    let a = Asked { each, quiet };
    let server = s.server.clone();
    let held = match server.hold_volume(Target::volume(&v), Kind::Restore) {
        Ok(h) => h,
        Err(why) => return s.say(&why).map_err(Stop::from),
    };
    s.say("Restore backup increments in reverse order.")?;
    let mut r = Restore::new(&server.fs, &v, &inside, Existing::AsOf(through));
    let log = if logged { increments_from(server.fs.increments(&v).into_iter().rev().collect(), |i| i.started, through) } else { Vec::new() };
    let mut places: Vec<(String, Place)> = log.iter().map(|i| (increment_name(i), server.fs.increment_place(i))).collect();
    let mut archives = false;
    if places.is_empty() {
        if logged {
            s.say(NO_LOG)?;
        }
        s.say("Please indicate the Backup source.")?;
        match choose_medium(s, None)? {
            None => return cancelled(s),
            Some(0) => archives = true,
            Some(_) => {
                let volume = s.ask("Backup volume name")?;
                let drawer = s.ask("Backup file drawer")?;
                let volume = server.qualify(&volume);
                let found = increments_from(server.fs.increments_in(&v, &volume, &drawer).into_iter().rev().collect(), |(t, _)| *t, through);
                if found.is_empty() {
                    s.say("No backup data for source volume.")?;
                }
                places = found.into_iter().map(|(t, p)| (format!("{} on {} {volume}", date(t), Medium::NAMES[1]), p)).collect();
            }
        }
    }
    let mut first = true;
    let mut next = places.into_iter();
    let ended = loop {
        let place = if archives {
            let Some(place) = ask_archive(s, "Archive file (RETURN when there are no more)")? else { break true };
            place
        } else {
            let Some((name, place)) = next.next() else { break true };
            if !first {
                s.say("Increment completed, ready for next increment.")?;
            }
            s.say(&format!("Backup increment of {name}"))?;
            first = true;
            if s.confirm_default("Skip this backup increment", false)? {
                continue;
            }
            if !place.path().exists() {
                s.say("The increment was not found.")?;
                if s.confirm_default("Continue with Restore", true)? {
                    continue;
                }
                break false;
            }
            place
        };
        let before = r.found;
        if !restore_one(s, &mut r, &place, &held.run.progress, &a)? {
            break false;
        }
        if container && r.found == before {
            s.say("Container was not found in this increment.")?;
        }
        first = false;
    };
    drop(held);
    server.restored(&v, "the Executive", r.files, None);
    s.say(&format!("{} files restored.", r.files))?;
    if ended { s.indented(super::DONE).map_err(Stop::from) } else { cancelled(s) }
}

fn restore_file_system(s: &mut Session) -> Outcome {
    restore(s, false)
}

fn restore_container(s: &mut Session) -> Outcome {
    restore(s, true)
}

fn copy_container(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    s.say(CONTAINER)?;
    let container = s.ask_needed("Container", "")?;
    let Some((_, to)) = ask_new_archive(s, "")? else { return cancelled(s) };
    let held = match s.server.hold_volume(Target::volume(&v), Kind::Copy) {
        Ok(h) => h,
        Err(why) => return s.say(&why).map_err(Stop::from),
    };
    s.say("Copy Container is starting...")?;
    match s.server.fs.copy_container(&v, &container, &to, &held.run.progress) {
        Ok(Some(n)) => {
            s.server.log("File Service", &format!("{container} on {v} copied to {}, {n} files.", to.display()));
            s.indented(super::DONE).map_err(Stop::from)
        }
        Ok(None) => s.say("File not found.\nCommand cancelled").map_err(Stop::from),
        Err(e) => {
            super::problem(s, &e)?;
            cancelled(s)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{increments_from, index_lines};
    use crate::volumes::Listed;

    #[test]
    fn a_number_sign_in_a_file_name_asked_for_is_any_one_character() {
        let listed = [("Tom!1/Memo1!1", 10), ("Tom!1/Memo12!1", 20)].map(|(n, t)| Listed { shown: n.into(), is_dir: false, modified: Some(t) });
        let out = index_lines(&listed, "memo#");
        assert!(out.contains("Memo1!1") && !out.contains("Memo12"), "{out}");
    }

    #[test]
    fn a_restore_goes_back_from_the_first_increment_made_after_its_date() {
        let from = |through| increments_from(vec![40, 30, 20, 10], |t| *t, through);
        assert_eq!(from(50), [40, 30, 20, 10], "none is later: the newest");
        assert_eq!(from(25), [30, 20, 10]);
        assert_eq!(from(20), [20, 10], "one made at that very time has it all");
        assert_eq!(from(5), [10]);
    }
}
