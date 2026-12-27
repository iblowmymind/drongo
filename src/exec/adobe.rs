//! The Adobe Service context: its twenty-two commands, as
//! AdobeServerControlA, B and C register them in the XDE 5.0
//! AdobeService.bcd, with their dialogues (AdobeServerInternalsB asks for
//! fields) and texts.  Where Drongo goes its own way: with no system to
//! choose from it says "Unknown System" rather than ask for a number that
//! can't be given; what a backup holds is Drongo's own; a set of values
//! depends on any item of the field it depends on, not only on the first
//! set's.

use super::databases::Keeper;
use super::remote::{Place, Unreached};
use super::{Access, Command, Context, Outcome, Session, Stop};
use crate::adobe::{ar_file, first_part, next_submit_in, parse_ar, parse_description, render_backup, show_clock, show_runs, write_ar, Field, Info, Item, Kind, Possibility, System, Tool, Value, MAX_LENGTH, MAX_SUBMIT, NIL};
use crate::catalog::Service;
use crate::chs::Name;
use crate::server::{Run, Server};

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::Adobe)), access, when, run }
}

fn started(s: &Session) -> bool {
    s.server.state(Service::Adobe) == Some(Run::Started)
}

fn stopped(s: &Session) -> bool {
    !started(s)
}

use super::always;
use Access::{Anyone, Enabled, LoggedOn};

pub static COMMANDS: &[Command] = &[
    cmd("Backup Systems", Enabled, started, backup),
    cmd("Change FieldList", Enabled, started, change_fieldlist),
    cmd("Change Location of ARs", Enabled, started, change_location),
    cmd("Destroy AR System", Enabled, stopped, destroy),
    cmd("Examine UpdateList", Anyone, started, examine_updates),
    cmd("Find DataBase/Service", LoggedOn, always, find),
    cmd("Get Default User File", Enabled, started, get_user_file),
    cmd("List Systems", Anyone, started, list),
    cmd("Make Accelerator File", Enabled, started, make_accelerator),
    cmd("Put Default User File", Enabled, stopped, put_user_file),
    cmd("Put Submit Number", Enabled, started, put_submit),
    cmd("Put System Description", Enabled, started, put_description),
    cmd("Register System", Enabled, started, register_system),
    cmd("Restore AR System", Enabled, started, restore),
    cmd("Set Start Time", Enabled, started, |s| set_time(s, true)),
    cmd("Set Stop Time", Enabled, started, |s| set_time(s, false)),
    cmd("Show Accelerator Activity", Anyone, started, accelerator_activity),
    cmd("Show Client Activity", Anyone, started, client_activity),
    cmd("Show System Parameters", Anyone, started, parameters),
    cmd("UnRegister System", Enabled, started, unregister_system),
    cmd("Update All ARs", Enabled, started, update_all),
    cmd("Update Specified ARs", Enabled, started, update_specified),
];

fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

fn indented(s: &mut Session, text: &str) -> Outcome {
    s.indented(text).map_err(Stop::from)
}

/// `1. name` lines, then the number of one of them.
fn number(s: &mut Session, items: &[String], prompt: &str, default: Option<usize>) -> Result<usize, Stop> {
    for (i, it) in items.iter().enumerate() {
        s.indented(&format!("{}. {it}", i + 1))?;
    }
    Ok(s.ask_number(prompt, 1..=items.len() as u32, default.map(|d| d as u32 + 1))? as usize - 1)
}

/// "Adobe systems" and their numbers: the system chosen.
fn which(s: &mut Session) -> Result<Option<System>, Stop> {
    let mut all = s.server.adobe.systems();
    if all.is_empty() {
        s.say("Unknown System")?;
        return Ok(None);
    }
    s.say("Adobe systems")?;
    let names: Vec<String> = all.iter().map(|x| x.name.clone()).collect();
    let i = number(s, &names, "Enter System number", None)?;
    Ok(Some(all.swap_remove(i)))
}

fn list(s: &mut Session) -> Outcome {
    for x in s.server.adobe.systems() {
        s.indented(&x.name)?;
    }
    Ok(())
}

fn client_activity(s: &mut Session) -> Outcome {
    let n = s.server.adobe.client_count();
    indented(s, &format!("Client Count: {n}"))
}

fn accelerator_activity(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let a = s.server.adobe.activity(&x.name);
    s.indented(&format!("Accelerator Reader Count: {}", a.readers))?;
    indented(s, &format!("Accelerator Status: {}", a.status()))
}

fn parameters(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    s.say(&format!("System Parameters for {}: ", x.name))?;
    for line in [
        format!("Host: {}", x.host),
        format!("Directory: {}", x.directory),
        format!("Version: {}", x.version),
        format!("Next Submit Number: {}", x.next_submit),
        format!("Start Time: {}", show_clock(x.start)),
        format!("Stop Time: {}", show_clock(x.stop)),
    ] {
        s.indented(&line)?;
    }
    Ok(())
}

