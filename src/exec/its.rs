//! The Interactive Terminal Service context (ITS): List Users, Rename and
//! Set Tracing, as the Interactive Terminal Service 10.0 booklet lists
//! them (no ITS code survives), and Set Resources, Drongo's way to change
//! what Services asked when the service was run without a normal
//! startup (number of users, file pages per user).

use super::{format, Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::server::Run;

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::InteractiveTerminal), access, when, run }
}

fn always(_: &Session) -> bool {
    true
}

fn started(s: &Session) -> bool {
    s.server.state(Service::InteractiveTerminal) == Some(Run::Started)
}

pub static COMMANDS: &[Command] = &[
    cmd("List Users", Access::LoggedOn, always, list_users),
    cmd("Rename", Access::Enabled, started, rename),
    cmd("Set Resources", Access::Enabled, always, set_resources),
    cmd("Set Tracing", Access::Enabled, always, set_tracing),
];

fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

/// The name the ITS goes by: its own (Rename), else the server's.
pub fn its_name(s: &crate::server::Server) -> String {
    s.its.name().map_or_else(|| s.name(), |(n, _)| n)
}

/// List Users, as the Services Maintenance Guide (1988, chapter 12)
/// shows it.
fn list_users(s: &mut Session) -> Outcome {
    let v = s.server.its.sessions();
    let on: Vec<_> = v.into_iter().filter_map(|(_, slot)| Some((slot.user?, slot.since))).collect();
    let state = if started(s) { "started" } else { "stopped" };
    let mut out = format!("The name of this ITS is:\n{}\n{} users connected to ITS. ITS is currently {state}.\n", its_name(&s.server), on.len());
    for (user, since) in on {
        let object = user.split(':').next().unwrap_or(&user).to_string();
        out.push_str(&format!("    User {object} logged on since {}.\n", format::local_date(since)));
    }
    s.term.put(&out).map_err(Stop::from)
}

/// Rename, as the Maintenance Guide's example shows it: the old entry
/// is deleted, the new name and description asked for and confirmed,
/// and the new entry validated.
fn rename(s: &mut Session) -> Outcome {
    let (d, o) = s.server.domain();
    let db = s.server.chs.clone();
    let me = Name::parse(&s.server.name(), &Name::default());
    let old = s.server.its.name().map_or_else(|| me.clone(), |(n, _)| Name::parse(&n, &Name::default()));
    say(s, &format!("Deleting Clearinghouse entry for {old}"))?;
    if old.same(&me) {
        let _ = db.delete_property(&me, property::INTERACTIVE_TERMINAL_SERVICE);
    } else {
        let _ = db.delete_object(&old);
    }
    say(s, "Done.")?;
    say(s, "Service name and description unknown.")?;
    let (new, description) = loop {
        let typed = s.ask("Enter service name")?;
        let new = Name::parse(typed.trim(), &Name::new("", &d, &o));
        if new.object.is_empty() {
            continue;
        }
        let description = s.ask("Enter service description")?;
        if s.confirm("Confirm?")? {
            break (new, description.trim().to_string());
        }
    };
    say(s, &format!("Validating Clearinghouse entry for {new}"))?;
    let created = db.distinguished(&new).is_none();
    if created {
        if let Err(e) = db.create_object(&new) {
            return say(s, &super::chs::problem(&e));
        }
    }
    let address = crate::xns::address_item(s.server.courier_address());
    let r = db.set_item(&new, property::ADDRESS_LIST, &address).and_then(|_| db.set_item(&new, property::INTERACTIVE_TERMINAL_SERVICE, &crate::chs::string_item(&description)));
    if let Err(e) = r {
        return say(s, &super::chs::problem(&e));
    }
    if let Err(e) = s.server.its.set_name(&new.to_string(), &description) {
        return say(s, &format!("Failed: {e}"));
    }
    s.server.refresh_services();
    if created {
        say(s, "A new Clearinghouse entry was created.")?;
    }
    say(s, "Done")
}

/// Set Resources: what Services asked at a Run Service without a
/// normal startup.
fn set_resources(s: &mut Session) -> Outcome {
    let (users, pages) = s.server.its.resources();
    let users = loop {
        let a = s.ask_default(&format!("Number of users allowed (1 ... {})", crate::its::MAX_SESSIONS), &users.to_string())?;
        match a.trim().parse::<usize>() {
            Ok(n) if (1..=crate::its::MAX_SESSIONS).contains(&n) => break n,
            _ => {}
        }
    };
    let pages = loop {
        let a = s.ask_default(&format!("Number of file pages per user (0 ... {})", crate::its::MAX_PAGES), &pages.to_string())?;
        match a.trim().parse::<u32>() {
            Ok(n) if n <= crate::its::MAX_PAGES => break n,
            _ => {}
        }
    };
    if let Err(e) = s.server.its.set_resources(users, pages) {
        return say(s, &format!("Failed: {e}"));
    }
    say(s, "ITS: Interactive Terminal Server is initialized.")?;
    say(s, &format!("ITS: This Interactive Terminal Service is configured for {users} users and {pages} file pages per user."))
}

/// This Executive's mark for tracing.
pub fn mark(s: &Session) -> usize {
    std::sync::Arc::as_ptr(&s.info) as usize
}

fn set_tracing(s: &mut Session) -> Outcome {
    // One question: "On (Y/N):"; Y starts tracing, N stops it.
    let on = s.confirm("On")?;
    s.server.its.set_tracing(on.then(|| mark(s)));
    Ok(())
}

#[cfg(test)]
mod tests;
