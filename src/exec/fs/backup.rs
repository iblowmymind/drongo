//! The File Service's backup commands, as the Services 11.0 Backup and
//! Restore Guide (610E09060, chapter 5) shows them: Set and Show Backup
//! Parameters, Backup File System, Stop Backup, Show Backup Index, Delete
//! Obsolete Backup Increments, Restore File System, Copy Container and
//! Restore Container.  Archive files (.tar.gz) take the place of its
//! floppy disks and tapes, so a path is asked for where it has a disk
//! inserted.  The backup itself is `volumes::backup`.

use super::super::{format, Command, Outcome, Session, Stop};
use super::select_volume;
use crate::server::file_backups::{minute, Kind};
use crate::time::{host_utc_offset, DateTime};
use crate::volumes::{backup_manifest, each_in_backup, BackupParams, Destination, Existing, Increment, Medium, Next, Place, Progress, Restore, State, Stopped, Target, Verdict, MAX_CYCLE};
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

fn date(unix: i64) -> String {
    format::date(DateTime::from_unix(unix + host_utc_offset()))
}

/// A date as typed (`25-Apr-85`, `25-Apr-1985 14:00:30`), local time; a
/// year of two digits is from 1970 to 2069.
fn parse_date(s: &str) -> Option<i64> {
    let mut it = s.split_whitespace();
    let mut p = it.next()?.split('-');
    let d: u32 = p.next()?.parse().ok().filter(|d| (1..=31).contains(d))?;
    let mon = p.next().filter(|m| m.len() >= 3)?.to_ascii_lowercase();
    let m = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|x| mon.starts_with(x))? as u32 + 1;
    let y = match p.next()?.parse::<i64>().ok()? {
        y @ 0..70 => 2000 + y,
        y @ 70..100 => 1900 + y,
        y => y,
    };
    let mut seconds = 0;
    if let Some(t) = it.next() {
        let (hm, s) = match t.match_indices(':').nth(1) {
            Some((n, _)) => (&t[..n], t[n + 1..].parse::<i64>().ok().filter(|s| (0..60).contains(s))?),
            None => (t, 0),
        };
        seconds = minute(hm)? * 60 + s;
    }
    Some(crate::store::days_from_civil(y, m, d) * 86_400 + seconds - host_utc_offset())
}

fn ask_date(s: &mut Session, prompt: &str, was: Option<i64>) -> Result<Option<i64>, Stop> {
    loop {
        let t = s.ask_default(prompt, &was.map(date).unwrap_or_default())?;
        if t.trim().is_empty() {
            return Ok(None);
        }
        match parse_date(&t) {
            Some(d) => return Ok(Some(d)),
            None => s.say("Type a date as 25-Apr-85 or 25-Apr-85 14:00.")?,
        }
    }
}

fn ask_time(s: &mut Session, prompt: &str, was: &str) -> Result<String, Stop> {
    loop {
        let t = s.ask_default(prompt, was)?;
        if t.trim().is_empty() || minute(&t).is_some() {
            return Ok(t.trim().to_string());
        }
        s.say("Type a time as hh:mm.")?;
    }
}

