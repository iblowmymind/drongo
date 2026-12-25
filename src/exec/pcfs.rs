//! The PC File Service context (PCFS): the net shares PCs connect to, the
//! directories behind them, the files PCs have open, and the names they
//! see files by.  Commands, questions and answers are those of Services
//! 11.0 (`PCFileTTYExecAImpl`, `PCFileTTYExecBImpl`, `PCFileCommandImpl`);
//! the 1988 Services Maintenance Guide, chapter 7, shows them.

use super::fs::{problem, select_volume, to_column};
use super::input::{ask_on, Echo};
use super::{Access, Command, Context, Logon, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::pcfs::service::{OpenFile, Statistics};
use crate::pcfs::{names, offered_under, share_name, Added, NetShare, Rights, Trouble, MAX_PASSWORD, MOST_SESSIONS, USUAL_SESSIONS};
use crate::volumes::State;
use crate::xns::filing::local::{As, Local};
use crate::xns::filing::tree::{Child, Node};
use crate::xns::filing::{AccessProblem, Fail};
use crate::xns::xchar;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::PcFile)), access, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Directory", Access::Enabled, add_directory),
    cmd("Add Net Share", Access::Enabled, add_net_share),
    cmd("Change Net Share", Access::Enabled, change_net_share),
    cmd("Close File", Access::Enabled, close_file),
    cmd("Delete Directory", Access::Enabled, delete_directory),
    cmd("List Directory", Access::LoggedOn, list_directory),
    cmd("List Net Shares", Access::Anyone, list_net_shares),
    cmd("List Open Files", Access::Enabled, list_open_files),
    cmd("Remove Net Share", Access::Enabled, remove_net_share),
    cmd("Reset Statistics", Access::Enabled, reset_statistics),
    cmd("Show Activity", Access::Anyone, show_activity),
    cmd("Show Name Translation", Access::LoggedOn, show_name_translation),
    cmd("Show Statistics", Access::Anyone, show_statistics),
];

const DIRECTORY: &str = "Directory pathname";
const XEROX_FORM: &str = "Please enter the directory pathname in Xerox form.";
const NETWORK_NAME: &str = "Network Name";
const NOT_IN_LIST: &str = "Network name not in net share list";
const INVALID_NAME: &str = "Invalid network name";
const NO_DIRECTORY: &str = "The directory does not exist.";
const DIRECTORY_IN_USE: &str = "The directory is in use. Try again later.";
const NOT_A_DIRECTORY: &str = "Not a directory.";
const TROUBLE: &str = "Unexpected error while accessing file.";
const DONE: &str = "Done.";
pub(super) const NOT_STARTED: &str = "PC File Service not started";
/// The most characters a pathname typed here may have.
const MAX_PATHNAME: usize = 300;
/// Where the lists of net shares and open files put their values.
const LABEL: usize = 5;
const VALUE: usize = 30;

fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

/// The files of a volume, for the user at the Executive: all of them for
/// one who is enabled.
fn files(s: &Session, volume: &str) -> Option<(Local, u16)> {
    let user = s.user().map_or_else(|| s.server.name(), |u| u.name.clone());
    let n = crate::chs::Name::parse(&user, &s.server.chs.default);
    let user = [n.organization, n.domain, n.object];
    let by = if matches!(s.logon, Logon::Enabled(_)) || s.genesis() { As::Service(user) } else { As::User(user) };
    crate::pcfs::files(&s.server, by, volume)
}

fn ask_volume(s: &mut Session) -> Result<Option<(Local, u16, String)>, Stop> {
    let Some(volume) = select_volume(s, &[State::Online])? else { return Ok(None) };
    Ok(files(s, &volume).map(|(f, v)| (f, v, volume)))
}

/// Ask for a pathname; one that must be given is asked until it is.
fn ask_pathname(s: &mut Session, prompt: &str, needed: bool, was: &str) -> Result<String, Stop> {
    s.ask_until(prompt, was, |a| match a.len() {
        0 if needed => Err("Minimum number of characters is 1"),
        n if n > MAX_PATHNAME => Err("Too many characters"),
        _ => Ok(a.to_string()),
    })
}

