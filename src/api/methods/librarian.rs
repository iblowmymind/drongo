//! The Librarian Service's methods: its databases and their settings,
//! their libjects, registering them in the Clearinghouse, checking a
//! libject in and backing up.  Each change is the Executive's LS command
//! of the same purpose, refusing where it refuses.

use super::{bad, ch, refused, Call, Fault};
use crate::catalog::Service;
use crate::exec::librarian as exec;
use crate::librarian::{name_ok, Database, Shown, MAX_VERSIONS};
use crate::server::Run;
use serde_json::{json, Value};

fn database_json(c: &Call, d: &Database) -> Value {
    let file = std::fs::metadata(c.server.librarian.file(&d.name)).ok();
    let modified = file.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|t| t.as_secs());
    json!({
        "name": d.name, "readers": d.readers, "writers": d.writers,
        "authentication": if d.strong { "strong" } else { "simple" },
        "backupPath": d.backup_path, "versions": d.versions, "registered": d.registered,
        "bytes": file.map(|m| m.len()), "modified": modified,
        "checkedOut": c.server.librarian.checked_out(&d.name).unwrap_or(0),
    })
}

/// librarian.databases: List Databases with Verbose feedback.
pub fn librarian_databases(c: &Call) -> Result<Value, Fault> {
    Ok(Value::Array(c.server.librarian.databases().iter().map(|d| database_json(c, d)).collect()))
}

/// The database a parameter names (its object part, when it is given as
/// a Clearinghouse name).
fn database(c: &Call, key: &str) -> Result<Database, Fault> {
    let typed = c.text(key)?.trim();
    if typed.is_empty() {
        return Err(bad(format!("\"{key}\" is empty")));
    }
    let n = exec::ch_name_at(c.server, typed);
    c.server.librarian.database(&n.object).ok_or_else(|| refused("No such database."))
}

/// librarian.database.create: Create Database {name}.
pub fn librarian_database_create(c: &Call) -> Result<Value, Fault> {
    let name = c.text("name")?;
    if name.is_empty() {
        return Err(bad("\"name\" is empty"));
    }
    if !name_ok(name) {
        return Err(bad("Illegal database name.  Special characters not allowed."));
    }
    match c.server.librarian.create(name) {
        Ok(true) => {
            c.server.log("Librarian Service", &format!("Database {name} created."));
            Ok(Value::String(name.to_string()))
        }
        Ok(false) => Err(refused(format!("{name} already exists."))),
        Err(e) => Err(refused(e.to_string())),
    }
}

/// librarian.database.destroy: Destroy Database {name}, which the
/// Executive offers only while the service is stopped.
pub fn librarian_database_destroy(c: &Call) -> Result<Value, Fault> {
    if c.server.state(Service::Librarian) == Some(Run::Started) {
        return Err(refused("Stop the Librarian Service first."));
    }
    let d = database(c, "name")?;
    c.server.librarian.destroy(&d.name).map_err(|_| refused("Files in use."))?;
    Ok(Value::Null)
}

/// A group as Set Readers and Set Writers take it: `*` (or nothing) for
/// anyone, else a name in the server's domain and organization unless
/// it gives its own.
fn group(c: &Call, typed: &str) -> String {
    let typed = typed.trim();
    if typed.is_empty() || typed == "*" {
        "*".to_string()
    } else {
        exec::ch_name_at(c.server, typed).to_string()
    }
}

