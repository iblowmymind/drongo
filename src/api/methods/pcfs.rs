//! The PC File Service: its name and session limit, the net shares and
//! who uses them, the sessions, open files and statistics.  A net share's
//! password is never given back, only whether it has one.

use super::{bad, refused, Call, Fault};
use crate::catalog::Service;
use crate::pcfs::service::Statistics;
use crate::pcfs::{names, share_name, Added, NetShare, Rights, MAX_PASSWORD, MOST_SESSIONS};
use crate::server::Run;
use crate::xns::filing::local::As;
use serde_json::{json, Value};

const fn rights_word(r: Rights) -> &'static str {
    match r {
        Rights::Read => "read",
        Rights::Write => "write",
        Rights::ReadWrite => "readWrite",
        Rights::WriteCreate => "writeCreate",
        Rights::ReadWriteCreate => "readWriteCreate",
    }
}

fn failed(e: impl std::fmt::Display) -> Fault {
    refused(format!("Failed: {e}"))
}

fn statistics_json(s: &Statistics) -> Value {
    let operations: Vec<Value> = s.operations.lines().into_iter().map(|(n, what)| json!({"name": what, "value": n})).collect();
    json!({"since": s.since, "sessions": s.sessions, "shortest": s.shortest, "longest": s.longest, "average": s.average(), "operations": operations})
}

/// pcfs.status: everything the PCFS context lists.
pub fn pcfs_status(c: &Call) -> Result<Value, Fault> {
    let p = &c.server.pcfs;
    let running = p.running();
    let shares: Vec<Value> = p
        .shares
        .list()
        .map_err(failed)?
        .iter()
        .map(|s| json!({"name": s.name, "volume": s.volume, "pathname": s.pathname, "rights": rights_word(s.rights), "password": !s.password.is_empty(), "users": p.users(&s.name)}))
        .collect();
    let sessions: Vec<Value> = running.iter().flat_map(|r| r.sessions()).map(|a| json!({"name": a.name, "start": a.start, "last": a.last})).collect();
    let files: Vec<Value> = running.iter().flat_map(|r| r.open_files()).map(|f| json!({"name": f.name, "volume": f.volume, "pathname": f.pathname, "locks": f.locks, "users": f.users})).collect();
    let statistics = running.as_ref().map(|r| statistics_json(&r.statistics(None)));
    Ok(json!({"name": p.name(), "sessionLimit": p.most_sessions(), "running": running.is_some(), "shares": shares, "sessions": sessions, "openFiles": files, "statistics": statistics}))
}

/// pcfs.set: the name PCs call the service by and how many may use it at
/// once.  A service that is started starts again under them, so the PCs
/// that use it are disconnected.
pub fn pcfs_set(c: &Call) -> Result<Value, Fault> {
    let name = match c.params.get("name") {
        None => None,
        Some(n) => Some(n.as_str().map(str::trim).filter(|n| names::is_service_name(n)).ok_or_else(|| bad("\"name\" is 1 to 15 letters, digits and !#$%&'()-@^_`{}~"))?),
    };
    let most = match c.params.get("sessionLimit") {
        None => None,
        Some(n) => Some(n.as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| (1..=MOST_SESSIONS).contains(n)).ok_or_else(|| bad(format!("\"sessionLimit\" is 1 to {MOST_SESSIONS}")))?),
    };
    let p = &c.server.pcfs;
    let same = name.is_none_or(|n| p.name().is_some_and(|was| was.eq_ignore_ascii_case(n))) && most.is_none_or(|n| p.most_sessions() == Some(n));
    if let Some(n) = name {
        p.set_name(n).map_err(failed)?;
    }
    if let Some(n) = most {
        p.set_most_sessions(n).map_err(failed)?;
    }
    if c.server.state(Service::PcFile) == Some(Run::Started) && !(same && p.running().is_some()) {
        c.server.restart_pcfs().map_err(|why| refused(why.text()))?;
    }
    pcfs_status(c)
}

fn text<'a>(c: &'a Call, key: &str) -> Result<&'a str, Fault> {
    c.text(key).map(str::trim)
}

