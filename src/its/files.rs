//! ITS filing (ITS 10.0 `ITSFileCmdsImpl`, `ITSFilingImpl`): directories
//! and files on File Services, named
//! `(Service:Domain:Organization)dir/dir/file!version` or from the
//! current directory; files made, edited and shown at the terminal, and
//! moved to and from it by XModem.

use super::edit::MAX_TEXT;
use super::tty::Answer;
use super::xmodem::{self, Check};
use super::{x860, Its, Outcome, Stop};
use crate::chs::Name;
use crate::exec::remote::{resolve_for, Entry, Place, Unreached, Why};
use crate::mail::old::attr::NOTE;
use crate::xns::client::filing::{Failure, Refusal};
use crate::xns::client::Error;
use crate::xns::filing::attributes::{long_value, read_string, string_value, Attribute, CREATED_ON, NAME, TYPE, T_TEXT, T_UNSPECIFIED, VERSION};
use crate::xns::filing::tree;
use std::time::{Duration, Instant};

/// File types as ITS names them.
pub const T_NOTE: u32 = 4;
pub const T_VP_DOCUMENT: u32 = 4353;
pub const T_INTERPRESS: u32 = 4361;
pub const T_860: u32 = 5120;
pub const T_MEMORYWRITER: u32 = 5280;

/// The longest note a file has.
const MAX_NOTE: usize = 8000;

/// The most one file moved through the terminal may hold, whatever the
/// pages the ITS gives a user.
const MAX_FILE: usize = 32 << 20;

pub fn command(its: &mut Its, c: &str) -> Outcome {
    match c {
        "Set Current Directory" => set_current(its),
        "Create Directory" => create_dir(its),
        "Delete Directory" => delete_dir(its),
        "Copy Directory" => copy(its, true, false),
        "Move Directory" => copy(its, true, true),
        "List Directory" => list_dir(its),
        "Create File" => create_file(its),
        "Edit File" => edit_file(its),
        "Delete File" => delete_file(its),
        "Copy File" => copy(its, false, false),
        "Move File" => copy(its, false, true),
        "Display File" => display_file(its),
        "Retrieve File" => retrieve(its),
        "List File Attributes" => attributes(its),
        "Set XModem Options" => xmodem_options(its),
        _ => store(its),
    }
}

// --- What went wrong ---

const NOT_THERE: &str = "No such file or directory.";
const NOT_A_FILE: &str = "Failed: Name given is not a file.";
const NOT_A_DIRECTORY: &str = "Failed: Name given is not a directory.";
pub const NO_CURRENT: &str = "Current directory not set.";
const TOO_LARGE: &str = "Maximum file size has been reached.";
const NOT_RESPONDING: &str = "File service not responding.";
const NOT_FILING: &str = "The specified service is not a file service.";
const UNKNOWN: &str = "File service problem.";
const ABORTED: &str = "File transfer aborted, ";

/// ITS's message for a Filing or Courier error (`ITSFilingImpl` entries 2
/// and 3 number them, the table after them gives each its message).
fn problem(f: &Failure) -> &'static str {
    match f {
        Failure::Net(Error::Detached) => "Cannot establish connection to file service.",
        Failure::Net(Error::Busy) => "File service busy, try again later.",
        Failure::Net(_) => NOT_RESPONDING,
        Failure::Refused(Refusal::NoSuchProgram | Refusal::NoSuchProcedure) => NOT_FILING,
        Failure::Refused(Refusal::InvalidArguments) | Failure::Protocol => NOT_RESPONDING,
        Failure::Remote { error, problem } => match (error, problem) {
            (0, _) => "Attribute type error.",
            (1, _) => "Attribute value error.",
            (2 | 3, _) => "File service control problem.",
            (4 | 5 | 16, _) => "File service scoping problem.",
            (6, 0) => "Insufficient access rights.",
            (6, 2) => "Directory structure has changed.",
            (6, 4) => "File in use by another user.",
            (6, 5) => NOT_THERE,
            (6, 6) => "File already in use.",
            (6, _) => "Cannot verify access rights.",
            (7, _) => "Authentication service problem.",
            (8, _) => "Cannot establish connection to file service.",
            (9, 2) => "Directory name required.",
            (9, _) => "File handle problem.",
            (10, 1) => "File or directory already exists.",
            (10, 2) => LOOP,
            (10, _) => "Directory problem. File or directory cannot be accomodated. ",
            (11, 2) => "File service unavailable. Try again later.",
            (11, _) => "File service problem.  Try again later.",
            (12, _) => "Filing session error.",
            (13, 2) => "File service has run out of storage.",
            (13, _) => "File space allocation has been exceeded.",
            (14, 2) => "File format problem.",
            (14, _) => "Communication problem.",
            _ => UNKNOWN,
        },
    }
}