fn examine_updates(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let ars = s.server.adobe.update_list(&x.name);
    if ars.is_empty() {
        indented(s, "Update List is empty")
    } else {
        indented(s, &format!("Update List contains: {}", show_runs(&ars)))
    }
}

/// A line asked for eight blanks in.
fn ask_indented(s: &mut Session, prompt: &str) -> Result<String, Stop> {
    Ok(s.ask(&format!("{}{prompt}", super::INDENT))?.trim().to_string())
}

fn set_time(s: &mut Session, start: bool) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let a = ask_indented(s, if start { "Enter Start Time" } else { "Enter Stop Time" })?;
    match crate::xtime::parse_clock(&a) {
        Some(t) => {
            let _ = s.server.adobe.set_time(&x.name, start, t);
            Ok(())
        }
        None => say(s, "Invalid Time Entered!"),
    }
}

fn put_submit(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let n = s.ask_number("Enter Next Submit Number", 1..=MAX_SUBMIT, None)?;
    if s.confirm("Confirm")? {
        let _ = s.server.adobe.set_next_submit(&x.name, n);
    }
    Ok(())
}

fn change_location(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let host = ask_indented(s, "Enter New Host (host:domain:organization)")?;
    if host.is_empty() {
        return say(s, "no host entered.");
    }
    let directory = ask_indented(s, "Enter New Directory")?;
    if directory.is_empty() {
        return say(s, "no directory entered.");
    }
    let _ = s.server.adobe.set_location(&x.name, &host, &directory);
    Ok(())
}

/// A file in the working directory.
fn working_file(s: &Session, name: &str) -> Option<Vec<u8>> {
    let name = name.trim();
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return None;
    }
    std::fs::read(s.server.boot.dir().join(name)).ok()
}

/// A description file: in the working directory, or on a File Service by
/// its pathname.  None for a directory or no name at all.
fn description_file(s: &Session, name: &str) -> Option<Result<Vec<u8>, String>> {
    let missing = || "Error - File not found!".to_string();
    if !name.starts_with('(') {
        return Some(working_file(s, name).ok_or_else(missing));
    }
    let (folder, file) = name.rsplit_once('/')?;
    let mut place = match super::remote::resolve(s, folder) {
        Ok(p) => p,
        Err(super::remote::Unreached::NotFound) => return Some(Err(missing())),
        Err(e) => return Some(Err(e.message().to_string())),
    };
    let found = match place.highest(file) {
        Some(e) => Some(place.read(&e).map_err(String::from)),
        None => {
            let folder = place.matching(file).is_ok_and(|all| all.iter().any(|e| e.is_dir));
            (!folder).then(|| Err(missing()))
        }
    };
    place.finish();
    found
}

fn put_description(s: &mut Session) -> Outcome {
    let file = s.ask_needed("Enter description file", "")?;
    let Some(data) = description_file(s, &file) else { return say(s, "Invalid description file specified.") };
    let parse_only = s.confirm("Parse Only")?;
    s.term.put(&format!("{}Parsing Description... ", super::INDENT))?;
    let read = data.and_then(|d| parse_description(&latin(&d)).map_err(|e| e.to_string()));
    let d = match read {
        Ok(d) => d,
        Err(e) => {
            s.say("")?;
            return say(s, &e);
        }
    };
    s.say("ok.")?;
    if !parse_only {
        s.term.put(&format!("{}Storing Description ... ", super::INDENT))?;
        match s.server.adobe.put(&d) {
            Ok(true) => {
                s.server.log("Adobe Service", &format!("System {} stored.", d.name));
                s.say("ok.")?;
            }
            Ok(false) => return say(s, "Adobe system already exists."),
            Err(e) => return say(s, &e.to_string()),
        }
    }
    say(s, "Done.")
}

fn latin(data: &[u8]) -> String {
    data.iter().map(|&b| char::from(b)).collect()
}

/// "Enter Fully-qualified DataBase Name": a name with its domain and
/// organization.
fn full_name(s: &mut Session, prompt: &str) -> Result<Option<Name>, Stop> {
    let typed = s.ask(prompt)?;
    if typed.trim().is_empty() {
        s.say("No name was entered.")?;
        return Ok(None);
    }
    if typed.split(':').filter(|p| !p.trim().is_empty()).count() != 3 {
        s.say("Name not entered in proper format")?;
        return Ok(None);
    }
    Ok(Some(Name::parse(typed.trim(), &Name::default())))
}