/// What stands in the way of a directory's files.
fn directory_problem(e: &Fail) -> &'static str {
    match e {
        Fail::Access(AccessProblem::FileNotFound) => NO_DIRECTORY,
        Fail::Access(AccessProblem::FileInUse | AccessProblem::FileOpen) => DIRECTORY_IN_USE,
        _ => access_problem(e),
    }
}

fn access_problem(e: &Fail) -> &'static str {
    match e {
        Fail::Access(AccessProblem::AccessRightsInsufficient) => "Insufficient access.",
        Fail::Access(AccessProblem::AccessRightsIndeterminate) => "Access cannot be determined.",
        _ => TROUBLE,
    }
}

/// A net share's name as typed: in capitals, `/` and `\` alike.
fn ask_share_name(s: &mut Session, prompt: &str, was: &str) -> Result<String, Stop> {
    Ok(s.ask_needed(prompt, was)?.replace('/', "\\").to_ascii_uppercase())
}

/// Ask for a net share by name until it is one of the list.
fn ask_listed_share(s: &mut Session) -> Result<NetShare, Stop> {
    let mut name = String::new();
    loop {
        name = ask_share_name(s, NETWORK_NAME, &name)?;
        match s.server.pcfs.shares.named(&name) {
            Some(share) => return Ok(share),
            None => s.say(NOT_IN_LIST)?,
        }
    }
}

fn ask_password(s: &mut Session, was: &str) -> Result<String, Stop> {
    loop {
        let typed = ask_on(&mut s.term, "Subtree password (enter return for no password)", Echo::Hidden, was)?;
        if typed.len() <= MAX_PASSWORD {
            return Ok(typed);
        }
        s.say(&format!("Maximum number of characters is {MAX_PASSWORD}"))?;
    }
}

fn ask_rights(s: &mut Session, was: Rights) -> Result<Rights, Stop> {
    let at = Rights::ALL.iter().position(|r| *r == was);
    Ok(Rights::ALL[s.choose_default("Select subtree permissions", &Rights::ALL.map(Rights::name), at)?])
}

/// The name of a new net share (entry 14): its directory's pathname if
/// PCs can use it, else one that is asked for.
fn ask_new_share_name(s: &mut Session, pathname: &str) -> Result<String, Stop> {
    let own = share_name(pathname);
    if !names::is_share_name(&own) {
        s.say("This directory pathname cannot be used for the network name.  Please specify a shortname.")?;
    } else if s.choose_default("What should be used for the network name", &["The directory pathname", "A shortname"], None)? == 0 {
        return Ok(own);
    }
    loop {
        let name = ask_share_name(s, "Shortname", "")?;
        if names::is_share_name(&name) {
            return Ok(name);
        }
        s.say(INVALID_NAME)?;
    }
}

/// Add Net Share (entry 24).  Nothing typed for the pathname is the
/// volume itself.
fn add_net_share(s: &mut Session) -> Outcome {
    loop {
        let Some((files, v, volume)) = ask_volume(s)? else { return Ok(()) };
        let mut typed = String::new();
        let dir = loop {
            s.indented(XEROX_FORM)?;
            typed = ask_pathname(s, DIRECTORY, false, &typed)?;
            match files.named(v, &typed) {
                Ok(n) if files.tree().is_dir(&n) => break n,
                Ok(_) => s.say(NOT_A_DIRECTORY)?,
                Err(Fail::Access(AccessProblem::FileNotFound)) => s.say("The directory pathname does not exist.")?,
                Err(Fail::Access(AccessProblem::FileInUse | AccessProblem::FileOpen)) => return say(s, "File or volume busy.  Try again later."),
                Err(_) => return say(s, TROUBLE),
            }
        };
        let name = ask_new_share_name(s, &typed)?;
        let password = ask_password(s, "")?;
        let rights = ask_rights(s, Rights::ReadWriteCreate)?;
        let share = NetShare { name, volume, pathname: files.pathname(&dir), password, rights };
        if !s.confirm_default("Confirm addition of net share", true)? {
            s.say("Net share not added")?;
        } else {
            match s.server.pcfs.shares.add(&share) {
                Ok(Added::Yes) => s.say(&format!("Done.  {} has been added.", share.name))?,
                Ok(Added::Exists) => s.say("The network name is already in use.\nNet share not added")?,
                Ok(Added::Full) => s.say("Net share not added")?,
                Err(e) => problem(s, &e)?,
            }
        }
        if !s.confirm_default("Add another net share", false)? {
            return Ok(());
        }
    }
}