const LOOP: &str = "The source directory is the same as or a descendant of the file or directory being moved or copied.";

fn unreached(why: &Unreached) -> &'static str {
    match why {
        Unreached::Malformed(_) | Unreached::NotFound | Unreached::NotADirectory => NOT_THERE,
        Unreached::Stopped => NOT_RESPONDING,
        Unreached::Unknown(_) => "No such file service.",
        Unreached::NoKey => "Authentication service problem.",
        Unreached::Filing(f) => problem(f),
    }
}

fn why(w: &Why) -> &'static str {
    w.failure.as_ref().map_or(UNKNOWN, problem)
}

impl From<Why> for Stop {
    fn from(w: Why) -> Stop {
        Stop::Failed(why(&w).to_string())
    }
}

fn failed(what: &str) -> Stop {
    Stop::Failed(what.to_string())
}

/// What a step on a File Service gave; why not is an ITS message.
type Got<T> = Result<T, &'static str>;

// --- Names ---

/// Which version of a file a name means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    /// None named: the highest, but where a file is deleted the lowest.
    Any,
    Lowest,
    Highest,
    Number(u16),
}

/// A pathname taken apart: its File Service, the directories down to the
/// one the last name is in, that name, and its version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Path {
    /// `(object:domain:organization)`.
    pub service: String,
    pub dirs: Vec<String>,
    /// Empty where the path is only the File Service.
    pub name: String,
    pub version: Version,
}

impl Path {
    /// The directory the last name is in.
    pub fn dir(&self) -> String {
        format!("{}{}", self.service, self.dirs.join("/"))
    }

    /// The path itself as a directory.
    fn whole(&self) -> String {
        let mut dirs = self.dirs.clone();
        if !self.name.is_empty() {
            dirs.push(self.name.clone());
        }
        format!("{}{}", self.service, dirs.join("/"))
    }

    /// Whether `other` is this directory or in it.
    fn holds(&self, other: &str) -> bool {
        let (me, other) = (self.whole().to_ascii_lowercase(), other.to_ascii_lowercase());
        other.strip_prefix(&me).is_some_and(|r| r.is_empty() || r.starts_with('/') || self.name.is_empty())
    }
}

/// Split at `at`, but not where a `'` quotes it; the quotes go from what
/// is between where `unquote`.
fn split_unquoted(s: &str, at: char) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    for c in s.chars() {
        if c == at && !quoted {
            out.push(String::new());
            continue;
        }
        quoted = c == '\'' && !quoted;
        if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out
}

/// Take `'` quotes out: the character after one is taken as it is.
fn unquote(s: &str) -> String {
    let mut out = String::new();
    let mut quoted = false;
    for c in s.chars() {
        if c == '\'' && !quoted {
            quoted = true;
            continue;
        }
        quoted = false;
        out.push(c);
    }
    out
}

/// Take a typed name apart, from `current` unless it names its File
/// Service, whose missing domain and organization are the user's.
pub fn path(typed: &str, current: Option<&str>, user: &Name) -> Got<Path> {
    let typed = typed.trim();
    let whole = if typed.starts_with('(') {
        typed.to_string()
    } else {
        let cur = current.ok_or(NO_CURRENT)?;
        if typed.is_empty() {
            cur.to_string()
        } else if cur.ends_with(')') {
            format!("{cur}{typed}")
        } else {
            format!("{cur}/{typed}")
        }
    };
    let (service, rest) = whole.strip_prefix('(').and_then(|r| r.split_once(')')).ok_or(NOT_THERE)?;
    let service = Name::parse(service.trim(), &Name::new("", &user.domain, &user.organization));
    if service.object.is_empty() {
        return Err("Incorrect file service name.");
    }
    let mut parts = split_unquoted(rest.trim().trim_end_matches('/'), '/');
    let last = parts.pop().unwrap_or_default();
    let mut last = split_unquoted(&last, '!').into_iter();
    let name = unquote(&last.next().unwrap_or_default());
    let version = match last.next().as_deref().map(str::trim) {
        None => Version::Any,
        Some("-") => Version::Lowest,
        Some("+") => Version::Highest,
        Some(n) => match n.parse() {
            Ok(n @ 1..=65_534) => Version::Number(n),
            _ => return Err("Version out of range."),
        },
    };
    let dirs: Vec<String> = parts.iter().map(|p| unquote(split_unquoted(p, '!').first().map_or("", String::as_str))).collect();
    if dirs.iter().any(|d| d.is_empty() || d.contains('/')) || name.contains('/') {
        return Err(NOT_THERE);
    }
    Ok(Path { service: format!("({service})"), dirs, name, version })
}