/// librarian.database.set: Set Readers, Set Writers, Set Authentication
/// Level and Set Backup Path {name, readers?, writers?, authentication?
/// (strong, simple), backupPath?, versions? (1-99)}.
pub fn librarian_database_set(c: &Call) -> Result<Value, Fault> {
    let d = database(c, "name")?;
    let strong = match c.params.get("authentication") {
        None | Some(Value::Null) => None,
        Some(_) => match c.text("authentication")?.trim().to_ascii_lowercase().as_str() {
            "strong" => Some(true),
            "simple" => Some(false),
            _ => return Err(bad("\"authentication\" is strong or simple")),
        },
    };
    let path = match c.params.get("backupPath") {
        None | Some(Value::Null) => None,
        Some(_) => Some(c.text("backupPath")?.trim().to_string()),
    };
    let versions = match c.number("versions")? {
        None => d.versions,
        Some(n) => u32::try_from(n).ok().filter(|n| (1..=MAX_VERSIONS).contains(n)).ok_or_else(|| bad(format!("Enter a number between 1 and {MAX_VERSIONS}")))?,
    };
    let lib = &c.server.librarian;
    let unavailable = |_| refused("Database is unavailable.");
    if let Some(r) = c.params.get("readers").filter(|v| !v.is_null()) {
        lib.set_readers(&d.name, &group(c, r.as_str().ok_or_else(|| bad("\"readers\" must be a string"))?)).map_err(unavailable)?;
    }
    if let Some(w) = c.params.get("writers").filter(|v| !v.is_null()) {
        lib.set_writers(&d.name, &group(c, w.as_str().ok_or_else(|| bad("\"writers\" must be a string"))?)).map_err(unavailable)?;
    }
    if let Some(strong) = strong {
        lib.set_strong(&d.name, strong).map_err(unavailable)?;
    }
    if path.is_some() || versions != d.versions {
        lib.set_backup(&d.name, path.as_deref().unwrap_or(&d.backup_path), versions).map_err(unavailable)?;
    }
    let now = lib.database(&d.name).ok_or_else(|| refused("No such database."))?;
    Ok(database_json(c, &now))
}

/// librarian.database.register: Register Database {name}.
pub fn librarian_database_register(c: &Call) -> Result<Value, Fault> {
    let d = database(c, "name")?;
    let n = exec::ch_name_at(c.server, c.text("name")?.trim());
    exec::register(c.server, &n).map_err(|e| ch(&e))?;
    c.server.librarian.set_registered(&d.name, true).map_err(|e| refused(e.to_string()))?;
    Ok(Value::String(n.to_string()))
}

/// librarian.database.unregister: Unregister Database {name}.
pub fn librarian_database_unregister(c: &Call) -> Result<Value, Fault> {
    let d = database(c, "name")?;
    let n = exec::ch_name_at(c.server, c.text("name")?.trim());
    exec::unregister(c.server, &d, &n);
    Ok(Value::Null)
}

/// librarian.libjects: a database's libjects by name, with who has each
/// checked out {database, match?, checkedOut?, offset?, limit?} ->
/// {libjects, total}.
pub fn librarian_libjects(c: &Call) -> Result<Value, Fault> {
    let d = database(c, "database")?;
    let (offset, limit) = super::lists::page(c)?;
    let shown = Shown { matching: c.text_or("match", "")?.trim(), checked_out: c.flag("checkedOut")?.unwrap_or(false), offset, limit };
    let (got, total) = c.server.librarian.listed(&d.name, &shown).map_err(|_| refused("Database is unavailable."))?;
    let list: Vec<Value> = got.into_iter().map(|l| json!({"name": l.libject.name, "checkedOutBy": l.libject.checked_out_by, "changed": l.changed})).collect();
    Ok(json!({"libjects": list, "total": total}))
}

/// librarian.libject.checkin: Checkin Libject {database, name}: let go of
/// a checkout without new contents.
pub fn librarian_libject_checkin(c: &Call) -> Result<Value, Fault> {
    let d = database(c, "database")?;
    let name = c.text("name")?;
    if name.is_empty() {
        return Err(bad("\"name\" is empty"));
    }
    match c.server.librarian.libject(&d.name, name) {
        Ok(Some(l)) if l.checked_out_by.is_none() => Err(refused("Not checked out.")),
        Ok(Some(l)) => {
            c.server.librarian.check_in(&d.name, &l.name).map_err(|_| refused("Unknown librarian error."))?;
            Ok(Value::Null)
        }
        Ok(None) => Err(refused("Not found.")),
        Err(_) => Err(refused("Database is unavailable.")),
    }
}

/// librarian.backup: Backup Databases: each database with a backup path,
/// now, with the server's own credentials.  Each answer says how its
/// backup went, a failure as the Executive words it.
pub fn librarian_backup(c: &Call) -> Result<Value, Fault> {
    let mut out = Vec::new();
    for d in c.server.librarian.databases() {
        if d.backup_path.is_empty() {
            continue;
        }
        let r = exec::back_up(c.server, &d);
        c.server.librarian.backed_up(&d.name, r.is_ok(), crate::store::now_unix());
        out.push(match r {
            Ok(()) => json!({"database": d.name, "ok": true}),
            Err(why) => json!({"database": d.name, "ok": false, "error": exec::backup_failed(&d, &why)}),
        });
    }
    Ok(Value::Array(out))
}
