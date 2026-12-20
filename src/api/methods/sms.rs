//! The Server Monitor Service's methods: the servers it watches, how each
//! has been, who hears of a change, and this server's own event
//! recipients.  Each change is the Executive's SMS command of the same
//! purpose, refusing where it refuses.

use super::{bad, refused, Call, Fault};
use crate::catalog::Service;
use crate::exec::format;
use crate::exec::sms as exec;
use crate::server::Run;
use crate::sms::{Notification, Watched, MAX_RATE};
use serde_json::{json, Value};

fn watched_json(c: &Call, w: &Watched, now: i64) -> Value {
    let r = c.server.sms.record(&w.name).unwrap_or_default();
    let (up, down) = r.totals(now);
    let notifications: Vec<Value> = c.server.sms.notifications(&w.name).unwrap_or_default().into_iter().map(|n| json!({"user": n.user, "workstation": n.workstation})).collect();
    json!({
        "name": w.name, "network": w.net, "processor": format::processor(w.host), "rate": w.rate,
        "health": r.health.text(), "up": r.up, "sessionStart": r.session_start, "since": r.since,
        "lastChecked": r.last_checked, "lastResponse": r.last_response, "lastRestart": r.last_restart,
        "upDownCount": r.up_down_count, "upTime": up, "downTime": down, "notifications": notifications,
    })
}

/// sms.servers: List Monitored Servers, Show Monitored Server Statistics
/// and List User Notifications together.
pub fn sms_servers(c: &Call) -> Result<Value, Fault> {
    let now = crate::store::now_unix();
    let all = c.server.sms.servers().map_err(|e| refused(e.to_string()))?;
    Ok(Value::Array(all.iter().map(|w| watched_json(c, w, now)).collect()))
}

/// A name parameter as the Server Monitor reads a typed one.
fn typed_name(c: &Call, key: &str) -> Result<crate::chs::Name, Fault> {
    let v = c.text(key)?;
    if v.trim().is_empty() {
        return Err(bad(format!("\"{key}\" is empty")));
    }
    let kind = if key.contains("user") { exec::NameKind::User } else { exec::NameKind::Server };
    exec::full_name_at(c.server, v, kind).map_err(refused)
}

/// The monitored server a parameter names.
fn monitored(c: &Call, key: &str) -> Result<Watched, Fault> {
    let name = exec::text(&typed_name(c, key)?);
    c.server.sms.server(&name).ok_or_else(|| refused(format!("\"{name}\" is not being monitored by this Server Monitor.")))
}

fn rate(c: &Call, default: u32) -> Result<u32, Fault> {
    match c.number("rate")? {
        None => Ok(default),
        Some(n) => u32::try_from(n).ok().filter(|n| (1..=MAX_RATE).contains(n)).ok_or_else(|| bad(format!("Type a number of minutes from 1 to {MAX_RATE}."))),
    }
}

/// sms.server.add: Add Monitored Server.  The server is found in the
/// Clearinghouse; the answer carries what the Executive says when it was
/// added but could not be registered with.
pub fn sms_server_add(c: &Call) -> Result<Value, Fault> {
    let n = typed_name(c, "name")?;
    let name = exec::text(&n);
    let rate = rate(c, 5)?;
    if c.server.sms.server(&name).is_some() {
        return Err(refused(format!("\"{name}\" is already being monitored by this Server Monitor.")));
    }
    let (found, at) = crate::xns::client::clearinghouse::locate(&c.server.client, &c.server.chs, &n, None).ok_or_else(|| refused(format!("Cannot find \"{name}\" in the Clearinghouse.")))?;
    let w = Watched { name: exec::text(&found), net: u32::from_be_bytes(at.net), host: at.host, rate };
    let warning = exec::add_located(c.server, &w, None).map_err(refused)?;
    Ok(json!({"name": w.name, "warning": warning}))
}

/// sms.server.remove: Remove Monitored Server.
pub fn sms_server_remove(c: &Call) -> Result<Value, Fault> {
    let w = monitored(c, "name")?;
    let warning = exec::remove_monitored(c.server, &w, None);
    Ok(json!({"warning": warning}))
}

/// sms.server.rate: Change Sampling Rate.
pub fn sms_server_rate(c: &Call) -> Result<Value, Fault> {
    let w = monitored(c, "name")?;
    if c.params.get("rate").is_none_or(Value::is_null) {
        return Err(bad("\"rate\" (minutes) is required"));
    }
    let r = rate(c, w.rate)?;
    c.server.sms.set_rate(&w.name, r).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}

/// sms.server.verify: Verify Monitored Server, for one server or (with no
/// name) every one, only while the service is started.  Each answer is
/// what the Executive says of that server.
pub fn sms_server_verify(c: &Call) -> Result<Value, Fault> {
    if c.server.state(Service::ServerMonitor) != Some(Run::Started) {
        return Err(refused("Server Monitor Service is not started."));
    }
    let chosen = match c.params.get("name") {
        None | Some(Value::Null) => c.server.sms.servers().map_err(|e| refused(e.to_string()))?,
        Some(_) => vec![monitored(c, "name")?],
    };
    if chosen.is_empty() {
        return Err(refused("This Server Monitor does not have a configuration of servers to monitor."));
    }
    Ok(Value::Array(chosen.iter().map(|w| json!({"name": w.name, "result": exec::verify_one(c.server, w, None)})).collect()))
}

/// sms.notification.add: Add User Notification {server, user,
/// workstation?}; a workstation is told at once (Immediate
/// Notification).
pub fn sms_notification_add(c: &Call) -> Result<Value, Fault> {
    let w = monitored(c, "server")?;
    let user = exec::text(&typed_name(c, "user")?);
    let workstation = c.text_or("workstation", "")?.trim().to_string();
    // A user told already stays as they are, as at the Executive.
    c.server.sms.add_notification(&Notification { server: w.name.clone(), user: user.clone(), workstation }).map_err(|e| refused(e.to_string()))?;
    Ok(Value::String(user))
}

/// sms.notification.remove: Remove User Notification {server, user}.
pub fn sms_notification_remove(c: &Call) -> Result<Value, Fault> {
    let w = monitored(c, "server")?;
    let typed = exec::text(&typed_name(c, "user")?);
    let users = c.server.sms.notifications(&w.name).map_err(|e| refused(e.to_string()))?;
    if users.is_empty() {
        return Err(refused("No user notification."));
    }
    let n = users.into_iter().find(|n| n.user.eq_ignore_ascii_case(&typed)).ok_or_else(|| refused(format!("{typed} is not told of {}.", w.name)))?;
    c.server.sms.remove_notification(&n).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}

/// esr.recipients: the event recipients this server's Event Site
/// Registration keeps, by client entity.
pub fn esr_recipients(c: &Call) -> Result<Value, Fault> {
    let esr = &c.server.esr;
    let failed = |_| refused("The event recipients can't be read.");
    let mut out = Vec::new();
    for entity in esr.entities().map_err(failed)? {
        let recipients: Vec<Value> = esr
            .recipients(entity)
            .map_err(failed)?
            .iter()
            .map(|r| json!({"name": r.name.to_string(), "server": r.server_name.to_string(), "privileged": r.privileged != 0, "network": u32::from_be_bytes(r.address.net), "processor": format::processor(r.address.host), "socket": r.address.socket}))
            .collect();
        out.push(json!({"entity": entity, "recipients": recipients}));
    }
    Ok(Value::Array(out))
}
