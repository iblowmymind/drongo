//! The Communications Monitoring Service: its monitoring profile, the
//! ports it can watch, logging and the two working logs.  Changes refuse
//! where the CMS context's commands are not offered: only while the
//! service is started, and the profile not while a remote filing is
//! outstanding.

use super::{bad, refused, Call, Fault};
use crate::catalog::Service;
use crate::cms::{Format, Level, Profile, Protocol, Remote, BYTES, ENTRIES, MAX_COMMENT};
use crate::server::Run;
use serde_json::{json, Map, Value};

fn started(c: &Call) -> Result<(), Fault> {
    if c.server.state(Service::CommunicationsMonitoring) == Some(Run::Started) {
        Ok(())
    } else {
        Err(refused("Communications Monitoring Service is not started."))
    }
}

fn protocol_code(p: Protocol) -> &'static str {
    match p {
        Protocol::Sna => "sna",
        Protocol::X25 => "x25",
        Protocol::Rs232c => "rs232c",
    }
}

fn level_code(l: Level) -> &'static str {
    match l {
        Level::Sdlc => "sdlc",
        Level::PathLuPu => "pathLuPu",
        Level::PathPu => "pathPu",
        Level::All => "all",
    }
}

fn format_code(f: Format) -> &'static str {
    match f {
        Format::Hex => "hex",
        Format::Octal => "octal",
        Format::Ascii => "ascii",
        Format::Ebcdic => "ebcdic",
    }
}

/// A code as the API takes it, among `all`.
fn pick<T: Copy>(v: &Value, key: &str, all: &[T], code: fn(T) -> &'static str) -> Result<T, Fault> {
    let codes: Vec<&str> = all.iter().map(|&x| code(x)).collect();
    v.as_str().and_then(|t| all.iter().copied().find(|&x| code(x).eq_ignore_ascii_case(t.trim()))).ok_or_else(|| bad(format!("\"{key}\" is one of: {}", codes.join(", "))))
}

fn profile_json(p: &Profile) -> Value {
    json!({
        "protocol": protocol_code(p.protocol), "level": level_code(p.level),
        "bytes": p.bytes, "entries": p.entries, "comment": p.comment, "statistics": p.statistics,
        "format": format_code(p.format), "line": p.line, "logName": p.log_name,
        "remote": p.remote.as_ref().map(|r| json!({"dir": r.dir, "maxLogs": r.max_logs, "every": r.every})),
        "filed": p.filed, "threshold": p.threshold, "setBy": p.set_by,
    })
}

/// cms.status: the profile, the ports it may name, which working log is
/// current and whether logging, and each working log's size.
pub fn cms_status(c: &Call) -> Result<Value, Fault> {
    let cms = &c.server.cms;
    let (name, description) = cms.name().unwrap_or_default();
    let ports: Vec<Value> = crate::exec::cms::ports(c.server).iter().map(|p| json!({"line": p.line, "label": p.label})).collect();
    Ok(json!({
        "name": name, "description": description,
        "profile": profile_json(&cms.profile()),
        "ports": ports,
        "active": cms.active().map(|(n, logging)| json!({"log": n + 1, "logging": logging})),
        "filing": cms.filing_busy(),
        "entries": [cms.log(0).len(), cms.log(1).len()],
    }))
}

/// A log name as Set Log Name takes it.
fn log_name_ok(n: &str) -> bool {
    !n.is_empty() && n.len() <= 100 && !n.contains(['/', '\\', '!']) && !n.starts_with('.')
}