/// Change Net Share (entry 11).  PCs connected already keep what they have.
fn change_net_share(s: &mut Session) -> Outcome {
    let was = ask_listed_share(s)?;
    let password = ask_password(s, &was.password)?;
    let rights = ask_rights(s, was.rights)?;
    if !s.confirm("Confirm these changes ")? {
        return say(s, "Net share not changed");
    }
    match s.server.pcfs.shares.change(&was.name, &password, rights) {
        Ok(true) => Ok(()),
        Ok(false) => say(s, NOT_IN_LIST),
        Err(e) => problem(s, &e),
    }
}

/// Remove Net Share (entry 23).
fn remove_net_share(s: &mut Session) -> Outcome {
    const KEPT: &str = "Net share entry not deleted.";
    let mut name = String::new();
    loop {
        name = ask_share_name(s, NETWORK_NAME, &name)?;
        if !names::is_share_name(&name) {
            s.say(INVALID_NAME)?;
            continue;
        }
        if !s.confirm_default("Confirm", true)? {
            return say(s, KEPT);
        }
        if s.server.pcfs.shares.named(&name).is_some() {
            break;
        }
        s.say(NOT_IN_LIST)?;
    }
    if !s.server.pcfs.users(&name).is_empty() && !s.confirm_default("The network name is currently in use.  Disconnect Active Users", true)? {
        return say(s, KEPT);
    }
    match s.server.pcfs.remove(&name) {
        Ok(true) => say(s, DONE),
        Ok(false) => say(s, KEPT),
        Err(e) => problem(s, &e),
    }
}

/// A line of what is told of a net share or an open file.
fn value(out: &mut String, label: &str, value: &str) {
    to_column(out, LABEL);
    out.push_str(label);
    to_column(out, VALUE);
    out.push_str(value);
    out.push('\n');
}

fn joined(users: &[String]) -> String {
    if users.is_empty() { "None".into() } else { users.join(", ") }
}

fn local_part(volume: &str) -> &str {
    volume.split(':').next().unwrap_or(volume)
}

/// List Net Shares (entries 13 and 46).
fn list_net_shares(s: &mut Session) -> Outcome {
    let pattern = s.ask_needed(NETWORK_NAME, "*")?.replace('/', "\\");
    let all = match s.server.pcfs.shares.list() {
        Ok(v) => v,
        Err(e) => return problem(s, &e),
    };
    let mut out = String::new();
    for x in all.iter().filter(|x| xchar::matches(&pattern, &x.name)) {
        out.push_str(&format!("{}\n", x.name));
        value(&mut out, "Volume name: ", local_part(&x.volume));
        value(&mut out, "Directory pathname: ", &x.pathname);
        value(&mut out, "Access: ", x.rights.name());
        value(&mut out, "Current users: ", &joined(&s.server.pcfs.users(&x.name)));
        out.push('\n');
    }
    if out.is_empty() {
        return say(s, if all.is_empty() { "The net share list is empty." } else { NOT_IN_LIST });
    }
    s.term.put(&out).map_err(Stop::from)
}

/// Add Directory (`PCFileTTYExecBImpl` entry 2): a file drawer, or a
/// folder in a directory that is there, asked for until one can be made.
fn add_directory(s: &mut Session) -> Outcome {
    let Some((files, v, _)) = ask_volume(s)? else { return Ok(()) };
    let mut typed = String::new();
    loop {
        s.indented(XEROX_FORM)?;
        typed = ask_pathname(s, DIRECTORY, true, &typed)?;
        if files.named(v, &typed).is_ok() {
            s.say("The directory already exists.")?;
            continue;
        }
        let (above, name) = typed.trim_end_matches('/').rsplit_once('/').unwrap_or(("", &typed));
        let why = match files.named(v, above) {
            Err(_) => "The parent of this directory does not exist",
            Ok(n) if !files.tree().is_dir(&n) => "The parent file is not a directory.",
            Ok(n) => match files.make_folder(&n, &names::latin(name)) {
                Ok(_) => return say(s, DONE),
                Err(Fail::Access(AccessProblem::FileInUse | AccessProblem::FileOpen)) => "The parent of this directory is in use. Try again later.",
                Err(e) => access_problem(&e),
            },
        };
        s.say(why)?;
    }
}

