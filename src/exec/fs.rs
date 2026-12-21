//! The File Service context (FS): volumes, file drawers, desktops and the
//! activity commands, as the File Service 10.0 booklet and the Services
//! Maintenance Guide show them, with SDS 14's fsadm5 messages where the
//! booklet shows none (Delete Volume is SDS's).  Drongo's volumes are
//! folders, not disk drives, so Create Volume and Open Volume ask for no
//! drive; List Volumes is Drongo's own.

use super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::Name;
use crate::volumes::{rights, Added, Drawer, State, DESKTOPS};
use super::format;

mod backup;
pub use backup::COMMANDS as BACKUP_COMMANDS;

pub(super) const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::File), access, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add File Drawer", Access::Enabled, add_file_drawer),
    cmd("Add Host File Drawer", Access::Enabled, add_host_file_drawer),
    cmd("Change File Drawer", Access::LoggedOn, change_file_drawer),
    cmd("Change Volume", Access::Enabled, change_volume),
    cmd("Close Volume", Access::Enabled, close_volume),
    cmd("Create Volume", Access::Enabled, create_volume),
    cmd("Delete Desktop", Access::LoggedOn, delete_desktop),
    cmd("Delete File Drawer", Access::Enabled, delete_file_drawer),
    cmd("Delete Old Versions", Access::LoggedOn, delete_old_versions),
    cmd("Delete Volume", Access::Enabled, delete_volume),
    cmd("List Desktops", Access::LoggedOn, list_desktops),
    cmd("List File Drawers", Access::LoggedOn, list_file_drawers),
    cmd("List Volumes", Access::LoggedOn, list_volumes),
    cmd("Offline Volume", Access::Enabled, offline_volume),
    cmd("Online Volume", Access::Enabled, online_volume),
    cmd("Open Volume", Access::Enabled, open_volume),
    cmd("Report Disk Usage", Access::Enabled, report_disk_usage),
    cmd("Reset Statistics", Access::Enabled, reset_statistics),
    cmd("Show Activity", Access::Anyone, show_activity),
    cmd("Show Statistics", Access::Anyone, show_statistics),
];

/// The most a page limit may be.
const MAX_PAGES: u64 = 2_147_483_647;

pub(super) fn problem(s: &mut Session, e: &impl std::fmt::Display) -> Outcome {
    s.say(&format!("Problem: {e}")).map_err(Stop::from)
}

/// The volume to work on, of those in `states`: chosen from a list, or
/// the only one.  None if there is none or none was chosen.
pub(super) fn select_volume(s: &mut Session, states: &[State]) -> Result<Option<String>, Stop> {
    let v: Vec<String> = s.server.fs.volumes().unwrap_or_default().into_iter().filter(|v| states.contains(&v.state)).map(|v| v.name).collect();
    match v.len() {
        0 => {
            s.say(match states {
                [State::Online] => "No online volumes.",
                [State::Open] => "No open volumes.",
                [State::Closed] => "No offline volumes.",
                _ => "No open or online volumes.",
            })?;
            Ok(None)
        }
        1 => Ok(v.into_iter().next()),
        _ => {
            let short: Vec<String> = v.iter().map(|n| n.split(':').next().unwrap_or("").to_string()).collect();
            Ok(s.choose("Select Volume", &short)?.map(|i| v[i].clone()))
        }
    }
}

/// The volumes whose drawers and desktops the commands work on: "an open
/// volume; the volume can be either online or offline" (Guide, Creating
/// private file drawers).  SDS 14 has no volume that is closed.
const SERVED: &[State] = &[State::Open, State::Online];

const BUSY_DRAWER: &str = "That file drawer is in use.  Please try again later.";
const NO_DRAWER: &str = "The specified file drawer was not found.";
const DRAWER_EXISTS: &str = "The specified file drawer already exists.";
const NO_RIGHTS: &str = "Insufficient access rights.";

/// A new volume's name, asked until it is one (SDS 14 fsadm5
/// GetNewVolumeName); empty when nothing is typed.
fn ask_new_volume_name(s: &mut Session, prompt: &str) -> Result<String, Stop> {
    loop {
        let typed = s.ask(prompt)?;
        if typed.is_empty() {
            return Ok(typed);
        }
        let name = s.server.qualify(&typed);
        match crate::volumes::volume_name_problem(&name) {
            Some(why) => s.say(&why)?,
            None => return Ok(name),
        }
    }
}

