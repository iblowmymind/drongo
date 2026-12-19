//! The File Service context (FS): volumes and file drawers, as the File
//! Service booklet and the Services Maintenance Guide show them.  Drongo's
//! volumes are folders, not disk drives, so Create Volume and Open Volume
//! ask for no drive; List Volumes is Drongo's own.

use super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::volumes::{rights, State};

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::File), access, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add File Drawer", Access::Enabled, add_file_drawer),
    cmd("Add Host File Drawer", Access::Enabled, add_host_file_drawer),
    cmd("Change File Drawer", Access::Enabled, change_file_drawer),
    cmd("Close Volume", Access::Enabled, close_volume),
    cmd("Create Volume", Access::Enabled, create_volume),
    cmd("Delete File Drawer", Access::Enabled, delete_file_drawer),
    cmd("List File Drawers", Access::LoggedOn, list_file_drawers),
    cmd("List Volumes", Access::LoggedOn, list_volumes),
    cmd("Offline Volume", Access::Enabled, offline_volume),
    cmd("Online Volume", Access::Enabled, online_volume),
    cmd("Open Volume", Access::Enabled, open_volume),
];

/// The most a page limit may be.
const MAX_PAGES: u64 = 2_147_483_647;

fn problem(s: &mut Session, e: &impl std::fmt::Display) -> Outcome {
    s.say(&format!("Problem: {e}")).map_err(Stop::from)
}

/// The volume to work on, of those in `states`: chosen from a list, or
/// the only one.  None if there is none or none was chosen.
fn select_volume(s: &mut Session, states: &[State]) -> Result<Option<String>, Stop> {
    let v: Vec<String> = s.server.fs.volumes().unwrap_or_default().into_iter().filter(|v| states.contains(&v.state)).map(|v| v.name).collect();
    match v.len() {
        0 => {
            s.say("No volumes.")?;
            Ok(None)
        }
        1 => Ok(v.into_iter().next()),
        _ => {
            let short: Vec<String> = v.iter().map(|n| n.split(':').next().unwrap_or("").to_string()).collect();
            Ok(s.choose("Select Volume", &short)?.map(|i| v[i].clone()))
        }
    }
}

const SERVED: &[State] = &[State::Closed, State::Open, State::Online];

fn create_volume(s: &mut Session) -> Outcome {
    let typed = s.ask("Volume name")?;
    if typed.is_empty() {
        return Ok(());
    }
    let name = s.server.qualify(&typed);
    s.say("Creating volume ...")?;
    match s.server.fs.create(&name) {
        Ok(true) => s.say("Done").map_err(Stop::from),
        Ok(false) => s.say(&format!("Volume {name} already exists.")).map_err(Stop::from),
        Err(e) => problem(s, &e),
    }
}

fn set_state(s: &mut Session, from: &[State], to: State, doing: &str, done: &str) -> Outcome {
    let Some(v) = select_volume(s, from)? else { return Ok(()) };
    s.say(doing)?;
    if to == State::Online {
        s.say(&format!("    Validating Clearinghouse entry for\n    {v}"))?;
    }
    if let Err(e) = s.server.fs.set_state(&v, to) {
        return problem(s, &e);
    }
    s.server.refresh_services();
    if to == State::Online {
        s.say("    Done")?;
    }
    s.say(done).map_err(Stop::from)
}

fn online_volume(s: &mut Session) -> Outcome {
    set_state(s, &[State::Open], State::Online, "Bringing volume online ...", "Volume online.")
}

fn offline_volume(s: &mut Session) -> Outcome {
    set_state(s, &[State::Online], State::Open, "Taking volume offline ...", "Volume offline.")
}

fn open_volume(s: &mut Session) -> Outcome {
    set_state(s, &[State::Closed], State::Open, "Opening volume ...", "Done")
}

fn close_volume(s: &mut Session) -> Outcome {
    set_state(s, &[State::Open], State::Closed, "Closing volume ...", "Done")
}

fn list_volumes(s: &mut Session) -> Outcome {
    let mut out = String::new();
    for v in s.server.fs.volumes().unwrap_or_default() {
        let state = match v.state {
            State::Closed => "closed",
            State::Open => "open, offline",
            State::Online => "online",
        };
        out.push_str(&format!("{}  ({state})\n", v.name));
    }
    s.term.put(&out).map_err(Stop::from)
}