fn password(c: &Call) -> Result<Option<String>, Fault> {
    let Some(p) = c.params.get("password") else { return Ok(None) };
    p.as_str().filter(|p| p.len() <= MAX_PASSWORD).map(|p| Some(p.to_string())).ok_or_else(|| bad(format!("\"password\" is at most {MAX_PASSWORD} characters")))
}

fn rights(c: &Call) -> Result<Option<Rights>, Fault> {
    let Some(r) = c.params.get("rights") else { return Ok(None) };
    let word = r.as_str().unwrap_or_default();
    Rights::ALL.into_iter().find(|r| rights_word(*r) == word).map(Some).ok_or_else(|| bad("\"rights\" is read, write, readWrite, writeCreate or readWriteCreate"))
}

/// pcfs.share.add: Add Net Share.
pub fn pcfs_share_add(c: &Call) -> Result<Value, Fault> {
    let (volume, pathname) = (c.server.qualify(text(c, "volume")?), text(c, "pathname")?);
    let typed = c.params.get("name").and_then(Value::as_str).map(str::trim).unwrap_or_default();
    let name = if typed.is_empty() { share_name(pathname) } else { typed.replace('/', "\\").to_ascii_uppercase() };
    if !names::is_share_name(&name) {
        return Err(if typed.is_empty() { refused("PCs cannot use this directory's pathname as a name. Give it a short name.") } else { bad("Invalid network name") });
    }
    let (files, v) = crate::pcfs::files(c.server, As::Server, &volume).ok_or_else(|| refused("The volume is not online."))?;
    let dir = files.named(v, pathname).ok().filter(|n| files.tree().is_dir(n)).ok_or_else(|| refused("The directory does not exist."))?;
    let share = NetShare { name, volume, pathname: files.pathname(&dir), password: password(c)?.unwrap_or_default(), rights: rights(c)?.unwrap_or(Rights::Read) };
    match c.server.pcfs.shares.add(&share).map_err(failed)? {
        Added::Yes => Ok(json!({"name": share.name})),
        Added::Exists => Err(refused("The network name is already in use.")),
        Added::Full => Err(refused("There are too many net shares.")),
    }
}

/// pcfs.share.change: Change Net Share, for PCs that connect from now on.
pub fn pcfs_share_change(c: &Call) -> Result<Value, Fault> {
    let shares = &c.server.pcfs.shares;
    let missing = || refused("Network name not in net share list");
    let was = shares.named(text(c, "name")?).ok_or_else(missing)?;
    let changed = shares.change(&was.name, &password(c)?.unwrap_or(was.password), rights(c)?.unwrap_or(was.rights)).map_err(failed)?;
    if changed { Ok(Value::Null) } else { Err(missing()) }
}

/// pcfs.share.remove: Remove Net Share; the PCs that use it lose it.
pub fn pcfs_share_remove(c: &Call) -> Result<Value, Fault> {
    if c.server.pcfs.remove(text(c, "name")?).map_err(failed)? { Ok(Value::Null) } else { Err(refused("Network name not in net share list")) }
}

/// pcfs.file.close: Close File.
pub fn pcfs_file_close(c: &Call) -> Result<Value, Fault> {
    let volume = c.server.qualify(text(c, "volume")?);
    let (files, v) = crate::pcfs::files(c.server, As::Server, &volume).ok_or_else(|| refused("The volume is not online."))?;
    let n = files.named(v, text(c, "pathname")?).map_err(|_| refused("The file does not exist."))?;
    if c.server.pcfs.running().is_some_and(|r| r.close_file(&n)) { Ok(Value::Null) } else { Err(refused("The file is not open.")) }
}

/// pcfs.statistics.reset: Reset Statistics, of a volume or of all.
pub fn pcfs_statistics_reset(c: &Call) -> Result<Value, Fault> {
    let running = c.server.pcfs.running().ok_or_else(|| refused("PC File Service is not started."))?;
    let volume = c.params.get("volume").and_then(Value::as_str).map(|v| c.server.qualify(v));
    running.reset_statistics(volume.as_deref());
    Ok(Value::Null)
}
