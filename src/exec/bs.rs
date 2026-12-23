//! The Boot Service context (BS), as the Boot Service booklet shows it:
//! List Boot Statistics.
//! List Boot Files is Drongo's: the database as the profile numbered it.

use super::{Access, Command, Context, Outcome, Session};
use crate::boot_service::{parse_profile, FileType};
use crate::catalog::Service;
use std::sync::atomic::Ordering;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::Boot)), access, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Boot Preset", Access::Enabled, add_boot_preset),
    cmd("List Boot Files", Access::LoggedOn, list_boot_files),
    cmd("List Boot Presets", Access::LoggedOn, list_boot_presets),
    cmd("List Boot Statistics", Access::Enabled, list_boot_statistics),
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
    let profile = crate::boot_service::PROFILE_FILE;
    let text = s.server.boot.find(profile).and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned());
    let Some(text) = text else {
        s.say(&format!("{profile} is not on this disk."))?;
        return Ok(());
    };
    let (entries, _) = parse_profile(&text);
    let store = crate::store::FileStore::new(s.server.fs.shares());
    for e in entries {
        let kind = match e.file_type {
            FileType::Microcode => "Microcode",
            FileType::Germ => "Germ",
            FileType::Boot => "Boot",
        };
        let found = e.name.starts_with(['[', '<']) && crate::BootFile::resolve(&e.name, &store).is_some();
        let here = if found { "" } else { "  (not on File Service)" };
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
    let prompt = if p.needs_volume() { "Volume or [Volume]<Drawer>Folder>" } else { "Volume or [Volume]<Drawer>Folder> (RETURN for the volumes the preset names)" };
    let place = s.ask(prompt)?;
    if p.needs_volume() && place.is_empty() {
        return Ok(());
    }
    let store = crate::store::FileStore::new(s.server.fs.shares());
    let mut entries = p.entries();
    if !place.is_empty() {
        let Some(place) = crate::boot_service::Place::parse(&place) else {
            return s.say(&format!("{place} is not a volume or a folder.")).map_err(super::Stop::from);
        };
        entries.iter_mut().for_each(|e| e.place(&place, &store));
    }
    s.say(&format!("{} ({}):", p.id, p.label))?;
    for e in &entries {
        let here = if crate::BootFile::resolve(&e.name, &store).is_some() { "" } else { "  (not on File Service)" };
        s.say(&format!("  {}{here}", e.line()))?;
    }
    let entries: Vec<String> = entries.iter().map(crate::boot_service::Entry::line).collect();
    if !s.confirm("Add these entries to the profile?")? {
        return Ok(());
    }
    let profile = crate::boot_service::PROFILE_FILE;
    if let Err(e) = s.server.boot.merge_entries(profile, &entries, Some(&format!("{} ({})", p.id, p.label))) {
        return s.say(&e).map_err(super::Stop::from);
    }
    s.server.reload_boot_profile();
    s.say("Done").map_err(super::Stop::from)
}

#[cfg(test)]
mod tests;
