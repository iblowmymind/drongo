//! ITS filing (guide chapter 5): directories and files on File
//! Services, named `(Service:Domain:Organization)dir/dir/file!version`
//! or relative to the current directory; text files made, edited and
//! shown at the terminal; any file moved to and from the terminal by
//! XModem.

use super::xmodem::{self, Check};
use super::{Its, Outcome, Stop};
use crate::chs::Name;
use crate::exec::remote::{resolve_for, Entry, Place};
use crate::xns::filing::attributes::{T_DIRECTORY, T_TEXT, T_UNSPECIFIED};
use crate::xns::filing::tree;

/// A ViewPoint document and an Interpress master, as Filing types them
/// (the Cornell XNS ftp's TYPE_VP and TYPE_Interpress).
pub const T_VP_DOCUMENT: u32 = 4353;
pub const T_INTERPRESS: u32 = 4361;

/// The most a file shown, edited or sent may hold.
const MAX_FILE: usize = 16 << 20;

pub fn command(its: &mut Its, c: &str) -> Outcome {
    match c {
        "set current directory" => set_current(its),
        "create directory" => create_dir(its),
        "delete directory" => delete_dir(its),
        "copy directory" => copy_dir(its, false),
        "move directory" => copy_dir(its, true),
        "list directory" => list_dir(its),
        "create file" => create_file(its),
        "edit file" => edit_file(its),
        "delete file" => delete_file(its),
        "copy file" => copy_file(its, false),
        "move file" => copy_file(its, true),
        "display file" => display_file(its),
        "retrieve file" => retrieve(its),
        "list file attributes" => attributes(its),
        "set xmodem options" => xmodem_options(its),
        _ => store(its),
    }
}

/// A pathname taken apart: the directory's full pathname, the last
/// name, and the version named (`!n`).
#[derive(Debug, PartialEq, Eq)]
pub struct Path {
    pub dir: String,
    pub name: String,
    pub version: Option<u16>,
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

/// The full pathname of `typed`, relative to `current` unless it names
/// its File Service.
pub fn full(typed: &str, current: Option<&str>) -> Result<String, &'static str> {
    let typed = typed.trim();
    if typed.starts_with('(') {
        return Ok(typed.to_string());
    }
    let cur = current.ok_or("Failed: Current directory not set.")?;
    Ok(if cur.ends_with(')') { format!("{cur}{typed}") } else { format!("{cur}/{typed}") })
}

/// Split a full pathname at its last name.
pub fn split(path: &str) -> Result<Path, &'static str> {
    let close = path.find(')').ok_or("Illegal pathname specified.")?;
    let (service, rest) = path.split_at(close + 1);
    let rest = rest.trim_end_matches('/');
    if rest.is_empty() {
        return Err("Failed: Name given is not a file.");
    }
    let (parent, last) = match rest.rfind('/') {
        Some(i) => (&rest[..i], &rest[i + 1..]),
        None => ("", rest),
    };
    let (name, version) = match last.rsplit_once('!') {
        Some((n, v)) if !v.is_empty() && v.chars().all(|c| c.is_ascii_digit()) => (n, v.parse().ok()),
        _ => (last, None),
    };
    let strip = |p: &str| p.split('/').map(|s| unquote(s.split('!').next().unwrap_or(s))).collect::<Vec<_>>().join("/");
    Ok(Path { dir: format!("{service}{}", strip(parent)), name: unquote(name), version })
}

fn user(its: &Its) -> Option<crate::exec::User> {
    its.who.as_ref().map(|w| w.user.clone())
}

fn filing_user(its: &Its) -> Option<tree::User> {
    its.who.as_ref().map(|w| {
        let n = Name::parse(&w.user.name, &Name::default());
        [n.organization, n.domain, n.object]
    })
}

/// Reach a directory, saying why not.
fn reach(its: &mut Its, dir: &str) -> Result<Place, Stop> {
    let u = user(its);
    match resolve_for(&its.server, u.as_ref(), dir) {
        Ok(p) => Ok(p),
        Err(why) => {
            let why = if why == "Service unavailable or unknown." { "Cannot establish connection to file service." } else { why };
            its.say(why)?;
            Err(Stop::Cancel)
        }
    }
}

