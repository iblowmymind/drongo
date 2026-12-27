//! The Librarian Service context (LS): its thirteen commands, compared
//! with Services 11.2's `LibServControl` for what each asks, in which
//! order, and says, and with `LibrarianService.messages` for the words.
//! What the backups and recoveries do goes to the service's log, not to
//! the Executive.

use super::databases::{refusal, Keeper};
use super::{Access, Command, Context, Naming, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::Name;
use crate::librarian::{name_ok, Database, FILE_TYPE, MAX_VERSIONS};
use crate::server::{Run, Server};
use crate::xns::librarian::{error, release};

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::Librarian)), access, when, run }
}

fn started(s: &Session) -> bool {
    s.server.state(Service::Librarian) == Some(Run::Started)
}

fn stopped(s: &Session) -> bool {
    !started(s)
}

pub static COMMANDS: &[Command] = &[
    cmd("Backup Databases", Access::Enabled, started, backup),
    cmd("Checkin Libject", Access::Enabled, started, checkin),
    cmd("Create Database", Access::Enabled, started, create),
    cmd("Destroy Database", Access::Enabled, stopped, destroy),
    cmd("List Databases", Access::Anyone, started, list),
    cmd("Recover Database", Access::Enabled, started, recover),
    cmd("Register Database", Access::Enabled, started, register_database),
    cmd("Set Authentication Level", Access::Enabled, started, set_authentication_level),
    cmd("Set Backup Path", Access::Enabled, started, set_backup_path),
    cmd("Set Readers", Access::Enabled, started, |s| set_group(s, Group::Readers)),
    cmd("Set Writers", Access::Enabled, started, |s| set_group(s, Group::Writers)),
    cmd("Toggle Tracing", Access::Enabled, super::always, toggle_tracing),
    cmd("Unregister Database", Access::Enabled, started, unregister_database),
];

const DONE: &str = "done.";
const CANCELLED: &str = "  Command cancelled.";
const UNAVAILABLE: &str = "  Database is unavailable.";

fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

/// Choose one of the databases, or None (none chosen, or there are none:
/// "No such database.").
fn which(s: &mut Session, title: &str) -> Result<Option<Database>, Stop> {
    let all = s.server.librarian.databases();
    if all.is_empty() {
        s.say("No such database.")?;
        return Ok(None);
    }
    let names: Vec<String> = all.iter().map(|d| d.name.clone()).collect();
    Ok(s.choose(title, &names)?.map(|i| all[i].clone()))
}

/// A setting changed: nothing is said unless it could not be kept.
fn kept(s: &mut Session, r: Result<(), crate::prefix::Error>) -> Outcome {
    match r {
        Ok(()) => Ok(()),
        Err(_) => say(s, UNAVAILABLE),
    }
}

/// Create Database (entry 41).
fn create(s: &mut Session) -> Outcome {
    let name = s.ask_needed("Database name", "")?;
    if !name_ok(&name) {
        return say(s, &format!("Illegal database name.  Special characters not allowed.{CANCELLED}"));
    }
    s.term.put(&format!("Creating '{name}' ... "))?;
    match s.server.librarian.create(&name) {
        Ok(true) => {
            s.server.log(Service::Librarian.name(), &format!("Database {name} created."));
            say(s, DONE)
        }
        Ok(false) => say(s, "already exists"),
        Err(e) => say(s, &e.to_string()),
    }
}

/// Destroy Database (entry 36), which leaves the database's entry in the
/// Clearinghouse.
fn destroy(s: &mut Session) -> Outcome {
    let Some(d) = which(s, "Database name")? else { return Ok(()) };
    if !s.confirm(&format!("Destroy {}.  Confirm", d.name))? {
        return Ok(());
    }
    s.term.put(&format!("Destroying '{}' ... ", d.name))?;
    let gone = s.server.librarian.destroy(&d.name).is_ok();
    say(s, if gone { DONE.to_string() } else { format!("Files in use.{CANCELLED}") }.as_str())
}

/// A database's settings and file, as Verbose feedback lists them
/// (entries 9, 11, 19, 31, 34 and 52).
fn describe(s: &Session, d: &Database) -> String {
    let level = if d.strong { "strong" } else { "simple" };
    // A blank line ends a database with no backup path.
    let backup = if d.backup_path.is_empty() { "don't backup\n" } else { d.backup_path.as_str() };
    let file = std::fs::metadata(s.server.librarian.file(&d.name)).map_or_else(
        |_| String::new(),
        |m| {
            let when = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_secs() as i64);
            format!("  .{FILE_TYPE:<25}{:>8}    {}\n", m.len(), super::format::pilot_date(when))
        },
    );
    format!("{file}  Readers:  {}\n  Writers:  {}\n  Authentication level:  {level}\n  Backup path:  {backup}\n", d.readers, d.writers)
}