fn create_volume(s: &mut Session) -> Outcome {
    let name = ask_new_volume_name(s, "Volume name")?;
    if name.is_empty() {
        return Ok(());
    }
    s.say("Creating volume ...")?;
    match s.server.fs.create(&name) {
        Ok(Added::Yes) => s.say("Done").map_err(Stop::from),
        Ok(Added::Exists) => s.say("The specified volume already exists.").map_err(Stop::from),
        Ok(Added::Full) => s.say("Volume limit exceeded.").map_err(Stop::from),
        Err(e) => problem(s, &e),
    }
}

fn online_volume(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, &[State::Open])? else { return Ok(()) };
    s.say(&format!("Bringing volume online ...\n    Validating Clearinghouse entry for\n    {v}"))?;
    match s.server.volume_online(&v) {
        Ok(()) => s.say("    Done\nVolume online.").map_err(Stop::from),
        Err(e) => s.say(&e.to_string()).map_err(Stop::from),
    }
}

/// Offline Volume: the volume's users are listed and disconnected if the
/// administrator says so; otherwise it stays online.
fn offline_volume(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, &[State::Online])? else { return Ok(()) };
    let users = s.server.filing_activity.on_volume(&v);
    if users.is_empty() {
        s.say("No active users.")?;
    } else {
        s.term.put(&activity_table(&users))?;
        if !s.confirm_default("Disconnect active users?", false)? {
            return s.say("The volume remains online.").map_err(Stop::from);
        }
    }
    match s.server.volume_offline(&v, State::Open) {
        Ok(()) => s.say("Done").map_err(Stop::from),
        Err(e) => problem(s, &e),
    }
}

fn open_volume(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, &[State::Closed])? else { return Ok(()) };
    s.say("Opening volume ...")?;
    match s.server.fs.set_state(&v, State::Open) {
        Ok(()) => s.say("Done").map_err(Stop::from),
        Err(e) => problem(s, &e),
    }
}

fn close_volume(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, &[State::Open])? else { return Ok(()) };
    s.say("Closing volume ...")?;
    match s.server.volume_offline(&v, State::Closed) {
        Ok(()) => s.say("Done").map_err(Stop::from),
        Err(e) => problem(s, &e),
    }
}

/// Go to column `col` of the listing's last line as NSTTY's SetColumn
/// does (Services 11.2 NSTTYBImpl entry 14): blanks up to it, or, past
/// it, a new line and `col` blanks.
pub fn to_column(out: &mut String, col: usize) {
    let at = out.len() - out.rfind('\n').map_or(0, |i| i + 1);
    if at > col {
        out.push('\n');
        out.push_str(&" ".repeat(col));
    } else {
        out.push_str(&" ".repeat(col - at));
    }
}

/// List Volumes (Services 11.2 ServerCmdsImpl entries 29 and 45): the
/// heading "Volume name", "Used/available (%)" at column 17 and "Status"
/// at 40, then a row per volume: its name (the local name alone when its
/// domain and organization are the server's, entry 45's comparison), at 17 its pages used and
/// available and the percentage used, or "?" while it is being copied or
/// scavenged, and at 40 "online", "open", "scavenging" or "copying".
/// Services adds "Drive" at 51 for volumes on a drive; Drongo's are host
/// folders.  Drongo keeps no volume size, so its usage is "?"; a closed
/// volume, which Services cannot read the name of, keeps its name here
/// and has no status word.
fn list_volumes(s: &mut Session) -> Outcome {
    let mut out = String::from("Volume name");
    to_column(&mut out, 17);
    out.push_str("Used/available (%)");
    to_column(&mut out, 40);
    out.push_str("Status\n");
    let (domain, organization) = s.server.domain();
    for v in s.server.fs.volumes().unwrap_or_default() {
        let parts: Vec<&str> = v.name.split(':').collect();
        match parts.as_slice() {
            [local, d, o] if d.eq_ignore_ascii_case(&domain) && o.eq_ignore_ascii_case(&organization) => out.push_str(local),
            _ => out.push_str(&v.name),
        }
        to_column(&mut out, 17);
        out.push('?');
        to_column(&mut out, 40);
        out.push_str(match v.state {
            State::Closed => "",
            State::Open => "open",
            State::Online => "online",
        });
        out.push('\n');
    }
    s.term.put(&out).map_err(Stop::from)
}