/// Ask for a pathname and take it apart.
fn ask_path(its: &mut Its, prompt: &str, default: &str) -> Result<Path, Stop> {
    let typed = its.ask(prompt, default)?;
    if typed.trim().is_empty() {
        its.say(if prompt.starts_with("Directory") { "Directory name required." } else { "Failed: Name given is not a file." })?;
        return Err(Stop::Cancel);
    }
    match full(&typed, its.profile.get("directory")).and_then(|f| split(&f)) {
        Ok(p) => Ok(p),
        Err(why) => {
            its.say(why)?;
            Err(Stop::Cancel)
        }
    }
}

/// The entry a path names: a file's highest version (or the named one,
/// or with `lowest`, the lowest), or a directory.
fn find(place: &mut Place, p: &Path, lowest: bool) -> Result<Option<Entry>, String> {
    let mut same: Vec<Entry> = place.entries()?.into_iter().filter(|e| e.name.eq_ignore_ascii_case(&p.name)).collect();
    same.sort_by_key(|e| e.version);
    Ok(match p.version {
        Some(v) => same.into_iter().find(|e| e.version == v),
        None if lowest => same.into_iter().next(),
        None => same.pop(),
    })
}

fn shown(p: &Path, e: &Entry) -> String {
    let sep = if p.dir.ends_with(')') { "" } else { "/" };
    format!("{}{sep}{}!{}", p.dir, e.name, e.version)
}

/// Open the directory a path is in and find what it names.
fn open(its: &mut Its, p: &Path, lowest: bool, want_dir: bool) -> Result<(Place, Entry), Stop> {
    let mut place = reach(its, &p.dir)?;
    match find(&mut place, p, lowest) {
        Ok(Some(e)) if e.is_dir == want_dir => Ok((place, e)),
        Ok(Some(_)) => {
            place.finish();
            its.say(if want_dir { "Failed: Name given is not a directory." } else { "Failed: Name given is not a file." })?;
            Err(Stop::Cancel)
        }
        Ok(None) => {
            place.finish();
            its.say("File not found.")?;
            Err(Stop::Cancel)
        }
        Err(why) => {
            place.finish();
            its.say(&why)?;
            Err(Stop::Cancel)
        }
    }
}

fn dir_path(p: &Path) -> String {
    let sep = if p.dir.ends_with(')') { "" } else { "/" };
    format!("{}{sep}{}", p.dir, p.name)
}

/// Ask for a directory's full pathname (a File Service alone names its
/// top).
fn ask_dir(its: &mut Its, prompt: &str, default: &str) -> Result<String, Stop> {
    let typed = its.ask(prompt, default)?;
    if typed.trim().is_empty() {
        its.say("Directory name required.")?;
        return Err(Stop::Cancel);
    }
    match full(&typed, its.profile.get("directory")) {
        Ok(p) => Ok(p.trim_end_matches('/').to_string()),
        Err(why) => {
            its.say(why)?;
            Err(Stop::Cancel)
        }
    }
}

fn set_current(its: &mut Its) -> Outcome {
    let path = ask_dir(its, "Directory Name:", "")?;
    let place = reach(its, &path)?;
    place.finish();
    its.profile.set("directory", &path);
    its.say(&format!("Current Directory set to: {path}"))
}

fn create_dir(its: &mut Its) -> Outcome {
    let p = ask_path(its, "Directory Name:", "")?;
    let mut place = reach(its, &p.dir)?;
    let who = filing_user(its);
    let r = place.make_dir(&p.name, who);
    place.finish();
    match r {
        Ok(()) => its.say(&format!("{} has been created.", p.name)),
        Err(why) => its.say(&why),
    }
}

fn delete_dir(its: &mut Its) -> Outcome {
    let p = ask_path(its, "Directory Name:", "")?;
    let (mut place, e) = open(its, &p, false, true)?;
    let inner = reach(its, &dir_path(&p));
    let empty = match inner {
        Ok(mut d) => {
            let empty = d.entries().map(|v| v.is_empty()).unwrap_or(true);
            d.finish();
            empty
        }
        Err(_) => true,
    };
    if !empty && !its.yes("Directory is not empty. Proceed anyway? (Y/N):")? {
        place.finish();
        return Ok(());
    }
    let r = place.delete_dir(&e);
    place.finish();
    match r {
        Ok(()) => its.say(&format!("{} has been deleted.", p.name)),
        Err(why) => its.say(&why),
    }
}

