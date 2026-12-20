//! The 850/860 Gateway Service context (GWS), with the commands of the
//! Services 10.0 booklet (610E02830) and the 1988 Maintenance Guide
//! (chapter 14): Add, Change, Delete and List Configuration, Start and
//! Stop.  No GWS code survives to check against.  Drongo adds one
//! question to Add/Change Configuration: the line address
//! (`Enter line address (host:port):`), since its port is a TCP
//! connection.

use super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::gws::{Config, Stats, SPEEDS};
use crate::rbs::Duplex;
use crate::server::Run;

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::Gateway), access, when, run }
}

fn started(s: &Session) -> bool {
    s.server.state(Service::Gateway) == Some(Run::Started)
}

fn stopped(s: &Session) -> bool {
    s.server.state(Service::Gateway) == Some(Run::Stopped)
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Configuration", Access::Enabled, started, add_configuration),
    cmd("Change Configuration", Access::Enabled, started, change_configuration),
    cmd("Delete Configuration", Access::Enabled, started, delete_configuration),
    cmd("List Configuration", Access::Enabled, started, list_configuration),
    cmd("Start", Access::Enabled, stopped, start),
    cmd("Stop", Access::Enabled, started, stop),
];

fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

fn needed(s: &mut Session, prompt: &str, cur: &str) -> Result<String, Stop> {
    loop {
        let t = s.ask_default(prompt, cur)?.trim().to_string();
        if !t.is_empty() {
            return Ok(t);
        }
    }
}

fn menu(s: &mut Session, title: &str, labels: &[&str], cur: Option<usize>) -> Result<usize, Stop> {
    let items: Vec<String> = labels.iter().map(|l| (*l).to_string()).collect();
    loop {
        if let Some(i) = s.choose(title, &items)? {
            return Ok(i);
        }
        if let Some(c) = cur {
            return Ok(c);
        }
    }
}

/// The configuration questions; Change offers the current values.
fn ask(s: &mut Session, cur: Option<&Config>) -> Result<Config, Stop> {
    let (d, o) = s.server.domain();
    let gws = crate::chs::Name::parse(&gws_name(&s.server), &Name::new("", &d, &o));
    let clerk = cur.map(|c| Name::parse(&c.clerk, &Name::default()));
    let object = needed(s, "Enter mail clerk name", clerk.as_ref().map_or("", |c| c.object.as_str()))?;
    let domain = needed(s, "Enter mail clerk domain", clerk.as_ref().map_or(gws.domain.as_str(), |c| c.domain.as_str()))?;
    let organization = needed(s, "Enter mail clerk organization", clerk.as_ref().map_or(gws.organization.as_str(), |c| c.organization.as_str()))?;
    let duplex = Duplex::at(menu(s, "The equipment connected to this port is", Duplex::LABELS, cur.map(|c| c.duplex.index()))?).unwrap_or_default();
    let speed = menu(s, "Select line speed", SPEEDS, cur.map(|c| c.speed))?;
    let address = loop {
        let a = needed(s, "Enter line address (host:port)", cur.map_or("", |c| c.address.as_str()))?;
        if crate::rbs::run::dial_address(&a).is_some() {
            break a;
        }
        s.say("Please try again.")?;
    };
    Ok(Config { clerk: format!("{object}:{domain}:{organization}"), duplex, speed, address })
}

fn add_configuration(s: &mut Session) -> Outcome {
    if s.server.gws.config().is_some() || s.server.rbs.port().is_some() {
        return say(s, "There is already an active entry assigned to this RS-232C port.");
    }
    let c = ask(s, None)?;
    if let Err(e) = s.server.gws.set_config(Some(&c)) {
        return say(s, &format!("Failed: {e}"));
    }
    say(s, "Done.")
}

fn change_configuration(s: &mut Session) -> Outcome {
    let cur = s.server.gws.config();
    let c = ask(s, cur.as_ref())?;
    if let Err(e) = s.server.gws.set_config(Some(&c)) {
        return say(s, &format!("Failed: {e}"));
    }
    say(s, "Done.")
}