/// Ask for a page limit (`prompt (type 0 for no limit) (0 .. 2147483647)`),
/// offering the one there is.
fn ask_pages(s: &mut Session, prompt: &str, old: Option<u32>) -> Result<u32, Stop> {
    let offered = old.map(|n| n.to_string()).unwrap_or_default();
    loop {
        let a = s.ask_default(&format!("{prompt} (type 0 for no limit) (0 .. {MAX_PAGES})"), &offered)?;
        if a.is_empty() {
            return Ok(old.unwrap_or(0));
        }
        match super::format::parse_number(&a).filter(|&n| n <= MAX_PAGES).and_then(|n| u32::try_from(n).ok()) {
            Some(n) => return Ok(n),
            None => s.say("Please try again.")?,
        }
    }
}

/// Change a copy of a drawer's access list until no more is wanted (SDS
/// 14 fsadm5 FSChangeFileDrawer): a name on the list is taken as it is,
/// so one no longer in the Clearinghouse can be changed, with its rights
/// offered; one left with no right goes.
fn edit_access(s: &mut Session, access: &mut Vec<(String, u8)>) -> Outcome {
    loop {
        let known: Vec<String> = access.iter().map(|(m, _)| m.clone()).collect();
        let member = ask_chs_name(s, "Enter User, Alias, or Group Name", "", Wild::Yes(&known), true)?;
        if !member.is_empty() {
            let at = access.iter().position(|(m, _)| m.eq_ignore_ascii_case(&member));
            let had = at.map(|i| access[i].1);
            if had.is_none() {
                s.say("Adding new name to access list")?;
            }
            let mut r = 0;
            for (bit, what) in [(rights::READ, "read"), (rights::WRITE, "write"), (rights::ADD, "add"), (rights::REMOVE, "remove"), (rights::OWNER, "change the access list")] {
                let question = format!("     Permission to {what}?");
                let yes = match had {
                    Some(h) => s.confirm_default(&question, h & bit != 0)?,
                    None => s.confirm(&question)?,
                };
                if yes {
                    r |= bit;
                }
            }
            if r == 0 {
                s.say("Deleting name from access list...")?;
            }
            match at {
                Some(i) if r == 0 => drop(access.remove(i)),
                Some(i) => access[i].1 = r,
                None if r == 0 => {}
                None => access.push((member, r)),
            }
        }
        if !s.confirm("Make another change to access list?")? {
            return Ok(());
        }
    }
}

/// Whether a name asked for may hold `*`; a list's names already on it
/// are taken without a look in the Clearinghouse.
enum Wild<'a> {
    No,
    Yes(&'a [String]),
}

/// A Clearinghouse name for a drawer's owner or access list, asked until
/// it is one, as SDS 14 fsadm5 GetValidChsName takes it: at most 82
/// characters; a name with no `*` must be in the Clearinghouse and is
/// taken as its distinguished name ("User, alias, or group name could not
/// be validated." otherwise); `*` only where `wild` (an access list's
/// names; an owner's has "Illegal character."), and then
/// (CheckWildcardValidity) a part is all `*` or has none, a wild domain
/// needs a wild name and a wild organization a wild domain ("Illegal
/// Name"), and a named domain must be in the Clearinghouse.  Empty when
/// nothing is typed and `empty` allows it; otherwise asked again.
/// `offered` is typed in to start with, and taken as it is.
fn ask_chs_name(s: &mut Session, prompt: &str, offered: &str, wild: Wild, empty: bool) -> Result<String, Stop> {
    const MAX_NAME: usize = 82;
    const NOT_VALID: &str = "User, alias, or group name could not be validated.";
    loop {
        let typed = s.ask_default(prompt, offered)?;
        if !typed.is_empty() && typed.eq_ignore_ascii_case(offered) {
            return Ok(offered.to_string());
        }
        if typed.is_empty() {
            if empty {
                return Ok(typed);
            }
            s.say("Minimum number of characters is 1")?;
            continue;
        }
        if typed.chars().count() > MAX_NAME {
            s.say(&format!("Maximum number of characters is {MAX_NAME}"))?;
            continue;
        }
        let n = crate::chs::Name::parse(&s.server.qualify(&typed), &s.server.chs.default);
        if let Wild::Yes(known) = wild {
            if let Some(k) = known.iter().find(|k| k.eq_ignore_ascii_case(&n.to_string())) {
                return Ok(k.clone());
            }
        }
        let parts = [&n.object, &n.domain, &n.organization];
        if parts.iter().any(|p| p.contains('*')) {
            if matches!(wild, Wild::No) {
                s.say("Illegal character.")?;
                continue;
            }
            let all = |p: &str| p == "*";
            let ok = parts.iter().all(|p| !p.contains('*') || all(p)) && (all(&n.object) || !all(&n.domain)) && (all(&n.domain) || !all(&n.organization));
            if !ok {
                s.say("Illegal Name")?;
                continue;
            }
            if !all(&n.domain) && !s.server.chs.domain_exists(&n.organization, &n.domain) {
                s.say(NOT_VALID)?;
                continue;
            }
            return Ok(n.to_string());
        }
        match s.server.chs.lookup(&n) {
            Ok(d) => return Ok(d.to_string()),
            Err(_) => s.say(NOT_VALID)?,
        }
    }
}