/// Ask for a page limit (`prompt (type 0 for no limit) (0 .. 2147483647)`).
fn ask_pages(s: &mut Session, prompt: &str, old: u32) -> Result<u32, Stop> {
    loop {
        let a = s.ask(&format!("{prompt} (type 0 for no limit) (0 .. {MAX_PAGES})"))?;
        if a.is_empty() {
            return Ok(old);
        }
        match super::format::parse_number(&a) {
            Some(n) if n <= MAX_PAGES => return Ok(n as u32),
            _ => s.say("Please try again.")?,
        }
    }
}

/// Change entries of a drawer's access list until no more are wanted.
fn edit_access(s: &mut Session, volume: &str, drawer: &str) -> Outcome {
    loop {
        let typed = s.ask("Enter User, Alias, or Group Name")?;
        if !typed.is_empty() {
            let member = s.server.qualify(&typed);
            let had = s.server.fs.drawer(volume, drawer).ok().flatten().is_some_and(|d| d.access.iter().any(|(m, _)| m.eq_ignore_ascii_case(&member)));
            if !had {
                s.say("Adding new name to access list")?;
            }
            let mut r = 0;
            for (bit, what) in [(rights::READ, "read"), (rights::WRITE, "write"), (rights::ADD, "add"), (rights::REMOVE, "remove"), (rights::OWNER, "change the access list")] {
                if s.confirm(&format!("     Permission to {what}?"))? {
                    r |= bit;
                }
            }
            if let Err(e) = s.server.fs.set_access(volume, drawer, &member, r) {
                problem(s, &e)?;
            }
        }
        if !s.confirm("Make another change to access list?")? {
            return Ok(());
        }
    }
}

fn add_file_drawer(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let name = s.ask("File drawer name")?;
    if name.is_empty() {
        return Ok(());
    }
    if s.server.fs.drawer(&v, &name).ok().flatten().is_some() {
        return s.say(&format!("File drawer {name} already exists.")).map_err(Stop::from);
    }
    let owner = s.ask("Owner's name")?;
    let owner = s.server.qualify(&owner);
    let pages = ask_pages(s, "Page limit", 0)?;
    match s.server.fs.add_drawer(&v, &name, &owner, pages) {
        Ok(true) => {}
        Ok(false) => return s.say(&format!("File drawer {name} already exists.")).map_err(Stop::from),
        Err(e) => return problem(s, &e),
    }
    s.say(&format!("{owner} is granted full access."))?;
    if s.confirm("Change Access List?")? {
        edit_access(s, &v, &name)?;
    }
    s.server.refresh_services();
    s.say("Done").map_err(Stop::from)
}

/// Drongo: a drawer that serves a folder of the host in place (a mirror
/// of an archive, say), with no copy.
fn add_host_file_drawer(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let name = s.ask("File drawer name")?;
    if name.is_empty() {
        return Ok(());
    }
    if s.server.fs.drawer(&v, &name).ok().flatten().is_some() {
        return s.say(&format!("File drawer {name} already exists.")).map_err(Stop::from);
    }
    let folder = s.ask("Host folder")?;
    if folder.is_empty() {
        return Ok(());
    }
    let folder = std::path::PathBuf::from(folder);
    if !folder.is_dir() {
        return s.say(&format!("No host folder {}.", folder.display())).map_err(Stop::from);
    }
    let owner = s.ask("Owner's name")?;
    let owner = s.server.qualify(&owner);
    match s.server.fs.add_host_drawer(&v, &name, &owner, &folder) {
        Ok(true) => {}
        Ok(false) => return s.say(&format!("File drawer {name} already exists.")).map_err(Stop::from),
        Err(e) => return problem(s, &e),
    }
    s.say(&format!("{owner} is granted full access."))?;
    if s.confirm("Change Access List?")? {
        edit_access(s, &v, &name)?;
    }
    s.server.refresh_services();
    s.say("Done").map_err(Stop::from)
}

