//! The Remote Batch Service: its port, communication partners, the
//! partner it runs with, how received data is taken, and its statistics.
//! Changes refuse where the RBS context's commands are not offered: only
//! while the service is started.

use super::super::caller::Scope;
use super::{bad, refused, Call, Fault};
use crate::catalog::Service;
use crate::rbs::{Duplex, FileType, Interp, Interpretation, Partner, Port, Speed};
use crate::server::Run;
use serde_json::{json, Map, Value};

/// A field's name as the API writes keys: `jobs_sent` is `jobsSent`.
pub(super) fn camel(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut up = false;
    for ch in name.chars() {
        if ch == '_' {
            up = true;
        } else if up {
            out.extend(ch.to_uppercase());
            up = false;
        } else {
            out.push(ch);
        }
    }
    out
}

fn started(c: &Call) -> Result<(), Fault> {
    if c.server.state(Service::RemoteBatch) == Some(Run::Started) {
        Ok(())
    } else {
        Err(refused("Remote Batch Service is not started."))
    }
}

/// An interpretation's code, as the API names it.
fn interp_code(i: Interp) -> &'static str {
    match i {
        Interp::Dp => "dp",
        Interp::Wp => "wp",
        Interp::Xns => "xns",
        Interp::Uninterpreted => "uninterpreted",
    }
}

fn interp_of(v: &str) -> Option<Interp> {
    Interp::ALL.iter().copied().find(|&i| interp_code(i).eq_ignore_ascii_case(v.trim()))
}

fn interpretation_json(i: &Interpretation) -> Value {
    let file_type = match i.file_type {
        FileType::Text => json!("text"),
        FileType::Unspecified => json!("unspecified"),
        FileType::User(n) => json!(n),
    };
    json!({
        "default": interp_code(i.default),
        "fileType": file_type,
        "dcn": i.dcn.map(|(print, punch)| json!({"print": interp_code(print), "punch": interp_code(punch)})),
        "etx": i.etx,
    })
}

fn port_json(p: &Port) -> Value {
    json!({
        "name": p.name, "description": p.description,
        "duplex": if p.duplex == Duplex::Half { "half" } else { "full" },
        "autodialer": p.autodialer, "speed": p.speed.label(), "autostart": p.autostart, "address": p.address,
    })
}

fn partner_json(p: &Partner, enabled: bool) -> Value {
    let mainframe = p.peer == crate::rbs::Peer::Mainframe;
    json!({
        "name": p.name, "description": p.description, "modified": p.modified,
        "fileService": p.file_service, "submission": p.submission, "check": p.check, "output": p.output,
        "usage": p.usage.label(),
        "hours": p.hours.map(|(a, b)| json!({"start": crate::rbs::show_time(a), "end": crate::rbs::show_time(b)})),
        "recreate": json!({"jobs": p.recreate.0, "minutes": p.recreate.1}),
        "inactivity": p.inactivity, "phone": p.phone,
        "terminal": p.ids.as_ref().map(|(t, _)| t.clone()), "security": p.ids.as_ref().map(|(_, u)| u.clone()),
        "station": p.station.label(), "device": p.device.label(), "peer": p.peer.label(),
        "spooler": mainframe.then(|| p.spooler.label()),
        "bid": mainframe.then(|| p.bid.label()),
        // Show Partner shows the SIGNON statement to the enabled only.
        "signon": p.signon.as_ref().filter(|_| mainframe).map(|(on, _)| if enabled { json!(on) } else { json!(true) }),
        "signoff": p.signon.as_ref().filter(|_| mainframe).map(|(_, off)| off.clone()),
        "block": p.block,
        "interpretation": interpretation_json(&p.interpretation),
        "default": p.default_option,
    })
}

/// rbs.status: the service's name, its port, the partner it runs with
/// and how received data is taken now (as Show Interpretation shows it:
/// Set Interpretation's, else the current or first partner's).
pub fn rbs_status(c: &Call) -> Result<Value, Fault> {
    let rbs = &c.server.rbs;
    let (name, description) = rbs.name().unwrap_or_default();
    let partners = rbs.partners();
    let interpretation = rbs.interpretation().or_else(|| partners.first().map(|p| p.interpretation));
    Ok(json!({
        "name": name, "description": description,
        "port": rbs.port().as_ref().map(port_json),
        "current": rbs.current().map(|p| p.name),
        "interpretation": interpretation.as_ref().map(interpretation_json),
        "partners": partners.len(),
    }))
}

pub fn rbs_partners(c: &Call) -> Result<Value, Fault> {
    let enabled = c.caller.scope >= Scope::Admin;
    Ok(Value::Array(c.server.rbs.partners().iter().map(|p| partner_json(p, enabled)).collect()))
}

/// rbs.statistics: Show Statistics, since the start or the last reset.
pub fn rbs_statistics(c: &Call) -> Result<Value, Fault> {
    let since_reset = c.flag("sinceReset")?.unwrap_or(false);
    let now = crate::store::now_unix();
    let (counts, st) = c.server.rbs.statistics(since_reset, false, now);
    let since = if since_reset { st.reset_at } else { st.started };
    let named: Map<String, Value> = counts.named().into_iter().map(|(k, v)| (camel(k), json!(v))).collect();
    Ok(json!({
        "started": st.started, "resetAt": st.reset_at, "since": since, "now": now,
        "connectedSince": st.connected_since,
        "counts": named,
        "text": crate::exec::rbs::statistics_text(&counts, &st, since, now),
    }))
}