/// A new drawer's name, asked until it is one (SDS 14 fsadm5
/// GetDrawerName for a new name: "Illegal character." and the question
/// again); empty when nothing is typed.  `offered` is the name it has.
fn ask_new_drawer_name(s: &mut Session, prompt: &str, offered: &str) -> Result<String, Stop> {
    loop {
        let name = s.ask_default(prompt, offered)?;
        if name == offered {
            return Ok(name);
        }
        match crate::volumes::drawer_name_problem(&name) {
            Some(why) => s.say(&why)?,
            None => return Ok(name),
        }
    }
}

/// Ask for the name of a drawer to add, asked again while it is
/// another's; None when nothing is typed.
fn ask_added_drawer_name(s: &mut Session, volume: &str) -> Result<Option<String>, Stop> {
    loop {
        let name = ask_new_drawer_name(s, "File drawer name", "")?;
        if name.is_empty() {
            return Ok(None);
        }
        if s.server.fs.drawer(volume, &name).ok().flatten().is_none() {
            return Ok(Some(name));
        }
        s.say(DRAWER_EXISTS)?;
    }
}

/// Finish adding a drawer: say what came of it and ask for its access list.
fn drawer_added(s: &mut Session, volume: &str, name: &str, owner: &str, came: crate::volumes::Result<Added>) -> Outcome {
    match came {
        Ok(Added::Yes) => {}
        Ok(Added::Exists) => return s.say(DRAWER_EXISTS).map_err(Stop::from),
        Ok(Added::Full) => return s.say("The volume holds no more file drawers.").map_err(Stop::from),
        Err(e) => return problem(s, &e),
    }
    s.server.volumes_changed();
    s.say(&format!("{owner} is granted full access."))?;
    if s.confirm("Change Access List?")? {
        let Some(mut d) = s.server.fs.drawer(volume, name).ok().flatten() else { return s.say(NO_DRAWER).map_err(Stop::from) };
        edit_access(s, &mut d.access)?;
        if let Err(e) = s.server.fs.change_drawer(volume, name, &d) {
            return problem(s, &e);
        }
        s.server.volumes_changed();
    }
    s.say("Done").map_err(Stop::from)
}

fn add_file_drawer(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let Some(name) = ask_added_drawer_name(s, &v)? else { return Ok(()) };
    let owner = ask_chs_name(s, "Owner's name", "", Wild::No, false)?;
    let pages = ask_pages(s, "Page limit", None)?;
    let came = s.server.fs.add_drawer(&v, &name, &owner, pages);
    drawer_added(s, &v, &name, &owner, came)
}

/// Drongo: a drawer that serves a folder of the host in place (a mirror
/// of an archive, say), with no copy.
fn add_host_file_drawer(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let Some(name) = ask_added_drawer_name(s, &v)? else { return Ok(()) };
    let folder = s.ask("Host folder")?;
    if folder.is_empty() {
        return Ok(());
    }
    let folder = std::path::PathBuf::from(folder);
    if !folder.is_dir() {
        return s.say(&format!("No host folder {}.", folder.display())).map_err(Stop::from);
    }
    let owner = ask_chs_name(s, "Owner's name", "", Wild::No, false)?;
    let came = s.server.fs.add_host_drawer(&v, &name, &owner, &folder);
    drawer_added(s, &v, &name, &owner, came)
}