fn register_system(s: &mut Session) -> Outcome {
    let Some(n) = full_name(s, "Enter Fully-qualified DataBase Name")? else { return Ok(()) };
    say(s, &format!("Registering {n}"))?;
    if !s.confirm("Confirm")? {
        return Ok(());
    }
    match Keeper::Adobe.register(&s.server, &n) {
        Ok(()) => {
            let _ = s.server.adobe.set_registered(&n.object, true);
            say(s, "Done.")
        }
        Err(_) => say(s, "RegisterDatabase not successful."),
    }
}

fn unregister_system(s: &mut Session) -> Outcome {
    let Some(n) = full_name(s, "Enter Fully-qualified DataBase Name")? else { return Ok(()) };
    say(s, &format!("Unregistering {n}"))?;
    if !s.confirm("Confirm")? {
        return Ok(());
    }
    let gone = Keeper::Adobe.unregister(&s.server, &n).is_ok();
    let _ = s.server.adobe.set_registered(&n.object, false);
    say(s, if gone { "Done." } else { "Unsuccessful in unregistering database." })
}

/// Find DataBase/Service: a system's service, or a service's systems.
fn find(s: &mut Session) -> Outcome {
    let Some(n) = full_name(s, "Enter Fully-qualified DataBase or Service Name")? else { return Ok(()) };
    match Keeper::Adobe.members(&s.server, &n) {
        Some(members) => {
            for m in members {
                s.say(&m.to_string())?;
            }
            Ok(())
        }
        None => say(s, " DataBase/Service does not exist"),
    }
}

fn get_user_file(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let name = format!("{}.user", x.name.replace(' ', ""));
    if s.server.boot.dir().join(&name).exists() {
        return say(s, &format!("{name} already exists on working directory."));
    }
    let Some(data) = s.server.adobe.default_user(&x.name) else { return say(s, "Default User file does not exist.") };
    match s.server.boot.put(&name, &data) {
        Ok(()) => Ok(()),
        Err(e) => say(s, &e),
    }
}

fn put_user_file(s: &mut Session) -> Outcome {
    let file = s.ask_needed("Enter user file", "")?;
    let Some(data) = working_file(s, &file) else { return say(s, "file must be local.") };
    if data.len() > crate::adobe::MAX_USER_FILE {
        return say(s, "string too long");
    }
    s.say("Adobe Systems: ")?;
    list(s)?;
    let name = s.ask_needed("Adobe System", "")?;
    if !s.confirm("Confirm")? {
        return Ok(());
    }
    let Some(x) = s.server.adobe.system(&name) else { return say(s, "this system does not exist") };
    let _ = s.server.adobe.set_default_user(&x.name, &data);
    say(s, "Done.")
}

fn update_all(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let _ = s.server.adobe.queue(&x.name, 1..=x.last_ar());
    Ok(())
}

/// The most ARs put on the update list at once.
const MOST_UPDATES: u32 = 1_000_000;

fn update_specified(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    s.say("Enter a range of AR numbers.")?;
    let first = s.ask_number("Enter first number in range", 1..=MAX_SUBMIT, None)?;
    let last = s.ask_number("Enter last number in range", first..=first.saturating_add(MOST_UPDATES - 1).min(MAX_SUBMIT), None)?;
    let _ = s.server.adobe.queue(&x.name, first..=last);
    Ok(())
}

/// How far a pass over the ARs is, as the service shows it: 1, every
/// twentieth and the last (`1..20..40..45`).
struct Progress;

impl Progress {
    fn start(s: &mut Session, title: &str) -> Outcome {
        s.term.put(&format!("{}{title}: 1", super::INDENT)).map_err(Stop::from)
    }

    fn tick(s: &mut Session, n: u32) -> Outcome {
        if n.is_multiple_of(20) {
            s.term.put(&format!("..{n}"))?;
        }
        Ok(())
    }

    fn end(s: &mut Session, n: u32) -> Outcome {
        if n.is_multiple_of(20) {
            return say(s, "");
        }
        say(s, &format!("..{n}"))
    }
}

/// The ARs in a system's directory, by number.
fn ar_numbers(place: &mut super::remote::Place) -> Result<Vec<(u32, super::remote::Entry)>, String> {
    let mut v: Vec<(u32, super::remote::Entry)> = place
        .matching("*.AR")?
        .into_iter()
        .filter(|e| !e.is_dir)
        .filter_map(|e| e.name.split('.').next().and_then(|n| n.parse::<u32>().ok()).map(|n| (n, e)))
        .collect();
    v.sort_by_key(|(n, e)| (*n, e.version));
    v.dedup_by(|b, a| {
        let same = a.0 == b.0;
        if same {
            *a = b.clone();
        }
        same
    });
    Ok(v)
}

/// The values of an AR's accelerated fields, from its text.
fn values_of(x: &System, pairs: &[(String, String)]) -> Vec<(String, Option<Value>)> {
    x.fields.iter().filter(|f| f.accelerated()).map(|f| (f.name.clone(), pairs.iter().find(|(n, _)| n.eq_ignore_ascii_case(&f.name)).and_then(|(_, v)| Value::parse(&f.kind, v)))).collect()
}

