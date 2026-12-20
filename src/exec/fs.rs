//! The File Service context (FS): volumes, file drawers, desktops and the
//! activity commands, as the File Service 10.0 booklet and the Services
//! Maintenance Guide show them, with SDS 14's fsadm5 messages where the
//! booklet shows none (Delete Volume is SDS's).  Drongo's volumes are
//! folders, not disk drives, so Create Volume and Open Volume ask for no
//! drive; List Volumes is Drongo's own.

use super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::volumes::{rights, State, DESKTOPS};
use super::format;

mod backup;
pub use backup::COMMANDS as BACKUP_COMMANDS;

pub(super) const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::File), access, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add File Drawer", Access::Enabled, add_file_drawer),
    cmd("Add Host File Drawer", Access::Enabled, add_host_file_drawer),
    cmd("Change File Drawer", Access::Enabled, change_file_drawer),
    cmd("Change Volume", Access::Enabled, change_volume),
    cmd("Close Volume", Access::Enabled, close_volume),
    cmd("Create Volume", Access::Enabled, create_volume),
    cmd("Delete Desktop", Access::LoggedOn, delete_desktop),
    cmd("Delete File Drawer", Access::Enabled, delete_file_drawer),
    cmd("Delete Old Versions", Access::Enabled, delete_old_versions),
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
        let member = ask_chs_name(s, "Enter User, Alias, or Group Name", true, true)?;
        if !member.is_empty() {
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
fn ask_chs_name(s: &mut Session, prompt: &str, wild: bool, empty: bool) -> Result<String, Stop> {
    const MAX_NAME: usize = 82;
    const NOT_VALID: &str = "User, alias, or group name could not be validated.";
    loop {
        let typed = s.ask(prompt)?;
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
        let parts = [&n.object, &n.domain, &n.organization];
        if parts.iter().any(|p| p.contains('*')) {
            if !wild {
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
/// again); empty when nothing is typed.
fn ask_new_drawer_name(s: &mut Session, prompt: &str) -> Result<String, Stop> {
    loop {
        let name = s.ask(prompt)?;
        match crate::volumes::drawer_name_problem(&name) {
            Some(why) => s.say(&why)?,
            None => return Ok(name),
        }
    }
}

fn add_file_drawer(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let name = ask_new_drawer_name(s, "File drawer name")?;
    if name.is_empty() {
        return Ok(());
    }
    if s.server.fs.drawer(&v, &name).ok().flatten().is_some() {
        return s.say(&format!("File drawer {name} already exists.")).map_err(Stop::from);
    }
    let owner = ask_chs_name(s, "Owner's name", false, false)?;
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
    let name = ask_new_drawer_name(s, "File drawer name")?;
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
    let owner = ask_chs_name(s, "Owner's name", false, false)?;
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
    let new_name = ask_new_drawer_name(s, "New file drawer name")?;
    let new_name = if new_name.is_empty() { d.name.clone() } else { new_name };
    let owner = ask_chs_name(s, "New owner's name", false, true)?;
    let owner = if owner.is_empty() { d.owner.clone() } else { owner };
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
    if pattern.eq_ignore_ascii_case(DESKTOPS) {
        return s.say("Desktops cannot be deleted.").map_err(Stop::from);
    }
    let found: Vec<String> =
        s.server.fs.drawers(&v).unwrap_or_default().into_iter().filter(|d| crate::chs::matches(&pattern, &d.name) && !d.name.eq_ignore_ascii_case(DESKTOPS)).map(|d| d.name).collect();
    if found.is_empty() {
        return s.say(&format!("No file drawer matching {pattern}.")).map_err(Stop::from);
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

// --- Volumes (Change Volume: booklet; Delete Volume: SDS 14) ---

/// Change Volume: rename a volume that is open and off-line.
fn change_volume(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, &[State::Open])? else { return Ok(()) };
    let typed = s.ask("New volume name")?;
    if typed.is_empty() {
        return s.say("No changes made.").map_err(Stop::from);
    }
    let new = s.server.qualify(&typed);
    if !s.confirm(&format!("Confirm {v} -> {new}"))? {
        return s.say("No changes made.").map_err(Stop::from);
    }
    match s.server.fs.rename(&v, &new) {
        Ok(true) => {
            s.server.refresh_services();
            s.say("Done.").map_err(Stop::from)
        }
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
    match s.server.fs.delete(&name) {
        Ok(()) => {
            s.server.refresh_services();
            s.say("Volume deleted.").map_err(Stop::from)
        }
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
    out.push_str(&format!("Total space used by listed desktops: {total} disk pages\n"));
    s.term.put(&out).map_err(Stop::from)
}

/// Delete Desktop: any user their own desktop, an enabled user anyone's.
fn delete_desktop(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let typed = s.ask("Desktop Name")?;
    if typed.is_empty() {
        return Ok(());
    }
    let Some(d) = s.server.fs.desktops(&v).into_iter().find(|d| d.name.eq_ignore_ascii_case(&typed)) else {
        return s.say("The specified desktop name was not found.").map_err(Stop::from);
    };
    let enabled = matches!(s.logon, super::Logon::Enabled(_)) || s.genesis();
    let own = match &s.logon {
        super::Logon::On(u) | super::Logon::Enabled(u) => u.name.eq_ignore_ascii_case(&d.name) || u.name.split(':').next().is_some_and(|o| o.eq_ignore_ascii_case(&d.name)),
        super::Logon::Off => false,
    };
    if !own && !enabled {
        return s.say("Insufficient access rights.").map_err(Stop::from);
    }
    if !s.confirm(&format!("Delete {}?", d.name))? {
        return Ok(());
    }
    match s.server.fs.delete_desktop(&v, &d.name) {
        Ok(true) => s.say("Done.").map_err(Stop::from),
        Ok(false) => s.say("The specified desktop name was not found.").map_err(Stop::from),
        Err(_) => s.say("That desktop is in use.  Please try again later.").map_err(Stop::from),
    }
}

// --- File Service activity commands ---

/// Show Activity: each remote connection's user, volume, start and last
/// action (SDS 14's columns); "No Activity." if there is none.
fn show_activity(s: &mut Session) -> Outcome {
    let list = s.server.filing_activity.connections();
    if list.is_empty() {
        return s.say("No Activity.").map_err(Stop::from);
    }
    let uw = list.iter().map(|c| c.user.len()).max().unwrap_or(0).max("User Name".len());
    let vw = list.iter().map(|c| c.volume.len()).max().unwrap_or(0).max("Volume Name".len());
    let mut out = format!("{:<uw$}  {:<vw$}  {:<20}  Last Action\n", "User Name", "Volume Name", "Start Time");
    for c in list {
        out.push_str(&format!("{:<uw$}  {:<vw$}  {:<20}  {}\n", c.user, c.volume, super::commands::local_date(c.start), super::commands::local_date(c.last)));
    }
    s.term.put(&out).map_err(Stop::from)
}

/// Show Statistics: what the booklet lists, since the last reset or start.
fn show_statistics(s: &mut Session) -> Outcome {
    let st = s.server.filing_activity.statistics();
    let length = |x: i64| format::duration(x);
    let out = format!(
        "Statistics since {}\n\
         Total number of connections: {}\n\
         Maximum length of connection: {}\n\
         Minimum length of connection: {}\n\
         Average length of connection: {}\n\
         Total number of Open operations: {}\n\
         Number of files deleted: {}\n\
         Number of files stored: {}\n\
         Number of files retrieved: {}\n\
         Number of List operations: {}\n",
        super::commands::local_date(st.since),
        st.connections,
        length(st.longest),
        length(st.shortest.unwrap_or(0)),
        length(st.average()),
        st.opens,
        st.deletes,
        st.stores,
        st.retrieves,
        st.lists,
    );
    s.term.put(&out).map_err(Stop::from)
}

fn reset_statistics(s: &mut Session) -> Outcome {
    if s.confirm("Reset statistics")? {
        s.server.filing_activity.reset();
        s.say("Done.")?;
    }
    Ok(())
}

/// Delete Old Versions: the booklet's prompts (Container, file name or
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
