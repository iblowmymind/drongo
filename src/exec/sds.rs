//! Server commands only SDS 14 has, with its words: the trace commands
//! (scsx StartTrace, StopTrace, ListTraces, DeleteTrace) and Show Server
//! and Unregister Server (scsx ShowServer and UnregServer, with Register's
//! `-s` listing and `scsxmessages.cat` sets 10 and 12).  The choices are
//! offered as SDS's GetChoiceSH offers them.

use super::{always, format, Access, Command, Outcome, Session, Stop};
use crate::chs::{property, Name};
use crate::trace::Trace;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: None, access, when: always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Delete Trace", Access::Enabled, delete_trace),
    cmd("List Traces", Access::Enabled, list_traces),
    cmd("Show Server", Access::Enabled, show_server),
    cmd("Start Trace", Access::Enabled, start_trace),
    cmd("Stop Trace", Access::Enabled, stop_trace),
    cmd("Unregister Server", Access::Enabled, unregister_server),
];

/// GetChoiceSH's longest choice text.
const CHOICE_TEXT: usize = 55;

/// One choice, as GetChoiceSH -d1 takes it: the title and the numbered
/// choices indented three spaces, then "Enter choice number:" with 1
/// already typed.  An empty answer chooses none.
fn choice(s: &mut Session, title: &str, items: &[String]) -> Result<Option<usize>, Stop> {
    let mut text = format!("   {title}\n");
    for (i, it) in items.iter().enumerate() {
        let shown: String = it.chars().take(CHOICE_TEXT).collect();
        text.push_str(&format!("   {:<4}{shown}\n", i + 1));
    }
    s.term.put(&text)?;
    loop {
        let a = s.ask_default("Enter choice number", "1")?;
        if a.is_empty() {
            return Ok(None);
        }
        match a.parse::<usize>() {
            Ok(n) if (1..=items.len()).contains(&n) => return Ok(Some(n - 1)),
            Ok(_) => s.say(&format!("Enter a number between 1 and {}", items.len()))?,
            Err(_) => s.say("Invalid choices")?,
        }
    }
}

/// A trace as a choice: its name, and its comment after a tab.
fn shown(t: &Trace, comment: bool) -> String {
    match (&t.comment, comment) {
        (Some(c), true) => format!("{}\t-- {c}", t.name),
        _ => t.name.clone(),
    }
}

/// The traces started (or stopped), offered with or without comments.
/// StopTrace looks for a started trace's comment in a stopped control
/// file that is not there, so it offers names alone.
fn pick(s: &mut Session, started: bool, none: &str) -> Result<Option<String>, Stop> {
    let v: Vec<Trace> = s.server.traces.list().into_iter().filter(|t| t.started == started).collect();
    if v.is_empty() {
        s.say(none)?;
        return Ok(None);
    }
    let items: Vec<String> = v.iter().map(|t| shown(t, !started)).collect();
    Ok(choice(s, "Select choice", &items)?.map(|i| v[i].name.clone()))
}

fn start_trace(s: &mut Session) -> Outcome {
    let Some(name) = pick(s, false, "   No traces are available to start.")? else { return Ok(()) };
    s.term.put(&format!("Starting {name} ... "))?;
    let _ = s.server.traces.start(&name);
    s.say("done.").map_err(Stop::from)
}

fn stop_trace(s: &mut Session) -> Outcome {
    let Some(name) = pick(s, true, "   No traces are available to stop.")? else { return Ok(()) };
    s.term.put(&format!("Stopping {name} trace ... "))?;
    let _ = s.server.traces.stop(&name);
    s.say("done.").map_err(Stop::from)
}

fn delete_trace(s: &mut Session) -> Outcome {
    let Some(name) = pick(s, false, "   No stopped traces are available to delete.")? else { return Ok(()) };
    s.term.put(&format!("Deleting {name} trace(s) ... "))?;
    let _ = s.server.traces.delete(&name);
    s.say("done.").map_err(Stop::from)
}