/// Copy the directory `from` (full pathname) into `to_parent` as `name`,
/// with everything in it; bounded in depth.
fn copy_tree(its: &mut Its, from: &str, to_parent: &str, name: &str, depth: usize) -> Result<(), String> {
    if depth > 16 {
        return Err("Directory nesting too deep.".into());
    }
    let u = user(its);
    let who = filing_user(its);
    let mut src = resolve_for(&its.server, u.as_ref(), from).map_err(str::to_string)?;
    let entries = src.entries()?;
    let mut parent = resolve_for(&its.server, u.as_ref(), to_parent).map_err(str::to_string)?;
    let made = parent.make_dir(name, who.clone());
    parent.finish();
    made?;
    let to = if to_parent.ends_with(')') { format!("{to_parent}{name}") } else { format!("{to_parent}/{name}") };
    let mut dst = resolve_for(&its.server, u.as_ref(), &to).map_err(str::to_string)?;
    let mut sorted = entries;
    sorted.sort_by_key(|e| (e.name.to_ascii_lowercase(), e.version));
    for e in &sorted {
        if e.is_dir {
            let sub = if from.ends_with(')') { format!("{from}{}", e.name) } else { format!("{from}/{}", e.name) };
            copy_tree(its, &sub, &to, &e.name, depth + 1)?;
        } else {
            let data = src.read(e)?;
            dst.store_typed(&e.name, &data, e.created, who.clone(), Some(e.file_type))?;
        }
    }
    src.finish();
    dst.finish();
    Ok(())
}

fn copy_dir(its: &mut Its, moving: bool) -> Outcome {
    let from = ask_path(its, "From Directory:", "")?;
    let to = ask_path(its, "To Directory:", "")?;
    let (mut place, e) = open(its, &from, false, true)?;
    let r = copy_tree(its, &dir_path(&from), &to.dir, &to.name, 0);
    if let Err(why) = r {
        place.finish();
        return its.say(&why);
    }
    if moving {
        if let Err(why) = place.delete_dir(&e) {
            place.finish();
            return its.say(&why);
        }
    }
    place.finish();
    its.say(&format!("{} has been {} to {}.", dir_path(&from), if moving { "moved" } else { "copied" }, dir_path(&to)))
}

fn list_dir(its: &mut Its) -> Outcome {
    let cur = its.profile.get("directory").unwrap_or("").to_string();
    let path = ask_dir(its, "Directory Name:", &cur)?;
    let mut place = reach(its, &path)?;
    let v = place.entries();
    place.finish();
    let mut v = match v {
        Ok(v) => v,
        Err(why) => return its.say(&why),
    };
    v.sort_by_key(|e| (e.name.to_ascii_lowercase(), e.version));
    its.say("Directories:")?;
    for e in v.iter().filter(|e| e.is_dir) {
        its.say(&format!("  {}", e.name))?;
    }
    its.say("Files:")?;
    for e in v.iter().filter(|e| !e.is_dir) {
        its.say(&format!("  {}!{}", e.name, e.version))?;
    }
    Ok(())
}

const FILE_MENU: &[&str] = &["Display", "Append", "Edit", "Store"];
const FILE_FIELDS: &[&str] = &["All", "Name", "Note", "Content", "Help"];

/// The Create/Edit File menu, then Store.  The note is asked for as the
/// guide says, but a text file has no place for it.
fn file_menu(its: &mut Its, mut name: String, mut note: String, mut content: String) -> Result<Option<(String, String)>, Stop> {
    loop {
        match its.choose("", FILE_MENU, "Store")? {
            "Display" => {
                its.say(&format!("File Name: {name}"))?;
                for l in super::mail::wrap(&content, its.profile.number("width", 79)) {
                    its.say(&l)?;
                }
            }
            "Append" => {
                let more = its.read_text("Content (press ESC to terminate):")?;
                content.push_str(&more);
            }
            "Edit" => loop {
                match its.choose("Field", FILE_FIELDS, "All")? {
                    "Name" => name = its.edit_text(&name)?.trim().to_string(),
                    "Note" => note = its.edit_text(&note)?,
                    "Content" => content = its.edit_text(&content)?,
                    "Help" => its.say("Choose the field to change; in it CTRL-F finds, CTRL-W deletes a word, CTRL-R redisplays, ESC ends.")?,
                    _ => {
                        name = its.edit_text(&name)?.trim().to_string();
                        note = its.edit_text(&note)?;
                        content = its.edit_text(&content)?;
                    }
                }
                if !its.yes("Continue editing? (Y/N):")? {
                    break;
                }
            },
            _ => {
                its.choose_as("Store file as a (text) file:", &["text"], "text")?;
                let _ = &note;
                return Ok(Some((name, content)));
            }
        }
    }
}