/// Whether the user is enabled (or the server not yet named, when anyone is).
fn enabled(s: &Session) -> bool {
    matches!(s.logon, super::Logon::Enabled(_)) || s.genesis()
}

/// The rights the user has to a drawer: all of them when enabled, else
/// those its access list gives.
fn user_rights(s: &Session, d: &Drawer) -> u8 {
    if enabled(s) {
        return rights::ALL;
    }
    let chs = &s.server.chs;
    let entries: Vec<(Name, u8)> = d.access.iter().map(|(m, r)| (Name::parse(m, &chs.default), *r)).collect();
    s.user().map_or(0, |u| chs.granted(&entries, &Name::parse(&u.name, &chs.default)).rights)
}

/// Change File Drawer: an enabled user may change everything, a logged on
/// user with the right to it the access list alone (Guide; SDS 14 fsadm5
/// FSChangeFileDrawer).  The changes are made together once confirmed.
fn change_file_drawer(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let name = s.ask("File drawer name")?;
    let Some(old) = s.server.fs.drawer(&v, &name).ok().flatten().filter(|d| !d.name.eq_ignore_ascii_case(DESKTOPS)) else {
        return s.say(NO_DRAWER).map_err(Stop::from);
    };
    if user_rights(s, &old) & rights::OWNER == 0 {
        return s.say(NO_RIGHTS).map_err(Stop::from);
    }
    let mut new = old.clone();
    if enabled(s) {
        new.name = loop {
            let n = ask_new_drawer_name(s, "New file drawer name", &old.name)?;
            let taken = !n.eq_ignore_ascii_case(&old.name) && s.server.fs.drawer(&v, &n).ok().flatten().is_some();
            if !taken {
                break if n.is_empty() { old.name.clone() } else { n };
            }
            s.say(DRAWER_EXISTS)?;
        };
        let owner = ask_chs_name(s, "New owner's name", &old.owner, Wild::No, true)?;
        if !owner.is_empty() {
            new.owner = owner;
        }
        new.page_limit = ask_pages(s, "New page limit", Some(old.page_limit))?;
    }
    if s.confirm("Change Access List?")? {
        edit_access(s, &mut new.access)?;
    }
    if new == old || !s.confirm("Confirm the above changes")? {
        return s.say("No changes made.").map_err(Stop::from);
    }
    if new.name != old.name && s.server.filing_activity.in_use(&v, &old.name, std::path::Path::new("")) {
        return s.say(BUSY_DRAWER).map_err(Stop::from);
    }
    match s.server.fs.change_drawer(&v, &old.name, &new) {
        Ok(true) => {
            s.server.volumes_changed();
            s.say("Done").map_err(Stop::from)
        }
        Ok(false) => s.say(DRAWER_EXISTS).map_err(Stop::from),
        Err(e) => problem(s, &e),
    }
}

