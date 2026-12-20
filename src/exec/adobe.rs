//! The Adobe Service context: its twenty-two commands, by the names
//! AdobeServerControl registers in the XDE 5.0 AdobeService.bcd, with
//! the texts in that file.  What each does, and the order of its
//! questions, is the Project Management Services System Administrator's
//! Guide's (610E00220, chapter 2), whose examples prompt "Adobe!" when
//! enabled.

use super::{Access, Command, Outcome, Session, Stop};
use crate::adobe::{ar_file, parse_ar, parse_clock, parse_description, render_description, show_clock, show_runs, write_ar, Field, Info, Item, Kind, Possibility, System, Tool, Value, MAX_LENGTH, MAX_SUBMIT};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::server::{Run, Server};

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::Adobe), access, when, run }
}

fn started(s: &Session) -> bool {
    s.server.state(Service::Adobe) == Some(Run::Started)
}

fn stopped(s: &Session) -> bool {
    !started(s)
}

use super::always;
use Access::{Enabled, LoggedOn};

pub static COMMANDS: &[Command] = &[
    cmd("Backup Systems", Enabled, always, backup),
    cmd("Change FieldList", Enabled, started, change_fieldlist),
    cmd("Change Location of ARs", Enabled, started, change_location),
    cmd("Destroy AR System", Enabled, stopped, destroy),
    cmd("Examine UpdateList", LoggedOn, started, examine_updates),
    cmd("Find DataBase/Service", LoggedOn, always, find),
    cmd("Get Default User File", Enabled, started, get_user_file),
    cmd("List Systems", LoggedOn, started, list),
    cmd("Make Accelerator File", Enabled, started, make_accelerator),
    cmd("Put Default User File", Enabled, stopped, put_user_file),
    cmd("Put Submit Number", Enabled, started, put_submit),
    cmd("Put System Description", Enabled, started, put_description),
    cmd("Register System", Enabled, started, register_system),
    cmd("Restore AR System", Enabled, started, restore),
    cmd("Set Start Time", Enabled, started, |s| set_time(s, true)),
    cmd("Set Stop Time", Enabled, started, |s| set_time(s, false)),
    cmd("Show Accelerator Activity", LoggedOn, started, accelerator_activity),
    cmd("Show Client Activity", LoggedOn, started, client_activity),
    cmd("Show System Parameters", LoggedOn, started, parameters),
    cmd("UnRegister System", Enabled, started, unregister_system),
    cmd("Update All ARs", Enabled, started, update_all),
    cmd("Update Specified ARs", Enabled, started, update_specified),
];

/// The indent of a numbered list (NSExec's eight spaces).
const INDENT: &str = "        ";

fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

/// A number from 1 to `n` (`Enter number (1..3)`); None if none or a
/// wrong one was typed, after saying so.
fn number(s: &mut Session, prompt: &str, n: usize, wrong: &str) -> Result<Option<usize>, Stop> {
    let a = s.ask(&format!("{prompt} (1..{n})"))?;
    match a.trim().parse::<usize>() {
        Ok(k) if (1..=n).contains(&k) => Ok(Some(k - 1)),
        _ => {
            s.say(wrong)?;
            Ok(None)
        }
    }
}

/// A numbered list under a title, then its number.
fn menu(s: &mut Session, title: &str, items: &[String], prompt: &str, wrong: &str) -> Result<Option<usize>, Stop> {
    let mut text = format!("{title}\n");
    for (i, it) in items.iter().enumerate() {
        text.push_str(&format!("{INDENT}{}. {it}\n", i + 1));
    }
    s.term.put(&text)?;
    number(s, prompt, items.len(), wrong)
}

/// "Adobe systems" and their numbers: the system chosen.
fn which(s: &mut Session) -> Result<Option<System>, Stop> {
    let all = s.server.adobe.systems();
    if all.is_empty() {
        s.say("Unknown System")?;
        return Ok(None);
    }
    let names: Vec<String> = all.iter().map(|x| x.name.clone()).collect();
    Ok(menu(s, "Adobe systems", &names, "Enter System number", "invalid system number was entered")?.map(|i| all[i].clone()))
}

