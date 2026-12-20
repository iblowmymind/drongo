//! The 850/860 Gateway Service: its configuration (the mail clerk and the
//! port), the line's state and its statistics.  Changes refuse where the
//! GWS context's commands are not offered: only while the service is
//! started.

use super::rbs::camel;
use super::{bad, refused, Call, Fault};
use crate::catalog::Service;
use crate::chs::Name;
use crate::gws::{Config, LineState, SPEEDS};
use crate::rbs::Duplex;
use crate::server::Run;
use serde_json::{json, Value};

fn started(c: &Call) -> Result<(), Fault> {
    if c.server.state(Service::Gateway) == Some(Run::Started) {
        Ok(())
    } else {
        Err(refused("850/860 Gateway Service is not started."))
    }
}

fn config_json(x: &Config) -> Value {
    json!({
        "clerk": x.clerk,
        "duplex": if x.duplex == Duplex::Half { "half" } else { "full" },
        "speed": SPEEDS.get(x.speed).copied().unwrap_or(""),
        "address": x.address,
    })
}

/// gws.status: List Configuration's configuration, the line's state and
/// every statistic.
pub fn gws_status(c: &Call) -> Result<Value, Fault> {
    let g = &c.server.gws;
    let (name, description) = g.name().unwrap_or_default();
    let line = match g.state() {
        LineState::Idle => "idle",
        LineState::Awaiting => "awaiting",
        LineState::Active => "active",
    };
    let stats: Vec<Value> = g.stats().named().into_iter().map(|(k, v)| json!({"name": camel(k), "value": v})).collect();
    Ok(json!({"name": name, "description": description, "config": g.config().as_ref().map(config_json), "line": line, "statistics": stats}))
}

/// gws.config.put: Add Configuration when there is none (refused while a
/// port entry holds the line), else Change Configuration.
pub fn gws_config_put(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    let cur = c.server.gws.config();
    if cur.is_none() && c.server.rbs.port().is_some() {
        return Err(refused("There is already an active entry assigned to this RS-232C port."));
    }
    let mut x = cur.unwrap_or_default();
    if let Some(v) = c.params.get("clerk") {
        let typed = v.as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| bad("\"clerk\" is the mail clerk's name"))?;
        let n = Name::parse(&c.server.qualify(typed), &Name::default());
        if n.object.is_empty() || n.domain.is_empty() || n.organization.is_empty() {
            return Err(bad("\"clerk\" is the mail clerk's name"));
        }
        x.clerk = n.to_string();
    }
    if let Some(d) = c.params.get("duplex") {
        x.duplex = match d.as_str().map(str::to_ascii_lowercase).as_deref() {
            Some("full") => Duplex::Full,
            Some("half") => Duplex::Half,
            _ => return Err(bad("\"duplex\" is full or half")),
        };
    }
    if let Some(sp) = c.params.get("speed") {
        x.speed = sp.as_str().and_then(|sp| SPEEDS.iter().position(|s| s.eq_ignore_ascii_case(sp.trim()))).ok_or_else(|| bad(format!("\"speed\" is one of: {}", SPEEDS.join(", "))))?;
    }
    if let Some(a) = c.params.get("address") {
        x.address = a.as_str().map(|a| a.trim().to_string()).ok_or_else(|| bad("\"address\" must be a string"))?;
    }
    if x.clerk.is_empty() {
        return Err(bad("\"clerk\" (the mail clerk's name) is required"));
    }
    if crate::rbs::run::dial_address(&x.address).is_none() {
        return Err(bad("\"address\" is the line's host:port"));
    }
    c.server.gws.set_config(Some(&x)).map_err(|e| refused(format!("Failed: {e}")))?;
    Ok(config_json(&x))
}

pub fn gws_config_delete(c: &Call) -> Result<Value, Fault> {
    started(c)?;
    c.server.gws.set_config(None).map_err(|e| refused(format!("Failed: {e}")))?;
    Ok(Value::Null)
}