fn me(its: &Its) -> Name {
    its.who.as_ref().map(|w| Name::parse(&w.user.name, &Name::default())).unwrap_or_default()
}

fn owner(its: &Its) -> tree::User {
    let n = me(its);
    [n.organization, n.domain, n.object]
}

/// Ask for a name and take it apart; what was typed too, as messages give
/// it back.
fn ask_path(its: &mut Its, prompt: &str, offered: &str) -> Result<(String, Path), Stop> {
    let typed = its.ask(prompt, offered, 500)?;
    let p = path(&typed, its.profile.directory.as_deref(), &me(its)).map_err(failed)?;
    Ok((typed, p))
}

// --- Reaching files ---

fn reach(its: &Its, dir: &str) -> Got<Place> {
    let user = its.who.as_ref().map(|w| &w.user);
    resolve_for(&its.server, user, dir).map_err(|e| unreached(&e))
}

/// The entry a path names in its directory.
fn pick(place: &mut Place, p: &Path, any: Version) -> Got<Entry> {
    let mut same: Vec<Entry> = place.entries().map_err(|w| why(&w))?.into_iter().filter(|e| e.name.eq_ignore_ascii_case(&p.name)).collect();
    same.sort_by_key(|e| e.version);
    match if p.version == Version::Any { any } else { p.version } {
        Version::Number(v) => same.into_iter().find(|e| e.version == v),
        Version::Lowest => same.into_iter().next(),
        Version::Any | Version::Highest => same.pop(),
    }
    .ok_or(NOT_THERE)
}

/// The lowest version of a file, and not of a directory of its name.
fn lowest_file(place: &mut Place, name: &str) -> Got<Entry> {
    let all = place.entries().map_err(|w| why(&w))?.into_iter();
    all.filter(|e| !e.is_dir && e.name.eq_ignore_ascii_case(name)).min_by_key(|e| e.version).ok_or(NOT_THERE)
}

/// Open the directory a file is in and find it there; None, and it is
/// said, where the name is a directory's.
fn open(its: &mut Its, p: &Path) -> Result<Option<(Place, Entry)>, Stop> {
    if p.name.is_empty() {
        its.say(NOT_A_FILE)?;
        return Ok(None);
    }
    let mut place = reach(its, &p.dir()).map_err(failed)?;
    match pick(&mut place, p, Version::Highest) {
        Ok(e) if !e.is_dir => Ok(Some((place, e))),
        Ok(_) => {
            place.finish();
            its.say(NOT_A_FILE)?;
            Ok(None)
        }
        Err(e) => {
            place.finish();
            Err(failed(e))
        }
    }
}

/// A file to print: its content, type and name.
pub fn fetch(its: &Its, p: &Path) -> Got<Option<(Vec<u8>, u32, String)>> {
    let mut place = reach(its, &p.dir())?;
    let got = pick(&mut place, p, Version::Highest).and_then(|e| match e.size {
        _ if e.is_dir => Ok(None),
        n if n > MAX_FILE as u64 => Err(TOO_LARGE),
        _ => place.read(&e).map(|d| Some((d, e.file_type, e.name))).map_err(|w| why(&w)),
    });
    place.finish();
    got
}

/// The attributes a file gets by the name it is stored by.
fn named(p: &Path) -> Vec<Attribute> {
    let mut a = vec![Attribute { kind: NAME, value: string_value(&bytes(&p.name)) }];
    if let Version::Number(v) = p.version {
        a.push(Attribute { kind: VERSION, value: vec![v] });
    }
    a
}

/// Text as a file holds it: a RETURN ends a line.
fn bytes(s: &str) -> Vec<u8> {
    s.chars().map(|c| if c == '\n' { b'\r' } else { u8::try_from(c).unwrap_or(b'?') }).collect()
}

/// A file's text; one from a computer may end lines with CR LF.
pub fn text(data: &[u8]) -> String {
    data.iter().map(|&b| char::from(b)).collect::<String>().replace("\r\n", "\n").replace('\r', "\n")
}

fn keep(its: &Its, p: &Path, kind: u32, note: &str, data: &[u8]) -> Got<()> {
    if p.name.is_empty() {
        return Err("File or directory already exists.");
    }
    let mut place = reach(its, &p.dir())?;
    let mut attrs = named(p);
    attrs.push(Attribute { kind: TYPE, value: long_value(kind) });
    attrs.push(Attribute { kind: CREATED_ON, value: long_value(its.server.file_time()) });
    if !note.is_empty() {
        attrs.push(Attribute { kind: NOTE, value: string_value(&bytes(note)) });
    }
    let r = place.store(&attrs, data).map_err(|w| why(&w));
    place.finish();
    r
}

