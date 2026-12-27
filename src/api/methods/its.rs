//! The Interactive Terminal Service's methods: its name, address,
//! resources and the sessions on it; Set Resources and Rename.

use super::{bad, refused, Call, Fault};
use crate::catalog::Service;
use crate::chs::Name;
use crate::exec::{its as exec, selfreg};
use crate::its::{max_pages, ALL_PAGES, MAX_SESSIONS};
use crate::prefix::profile::SERVER;
use crate::server::Run;
use serde_json::{json, Value};

/// its.status: what List Users shows, with the resources and the
/// address terminals call; pagesLimit is all users' together.
pub fn its_status(c: &Call) -> Result<Value, Fault> {
    let s = c.server;
    let (users, pages) = s.its.resources();
    let (name, description) = s.its.name().unwrap_or_else(|| (s.name(), String::new()));
    let sessions: Vec<Value> = s.its.sessions().into_iter().map(|(n, slot)| json!({"session": n, "user": slot.user, "since": slot.since, "ending": slot.ending})).collect();
    Ok(json!({
        "name": name, "description": description, "renamed": s.its.name().is_some(),
        "address": s.profile(SERVER, "ITS Address"),
        "maxUsers": users, "pagesPerUser": pages, "usersLimit": MAX_SESSIONS, "pagesLimit": ALL_PAGES,
        "sessions": sessions,
    }))
}

/// its.resources.set: Set Resources {users (1-8), pages (0 for no limit;
/// all users' together at most 10,000)}.
pub fn its_resources_set(c: &Call) -> Result<Value, Fault> {
    let users = c.number("users")?.and_then(|n| usize::try_from(n).ok()).filter(|n| (1..=MAX_SESSIONS).contains(n)).ok_or_else(|| bad(format!("\"users\" is a number from 1 to {MAX_SESSIONS}")))?;
    let most = max_pages(users);
    let pages = c.number("pages")?.and_then(|n| u32::try_from(n).ok()).filter(|n| *n <= most).ok_or_else(|| bad(format!("\"pages\" is a number from 0 to {most}")))?;
    c.server.its.set_resources(users, pages).map_err(|e| refused(format!("Failed: {e}")))?;
    Ok(json!({"maxUsers": users, "pagesPerUser": pages}))
}

/// its.rename: Rename {name, description}, only while the service is
/// started: the new Clearinghouse entry is made and the old one goes.
pub fn its_rename(c: &Call) -> Result<Value, Fault> {
    if c.server.state(Service::InteractiveTerminal) != Some(Run::Started) {
        return Err(refused("Interactive Terminal Service is not started."));
    }
    let typed = c.text("name")?;
    let (d, o) = c.server.domain();
    let new = Name::parse(typed.trim(), &Name::new("", &d, &o));
    if new.object.is_empty() {
        return Err(bad("\"name\" is empty"));
    }
    let description = c.text_or("description", "")?.trim().to_string();
    let old = exec::registered_as(c.server);
    let done = selfreg::enter(c.server, &new, &description, exec::PROPERTY, selfreg::InUse::Refuse).map_err(|e| refused(e.to_string()))?;
    if !old.same(&new) {
        selfreg::delete(c.server, &old, exec::PROPERTY);
    }
    exec::keep_name(c.server, &new, &description).map_err(|e| refused(format!("Failed: {e}")))?;
    Ok(json!({"name": new.to_string(), "created": done == selfreg::Entered::Created}))
}