fn ask_days(s: &mut Session, prompt: &str, range: std::ops::RangeInclusive<u32>, was: u32) -> Result<u32, Stop> {
    let shown = format!("{prompt} ({} .. {})", range.start(), range.end());
    loop {
        let t = s.ask_default(&shown, &was.to_string())?;
        match t.trim().parse::<u32>() {
            Ok(n) if range.contains(&n) => return Ok(n),
            _ => s.say(&format!("Type a number from {} to {}.", range.start(), range.end()))?,
        }
    }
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

fn choose_medium(s: &mut Session) -> Result<Option<usize>, Stop> {
    s.choose("Select Backup Medium", &Medium::NAMES.map(str::to_string))
}

/// Ask for backup parameters, the current ones offered.  `all` asks for
/// those of an automatic backup too (Set Backup Parameters does; Backup
/// File System, for one run, does not).
fn ask_params(s: &mut Session, was: Option<&BackupParams>, all: bool) -> Result<Option<BackupParams>, Stop> {
    let medium = match choose_medium(s)? {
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
            let (group, drawer, user, mut password) = match was.map(|w| w.medium.clone()) {
                Some(Medium::Rigid { group, drawer, user, password }) => (group, drawer, user, password),
                Some(Medium::Archive { .. }) | None => Default::default(),
            };
            let group = s.ask_default("Backup volume group", &group)?;
            let drawer = s.ask_default("Backup file drawer", &drawer)?;
            let user = s.ask_default("User name", &user)?;
            let pw = s.ask_with("Password", super::super::Echo::Hidden)?;
            if !pw.is_empty() {
                password = s.server.prefix.sealer.seal(pw.as_bytes());
            }
            Medium::Rigid { group, drawer, user, password }
        }
    };
    let epoch = ask_date(s, "Backup epoch", was.and_then(|w| w.epoch))?;
    let cycle = ask_days(s, "Days in cycle", 0..=MAX_CYCLE, was.map_or(7, |w| w.cycle))?;
    let mut p = BackupParams { medium, epoch, cycle, automatic: false, start: String::new(), stop: String::new(), hours: 24, set_on: 0 };
    if let Some(w) = was {
        (p.start, p.stop, p.hours) = (w.start.clone(), w.stop.clone(), w.hours);
    }
    if all {
        p.automatic = s.confirm("Run backup automatically?")?;
        if p.automatic {
            p.start = ask_time(s, "Start time", &p.start)?;
            p.stop = ask_time(s, "Stop time", &p.stop)?;
            let most = if cycle == 0 { MAX_CYCLE } else { cycle };
            p.hours = ask_days(s, "Frequency", 1..=most, p.hours.div_ceil(24).clamp(1, most))? * 24;
            if !p.start.is_empty() {
                s.say(&format!("Automatic Backup is set to run at: {}", p.start))?;
            }
        }
    }
    Ok(Some(p))
}

fn waiting(s: &mut Session, p: Option<&BackupParams>) -> Outcome {
    match p.filter(|p| p.automatic && !p.start.is_empty()) {
        Some(p) => s.say(&format!("Automatic backup is waiting to run at {}", p.start)).map_err(Stop::from),
        None => Ok(()),
    }
}

fn set_backup_parameters(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let target = Target::volume(&v);
    let was = s.server.fs.backup_params(&target);
    waiting(s, was.as_ref())?;
    let Some(p) = ask_params(s, was.as_ref(), true)? else { return Ok(()) };
    match s.server.fs.set_backup_params(&target, &p) {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(e) => super::problem(s, &e),
    }
}

fn show_backup_parameters(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let Some(p) = s.server.fs.backup_params(&Target::volume(&v)) else { return s.say("Backup parameters have not been set for this volume.").map_err(Stop::from) };
    let mut out = format!("Backup medium: {}\n", p.medium.name());
    match &p.medium {
        Medium::Archive { path } => out.push_str(&format!("Archive path: {path}\n")),
        Medium::Rigid { group, drawer, user, .. } => out.push_str(&format!("Backup volume group: {group}\nBackup file drawer: {drawer}\nUser name: {user}\n")),
    }
    out.push_str(&format!("Backup epoch: {}\nDays in cycle: {}\n", p.epoch.map(date).unwrap_or_default(), p.cycle));
    out.push_str(&format!("Run backup automatically: {}\n", if p.automatic { "Yes" } else { "No" }));
    if p.automatic {
        let every = if p.hours % 24 == 0 { (p.hours / 24).to_string() } else { format!("{} hours", p.hours) };
        out.push_str(&format!("Start time: {}\nStop time: {}\nFrequency: {every}\n", p.start, p.stop));
    }
    s.term.put(&out).map_err(Stop::from)
}