/// Read ARs from the system's directory and set their accelerator
/// entries (of one field, or all).  Returns how many were read.
pub fn refresh(server: &Server, x: &System, only: Option<&[u32]>, field: Option<&str>, mut each: impl FnMut(u32)) -> Result<u32, String> {
    let mut place = super::remote::resolve_for(server, None, &x.location()).map_err(|_| "Unable to reach File service containing ARs".to_string())?;
    let ars = ar_numbers(&mut place);
    let mut count = 0;
    let r = ars.and_then(|ars| {
        // An AR with no file has no values.
        for &n in only.unwrap_or(&[]) {
            if ars.binary_search_by_key(&n, |(a, _)| *a).is_err() {
                for f in &x.fields {
                    let _ = server.adobe.set_value(&x.name, n, &f.name, None);
                }
                let _ = server.adobe.updated(&x.name, n);
            }
        }
        for (n, e) in ars {
            if only.is_some_and(|o| o.binary_search(&n).is_err()) {
                continue;
            }
            let data = place.read(&e)?;
            let pairs = parse_ar(&data);
            server.adobe.with_accelerators(&x.name, true, || {
                for (name, v) in values_of(x, &pairs) {
                    if field.is_none_or(|f| f.eq_ignore_ascii_case(&name)) {
                        let _ = server.adobe.set_value(&x.name, n, &name, v.as_ref());
                    }
                }
            });
            let _ = server.adobe.updated(&x.name, n);
            count += 1;
            each(count);
        }
        Ok(count)
    });
    place.finish();
    r
}

/// Rewrite every AR's text (a field renamed, removed, or with fewer
/// values).
fn edit_ars(s: &mut Session, x: &System, edit: &dyn Fn(&mut Vec<(String, String)>)) -> Result<bool, Stop> {
    let mut place = match super::remote::resolve_for(&s.server, None, &x.location()) {
        Ok(p) => p,
        Err(_) => {
            s.indented("Unable to reach File service containing ARs")?;
            return Ok(false);
        }
    };
    let ars = match ar_numbers(&mut place) {
        Ok(a) => a,
        Err(_) => {
            place.finish();
            s.indented("Unable to reach File service containing ARs")?;
            return Ok(false);
        }
    };
    Progress::start(s, "Editing ARs")?;
    let mut n = 0;
    let who = super::remote::filing_user(s);
    for (ar, e) in ars {
        let Ok(data) = place.read(&e) else { continue };
        let mut pairs = parse_ar(&data);
        edit(&mut pairs);
        if let Err(why) = place.store_version(&ar_file(ar), &write_ar(&pairs), s.server.file_time(), who.clone(), 0) {
            place.finish();
            s.say("")?;
            s.indented(if why.contains("full") { "File server containing ARs is full." } else { "Adobe service doesn't have correct access to edit ARs." })?;
            return Ok(false);
        }
        n += 1;
        Progress::tick(s, n)?;
    }
    Progress::end(s, n)?;
    place.finish();
    Ok(true)
}

/// Rebuild one field's accelerator from the ARs, with progress.
fn make_field(s: &mut Session, x: &System, field: &str) -> Outcome {
    Progress::start(s, &format!("Making Accelerator file for {field}"))?;
    let _ = s.server.adobe.rename_values(&x.name, field, None);
    let server = s.server.clone();
    let mut read = 0;
    let r = refresh(&server, x, None, Some(field), |n| read = n);
    for n in 1..=read {
        Progress::tick(s, n)?;
    }
    Progress::end(s, read)?;
    if let Err(why) = r {
        s.indented(&why)?;
    }
    Ok(())
}

fn make_accelerator(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let names: Vec<String> = x.fields.iter().map(|f| f.name.clone()).collect();
    let i = number(s, &names, "Enter number", None)?;
    if !x.fields[i].accelerated() {
        return say(s, "No accelerator file for this field because it is an unbounded string");
    }
    let name = x.fields[i].name.clone();
    make_field(s, &x, &name)
}

/// The kinds Change FieldList adds (no ARId).
const KINDS: [&str; 5] = ["DateTime", "Numeric", "Bounded String", "Enumerated", "Unbounded String"];

/// "EnumeratedItem:" until an empty answer.
fn ask_items(s: &mut Session, next_key: &mut u16) -> Result<Vec<Item>, Stop> {
    let mut items = Vec::new();
    while items.len() < crate::adobe::MAX_ITEMS {
        let a = s.ask("EnumeratedItem")?;
        if a.trim().is_empty() {
            break;
        }
        items.push(new_item(&a, next_key));
    }
    Ok(items)
}