fn list(s: &mut Session) -> Outcome {
    let text: String = s.server.adobe.systems().iter().map(|x| format!("{}\n", x.name)).collect();
    s.term.put(&text).map_err(Stop::from)
}

fn client_activity(s: &mut Session) -> Outcome {
    let n = s.server.adobe.client_count();
    say(s, &format!("{INDENT}Client Count: {n}"))
}

fn accelerator_activity(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let a = s.server.adobe.activity(&x.name);
    say(s, &format!("Accelerator Reader Count: {}\nAccelerator Status: {}", a.readers, a.status()))
}

fn parameters(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let clock = |t: Option<u32>| t.map_or_else(|| "00:00:00".to_string(), show_clock);
    say(
        s,
        &format!(
            "System Parameters for {}\n{INDENT}Host: {}\n{INDENT}Directory: {}\n{INDENT}Version: {}\n{INDENT}Next Submit Number: {}\n{INDENT}Start Time: {}\n{INDENT}Stop Time: {}",
            x.name,
            x.host,
            x.directory,
            x.version,
            x.next_submit,
            clock(x.start),
            clock(x.stop)
        ),
    )
}

fn examine_updates(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let ars = s.server.adobe.update_list(&x.name);
    if ars.is_empty() {
        say(s, &format!("{INDENT}Update List is empty"))
    } else {
        say(s, &format!("{INDENT}Update List contains: {}", show_runs(&ars)))
    }
}

fn set_time(s: &mut Session, start: bool) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let a = s.ask(if start { "Enter Start Time" } else { "Enter Stop Time" })?;
    match parse_clock(&a) {
        Some(t) => {
            let _ = s.server.adobe.set_time(&x.name, start, Some(t));
            Ok(())
        }
        None => say(s, "Invalid Time Entered!"),
    }
}

fn put_submit(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let a = s.ask(&format!("Enter Next Submit Number (1..{MAX_SUBMIT})"))?;
    let Some(n) = a.trim().parse::<u32>().ok().filter(|n| (1..=MAX_SUBMIT).contains(n)) else {
        return say(s, "invalid number entered.");
    };
    if s.confirm("Confirm")? {
        let _ = s.server.adobe.set_next_submit(&x.name, n);
    }
    Ok(())
}