fn backup_file_system(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let target = Target::volume(&v);
    let set = s.server.fs.backup_params(&target);
    waiting(s, set.as_ref())?;
    let p = match set {
        Some(p) if s.confirm("Use parameters that have been set for this volume?")? => p,
        was => match ask_params(s, was.as_ref(), false)? {
            Some(p) => p,
            None => return Ok(()),
        },
    };
    s.say("Backup will be started immediately.")?;
    let background = s.confirm("Run in the background?")?;
    s.say("FS: Backup is starting ...")?;
    let ended = match s.server.start_file_backup(&target, &p, Kind::Backup) {
        Ok(ended) => ended,
        Err(why) => return s.say(&why).map_err(Stop::from),
    };
    if background {
        return Ok(());
    }
    let Ok((inc, r)) = ended.recv() else { return s.say("FS: Backup failed.").map_err(Stop::from) };
    match r {
        Ok(()) => s.say(&format!("FS: Backup completed normally.\nFS: Source volume {v}\nFS: {} files to {}", inc.files, inc.to))?,
        Err(Stopped::Interrupted) => s.say(&format!("FS: Backup was cancelled by the user.\nFS: Source volume {v}"))?,
        Err(Stopped::Failed(e)) => s.say(&format!("FS: Backup failed: {e}\nFS: Source volume {v}"))?,
    }
    Ok(())
}

fn stop_backup(s: &mut Session) -> Outcome {
    let running: Vec<String> = s.server.file_backups().into_iter().filter(|r| r.kind != Kind::Restore).map(|r| r.target.volume).collect();
    let v = match running.as_slice() {
        [] => return s.say("Backup is not running.").map_err(Stop::from),
        [one] => one,
        [..] => {
            let Some(i) = s.choose("Select Volume", &running)? else { return Ok(()) };
            &running[i]
        }
    };
    s.say("Stopping backup ...")?;
    s.server.stop_file_backup(v);
    s.say(&format!("FS: Backup was cancelled by the user.\nFS: Source volume {v}")).map_err(Stop::from)
}

fn medium_of(i: &Increment) -> String {
    match &i.to {
        Destination::Archive(p) => format!("archive file {}", p.display()),
        Destination::Drawer { volume, .. } => format!("rigid disk {volume}"),
    }
}

/// List what a backup holds: each file named as `pattern` with when it
/// was last changed, under the directories it is in.
fn show_contents(s: &mut Session, place: &Place, pattern: &str) -> Outcome {
    let mut out = format!("{:<58}Last Modified On\n", "");
    let mut shown: Vec<String> = Vec::new();
    let r: Result<(), std::io::Error> = each_in_backup(place, &mut |e| {
        let names = e.shown();
        let parts: Vec<&str> = names.split('/').collect();
        let Some((file, dirs)) = parts.split_last().filter(|_| !e.is_dir) else { return Ok(Next::Go) };
        if !crate::chs::matches(pattern, file.rsplit_once('!').map_or(file, |(n, _)| n)) {
            return Ok(Next::Go);
        }
        let same = shown.iter().zip(dirs).take_while(|(a, b)| a == b).count();
        for (n, d) in dirs.iter().enumerate().skip(same) {
            out.push_str(&format!("{}{d}\n", "  ".repeat(n)));
        }
        shown = dirs.iter().map(|d| (*d).to_string()).collect();
        out.push_str(&format!("{:<58}{}\n", format!("{}{file}", "  ".repeat(dirs.len())), date(e.modified)));
        Ok(Next::Go)
    });
    s.term.put(&out)?;
    match r {
        Ok(()) => Ok(()),
        Err(e) => super::problem(s, &e),
    }
}