fn delete_configuration(s: &mut Session) -> Outcome {
    if let Err(e) = s.server.gws.set_config(None) {
        return say(s, &format!("Failed: {e}"));
    }
    say(s, "Done.")
}

/// List Configuration's screen.
pub fn configuration_text(c: Option<&Config>, state: crate::gws::LineState, stats: &Stats) -> String {
    let mut t = String::new();
    if let Some(c) = c {
        t.push_str(&format!("Local port: 0, Line speed: {}, Port duplex: {}.\n", SPEEDS[c.speed.min(SPEEDS.len() - 1)], c.duplex.label()));
        t.push_str(&format!("This Gateway Service is using Mail Clerk {}\n", c.clerk));
        t.push_str(&format!("Line address: {}\n", c.address));
    }
    t.push_str(&format!("The RS232C port {}\n", state.words()));
    for (n, what) in stats.lines() {
        if n != 0 || Stats::always(what) {
            t.push_str(&format!("{n} {what}\n"));
        }
    }
    t
}

fn list_configuration(s: &mut Session) -> Outcome {
    let t = configuration_text(s.server.gws.config().as_ref(), s.server.gws.state(), &s.server.gws.stats());
    s.term.put(&t).map_err(Stop::from)?;
    say(s, "Done.")
}

/// The name the GWS goes by: its own, else the server's.
pub fn gws_name(server: &crate::server::Server) -> String {
    server.gws.name().map_or_else(|| server.name(), |(n, _)| n)
}

/// Register the GWS in the Clearinghouse; true if the entry was made.
pub fn register(server: &crate::server::Server, name: &Name, description: &str) -> crate::chs::Result<bool> {
    let db = &server.chs;
    let created = db.distinguished(name).is_none();
    if created {
        db.create_object(name)?;
    }
    db.set_item(name, property::ADDRESS_LIST, &crate::xns::address_item(server.courier_address()))?;
    db.set_item(name, property::GATEWAY_SERVICE, &crate::chs::string_item(description))?;
    Ok(created)
}

/// The start screens: the first time, the service's name and
/// description; then the Clearinghouse entry validated.
pub fn on_start(s: &mut Session) -> Outcome {
    say(s, "Gateway Service is starting")?;
    let (name, description) = match s.server.gws.name() {
        Some((n, d)) => (Name::parse(&n, &Name::default()), d),
        None => {
            let (d, o) = s.server.domain();
            say(s, "Service name and description unknown.")?;
            loop {
                let typed = s.ask("Enter service name")?;
                let n = Name::parse(typed.trim(), &Name::new("", &d, &o));
                if n.object.is_empty() {
                    continue;
                }
                let description = s.ask("Enter service description")?.trim().to_string();
                if s.confirm("Confirm")? {
                    if let Err(e) = s.server.gws.set_name(&n.to_string(), &description) {
                        return say(s, &format!("Failed: {e}"));
                    }
                    break (n, description);
                }
            }
        }
    };
    say(s, &format!("Validating Clearinghouse entry for {name}"))?;
    match register(&s.server, &name, &description) {
        Ok(created) => {
            if created {
                say(s, "A new Clearinghouse entry was created.")?;
            }
        }
        Err(e) => return say(s, &super::chs::problem(&e)),
    }
    say(s, "Done.")?;
    s.server.gws.start(&s.server);
    say(s, "Gateway Service is started.")
}

fn start(s: &mut Session) -> Outcome {
    if let Err(e) = s.server.start_service(Service::Gateway) {
        return say(s, super::commands::refusal(e));
    }
    on_start(s)
}

fn stop(s: &mut Session) -> Outcome {
    // Either answer stops it now: Drongo has no activity to wait for but
    // the call in progress, which ends.
    let _ = s.confirm("Disconnect active users?")?;
    if let Err(e) = s.server.stop_service(Service::Gateway) {
        return say(s, super::commands::refusal(e));
    }
    s.server.gws.stop(true);
    say(s, "Done.")?;
    say(s, "GWS:Gateway Service is stopped.")
}

#[cfg(test)]
mod tests;
