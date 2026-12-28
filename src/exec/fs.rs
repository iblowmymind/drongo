//! The File Service context (FS): volumes, file drawers, desktops and the
//! activity commands, with the dialogues and texts of Services 11.0's own
//! File Service (`FSTTYExecAImpl`, `FSTTYExecBImpl`, `FSTTYExecCImpl`).
//! Create, Open, Close and Change Volume are the File Service 10.0
//! booklet's, Delete Volume is SDS 14's.  Drongo's volumes are folders,
//! not disk drives, so none asks for a drive.

use super::{Access, Command, Context, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::Name;
use crate::volumes::{rights, Added, Drawer, State, DESKTOPS};

mod backup;
pub use backup::COMMANDS as BACKUP_COMMANDS;

pub(super) const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::File)), access, when: super::always, run }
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
    cmd("Report Disk Usage", Access::LoggedOn, report_disk_usage),
    cmd("Reset Statistics", Access::Enabled, reset_statistics),
    cmd("Show Activity", Access::Anyone, show_activity),
    cmd("Show Statistics", Access::Anyone, show_statistics),
];

/// The most a page limit may be.
const MAX_PAGES: u32 = 2_147_483_647;

pub(super) fn problem(s: &mut Session, e: &impl std::fmt::Display) -> Outcome {
    s.say(&format!("Problem: {e}")).map_err(Stop::from)
}

/// The volume to work on, of those in `states`: chosen from a list, or
/// the only one (Services 11.0 FSCommonImpl entry 19).  None if there is
/// none or none was chosen.
pub(super) fn select_volume(s: &mut Session, states: &[State]) -> Result<Option<String>, Stop> {
    let none = match states {
        [State::Online] => "No online volumes.",
        [State::Open] => "No open volumes.",
        [State::Closed] => "No offline volumes.",
        _ => "No open or online volumes.",
    };
    select_volume_or(s, states, none)
}

