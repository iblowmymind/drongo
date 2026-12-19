//! The Mail Service context (MS): mailboxes, as the Mail Service booklet
//! and the Services Maintenance Guide show them.  Adding a mailbox also
//! records it in the user's Clearinghouse entry (mailboxes, 31), which is
//! how workstations find the Mail Service that holds their mail.

use super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::xns::courier::Writer;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::Mail), access, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Mailbox", Access::Enabled, add_mailbox),
    cmd("Delete Mailbox", Access::Enabled, delete_mailbox),
    cmd("List Mailboxes", Access::LoggedOn, list_mailboxes),
    cmd("Show Status", Access::LoggedOn, show_status),
];

/// The user a typed name stands for, or a message saying why not.
fn user(s: &mut Session) -> Result<Option<Name>, Stop> {
    let typed = s.ask("Name")?;
    if typed.is_empty() {
        return Ok(None);
    }
    let n = Name::parse(&s.server.qualify(&typed), &Name::default());
    match s.server.chs.lookup(&n) {
        Ok(u) => Ok(Some(u)),
        Err(_) => {
            s.say(&format!("{n} is not registered."))?;
            Ok(None)
        }
    }
}

/// MailboxesValue: when, and the mail services holding the mailbox.
fn mailboxes_item(server: &Name) -> Vec<u16> {
    let t = (crate::store::now_unix() + crate::xns::filing::tree::XEROX_EPOCH) as u32;
    let mut w = Writer::default();
    w.long(t).word(1);
    server.write(&mut w);
    w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect()
}

fn add_mailbox(s: &mut Session) -> Outcome {
    let Some(u) = user(s)? else { return Ok(()) };
    s.say(&format!("Adding Mailbox {u}"))?;
    if !s.confirm("Confirm?")? {
        return Ok(());
    }
    let server = Name::parse(&s.server.name(), &Name::default());
    let elsewhere = s.server.chs.retrieve_item(&u, property::MAILBOXES).is_ok() && !s.server.mail.has_mailbox(&u.to_string());
    if elsewhere {
        s.say("Warning: Mailbox is registered on another server.")?;
        if !s.confirm("Do you want the mailbox moved to this server?")? {
            return Ok(());
        }
    }
    let r = s.server.mail.add_mailbox(&u.to_string()).map_err(|e| e.to_string()).and_then(|_| s.server.chs.set_item(&u, property::MAILBOXES, &mailboxes_item(&server)).map(|_| ()).map_err(|e| super::chs::problem(&e)));
    match r {
        Ok(()) => s.say("Done").map_err(Stop::from),
        Err(e) => s.say(&e).map_err(Stop::from),
    }
}

fn delete_mailbox(s: &mut Session) -> Outcome {
    let Some(u) = user(s)? else { return Ok(()) };
    if !s.server.mail.has_mailbox(&u.to_string()) {
        return s.say(&format!("{u} has no mailbox on this server.")).map_err(Stop::from);
    }
    let n = s.server.mail.deliveries(&u.to_string()).map_or(0, |d| d.len());
    s.say(&format!("Deleting Mailbox {u} ({n} message(s))"))?;
    if !s.confirm("Confirm?")? {
        return Ok(());
    }
    let _ = s.server.chs.delete_property(&u, property::MAILBOXES);
    match s.server.mail.delete_mailbox(&u.to_string()) {
        Ok(()) => s.say("Done").map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

fn list_mailboxes(s: &mut Session) -> Outcome {
    let typed = s.ask("Pattern")?;
    let pattern = if typed.is_empty() { "*".to_string() } else { typed };
    let mut out = String::new();
    for m in s.server.mail.mailboxes().unwrap_or_default() {
        let object = m.split(':').next().unwrap_or("");
        if crate::chs::matches(&pattern, object) || crate::chs::matches(&pattern, &m) {
            let d = s.server.mail.deliveries(&m).unwrap_or_default();
            out.push_str(&format!("{m}  {} message(s), {} new\n", d.len(), d.iter().filter(|d| !d.known).count()));
        }
    }
    if out.is_empty() {
        return s.say("No mailboxes.").map_err(Stop::from);
    }
    s.term.put(&out).map_err(Stop::from)
}

fn show_status(s: &mut Session) -> Outcome {
    let boxes = s.server.mail.mailboxes().unwrap_or_default();
    let held: usize = boxes.iter().map(|m| s.server.mail.deliveries(m).map_or(0, |d| d.len())).sum();
    let state = if s.server.state(Service::Mail) == Some(crate::server::Run::Started) { "started" } else { "stopped" };
    s.term.put(&format!("Mail Service {state}\nMailboxes: {}\nMessages held: {held}\n", boxes.len())).map_err(Stop::from)
}

#[cfg(test)]
mod tests;