fn change_location(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let host = s.ask("Enter New Host (host:domain:organization)")?;
    if host.trim().is_empty() {
        return say(s, "no host entered.");
    }
    let directory = s.ask("Enter New Directory")?;
    if directory.trim().is_empty() {
        return say(s, "no directory entered.");
    }
    let _ = s.server.adobe.set_location(&x.name, host.trim(), directory.trim());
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

fn put_description(s: &mut Session) -> Outcome {
    let file = s.ask("Enter description file")?;
    if file.trim().is_empty() {
        return say(s, "Invalid description file specified.");
    }
    let parse_only = s.confirm("Parse Only?")?;
    s.term.put("Parsing Description... ")?;
    let Some(data) = working_file(s, &file) else { return say(s, "Error - File not found!") };
    let text: String = data.iter().map(|&b| char::from(b)).collect();
    let d = match parse_description(&text) {
        Ok(d) => d,
        Err(e) => return say(s, &e),
    };
    say(s, "OK.")?;
    if parse_only {
        return Ok(());
    }
    s.term.put("Storing Description ... ")?;
    match s.server.adobe.put(&d) {
        Ok(true) => {
            s.server.log("Adobe Service", &format!("System {} stored.", d.name));
            say(s, "ok.\nDone.")
        }
        Ok(false) => say(s, "Adobe system already exists."),
        Err(e) => say(s, &e.to_string()),
    }
}

/// The service's own name: the server's.
fn service(server: &Server) -> Name {
    Name::parse(&server.name(), &Name::default())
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

/// Put a system in the Clearinghouse: its object, whose adobeService
/// property names the service it lives on, and the service's group of
/// the systems it supports (AccessCHImpl, with CHEntries' adobeService).
pub fn register(server: &Server, n: &Name) -> crate::chs::Result<()> {
    let db = &server.chs;
    if db.distinguished(n).is_none() {
        db.create_object(n)?;
    }
    let me = service(server);
    db.set_item(n, property::ADOBE_SERVICE, &crate::chs::name_item(&me))?;
    if db.add_member(&me, property::ADOBE_SERVICE, n).is_err() {
        db.add_group(&me, property::ADOBE_SERVICE, std::slice::from_ref(n))?;
    }
    Ok(())
}

fn register_system(s: &mut Session) -> Outcome {
    let Some(n) = full_name(s, "Enter Fully-qualified DataBase Name")? else { return Ok(()) };
    let Some(x) = s.server.adobe.system(&n.to_string()) else { return say(s, "this system does not exist") };
    say(s, &format!("Registering {n}"))?;
    if !s.confirm("Confirm")? {
        return Ok(());
    }
    match register(&s.server, &n) {
        Ok(()) => {
            let _ = s.server.adobe.set_registered(&x.name, true);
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
    let gone = s.server.chs.delete_object(&n).is_ok();
    let _ = s.server.chs.delete_member(&service(&s.server), property::ADOBE_SERVICE, &n);
    if let Some(x) = s.server.adobe.system(&n.to_string()) {
        let _ = s.server.adobe.set_registered(&x.name, false);
    }
    say(s, if gone { "Done." } else { "Unsuccessful in unregistering database." })
}

/// A Clearinghouse name item (organization, domain, object strings).
fn item_name(item: &[u16]) -> Option<Name> {
    let bytes: Vec<u8> = item.iter().flat_map(|w| w.to_be_bytes()).collect();
    let mut r = crate::xns::courier::Reader::new(&bytes);
    let org = r.string().ok()?;
    let domain = r.string().ok()?;
    let object = r.string().ok()?;
    Some(Name::new(&object, &domain, &org))
}

/// Find DataBase/Service: a system's service, or a service's systems.
fn find(s: &mut Session) -> Outcome {
    let Some(n) = full_name(s, "Enter Fully-qualified DataBase or Service Name")? else { return Ok(()) };
    if let Some(service) = s.server.chs.retrieve_item(&n, property::ADOBE_SERVICE).ok().and_then(|(_, item)| item_name(&item)) {
        return say(s, &service.to_string());
    }
    match s.server.chs.retrieve_members(&n, property::ADOBE_SERVICE) {
        Ok((_, members)) => {
            let text: String = members.iter().map(|m| format!("{m}\n")).collect();
            s.term.put(&text).map_err(Stop::from)
        }
        Err(_) => say(s, "DataBase/Service does not exist"),
    }
}

/// The first part of a system's name, for its files.
fn short(x: &System) -> String {
    x.name.split(':').next().unwrap_or(&x.name).trim().to_string()
}

fn get_user_file(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let Some(data) = s.server.adobe.default_user(&x.name) else { return say(s, "Default User file does not exist.") };
    let name = format!("{}.user", short(&x));
    if s.server.boot.dir().join(&name).exists() {
        return say(s, &format!("{name} already exists on working directory."));
    }
    match s.server.boot.put(&name, &data) {
        Ok(()) => say(s, "Done."),
        Err(e) => say(s, &e),
    }
}

fn put_user_file(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let file = s.ask("Enter user file")?;
    let Some(data) = working_file(s, &file) else { return say(s, "file must be local.") };
    if data.len() > crate::adobe::MAX_USER_FILE {
        return say(s, "string too long");
    }
    let _ = s.server.adobe.set_default_user(&x.name, &data);
    say(s, "Done.")
}

fn update_all(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    if x.last_ar > 0 {
        let _ = s.server.adobe.queue(&x.name, 1..=x.last_ar);
    }
    say(s, "Done.")
}

fn update_specified(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    say(s, "Enter a range of AR numbers.")?;
    let first = s.ask("Enter first number in range")?.trim().parse::<u32>().ok();
    let last = s.ask("Enter last number in range")?.trim().parse::<u32>().ok();
    match (first, last) {
        (Some(a), Some(b)) if a >= 1 && a <= b && b - a < 1_000_000 => {
            let _ = s.server.adobe.queue(&x.name, a..=b);
            say(s, "Done.")
        }
        _ => say(s, "number entered is incorrect"),
    }
}

/// Progress as the service shows it: `1.. 20 .. 40 .. 379`.
struct Progress {
    shown: u32,
}

impl Progress {
    fn tick(&mut self, s: &mut Session, n: u32) -> Result<(), Stop> {
        if self.shown == 0 {
            s.term.put("1")?;
            self.shown = 1;
        } else if n.is_multiple_of(20) {
            s.term.put(&format!(".. {n} "))?;
            self.shown = n;
        }
        Ok(())
    }

    fn end(&mut self, s: &mut Session, n: u32) -> Result<(), Stop> {
        if n != self.shown && n > 0 {
            s.term.put(&format!(".. {n}"))?;
        }
        s.term.put("\n")?;
        Ok(())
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
    x.fields.iter().filter(|f| f.accelerated() && f.kind != Kind::ArId).map(|f| (f.name.clone(), pairs.iter().find(|(n, _)| n.eq_ignore_ascii_case(&f.name)).and_then(|(_, v)| Value::parse(&f.kind, v)))).collect()
}

/// Read ARs from the system's directory and set their accelerator
/// entries (of one field, or all).  Returns how many were read.
pub fn refresh(server: &Server, x: &System, only: Option<&[u32]>, field: Option<&str>, mut each: impl FnMut(u32)) -> Result<u32, String> {
    let mut place = super::remote::resolve_for(server, None, &x.location()).map_err(|_| "Unable to reach File service containing ARs".to_string())?;
    let ars = ar_numbers(&mut place);
    let mut count = 0;
    let r = ars.and_then(|ars| {
        // A listed AR with no file has nothing to update.
        for &n in only.unwrap_or(&[]) {
            if ars.binary_search_by_key(&n, |(a, _)| *a).is_err() {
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

/// Rewrite every AR's text (a field renamed or removed).
fn edit_ars(s: &mut Session, x: &System, edit: &dyn Fn(&mut Vec<(String, String)>)) -> Result<bool, Stop> {
    let mut place = match super::remote::resolve_for(&s.server, None, &x.location()) {
        Ok(p) => p,
        Err(_) => {
            s.say("Unable to reach File service containing ARs")?;
            return Ok(false);
        }
    };
    let ars = match ar_numbers(&mut place) {
        Ok(a) => a,
        Err(_) => {
            place.finish();
            s.say("Unable to reach File service containing ARs")?;
            return Ok(false);
        }
    };
    s.term.put("Editing ARs: ")?;
    let mut p = Progress { shown: 0 };
    let mut n = 0;
    let who = super::remote::filing_user(s);
    for (ar, e) in ars {
        let Ok(data) = place.read(&e) else { continue };
        let mut pairs = parse_ar(&data);
        edit(&mut pairs);
        if let Err(why) = place.store_version(&ar_file(ar), &write_ar(&pairs), crate::xns::filing::tree::now(), who.clone(), 0) {
            place.finish();
            s.say("")?;
            s.say(if why.contains("full") { "File server containing ARs is full" } else { "Adobe service doesn't have correct access to edit ARs." })?;
            return Ok(false);
        }
        n += 1;
        p.tick(s, n)?;
    }
    p.end(s, n)?;
    place.finish();
    Ok(true)
}

/// Rebuild one field's accelerator from the ARs, with progress.
fn make_field(s: &mut Session, x: &System, field: &str) -> Outcome {
    s.term.put(&format!("Making Accelerator file for {field}: "))?;
    let _ = s.server.adobe.rename_values(&x.name, field, None);
    let server = s.server.clone();
    let mut ticks = Vec::new();
    let r = refresh(&server, x, None, Some(field), |n| ticks.push(n));
    let mut p = Progress { shown: 0 };
    for &n in &ticks {
        p.tick(s, n)?;
    }
    p.end(s, ticks.last().copied().unwrap_or(0))?;
    if let Err(why) = r {
        say(s, &why)?;
    }
    Ok(())
}

fn make_accelerator(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let names: Vec<String> = x.fields.iter().map(|f| f.name.clone()).collect();
    let Some(i) = menu(s, &format!("Fields of {}", x.name), &names, "Enter number", "number entered is incorrect")? else { return Ok(()) };
    if !x.fields[i].accelerated() {
        return say(s, "No accelerator file for this field because it is an unbounded string");
    }
    let name = x.fields[i].name.clone();
    make_field(s, &x, &name)
}

/// The kinds Change FieldList adds (no ARId).
const KINDS: [&str; 5] = ["DateTime", "Numeric", "Bounded String", "Enumerated", "Unbounded String"];

/// "EnumeratedItem:" until an empty answer; keys follow the highest in
/// the system.
fn ask_items(s: &mut Session, next_key: &mut u16, mut items: Vec<Item>) -> Result<Vec<Item>, Stop> {
    loop {
        let a = s.ask("EnumeratedItem")?;
        if a.trim().is_empty() {
            return Ok(items);
        }
        if items.len() < crate::adobe::MAX_ITEMS {
            *next_key = next_key.saturating_add(1);
            items.push(Item { name: a.trim().to_string(), key: *next_key });
        }
    }
}

/// A field's attributes, asked for (Add) or with the old ones offered
/// (Modify).
fn ask_field(s: &mut Session, x: &System, old: Option<&Field>, kind: Kind) -> Result<Option<Field>, Stop> {
    let name = s.ask_default("Field Name", old.map_or("", |f| f.name.as_str()))?;
    let name = name.trim().to_string();
    if name.is_empty() {
        return Ok(None);
    }
    if x.fields.iter().any(|f| f.name.eq_ignore_ascii_case(&name) && old.is_none_or(|o| !o.name.eq_ignore_ascii_case(&f.name))) {
        s.say("Field with that name already exists!")?;
        return Ok(None);
    }
    let mut next_key = x.fields.iter().flat_map(|f| f.kind.items().map(|i| i.key)).max().unwrap_or(0);
    let kind = match kind {
        Kind::Bounded(n) => {
            let a = s.ask_default(&format!("MaxLength (1..{MAX_LENGTH})"), &if n == 0 { String::new() } else { n.to_string() })?;
            match a.trim().parse::<u16>() {
                Ok(n) if (1..=MAX_LENGTH).contains(&n) => Kind::Bounded(n),
                _ => {
                    s.say("invalid number entered.")?;
                    return Ok(None);
                }
            }
        }
        Kind::Enumerated { depends_on, possibilities } if old.is_some() => {
            // Modify: the items stay; new ones may be added to each set.
            let mut ps = Vec::new();
            for p in possibilities {
                let on = usize::from(depends_on).checked_sub(1).and_then(|j| x.fields.get(j)).and_then(|f| f.kind.items().find(|i| i.key == p.key)).map(|i| i.name.clone());
                match &on {
                    Some(item) => s.say(&format!("EnumeratedItems dependent on {item} are:"))?,
                    None => s.say("Independent EnumeratedItems are:")?,
                }
                for it in &p.items {
                    s.say(&format!("{INDENT}{}", it.name))?;
                }
                let items = ask_items(s, &mut next_key, p.items.clone())?;
                ps.push(Possibility { key: p.key, items });
            }
            Kind::Enumerated { depends_on, possibilities: ps }
        }
        Kind::Enumerated { .. } => {
            let enums: Vec<(usize, &Field)> = x.fields.iter().enumerate().filter(|(_, f)| matches!(f.kind, Kind::Enumerated { .. })).collect();
            let mut text = "DependsOn?\n".to_string();
            for (i, f) in &enums {
                text.push_str(&format!("{INDENT}{}. {}\n", i + 1, f.name));
            }
            s.term.put(&text)?;
            let a = s.ask("Enter number (0 if NIL DependsOn)")?;
            let Ok(k) = a.trim().parse::<usize>() else {
                s.say("invalid number entered.")?;
                return Ok(None);
            };
            if k == 0 {
                s.say("Independent EnumeratedItems")?;
                let items = ask_items(s, &mut next_key, Vec::new())?;
                Kind::Enumerated { depends_on: 0, possibilities: vec![Possibility { key: 0, items }] }
            } else {
                let Some((_, on)) = enums.iter().find(|(i, _)| i + 1 == k) else {
                    s.say("You must select an enumerated field!!")?;
                    return Ok(None);
                };
                let keys: Vec<Item> = on.kind.items().cloned().collect();
                let mut ps = Vec::new();
                for it in keys {
                    s.say(&format!("EnumeratedItems dependent on {}", it.name))?;
                    let items = ask_items(s, &mut next_key, Vec::new())?;
                    ps.push(Possibility { key: it.key, items });
                }
                Kind::Enumerated { depends_on: k as u16, possibilities: ps }
            }
        }
        k => k,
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
    let types = ["Modify".to_string(), "Add".to_string(), "Remove".to_string()];
    let Some(change) = menu(s, "Type of change?", &types, "Enter number", "invalid number was entered")? else { return Ok(()) };
    let names: Vec<String> = x.fields.iter().map(|f| f.name.clone()).collect();
    match change {
        // Modify
        0 => {
            let Some(i) = menu(s, "Which field?", &names, "Enter number", "invalid number was entered")? else { return Ok(()) };
            let old = x.fields[i].clone();
            let Some(new) = ask_field(s, &x, Some(&old), old.kind.clone())? else { return Ok(()) };
            if !s.confirm("Is this right?")? {
                return say(s, &format!("{} not modified.", old.name));
            }
            let renamed = !old.name.eq_ignore_ascii_case(&new.name) || old.name != new.name;
            if renamed {
                let (from, to) = (old.name.clone(), new.name.clone());
                if !edit_ars(s, &x, &move |pairs| {
                    for p in pairs.iter_mut().filter(|p| p.0.eq_ignore_ascii_case(&from)) {
                        p.0.clone_from(&to);
                    }
                })? {
                    return say(s, &format!("{} not modified.", old.name));
                }
                let _ = s.server.adobe.rename_values(&x.name, &old.name, Some(&new.name));
            }
            let mut fields = x.fields.clone();
            fields[i] = new.clone();
            let _ = s.server.adobe.set_fields(&x.name, &fields);
            let shrunk = match (&old.kind, &new.kind) {
                (Kind::Bounded(a), Kind::Bounded(b)) => b < a,
                (a, b) => a.items().count() > b.items().count(),
            };
            if shrunk && new.accelerated() {
                let x = s.server.adobe.system(&x.name).unwrap_or(x);
                make_field(s, &x, &new.name)?;
            }
            say(s, &format!("{} modified.", new.name))
        }
        // Add
        1 => {
            let Some(k) = menu(s, "Field Type?", &KINDS.map(str::to_string), "Enter choice number", "invalid number was entered")? else { return Ok(()) };
            let kind = match k {
                0 => Kind::DateTime,
                1 => Kind::Numeric,
                2 => Kind::Bounded(0),
                3 => Kind::Enumerated { depends_on: 0, possibilities: Vec::new() },
                _ => Kind::Unbounded,
            };
            let Some(new) = ask_field(s, &x, None, kind)? else { return Ok(()) };
            if !s.confirm("Is this right?")? {
                return say(s, &format!("{} not added.", new.name));
            }
            let mut fields = x.fields.clone();
            fields.push(new.clone());
            let _ = s.server.adobe.set_fields(&x.name, &fields);
            say(s, &format!("{} added.", new.name))
        }
        // Remove
        _ => {
            let Some(i) = menu(s, "Which field?", &names, "Enter number", "invalid number was entered")? else { return Ok(()) };
            let old = x.fields[i].clone();
            if old.kind == Kind::ArId {
                return say(s, "Can't delete arId field");
            }
            if let Some(d) = x.fields.iter().find(|f| matches!(f.kind, Kind::Enumerated { depends_on, .. } if usize::from(depends_on) == i + 1)) {
                return say(s, &format!("Can't delete field because it is depended on by {}", d.name));
            }
            if !s.confirm(&format!("Remove {}?", old.name))? {
                return say(s, &format!("{} not removed.", old.name));
            }
            let from = old.name.clone();
            if !edit_ars(s, &x, &move |pairs| pairs.retain(|p| !p.0.eq_ignore_ascii_case(&from)))? {
                return say(s, &format!("{} not removed.", old.name));
            }
            let Some(fields) = crate::xns::adobe::apply(&x.fields, &[crate::xns::adobe::Change::Remove(old.name.clone())]) else {
                return say(s, &format!("{} not removed.", old.name));
            };
            let _ = s.server.adobe.rename_values(&x.name, &old.name, None);
            let _ = s.server.adobe.set_fields(&x.name, &fields);
            say(s, &format!("{} removed.", old.name))
        }
    }
}

/// The files a backup holds (AdobeFolder/<system>/ on the server).
const DESCRIPTION_FILE: &str = "Description.file";
const USER_FILE: &str = "DefaultUser.file";
const UPDATER_FILE: &str = "UpdaterBackingFile";
const ACCELERATORS_FILE: &str = "Accelerators.dir";

/// The parts of a system that Backup Systems and Destroy AR System save,
/// and Restore AR System brings back.
#[derive(Clone, Copy)]
struct Parts {
    description: bool,
    user: bool,
    updater: bool,
    accelerators: bool,
}

const ALL_PARTS: Parts = Parts { description: true, user: true, updater: true, accelerators: true };

/// Store a system's files in a remote directory, saying each.
fn save(s: &mut Session, x: &System, path: &str, parts: Parts) -> Outcome {
    let mut place = match super::remote::resolve(s, path) {
        Ok(p) => p,
        Err(why) => return say(s, why),
    };
    let who = super::remote::filing_user(s);
    let now = crate::xns::filing::tree::now();
    let store = &s.server.adobe;
    let user = store.default_user(&x.name);
    let updates: String = store.update_list(&x.name).iter().map(|n| format!("{n}\n")).collect();
    let files: [(bool, &str, &str, Option<Vec<u8>>); 4] = [
        (parts.description, "Storing System Description...", DESCRIPTION_FILE, Some(render_description(&x.description()).into_bytes())),
        (parts.user, "Storing .user file...", USER_FILE, user),
        (parts.updater, "Storing ...Updater Backing...", UPDATER_FILE, Some(updates.into_bytes())),
        (parts.accelerators, "Storing ...Accelerator Files...", ACCELERATORS_FILE, Some(store.dump_accelerators(x).into_bytes())),
    ];
    for (wanted, text, file, data) in files {
        if !wanted {
            continue;
        }
        s.term.put(&format!("{text} "))?;
        let r = match data {
            Some(d) => place.store_version(file, &d, now, who.clone(), 1),
            None => Ok(()),
        };
        match r {
            Ok(()) => s.say("Done")?,
            Err(why) => {
                s.say(&why)?;
                place.finish();
                return Ok(());
            }
        }
    }
    place.finish();
    Ok(())
}

fn backup(s: &mut Session) -> Outcome {
    let Some(x) = which(s)? else { return Ok(()) };
    let path = s.ask("Backup path")?;
    if path.trim().is_empty() {
        return say(s, "Illegal syntax");
    }
    say(s, &format!("Backup path is set to: {}", path.trim()))?;
    if !s.confirm("Confirm")? {
        return Ok(());
    }
    save(s, &x, path.trim(), ALL_PARTS)
}

fn destroy(s: &mut Session) -> Outcome {
    let name = s.ask("Name of system to delete")?;
    let Some(x) = s.server.adobe.system(&name) else { return say(s, "No AR system by that name!") };
    if s.confirm("Save/Backup anything relating to this AR System?")? {
        let path = s.ask("Backup Path")?;
        if path.trim().is_empty() {
            return say(s, "Illegal syntax");
        }
        say(s, &format!("Backup path is set to: {}", path.trim()))?;
        let parts = Parts {
            description: s.confirm("Save Description File")?,
            user: s.confirm("Save Default User File")?,
            updater: s.confirm("Save Updater Backing File")?,
            accelerators: s.confirm("Save Accelerator File")?,
        };
        save(s, &x, path.trim(), parts)?;
    }
    if !s.confirm("Go ahead with Destroy?")? {
        return say(s, "Destroy request canceled.");
    }
    match s.server.adobe.destroy(&x.name) {
        Ok(()) => {
            s.server.log("Adobe Service", &format!("System {} destroyed.", x.name));
            say(s, "Done.")
        }
        Err(e) => say(s, &e.to_string()),
    }
}

fn restore(s: &mut Session) -> Outcome {
    let name = s.ask("Name of AR System to restore")?;
    if name.trim().is_empty() {
        return say(s, "No name was entered.");
    }
    if s.server.adobe.system(&name).is_some() {
        return say(s, "this system already exists");
    }
    say(s, "  Enter location as follows: \n    (file service:domain:xerox)file drawer/file folder ")?;
    let from = s.ask("Restore From")?;
    let mut place = match super::remote::resolve(s, from.trim()) {
        Ok(p) => p,
        Err(_) => return say(s, "Invalid location entered."),
    };
    let read = |place: &mut super::remote::Place, file: &str| place.highest(file).and_then(|e| place.read(&e).ok());
    let parts = Parts {
        description: s.confirm("Restore System Description")?,
        user: s.confirm("Restore Default User File")?,
        updater: s.confirm("Restore Updater Backing File")?,
        accelerators: s.confirm("Restore Accelerator Files")?,
    };
    let text = read(&mut place, DESCRIPTION_FILE).map(|d| d.iter().map(|&b| char::from(b)).collect::<String>());
    let d = match text.as_deref().map(parse_description) {
        Some(Ok(d)) if parts.description => d,
        Some(Err(e)) => {
            place.finish();
            return say(s, &e);
        }
        _ => {
            place.finish();
            return say(s, "Error - File not found!");
        }
    };
    let store = &s.server.adobe;
    let _ = store.restore(&d);
    let Some(x) = store.system(&d.name) else {
        place.finish();
        return say(s, "this system does not exist");
    };
    if parts.user {
        if let Some(u) = read(&mut place, USER_FILE) {
            let _ = store.set_default_user(&x.name, &u);
        }
    }
    if parts.updater {
        if let Some(u) = read(&mut place, UPDATER_FILE) {
            for n in String::from_utf8_lossy(&u).lines().filter_map(|l| l.trim().parse::<u32>().ok()) {
                let _ = store.queue(&x.name, n..=n);
            }
        }
    }
    if parts.accelerators {
        if let Some(a) = read(&mut place, ACCELERATORS_FILE) {
            let _ = store.load_accelerators(&x, &String::from_utf8_lossy(&a));
        }
    }
    place.finish();
    say(s, "Done.")
}

/// The updater's work, from the server's timer: lost stores go on the
/// update list, the daily update window puts every AR there, and a few
/// listed ARs are read and their accelerators set.
pub fn update(server: &Server, now: i64) {
    let store = &server.adobe;
    let _ = store.lost_updates(now);
    let local = now + crate::time::host_utc_offset();
    let (day, clock) = (local.div_euclid(86_400), local.rem_euclid(86_400) as u32);
    for x in store.systems() {
        if store.update_due(&x, day, clock) {
            if x.last_ar > 0 {
                let _ = store.queue(&x.name, 1..=x.last_ar);
            }
            let _ = store.set_updated_day(&x.name, day);
        }
        let list: Vec<u32> = store.update_list(&x.name).into_iter().take(UPDATES_PER_TICK).collect();
        if !list.is_empty() {
            let _ = refresh(server, &x, Some(&list), None, |_| {});
        }
    }
}

/// ARs the updater reads each time the timer runs.
const UPDATES_PER_TICK: usize = 50;

#[cfg(test)]
mod tests;