fn show_backup_index(s: &mut Session) -> Outcome {
    let which = ["Show Backup increments of a local volume", "Show increment from a specific archive file"].map(str::to_string);
    let Some(which) = s.choose("Select", &which)? else { return Ok(()) };
    if which == 1 {
        let pattern = s.ask_default("File name", "*")?;
        let Some(place) = ask_archive(s, "Archive file")? else { return Ok(()) };
        if let Ok(Some(m)) = backup_manifest(&place) {
            s.say(&format!("Source volume {}\nBackup of {} on {}", m.volume, date(m.started), place.path().display()))?;
        }
        return show_contents(s, &place, &pattern);
    }
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let incs = s.server.fs.increments(&v);
    if incs.is_empty() {
        return s.say("Backup increment information for the volume is unavailable.").map_err(Stop::from);
    }
    let lines: Vec<String> = incs.iter().map(|i| format!("{} {}{}", date(i.started), medium_of(i), if i.complete { "" } else { " (incomplete)" })).collect();
    s.say("Show Backup increment of")?;
    for n in s.choose_many(&lines)? {
        let i = &incs[n];
        s.say(&format!("Show Backup Increment of {} on {}", date(i.started), medium_of(i)))?;
        match (i.finished, i.problem.is_empty()) {
            (None, _) => s.say("This increment is not complete.")?,
            (Some(_), true) if i.complete => s.say("This increment completed normally.")?,
            (Some(_), _) => s.say(&format!("This increment is not complete: {}", i.problem))?,
        }
        s.say(&format!("Source volume {}", i.target))?;
        let place = s.server.fs.increment_place(i);
        if place.path().exists() {
            show_contents(s, &place, "*")?;
        }
    }
    Ok(())
}

fn delete_obsolete(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let old = s.server.fs.obsolete_increments(&v);
    if old.is_empty() {
        return s.say("No obsolete backup increments.").map_err(Stop::from);
    }
    let each = s.confirm("Confirm each delete")?;
    for i in &old {
        let name = format!("{} on {}", date(i.started), medium_of(i));
        if each && !s.confirm(&name)? {
            s.say("Not deleted.")?;
            continue;
        }
        if !each {
            s.say(&name)?;
        }
        match s.server.fs.delete_increment(i) {
            Ok(()) => s.say("Deleting ... Done")?,
            Err(e) => super::problem(s, &e)?,
        }
    }
    Ok(())
}

/// What a restore puts back: files as it goes, with what they are.
struct Asked {
    each: bool,
    quiet: bool,
}