/// Text as a file holds it: lines end in CR, as Xerox text files do.
fn to_file(text: &str) -> Vec<u8> {
    text.replace('\n', "\r").into_bytes()
}

fn from_file(data: &[u8]) -> String {
    data.iter().map(|&b| if b == b'\r' { '\n' } else { b as char }).collect()
}

fn store_text(its: &mut Its, p: &Path, content: &str) -> Outcome {
    let mut place = reach(its, &p.dir)?;
    let who = filing_user(its);
    let r = place.store_typed(&p.name, &to_file(content), its.server.file_time(), who, Some(T_TEXT));
    place.finish();
    match r {
        Ok(()) => its.say(&format!("{} has been created.", p.name)),
        Err(why) => its.say(&why),
    }
}

fn create_file(its: &mut Its) -> Outcome {
    let p = ask_path(its, "File Name:", "")?;
    let note = its.read_text("Note (press ESC to terminate):")?;
    let content = its.read_text("Content (press ESC to terminate):")?;
    let Some((name, content)) = file_menu(its, p.name.clone(), note, content)? else { return Ok(()) };
    store_text(its, &Path { name, ..p }, &content)
}

/// Read a file's content, if it is one ITS can show as text.
fn text_of(its: &mut Its, place: &mut Place, e: &Entry) -> Result<String, Stop> {
    if e.file_type != T_TEXT && e.file_type != T_UNSPECIFIED || e.size as usize > MAX_FILE {
        its.say("This file cannot be displayed on a terminal.")?;
        return Err(Stop::Cancel);
    }
    match place.read(e) {
        Ok(d) => Ok(from_file(&d)),
        Err(why) => {
            its.say(&why)?;
            Err(Stop::Cancel)
        }
    }
}

fn edit_file(its: &mut Its) -> Outcome {
    let p = ask_path(its, "File Name:", "")?;
    let (mut place, e) = open(its, &p, false, false)?;
    let text = text_of(its, &mut place, &e);
    place.finish();
    let text = text?;
    let Some((name, content)) = file_menu(its, e.name.clone(), String::new(), text)? else { return Ok(()) };
    store_text(its, &Path { name, version: None, ..p }, &content)
}

fn delete_file(its: &mut Its) -> Outcome {
    let p = ask_path(its, "File Name:", "")?;
    let (mut place, e) = open(its, &p, true, false)?;
    let r = place.delete(&e);
    place.finish();
    match r {
        Ok(()) => its.say(&format!("{} has been deleted.", shown(&p, &e))),
        Err(why) => its.say(&why),
    }
}

fn copy_file(its: &mut Its, moving: bool) -> Outcome {
    let from = ask_path(its, "From File:", "")?;
    let to = ask_path(its, "To File:", "")?;
    let (mut place, e) = open(its, &from, false, false)?;
    let data = match place.read(&e) {
        Ok(d) => d,
        Err(why) => {
            place.finish();
            return its.say(&why);
        }
    };
    let mut dst = match reach(its, &to.dir) {
        Ok(d) => d,
        Err(e) => {
            place.finish();
            return Err(e);
        }
    };
    let who = filing_user(its);
    let r = dst.store_typed(&to.name, &data, e.created, who, Some(e.file_type));
    dst.finish();
    if let Err(why) = r {
        place.finish();
        return its.say(&why);
    }
    if moving {
        if let Err(why) = place.delete(&e) {
            place.finish();
            return its.say(&why);
        }
    }
    place.finish();
    its.say(&format!("{} has been {} to {}.", shown(&from, &e), if moving { "moved" } else { "copied" }, dir_path(&to)))
}

fn display_file(its: &mut Its) -> Outcome {
    let p = ask_path(its, "File Name:", "")?;
    let (mut place, e) = open(its, &p, false, false)?;
    let text = text_of(its, &mut place, &e);
    place.finish();
    for l in super::mail::wrap(&text?, its.profile.number("width", 79)) {
        its.say(&l)?;
    }
    Ok(())
}

pub fn type_name(t: u32) -> String {
    match t {
        T_UNSPECIFIED => "Unspecified".into(),
        T_DIRECTORY => "Directory".into(),
        T_TEXT => "Text".into(),
        T_VP_DOCUMENT => "Document".into(),
        T_INTERPRESS => "Interpress".into(),
        n => n.to_string(),
    }
}