fn note_of(place: &mut Place, e: &Entry) -> String {
    place.attribute(e, NOTE).and_then(|v| read_string(&v).ok()).map(|b| text(&b)).unwrap_or_default()
}

// --- Directories ---

/// How a directory is shown: its File Service's domain and organization
/// are left out where they are the user's.
fn shown(its: &Its, p: &Path) -> String {
    let user = me(its);
    let s = Name::parse(p.service.trim_matches(['(', ')']), &Name::default());
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    let service = if !same(&s.organization, &user.organization) {
        s.to_string()
    } else if !same(&s.domain, &user.domain) {
        format!("{}:{}", s.object, s.domain)
    } else {
        format!("{}:", s.object)
    };
    format!("({service}){}", p.whole().strip_prefix(&p.service).unwrap_or_default())
}

/// The directory `p` as its File Service names it, each directory on the way
/// with its version.  A file is told from a directory by its directory's
/// list.
fn versioned(its: &Its, p: &Path) -> Got<String> {
    let mut at = Path { service: p.service.clone(), dirs: Vec::new(), name: String::new(), version: Version::Any };
    let mut named = shown(its, &at);
    let names = p.dirs.iter().map(|d| (d, Version::Any)).chain((!p.name.is_empty()).then_some((&p.name, p.version)));
    for (n, (name, version)) in names.enumerate() {
        let mut place = reach(its, &at.whole())?;
        let next = Path { service: String::new(), dirs: Vec::new(), name: name.clone(), version };
        let e = pick(&mut place, &next, Version::Highest);
        place.finish();
        let e = e?;
        if !e.is_dir {
            return Err("Directory name required.");
        }
        named.push_str(&format!("{}{}!{}", if n == 0 { "" } else { "/" }, e.name, e.version));
        if !at.name.is_empty() {
            at.dirs.push(std::mem::take(&mut at.name));
        }
        at.name.clone_from(name);
    }
    reach(its, &at.whole())?.finish();
    Ok(named)
}

/// Make `typed` the current directory; its name as it is shown.
pub fn set_directory(its: &mut Its, typed: &str) -> Got<String> {
    let p = path(typed, its.profile.directory.as_deref(), &me(its))?;
    let name = versioned(its, &p)?;
    its.profile.directory = Some(name.clone());
    Ok(name)
}

fn set_current(its: &mut Its) -> Outcome {
    let was = its.profile.directory.clone();
    let typed = its.ask("Directory Name: ", was.as_deref().unwrap_or(""), 500)?;
    if typed.trim().is_empty() {
        return if was.is_none() { Err(failed(NO_CURRENT)) } else { Ok(()) };
    }
    let name = set_directory(its, &typed).map_err(failed)?;
    its.changed |= !was.is_some_and(|w| w.eq_ignore_ascii_case(&name));
    its.say(&format!("Current directory set to {name}"))
}

fn create_dir(its: &mut Its) -> Outcome {
    let (typed, p) = ask_path(its, "Directory Name: ", "")?;
    if p.name.is_empty() {
        return Err(failed("File or directory already exists."));
    }
    let mut place = reach(its, &p.dir()).map_err(failed)?;
    let r = place.make_dir_beside(&p.name, Some(owner(its)));
    place.finish();
    r?;
    its.say(&format!("{typed} has been created."))
}

/// A directory opened: None, and it is said, where the name is a file's.
/// The directory it is in, and it there.
fn open_dir(its: &mut Its, p: &Path) -> Result<Option<(Place, Entry)>, Stop> {
    if p.name.is_empty() {
        return Err(failed("Insufficient access rights."));
    }
    let mut place = reach(its, &p.dir()).map_err(failed)?;
    match pick(&mut place, p, Version::Highest) {
        Ok(e) if e.is_dir => Ok(Some((place, e))),
        Ok(_) => {
            place.finish();
            its.say(NOT_A_DIRECTORY)?;
            Ok(None)
        }
        Err(e) => {
            place.finish();
            Err(failed(e))
        }
    }
}

/// Whether to go on where `p` holds the current directory; whether it
/// does, None to stop.
fn leave_current(its: &mut Its, p: &Path) -> Result<Option<bool>, Stop> {
    let user = me(its);
    let holds = its.profile.directory.as_deref().and_then(|c| path(c, None, &user).ok()).is_some_and(|c| p.holds(&c.whole()));
    if !holds {
        return Ok(Some(false));
    }
    let go = answered(its, "Current directory will be deleted.  Proceed anyway? (Y/N): ", "If the current directory is deleted, use the Set Current Directory command to set a new one.")?;
    Ok(go.then_some(true))
}