/// Restore one increment, telling of or asking for each file; whether to
/// go on.
fn restore_one(s: &mut Session, r: &mut Restore, place: &Place, progress: &Progress, a: &Asked) -> Result<bool, Stop> {
    let mut lost = None;
    let ended = r.from(place, progress, &mut |file| {
        if a.each {
            let answer = s.say(file).map_err(Stop::from).and_then(|()| s.confirm("Restore file?"));
            return match answer {
                Ok(true) => Verdict::Restore,
                Ok(false) => Verdict::Skip,
                Err(e) => {
                    lost = Some(e);
                    Verdict::Stop
                }
            };
        }
        match if a.quiet { Ok(()) } else { s.say(file) } {
            Ok(()) => Verdict::Restore,
            Err(e) => {
                lost = Some(e.into());
                Verdict::Stop
            }
        }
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

fn restore(s: &mut Session, container: bool) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let mut inside = String::new();
    if container {
        s.say(&format!("Restoring to volume {v}\nEnter full container name, beginning with file drawer name."))?;
        inside = s.ask("Container")?;
        if inside.trim().is_empty() {
            return Ok(());
        }
    }
    let logged = s.confirm("Restore using increment data from this volume?")?;
    let log = s.server.fs.increments(&v);
    if logged && log.is_empty() {
        return s.say("Backup increment information for the volume is unavailable.").map_err(Stop::from);
    }
    if logged {
        s.say("Backup information will be retrieved from the volume.")?;
    }
    let last = log.iter().map(|i| i.started).max().unwrap_or_else(crate::store::now_unix);
    // A date is shown without its fraction of a second, never earlier.
    let through = ask_date(s, "Restore files through date", Some(last))?.unwrap_or(last);
    let each = s.confirm("Confirm each restore")?;
    let quiet = !each && s.confirm("Suppress feedback")?;
    let a = Asked { each, quiet };
    let server = s.server.clone();
    let held = match server.hold_volume(Target::volume(&v), Kind::Restore) {
        Ok(h) => h,
        Err(why) => return s.say(&why).map_err(Stop::from),
    };
    s.say("Restore backup increments in reverse order.")?;
    let mut r = Restore::new(&server.fs, &v, &inside, Existing::KeepNewer);
    let mut places: Vec<(String, Place)> = Vec::new();
    let mut archives = false;
    if logged {
        places = log.iter().rev().filter(|i| i.started <= through && i.files > 0).map(|i| (format!("{} on {}", date(i.started), medium_of(i)), server.fs.increment_place(i))).collect();
    } else {
        s.say("Please indicate the Backup source.")?;
        match choose_medium(s)? {
            None => return Ok(()),
            Some(0) => archives = true,
            Some(_) => {
                let volume = s.ask("Backup volume name")?;
                let drawer = s.ask("Backup file drawer")?;
                let volume = server.qualify(&volume);
                let found = server.fs.increments_in(&v, &volume, &drawer);
                if found.is_empty() {
                    s.say("No backup increments of this volume are there.")?;
                }
                places = found.into_iter().rev().filter(|(t, _)| *t <= through).map(|(t, p)| (format!("{} on rigid disk {volume}", date(t)), p)).collect();
            }
        }
    }
    let count = places.len();
    for (n, (name, place)) in places.into_iter().enumerate() {
        s.say(&format!("Backup increment of {name}"))?;
        if !place.path().exists() {
            s.say("This increment is not there.")?;
            continue;
        }
        if s.confirm("Skip this backup increment")? {
            continue;
        }
        if !restore_one(s, &mut r, &place, &held.run.progress, &a)? {
            break;
        }
        if n + 1 < count {
            s.say("Increment completed, ready for next increment.")?;
        }
    }
    while let Some(place) = if archives { ask_archive(s, "Archive file (RETURN when there are no more)")? } else { None } {
        if backup_manifest(&place).ok().flatten().is_some_and(|m| m.started > through) {
            s.say("This increment is later than the date given.")?;
            continue;
        }
        if !restore_one(s, &mut r, &place, &held.run.progress, &a)? {
            break;
        }
        s.say("Increment completed, ready for next increment.")?;
    }
    drop(held);
    let files = r.files;
    if files == 0 && container {
        s.say("Container was not found, or is already as it was backed up.")?;
    }
    server.restored(&v, "the Executive", files, None);
    s.say(&format!("{files} files restored.\nDone.")).map_err(Stop::from)
}

fn restore_file_system(s: &mut Session) -> Outcome {
    restore(s, false)
}

fn restore_container(s: &mut Session) -> Outcome {
    restore(s, true)
}

fn copy_container(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    s.say("Enter full container name, beginning with file drawer name.")?;
    let container = s.ask("Container")?;
    if container.trim().is_empty() {
        return Ok(());
    }
    let Some((_, to)) = ask_new_archive(s, "")? else { return Ok(()) };
    let held = match s.server.hold_volume(Target::volume(&v), Kind::Copy) {
        Ok(h) => h,
        Err(why) => return s.say(&why).map_err(Stop::from),
    };
    s.say("Copy Container is starting...")?;
    match s.server.fs.copy_container(&v, &container, &to, &held.run.progress) {
        Ok(Some(n)) => {
            s.server.log("File Service", &format!("{container} on {v} copied to {}, {n} files.", to.display()));
            s.say("Done.").map_err(Stop::from)
        }
        Ok(None) => s.say("Container was not found.").map_err(Stop::from),
        Err(e) => super::problem(s, &e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_date_is_read_back_as_it_is_shown() {
        for t in [1_798_000_123, 552_000_000] {
            assert_eq!(parse_date(&date(t)), Some(t), "{}", date(t));
        }
        assert!(parse_date("31-Foo-85").is_none() && parse_date("1-Jan-85 25:00").is_none());
    }
}
