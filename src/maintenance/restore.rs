//! Putting databases back from their last good copies.
//!
//! A server keeps its databases open and much of them in memory, so a
//! restore is asked for while it runs ([`request`]) and carried out when it
//! next starts, before anything opens them ([`restore`]).  [`mend`] does both
//! for the damaged databases that keep a server from starting.  What is
//! replaced is kept as a backup of its own.
//!
//! Rule: every step can be done again.  The request goes last, so a restore
//! cut short by a crash is finished at the next start, and a database is
//! moved aside only if it was not before.

use super::sets::{self, Database, Kind};
use crate::prefix::{check, copy, release, Error, Prefix, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const REQUEST: &str = "restore.json";
/// What a database's file ends in until it takes its place.
const COMING: &str = ".restoring";
/// Numbers skipped in a table that never gives one out twice, when what it
/// gave out since the backup can't be read.
const UNKNOWN: i64 = 100_000;

/// A database to put back, and the backup its copy is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub database: Database,
    pub backup: String,
}

/// Who wants a restore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    Person,
    /// The server, which could not start.
    Server,
}

/// The restore a server is to carry out when it starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub items: Vec<Item>,
    by: By,
    /// The backup that what they replace becomes.
    aside: String,
    asked: i64,
}

/// How a restore went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Restored {
    Done(Request),
    /// Nothing was changed: why.
    Refused(String),
}

impl Restored {
    /// Say in the server log how it went.
    pub fn tell(&self, prefix: &Prefix) {
        match self {
            Restored::Done(Request { by: By::Person, .. }) => prefix.log(super::SOURCE, &self.message()),
            Restored::Done(Request { by: By::Server, .. }) | Restored::Refused(_) => prefix.log_failure(super::SOURCE, &self.message()),
        }
    }

    fn message(&self) -> String {
        match self {
            Restored::Done(r) => {
                let items: Vec<String> = r.items.iter().map(|i| format!("{} as of {}", i.database.title, i.backup)).collect();
                let why = match r.by {
                    By::Person => "Databases put back",
                    By::Server => "Damaged databases put back",
                };
                format!("{why}: {}.  What they replaced is kept in backup/{}.", items.join(", "), r.aside)
            }
            Restored::Refused(why) => format!("The databases were not put back: {why}"),
        }
    }
}

fn file(root: &Path) -> Result<PathBuf> {
    Ok(sets::folder(root)?.join(REQUEST))
}

/// Ask for the last good copy of the database `path` to be put back when the
/// server next starts, along with those asked for before.  Err says why it
/// can't be.
pub fn request(root: &Path, path: &str, now: i64) -> std::result::Result<Request, String> {
    let all = sets::list(root);
    let set = sets::last_good(&all, path, i64::MAX).ok_or("There is no good copy of that database.")?;
    let database = set.databases.iter().find(|d| d.path == path).cloned().ok_or("There is no good copy of that database.")?;
    check(&set.dir(root).join(path)).map_err(|e| e.to_string())?;
    let mut items: Vec<Item> = requested(root).map(|r| r.items).unwrap_or_default().into_iter().filter(|i| i.database.path != path).collect();
    items.push(Item { database, backup: set.id.clone() });
    ask(root, items, By::Person, now).map_err(|e| e.to_string())
}

fn ask(root: &Path, items: Vec<Item>, by: By, now: i64) -> Result<Request> {
    let (asked, aside) = sets::new_id(root, now);
    let r = Request { items, by, aside, asked };
    let items: Vec<Value> = r.items.iter().map(|i| json!({"title": i.database.title, "path": i.database.path, "backup": i.backup})).collect();
    crate::fs::write_atomic(&file(root)?, json!({"databases": items, "mend": by == By::Server, "aside": r.aside, "asked": r.asked}).to_string().as_bytes())?;
    Ok(r)
}

/// The restore that waits for the server to start, if one does.
pub fn requested(root: &Path) -> Option<Request> {
    parse_request(&std::fs::read(root.join(sets::FOLDER).join(REQUEST)).ok()?)
}

/// A request as [`ask`] writes it; none if it is anything else.  The names in
/// it stay inside the prefix.
pub fn parse_request(text: &[u8]) -> Option<Request> {
    let v: Value = serde_json::from_slice(text).ok()?;
    let folder = |v: &Value| v.as_str().filter(|a| sets::inside(a) && !a.contains(['/', ':'])).map(str::to_string);
    let item = |d: &Value| {
        let database = Database { title: d["title"].as_str()?.to_string(), path: d["path"].as_str().filter(|p| sets::inside(p))?.to_string() };
        Some(Item { database, backup: folder(&d["backup"])? })
    };
    let items = v["databases"].as_array()?.iter().map(item).collect::<Option<Vec<Item>>>()?;
    let by = if v["mend"].as_bool()? { By::Server } else { By::Person };
    Some(Request { items, by, aside: folder(&v["aside"])?, asked: v["asked"].as_i64()? })
}

fn forget(root: &Path) -> Result<()> {
    match std::fs::remove_file(file(root)?) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
        Ok(()) | Err(_) => Ok(()),
    }
}

/// Whether a restore was asked for, even one that can't be read.
pub fn waits(root: &Path) -> bool {
    root.join(sets::FOLDER).join(REQUEST).exists()
}