/// "Installed Traces:", then each trace `NAME:<tab>started` or
/// `stopped`, with ` -- comment` when it has one.
fn list_traces(s: &mut Session) -> Outcome {
    let mut out = String::from("Installed Traces:\n");
    for t in s.server.traces.list() {
        let state = if t.started { "started" } else { "stopped" };
        out.push_str(&format!("{}:\t{state}", t.name));
        if let Some(c) = &t.comment {
            out.push_str(&format!(" -- {c}"));
        }
        out.push('\n');
    }
    s.term.put(&out).map_err(Stop::from)
}

/// The server's name as SDS writes it in these messages.
fn full_name(s: &Session) -> Name {
    Name::parse(&s.server.name(), &Name::default())
}

/// Register -s: the server's Clearinghouse entry, or that there is none.
fn show_server(s: &mut Session) -> Outcome {
    let me = full_name(s);
    let chs = &s.server.chs;
    let Some(found) = chs.distinguished(&me) else {
        return s.say(&format!("   No Server named {me} is registered.")).map_err(Stop::from);
    };
    let description = chs.retrieve_item(&found, property::CLEARINGHOUSE_SERVICE).ok().and_then(|(_, w)| crate::chs::item_string(&w)).unwrap_or_else(|| s.server.profile(crate::prefix::profile::SERVER, "Server Description"));
    let mut out = format!("Full Name: {found}\nDescription: {description}\n");
    if let Some(a) = chs.retrieve_item(&found, property::ADDRESS_LIST).ok().and_then(|(_, w)| first_address(&w)) {
        out.push_str(&format!("Network Number: {}\n", format::number(u64::from(u32::from_be_bytes(a.0)))));
        out.push_str(&format!("Processor Number: {}\n", format::processor(a.1)));
    }
    let (simple, strong) = match chs.retrieve_item(&found, property::AUTHENTICATION_LEVEL) {
        Ok((_, w)) => (w.first().is_some_and(|&b| b != 0), w.get(1).is_some_and(|&b| b != 0)),
        Err(_) => (false, false),
    };
    let truth = |b: bool| if b { "TRUE" } else { "FALSE" };
    out.push_str(&format!("Simple Authentication Supported: {}\nStrong Authentication Supported: {}\n", truth(simple), truth(strong)));
    s.term.put(&out).map_err(Stop::from)
}

/// The first network and host of an address list item (a count, then
/// two words of network, three of host, one of socket each).
fn first_address(w: &[u16]) -> Option<([u8; 4], [u8; 6])> {
    if w.first().copied().unwrap_or(0) == 0 || w.len() < 7 {
        return None;
    }
    let b: Vec<u8> = w[1..7].iter().flat_map(|x| x.to_be_bytes()).collect();
    Some((b[0..4].try_into().ok()?, b[4..10].try_into().ok()?))
}

/// UnregServer: take the server's object out of the Clearinghouse.
/// SDS also empties the profile's server name and description, so that
/// Register Server asks for them again; Drongo keeps them (its services
/// go by the name), and Register Server or the next service started
/// registers the server again under it.
fn unregister_server(s: &mut Session) -> Outcome {
    let me = full_name(s);
    s.say(&format!("Unregistering {me} "))?;
    s.say("Unregistering the server may affect other XNS services running on this machine.")?;
    if !s.confirm("Confirm?")? {
        return Ok(());
    }
    let text = if s.server.chs.distinguished(&me).is_none() {
        format!("   No Server named  {me} is registered.")
    } else if s.server.chs.delete_object(&me).is_ok() {
        s.server.log("Server", &format!("Server {me} unregistered."));
        format!("Server {me} is unregistered.")
    } else {
        format!("Server {me} unregistering failed.\n(3): Execution failed or clearinghouse problem.")
    };
    s.say(&text).map_err(Stop::from)
}

#[cfg(test)]
mod tests;
