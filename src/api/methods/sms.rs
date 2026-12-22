//! The Server Monitor Service's methods: the servers it watches, how each
//! has been, who hears of a change, and this server's own event
//! recipients.  Each change is the Executive's SMS command of the same
//! purpose, refusing where it refuses.

use super::{bad, refused, Call, Fault};
use crate::catalog::Service;
use crate::exec::format;
use crate::exec::sms as exec;
use crate::server::Run;
use crate::sms::{Watched, RATES, USUAL_RATE};
use serde_json::{json, Value};

fn watched_json(c: &Call, w: &Watched) -> Value {
    let r = c.server.sms.record(&w.name).unwrap_or_default();
    let notifications: Vec<Value> = c.server.sms.notifications(&w.name).unwrap_or_default().into_iter().map(|n| json!({"user": n.user, "workstation": n.workstation.map(|t| t.name).unwrap_or_default()})).collect();
    json!({
        "name": w.name, "network": w.net, "processor": format::processor(w.host), "rate": w.rate,
        "health": r.health.text(), "up": r.health.up(), "sessionStart": r.session_start,
        "lastChecked": r.last_checked, "lastResponse": r.last_response, "lastRestart": r.last_restart,
        "upDownCount": r.up_down_count, "upTime": r.up_time, "downTime": r.down_time, "notifications": notifications,
    })
}

/// sms.servers: List Monitored Servers, Show Monitored Server Statistics
/// and List User Notifications together.
pub fn sms_servers(c: &Call) -> Result<Value, Fault> {
    let all = c.server.sms.servers().map_err(|e| refused(e.to_string()))?;
    Ok(Value::Array(all.iter().map(|w| watched_json(c, w)).collect()))
}

/// A name or address parameter, which can't be empty.
fn typed<'a>(c: &'a Call, key: &str) -> Result<&'a str, Fault> {
    let v = c.text(key)?.trim();
    if v.is_empty() {
        return Err(bad(format!("\"{key}\" is empty")));
    }
    Ok(v)
}

/// The monitored server a parameter names.
fn monitored(c: &Call, key: &str) -> Result<Watched, Fault> {
    exec::find_monitored(c.server, typed(c, key)?).map_err(refused)
}

fn rate(c: &Call, default: u32) -> Result<u32, Fault> {
    match c.number("rate")? {
        None => Ok(default),
        Some(n) => u32::try_from(n).ok().filter(|n| RATES.contains(n)).ok_or_else(|| bad(format!("The sampling rate is {} to {} minutes.", RATES.start(), RATES.end()))),
    }
}

/// sms.server.add: Add Monitored Server, without the users the Executive
/// asks for with it.  The server is found in the Clearinghouse, or is at
/// the address given; the answer carries what the Executive says when it
/// was added but could not be registered with.
pub fn sms_server_add(c: &Call) -> Result<Value, Fault> {
    let name = typed(c, "name")?;
    let rate = rate(c, USUAL_RATE)?;
    let at = exec::locate(c.server, name, exec::NameKind::Server, None).map_err(refused)?;
    let w = Watched { name: at.name, net: at.net, host: at.host, rate };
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
    let workstation = c.text_or("workstation", "")?.trim();
    // A user told already stays as they are, as at the Executive.
    let user = exec::notify(c.server, &w, None, typed(c, "user")?, (!workstation.is_empty()).then_some(workstation)).map_err(refused)?;
    Ok(Value::String(user))
}

/// sms.notification.remove: Remove User Notification {server, user}.
pub fn sms_notification_remove(c: &Call) -> Result<Value, Fault> {
    let w = monitored(c, "server")?;
    let n = exec::find_told(c.server, &w, typed(c, "user")?).map_err(refused)?;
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