fn new_item(name: &str, next_key: &mut u16) -> Item {
    let key = *next_key;
    *next_key = next_key.saturating_add(1).min(NIL - 1);
    Item { name: name.trim().to_string(), key }
}

/// The key for the next new item of a system: one above the highest.
fn next_key(x: &System) -> u16 {
    x.fields.iter().flat_map(|f| f.kind.items()).map(|i| i.key).filter(|&k| k != NIL).max().unwrap_or(0).saturating_add(1).min(NIL - 1)
}

/// The enumerated field, by its number in the field list, that the values
/// of the field named `me` are to depend on.
fn ask_dependency(s: &mut Session, x: &System, me: &str, old: Option<Option<u16>>) -> Result<Option<u16>, Stop> {
    loop {
        for (i, f) in x.fields.iter().enumerate().filter(|(_, f)| matches!(f.kind, Kind::Enumerated { .. })) {
            s.indented(&format!("{}. {}", i + 1, f.name))?;
        }
        let default = old.map(|o| o.map_or(0, |n| u32::from(n) + 1));
        let n = s.ask_number("Enter number (0 if NIL DependsOn)", 0..=x.fields.len() as u32, default)?;
        let Some(i) = n.checked_sub(1) else { return Ok(None) };
        let on = &x.fields[i as usize];
        if !matches!(on.kind, Kind::Enumerated { .. }) {
            s.say("You must select an enumerated field!!")?;
        } else if on.name.eq_ignore_ascii_case(me) {
            s.say("Can't be dependent on itself")?;
        } else {
            return Ok(Some(i as u16));
        }
    }
}

/// The sets of values of a field from the start: one, or one for each item
/// of the field depended on (an item given none has no set).
fn ask_sets(s: &mut Session, x: &System, on: Option<u16>, next_key: &mut u16) -> Result<Vec<Possibility>, Stop> {
    let Some(on) = on.and_then(|n| x.fields.get(usize::from(n))) else {
        s.indented("Independent EnumeratedItems")?;
        return Ok(vec![Possibility { key: NIL, items: ask_items(s, next_key)? }]);
    };
    let mut sets = Vec::new();
    for item in on.kind.items() {
        s.indented(&format!("EnumeratedItems dependent on {}", item.name))?;
        let items = ask_items(s, next_key)?;
        if !items.is_empty() {
            sets.push(Possibility { key: item.key, items });
        }
    }
    Ok(sets)
}

/// Add values to a set and delete values from it, until "Done".
fn change_set(s: &mut Session, x: &System, me: usize, items: &[Item], next_key: &mut u16) -> Result<Vec<Item>, Stop> {
    let mut kept: Vec<Item> = items.to_vec();
    let mut added = Vec::new();
    let show = |s: &mut Session, items: &[Item]| -> Outcome {
        for (i, it) in items.iter().enumerate() {
            s.indented(&format!("{}. {}", i + 1, it.name))?;
        }
        Ok(())
    };
    if items.is_empty() {
        s.indented("none")?;
    }
    show(s, items)?;
    loop {
        match s.choose_default("Indicate change.", &["Add", "Delete", "Done"], None)? {
            0 => {
                let a = s.ask("New EnumeratedItem")?;
                if !a.trim().is_empty() && items.len() + added.len() < crate::adobe::MAX_ITEMS {
                    added.push(new_item(&a, next_key));
                }
            }
            1 if kept.is_empty() => s.indented("No values to delete")?,
            1 => {
                show(s, &kept)?;
                let i = s.ask_number("Enter index of item to delete", 1..=kept.len() as u32, None)? as usize - 1;
                let depends = |f: &&Field| matches!(&f.kind, Kind::Enumerated { depends_on: Some(on), possibilities } if usize::from(*on) == me && possibilities.iter().any(|p| p.key == kept[i].key && !p.items.is_empty()));
                match x.fields.iter().find(depends) {
                    Some(f) => s.say(&format!("Cannot delete this enumerated because {} has values depedent on it", f.name))?,
                    None => drop(kept.remove(i)),
                }
            }
            _ => {
                kept.extend(added);
                return Ok(kept);
            }
        }
    }
}

