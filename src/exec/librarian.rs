//! The Librarian Service context (LS): its thirteen commands and their
//! texts are those of Services 11.2 (`LibrarianService.messages`); which
//! texts each command uses, and in what order, is read from
//! LibServControl, and what each does from the XDE Project Management
//! Services System Administrator's Guide (610E00220, chapter 3), whose
//! examples indent prompts three spaces and name a registered database
//! in full.  List Databases' layout is Drongo's reading of the code.

use super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::librarian::{name_ok, Database, MAX_VERSIONS};
use crate::server::Run;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::Librarian), access, when: super::always, run }
}

/// Destroy Database is "available to the enabled user when the
/// Librarian service is stopped".
fn stopped(s: &Session) -> bool {
    s.server.state(Service::Librarian) != Some(Run::Started)
}

pub static COMMANDS: &[Command] = &[
    cmd("Backup Databases", Access::Enabled, backup),
    cmd("Checkin Libject", Access::Enabled, checkin),
    cmd("Create Database", Access::Enabled, create),
    Command { words: "Destroy Database", context: Some(Service::Librarian), access: Access::Enabled, when: stopped, run: destroy },
    cmd("List Databases", Access::LoggedOn, list),
    cmd("Recover Database", Access::Enabled, recover),
    cmd("Register Database", Access::Enabled, register_database),
    cmd("Set Authentication Level", Access::Enabled, set_authentication_level),
    cmd("Set Backup Path", Access::Enabled, set_backup_path),
    cmd("Set Readers", Access::Enabled, set_readers),
    cmd("Set Writers", Access::Enabled, set_writers),
    cmd("Toggle Tracing", Access::Enabled, toggle_tracing),
    cmd("Unregister Database", Access::Enabled, unregister_database),
];

fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

/// "Which database?": one of the databases, or None (none chosen, or
/// there are none: "No such database.").
fn which(s: &mut Session) -> Result<Option<Database>, Stop> {
    let all = s.server.librarian.databases();
    if all.is_empty() {
        s.say("No such database.")?;
        return Ok(None);
    }
    let names: Vec<String> = all.iter().map(|d| d.name.clone()).collect();
    Ok(s.choose("Which database?", &names)?.map(|i| all[i].clone()))
}

fn create(s: &mut Session) -> Outcome {
    let name = s.ask("   Database name")?;
    if name.is_empty() {
        return say(s, "  Command cancelled.");
    }
    if !name_ok(&name) {
        return say(s, "Illegal database name.  Special characters not allowed.");
    }
    s.term.put(&format!("Creating '{name}' ... "))?;
    match s.server.librarian.create(&name) {
        Ok(true) => {
            s.server.log("Librarian Service", &format!("Database {name} created."));
            say(s, "done.")
        }
        Ok(false) => say(s, "already exists"),
        Err(e) => say(s, &format!("{e}")),
    }
}

fn destroy(s: &mut Session) -> Outcome {
    let Some(d) = which(s)? else { return Ok(()) };
    if !s.confirm(&format!("Destroy {}.  Confirm", d.name))? {
        return say(s, "  Command cancelled.");
    }
    s.term.put(&format!("Destroying '{}' ... ", d.name))?;
    match s.server.librarian.destroy(&d.name) {
        Ok(()) => say(s, "done."),
        Err(_) => say(s, "Files in use."),
    }
}

/// The database's state lines, as LibServControl puts them.
fn describe(s: &Session, d: &Database) -> String {
    let state = match s.server.state(Service::Librarian) {
        Some(Run::Started) => "up and running",
        _ => "now stopped",
    };
    let level = if d.strong { "strong" } else { "simple" };
    let backup = if d.backup_path.is_empty() { "don't backup".to_string() } else { format!("{}  {}", d.backup_path, d.versions) };
    format!("{}: {state}\n  Readers:  {}\n  Writers:  {}\n  Authentication level:  {level}\n  Backup path:  {backup}\n", d.name, d.readers, d.writers)
}

/// List Databases: those matching the pattern typed (`*` any run of
/// characters), by name, or with Verbose feedback their parameters and
/// data file.
fn list(s: &mut Session) -> Outcome {
    let pattern = s.ask_default("   Database name", "*")?;
    let verbose = s.confirm("Verbose feedback?")?;
    let all: Vec<Database> = s.server.librarian.databases().into_iter().filter(|d| crate::chs::matches(&pattern, &d.name)).collect();
    if all.is_empty() {
        return say(s, "No such database.");
    }
    let mut text = String::new();
    for d in &all {
        if verbose {
            text.push_str(&describe(s, d));
            if let Ok(m) = std::fs::metadata(s.server.librarian.file(&d.name)) {
                let when = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs() as i64);
                text.push_str(&format!("  {}.db  {}  {} bytes\n", d.name, super::format::local_date(when), m.len()));
            }
        } else {
            text.push_str(&format!("{}\n", d.name));
        }
    }
    s.term.put(&text).map_err(Stop::from)
}

