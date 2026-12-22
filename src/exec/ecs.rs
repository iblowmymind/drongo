//! The External Communication Service context (ECS): RS-232-C ports, with
//! the Communication Services prompts and messages of Services 11.2
//! (ECServiceConfig).  Ports are configured while the service is stopped;
//! the commands that do so are offered only then.  Each port but those for
//! dial-in only and Siemens 9750 is registered in the Clearinghouse
//! (rs232CPort, rs232CData and the server's address), which is how a
//! workstation's terminal emulation finds it.  Drongo adds two prompts,
//! the addresses the port's line reaches and is called at.

use super::{Access, Command, Context, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::ecs::hosts::Family;
use crate::ecs::Port;
use crate::server::Run;

mod ask;
mod cius;
pub mod hosts;
mod show;
pub mod tcp;

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::ExternalCommunication)), access, when, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Communication Interface Unit", Access::Enabled, stopped, cius::add),
    cmd("Change Communication Interface Unit", Access::Enabled, stopped, cius::change),
    cmd("Delete Communication Interface Unit", Access::Enabled, stopped, cius::delete),
    cmd("List All RS232C Ports", Access::LoggedOn, super::always, show::list_all_ports),
    cmd("List Communication Interface Units", Access::LoggedOn, super::always, cius::list),
    cmd("Add RS232C Port", Access::Enabled, stopped, add_port),
    cmd("Change RS232C Port", Access::Enabled, stopped, change_port),
    cmd("Delete RS232C Port", Access::Enabled, stopped, delete_port),
    cmd("Describe RS232C Port", Access::LoggedOn, super::always, show::describe_port),
    cmd("List RS232C Ports", Access::LoggedOn, super::always, show::list_ports),
    cmd("Show RS232C Port Statistics", Access::LoggedOn, super::always, show::show_statistics),
    cmd("Verify Clearinghouse Entries", Access::Enabled, super::always, verify),
];

const PORT: &str = "RS232C port";

/// The configuration may be changed (ECSOperator entries 7, 10 and 40).
fn stopped(s: &Session) -> bool {
    s.server.state(Service::ExternalCommunication) != Some(Run::Started)
}

/// A numbered choice; an empty answer keeps `current`, if there is one.
fn pick(s: &mut Session, title: &str, items: &[&str], current: Option<u8>) -> Result<u8, Stop> {
    let i = s.choose_default(title, items, current.map(usize::from))?;
    Ok(u8::try_from(i).unwrap_or(u8::MAX))
}

/// A Clearinghouse name's own part.
fn short(name: &str) -> &str {
    name.split(':').next().unwrap_or("")
}

fn not_updated(e: &crate::chs::Error) -> String {
    format!("Name could not be updated in Clearinghouse: Clearinghouse reports {}", super::chs::problem(e))
}

/// Whether the Clearinghouse has a name for something else, which is said:
/// the Name Validation Procedure of Services 11.2 (UpdateCHImpl entry 8).
/// A name it does not have is free, and so is one that is already a
/// `kind` (a property), or nothing yet, at this server's address.
fn appropriated(s: &mut Session, name: &str, kind: u32) -> Result<bool, Stop> {
    use crate::chs::property::ADDRESS_LIST;
    let name = crate::chs::Name::parse(name, &crate::chs::Name::default());
    let Ok((_, properties)) = s.server.chs.properties(&name) else { return Ok(false) };
    let mut kinds = properties.iter().filter(|p| (10000..=19999).contains(*p));
    let same = properties.contains(&kind);
    let why = if kinds.any(|k| *k != kind) {
        if same { "Clearinghouse entry for name is illegal" } else { "Name has been appropriated for another use" }
    } else {
        let here = crate::xns::address_item(s.server.courier_address());
        match s.server.chs.retrieve_item(&name, ADDRESS_LIST) {
            Ok((_, at)) if at != here => "Name has been appropriated for another use",
            _ => return Ok(false),
        }
    };
    s.indented(&format!("Name could not be updated in Clearinghouse: Name Validation Procedure reports {why}"))?;
    Ok(true)
}

fn confirmed(s: &mut Session) -> Result<bool, Stop> {
    s.confirm(&format!("Confirm this {PORT} information"))
}

/// Keep a port and register it; whether it was kept.
fn save(s: &mut Session, was: Option<&str>, p: &Port, done: &str) -> Result<bool, Stop> {
    if s.server.ecs.line_taken(p.line, was).unwrap_or(false) {
        s.indented("There is already an active entry assigned to this RS232C port.")?;
        return Ok(false);
    }
    match s.server.put_port(was, p) {
        Err(e) => {
            s.indented(&e.to_string())?;
            return Ok(false);
        }
        Ok(Err(e)) => s.indented(&not_updated(&e))?,
        Ok(Ok(())) if p.registered() => s.indented("Clearinghouse update complete")?,
        Ok(Ok(())) => {}
    }
    s.say(&format!("Done.  {PORT} {} has been {done}.", short(&p.name)))?;
    Ok(true)
}