/// A question with help, where CTRL-C is a no.
fn answered(its: &mut Its, question: &str, help: &str) -> Result<bool, Stop> {
    loop {
        let a = its.answer(question, true)?;
        its.fresh()?;
        match a {
            Answer::Yes => return Ok(true),
            Answer::No | Answer::Cancel => return Ok(false),
            Answer::Help => its.say(help)?,
        }
    }
}

fn no_current(its: &mut Its) -> Outcome {
    its.profile.directory = None;
    its.changed = true;
    its.say("Current directory no longer set.")
}

fn delete_dir(its: &mut Its) -> Outcome {
    let (typed, p) = ask_path(its, "Directory Name: ", "")?;
    let name = if typed.trim().is_empty() { shown(its, &p) } else { typed };
    let Some((mut place, e)) = open_dir(its, &p)? else { return Ok(()) };
    let go = delete_opened(its, &p, &mut place, &e);
    place.finish();
    let Some(current) = go? else { return Ok(()) };
    its.say(&format!("{name} has been deleted."))?;
    if current {
        no_current(its)?;
    }
    Ok(())
}

/// Delete a directory once what goes with it is agreed to; whether it had
/// the current one, None where it stays.
fn delete_opened(its: &mut Its, p: &Path, place: &mut Place, e: &Entry) -> Result<Option<bool>, Stop> {
    let Some(current) = leave_current(its, p)? else { return Ok(None) };
    // Only the highest version can be looked into; another may hold files.
    let highest = Path { version: Version::Highest, ..p.clone() };
    let is_highest = pick(place, &highest, Version::Highest).is_ok_and(|h| h.version == e.version);
    let empty = is_highest
        && reach(its, &p.whole()).is_ok_and(|mut d| {
            let empty = d.entries().is_ok_and(|v| v.is_empty());
            d.finish();
            empty
        });
    if !empty && !answered(its, "Directory is not empty.  Proceed anyway? (Y/N): ", "All directories and all files in the directory will be deleted")? {
        return Ok(None);
    }
    place.delete_dir(e)?;
    Ok(Some(current))
}

/// Copy or Move, of a file or a directory.
fn copy(its: &mut Its, dir: bool, moving: bool) -> Outcome {
    let (a, b) = if dir { ("From Directory: ", "To Directory: ") } else { ("From File: ", "To File: ") };
    let (typed, from) = ask_path(its, a, "")?;
    let to_typed = its.ask(b, "", 500)?;
    let to = path(&to_typed, its.profile.directory.as_deref(), &me(its)).map_err(failed)?;
    let from_name = if typed.trim().is_empty() { shown(its, &from) } else { typed };
    let Some((mut place, e)) = (if dir { open_dir(its, &from)? } else { open(its, &from)? }) else { return Ok(()) };
    let r = copy_opened(its, &from, &to, &mut place, &e, moving);
    place.finish();
    let Some(current) = r? else { return Ok(()) };
    let did = if moving { "moved" } else { "copied" };
    its.say(&format!("{from_name} has been {did} to {to_typed}"))?;
    if current {
        no_current(its)?;
    }
    Ok(())
}

fn copy_opened(its: &mut Its, from: &Path, to: &Path, place: &mut Place, e: &Entry, moving: bool) -> Result<Option<bool>, Stop> {
    let current = if moving && e.is_dir {
        let Some(c) = leave_current(its, from)? else { return Ok(None) };
        c
    } else {
        false
    };
    if to.name.is_empty() {
        return Err(failed("File or directory already exists."));
    }
    if e.is_dir && from.holds(&to.dir()) {
        return Err(failed(LOOP));
    }
    let data = place.serialize(e)?;
    let mut there = reach(its, &to.dir()).map_err(failed)?;
    let r = there.deserialize_with(&named(to), &data);
    there.finish();
    r?;
    if moving {
        place.delete(e)?;
    }
    Ok(Some(current))
}

fn list_dir(its: &mut Its) -> Outcome {
    let offered = its.profile.directory.clone().unwrap_or_default();
    let (_, p) = ask_path(its, "Directory Name: ", &offered)?;
    if !p.name.is_empty() {
        let Some((place, _)) = open_dir(its, &p)? else { return Ok(()) };
        place.finish();
    }
    let mut place = reach(its, &p.whole()).map_err(failed)?;
    let v = place.entries();
    place.finish();
    let mut v = v?;
    v.sort_by_cached_key(|e| (e.name.to_ascii_lowercase(), e.version));
    for (head, dirs) in [("Directories:", true), ("Files:", false)] {
        let mut first = true;
        for e in v.iter().filter(|e| e.is_dir == dirs) {
            if std::mem::take(&mut first) {
                its.newline()?;
                its.say(&format!("  {head}"))?;
            }
            its.say(&format!("      {}!{}", e.name, e.version))?;
        }
        if !first {
            its.say("      ")?;
        }
    }
    if v.is_empty() {
        its.newline()?;
        its.say("Directory is empty.")?;
    }
    Ok(())
}