fn set_group(s: &mut Session, readers: bool) -> Outcome {
    let Some(d) = which(s)? else { return Ok(()) };
    let (prompt, current) = if readers { ("   Group allowed to read this data base", d.readers.clone()) } else { ("   Group allowed to write this data base", d.writers.clone()) };
    let typed = s.ask_default(prompt, &current)?;
    let group = if typed.is_empty() || typed == "*" {
        "*".to_string()
    } else {
        let (dom, org) = s.server.domain();
        Name::parse(&typed, &Name::new("", &dom, &org)).to_string()
    };
    let lib = &s.server.librarian;
    let r = if readers { lib.set_readers(&d.name, &group) } else { lib.set_writers(&d.name, &group) };
    say(s, if r.is_ok() { "done." } else { "  Database is unavailable." })
}

fn set_readers(s: &mut Session) -> Outcome {
    set_group(s, true)
}

fn set_writers(s: &mut Session) -> Outcome {
    set_group(s, false)
}

fn set_authentication_level(s: &mut Session) -> Outcome {
    let Some(d) = which(s)? else { return Ok(()) };
    let levels = ["strong".to_string(), "simple".to_string()];
    let Some(i) = s.choose("Authentication level needed for opening session", &levels)? else { return Ok(()) };
    let r = s.server.librarian.set_strong(&d.name, i == 0);
    say(s, if r.is_ok() { "done." } else { "  Database is unavailable." })
}

fn set_backup_path(s: &mut Session) -> Outcome {
    let Some(d) = which(s)? else { return Ok(()) };
    let path = s.ask_default("   Path to back up files for this data base", &d.backup_path)?;
    let versions = if path.is_empty() {
        d.versions
    } else {
        loop {
            let typed = s.ask_default("   Number of backup versions to keep", &d.versions.to_string())?;
            match typed.parse::<u32>() {
                Ok(n) if (1..=MAX_VERSIONS).contains(&n) => break n,
                _ => s.say(&format!("Enter a number between 1 and {MAX_VERSIONS}"))?,
            }
        }
    };
    let r = s.server.librarian.set_backup(&d.name, &path, versions);
    say(s, if r.is_ok() { "done." } else { "  Database is unavailable." })
}

/// Backup Databases: back up every database that has a backup path now
/// (the service does so every 24 hours itself), as `<database>.LibDB`
/// in its backup directory, keeping its number of versions.
fn backup(s: &mut Session) -> Outcome {
    for d in s.server.librarian.databases() {
        if d.backup_path.is_empty() {
            continue;
        }
        say(s, &format!("{}: backup started.", d.name))?;
        let r = back_up(&s.server, &d);
        s.server.librarian.backed_up(&d.name, r.is_ok(), crate::store::now_unix());
        match r {
            Ok(()) => say(s, &format!("{}: backup completed.", d.name))?,
            Err(why) => {
                say(s, &backup_failed(&d, &why))?;
                say(s, "  Continuing to next database.")?;
            }
        }
    }
    Ok(())
}

/// What Backup Databases says when a database's backup was not stored.
pub fn backup_failed(d: &Database, why: &str) -> String {
    format!("Store of {}{}.{} failed:  {why}", d.backup_path, d.name, BACKUP_TYPE)
}

/// Store one database's backup, with the server's own credentials (the
/// guide: the Librarian uses the service's, not the logged-on user's).
pub fn back_up(server: &crate::server::Server, d: &Database) -> Result<(), String> {
    let data = server.librarian.snapshot(&d.name).map_err(|e| e.to_string())?;
    let mut place = super::remote::resolve_for(server, None, &d.backup_path).map_err(|e| e.to_string())?;
    let r = place.store_version(&backup_file(&d.name), &data, crate::xns::filing::tree::now(), None, d.versions as usize);
    place.finish();
    if r.is_ok() {
        server.log("Librarian Service", &format!("{}: backup completed.", d.name));
    }
    r
}

const BACKUP_TYPE: &str = "LibDB";

fn backup_file(name: &str) -> String {
    format!("{name}.{BACKUP_TYPE}")
}