/// Delete Directory (`PCFileTTYExecBImpl` entry 3).
fn delete_directory(s: &mut Session) -> Outcome {
    const KEPT: &str = "Directory not deleted.";
    let Some((files, v, volume)) = ask_volume(s)? else { return Ok(()) };
    s.indented(XEROX_FORM)?;
    let typed = ask_pathname(s, DIRECTORY, true, "")?;
    let why = match files.named(v, &typed) {
        Err(e) => Some(directory_problem(&e)),
        Ok(n) if !files.tree().is_dir(&n) => Some(NOT_A_DIRECTORY),
        Ok(n) => {
            if !files.children(&n).is_empty() && !s.confirm_default("The directory is not empty. Delete it anyway?", true)? {
                return say(s, KEPT);
            }
            if offered_under(&s.server, &files, &volume, v, &n) {
                s.say("The directory or one of its descendants is currently being offered to the network.")?;
                if !s.confirm_default("Delete the directory anyway?", true)? {
                    return say(s, KEPT);
                }
            }
            files.delete(&n).err().map(|e| directory_problem(&e))
        }
    };
    match why {
        None => say(s, DONE),
        Some(why) => say(s, &format!("{why}\n{KEPT}")),
    }
}

/// List Directory (`PCFileTTYExecBImpl` entries 4 and 7).
fn list_directory(s: &mut Session) -> Outcome {
    let Some((files, v, _)) = ask_volume(s)? else { return Ok(()) };
    s.indented(XEROX_FORM)?;
    let typed = ask_pathname(s, DIRECTORY, false, "")?;
    let dir = match files.named(v, &typed) {
        Err(e) => return say(s, directory_problem(&e)),
        Ok(n) if !files.tree().is_dir(&n) => return say(s, NOT_A_DIRECTORY),
        Ok(n) => n,
    };
    let pattern = s.ask_needed("File name", "*")?;
    if let Err(e) = files.may_list(&dir) {
        return say(s, access_problem(&e));
    }
    let mut out = String::new();
    let mut found = 0;
    for (_, c) in files.children(&dir) {
        let name: String = c.name().iter().map(|&b| char::from(b)).collect();
        if !xchar::matches(&pattern, &name) {
            continue;
        }
        if found == 0 {
            row(&mut out, ["Name", "Version", "Size in bytes", "Created"]);
        }
        found += 1;
        let size = if c.is_dir { "<Directory>".into() } else { format!("{:>10}", c.size) };
        row(&mut out, [&name, &format!("{:>5}", c.version()), &size, &created(&c)]);
    }
    if found == 0 {
        return say(s, "File not found.");
    }
    out.push_str(&format!("Total number of files in directory: {found}\n"));
    s.term.put(&out).map_err(Stop::from)
}

fn created(c: &Child) -> String {
    super::commands::local_date(crate::pcfs::created(c))
}

fn row(out: &mut String, cells: [&str; 4]) {
    for (cell, column) in cells.into_iter().zip([0, 25, 35, 51]) {
        to_column(out, column);
        out.push_str(cell);
    }
    out.push('\n');
}

/// List Open Files (entries 21 and 45).
fn list_open_files(s: &mut Session) -> Outcome {
    let open: Vec<OpenFile> = s.server.pcfs.running().map(|r| r.open_files()).unwrap_or_default();
    if open.is_empty() {
        return say(s, "No files are open.");
    }
    let mut out = String::new();
    for f in open {
        out.push_str(&format!("{}\n", f.name));
        value(&mut out, "Volume name: ", local_part(&f.volume));
        value(&mut out, "File pathname: ", &f.pathname);
        value(&mut out, "Record locks: ", &f.locks.to_string());
        value(&mut out, "Users: ", &joined(&f.users));
        out.push('\n');
    }
    s.term.put(&out).map_err(Stop::from)
}