// --- Files made at the terminal ---

/// A file being made or edited; one that is only a note has no content.
struct Draft {
    name: String,
    note: String,
    content: Option<String>,
    /// What it was, where it is edited: it is stored as that again.
    kind: Option<u32>,
}

const MENU: &[&str] = &["Append", "Edit", "Display", "Store"];
const FIELD_HELP: &str = "You can type Name to edit file name, Note to edit mail note, Content to edit file content, or All to edit them one by one.  However, if the file type is not Xerox 860 document or Text, you cannot edit its content.";

/// Show a label on its own line, unless there is nothing after it.
fn label(its: &mut Its, label: &str, text: &str) -> Outcome {
    its.fresh()?;
    if text.is_empty() {
        return Ok(());
    }
    its.say(label)?;
    its.say(text)
}

/// The menu a file is stored from.
fn file_menu(its: &mut Its, mut d: Draft, offered: &str) -> Outcome {
    loop {
        match its.option("(Display, Append, Edit, Store): ", MENU, offered)? {
            "Display" => {
                its.say(&format!("File Name: {}", d.name))?;
                label(its, "Note: ", &d.note)?;
                if let Some(c) = &d.content {
                    label(its, "Content: ", c)?;
                }
            }
            "Store" => match store_draft(its, &d) {
                Err(Stop::Failed(why)) => its.say(&why)?,
                r => return r,
            },
            how => match edit_draft(its, &mut d, how == "Append") {
                Err(Stop::Cancel) => its.say(" Cancelled.")?,
                r => r?,
            },
        }
    }
}

fn edit_draft(its: &mut Its, d: &mut Draft, append: bool) -> Outcome {
    let field = if d.content.is_some() {
        its.option("Field (All, Name, Note, Content, Help): ", &["All", "Name", "Note", "Content", "Help"], "")?
    } else {
        its.option("Field (All, Name, Note, Help): ", &["All", "Name", "Note", "Help"], "")?
    };
    if field == "Help" {
        return its.say(FIELD_HELP);
    }
    if matches!(field, "All" | "Name") {
        its.edit("File Name (press ESC to terminate): ", &mut d.name, append, 500)?;
    }
    if matches!(field, "All" | "Note") {
        its.edit("Note (press ESC to terminate): ", &mut d.note, append, MAX_NOTE)?;
    }
    if let Some(c) = d.content.as_mut().filter(|_| matches!(field, "All" | "Content")) {
        its.edit("Content (press ESC to terminate): ", c, append, MAX_TEXT)?;
    }
    Ok(())
}

fn store_draft(its: &mut Its, d: &Draft) -> Outcome {
    let p = path(&d.name, its.profile.directory.as_deref(), &me(its)).map_err(failed)?;
    let content = d.content.as_deref().unwrap_or("");
    let kind = match d.kind {
        Some(k) => k,
        None if content.is_empty() => T_NOTE,
        None => match its.option("Store file as a (Text, Xerox 860) file: ", &["Text", "Xerox 860"], "Text")? {
            "Text" => T_TEXT,
            _ => T_860,
        },
    };
    let data = match kind {
        T_NOTE => Vec::new(),
        T_860 => x860::from_text(content),
        _ => bytes(content),
    };
    keep(its, &p, kind, &d.note, &data).map_err(failed)?;
    its.say(&format!("{} has been created.", d.name))
}

fn create_file(its: &mut Its) -> Outcome {
    let name = its.ask("File Name: ", "", 500)?;
    let (mut note, mut content) = (String::new(), String::new());
    its.text("Note (press ESC to terminate): ", &mut note, MAX_NOTE)?;
    its.text("Content (press ESC to terminate): ", &mut content, MAX_TEXT)?;
    file_menu(its, Draft { name, note, content: Some(content), kind: None }, "Store")
}

/// Edit File: a note, an 860 document, or a text file (ITS 10.0 says it
/// edits those, but refuses them).
fn edit_file(its: &mut Its) -> Outcome {
    let (name, p) = ask_path(its, "File Name: ", "")?;
    let Some((mut place, e)) = open(its, &p)? else { return Ok(()) };
    let note = note_of(&mut place, &e);
    let data = if matches!(e.file_type, T_860 | T_TEXT) { read_whole(its, &mut place, &e) } else { Ok(Vec::new()) };
    place.finish();
    let data = data.map_err(failed);
    let content = match e.file_type {
        T_NOTE => None,
        T_TEXT => Some(text(&data?)),
        T_860 => match x860::to_text(&data?) {
            Some(t) => Some(t),
            None => return its.say("This document is not in Xerox 860 format"),
        },
        _ => return its.say("This file cannot be edited."),
    };
    if note.chars().count() > MAX_NOTE {
        return its.say("Mail note is too large");
    }
    if content.as_ref().is_some_and(|c| c.chars().count() > MAX_TEXT) {
        return its.say(TOO_LARGE);
    }
    file_menu(its, Draft { name, note, content, kind: Some(e.file_type) }, "Edit")
}

