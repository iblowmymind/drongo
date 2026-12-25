//! `mail.internet`: internet accounts linked to mailboxes.

use super::{bad, refused, Call, Fault};
use crate::mail::internet::{provider, sync, Link, Provider, Server, READ_PORT, SEND_PORT};
use serde_json::{json, Value};

pub(super) fn status(c: &Call) -> Result<Value, Fault> {
    let m = &c.server.mail;
    let accounts: Vec<Value> = m
        .accounts()
        .map_err(|e| refused(e.to_string()))?
        .into_iter()
        .map(|a| json!({"mailbox": a.mailbox, "address": a.address, "read": a.at.read.to_string(), "send": a.at.send.to_string(), "checked": a.checked, "failure": a.failure}))
        .collect();
    Ok(json!({"allowed": m.internet_allowed(), "accounts": accounts, "waiting": m.internet_queue_length()}))
}

pub(super) fn allow(c: &Call) -> Result<Value, Fault> {
    let allowed = c.flag("allowed")?.ok_or_else(|| bad("\"allowed\" is required"))?;
    c.server.mail.allow_internet(allowed).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}

/// The mailbox `mailbox` names, by the name its user is registered under.
fn mailbox(c: &Call) -> Result<String, Fault> {
    let typed = c.name("mailbox")?;
    let name = c.server.chs.lookup(&typed).unwrap_or(typed).to_string();
    if c.server.mail.has_mailbox(&name) { Ok(name) } else { Err(refused(format!("{name} has no mailbox."))) }
}

pub(super) fn link(c: &Call) -> Result<Value, Fault> {
    let mailbox = mailbox(c)?;
    let address = c.text("address")?.trim().to_string();
    let given = |key: &str, port: u16| -> Result<Option<Server>, Fault> {
        match c.text_or(key, "")?.trim() {
            "" => Ok(None),
            t => Server::parse(t, port).map(Some).ok_or_else(|| refused(format!("{t} is not the address of a server."))),
        }
    };
    let at = match (given("read", READ_PORT)?, given("send", SEND_PORT)?, provider(&address)) {
        (Some(read), Some(send), _) => Provider { read, send },
        (read, send, Some(p)) => Provider { read: read.unwrap_or(p.read), send: send.unwrap_or(p.send) },
        (_, _, None) => return Err(refused("Give the servers of that provider.")),
    };
    let days = u32::try_from(c.number("days")?.unwrap_or(0)).map_err(|_| refused("That is too many days."))?;
    let l = Link { address, login: c.text_or("login", "")?.to_string(), password: c.text("password")?.to_string(), at, days };
    sync::link(c.server, &mailbox, l).map_err(refused)?;
    Ok(Value::String(mailbox))
}

pub(super) fn unlink(c: &Call) -> Result<Value, Fault> {
    let mailbox = mailbox(c)?;
    match c.server.mail.unlink(&mailbox) {
        Ok(true) => Ok(Value::Null),
        Ok(false) => Err(refused(format!("{mailbox} has no linked account."))),
        Err(e) => Err(refused(e.to_string())),
    }
}
