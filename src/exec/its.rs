//! The Interactive Terminal Service context (ITS): List Users, Rename and
//! Set Tracing, as the Interactive Terminal Service 10.0 booklet lists
//! them (no ITS code survives), and Set Resources, Drongo's way to change
//! what Services asked when the service was run without a normal
//! startup (number of users, file pages per user).

use super::{format, selfreg, Access, Command, Context, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::server::Run;

/// What the ITS's entry says it is.
pub const PROPERTY: u32 = property::INTERACTIVE_TERMINAL_SERVICE;

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::InteractiveTerminal)), access, when, run }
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

/// Rename: the old entry is deleted, a new name and description are asked
/// for and registered.
fn rename(s: &mut Session) -> Outcome {
    let old = registered_as(&s.server);
    selfreg::unregister(s, &old, PROPERTY)?;
    if let Some((n, description)) = selfreg::register(s, None, PROPERTY)? {
        if let Err(e) = keep_name(&s.server, &n, &description) {
            return say(s, &format!("Failed: {e}"));
        }
    }
    Ok(())
}

/// Go by a name from now on.
pub fn keep_name(server: &crate::server::Server, n: &Name, description: &str) -> Result<(), crate::prefix::Error> {
    server.its.set_name(&n.to_string(), description)?;
    server.refresh_services();
    Ok(())
}

/// The Clearinghouse name the ITS is registered by now.
pub fn registered_as(server: &crate::server::Server) -> Name {
    let me = Name::parse(&server.name(), &Name::default());
    server.its.name().map_or(me, |(n, _)| Name::parse(&n, &Name::default()))
}

/// A non-normal startup: the resources are told and may be changed.
pub fn ask_resources(s: &mut Session) -> Outcome {
    let (users, pages) = s.server.its.resources();
    say(s, &format!("ITS: This Interactive Terminal Service is configured for {users} users and {pages} file pages per user."))?;
    if s.confirm_default("Do you wish to change these values?", false)? {
        set_resources(s)?;
    }
    Ok(())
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
