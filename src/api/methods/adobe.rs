//! The Adobe Service: its AR systems, their parameters, registration and
//! update lists.  Changes refuse where the Adobe context's commands are
//! not offered: all but Destroy AR System only while the service is
//! started, that one only while it is not.

use super::{bad, refused, Call, Fault};
use crate::adobe::{show_clock, show_runs, Kind, System, MAX_SUBMIT};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::server::Run;
use serde_json::{json, Value};

fn is_started(c: &Call) -> bool {
    c.server.state(Service::Adobe) == Some(Run::Started)
}

fn started(c: &Call) -> Result<(), Fault> {
    if is_started(c) {
        Ok(())
    } else {
        Err(refused("Adobe Service is not started."))
    }
}

fn kind_code(k: &Kind) -> &'static str {
    match k {
        Kind::ArId => "arId",
        Kind::DateTime => "dateTime",
        Kind::Numeric => "numeric",
        Kind::Bounded(_) => "bounded",
        Kind::Enumerated { .. } => "enumerated",
        Kind::Unbounded => "unbounded",
    }
}

fn system_json(c: &Call, x: &System) -> Value {
    let store = &c.server.adobe;
    let updates = store.update_list(&x.name);
    let activity = store.activity(&x.name);
    let fields: Vec<Value> = x
        .fields
        .iter()
        .map(|f| {
            let max = match f.kind {
                Kind::Bounded(n) => Some(n),
                Kind::ArId | Kind::DateTime | Kind::Numeric | Kind::Enumerated { .. } | Kind::Unbounded => None,
            };
            json!({"name": f.name, "type": kind_code(&f.kind), "maxLength": max, "choices": f.kind.items().map(|i| i.name.as_str()).collect::<Vec<_>>()})
        })
        .collect();
    json!({
        "name": x.name, "host": x.host, "directory": x.directory, "version": x.version,
        "nextSubmit": x.next_submit, "lastAr": x.last_ar,
        "start": x.start.map(show_clock), "stop": x.stop.map(show_clock),
        "registered": x.registered, "fields": fields,
        "updates": show_runs(&updates), "updateCount": updates.len(),
        "activity": {"readers": activity.readers, "status": activity.status()},
    })
}

/// adobe.systems: the clients in a call now, and every AR system.
pub fn adobe_systems(c: &Call) -> Result<Value, Fault> {
    let systems: Vec<Value> = c.server.adobe.systems().iter().map(|x| system_json(c, x)).collect();
    Ok(json!({"clients": c.server.adobe.client_count(), "systems": systems}))
}

fn system(c: &Call) -> Result<System, Fault> {
    let name = c.text("name")?;
    c.server.adobe.system(name).ok_or_else(|| refused(format!("No AR system {name}.")))
}

fn failed(e: &crate::prefix::Error) -> Fault {
    refused(e.to_string())
}

/// adobe.system.set: Change Location of ARs {host, directory}, Put Submit
/// Number {nextSubmit} and Set Start or Stop Time {start, stop: hh:mm:ss}.
pub fn adobe_system_set(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    let x = system(c)?;
    let store = &c.server.adobe;
    let host = c.text_or("host", "")?.trim().to_string();
    let directory = c.text_or("directory", "")?.trim().to_string();
    let next = c.number("nextSubmit")?;
    let clock = |k: &str| -> Result<Option<u32>, Fault> {
        match c.params.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_str().and_then(crate::xtime::parse_clock).map(Some).ok_or_else(|| bad("Invalid Time Entered!")),
        }
    };
    let (start, stop) = (clock("start")?, clock("stop")?);
    if host.is_empty() != directory.is_empty() {
        return Err(bad(if host.is_empty() { "no host entered." } else { "no directory entered." }));
    }
    if let Some(n) = next {
        if !(1..=u64::from(MAX_SUBMIT)).contains(&n) {
            return Err(bad("invalid number entered."));
        }
    }
    if !host.is_empty() && (host != x.host || directory != x.directory) {
        store.set_location(&x.name, &host, &directory).map_err(|e| failed(&e))?;
    }
    if let Some(n) = next.and_then(|n| u32::try_from(n).ok()) {
        store.set_next_submit(&x.name, n).map_err(|e| failed(&e))?;
    }
    if let Some(t) = start {
        store.set_time(&x.name, true, Some(t)).map_err(|e| failed(&e))?;
    }
    if let Some(t) = stop {
        store.set_time(&x.name, false, Some(t)).map_err(|e| failed(&e))?;
    }
    let x = store.system(&x.name).unwrap_or(x);
    Ok(system_json(c, &x))
}

/// The system's fully qualified name, as Register and UnRegister System
/// take it.
fn full_name(c: &Call) -> Result<Name, Fault> {
    let typed = c.text("name")?.trim();
    if typed.split(':').filter(|p| !p.trim().is_empty()).count() != 3 {
        return Err(bad("Name not entered in proper format"));
    }
    Ok(Name::parse(typed, &Name::default()))
}

pub fn adobe_system_register(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    let n = full_name(c)?;
    let x = c.server.adobe.system(&n.to_string()).ok_or_else(|| refused("this system does not exist"))?;
    crate::exec::adobe::register(c.server, &n).map_err(|_| refused("RegisterDatabase not successful."))?;
    c.server.adobe.set_registered(&x.name, true).map_err(|e| failed(&e))?;
    Ok(Value::Null)
}

pub fn adobe_system_unregister(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    let n = full_name(c)?;
    let gone = c.server.chs.delete_object(&n).is_ok();
    let me = Name::parse(&c.server.name(), &Name::default());
    let _ = c.server.chs.delete_member(&me, property::ADOBE_SERVICE, &n);
    if let Some(x) = c.server.adobe.system(&n.to_string()) {
        c.server.adobe.set_registered(&x.name, false).map_err(|e| failed(&e))?;
    }
    if !gone {
        return Err(refused("Unsuccessful in unregistering database."));
    }
    Ok(Value::Null)
}

/// adobe.system.update: Update All ARs, or with {first, last} Update
/// Specified ARs.
pub fn adobe_system_update(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    let x = system(c)?;
    let store = &c.server.adobe;
    match (c.number("first")?, c.number("last")?) {
        (None, None) => {
            if x.last_ar > 0 {
                store.queue(&x.name, 1..=x.last_ar).map_err(|e| failed(&e))?;
            }
        }
        (Some(a), Some(b)) => {
            let (Ok(a), Ok(b)) = (u32::try_from(a), u32::try_from(b)) else { return Err(bad("number entered is incorrect")) };
            if a < 1 || a > b || b - a >= 1_000_000 {
                return Err(bad("number entered is incorrect"));
            }
            store.queue(&x.name, a..=b).map_err(|e| failed(&e))?;
        }
        _ => return Err(bad("give both \"first\" and \"last\", or neither")),
    }
    Ok(json!({"updates": show_runs(&store.update_list(&x.name))}))
}

/// adobe.system.description: the system description as a description
/// file, as Backup Systems stores it.
pub fn adobe_system_description(c: &Call) -> Result<Value, Fault> {
    let x = system(c)?;
    Ok(json!({"text": crate::adobe::render_description(&x.description())}))
}

/// adobe.system.destroy: Destroy AR System, without a backup.
pub fn adobe_system_destroy(c: &Call) -> Result<Value, Fault> {
    if is_started(c) {
        return Err(refused("Stop the Adobe Service first."));
    }
    let x = system(c)?;
    c.server.adobe.destroy(&x.name).map_err(|e| failed(&e))?;
    c.server.log("Adobe Service", &format!("System {} destroyed.", x.name));
    Ok(Value::Null)
}