fn select_volume_or(s: &mut Session, states: &[State], none: &str) -> Result<Option<String>, Stop> {
    let v: Vec<String> = s.server.fs.volumes().unwrap_or_default().into_iter().filter(|v| states.contains(&v.state)).map(|v| v.name).collect();
    match v.len() {
        0 => {
            s.indented(none)?;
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

const BUSY_DRAWER: &str = "File drawer busy";
const NO_DRAWER: &str = "File drawer not found";
const DRAWER_EXISTS: &str = "File drawer already exists";
const NO_DESKTOP: &str = "Desktop not found";
const NO_RIGHTS: &str = "Insufficient access.";
const ILLEGAL: &str = "Illegal character";
const DONE: &str = "Done";

fn indented(s: &mut Session, text: &str) -> Outcome {
    s.indented(text).map_err(Stop::from)
}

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

/// What the File Service says once started (Services 11.0
/// FSTTYExecAImpl entry 21).
pub fn on_start(s: &mut Session) -> Outcome {
    indented(s, "File Service is started.")
}

/// What it says as it stops (entry 22): who uses it, and each backup that
/// runs.  Its connections end at once, whatever was answered.
pub fn before_stop(s: &mut Session) -> Outcome {
    show_activity(s)?;
    for _ in s.server.file_backups() {
        s.say("Warning: Backup is running.")?;
    }
    Ok(())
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
    let Some(v) = select_volume_or(s, &[State::Open], "All open volumes are already online.")? else { return Ok(()) };
    s.say("Bringing volume online ...")?;
    s.indented(&format!("Validating Clearinghouse entry for: {v}"))?;
    match s.server.volume_online(&v) {
        Ok(()) => {
            s.indented("Done")?;
            s.say("Volume online.").map_err(Stop::from)
        }
        Err(e) => s.say(&e.to_string()).map_err(Stop::from),
    }
}

/// Offline Volume (entries 9 and 17): the volume's users are listed and
/// disconnected if the administrator says so; otherwise it stays online.
fn offline_volume(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, &[State::Online])? else { return Ok(()) };
    let users = s.server.filing_activity.on_volume(&v);
    show_connections(s, &users)?;
    if !users.is_empty() && !s.confirm("Disconnect active users")? {
        return indented(s, "Volume remains online.");
    }
    match s.server.volume_offline(&v, State::Open) {
        Ok(()) => indented(s, DONE),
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
fn ask_pages(s: &mut Session, prompt: &str, old: u32) -> Result<u32, Stop> {
    s.ask_number(&format!("{prompt} (type 0 for no limit) (0 .. {MAX_PAGES})"), 0..=MAX_PAGES, Some(old))
}

/// Change a copy of a drawer's access list until no more is wanted
/// (FSTTYExecBImpl entry 3): each right is offered as it is, none for a
/// new name.  A name on the list is taken as it is, so one no longer in
/// the Clearinghouse can be changed (SDS 14 fsadm5 FSChangeFileDrawer).
fn edit_access(s: &mut Session, access: &mut Vec<(String, u8)>) -> Outcome {
    loop {
        let known: Vec<String> = access.iter().map(|(m, _)| m.clone()).collect();
        let member = ask_member(s, &known)?;
        let at = access.iter().position(|(m, _)| m.eq_ignore_ascii_case(&member));
        let had = at.map_or(0, |i| access[i].1);
        if at.is_none() {
            s.indented("Adding new name to access list")?;
        }
        let mut r = 0;
        for (bit, what) in [(rights::READ, "read"), (rights::WRITE, "write"), (rights::ADD, "add"), (rights::REMOVE, "remove"), (rights::OWNER, "change the access list")] {
            if s.confirm_default(&format!("    Permission to {what}?"), had & bit != 0)? {
                r |= bit;
            }
        }
        match at {
            Some(i) if r == 0 => {
                s.indented("Deleting name from access list")?;
                access.remove(i);
            }
            Some(i) => access[i].1 = r,
            None if r == 0 => {}
            None => access.push((member, r)),
        }
        if !s.confirm("Make another change to access list?")? {
            return Ok(());
        }
    }
}

/// What the Clearinghouse says against a name, after the name
/// (FSCommonImpl entry 20).
fn say_refused(s: &mut Session, name: &Name, why: &crate::chs::Error) -> Outcome {
    s.say(&format!("{name}  {}", super::selfreg::clearinghouse_problem(why))).map_err(Stop::from)
}

/// The most characters a Clearinghouse name has.
const MAX_NAME: usize = 82;

/// A name for an access list, asked until it is one (FSTTYExecBImpl
/// entries 3, 20 and 26): one with no `*` must be in the Clearinghouse and
/// is taken as its distinguished name; a part is all `*` or has none, a
/// wild domain needs a wild name and a wild organization a wild domain,
/// and a named domain must be there.
fn ask_member(s: &mut Session, known: &[String]) -> Result<String, Stop> {
    loop {
        let typed = s.ask_needed("Enter User, Alias, or Group Name", "")?;
        let n = Name::parse(&s.server.qualify(&typed), &s.server.chs.default);
        if let Some(k) = known.iter().find(|k| k.eq_ignore_ascii_case(&n.to_string())) {
            return Ok(k.clone());
        }
        let parts = [&n.object, &n.domain, &n.organization];
        if !parts.iter().any(|p| p.contains('*')) {
            match s.server.chs.lookup(&n) {
                Ok(d) => return Ok(d.to_string()),
                Err(e) => say_refused(s, &n, &e)?,
            }
            continue;
        }
        let [name, domain, organization] = parts.map(|p| p == "*");
        if parts.iter().any(|p| p.contains('*') && *p != "*") {
            s.indented(ILLEGAL)?;
        } else if organization && !(domain && name) {
            s.say("Illegal organization name.")?;
        } else if domain && !name {
            s.say("Illegal domain name.")?;
        } else if !organization && !s.server.chs.organization_exists(&n.organization) {
            s.say("The organization name was not found.")?;
        } else if !domain && !s.server.chs.domain_exists(&n.organization, &n.domain) {
            s.say("The domain name was not found.")?;
        } else {
            return Ok(n.to_string());
        }
    }
}

/// An owner's name, asked until it is an individual's (entries 2 and 11);
/// None once the Clearinghouse has refused one.
fn ask_owner(s: &mut Session, prompt: &str, offered: &str) -> Result<Option<String>, Stop> {
    loop {
        let typed = s.ask_needed(prompt, offered)?;
        if !offered.is_empty() && typed.eq_ignore_ascii_case(offered) {
            return Ok(Some(offered.to_string()));
        }
        if typed.contains(['*', '#']) || typed.chars().count() > MAX_NAME {
            s.indented(ILLEGAL)?;
            continue;
        }
        let n = Name::parse(&s.server.qualify(&typed), &s.server.chs.default);
        match s.server.chs.lookup(&n) {
            Ok(d) if s.server.chs.retrieve_item(&d, crate::chs::property::USER).is_err() => s.indented("Name must be an individual")?,
            Ok(d) => return Ok(Some(d.to_string())),
            Err(e) => {
                say_refused(s, &n, &e)?;
                return Ok(None);
            }
        }
    }
}

/// A new drawer's name, asked until it is one, `offered` being the name it
/// has.  SDS 14 (fsadm5 GetDrawerName) refuses more characters than
/// Services 11.0 does; Drongo takes `*` (see `drawer_name_problem`).
fn ask_new_drawer_name(s: &mut Session, prompt: &str, offered: &str) -> Result<String, Stop> {
    loop {
        let name = s.ask_needed(prompt, offered)?;
        if name == offered {
            return Ok(name);
        }
        match crate::volumes::drawer_name_problem(&name) {
            Some(why) if why.starts_with(ILLEGAL) => s.indented(ILLEGAL)?,
            Some(why) => s.say(&why)?,
            None => return Ok(name),
        }
    }
}

/// A drawer about to be added: who owns it and who else may use it.
struct NewDrawer {
    owner: String,
    pages: u32,
    access: Vec<(String, u8)>,
}

/// The questions after a new drawer's name (FSTTYExecBImpl entry 11);
/// `pages` says whether it can have a page limit.
fn ask_new_drawer(s: &mut Session, pages: bool) -> Result<Option<NewDrawer>, Stop> {
    let Some(owner) = ask_owner(s, "Owner's name", "")? else { return Ok(None) };
    let pages = if pages { ask_pages(s, "Page limit", 0)? } else { 0 };
    s.indented(&format!("{owner} is granted full access."))?;
    let mut access = vec![(owner.clone(), rights::ALL)];
    if s.confirm_default("Change Access List?", false)? {
        edit_access(s, &mut access)?;
    }
    Ok(Some(NewDrawer { owner, pages, access }))
}

/// Finish adding a drawer: its access list, and what came of it.
fn drawer_added(s: &mut Session, volume: &str, name: &str, access: Vec<(String, u8)>, came: crate::volumes::Result<Added>) -> Outcome {
    match came {
        Ok(Added::Yes) => {}
        Ok(Added::Exists) => return indented(s, DRAWER_EXISTS),
        Ok(Added::Full) => return indented(s, "The volume holds no more file drawers."),
        Err(e) => return problem(s, &e),
    }
    let changed = s.server.fs.drawer(volume, name).and_then(|d| match d {
        Some(d) if d.access != access => s.server.fs.change_drawer(volume, name, &Drawer { access, ..d }),
        _ => Ok(true),
    });
    s.server.volumes_changed();
    match changed {
        Ok(_) => indented(s, DONE),
        Err(e) => problem(s, &e),
    }
}

fn add_file_drawer(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let name = ask_new_drawer_name(s, "File drawer name", "")?;
    let Some(new) = ask_new_drawer(s, true)? else { return Ok(()) };
    let came = s.server.fs.add_drawer(&v, &name, &new.owner, new.pages);
    drawer_added(s, &v, &name, new.access, came)
}

/// Drongo: a drawer that serves a folder of the host in place (a mirror
/// of an archive, say), with no copy.
fn add_host_file_drawer(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let name = ask_new_drawer_name(s, "File drawer name", "")?;
    let folder = s.ask("Host folder")?;
    if folder.is_empty() {
        return Ok(());
    }
    let folder = std::path::PathBuf::from(folder);
    if !folder.is_dir() {
        return indented(s, &format!("No host folder {}.", folder.display()));
    }
    let Some(new) = ask_new_drawer(s, false)? else { return Ok(()) };
    let came = s.server.fs.add_host_drawer(&v, &name, &new.owner, &folder);
    drawer_added(s, &v, &name, new.access, came)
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

/// The rights the user has to the drawer of `container`, `Drawer/Folder`.
fn container_rights(s: &Session, volume: &str, container: &str) -> u8 {
    let drawer = container.split('/').find(|p| !p.is_empty()).unwrap_or_default();
    s.server.fs.drawer(volume, drawer).ok().flatten().map_or(0, |d| user_rights(s, &d))
}

/// The drawers of a volume that match a name or pattern, the Desktops
/// directory aside.  Rule: a drawer by the very name typed is the one
/// meant, whatever else its `*` would match, so that nothing is done to
/// another.  (Services takes the first the pattern finds.)
fn matching_drawers(s: &Session, volume: &str, typed: &str) -> Vec<Drawer> {
    let mut found: Vec<Drawer> =
        s.server.fs.drawers(volume).unwrap_or_default().into_iter().filter(|d| crate::chs::matches(typed, &d.name) && !d.name.eq_ignore_ascii_case(DESKTOPS)).collect();
    if found.iter().any(|d| d.name.eq_ignore_ascii_case(typed)) {
        found.retain(|d| d.name.eq_ignore_ascii_case(typed));
    }
    found
}

/// Ask for a drawer the user may change, until it is one.
fn ask_drawer_to_change(s: &mut Session, volume: &str) -> Result<Drawer, Stop> {
    let mut typed = String::new();
    loop {
        typed = s.ask_needed("File drawer name", &typed)?;
        match matching_drawers(s, volume, &typed).into_iter().next() {
            None => s.indented(NO_DRAWER)?,
            Some(d) if user_rights(s, &d) & rights::OWNER == 0 => s.indented(NO_RIGHTS)?,
            Some(d) => return Ok(d),
        }
    }
}

/// Change File Drawer (FSTTYExecBImpl entry 12): an enabled user may
/// change everything, a logged on user with the right to it the access
/// list alone.  The changes are made together once confirmed.
fn change_file_drawer(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let old = ask_drawer_to_change(s, &v)?;
    let mut new = old.clone();
    if enabled(s) {
        new.name = ask_new_drawer_name(s, "New file drawer name", &old.name)?;
        new.owner = loop {
            if let Some(owner) = ask_owner(s, "New owner's name", &old.owner)? {
                break owner;
            }
        };
        new.page_limit = ask_pages(s, "New page limit", old.page_limit)?;
    }
    if s.confirm_default("Change Access List?", false)? {
        edit_access(s, &mut new.access)?;
    }
    if new == old || !s.confirm("Confirm the above changes")? {
        return indented(s, "No changes made.");
    }
    let refused = if new.name != old.name && s.server.filing_activity.in_use(&v, &old.name, std::path::Path::new("")) {
        BUSY_DRAWER
    } else {
        match s.server.fs.change_drawer(&v, &old.name, &new) {
            Ok(true) => {
                s.server.volumes_changed();
                return indented(s, DONE);
            }
            Ok(false) => DRAWER_EXISTS,
            Err(e) => return problem(s, &e),
        }
    };
    s.indented(refused)?;
    indented(s, "No changes made.")
}

/// Delete File Drawer (FSTTYExecAImpl entries 13 and 24): each drawer a
/// pattern finds is asked for, one named outright only when it holds
/// something.
fn delete_file_drawer(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let mut typed = String::new();
    let found = loop {
        typed = s.ask_needed("File drawer name", &typed)?;
        let found = matching_drawers(s, &v, &typed);
        if !found.is_empty() {
            break found;
        }
        s.indented(NO_DRAWER)?;
    };
    let mut done = true;
    for d in found.into_iter().map(|d| d.name) {
        if !d.eq_ignore_ascii_case(&typed) && !s.confirm(&format!("Delete {d}?"))? {
            continue;
        }
        if crate::xns::filing::tree::is_empty(&s.server.fs.drawer_dir(&v, &d)) {
            s.indented("This file drawer is empty.  Deleting...")?;
        } else if !s.confirm("File drawer is not empty.  Delete it anyway?")? {
            continue;
        }
        done = false;
        if s.server.filing_activity.in_use(&v, &d, std::path::Path::new("")) {
            s.indented(BUSY_DRAWER)?;
        } else {
            match s.server.fs.delete_drawer(&v, &d) {
                Ok(()) => done = true,
                Err(e) => problem(s, &e)?,
            }
        }
        if !done {
            s.indented("File drawer not deleted")?;
        }
    }
    s.server.volumes_changed();
    if done { indented(s, DONE) } else { Ok(()) }
}

/// "read, write, add, remove, change access", as List File Drawers says.
fn rights_text(r: u8) -> String {
    let names = [(rights::READ, "read"), (rights::WRITE, "write"), (rights::ADD, "add"), (rights::REMOVE, "remove"), (rights::OWNER, "change access")];
    names.iter().filter(|(b, _)| r & b != 0).map(|(_, n)| *n).collect::<Vec<_>>().join(", ")
}

/// The columns the lists of a drawer's attributes start in.
const LABEL: usize = 2;
const VALUE: usize = 10;
const RIGHTS: usize = 14;

fn attribute(out: &mut String, label: &str, value: &str) {
    to_column(out, LABEL);
    out.push_str(label);
    to_column(out, VALUE);
    out.push_str(value);
    out.push('\n');
}

/// List File Drawers (FSTTYExecBImpl entries 5, 7, 9, 13 and 25).
fn list_file_drawers(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let pattern = s.ask_default("File drawer name", "*")?;
    let owner = s.confirm_default("Show file drawer owner?", false)?;
    let sizes = s.confirm_default("Show file drawer sizes?", false)?;
    let access = s.confirm_default("Show file drawer access Lists?", false)?;
    let found: Vec<Drawer> = s.server.fs.drawers(&v).unwrap_or_default().into_iter().filter(|d| crate::chs::matches(&pattern, &d.name)).collect();
    if found.is_empty() {
        return s.say(if pattern == "*" { "No file drawers" } else { NO_DRAWER }).map_err(Stop::from);
    }
    let mut out = String::new();
    let mut total = 0;
    for d in &found {
        out.push_str(&format!("{}\n", d.name));
        if d.name.eq_ignore_ascii_case(DESKTOPS) {
            to_column(&mut out, LABEL);
            out.push_str("Not a file drawer.\n");
        }
        if let Some(h) = &d.host {
            attribute(&mut out, "folder:", &h.display().to_string());
        }
        if owner && !d.owner.is_empty() {
            attribute(&mut out, "owner:", &d.owner);
        }
        if sizes {
            let pages = s.server.fs.pages(&v, &d.name);
            total += pages;
            let limit = if d.page_limit == 0 { String::new() } else { format!(" used out of {}", d.page_limit) };
            attribute(&mut out, "size:", &format!("{pages} disk pages{limit}"));
        }
        if access {
            to_column(&mut out, LABEL);
            out.push_str("access list:\n");
            if d.access.is_empty() {
                attribute(&mut out, "", "No one has access to this file drawer.");
            }
            for (m, r) in &d.access {
                attribute(&mut out, "", m);
                to_column(&mut out, RIGHTS);
                out.push_str(&if *r == 0 { "no permissions\n".to_string() } else { format!("permission to {}\n", rights_text(*r)) });
            }
        }
    }
    if sizes && found.len() > 1 {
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

/// List Desktops (FSTTYExecAImpl entries 4, 27 and 30).
fn list_desktops(s: &mut Session) -> Outcome {
    const PAGES: usize = 42;
    const CREATED: usize = 49;
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let list = s.server.fs.desktops(&v);
    if list.is_empty() {
        return indented(s, "No Desktops");
    }
    let row = |out: &mut String, name: &str, pages: &str, created: &str| {
        out.push_str(name);
        to_column(out, PAGES);
        out.push_str(pages);
        to_column(out, CREATED);
        out.push_str(created);
        out.push('\n');
    };
    let mut out = String::new();
    row(&mut out, "Desktop Name", "Pages", "Created");
    for d in &list {
        row(&mut out, &d.name, &d.pages.to_string(), &super::commands::local_date(d.created));
    }
    out.push_str(&format!("Total space used by listed desktops: {} disk pages\n", list.iter().map(|d| d.pages).sum::<u64>()));
    s.term.put(&out).map_err(Stop::from)
}

/// Delete one desktop, saying what stopped it: any user their own, an
/// enabled user anyone's.
fn delete_one_desktop(s: &mut Session, volume: &str, name: &str) -> Result<bool, Stop> {
    let default = &s.server.chs.default;
    let own = s.user().is_some_and(|u| Name::parse(&u.name, default) == Name::parse(name, default));
    let refused = if !own && !enabled(s) {
        NO_RIGHTS
    } else {
        match s.server.fs.desktop_host_name(volume, name) {
            None => NO_DESKTOP,
            Some(host) if s.server.filing_activity.in_use(volume, DESKTOPS, std::path::Path::new(&host)) => "Desktop busy",
            Some(_) => match s.server.fs.delete_desktop(volume, name) {
                Ok(true) => return Ok(true),
                Ok(false) => NO_DESKTOP,
                Err(e) => {
                    problem(s, &e)?;
                    return Ok(false);
                }
            },
        }
    };
    s.indented(refused)?;
    Ok(false)
}

/// Delete Desktop (FSTTYExecAImpl entries 12 and 29).  A name asks
/// "Confirm" and then looks for it; a pattern asks for each desktop it
/// matches, "*" alone those of the server's domain (Guide, Recovering File
/// Service disk space by deleting obsolete desktops).
fn delete_desktop(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let typed = s.ask_needed("Desktop Name", "")?;
    let pattern = typed.contains(['*', '#']);
    if !pattern && !s.confirm_default("Confirm", true)? {
        return indented(s, DONE);
    }
    let full = Name::parse(&s.server.qualify(&typed), &s.server.chs.default);
    let named = |desktop: &str| desktop.eq_ignore_ascii_case(&typed) || crate::chs::covers(&full, &Name::parse(desktop, &s.server.chs.default));
    let found: Vec<String> = s.server.fs.desktops(&v).into_iter().map(|d| d.name).filter(|d| named(d)).collect();
    if found.is_empty() {
        return indented(s, NO_DESKTOP);
    }
    for d in found {
        if pattern && !s.confirm(&format!("Delete {d}?"))? {
            continue;
        }
        if delete_one_desktop(s, &v, &d)? {
            s.indented(DONE)?;
        } else if pattern {
            s.indented("Desktop not deleted")?;
        }
    }
    Ok(())
}

// --- File Service activity commands ---

/// Show Activity: each remote connection's user, volume, start and last
/// action, times of day.
fn show_activity(s: &mut Session) -> Outcome {
    let list = s.server.filing_activity.connections();
    show_connections(s, &list)
}

/// A table of connections (FSTTYExecAImpl entries 17, 25 and 26).
fn show_connections(s: &mut Session, list: &[crate::xns::filing::activity::Connection]) -> Outcome {
    if list.is_empty() {
        return indented(s, "No active users.");
    }
    let row = |out: &mut String, cells: [&str; 4]| {
        for (cell, column) in cells.into_iter().zip([0, 37, 54, 67]) {
            to_column(out, column);
            out.push_str(cell);
        }
        out.push('\n');
    };
    let mut out = String::new();
    row(&mut out, ["User Name", "Volume Name", "Start time", "Last Action"]);
    let time = super::format::local_clock;
    for c in list {
        row(&mut out, [&c.user, c.volume.split(':').next().unwrap_or(""), &time(c.start), &time(c.last)]);
    }
    s.term.put(&out).map_err(Stop::from)
}

/// Show Statistics (FSTTYExecAImpl entry 15).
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
        out.push_str(&format!("{n:>10} {what}\n"));
    }
    s.term.put(&out).map_err(Stop::from)
}

fn reset_statistics(s: &mut Session) -> Outcome {
    s.server.filing_activity.reset();
    indented(s, DONE)
}

/// Delete Old Versions (FSTTYExecCImpl entries 4, 6 and 11), for a user
/// who may write or remove (Guide).
fn delete_old_versions(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let mut container = String::new();
    loop {
        container = s.ask_needed("Container", &container)?;
        if s.server.fs.has_container(&v, &container) {
            break;
        }
        s.indented("Container not found")?;
    }
    let pattern = s.ask_default("File name", "*")?;
    let keep = s.ask_number("Number of versions to keep (1 .. 65534)", 1..=65_534, Some(1))? as usize;
    let all = s.confirm("Consider all levels")?;
    let each = s.confirm("Confirm each delete")?;
    if container_rights(s, &v, &container) & (rights::WRITE | rights::REMOVE) == 0 {
        return s.say(&format!("Could not process old version of directory {container}:  {NO_RIGHTS}")).map_err(Stop::from);
    }
    let Some(old) = s.server.fs.old_versions(&v, &container, &pattern, keep, all).filter(|o| o.matched) else {
        return indented(s, "File name not found");
    };
    let (mut files, mut pages) = (0, 0);
    let mut directory = "";
    for o in &old.files {
        if o.container != directory {
            directory = &o.container;
            s.say(directory)?;
        }
        if each && !s.confirm_default(&format!("Delete {}?", o.name), true)? {
            continue;
        }
        let what = if each { "" } else { &o.name };
        let came = match s.server.fs.delete_version(o) {
            Ok(()) => {
                files += 1;
                pages += o.pages;
                "deleted".to_string()
            }
            Err(e) => e.to_string(),
        };
        s.indented(&format!("{what}...{came}"))?;
    }
    if files > 0 {
        s.say(&format!("{files} files, {pages} disk pages deleted"))?;
    } else {
        s.indented("No old versions deleted")?;
    }
    s.say(DONE).map_err(Stop::from)
}

/// The report of Report Disk Usage (DiskUsageCommandImpl entries 4, 6 and
/// 14): under each drawer's name a line of numbers, right-aligned below
/// the headings with at least two blanks before each.
fn disk_usage_report(volume: &str, title: &str, usage: &[crate::volumes::Usage]) -> String {
    let mut text = format!("Volume {volume}\n{title}\n\n");
    text.push_str("File Drawer    Total             Old Versions          Pages vs. days since last reference\n");
    text.push_str("           files    pages       files    pages      < 30     < 60     < 90     <180   < Never");
    for u in usage {
        text.push_str(&format!("\n{}\n", u.drawer));
        let ages = u.by_age.into_iter().zip([10, 9, 9, 9, 10]);
        for (n, width) in [(u.files, 16), (u.pages, 9), (u.old_files, 12), (u.old_pages, 9)].into_iter().chain(ages) {
            let n = n.to_string();
            text.push_str(&" ".repeat(usize::checked_sub(width, n.len()).filter(|b| *b > 0).unwrap_or(2)));
            text.push_str(&n);
        }
    }
    text.push('\n');
    text
}

/// Report Disk Usage (FSTTYExecCImpl entry 3): a document in the report
/// location, `(File Service)File Drawer/Folder` on this server.
fn report_disk_usage(s: &mut Session) -> Outcome {
    let Some(v) = select_volume(s, SERVED)? else { return Ok(()) };
    let pattern = s.ask_default("File drawer name", "*")?;
    let min = s.ask_number(&format!("Enter the minimum file drawer size (0 .. {MAX_PAGES})"), 0..=MAX_PAGES, Some(0))?;
    let location = s.ask_needed("Report location", "")?;
    let refused = |s: &mut Session, why: &str| indented(s, &format!("Problem with report location:  {why}"));
    let Some((service, container)) = location.strip_prefix('(').and_then(|r| r.split_once(')')) else {
        return refused(s, "bad pathname");
    };
    let service = s.server.qualify(service);
    if s.server.fs.volume(&service).ok().flatten().is_none() {
        return refused(s, "That service is unknown.");
    }
    if !s.server.fs.has_container(&service, container) {
        return refused(s, "File not found.");
    }
    if container_rights(s, &service, container) & (rights::ADD | rights::OWNER) == 0 {
        return refused(s, NO_RIGHTS);
    }
    let now = crate::store::now_unix();
    let title = format!("Disk Usage Report-{}", super::format::for_clock(crate::time::Shift::NONE, || super::format::pilot_zoneless(now)));
    let usage = s.server.fs.disk_usage(&v, &pattern, min.into(), now);
    for u in &usage {
        s.indented(&format!("{}...", u.drawer))?;
    }
    if usage.is_empty() {
        return indented(s, NO_DRAWER);
    }
    match s.server.fs.write_report(&service, container, &title, &disk_usage_report(&v, &title, &usage), s.server.file_time()) {
        Some(()) => indented(s, DONE),
        None => refused(s, "File not found."),
    }
}

#[cfg(test)]
mod tests;