/// Put the last good copies of the damaged databases back, when `why` keeps
/// a server from starting.  Nothing may have the databases open.  Err, with
/// nothing changed, if none is damaged or one has no good copy.
pub fn mend(root: &Path, why: Error, now: i64) -> Result<Restored> {
    let all = sets::list(root);
    let mut known: Vec<&Database> = Vec::new();
    for d in all.iter().filter(|s| s.kind == Kind::Maintenance).flat_map(|s| s.databases.iter().chain(&s.damaged)) {
        if root.join(&d.path).exists() && known.iter().all(|k| k.path != d.path) {
            known.push(d);
        }
    }
    let mut items = Vec::new();
    for d in known {
        // A server that runs has the others open, and this is no time.
        release(&root.join(&d.path))?;
        if let Err(e @ Error::Damaged(_)) = check(&root.join(&d.path)) {
            let set = sets::last_good(&all, &d.path, i64::MAX).ok_or_else(|| Error::Damaged(format!("{}: {e}; there is no good copy of it", d.title)))?;
            items.push(Item { database: d.clone(), backup: set.id.clone() });
        }
    }
    if items.is_empty() {
        return Err(why);
    }
    ask(root, items, By::Server, now)?;
    match restore(root)? {
        Restored::Refused(e) => Err(Error::Damaged(format!("{why}; its last good copy could not be put back: {e}"))),
        done @ Restored::Done(_) => Ok(done),
    }
}

/// Carry out the restore asked for.  Nothing may have the databases open.
/// Every copy is made and checked before the first is put in place; Err
/// means some may be in place and others not, which starting again mends.
pub fn restore(root: &Path) -> Result<Restored> {
    let Some(r) = requested(root) else {
        forget(root)?;
        return Ok(Restored::Refused("the request can't be read".into()));
    };
    let folder = root.join(sets::FOLDER);
    let aside = folder.join(&r.aside);
    let ready = r.items.iter().try_for_each(|Item { database: d, backup }| {
        prepare(&folder.join(backup).join(&d.path), &root.join(&d.path), &aside.join(&d.path), r.asked).map_err(|e| format!("{}: {e}", d.title))
    });
    if let Err(e) = ready {
        for i in &r.items {
            let _ = std::fs::remove_file(with(&root.join(&i.database.path), COMING));
        }
        forget(root)?;
        return Ok(Restored::Refused(e));
    }
    let replaced: Vec<Database> = r.items.iter().map(|i| &i.database).filter(|d| root.join(&d.path).exists() || aside.join(&d.path).exists()).cloned().collect();
    let (was, damaged) = match r.by {
        By::Person => (replaced, Vec::new()),
        By::Server => (Vec::new(), replaced),
    };
    sets::set_aside(root, &r.aside, r.asked, was, damaged)?;
    for i in &r.items {
        put(&root.join(&i.database.path), &aside.join(&i.database.path))?;
    }
    forget(root)?;
    Ok(Restored::Done(r))
}

fn with(path: &Path, ext: &str) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(ext);
    PathBuf::from(p)
}

/// Make the copy that will take the place of the database `at`.
fn prepare(from: &Path, at: &Path, aside: &Path, asked: i64) -> Result<()> {
    let coming = with(at, COMING);
    if let Some(d) = at.parent() {
        std::fs::create_dir_all(d)?;
    }
    if at.exists() {
        release(at)?;
    }
    copy(from, &coming)?;
    check(&coming)?;
    let was = if aside.exists() { aside } else { at };
    {
        let c = Connection::open(&coming)?;
        c.create_collation(c"XEROX", crate::xns::xchar::compare)?;
        go_on_counting(&c, was)?;
        // For whoever must know its content went back in time (`Db::restored`).
        c.execute("INSERT OR REPLACE INTO meta (key, value) VALUES ('restored', ?1)", [asked.to_string()])?;
    }
    let f = std::fs::OpenOptions::new().write(true).open(&coming)?;
    if let Ok(m) = std::fs::metadata(was) {
        f.set_permissions(m.permissions())?;
    }
    f.sync_all()?;
    Ok(())
}

/// Have the tables that never give a number out twice (message IDs, print
/// jobs, whose files bear them) go on after the last given out by `was`.
fn go_on_counting(c: &Connection, was: &Path) -> rusqlite::Result<()> {
    let sequences = |c: &Connection| -> rusqlite::Result<Vec<(String, i64)>> {
        let has = c.query_row("SELECT 1 FROM sqlite_master WHERE name = 'sqlite_sequence'", [], |_| Ok(())).optional()?.is_some();
        if !has {
            return Ok(Vec::new());
        }
        c.prepare("SELECT name, seq FROM sqlite_sequence")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    };
    let given = Connection::open_with_flags(was, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).and_then(|c| sequences(&c));
    for (table, seq) in sequences(c)? {
        let last = match &given {
            Ok(v) => v.iter().find(|(t, _)| *t == table).map_or(seq, |(_, n)| *n),
            Err(_) => seq + UNKNOWN,
        };
        c.execute("UPDATE sqlite_sequence SET seq = max(seq, ?2) WHERE name = ?1", params![table, last])?;
    }
    Ok(())
}

/// Move the database `at` to `aside`, and its replacement to `at`.
fn put(at: &Path, aside: &Path) -> Result<()> {
    if let Some(d) = aside.parent() {
        std::fs::create_dir_all(d)?;
    }
    for ext in ["-wal", "-shm", ""] {
        let (from, to) = (with(at, ext), with(aside, ext));
        // Moved before a crash: what is here now came after it.
        let r = if to.exists() { std::fs::remove_file(&from) } else { std::fs::rename(&from, &to) };
        match r {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(Error::Io(e)),
            Ok(()) | Err(_) => {}
        }
    }
    std::fs::rename(with(at, COMING), at)?;
    Ok(())
}
