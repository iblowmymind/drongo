//! The File Service's backup commands (File Service 10.0 booklet,
//! "Backing up and restoring"): Set and Show Backup Parameters, Backup
//! File System, Stop Backup, Show Backup Index, Delete Obsolete Backup
//! Increments, Restore File System and Restore Container.  Copy
//! Container writes a floppy, which Drongo's drive cannot.  The backup
//! itself is `volumes::backup`.

use super::super::{format, Command, Outcome, Session, Stop};
use super::select_volume;
use crate::volumes::{BackupParams, Medium, State};
use crate::time::{host_utc_offset, DateTime};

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

/// A date as typed (`25-Apr-85`, `25-Apr-85 14:00`), local time.
fn parse_date(s: &str) -> Option<i64> {
    let mut it = s.split_whitespace();
    let dmy = it.next()?;
    let hm = it.next().unwrap_or("0:00");
    let mut p = dmy.split('-');
    let d: u32 = p.next()?.parse().ok()?;
    let mon = p.next()?.to_ascii_lowercase();
    let m = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"].iter().position(|x| mon.starts_with(x))? as u32 + 1;
    let mut y: i64 = p.next()?.parse().ok()?;
    if y < 100 {
        y += 1900;
    }
    let mut t = hm.split(':');
    let h: i64 = t.next()?.parse().ok()?;
    let min: i64 = t.next().unwrap_or("0").parse().ok()?;
    if !(1..=31).contains(&d) || !(0..24).contains(&h) || !(0..60).contains(&min) {
        return None;
    }
    Some(crate::store::days_from_civil(y, m, d) * 86_400 + h * 3600 + min * 60 - host_utc_offset())
}

fn ask_time(s: &mut Session, prompt: &str, was: &str) -> Result<String, Stop> {
    loop {
        let t = s.ask_default(prompt, was)?;
        let ok = t.is_empty() || t.split_once(':').is_some_and(|(h, m)| h.trim().parse::<u8>().is_ok_and(|h| h < 24) && m.trim().parse::<u8>().is_ok_and(|m| m < 60));
        if ok {
            return Ok(t.trim().to_string());
        }
        s.say("Type a time as hh:mm.")?;
    }
}

fn ask_days(s: &mut Session, prompt: &str, was: u32) -> Result<u32, Stop> {
    loop {
        let t = s.ask_default(prompt, &was.to_string())?;
        match t.trim().parse::<u32>() {
            Ok(n) if (1..=366).contains(&n) => return Ok(n),
            _ => s.say("Type a number from 1 to 366.")?,
        }
    }
}

/// Ask for backup parameters, the current ones offered.  `all` asks for
/// those of an automatic backup too (Set Backup Parameters does; Backup
/// File System, for one run, does not).
fn ask_params(s: &mut Session, was: &BackupParams, all: bool) -> Result<Option<BackupParams>, Stop> {
    let media: Vec<String> = Medium::ALL.iter().map(|m| m.text().to_string()).collect();
    let Some(m) = s.choose("Backup medium", &media)? else { return Ok(None) };
    let mut p = was.clone();
    p.medium = Medium::ALL[m];
    if p.medium == Medium::Rigid {
        p.group = s.ask_default("Backup volume group", &was.group)?;
        p.drawer = s.ask_default("Backup file drawer", &was.drawer)?;
        if all {
            p.user = s.ask_default("User name", &was.user)?;
            let pw = s.ask_with("Password", super::super::Echo::Hidden)?;
            if !pw.is_empty() {
                p.password = s.server.prefix.sealer.seal(pw.as_bytes());
            }
        }
    }
    let epoch = loop {
        let t = s.ask_default("Backup epoch", &was.epoch.map(date).unwrap_or_default())?;
        if t.trim().is_empty() {
            break None;
        }
        match parse_date(&t) {
            Some(e) => break Some(e),
            None => s.say("Type a date as 25-Apr-85 or 25-Apr-85 14:00.")?,
        }
    };
    p.epoch = epoch;
    p.cycle = ask_days(s, "Days in cycle", was.cycle)?;
    if all && p.medium == Medium::Rigid {
        p.automatic = s.confirm("Run backup automatically?")?;
        if p.automatic {
            p.start = ask_time(s, "Start time", &was.start)?;
            p.stop = ask_time(s, "Stop time", &was.stop)?;
            p.frequency = ask_days(s, "Frequency", was.frequency)?;
        }
    }
    Ok(Some(p))
}

fn set_backup_parameters(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let was = s.server.fs.backup_params(&v).unwrap_or_default();
    let Some(p) = ask_params(s, &was, true)? else { return Ok(()) };
    match s.server.fs.set_backup_params(&v, &p) {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(e) => super::problem(s, &e),
    }
}