/// List Databases (entry 28): those whose name matches, which `*` and `#`
/// may stand in.
fn list(s: &mut Session) -> Outcome {
    let pattern = s.ask_needed("Database name", "*")?;
    let verbose = s.confirm_default("Verbose feedback?", false)?;
    let mut text = String::new();
    for d in s.server.librarian.databases() {
        if !crate::xns::filing::attributes::matches(pattern.as_bytes(), d.name.as_bytes()) {
            continue;
        }
        text.push_str(&format!("{}\n", d.name));
        if verbose {
            text.push_str(&describe(s, &d));
        }
    }
    s.term.put(&text).map_err(Stop::from)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Readers,
    Writers,
}

/// Set Readers and Set Writers (entry 14): a name in full, `*` in the
/// server's own domain standing for anyone.
fn set_group(s: &mut Session, which_group: Group) -> Outcome {
    let Some(d) = which(s, "Which database?")? else { return Ok(()) };
    let (domain, organization) = s.server.domain();
    let anyone = Name::new("*", &domain, &organization);
    let (prompt, now) = match which_group {
        Group::Readers => ("Group allowed to read this data base", &d.readers),
        Group::Writers => ("Group allowed to write this data base", &d.writers),
    };
    let offered = if now == "*" { anyone.to_string() } else { now.clone() };
    let n = s.ask_name_default(prompt, Naming::Known, &offered)?;
    let group = if n.same(&anyone) { "*".to_string() } else { n.to_string() };
    let r = match which_group {
        Group::Readers => s.server.librarian.set_readers(&d.name, &group),
        Group::Writers => s.server.librarian.set_writers(&d.name, &group),
    };
    kept(s, r)
}

/// Set Authentication Level (entry 33).
fn set_authentication_level(s: &mut Session) -> Outcome {
    let Some(d) = which(s, "Which database?")? else { return Ok(()) };
    let levels = ["strong".to_string(), "simple".to_string()];
    let Some(i) = s.choose("Authentication level needed for opening session", &levels)? else { return Ok(()) };
    let r = s.server.librarian.set_strong(&d.name, i == 0);
    kept(s, r)
}

/// Set Backup Path (entry 39): a path without its last `/` is given one;
/// none stops the backups, and the versions are not asked for.
fn set_backup_path(s: &mut Session) -> Outcome {
    let Some(d) = which(s, "Which database?")? else { return Ok(()) };
    let path = s.ask_default("Path to back up files for this data base", &d.backup_path)?;
    let path = folder(path.trim());
    let versions = if path.is_empty() { d.versions } else { s.ask_number("Number of backup versions to keep", 1..=MAX_VERSIONS, Some(d.versions))? };
    let r = s.server.librarian.set_backup(&d.name, &path, versions);
    kept(s, r)
}

/// A folder's path with the `/` a file name can follow.
pub fn folder(path: &str) -> String {
    if path.is_empty() || path.ends_with(['/', ')', '>']) {
        path.to_string()
    } else {
        format!("{path}/")
    }
}

/// Backup Databases (entry 26): the round of backups that comes once a
/// day is made now, by the service itself.
fn backup(s: &mut Session) -> Outcome {
    s.server.librarian.ask_round(crate::store::now_unix());
    let server = s.server.clone();
    std::thread::spawn(move || round(&server, crate::store::now_unix()));
    Ok(())
}

/// Make a round of backups if one is due at `now`: every database with a
/// backup path that has changed since its last backup, each beginning,
/// end and failure logged.
pub fn round(server: &Server, now: i64) {
    let offset = crate::time::host_utc_offset();
    let lib = &server.librarian;
    if !lib.begin_round(now, offset) {
        return;
    }
    let mut ok = true;
    for d in lib.to_back_up() {
        ok &= back_up(server, &d).is_ok();
    }
    lib.round_ended(ok, now, offset);
}

/// What Backup Databases says when a database's backup was not stored.
pub fn backup_failed(d: &Database, why: &str) -> String {
    format!("Store of {}{}.{} failed:  {why}", d.backup_path, d.name, FILE_TYPE)
}

/// Store one database's backup as `<database>.LibDB` in its backup path,
/// keeping its number of versions, with the server's own credentials.
pub fn back_up(server: &Server, d: &Database) -> Result<(), String> {
    let log = |what: &str| server.log(Service::Librarian.name(), what);
    log(&format!("{}: backup started.", d.name));
    let began = crate::store::now_unix();
    let r = (|| {
        let data = server.librarian.snapshot(&d.name).map_err(|e| e.to_string())?;
        let mut place = super::remote::resolve_for(server, None, d.backup_path.trim_end_matches('/')).map_err(|e| e.to_string())?;
        let r = place.store_version(&backup_file(&d.name), &data, server.file_time(), None, d.versions as usize);
        place.finish();
        r?;
        server.librarian.backed_up(&d.name, began).map_err(|e| e.to_string())
    })();
    match &r {
        Ok(()) => log(&format!("{}: backup completed.", d.name)),
        Err(why) => server.log_failure(Service::Librarian.name(), &backup_failed(d, why)),
    }
    r
}