fn change_file_drawer(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let name = s.ask("File drawer name")?;
    let Some(d) = s.server.fs.drawer(&v, &name).ok().flatten() else {
        return s.say(&format!("No file drawer named {name}.")).map_err(Stop::from);
    };
    let new_name = s.ask("New file drawer name")?;
    let new_name = if new_name.is_empty() { d.name.clone() } else { new_name };
    let owner = s.ask("New owner's name")?;
    let owner = if owner.is_empty() { d.owner.clone() } else { s.server.qualify(&owner) };
    let pages = ask_pages(s, "New page limit", d.page_limit)?;
    let before = d.access.clone();
    if s.confirm("Change Access List?")? {
        edit_access(s, &v, &d.name)?;
    }
    if !s.confirm("Confirm the above changes")? {
        // Put the access list back as it was.
        let now = s.server.fs.drawer(&v, &d.name).ok().flatten().map(|d| d.access).unwrap_or_default();
        for (m, _) in now {
            let _ = s.server.fs.set_access(&v, &d.name, &m, 0);
        }
        for (m, r) in before {
            let _ = s.server.fs.set_access(&v, &d.name, &m, r);
        }
        return Ok(());
    }
    match s.server.fs.change_drawer(&v, &d.name, &new_name, &owner, pages) {
        Ok(()) => {
            s.server.refresh_services();
            s.say("Done").map_err(Stop::from)
        }
        Err(e) => problem(s, &e),
    }
}

fn delete_file_drawer(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let pattern = s.ask("File drawer name")?;
    let found: Vec<String> = s.server.fs.drawers(&v).unwrap_or_default().into_iter().filter(|d| crate::chs::matches(&pattern, &d.name)).map(|d| d.name).collect();
    if found.is_empty() {
        return s.say(&format!("No file drawer matching {pattern}.")).map_err(Stop::from);
    }
    for d in found {
        if !s.confirm(&format!("Delete {d}?"))? {
            continue;
        }
        let empty = std::fs::read_dir(s.server.fs.drawer_dir(&v, &d)).map(|mut r| r.next().is_none()).unwrap_or(true);
        if empty {
            s.say("This file drawer is empty. Deleting ...")?;
        } else {
            if !s.confirm("This file drawer is not empty. Delete it anyway?")? {
                continue;
            }
            s.say("Deleting ...")?;
        }
        match s.server.fs.delete_drawer(&v, &d) {
            Ok(()) => s.say("Done")?,
            Err(e) => problem(s, &e)?,
        }
    }
    s.server.refresh_services();
    Ok(())
}

/// "read, write, add, remove, change access", as List File Drawers says.
fn rights_text(r: u8) -> String {
    let names = [(rights::READ, "read"), (rights::WRITE, "write"), (rights::ADD, "add"), (rights::REMOVE, "remove"), (rights::OWNER, "change access")];
    names.iter().filter(|(b, _)| r & b != 0).map(|(_, n)| *n).collect::<Vec<_>>().join(", ")
}

fn list_file_drawers(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let typed = s.ask("File drawer name")?;
    let pattern = if typed.is_empty() { "*".to_string() } else { typed };
    let owner = s.confirm("Show file drawer owner?")?;
    let sizes = s.confirm("Show file drawer sizes?")?;
    let access = s.confirm("Show file drawer access lists?")?;
    let mut out = String::new();
    for d in s.server.fs.drawers(&v).unwrap_or_default().into_iter().filter(|d| crate::chs::matches(&pattern, &d.name)) {
        out.push_str(&format!("{}\n", d.name));
        if let Some(h) = &d.host {
            out.push_str(&format!("   host folder: {}\n", h.display()));
        }
        if owner {
            out.push_str(&format!("   owner: {}\n", d.owner));
        }
        if sizes {
            out.push_str(&format!("   size: {:>8} disk pages\n", s.server.fs.pages(&v, &d.name)));
        }
        if access {
            out.push_str("   access list:\n");
            for (m, r) in &d.access {
                out.push_str(&format!("        {m}\n             permission to {}\n", rights_text(*r)));
            }
        }
        out.push('\n');
    }
    s.term.put(&out).map_err(Stop::from)
}

#[cfg(test)]
mod tests;
