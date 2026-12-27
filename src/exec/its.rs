//! The Interactive Terminal Service context (ITS): List Users, Rename and
//! Set Tracing (ITS 10.0 `ITSOperatorImpl`), and Set Resources, Drongo's way to change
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

/// List Users: every session, whether or not someone is logged on.
fn list_users(s: &mut Session) -> Outcome {
    let v = s.server.its.sessions();
    let state = match s.server.state(Service::InteractiveTerminal) {
        Some(Run::Started) => "started",
        _ => "stopped",
    };
    let mut out = format!("The name of this ITS is:\n{}\n{} user{} connected to ITS.  ITS is currently {state}.\n", its_name(&s.server), v.len(), if v.len() == 1 { "" } else { "s" });
    let its = Name::parse(&its_name(&s.server), &Name::default());
    for (_, slot) in v {
        out.push_str(&match slot.user {
            None => "    User not logged on.\n".to_string(),
            Some(user) if slot.ending => format!("    User {} logged on and session ending.\n", near(&user, &its)),
            Some(user) => format!("    User {} logged on since {}.\n", near(&user, &its), format::local_date(slot.since)),
        });
    }
    s.term.put(&out).map_err(Stop::from)
}

/// A user's name without what it shares with the ITS's.
fn near(user: &str, its: &Name) -> String {
    let n = Name::parse(user, &Name::default());
    match (n.organization.eq_ignore_ascii_case(&its.organization), n.domain.eq_ignore_ascii_case(&its.domain)) {
        (true, true) => n.object,
        (true, false) => format!("{}:{}", n.object, n.domain),
        _ => user.to_string(),
    }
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

/// What the ITS is configured for.
fn configured(users: usize, pages: u32) -> String {
    let pages = if pages == 0 { "infinite".to_string() } else { pages.to_string() };
    format!("ITS: This Interactive Terminal Service is configured for {users} user(s) and {pages} file pages per user.")
}

/// A non-normal startup: the resources are told and may be changed.
pub fn ask_resources(s: &mut Session) -> Outcome {
    let (users, pages) = s.server.its.resources();
    say(s, &configured(users, pages))?;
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
    let most = crate::its::max_pages(users);
    let pages = loop {
        let a = s.ask_default(&format!("Number of file pages per user (0 for no limit) (0 ... {most})"), &pages.min(most).to_string())?;
        match a.trim().parse::<u32>() {
            Ok(n) if n <= most => break n,
            _ => {}
        }
    };
    if let Err(e) = s.server.its.set_resources(users, pages) {
        return say(s, &format!("Failed: {e}"));
    }
    say(s, "ITS: Interactive Terminal Service is initialized.")?;
    say(s, &configured(users, pages))
}

/// This Executive's mark for tracing.
pub fn mark(s: &Session) -> usize {
    std::sync::Arc::as_ptr(&s.info) as usize
}

/// Set Tracing asks whether to change it, for this Executive alone; a no
/// leaves it.
fn set_tracing(s: &mut Session) -> Outcome {
    let by = mark(s);
    let on = s.server.its.traces(by);
    if !s.confirm(if on { "Off" } else { "On" })? {
        return Ok(());
    }
    if on {
        s.server.its.stop_tracing(by);
    } else if !s.server.its.trace(by) {
        return say(s, "Set tracing not available, too many users tracing.");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
