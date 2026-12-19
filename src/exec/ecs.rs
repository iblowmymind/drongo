//! The External Communication Service context (ECS): RS-232-C ports, with
//! the Communication Services prompts and messages of Services 11.  Ports
//! are configured while the service is stopped.  Each port is registered
//! in the Clearinghouse (rs232CPort, rs232CData and the server's address),
//! which is how a workstation's terminal emulation finds it.  Drongo adds
//! one prompt, the host address the port's line reaches.

use super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{self, property, Name};
use crate::ecs::{Port, DATA_BITS, PARITIES, SPEEDS, STOP_BITS, USES};
use crate::server::Run;
use std::sync::atomic::Ordering;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::ExternalCommunication), access, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add RS232C Port", Access::Enabled, add_port),
    cmd("Change RS232C Port", Access::Enabled, change_port),
    cmd("Delete RS232C Port", Access::Enabled, delete_port),
    cmd("Describe RS232C Port", Access::LoggedOn, describe_port),
    cmd("List RS232C Ports", Access::LoggedOn, list_ports),
    cmd("Show RS232C Port Statistics", Access::LoggedOn, show_statistics),
    cmd("Verify Clearinghouse Entries", Access::Enabled, verify),
];

const PORT: &str = "RS232C port";

/// Ports are configured only while the service is stopped.
fn stopped(s: &mut Session) -> Result<bool, Stop> {
    if s.server.state(Service::ExternalCommunication) == Some(Run::Started) {
        s.say("Can't change configuration data file while External Communication Service is running.")?;
        return Ok(false);
    }
    Ok(true)
}

/// A numbered choice; an empty answer keeps `current`, if there is one.
fn pick(s: &mut Session, title: &str, items: &[&str], current: Option<u8>) -> Result<u8, Stop> {
    let items: Vec<String> = items.iter().map(|i| i.to_string()).collect();
    loop {
        match (s.choose(title, &items)?, current) {
            (Some(i), _) => return Ok(i as u8),
            (None, Some(c)) => return Ok(c),
            (None, None) => {}
        }
    }
}

fn yes(s: &mut Session, q: &str) -> Result<bool, Stop> {
    s.confirm(q)
}

fn octal(s: &mut Session, prompt: &str, current: u8) -> Result<u8, Stop> {
    loop {
        let a = s.ask_default(prompt, &format!("{current:o}"))?;
        match u8::from_str_radix(a.trim(), 8) {
            Ok(v) if v < 0o200 => return Ok(v),
            _ => s.say("Please try again.")?,
        }
    }
}

/// The port's settings, asked in the Communication Services order; `was`
/// gives the answers to keep.
fn ask_port(s: &mut Session, was: Option<&Port>) -> Result<Option<Port>, Stop> {
    let name = s.ask_default("Enter RS-232-C port name", was.map_or("", |p| p.name.split(':').next().unwrap_or("")))?;
    if name.is_empty() {
        return Ok(None);
    }
    let name = s.server.qualify(&name);
    if s.server.ecs.port(&name).ok().flatten().is_some() && was.is_none_or(|p| !p.name.eq_ignore_ascii_case(&name)) {
        s.say("Duplicate name.  Try again.")?;
        return Ok(None);
    }
    let description = s.ask_default("Description", was.map_or("", |p| p.description.as_str()))?;
    let usage = pick(s, "Type of use for which port is intended", USES, was.map(|p| p.usage))?;
    pick(s, "Port is connected to", &["a Xerox 8000 Processor"], Some(0))?;
    let line = loop {
        let a = s.ask_default("Enter local port number", &was.map_or(String::new(), |p| p.line.to_string()))?;
        match a.trim().parse::<u16>() {
            Ok(n) if n >= 1 => {
                if s.server.ecs.line_taken(n, was.map(|p| p.name.as_str())).unwrap_or(false) {
                    s.say("There is already an active entry assigned to this RS232C port.")?;
                    return Ok(None);
                }
                break n;
            }
            _ => s.say("Please try again.")?,
        }
    };
    let data_bits = pick(s, "Select number of data bits in each character", DATA_BITS, was.map(|p| p.data_bits))?;
    let parity = pick(s, "Select parity", PARITIES, was.map(|p| p.parity))?;
    let stop_bits = pick(s, "Select number of stop bits in each character", STOP_BITS, was.map(|p| p.stop_bits))?;
    let speed = pick(s, "Select line speed", SPEEDS, was.map(|p| p.speed))?;
    let full_duplex = pick(s, "The equipment connected to this port is", &["full duplex", "half duplex"], was.map(|p| u8::from(!p.full_duplex)))? == 0;
    let flow = if yes(s, "Does equipment support XOn/XOff flow control")? {
        let (on, off) = was.and_then(|p| p.flow).unwrap_or((0o21, 0o23));
        Some((octal(s, "Enter OCTAL value for XOn character", on)?, octal(s, "Enter OCTAL value for XOff character", off)?))
    } else {
        None
    };
    let dce = pick(s, "Should this port behave as a", &["modem (DCE)", "terminal (DTE)"], was.map(|p| u8::from(!p.dce)))? == 0;
    let autodialer = yes(s, "Does this equipment have autodialer hardware")?;
    let access = if yes(s, "Is access control desired")? {
        let g = s.ask_default("Enter the name of the group allowed access to this port", was.map_or("", |p| p.access.as_str()))?;
        if g.is_empty() { String::new() } else { s.server.qualify(&g) }
    } else {
        String::new()
    };
    let auto_its = usage != 0 && yes(s, "Should dial-in users be automatically connected to the local ITS")?;
    let host = s.ask_default("Host address (host:port)", was.map_or("", |p| p.host.as_str()))?;
    Ok(Some(Port { name, description, line, usage, data_bits, parity, stop_bits, speed, full_duplex, flow, dce, autodialer, access, auto_its, host }))
}