/// Add RS232C Port: on No to the confirmation everything is asked again
/// with the answers given.
fn add_port(s: &mut Session) -> Outcome {
    loop {
        let mut answered: Option<Port> = None;
        let p = loop {
            let p = ask::ask_port(s, ask::From { offered: answered.as_ref(), changing: None })?;
            if confirmed(s)? {
                break p;
            }
            answered = Some(p);
        };
        save(s, None, &p, "added")?;
        if !s.confirm(&format!("Add another {PORT}"))? {
            return Ok(());
        }
    }
}

fn choose_port(s: &mut Session, title: &str) -> Result<Option<Port>, Stop> {
    let mut ports = s.server.ecs.ports().unwrap_or_default();
    if ports.is_empty() {
        s.say("None")?;
        return Ok(None);
    }
    let names: Vec<&str> = ports.iter().map(|p| short(&p.name)).collect();
    let i = s.choose_default(title, &names, None)?;
    Ok(Some(ports.swap_remove(i)))
}

/// The names of the hosts reached through a port, each with its kind.
fn hosts_through(s: &Session, port: &str) -> Vec<String> {
    s.server.ecs.hosts_on(port).unwrap_or_default().iter().map(|h| format!("{} Host, {}", h.family.name(), short(&h.name))).collect()
}

/// The hosts that a port going away leaves without one.
fn warn_deleted(s: &mut Session, port: &str) -> Outcome {
    for host in hosts_through(s, port) {
        s.say(&format!("WARNING: {host} should be deleted since it uses this {PORT} for access."))?;
    }
    Ok(())
}

/// Change RS232C Port: No to the confirmation leaves the port as it was.
fn change_port(s: &mut Session) -> Outcome {
    let Some(was) = choose_port(s, "Select RS-232-C port to change")? else { return Ok(()) };
    let p = ask::ask_port(s, ask::From { offered: Some(&was), changing: Some(&was.name) })?;
    if was.usage != p.usage {
        warn_deleted(s, &was.name)?;
    }
    if !confirmed(s)? || !save(s, Some(&was.name), &p, "changed")? {
        return Ok(());
    }
    if was.usage == p.usage && !was.name.eq_ignore_ascii_case(&p.name) {
        for host in hosts_through(s, &was.name) {
            s.say(&format!("WARNING: {host} should be changed since it uses the {PORT} {} for access and that name just changed to {}.", short(&was.name), short(&p.name)))?;
        }
    }
    Ok(())
}

/// Delete RS232C Port: the port chosen goes at once.
fn delete_port(s: &mut Session) -> Outcome {
    let Some(p) = choose_port(s, "Choose RS-232-C port to delete")? else { return Ok(()) };
    warn_deleted(s, &p.name)?;
    s.say(&format!("Attempting to Delete RS232C Port entry for {} from Clearinghouse.", p.name))?;
    if s.server.delete_port(&p.name).is_err() {
        s.say(&format!("You MUST manually delete the entry {} from the Clearinghouse Data.", p.name))?;
    }
    s.say(&format!("Done.  {PORT} {} has been deleted.", short(&p.name))).map_err(Stop::from)
}

/// Verify Clearinghouse Entries (ECSOperatorCommandImpl5): the ports for
/// terminal emulation and IBM 3270, then the IBM 3270 and Siemens 9750
/// hosts; the later families' entries are written only when one is added
/// or changed.  Unless all are to be verified, those are that do not say
/// what they should.
fn verify(s: &mut Session) -> Outcome {
    let all = s.confirm("Should all entries be verified?")?;
    for p in s.server.ecs.ports().unwrap_or_default() {
        if !(p.emulation() || p.family() == Some(Family::Ibm3270)) || (!all && s.server.port_entered(&p)) {
            continue;
        }
        s.say(&format!("Attempting to update entry for {PORT}, {}.", p.name))?;
        if let Ok(Err(e)) = s.server.put_port(Some(&p.name), &p) {
            s.indented(&not_updated(&e))?;
        }
    }
    for f in Family::ALL.into_iter().filter(|f| f.western()) {
        for h in s.server.ecs.hosts(f).unwrap_or_default() {
            let bsc = s.server.ecs.port(&h.port).ok().flatten().is_some_and(|p| p.bsc());
            if !all && s.server.chs.says(&crate::chs::Name::parse(&h.name, &crate::chs::Name::default()), &crate::ecs::hosts::items(&h, bsc, s.server.courier_address())) {
                continue;
            }
            s.say(&format!("Attempting to update entry for {} Host, {}.", f.name(), h.name))?;
            if let Err(e) = crate::ecs::hosts::register(&s.server.chs, &h, bsc, s.server.courier_address()) {
                s.indented(&not_updated(&e))?;
            }
        }
    }
    if let Ok(Some(e)) = s.server.ecs.tcp_entry() {
        s.say(&format!("Attempting to update entry for TCP-IP Services, {}.", e.name))?;
        if let Err(why) = s.server.put_tcp_entry(&e) {
            s.say(&why)?;
        }
    }
    s.say("Clearinghouse entry verification complete.").map_err(Stop::from)
}

#[cfg(test)]
mod tests;