/// Close File (entry 31).
fn close_file(s: &mut Session) -> Outcome {
    let Some((files, v, _)) = ask_volume(s)? else { return Ok(()) };
    s.indented(XEROX_FORM)?;
    let typed = ask_pathname(s, "File pathname", true, "")?;
    let said = match files.named(v, &typed) {
        Err(Fail::Access(AccessProblem::FileNotFound)) => "The file does not exist.",
        Err(e) => access_problem(&e),
        Ok(n) if s.server.pcfs.running().is_some_and(|r| r.close_file(&n)) => DONE,
        Ok(_) => "The file is not open.",
    };
    say(s, said)
}

/// Show Name Translation (entry 9).
fn show_name_translation(s: &mut Session) -> Outcome {
    const IS: &str = "The translated name is ";
    const NONE: &str = "The name cannot be translated.";
    let what = s.choose_default(
        "Select",
        &["Show the translated name of a file", "Show the translated name of an existing path", "Show the existing paths that translate into a given translated pathname"],
        None,
    )?;
    if what == 0 {
        let name = s.ask_needed("File name", "")?;
        let version = s.ask_number("File Version (1 .. 65535)", 1..=65_535, Some(1))?;
        let shown = names::shown(&names::latin(&name), version as u16, true);
        return say(s, &shown.map_or_else(|| NONE.into(), |n| format!("{IS}{n}")));
    }
    let share = ask_listed_share(s)?;
    let Some((files, v)) = files(s, &share.volume) else { return say(s, TROUBLE) };
    let Ok(root) = files.named(v, &share.pathname) else { return say(s, TROUBLE) };
    if what == 1 {
        let mut typed = String::new();
        let n = loop {
            s.indented(XEROX_FORM)?;
            typed = ask_pathname(s, "File pathname (relative to network name)", true, &typed)?;
            match files.named_in(&root, &typed) {
                Ok(n) => break n,
                Err(Fail::Access(AccessProblem::FileNotFound)) => s.say("The file does not exist.")?,
                Err(e) => return say(s, access_problem(&e)),
            }
        };
        if let Err(e) = files.may_list(&n) {
            return say(s, access_problem(&e));
        }
        return say(s, &crate::pcfs::translated_path(&files, &root, &n).map_or_else(|| NONE.into(), |p| format!("{IS}{p}")));
    }
    let mut typed = String::new();
    let asked = loop {
        s.indented("Please enter the translated pathname in PC form.")?;
        typed = ask_share_name(s, "Translated pathname (relative to network name)", &typed)?;
        match names::path(&names::latin(&format!("\\{}", typed.trim_start_matches('\\')))) {
            Ok(parts) if names::is_share_name(typed.trim_start_matches('\\')) => break parts,
            _ => s.say("Invalid pathname.")?,
        }
    };
    s.say("...")?;
    let (found, skipped) = crate::pcfs::translated_from(&files, &root, &asked);
    if found.is_empty() {
        s.say("No pathnames match this translated pathname.")?;
    } else {
        s.say("The pathnames matching this translated pathname are:")?;
        for n in found {
            s.say(&relative(&files, &root, &n))?;
        }
    }
    if skipped {
        s.say("Warning: Some files may have been skipped owing to insufficient or indeterminate access rights.")?;
    }
    Ok(())
}

/// The pathname of `n` from `root` down.
fn relative(files: &Local, root: &Node, n: &Node) -> String {
    let (above, whole) = (files.pathname(root), files.pathname(n));
    whole.strip_prefix(&above).unwrap_or(&whole).trim_start_matches('/').to_string()
}

/// Show Activity (entries 28, 37 and 42).
fn show_activity(s: &mut Session) -> Outcome {
    let sessions = s.server.pcfs.running().map(|r| r.sessions()).unwrap_or_default();
    if sessions.is_empty() {
        return s.indented("No active users.").map_err(Stop::from);
    }
    let mut out = String::new();
    let mut line = |cells: [&str; 3]| {
        for (cell, column) in cells.into_iter().zip([0, 25, 50]) {
            to_column(&mut out, column);
            out.push_str(cell);
        }
        out.push('\n');
    };
    line(["User Name", "Start time", "Last Action"]);
    let date = super::commands::local_date;
    for a in &sessions {
        line([&a.name, &date(a.start), &date(a.last)]);
    }
    s.term.put(&out).map_err(Stop::from)
}