fn delete_file(its: &mut Its) -> Outcome {
    let (typed, p) = ask_path(its, "File Name: ", "")?;
    let Some((mut place, named)) = open(its, &p)? else { return Ok(()) };
    let lowest = if p.version == Version::Any { lowest_file(&mut place, &p.name) } else { Ok(named) };
    let r = lowest.map_err(failed).and_then(|e| place.delete(&e).map_err(Stop::from));
    place.finish();
    r?;
    its.say(&format!("{typed} has been deleted."))
}

fn display_file(its: &mut Its) -> Outcome {
    let (_, p) = ask_path(its, "File Name: ", "")?;
    let Some((mut place, e)) = open(its, &p)? else { return Ok(()) };
    let note = note_of(&mut place, &e);
    let data = if matches!(e.file_type, T_TEXT | T_860) && e.size > 0 { Some(read_whole(its, &mut place, &e)) } else { None };
    place.finish();
    if e.size == 0 {
        return if note.is_empty() { its.say("File is empty.") } else { label(its, "Note: ", &note) };
    }
    if !note.is_empty() {
        label(its, "Note: ", &note)?;
        its.newline()?;
    }
    let Some(data) = data else {
        return its.say("Content: The content of this file cannot be displayed on your terminal.");
    };
    let data = data.map_err(failed)?;
    its.newline()?;
    its.say("Content: ")?;
    match e.file_type {
        T_TEXT => its.say(&text(&data)),
        _ => match x860::to_text(&data) {
            Some(t) => its.say(&t),
            None => its.say("This document is not in Xerox 860 format"),
        },
    }
}

/// Read a file no larger than the pages a user has here.
fn read_whole(its: &Its, place: &mut Place, e: &Entry) -> Got<Vec<u8>> {
    if e.size > most(its) as u64 {
        return Err(TOO_LARGE);
    }
    place.read(e).map_err(|w| why(&w))
}

fn most(its: &Its) -> usize {
    its.server.its.file_limit().unwrap_or(MAX_FILE).min(MAX_FILE)
}

/// What a file's type is called.
pub fn type_name(t: u32) -> String {
    match t {
        5120..=5135 => "Xerox 860".into(),
        T_INTERPRESS => "Interpress".into(),
        4352..=4607 => "Star".into(),
        T_NOTE => "Mail Note".into(),
        T_TEXT => "Text".into(),
        T_UNSPECIFIED => "Unspecified".into(),
        5280..=5285 => "Memorywriter".into(),
        n => n.to_string(),
    }
}

fn attributes(its: &mut Its) -> Outcome {
    let (_, p) = ask_path(its, "File Name: ", "")?;
    let Some((place, e)) = open(its, &p)? else { return Ok(()) };
    place.finish();
    let date = |t: u32| crate::exec::format::local_date(i64::from(t) - tree::XEROX_EPOCH);
    its.newline()?;
    its.say(&format!("File Name: {}!{}", e.name, e.version))?;
    its.say(&format!("File Type: {}", type_name(e.file_type)))?;
    its.say(&format!("Content Size: {} Bytes", e.size))?;
    its.say(&format!("Creation Date: {}", date(e.created)))?;
    its.say(&format!("Modification Date: {}", date(e.modified)))?;
    its.newline()
}

// --- XModem ---

fn xmodem_options(its: &mut Its) -> Outcome {
    let was = (its.profile.crc, its.profile.keep_incomplete);
    let c = its.option("(CRC or Checksum): ", &["CRC", "CheckSum"], if was.0 { "CRC" } else { "CheckSum" })?;
    its.profile.crc = c == "CRC";
    let delete = its.answer("Delete incomplete files on end of transmission (Y/N): ", false)?;
    its.fresh()?;
    its.profile.keep_incomplete = delete != Answer::Yes;
    its.changed |= was != (its.profile.crc, its.profile.keep_incomplete);
    Ok(())
}

pub fn check(its: &Its) -> Check {
    if its.profile.crc {
        Check::Crc
    } else {
        Check::Sum
    }
}

/// After a transfer the user presses RETURN, for which two minutes are
/// enough.
pub fn wait_return(its: &mut Its) -> Outcome {
    let until = Instant::now() + Duration::from_secs(120);
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        if its.byte_within(left.min(Duration::from_secs(1)))? == Some(b'\r') {
            break;
        }
    }
    its.fresh()
}