/// cms.profile.set: what is given changes, as the Set commands change it;
/// logging stops, as it does after each of them.
pub fn cms_profile_set(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    let v: &Map<String, Value> = c.params.get("profile").and_then(Value::as_object).ok_or_else(|| bad("\"profile\" (an object) is required"))?;
    if c.server.cms.filing_busy() {
        return Err(refused("Monitoring profile information may not be changed at this time until outstanding file operation completes."));
    }
    let mut p = c.server.cms.profile();
    let (was_protocol, was_line) = (p.protocol, p.line);
    let number = |k: &str| -> Result<Option<u64>, Fault> { v.get(k).map(|x| x.as_u64().ok_or_else(|| bad(format!("\"{k}\" must be a whole number")))).transpose() };
    if let Some(x) = v.get("protocol") {
        p.protocol = pick(x, "protocol", Protocol::ALL, protocol_code)?;
    }
    if let Some(x) = v.get("level") {
        p.level = pick(x, "level", Level::ALL, level_code)?;
    }
    if let Some(b) = number("bytes")? {
        p.bytes = u16::try_from(b).ok().filter(|b| BYTES.contains(b)).ok_or_else(|| bad("\"bytes\" is 40 to 600"))?;
    }
    if let Some(n) = number("entries")? {
        p.entries = u16::try_from(n).ok().filter(|n| ENTRIES.contains(n)).ok_or_else(|| bad("\"entries\" is 100 to 200"))?;
    }
    if let Some(t) = v.get("comment") {
        let t = t.as_str().ok_or_else(|| bad("\"comment\" must be a string"))?;
        if t.chars().count() > MAX_COMMENT {
            return Err(bad("A comment is at most 100 characters."));
        }
        p.comment = t.to_string();
    }
    if let Some(s) = v.get("statistics") {
        p.statistics = s.as_bool().ok_or_else(|| bad("\"statistics\" must be true or false"))?;
    }
    if let Some(x) = v.get("format") {
        p.format = pick(x, "format", Format::ALL, format_code)?;
    }
    if p.protocol != Protocol::Rs232c {
        p.format = Format::Hex;
        if v.get("format").is_some_and(|f| f.as_str().is_some_and(|f| !f.eq_ignore_ascii_case("hex"))) {
            return Err(bad("SNA and X.25 logs are shown in HEX only"));
        }
    }
    if let Some(l) = number("line")? {
        let line = u16::try_from(l).ok().filter(|&l| crate::exec::cms::ports(c.server).iter().any(|p| p.line == l)).ok_or_else(|| bad("Illegal line number specified."))?;
        p.line = line;
    }
    match v.get("logName") {
        Some(n) => {
            let n = n.as_str().map(str::trim).filter(|n| log_name_ok(n)).ok_or_else(|| bad("Illegal file name specified."))?;
            p.log_name = n.to_string();
        }
        // A default name follows the protocol and the line.
        None if p.log_name == crate::cms::default_log_name(was_protocol, was_line) => p.log_name = crate::cms::default_log_name(p.protocol, p.line),
        None => {}
    }
    match v.get("remote") {
        None => {}
        Some(Value::Null) => {
            p.remote = None;
            p.filed = 0;
            p.threshold = false;
        }
        Some(r) => {
            let dir = r.get("dir").and_then(Value::as_str).map(str::trim).filter(|d| d.starts_with('(') && d.contains(')')).ok_or_else(|| bad("Illegal pathname specified."))?;
            let count = |k: &str, def: u64| -> Result<u32, Fault> {
                let n = match r.get(k) {
                    None | Some(Value::Null) => def,
                    Some(x) => x.as_u64().ok_or_else(|| bad(format!("\"{k}\" must be a whole number")))?,
                };
                u32::try_from(n).ok().filter(|n| (1..=9999).contains(n)).ok_or_else(|| bad(format!("\"{k}\" is 1 to 9999")))
            };
            p.remote = Some(Remote { dir: dir.to_string(), max_logs: count("maxLogs", 10)?, every: count("every", 1)? });
            p.filed = 0;
            p.threshold = false;
        }
    }
    p.set_by.clone_from(&c.caller.name);
    c.server.cms.set_profile(&p).map_err(|e| refused(format!("Failed: {e}")))?;
    Ok(profile_json(&p))
}

/// cms.logging.start: Start Logging.  `lineReset` says the profile's port
/// had gone and the local port is watched instead.
pub fn cms_logging_start(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    let began = crate::exec::cms::begin_logging(c.server).map_err(|e| refused(format!("Failed: {e}")))?;
    match began.log {
        Ok((n, _)) => Ok(json!({"log": n + 1, "lineReset": began.line_reset})),
        Err(why) => Err(refused(format!("{} Logging NOT started.", why.text()))),
    }
}

pub fn cms_logging_stop(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    c.server.cms.stop_logging();
    Ok(Value::Null)
}

/// cms.log: a working log as Show Log shows it {log: 1 or 2, format?}.
/// Reading it does not stop logging.
pub fn cms_log(c: &Call) -> Result<Value, Fault> {
    let i = c.number("log")?.and_then(|n| usize::try_from(n).ok()).filter(|n| (1..=2).contains(n)).ok_or_else(|| bad("\"log\" is 1 or 2"))?;
    let cms = &c.server.cms;
    let p = cms.profile();
    let f = match c.params.get("format") {
        None | Some(Value::Null) => p.format,
        Some(x) if p.protocol == Protocol::Rs232c => pick(x, "format", Format::ALL, format_code)?,
        Some(_) => Format::Hex,
    };
    let entries = cms.log(i - 1);
    Ok(json!({"log": i, "entries": entries.len(), "text": crate::cms::render(&cms.banner(), &p, &entries, f, "(not filed)")}))
}