fn delete_file_drawer(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let pattern = s.ask("File drawer name")?;
    if pattern.is_empty() {
        return Ok(());
    }
    if pattern.eq_ignore_ascii_case(DESKTOPS) {
        return s.say("Desktops cannot be deleted.").map_err(Stop::from);
    }
    let found: Vec<String> =
        s.server.fs.drawers(&v).unwrap_or_default().into_iter().filter(|d| crate::chs::matches(&pattern, &d.name) && !d.name.eq_ignore_ascii_case(DESKTOPS)).map(|d| d.name).collect();
    if found.is_empty() {
        return s.say(NO_DRAWER).map_err(Stop::from);
    }
    for d in found {
        if !s.confirm(&format!("Delete {d}?"))? {
            continue;
        }
        let empty = std::fs::read_dir(s.server.fs.drawer_dir(&v, &d)).map(|mut r| r.all(|e| e.is_ok_and(|e| crate::xns::filing::tree::is_clutter(&e.file_name().to_string_lossy())))).unwrap_or(true);
        if empty {
            s.say("This file drawer is empty. Deleting ...")?;
        } else {
            if !s.confirm("This file drawer is not empty. Delete it anyway?")? {
                continue;
            }
            s.say("Deleting ...")?;
        }
        if s.server.filing_activity.in_use(&v, &d, std::path::Path::new("")) {
            s.say(BUSY_DRAWER)?;
            continue;
        }
        match s.server.fs.delete_drawer(&v, &d) {
            Ok(()) => s.say("Done")?,
            Err(e) => problem(s, &e)?,
        }
    }
    s.server.volumes_changed();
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
    let mut total = 0;
    let found: Vec<Drawer> = s.server.fs.drawers(&v).unwrap_or_default().into_iter().filter(|d| crate::chs::matches(&pattern, &d.name)).collect();
    if found.is_empty() {
        return s.say(NO_DRAWER).map_err(Stop::from);
    }
    for d in found {
        out.push_str(&format!("{}\n", d.name));
        if let Some(h) = &d.host {
            out.push_str(&format!("   host folder: {}\n", h.display()));
        }
        if owner {
            out.push_str(&format!("   owner: {}\n", d.owner));
        }
        if sizes {
            let pages = s.server.fs.pages(&v, &d.name);
            total += pages;
            let limit = if d.page_limit == 0 { String::new() } else { format!(" out of {}", d.page_limit) };
            out.push_str(&format!("   size: {pages:>8} disk pages{limit}\n"));
        }
        if access {
            out.push_str("   access list:\n");
            for (m, r) in &d.access {
                out.push_str(&format!("        {m}\n             permission to {}\n", rights_text(*r)));
            }
        }
        out.push('\n');
    }
    if sizes {
        out.push_str(&format!("Total space used by listed file drawers: {total} disk pages\n"));
    }
    s.term.put(&out).map_err(Stop::from)
}

// --- Volumes (Change Volume: booklet; Delete Volume: SDS 14) ---

/// Change Volume: rename a volume that is open and off-line.
fn change_volume(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, &[State::Open])? else { return Ok(()) };
    let new = ask_new_volume_name(s, "New volume name")?;
    if new.is_empty() || new.eq_ignore_ascii_case(&v) || !s.confirm(&format!("Confirm {v} -> {new}"))? {
        return s.say("No changes made.").map_err(Stop::from);
    }
    match s.server.rename_volume(&v, &new) {
        Ok(true) => s.say("Done.").map_err(Stop::from),
        Ok(false) => s.say("The specified volume already exists.").map_err(Stop::from),
        Err(e) => problem(s, &e),
    }
}

/// Delete Volume (SDS 14): an off-line volume and every file on it.
fn delete_volume(s: &mut Session) -> Outcome {
    let v: Vec<String> = s.server.fs.volumes().unwrap_or_default().into_iter().filter(|v| v.state != State::Online).map(|v| v.name).collect();
    if v.is_empty() {
        return s.say("No offline volumes.").map_err(Stop::from);
    }
    let Some(i) = s.choose("Select volume", &v)? else { return Ok(()) };
    let name = v[i].clone();
    if !s.server.fs.is_empty(&name) && !s.confirm("Volume is not empty.  Delete it anyway?")? {
        return s.say("The specified volume was not deleted.").map_err(Stop::from);
    }
    if !s.confirm(&format!("Confirm delete {name}"))? {
        return s.say("The specified volume was not deleted.").map_err(Stop::from);
    }
    match s.server.delete_volume(&name) {
        Ok(()) => s.say("Volume deleted.").map_err(Stop::from),
        Err(e) => problem(s, &e),
    }
}

// --- Desktops ---

/// List Desktops: SDS 14's columns (Desktop Name, Pages, Created) and total.
fn list_desktops(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let list = s.server.fs.desktops(&v);
    if list.is_empty() {
        return s.say("No desktops.").map_err(Stop::from);
    }
    let width = list.iter().map(|d| d.name.len()).max().unwrap_or(0).max("Desktop Name".len());
    let mut out = format!("{:<width$}  {:>8}  Created\n", "Desktop Name", "Pages");
    let mut total = 0;
    for d in &list {
        total += d.pages;
        out.push_str(&format!("{:<width$}  {:>8}  {}\n", d.name, d.pages, super::commands::local_date(d.created)));
    }
    out.push_str(&format!("Total space used by listed desktops: {total} disk pages.\n"));
    s.term.put(&out).map_err(Stop::from)
}