/// A field's attributes, asked for (Add) or with the old ones offered
/// (Modify).
fn ask_field(s: &mut Session, x: &System, at: Option<usize>, kind: Kind) -> Result<Option<Field>, Stop> {
    let old = at.map(|i| &x.fields[i]);
    let name = s.ask_needed("Field Name", old.map_or("", |f| f.name.as_str()))?;
    if x.fields.iter().enumerate().any(|(i, f)| f.name.eq_ignore_ascii_case(&name) && at != Some(i)) {
        s.say("Field with that name already exists!")?;
        return Ok(None);
    }
    let mut key = next_key(x);
    let kind = match (kind, at) {
        (Kind::Bounded(n), _) => {
            let offered = old.map(|_| u32::from(n));
            Kind::Bounded(s.ask_number("MaxLength", 1..=u32::from(MAX_LENGTH), offered)? as u16)
        }
        (Kind::Enumerated { depends_on, possibilities }, Some(me)) => {
            let on = ask_dependency(s, x, &x.fields[me].name, Some(depends_on))?;
            let possibilities = if on == depends_on {
                let mut sets = Vec::new();
                for p in possibilities {
                    let item = on.and_then(|n| x.fields.get(usize::from(n))).and_then(|f| f.kind.items().find(|i| i.key == p.key));
                    match item {
                        Some(i) => s.indented(&format!("EnumeratedItems dependent on {} are:", i.name))?,
                        None => s.indented("  Independent EnumeratedItems are:")?,
                    }
                    sets.push(Possibility { key: p.key, items: change_set(s, x, me, &p.items, &mut key)? });
                }
                sets
            } else {
                ask_sets(s, x, on, &mut key)?
            };
            Kind::Enumerated { depends_on: on, possibilities }
        }
        (Kind::Enumerated { .. }, None) => {
            let depends_on = ask_dependency(s, x, &name, None)?;
            Kind::Enumerated { depends_on, possibilities: ask_sets(s, x, depends_on, &mut key)? }
        }
        (k @ (Kind::ArId | Kind::DateTime | Kind::Numeric | Kind::Unbounded), _) => k,
    };
    let mut tools: [Info; 6] = old.map(|f| f.tools.clone()).unwrap_or_default();
    for (t, info) in Tool::ALL.iter().zip(tools.iter_mut()) {
        let d = s.ask_default(&format!("SystemMust Default for {}", t.name()), &info.default)?;
        info.default = d.trim().to_string();
        info.required = !info.default.is_empty();
    }
    Ok(Some(Field { name, tools, kind }))
}

fn change_fieldlist(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let server = s.server.clone();
    let _changing = server.adobe.change(&x.name);
    s.say("Type of change?")?;
    let types = ["Modify", "Add", "Remove"].map(str::to_string);
    let change = number(s, &types, "Enter number", Some(0))?;
    if change == 1 {
        return add_field(s, &x);
    }
    s.say("Which field?")?;
    let names: Vec<String> = x.fields.iter().map(|f| f.name.clone()).collect();
    let i = number(s, &names, "Enter number", None)?;
    if change == 0 {
        modify_field(s, x, i)
    } else {
        remove_field(s, &x, i)
    }
}

fn add_field(s: &mut Session, x: &System) -> Outcome {
    let kind = match s.choose_default("Field Type?", &KINDS, None)? {
        0 => Kind::DateTime,
        1 => Kind::Numeric,
        2 => Kind::Bounded(0),
        3 => Kind::Enumerated { depends_on: None, possibilities: Vec::new() },
        _ => Kind::Unbounded,
    };
    let Some(new) = ask_field(s, x, None, kind)? else { return Ok(()) };
    let mut fields = x.fields.clone();
    fields.push(new.clone());
    if !s.confirm("Is this right?")? || fields.len() > crate::adobe::MAX_FIELDS {
        return indented(s, &format!("{} not added.", new.name));
    }
    let _ = s.server.adobe.set_fields(&x.name, &fields);
    indented(s, &format!("{} added.", new.name))
}

fn modify_field(s: &mut Session, x: System, i: usize) -> Outcome {
    let old = &x.fields[i];
    let Some(new) = ask_field(s, &x, Some(i), old.kind.clone())? else { return Ok(()) };
    if !s.confirm("Is this right?")? {
        return indented(s, &format!("{} not modified.", new.name));
    }
    let gone: Vec<&Item> = old.kind.items().filter(|o| !new.kind.items().any(|n| n.key == o.key)).collect();
    if old.name != new.name || !gone.is_empty() {
        // A value that went is taken out of the ARs that had it.
        let edited = edit_ars(s, &x, &|pairs| {
            for (field, value) in pairs.iter_mut().filter(|p| p.0.eq_ignore_ascii_case(&old.name)) {
                field.clone_from(&new.name);
                if gone.iter().any(|g| g.name.eq_ignore_ascii_case(value.trim())) && !new.kind.items().any(|n| n.name.eq_ignore_ascii_case(value.trim())) {
                    value.clear();
                }
            }
        })?;
        if !edited {
            return indented(s, &format!("{} not modified.", new.name));
        }
        let store = &s.server.adobe;
        for (ar, v) in store.values(&x, &old.name) {
            if gone.iter().any(|g| v == Value::Enumerated(g.key)) {
                let _ = store.set_value(&x.name, ar, &old.name, None);
            }
        }
        let _ = store.rename_values(&x.name, &old.name, Some(&new.name));
    }
    let mut fields = x.fields.clone();
    fields[i] = new.clone();
    let _ = s.server.adobe.set_fields(&x.name, &fields);
    if matches!((&old.kind, &new.kind), (Kind::Bounded(a), Kind::Bounded(b)) if a != b) {
        make_field(s, &System { fields, ..x }, &new.name)?;
    }
    indented(s, &format!("{} modified.", new.name))
}