fn save(s: &mut Session, was: Option<&str>, p: &Port, done: &str) -> Outcome {
    if !s.confirm(&format!("Confirm this {PORT} information"))? {
        return Ok(());
    }
    if let Err(e) = s.server.ecs.put(was, p) {
        s.say(&e.to_string())?;
        return Ok(());
    }
    if let Some(w) = was.filter(|w| !w.eq_ignore_ascii_case(&p.name)) {
        let _ = s.server.chs.delete_object(&Name::parse(w, &Name::default()));
    }
    if let Err(e) = register(s, p) {
        s.say(&format!("Name could not be updated in Clearinghouse: Clearinghouse reports {}", super::chs::problem(&e)))?;
    }
    s.say(&format!("Done.  {PORT} {} has been {done}.", p.name))?;
    Ok(())
}

/// The port's Clearinghouse entry: rs232CPort (its description), the
/// RS232CData record, and the server's address.
fn register(s: &Session, p: &Port) -> chs::Result<()> {
    let n = Name::parse(&p.name, &Name::default());
    let db = &s.server.chs;
    db.create_organization(&n.organization)?;
    db.create_domain(&n.organization, &n.domain)?;
    if db.distinguished(&n).is_none() {
        db.create_object(&n)?;
    }
    db.set_item(&n, property::RS232C_PORT, &chs::string_item(&p.description))?;
    db.set_item(&n, property::RS232C_DATA, &crate::ecs::data_item(p))?;
    db.set_item(&n, property::ADDRESS_LIST, &crate::xns::address_item(s.server.courier_address()))?;
    Ok(())
}

fn add_port(s: &mut Session) -> Outcome {
    if !stopped(s)? {
        return Ok(());
    }
    loop {
        if let Some(p) = ask_port(s, None)? {
            save(s, None, &p, "added")?;
        }
        if !s.confirm(&format!("Add another {PORT}"))? {
            return Ok(());
        }
    }
}

fn choose_port(s: &mut Session, title: &str) -> Result<Option<Port>, Stop> {
    let ports = s.server.ecs.ports().unwrap_or_default();
    if ports.is_empty() {
        s.say("No RS232C ports found.")?;
        return Ok(None);
    }
    let names: Vec<String> = ports.iter().map(|p| p.name.split(':').next().unwrap_or("").to_string()).collect();
    Ok(s.choose(title, &names)?.map(|i| ports[i].clone()))
}

fn change_port(s: &mut Session) -> Outcome {
    if !stopped(s)? {
        return Ok(());
    }
    let Some(was) = choose_port(s, "Select RS-232-C port to change")? else { return Ok(()) };
    if let Some(p) = ask_port(s, Some(&was))? {
        save(s, Some(&was.name), &p, "changed")?;
    }
    Ok(())
}