/// Delete Desktop: any user their own desktop, an enabled user anyone's.
/// A name asks "Confirm"; a pattern asks for each desktop it matches,
/// "*" alone those of the server's domain (Guide, Recovering File Service
/// disk space by deleting obsolete desktops).
fn delete_desktop(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let typed = s.ask("Desktop Name")?;
    if typed.is_empty() {
        return Ok(());
    }
    let pattern = typed.contains('*');
    let full = Name::parse(&s.server.qualify(&typed), &s.server.chs.default);
    let named = |desktop: &str| desktop.eq_ignore_ascii_case(&typed) || crate::chs::covers(&full, &Name::parse(desktop, &s.server.chs.default));
    let found: Vec<String> = s.server.fs.desktops(&v).into_iter().map(|d| d.name).filter(|d| named(d)).collect();
    if found.is_empty() {
        return s.say("The specified desktop name was not found.").map_err(Stop::from);
    }
    for d in found {
        let question = if pattern { format!("Delete {d}?") } else { "Confirm".to_string() };
        if !s.confirm(&question)? {
            continue;
        }
        let own = s.user().is_some_and(|u| Name::parse(&u.name, &s.server.chs.default) == Name::parse(&d, &s.server.chs.default));
        if !own && !enabled(s) {
            s.say(NO_RIGHTS)?;
            continue;
        }
        let deleted = s.server.fs.desktop_host_name(&v, &d).map(|host| {
            if s.server.filing_activity.in_use(&v, DESKTOPS, std::path::Path::new(&host)) {
                return Err(std::io::Error::from(std::io::ErrorKind::ResourceBusy));
            }
            s.server.fs.delete_desktop(&v, &d)
        });
        match deleted {
            Some(Ok(true)) => {}
            Some(Ok(false)) | None => s.say("The specified desktop name was not found.")?,
            Some(Err(e)) if e.kind() == std::io::ErrorKind::ResourceBusy => s.say("That desktop is in use.  Please try again later.")?,
            Some(Err(e)) => problem(s, &e)?,
        }
    }
    s.say("Done").map_err(Stop::from)
}

// --- File Service activity commands ---

/// Show Activity: each remote connection's user, volume, start and last
/// action, times of day (Guide, Monitoring File Service activity); "No
/// Activity." if there is none.
fn show_activity(s: &mut Session) -> Outcome {
    let list = s.server.filing_activity.connections();
    if list.is_empty() {
        return s.say("No Activity.").map_err(Stop::from);
    }
    s.term.put(&activity_table(&list)).map_err(Stop::from)
}

fn activity_table(list: &[crate::xns::filing::activity::Connection]) -> String {
    let volume = |c: &crate::xns::filing::activity::Connection| c.volume.split(':').next().unwrap_or("").to_string();
    let uw = list.iter().map(|c| c.user.len()).max().unwrap_or(0).max("User Name".len());
    let vw = list.iter().map(|c| volume(c).len()).max().unwrap_or(0).max("Volume Name".len());
    let time = |t: i64| super::commands::local_date(t).split_whitespace().nth(1).unwrap_or_default().to_string();
    let mut out = format!("{:<uw$}  {:<vw$}  {:<10}  Last Action\n", "User Name", "Volume Name", "Start Time");
    for c in list {
        out.push_str(&format!("{:<uw$}  {:<vw$}  {:<10}  {}\n", c.user, volume(c), time(c.start), time(c.last)));
    }
    out
}

/// Show Statistics, as the Guide shows it.
fn show_statistics(s: &mut Session) -> Outcome {
    let st = s.server.filing_activity.statistics();
    let mut out = format!("File Service statistics since reset {}\n", super::commands::local_date(st.since));
    let rows = [
        (st.connections, "Total connections"),
        (st.shortest.unwrap_or(0).unsigned_abs(), "Minimum connect time (seconds)"),
        (st.longest.unsigned_abs(), "Maximum connect time (seconds)"),
        (st.average().unsigned_abs(), "Average connect time (seconds)"),
        (st.lists, "Total List operations"),
        (st.opens, "Total Open operations"),
        (st.deletes, "Total Delete operations"),
        (st.stores, "Total Store operations"),
        (st.retrieves, "Total Retrieval operations"),
    ];
    for (n, what) in rows {
        out.push_str(&format!("{n:>12}    {what}\n"));
    }
    s.term.put(&out).map_err(Stop::from)
}

fn reset_statistics(s: &mut Session) -> Outcome {
    s.server.filing_activity.reset();
    s.say("Done").map_err(Stop::from)
}