fn xerox_date(t: u32) -> String {
    crate::exec::format::local_date(i64::from(t) - tree::XEROX_EPOCH)
}

fn attributes(its: &mut Its) -> Outcome {
    let p = ask_path(its, "File Name:", "")?;
    let mut place = reach(its, &p.dir)?;
    let e = find(&mut place, &p, false);
    place.finish();
    let e = match e {
        Ok(Some(e)) => e,
        Ok(None) => return its.say("File not found."),
        Err(why) => return its.say(&why),
    };
    its.say(&format!("File Name: {}!{}", e.name, e.version))?;
    its.say(&format!("File Type: {}", type_name(e.file_type)))?;
    its.say(&format!("Content Size: {} Bytes", e.size))?;
    its.say(&format!("Creation Date: {}", xerox_date(e.created)))?;
    its.say(&format!("Modification Date: {}", xerox_date(e.modified)))
}

fn xmodem_options(its: &mut Its) -> Outcome {
    let cur = if its.profile.get("xmodem") == Some("crc") { "CRC" } else { "Checksum" };
    let c = its.choose_as("(CRC or Checksum):", &["CRC", "Checksum"], if cur == "CRC" { "CRC" } else { "Checksum" })?;
    its.profile.set("xmodem", if c == "CRC" { "crc" } else { "checksum" });
    let delete = its.yes("Delete incomplete files on end of transmission (Y/N):")?;
    its.profile.set("xmodem delete", if delete { "yes" } else { "no" });
    Ok(())
}

pub fn check(its: &Its) -> Check {
    if its.profile.get("xmodem") == Some("crc") {
        Check::Crc
    } else {
        Check::Sum
    }
}

fn retrieve(its: &mut Its) -> Outcome {
    let p = ask_path(its, "From File:", "")?;
    let (mut place, e) = open(its, &p, false, false)?;
    let data = place.read(&e);
    place.finish();
    let data = match data {
        Ok(d) => d,
        Err(why) => return its.say(&why),
    };
    its.say("Ready to retrieve file, start receiver.")?;
    let r = xmodem::send(its, &data);
    wait_return(its)?;
    match r {
        Ok(()) => its.say("File transferred."),
        Err(why) => its.say(why),
    }
}

/// After a transfer, the user presses RETURN.
fn wait_return(its: &mut Its) -> Outcome {
    loop {
        match its.key()? {
            b'\r' | b'\n' => return Ok(()),
            super::CTRL_C => return Err(Stop::Cancel),
            _ => {}
        }
    }
}

pub const STORE_TYPES: &[&str] = &["Interpress", "Text", "Unspecified"];

pub fn store_type(name: &str) -> u32 {
    match name {
        "Interpress" => T_INTERPRESS,
        "Text" => T_TEXT,
        _ => T_UNSPECIFIED,
    }
}

/// Take a file from the terminal by XModem; None when it failed (and
/// was said).
pub fn receive(its: &mut Its, ready: &str) -> Result<Option<Vec<u8>>, Stop> {
    its.say(ready)?;
    let r = xmodem::receive(its, check(its), MAX_FILE);
    its.say("Press RETURN when file transfer is complete.")?;
    wait_return(its)?;
    match r {
        Ok(d) => {
            its.say("File transferred.")?;
            Ok(Some(d))
        }
        Err(xmodem::Failed { why, partial }) => {
            its.say(why)?;
            if its.profile.get("xmodem delete") == Some("no") && !partial.is_empty() {
                return Ok(Some(partial));
            }
            Ok(None)
        }
    }
}

fn store(its: &mut Its) -> Outcome {
    let p = ask_path(its, "To File:", "")?;
    let kind = its.choose("File Type", STORE_TYPES, "Unspecified")?;
    let Some(mut data) = receive(its, "Ready to store file, start sender.")? else { return Ok(()) };
    // XModem pads the last block with SUB (CTRL-Z); a text file loses it.
    if kind == "Text" {
        while data.last() == Some(&0x1a) {
            data.pop();
        }
        data = to_file(&String::from_utf8_lossy(&data).replace("\r\n", "\n"));
    }
    let mut place = reach(its, &p.dir)?;
    let who = filing_user(its);
    let r = place.store_typed(&p.name, &data, its.server.file_time(), who, Some(store_type(kind)));
    place.finish();
    match r {
        Ok(()) => its.say(&format!("{} has been created.", p.name)),
        Err(why) => its.say(&why),
    }
}