fn delete_port(s: &mut Session) -> Outcome {
    if !stopped(s)? {
        return Ok(());
    }
    let Some(p) = choose_port(s, "Choose RS-232-C port to delete")? else { return Ok(()) };
    if !s.confirm("Delete this port")? {
        return Ok(());
    }
    s.say(&format!("Attempting to Delete RS232C Port entry for {} from Clearinghouse.", p.name))?;
    if s.server.chs.delete_object(&Name::parse(&p.name, &Name::default())).is_err() {
        s.say(&format!("You MUST manually delete the entry {} from the Clearinghouse Data.", p.name))?;
    }
    let _ = s.server.ecs.delete(&p.name);
    s.say(&format!("Done.  {PORT} {} has been deleted.", p.name))?;
    Ok(())
}

fn use_text(p: &Port) -> &'static str {
    match p.usage {
        0 => "Asyn OUT",
        1 => "Asyn IN",
        _ => "Asyn IN/OUT",
    }
}

fn list_ports(s: &mut Session) -> Outcome {
    let ports = s.server.ecs.ports().unwrap_or_default();
    if ports.is_empty() {
        s.say("No RS232C ports found.")?;
        return Ok(());
    }
    s.say("Local Ports")?;
    s.say("port   name   owning service type   description")?;
    for p in ports {
        s.say(&format!(" {},  {},  {},  {}", p.line, p.name, use_text(&p), p.description))?;
    }
    Ok(())
}

fn describe_port(s: &mut Session) -> Outcome {
    let Some(p) = choose_port(s, "Which port")? else { return Ok(()) };
    let flow = p.flow.map_or("none".to_string(), |(on, off)| format!("XOff/XOn, XOn: {on:o}, XOff: {off:o}"));
    let lines = [
        format!("Name: {}", p.name),
        format!("Description: {}", p.description),
        format!("Local port: {}", p.line),
        format!("Port use: {}", USES[usize::from(p.usage).min(USES.len() - 1)]),
        format!("Data bits/character: {}", DATA_BITS[usize::from(p.data_bits).min(3)]),
        format!("Parity: {}", PARITIES[usize::from(p.parity).min(2)]),
        format!("Stop bits: {}", STOP_BITS[usize::from(p.stop_bits).min(1)]),
        format!("Line speed: {}", SPEEDS[usize::from(p.speed).min(SPEEDS.len() - 1)]),
        format!("Port duplex: {}", if p.full_duplex { "full duplex" } else { "half duplex" }),
        format!("Echoing: {}", if p.full_duplex { "application" } else { "terminal" }),
        format!("Flow control: {flow}"),
        format!("Port type: {}", if p.dce { "modem (DCE)" } else { "terminal (DTE)" }),
        format!("Autodialer: {}", if p.autodialer { "RS366" } else { "none" }),
        format!("Access control: {}", if p.access.is_empty() { "World" } else { &p.access }),
        format!("Host address: {}", if p.host.is_empty() { "none" } else { &p.host }),
    ];
    s.say(&lines.join("\n"))?;
    Ok(())
}

fn show_statistics(s: &mut Session) -> Outcome {
    let Some(p) = choose_port(s, "Which port")? else { return Ok(()) };
    let st = s.server.ecs.statistics(p.line);
    let n = |c: &std::sync::atomic::AtomicU64| c.load(Ordering::Relaxed);
    let state = if n(&st.in_use) > 0 { "in use" } else { "idle" };
    s.say(&format!(
        "Current state: {state}\nTotal characters sent: {}. Total characters received: {}.\nNumber of connections: {}.\nNumber of denied requests: {}. Dialing failures: 0.",
        n(&st.sent),
        n(&st.received),
        n(&st.connections),
        n(&st.denied)
    ))?;
    Ok(())
}

fn verify(s: &mut Session) -> Outcome {
    let _all = s.confirm("Should all entries be verified?")?;
    for p in s.server.ecs.ports().unwrap_or_default() {
        s.say(&format!("Attempting to update entry for {}, {}.", PORT, p.name))?;
        if let Err(e) = register(s, &p) {
            s.say(&format!("Name could not be updated in Clearinghouse: Clearinghouse reports {}", super::chs::problem(&e)))?;
        }
    }
    s.say("Clearinghouse entry verification complete.")?;
    Ok(())
}

#[cfg(test)]
mod tests;