fn backup_file(name: &str) -> String {
    format!("{name}.{FILE_TYPE}")
}

/// Recover Database (entry 42 and LibBackupImpl entries 18 and 27): the
/// newest backup in a path takes the place of a database there is; if it
/// can't be had, the database stays as it was.
fn recover(s: &mut Session) -> Outcome {
    let Some(d) = which(s, "Which database?")? else { return Ok(()) };
    let path = folder(s.ask_default("Recovery path", &d.backup_path)?.trim());
    if !s.confirm("Recover will delete existing data base.  Confirm")? {
        return Ok(());
    }
    s.server.log(Service::Librarian.name(), &format!("{}: recovery started.", d.name));
    let got = super::remote::resolve(s, path.trim_end_matches('/')).map_err(|e| e.to_string()).and_then(|mut place| {
        let r = match place.highest(&backup_file(&d.name)) {
            Some(e) => place.read(&e).map_err(String::from),
            None => Err("Not found.".to_string()),
        };
        place.finish();
        r
    });
    match got.and_then(|data| s.server.librarian.recover(&d.name, &data).map_err(|e| e.to_string())) {
        Ok(()) => s.server.log(Service::Librarian.name(), &format!("{}: recovery completed.", d.name)),
        Err(why) => s.server.log_failure(Service::Librarian.name(), &format!("Retrieve of {path}{} failed:  {why}", backup_file(&d.name))),
    }
    Ok(())
}

/// A database's Clearinghouse name: as typed, in the server's domain and
/// organization unless they are given.
pub fn ch_name(server: &Server, database: &str) -> Name {
    let (d, o) = server.domain();
    Name::parse(database, &Name::new("", &d, &o))
}

/// Register Database (entry 44).
fn register_database(s: &mut Session) -> Outcome {
    let typed = s.ask_needed("Database name", "")?;
    s.term.put(&format!("Registering '{typed}' ... "))?;
    let n = ch_name(&s.server, &typed);
    let Some(d) = s.server.librarian.database(&n.object) else { return say(s, "No such database.") };
    match Keeper::Librarian.register(&s.server, &n) {
        Ok(()) => {
            let _ = s.server.librarian.set_registered(&d.name, true);
            say(s, DONE)
        }
        Err(e) => s.indented(refusal(&e)).map_err(Stop::from),
    }
}

/// Unregister Database (entry 20): whether or not the database is still
/// there, as Destroy Database leaves its entry.
fn unregister_database(s: &mut Session) -> Outcome {
    let typed = s.ask_needed("Database name", "")?;
    s.term.put(&format!("Unregistering '{typed}' ... "))?;
    let n = ch_name(&s.server, &typed);
    match unregister(&s.server, &n) {
        Ok(()) => say(s, DONE),
        Err(e) => s.indented(refusal(&e)).map_err(Stop::from),
    }
}

/// Take a database's entry out of the Clearinghouse.
pub fn unregister(server: &Server, n: &Name) -> crate::chs::Result<()> {
    Keeper::Librarian.unregister(server, n)?;
    let _ = server.librarian.set_registered(&n.object, false);
    Ok(())
}

fn toggle_tracing(s: &mut Session) -> Outcome {
    let on = s.server.librarian.toggle_tracing();
    s.indented(if on { "Tracing now on." } else { "No more tracing." }).map_err(Stop::from)
}

/// What the Executive says of the Librarian's error (the catch phrase of
/// entry 30).
pub fn problem(e: u16) -> &'static str {
    match e {
        error::NOT_LOCKED => "Not checked out.",
        error::NO_SUCH_LIBJECT => "Not found.",
        _ => "Unknown librarian error.",
    }
}

/// Checkin Libject (entry 30): for whoever has it checked out.
fn checkin(s: &mut Session) -> Outcome {
    let Some(d) = which(s, "Which database?")? else { return Ok(()) };
    let name = s.ask_needed("Libject name", "")?;
    s.term.put(&format!("Checking in {name} ... "))?;
    match release(&s.server.librarian, &d.name, &name, s.server.file_time()) {
        Ok(()) => say(s, DONE),
        Err(e) => say(s, &format!("{}{CANCELLED}", problem(e))),
    }
}

#[cfg(test)]
mod tests;