/// rbs.statistics.reset: as the third choice of Show Statistics.
pub fn rbs_statistics_reset(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    c.server.rbs.statistics(true, true, crate::store::now_unix());
    Ok(Value::Null)
}

pub fn rbs_partner_delete(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    let name = c.text("name")?;
    let p = c.server.rbs.partner(name).ok_or_else(|| refused(format!("No communication partner {name}.")))?;
    c.server.rbs.delete_partner(&p.name).map_err(|e| refused(format!("RBS: Failed: {e}")))?;
    Ok(Value::Null)
}

/// rbs.port.put: Add Port when there is none, else Change Port.
pub fn rbs_port_put(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    let v = c.params.get("port").and_then(Value::as_object).ok_or_else(|| bad("\"port\" (an object) is required"))?;
    let mut p = c.server.rbs.port().unwrap_or_default();
    let text = |k: &str| -> Result<Option<String>, Fault> { v.get(k).map(|x| x.as_str().map(|s| s.trim().to_string()).ok_or_else(|| bad(format!("\"{k}\" must be a string")))).transpose() };
    let flag = |k: &str| -> Result<Option<bool>, Fault> { v.get(k).map(|x| x.as_bool().ok_or_else(|| bad(format!("\"{k}\" must be true or false")))).transpose() };
    if let Some(n) = text("name")? {
        p.name = n;
    }
    if let Some(d) = text("description")? {
        p.description = d;
    }
    if let Some(d) = text("duplex")? {
        p.duplex = match d.to_ascii_lowercase().as_str() {
            "full" => Duplex::Full,
            "half" => Duplex::Half,
            _ => return Err(bad("\"duplex\" is full or half")),
        };
    }
    if let Some(sp) = text("speed")? {
        p.speed = Speed::ALL.iter().copied().find(|s| s.label().eq_ignore_ascii_case(&sp)).ok_or_else(|| bad(format!("\"speed\" is one of: {}", Speed::LABELS.join(", "))))?;
    }
    p.autodialer = flag("autodialer")?.unwrap_or(p.autodialer);
    p.autostart = flag("autostart")?.unwrap_or(p.autostart);
    if let Some(a) = text("address")? {
        p.address = a;
    }
    if p.name.is_empty() {
        return Err(bad("\"name\" is required"));
    }
    if crate::rbs::run::dial_address(&p.address).is_none() {
        return Err(bad("\"address\" is the line's host:port"));
    }
    if p.autostart && crate::exec::rbs::autostarted_elsewhere(c.server, &p.name) {
        return Err(refused("Another service is auto-starting the local RS-232-C port."));
    }
    c.server.rbs.set_port(Some(&p)).map_err(|e| refused(format!("RBS: Failed: {e}")))?;
    Ok(port_json(&p))
}

pub fn rbs_port_delete(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    if c.server.rbs.port().is_none() {
        return Err(refused("There is no RS-232-C port entry."));
    }
    c.server.rbs.set_port(None).map_err(|e| refused(format!("RBS: Failed: {e}")))?;
    Ok(Value::Null)
}

/// rbs.interpretation.set: Set Interpretation, until the service stops.
pub fn rbs_interpretation_set(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    if c.server.rbs.partners().is_empty() {
        return Err(refused("There is no communication partner."));
    }
    let v = c.params.get("interpretation").and_then(Value::as_object).ok_or_else(|| bad("\"interpretation\" (an object) is required"))?;
    let mut i = c.server.rbs.interpretation().unwrap_or_default();
    let pick = |x: &Value, what: &str| x.as_str().and_then(interp_of).ok_or_else(|| bad(format!("\"{what}\" is dp, wp, xns or uninterpreted")));
    if let Some(d) = v.get("default") {
        i.default = pick(d, "default")?;
    }
    match v.get("fileType") {
        None => {}
        Some(Value::String(t)) if t.eq_ignore_ascii_case("text") => i.file_type = FileType::Text,
        Some(Value::String(t)) if t.eq_ignore_ascii_case("unspecified") => i.file_type = FileType::Unspecified,
        Some(n) => i.file_type = FileType::User(n.as_u64().and_then(|n| u32::try_from(n).ok()).filter(|&n| n <= 2_147_483_647).ok_or_else(|| bad("\"fileType\" is text, unspecified or a number up to 2147483647"))?),
    }
    match v.get("dcn") {
        None => {}
        Some(Value::Null) => i.dcn = None,
        Some(d) => {
            let part = |k: &str| d.get(k).ok_or_else(|| bad("\"dcn\" is {print, punch} or null")).and_then(|x| pick(x, k));
            i.dcn = Some((part("print")?, part("punch")?));
        }
    }
    if let Some(e) = v.get("etx") {
        i.etx = e.as_bool().ok_or_else(|| bad("\"etx\" must be true or false"))?;
    }
    c.server.rbs.set_interpretation(Some(i));
    Ok(interpretation_json(&i))
}