/// Delete Old Versions, for a user who may write or remove (Guide): the
/// booklet's prompts (Container, file name or
/// pattern, versions to keep, all levels, confirm each delete).
fn delete_old_versions(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let container = s.ask("Container")?;
    if container.is_empty() {
        return Ok(());
    }
    let pattern = s.ask_default("File name", "*")?;
    let keep = loop {
        let a = s.ask("Number of versions to keep")?;
        match format::parse_number(&a) {
            Some(n) if (1..=u64::from(u16::MAX)).contains(&n) => break n as usize,
            _ => s.say("Please try again.")?,
        }
    };
    let all = s.confirm("Consider All Levels")?;
    let each = s.confirm("Confirm each delete")?;
    let Some(old) = s.server.fs.old_versions(&v, &container, &pattern, keep, all) else {
        return s.say("The specified file drawer was not found.").map_err(Stop::from);
    };
    let drawer = container.split('/').find(|p| !p.is_empty()).unwrap_or_default();
    let may = s.server.fs.drawer(&v, drawer).ok().flatten().map_or(0, |d| user_rights(s, &d));
    if may & (rights::WRITE | rights::REMOVE) == 0 {
        return s.say(NO_RIGHTS).map_err(Stop::from);
    }
    let mut n = 0;
    for o in &old {
        if each && !s.confirm(&format!("Delete {}", o.path))? {
            continue;
        }
        match s.server.fs.delete_version(o) {
            Ok(()) => {
                n += 1;
                if !each {
                    s.say(&format!("{} deleted.", o.path))?;
                }
            }
            Err(e) => problem(s, &e)?,
        }
    }
    s.say(&format!("{n} {} deleted.", if n == 1 { "file" } else { "files" })).map_err(Stop::from)
}

/// Report Disk Usage: the booklet's report, stored as a document in the
/// report location, `(File Service)File Drawer/Folder` on this server.
fn report_disk_usage(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let pattern = s.ask_default("File drawer name", "*")?;
    let min = loop {
        let a = s.ask(&format!("Minimum file drawer size (0 .. {MAX_PAGES})"))?;
        match format::parse_number(if a.is_empty() { "0" } else { &a }) {
            Some(n) if n <= MAX_PAGES => break n,
            _ => s.say("Please try again.")?,
        }
    };
    let location = s.ask("Report location")?;
    let Some((service, container)) = location.strip_prefix('(').and_then(|r| r.split_once(')')) else {
        return s.say("Type the location as (File Service)File Drawer/Folder.").map_err(Stop::from);
    };
    let service = s.server.qualify(service);
    if s.server.fs.volume(&service).ok().flatten().is_none() {
        return s.say(&format!("{service} is not a volume of this server.")).map_err(Stop::from);
    }
    let now = crate::store::now_unix();
    let when = super::commands::local_date(now);
    let mut text = format!("Volume {v}\nDisk Usage Report-{when}\n\n");
    text.push_str(&format!("{:<24}{:>8}{:>8}  {:>8}{:>8}  {:>8}{:>8}{:>8}{:>8}{:>8}\n", "File Drawer", "Total", "", "Old Vers", "ions", "Pages vs", ". days", " since l", "ast ref", "erence"));
    text.push_str(&format!("{:<24}{:>8}{:>8}  {:>8}{:>8}  {:>8}{:>8}{:>8}{:>8}{:>8}\n", "", "files", "pages", "files", "pages", "< 30", "< 60", "< 90", "<180", "< Never"));
    for u in s.server.fs.disk_usage(&v, &pattern, min, now) {
        text.push_str(&format!(
            "{:<24}{:>8}{:>8}  {:>8}{:>8}  {:>8}{:>8}{:>8}{:>8}{:>8}\n",
            u.drawer, u.files, u.pages, u.old_files, u.old_pages, u.by_age[0], u.by_age[1], u.by_age[2], u.by_age[3], u.by_age[4]
        ));
    }
    match s.server.fs.write_report(&service, container, &format!("Disk Usage Report {when}"), &text, s.server.file_time()) {
        Some(()) => s.say("Done.").map_err(Stop::from),
        None => s.say("The specified file drawer was not found.").map_err(Stop::from),
    }
}

#[cfg(test)]
mod tests;