fn recover(s: &mut Session) -> Outcome {
    let name = s.ask("   Database name")?;
    if name.is_empty() {
        return say(s, "  Command cancelled.");
    }
    if !name_ok(&name) {
        return say(s, "Illegal database name.  Special characters not allowed.");
    }
    let default = s.server.librarian.database(&name).map(|d| d.backup_path).unwrap_or_default();
    let path = s.ask_default("   Recovery path", &default)?;
    if path.is_empty() {
        return say(s, "  Command cancelled.");
    }
    if s.server.librarian.database(&name).is_some() && !s.confirm("Recover will delete existing data base.  Confirm")? {
        return say(s, "  Command cancelled.");
    }
    say(s, &format!("{name}: recovery started."))?;
    let got = super::remote::resolve(s, &path).map_err(|e| e.to_string()).and_then(|mut place| {
        let r = match place.highest(&backup_file(&name)) {
            Some(e) => place.read(&e),
            None => Err("Not found.".to_string()),
        };
        place.finish();
        r
    });
    match got.and_then(|data| s.server.librarian.recover(&name, &data).map_err(|e| e.to_string())) {
        Ok(()) => {
            s.server.log("Librarian Service", &format!("{name}: recovery completed."));
            say(s, &format!("{name}: recovery completed."))
        }
        Err(why) => say(s, &format!("Retrieve of {path}{name}.{BACKUP_TYPE} failed:  {why}")),
    }
}

/// A database's Clearinghouse name: as typed, in the server's domain and
/// organization unless they are given.
fn ch_name(s: &Session, database: &str) -> Name {
    ch_name_at(&s.server, database)
}

/// The same, for the server itself (the management API).
pub fn ch_name_at(server: &crate::server::Server, database: &str) -> Name {
    let (d, o) = server.domain();
    Name::parse(database, &Name::new("", &d, &o))
}

/// "   Database name": a database of this service, typed as a name that
/// may carry a domain and organization.
fn named_ch(s: &mut Session) -> Result<Option<(Database, Name)>, Stop> {
    let typed = s.ask("   Database name")?;
    if typed.is_empty() {
        return Ok(None);
    }
    let n = ch_name(s, &typed);
    match s.server.librarian.database(&n.object) {
        Some(d) => Ok(Some((d, n))),
        None => {
            s.say("No such database.")?;
            Ok(None)
        }
    }
}

fn register_database(s: &mut Session) -> Outcome {
    let Some((d, n)) = named_ch(s)? else { return Ok(()) };
    s.term.put(&format!("Registering '{n}' ... "))?;
    match register(&s.server, &n) {
        Ok(()) => {
            let _ = s.server.librarian.set_registered(&d.name, true);
            say(s, "done.")
        }
        Err(e) => say(s, &format!("{e:?}")),
    }
}

/// The service's own name: the server's.
fn service(server: &crate::server::Server) -> Name {
    Name::parse(&server.name(), &Name::default())
}

/// Put a database in the Clearinghouse: its object, whose
/// librarianService property names the service it lives on, and the
/// service's group of the databases it supports.
pub fn register(server: &crate::server::Server, n: &Name) -> crate::chs::Result<()> {
    let db = &server.chs;
    if db.distinguished(n).is_none() {
        db.create_object(n)?;
    }
    let me = service(server);
    db.set_item(n, property::LIBRARIAN_SERVICE, &crate::chs::name_item(&me))?;
    if db.add_member(&me, property::LIBRARIAN_SERVICE, n).is_err() {
        db.add_group(&me, property::LIBRARIAN_SERVICE, std::slice::from_ref(n))?;
    }
    Ok(())
}

fn unregister_database(s: &mut Session) -> Outcome {
    let Some((d, n)) = named_ch(s)? else { return Ok(()) };
    s.term.put(&format!("Unregistering '{n}' ... "))?;
    unregister(&s.server, &d, &n);
    say(s, "done.")
}

/// Take a database out of the Clearinghouse: its object, and its name
/// from the service's group.
pub fn unregister(server: &crate::server::Server, d: &Database, n: &Name) {
    let _ = server.chs.delete_object(n);
    let _ = server.chs.delete_member(&service(server), property::LIBRARIAN_SERVICE, n);
    let _ = server.librarian.set_registered(&d.name, false);
}

fn toggle_tracing(s: &mut Session) -> Outcome {
    let on = s.server.librarian.toggle_tracing();
    say(s, if on { "Tracing now on." } else { "No more tracing." })
}

fn checkin(s: &mut Session) -> Outcome {
    let Some(d) = which(s)? else { return Ok(()) };
    let name = s.ask("   Libject name")?;
    if name.is_empty() {
        return say(s, "  Command cancelled.");
    }
    match s.server.librarian.libject(&d.name, &name) {
        Ok(Some(l)) if l.checked_out_by.is_none() => say(s, "Not checked out."),
        Ok(Some(l)) => {
            s.term.put(&format!("Checking in {} ... ", l.name))?;
            let r = s.server.librarian.check_in(&d.name, &l.name);
            say(s, if r.is_ok() { "done." } else { "Unknown librarian error." })
        }
        Ok(None) => say(s, "Not found."),
        Err(_) => say(s, "  Database is unavailable."),
    }
}

#[cfg(test)]
mod tests;