fn remove_field(s: &mut Session, x: &System, i: usize) -> Outcome {
    let old = &x.fields[i];
    if old.kind == Kind::ArId {
        return indented(s, "Can't delete arId field");
    }
    if let Some(d) = x.fields.iter().find(|f| matches!(f.kind, Kind::Enumerated { depends_on: Some(on), .. } if usize::from(on) == i)) {
        return say(s, &format!("Can't delete field because it is depended on by {}", d.name));
    }
    let remove = crate::xns::adobe::Change::Remove(old.name.clone());
    let removed = s.confirm(&format!("Remove {}?", old.name))? && edit_ars(s, x, &|pairs| pairs.retain(|p| !p.0.eq_ignore_ascii_case(&old.name)))?;
    let Some(fields) = crate::xns::adobe::apply(&x.fields, &[remove]).filter(|_| removed) else {
        return indented(s, &format!("{} not removed.", old.name));
    };
    let _ = s.server.adobe.rename_values(&x.name, &old.name, None);
    let _ = s.server.adobe.set_fields(&x.name, &fields);
    indented(s, &format!("{} removed.", old.name))
}

/// The files of a system that Backup Systems and Destroy AR System save,
/// and Restore AR System brings back.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Description,
    User,
    Updater,
    Accelerators,
}

impl Part {
    const ALL: [Part; 4] = [Part::Description, Part::User, Part::Updater, Part::Accelerators];

    /// Its file in the backup, named as in the service's AdobeFolder.
    const fn file(self) -> &'static str {
        match self {
            Part::Description => "Description.file",
            Part::User => "DefaultUser.file",
            Part::Updater => "UpdaterBackingFile",
            Part::Accelerators => "Accelerators.dir",
        }
    }

    const fn storing(self) -> &'static str {
        match self {
            Part::Description => "Storing System Description... ",
            Part::User => "Storing .user file... ",
            Part::Updater => "Storing ...Updater Backing... ",
            Part::Accelerators => "Storing ...Accelerator Files... ",
        }
    }

    const fn save_question(self) -> &'static str {
        match self {
            Part::Description => "Save Description File",
            Part::User => "Save Default User File",
            Part::Updater => "Save Updater Backing File",
            Part::Accelerators => "Save Accelerator File",
        }
    }

    const fn restore_question(self) -> &'static str {
        match self {
            Part::Description => "Restore System Description",
            Part::User => "Restore Default User File",
            Part::Updater => "Restore Updater Backing File",
            Part::Accelerators => "Restore Accelerator Files",
        }
    }

    /// What the file holds; None for a user file never put.
    fn data(self, server: &Server, x: &System) -> Option<Vec<u8>> {
        let store = &server.adobe;
        match self {
            Part::Description => Some(render_backup(x).chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect()),
            Part::User => store.default_user(&x.name),
            Part::Updater => Some(store.update_list(&x.name).iter().map(|n| format!("{n}\n")).collect::<String>().into_bytes()),
            Part::Accelerators => Some(store.dump_accelerators(x).into_bytes()),
        }
    }

    fn save(self, s: &Session, x: &System, to: &mut Place) -> Result<(), String> {
        match self.data(&s.server, x) {
            Some(d) => to.store_version(self.file(), &d, s.server.file_time(), super::remote::filing_user(s), 1).map_err(String::from),
            None => Ok(()),
        }
    }
}

/// Ask for a backup's directory, made if it is not there; None once the
/// user was told why not.
fn backup_place(s: &mut Session) -> Result<Option<Place>, Stop> {
    let path = s.ask_needed("Backup Path", "")?;
    let mut place = super::remote::resolve(s, &path);
    if let (Err(Unreached::NotFound), Some((above, name))) = (&place, path.rsplit_once('/')) {
        if let Ok(mut p) = super::remote::resolve(s, above) {
            let made = p.make_dir(name, super::remote::filing_user(s));
            p.finish();
            if made.is_ok() {
                place = super::remote::resolve(s, &path);
            }
        }
    }
    let place = match place {
        Ok(p) => p,
        Err(why) => {
            s.say(match why {
                Unreached::Malformed(_) => "Illegal syntax",
                Unreached::NotFound => "directory cannot be created",
                other => other.message(),
            })?;
            return Ok(None);
        }
    };
    s.say(&format!("Backup path is set to: {path}"))?;
    if s.confirm("Confirm")? {
        return Ok(Some(place));
    }
    place.finish();
    Ok(None)
}