fn show_backup_parameters(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let Some(p) = s.server.fs.backup_params(&v) else { return s.say("Backup parameters have not been set for this volume.").map_err(Stop::from) };
    let mut out = format!("Backup medium: {}\n", p.medium.text());
    if p.medium == Medium::Rigid {
        out.push_str(&format!("Backup volume group: {}\nBackup file drawer: {}\nUser name: {}\n", p.group, p.drawer, p.user));
    }
    out.push_str(&format!("Backup epoch: {}\nDays in cycle: {}\n", p.epoch.map(date).unwrap_or_default(), p.cycle));
    if p.medium == Medium::Rigid {
        out.push_str(&format!("Run backup automatically: {}\n", if p.automatic { "Yes" } else { "No" }));
        if p.automatic {
            out.push_str(&format!("Start time: {}\nStop time: {}\nFrequency: {}\n", p.start, p.stop, p.frequency));
        }
    }
    s.term.put(&out).map_err(Stop::from)
}

fn backup_file_system(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let set = s.server.fs.backup_params(&v);
    let p = match set {
        Some(p) if s.confirm("Use parameters that have been set for this volume?")? => p,
        was => match ask_params(s, &was.unwrap_or_default(), false)? {
            Some(p) => p,
            None => return Ok(()),
        },
    };
    match s.server.start_file_backup(&v, &p) {
        Ok(()) => s.say(&format!("Backup of {v} started.")).map_err(Stop::from),
        Err(why) => s.say(why).map_err(Stop::from),
    }
}

fn stop_backup(s: &mut Session) -> Outcome {
    let running = s.server.file_backups();
    let v = match running.len() {
        0 => return s.say("No backup is running.").map_err(Stop::from),
        1 => running[0].clone(),
        _ => {
            let Some(i) = s.choose("Select Volume", &running)? else { return Ok(()) };
            running[i].clone()
        }
    };
    s.server.stop_file_backup(&v);
    s.say(&format!("Backup of {v} will stop.")).map_err(Stop::from)
}

fn show_backup_index(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let incs = s.server.fs.increments(&v);
    if incs.is_empty() {
        return s.say("No backup increments.").map_err(Stop::from);
    }
    let lines: Vec<String> = incs
        .iter()
        .map(|i| format!("Increment {}  {}  {}  {} files, {} pages  on {} <{}>", i.number, date(i.started), if i.complete { "complete" } else { "incomplete" }, i.files, i.bytes.div_ceil(512), i.backup_volume, i.drawer))
        .collect();
    while let Some(n) = s.choose("Backup increments", &lines)? {
        let files = s.server.fs.increment_index(&incs[n]);
        let mut out = String::new();
        for (path, bytes) in files {
            out.push_str(&format!("{path:<56}{:>8} pages\n", bytes.div_ceil(512)));
        }
        s.term.put(&out)?;
    }
    Ok(())
}

fn delete_obsolete(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    let cycle = s.server.fs.backup_params(&v).map_or(7, |p| p.cycle);
    match s.server.fs.delete_obsolete_increments(&v, cycle) {
        Ok(gone) if gone.is_empty() => s.say("No obsolete backup increments.").map_err(Stop::from),
        Ok(gone) => {
            for i in gone {
                s.say(&format!("Increment {} of {} deleted.", i.number, date(i.started)))?;
            }
            Ok(())
        }
        Err(e) => super::problem(s, &e),
    }
}

fn restore(s: &mut Session, container: &str) -> Outcome {
    let Some(v) = select_volume(s, ANY)? else { return Ok(()) };
    if s.server.fs.increments(&v).is_empty() {
        return s.say("No backup increments.").map_err(Stop::from);
    }
    if !s.confirm("Confirm?")? {
        return s.say("Command Cancelled").map_err(Stop::from);
    }
    match s.server.fs.restore(&v, container) {
        Ok(files) if files.is_empty() && !container.is_empty() => s.say("Container not found in the backup increments.").map_err(Stop::from),
        Ok(files) => {
            for f in &files {
                s.say(&format!("{f} restored."))?;
            }
            s.say(&format!("{} files restored.", files.len()))?;
            s.say("Done").map_err(Stop::from)
        }
        Err(e) => super::problem(s, &e),
    }
}

fn restore_file_system(s: &mut Session) -> Outcome {
    restore(s, "")
}

fn restore_container(s: &mut Session) -> Outcome {
    let c = s.ask("Container")?;
    if c.trim().is_empty() {
        return Ok(());
    }
    restore(s, &c)
}

/// Copy Container wrote a drawer, folder or file to floppy disks.
fn copy_container(s: &mut Session) -> Outcome {
    s.say("No floppy drive can be found.").map_err(Stop::from)
}