const LOST: &str = "File transfer aborted, XModem transmission failure.";

fn aborted(its: &mut Its, why: &str) -> Outcome {
    its.newline()?;
    its.say(&format!("{ABORTED}{why}"))
}

fn retrieve(its: &mut Its) -> Outcome {
    let (_, p) = ask_path(its, "From File: ", "")?;
    let Some((mut place, e)) = open(its, &p)? else { return Ok(()) };
    let plain = e.file_type == T_860 && its.yes("This document is in Xerox 860 format. Do you want it converted to plain text (Y/N)? ")?;
    let data = if e.file_type == T_NOTE { Ok(bytes(&note_of(&mut place, &e))) } else { read_whole(its, &mut place, &e) };
    place.finish();
    let mut data = match data {
        Ok(d) => d,
        Err(e) => return aborted(its, e),
    };
    let mut bad = false;
    if plain {
        match x860::to_text(&data) {
            Some(t) => data = bytes(&t),
            None => bad = true,
        }
    }
    its.say("Ready to retrieve file, start receiver.")?;
    its.say("Press RETURN when file transfer is completed.")?;
    if bad {
        return aborted(its, "This document is not in Xerox 860 format");
    }
    let r = xmodem::send(its, &data);
    if matches!(r, Err(xmodem::Failed::Stopped)) {
        return Err(Stop::Cancel);
    }
    wait_return(its)?;
    its.say(if r.is_ok() { "File transferred." } else { LOST })
}

/// A file taken from the terminal.
pub enum Taken {
    Whole(Vec<u8>),
    /// The transfer failed after this much.
    Part(Vec<u8>),
    /// It is larger than a user may have here.
    TooLarge,
}

/// Take a file from the terminal by XModem.
pub fn receive(its: &mut Its, ready: &str) -> Result<Taken, Stop> {
    its.say(ready)?;
    its.say("Press RETURN when file transfer is completed.")?;
    let most = most(its);
    Ok(match xmodem::receive(its, check(its), most) {
        Ok(d) => Taken::Whole(d),
        Err((xmodem::Failed::Stopped, _)) => return Err(Stop::Cancel),
        Err((xmodem::Failed::TooLarge, _)) => Taken::TooLarge,
        Err((xmodem::Failed::Lost, part)) => Taken::Part(part),
    })
}

fn store(its: &mut Its) -> Outcome {
    let (_, p) = ask_path(its, "To File: ", "")?;
    let types = ["Interpress", "Memorywriter", "Text", "Xerox 860", "Unspecified", "Mail Note"];
    let kind = match its.option("File Type (Interpress, Xerox 860, Memorywriter, Mail Note, Text, Unspecified): ", &types, "Unspecified")? {
        "Interpress" => T_INTERPRESS,
        "Memorywriter" => T_MEMORYWRITER,
        "Text" => T_TEXT,
        "Xerox 860" => T_860,
        "Mail Note" => T_NOTE,
        _ => T_UNSPECIFIED,
    };
    // A directory that can't be had is told of before the transfer.
    match reach(its, &p.dir()) {
        Ok(place) => place.finish(),
        Err(e) => return aborted(its, e),
    }
    let to_860 = kind == T_860 && its.yes("Do you wish to convert this file from plain text to Xerox 860 format (Y/N)? ")?;
    let (mut data, whole) = match receive(its, "Ready to store file, start sender.")? {
        Taken::Whole(d) => (d, true),
        Taken::Part(d) => (d, false),
        Taken::TooLarge => {
            wait_return(its)?;
            return aborted(its, TOO_LARGE);
        }
    };
    // XModem fills the last block; a text's filler is no part of it.
    if to_860 || matches!(kind, T_TEXT | T_NOTE) {
        while data.last() == Some(&xmodem::SUB) {
            data.pop();
        }
    }
    if whole || its.profile.keep_incomplete {
        let stored = match kind {
            T_NOTE if data.len() > MAX_NOTE => {
                wait_return(its)?;
                return aborted(its, TOO_LARGE);
            }
            T_NOTE if data.contains(&0xff) => {
                wait_return(its)?;
                return aborted(its, "Invalid mail note.");
            }
            T_NOTE => keep(its, &p, kind, &text(&data), &[]),
            T_860 if to_860 => keep(its, &p, kind, "", &x860::from_text(&text(&data))),
            _ => keep(its, &p, kind, "", &data),
        };
        if let Err(e) = stored {
            wait_return(its)?;
            return aborted(its, e);
        }
        if !whole {
            its.say("File stored anyway.")?;
        }
    }
    wait_return(its)?;
    its.say(if whole { "File transferred." } else { LOST })
}