/// Show Statistics (entry 26).
fn show_statistics(s: &mut Session) -> Outcome {
    let all = s.choose_default("Select", &["Show statistics for all volumes combined", "Show statistics for a single volume"], None)? == 0;
    let volume = if all { None } else { select_volume(s, &[State::Online])? };
    if volume.is_none() && !all {
        return Ok(());
    }
    let st = s.server.pcfs.running().map_or_else(Statistics::default, |r| r.statistics(volume.as_deref()));
    let of = volume.as_deref().map_or("all volumes".to_string(), |v| format!("volume {}", local_part(v)));
    let mut out = format!("\nPC File Service statistics for {of} since reset {}\n\n", super::commands::local_date(st.since));
    let mut line = |n: u64, what: &str| out.push_str(&format!("{n:>10} {what}\n"));
    if volume.is_none() {
        line(st.sessions, "Total sessions");
        line(st.shortest.unwrap_or(0).unsigned_abs(), "Minimum session duration (seconds)");
        line(st.longest.unsigned_abs(), "Maximum session duration (seconds)");
        line(st.average().unsigned_abs(), "Average session duration (seconds)\n");
    }
    for (n, what) in st.operations.lines() {
        line(n, &format!("{what} operations"));
    }
    s.term.put(&out).map_err(Stop::from)
}

/// Reset Statistics (entry 25).
fn reset_statistics(s: &mut Session) -> Outcome {
    let all = s.choose_default("Select", &["Reset statistics for all volumes", "Reset statistics for a single volume"], None)? == 0;
    let volume = if all { None } else { select_volume(s, &[State::Online])? };
    if volume.is_none() && !all {
        return Ok(());
    }
    if !s.confirm_default("Confirm", true)? {
        return s.indented("Statistics not reset.").map_err(Stop::from);
    }
    if let Some(r) = s.server.pcfs.running() {
        r.reset_statistics(volume.as_deref());
    }
    s.indented("Done").map_err(Stop::from)
}

/// The start dialogue (`PCFileCommandImpl` entries 5, 10 and 17): the
/// name PCs call the service by and how many may use it at once, asked
/// for until the service can start.
pub fn on_start(s: &mut Session) -> Outcome {
    let done = ask_and_start(s);
    if done.is_err() {
        let _ = s.server.stop_service(Service::PcFile);
        s.say(NOT_STARTED)?;
    }
    done
}

fn ask_and_start(s: &mut Session) -> Outcome {
    s.say("PC File Service starting...")?;
    while let Err(why) = s.server.restart_pcfs() {
        s.say(why.text())?;
        let kept = match why {
            Trouble::NoName | Trouble::NameInUse => {
                let name = s.ask_until("Enter service name", "", |a| if names::is_service_name(a) { Ok(a.to_string()) } else { Err("Invalid character(s) in string") })?;
                s.server.pcfs.set_name(&name)
            }
            Trouble::NoLimit => {
                let most = MOST_SESSIONS as u32;
                let n = s.ask_number(&format!("Enter remote session limit (1 .. {most})"), 1..=most, Some(USUAL_SESSIONS as u32))?;
                s.server.pcfs.set_most_sessions(n as usize)
            }
        };
        if let Err(e) = kept {
            return problem(s, &e);
        }
    }
    say(s, "Adding Net Shares...")
}

/// What Expunge Service asks (`PCFileControlImpl` entry 6); whether to
/// go on.
pub fn before_expunge(s: &mut Session) -> Result<bool, Stop> {
    let one = s.server.fs.online().len() < 2;
    s.say(if one { "Expunging will delete all net shares." } else { "Expunging will delete all net shares on all available volumes." })?;
    let sure = s.confirm("Confirm")?;
    if !sure {
        s.say("PCFile service expunge aborted")?;
    }
    Ok(sure)
}

#[cfg(test)]
mod tests;