fn backup(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let Some(mut place) = backup_place(s)? else { return Ok(()) };
    for part in Part::ALL {
        s.term.put(&format!("{}{}", super::INDENT, part.storing()))?;
        match part.save(s, &x, &mut place) {
            Ok(()) => s.say("Done.")?,
            Err(why) => {
                s.say("Problems...")?;
                s.say(&why)?;
            }
        }
    }
    place.finish();
    Ok(())
}

fn destroy(s: &mut Session) -> Outcome {
    let name = s.ask_needed("Name of system to delete", "")?;
    let Some(x) = s.server.adobe.system(&name) else { return indented(s, "No AR system by that name!") };
    if s.confirm("Save/Backup anything relating to this AR System")? {
        let Some(mut place) = backup_place(s)? else { return Ok(()) };
        for part in Part::ALL {
            if s.confirm(part.save_question())? {
                if let Err(why) = part.save(s, &x, &mut place) {
                    s.say(&why)?;
                }
            }
        }
        place.finish();
    }
    if !s.confirm("Go ahead with Destroy")? {
        return say(s, "Destroy request canceled.");
    }
    if !s.confirm("Are you sure")? {
        return say(s, "Delete request canceled.");
    }
    match s.server.adobe.destroy(&x.name) {
        Ok(()) => {
            s.server.log("Adobe Service", &format!("System {} destroyed.", x.name));
            Ok(())
        }
        Err(e) => say(s, &e.to_string()),
    }
}

fn restore(s: &mut Session) -> Outcome {
    let name = s.ask_needed("Name of AR System to restore", "")?;
    s.indented("Restore From: ")?;
    s.indented("  Enter location as follows: ")?;
    s.indented("    (file service:domain:xerox)file drawer/file folder ")?;
    let from = ask_indented(s, "Restore From")?;
    let Ok(mut place) = super::remote::resolve(s, &from) else { return say(s, "Invalid location entered.") };
    let read = restore_from(s, first_part(&name), &mut place);
    place.finish();
    read
}

fn restore_from(s: &mut Session, name: &str, place: &mut Place) -> Outcome {
    if !s.confirm("Confirm")? {
        return Ok(());
    }
    if s.server.adobe.system(name).is_some() {
        return say(s, "this system already exists");
    }
    let mut wanted = Vec::new();
    for part in Part::ALL {
        if s.confirm(part.restore_question())? {
            wanted.push(part);
        }
    }
    let mut read = |part: Part| if wanted.contains(&part) { place.highest(part.file()).and_then(|e| place.read(&e).ok()) } else { None };
    // The rest belongs to a system, so there is nothing without this.
    let Some(text) = read(Part::Description).map(|d| latin(&d)) else { return say(s, "Error - File not found!") };
    let mut d = match parse_description(&text) {
        Ok(d) => d,
        Err(e) => return say(s, &e.to_string()),
    };
    d.name = name.to_string();
    let store = &s.server.adobe;
    let _ = store.restore(&d);
    if let Some(n) = next_submit_in(&text) {
        let _ = store.set_next_submit(name, n);
    }
    let Some(x) = store.system(name) else { return say(s, "this system does not exist") };
    if let Some(u) = read(Part::User) {
        let _ = store.set_default_user(name, &u);
    }
    for n in read(Part::Updater).map(|u| latin(&u)).unwrap_or_default().lines().filter_map(|l| l.trim().parse::<u32>().ok()) {
        let _ = store.queue(name, n..=n);
    }
    if let Some(a) = read(Part::Accelerators) {
        let _ = store.load_accelerators(&x, &String::from_utf8_lossy(&a));
    }
    Ok(())
}

/// The updater's work, from the server's timer (AdobeUpdaterImpl): the ARs
/// on each system's update list that are ready are read and their
/// accelerators set.  When there are none and it is between the system's
/// start and stop times, the round goes on: every AR in turn, from the one
/// after the last done, again and again.
pub fn update(server: &Server, now: i64) {
    let store = &server.adobe;
    let clock = (now + crate::time::host_utc_offset()).rem_euclid(86_400) as u32;
    for x in store.systems() {
        if store.changing(&x.name) {
            continue;
        }
        let ready = store.ready_updates(&x.name, now, UPDATES_PER_TICK);
        if !ready.is_empty() {
            let _ = refresh(server, &x, Some(&ready), None, |_| {});
        } else if let Some(first) = store.next_in_round(&x).filter(|_| x.updates_at(clock)) {
            let last = first.saturating_add(UPDATES_PER_TICK - 1).min(x.last_ar());
            let round: Vec<u32> = (first..=last).collect();
            if refresh(server, &x, Some(&round), None, |_| {}).is_ok() {
                let _ = store.set_last_updated(&x.name, last);
            }
        }
    }
}

/// ARs the updater reads each time the timer runs.
const UPDATES_PER_TICK: u32 = 50;

#[cfg(test)]
mod tests;
