//! The Boot Service context (BS), as the Boot Service booklet shows it:
//! List Boot Statistics, and the floppy commands that load the database
//! from the Standard Etherboot Files disks into the working directory.
//! List Boot Files is Drongo's: the database as the profile numbered it.

use super::{format, Access, Command, Outcome, Session};
use crate::boot_service::{parse_profile, FileType};
use crate::catalog::Service;
use crate::floppy::Floppy;
use crate::prefix::profile::BOOT;
use std::io::{Seek, SeekFrom, Write};
use std::sync::atomic::Ordering;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::Boot), access, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Boot Preset", Access::Enabled, add_boot_preset),
    cmd("List Boot Files", Access::LoggedOn, list_boot_files),
    cmd("List Boot Presets", Access::LoggedOn, list_boot_presets),
    cmd("List Boot Statistics", Access::Enabled, list_boot_statistics),
    cmd("List Floppy Files", Access::Enabled, list_floppy_files),
    cmd("Retrieve Floppy Files", Access::Enabled, retrieve_floppy_files),
];

fn list_boot_statistics(s: &mut Session) -> Outcome {
    let st = s.server.boot.stats.clone();
    let n = |c: &std::sync::atomic::AtomicU64| c.load(Ordering::Relaxed);
    s.say(&format!(
        "  Boot files requested: {}\n  Boot files sent: {}\n  Microcode boot files requested: {}\n  Microcode boot files sent: {}",
        n(&st.boot_requested),
        n(&st.boot_sent),
        n(&st.microcode_requested),
        n(&st.microcode_sent)
    ))?;
    Ok(())
}

fn list_boot_files(s: &mut Session) -> Outcome {
    let profile = s.server.profile(BOOT, "Profile File");
    let text = s.server.boot.find(&profile).and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned());
    let Some(text) = text else {
        s.say(&format!("{profile} is not on this disk."))?;
        return Ok(());
    };
    let (entries, _) = parse_profile(&text);
    for e in entries {
        let kind = match e.file_type {
            FileType::Microcode => "Microcode",
            FileType::Germ => "Germ",
            FileType::Boot => "Boot",
        };
        let here = if s.server.boot.find(&e.name).is_some() { "" } else { "  (not on this disk)" };
        s.say(&format!("{:<14}{:<11}{:<13o}{}{here}", e.hardware, kind, e.number, e.name))?;
    }
    Ok(())
}

/// Drongo: the catalogue of boot presets.
fn list_boot_presets(s: &mut Session) -> Outcome {
    for p in crate::boot_service::presets::all() {
        s.say(&format!("{:<22}{}", p.id, p.label))?;
    }
    Ok(())
}

/// Drongo: write a preset's boot files into the profile as `Key:` entries
/// (replacing entries with the same numbers) and read the profile again.
fn add_boot_preset(s: &mut Session) -> Outcome {
    let id = s.ask("Preset name")?;
    if id.is_empty() {
        return Ok(());
    }
    let Some(p) = crate::boot_service::presets::find(&id) else {
        return s.say(&format!("No boot preset {id}.  Use List Boot Presets.")).map_err(super::Stop::from);
    };
    let entries = p.profile_entries();
    s.say(&format!("{} ({}):", p.id, p.label))?;
    for e in &entries {
        s.say(&format!("  {e}"))?;
    }
    if !s.confirm("Add these entries to the profile?")? {
        return Ok(());
    }
    let profile = s.server.profile(BOOT, "Profile File");
    let path = s.server.boot.find(&profile).unwrap_or_else(|| s.server.boot.dir().join(&profile));
    let old = std::fs::read(&path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let (new, _) = parse_profile(&entries.join("\n"));
    let mut text: String = old
        .split_inclusive(['\r', '\n'])
        .filter(|line| {
            let (e, _) = parse_profile(line);
            !e.iter().any(|e| new.iter().any(|n| n.xns == e.xns && n.number == e.number))
        })
        .collect();
    if !text.is_empty() && !text.ends_with(['\r', '\n']) {
        text.push('\n');
    }
    text.push_str(&format!("-- {} ({})\n", p.id, p.label));
    for e in &entries {
        text.push_str(e);
        text.push('\n');
    }
    if let Err(e) = crate::fs::write_atomic(&path, text.as_bytes()) {
        return s.say(&format!("Cannot write {profile}: {e}")).map_err(super::Stop::from);
    }
    if s.server.state(Service::Boot) == Some(crate::server::Run::Started) {
        let srv = s.server.clone();
        srv.boot.activate(&profile, &|m| srv.log("Boot Service", m));
        srv.refresh_services();
    }
    s.say("Done").map_err(super::Stop::from)
}

/// The disk in the drive, or a message saying why there is none.
pub(super) fn floppy(s: &mut Session) -> Result<Option<Floppy>, super::Stop> {
    let path = s.server.floppy.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let Some(path) = path else {
        s.say("Please insert floppy disk into floppy drive.")?;
        return Ok(None);
    };
    match Floppy::open(&path) {
        Ok(f) => Ok(Some(f)),
        Err(p) => {
            s.say(p.message())?;
            Ok(None)
        }
    }
}

fn list_floppy_files(s: &mut Session) -> Outcome {
    let Some(f) = floppy(s)? else { return Ok(()) };
    let pattern = s.ask_default("File List", "*")?;
    for file in f.files.iter().filter(|x| crate::chs::matches(&pattern, &x.name)) {
        s.say(&format::file_line(&file.name, file.created))?;
    }
    Ok(())
}

fn retrieve_floppy_files(s: &mut Session) -> Outcome {
    let Some(f) = floppy(s)? else { return Ok(()) };
    let pattern = s.ask_default("File List", "*")?;
    let chosen: Vec<_> = f.files.iter().filter(|x| crate::chs::matches(&pattern, &x.name)).collect();
    if chosen.is_empty() {
        s.say("Floppy file not found.")?;
    }
    for file in chosen {
        if !safe_name(&file.name) {
            s.say(&format!("{}: Error: file not consistent, NOT copied.", file.name))?;
            continue;
        }
        let existing = s.server.boot.find(&file.name);
        // A piece after the first of a file spread over several disks
        // goes into the file its first disk began.
        if file.offset == 0 && existing.is_some() {
            s.say(&format!("{}: A file by that name already exists on the working directory and files must be unique.", file.name))?;
            continue;
        }
        let path = existing.unwrap_or_else(|| s.server.boot.dir().join(&file.name));
        let written = f.read(file).map_err(|p| p.message().to_string()).and_then(|data| {
            let mut out = std::fs::OpenOptions::new().create(true).write(true).truncate(file.offset == 0).open(&path).map_err(|e| e.to_string())?;
            out.seek(SeekFrom::Start(file.offset)).and_then(|_| out.write_all(&data)).map_err(|e| e.to_string())?;
            let created = std::time::UNIX_EPOCH + std::time::Duration::from_secs(file.created.max(0) as u64);
            out.set_modified(created).map_err(|e| e.to_string())
        });
        match written {
            Ok(()) => s.say(&format!("{}... copied to the working directory", file.name))?,
            Err(e) => {
                s.server.log("Boot Service", &format!("Retrieve Floppy Files {}: {e}", file.name));
                s.say(&format!("{}: Problem encountered in retrieving file to working directory. This file is not completely copied to the working directory.", file.name))?;
            }
        }
    }
    Ok(())
}

/// Whether a name from a disk is a plain file name, safe to make in the
/// working directory.
pub(super) fn safe_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', '<', '>', ':', '\0']) && name.len() <= 100
}

#[cfg(test)]
mod tests;
