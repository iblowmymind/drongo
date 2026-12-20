//! The External Communication Service context (ECS): RS-232-C ports, with
//! the Communication Services prompts and messages of Services 11.  Ports
//! are configured while the service is stopped.  Each port is registered
//! in the Clearinghouse (rs232CPort, rs232CData and the server's address),
//! which is how a workstation's terminal emulation finds it.  Drongo adds
//! one prompt, the host address the port's line reaches.

use super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::ecs::{Ciu, Port, CIU_PORTS, DATA_BITS, PARITIES, SPEEDS, STOP_BITS, USES};
use crate::server::Run;
use std::sync::atomic::Ordering;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::ExternalCommunication), access, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Communication Interface Unit", Access::Enabled, add_ciu),
    cmd("Change Communication Interface Unit", Access::Enabled, change_ciu),
    cmd("Delete Any RS232C Port", Access::Enabled, delete_any_port),
    cmd("Delete Communication Interface Unit", Access::Enabled, delete_ciu),
    cmd("List All RS232C Ports", Access::LoggedOn, list_all_ports),
    cmd("List Communication Interface Units", Access::LoggedOn, list_cius),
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
    let i = s.choose_default(title, items, current.map(usize::from))?;
    Ok(u8::try_from(i).unwrap_or(u8::MAX))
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
    let cius = s.server.ecs.cius().unwrap_or_default();
    let was_ciu = was.and_then(|p| s.server.ecs.ciu_of(p.line));
    let connected: &[&str] = if cius.is_empty() { &["a Xerox 8000 Processor"] } else { &["a Xerox 8000 Processor", "a Xerox 873 Communication Interface unit"] };
    let on_ciu = pick(s, "Port is connected to", connected, Some(u8::from(was_ciu.is_some())))?;
    let line = if on_ciu == 1 {
        let names: Vec<&str> = cius.iter().map(|c| c.name.split(':').next().unwrap_or("")).collect();
        let current = was_ciu.as_ref().and_then(|w| cius.iter().position(|c| c.number == w.number)).map(|i| i as u8);
        let ciu = &cius[usize::from(pick(s, "Select 873 Communication Interface unit that controls the port", &names, current)?)];
        let slots = &CIU_PORTS[..if ciu.boards == 2 { 8 } else { 4 }];
        let current = was.and_then(|p| crate::ecs::ciu_slot(p.line)).filter(|(n, _)| *n == ciu.number).map(|(_, slot)| slot);
        let slot = pick(s, "Select port number", slots, current)?;
        let n = ciu.line(slot);
        if s.server.ecs.line_taken(n, was.map(|p| p.name.as_str())).unwrap_or(false) {
            s.say("There is already an active entry assigned to this RS232C port.")?;
            return Ok(None);
        }
        n
    } else {
        loop {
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
        }
    };
    let base = was.cloned().unwrap_or_default();
    let mut p = Port { name, description, line, usage, ..base };
    if crate::ecs::hosts::Family::of_use(usage).is_some() {
        ask_synchronous(s, &mut p, was)?;
    } else {
        ask_asynchronous(s, &mut p, was)?;
    }
    Ok(Some(p))
}

/// An asynchronous port's line, flow control, dialer and access.
fn ask_asynchronous(s: &mut Session, p: &mut Port, was: Option<&Port>) -> Result<(), Stop> {
    let usage = p.usage;
    p.data_bits = pick(s, "Select number of data bits in each character", DATA_BITS, was.map(|p| p.data_bits))?;
    p.parity = pick(s, "Select parity", PARITIES, was.map(|p| p.parity))?;
    p.stop_bits = pick(s, "Select number of stop bits in each character", STOP_BITS, was.map(|p| p.stop_bits))?;
    p.speed = pick(s, "Select line speed", SPEEDS, was.map(|p| p.speed))?;
    p.full_duplex = pick(s, "The equipment connected to this port is", &["full duplex", "half duplex"], was.map(|p| u8::from(!p.full_duplex)))? == 0;
    p.flow = if yes(s, "Does equipment support XOn/XOff flow control")? {
        let (on, off) = was.and_then(|p| p.flow).unwrap_or((0o21, 0o23));
        Some((octal(s, "Enter OCTAL value for XOn character", on)?, octal(s, "Enter OCTAL value for XOff character", off)?))
    } else {
        None
    };
    p.dce = pick(s, "Should this port behave as a", &["modem (DCE)", "terminal (DTE)"], was.map(|p| u8::from(!p.dce)))? == 0;
    p.autodialer = yes(s, "Does this equipment have autodialer hardware")?;
    p.access = if yes(s, "Is access control desired")? {
        let g = s.ask_default("Enter the name of the group allowed access to this port", was.map_or("", |p| p.access.as_str()))?;
        if g.is_empty() { String::new() } else { s.server.qualify(&g) }
    } else {
        String::new()
    };
    p.auto_its = usage != 0 && yes(s, "Should dial-in users be automatically connected to the local ITS")?;
    // Drongo's: where the line goes, and where dial-in callers come in.
    p.host = if usage != 1 { s.ask_default("Host address (host:port)", was.map_or("", |p| p.host.as_str()))? } else { String::new() };
    p.dial_in = if usage != 0 { s.ask_default("Dial-in address (host:port)", was.map_or("", |p| p.dial_in.as_str()))? } else { String::new() };
    Ok(())
}

/// A host emulation port's synchronous line, as the booklet's IBM 3270
/// SNA and BSC screens ask it: SDLC lines may dial and say their
/// encoding and idling; a BSC line is a leased one.  The hosts it reaches
/// are added with Add ... Host.
fn ask_synchronous(s: &mut Session, p: &mut Port, was: Option<&Port>) -> Result<(), Stop> {
    let bits = p.usage != crate::ecs::BSC;
    p.autodialer = bits && yes(s, "Does this equipment have autodialer hardware")?;
    if bits {
        p.nrzi = pick(s, "The equipment connected to this port encodes data using", &["nrz", "nrzi"], was.map(|p| u8::from(p.nrzi)))? == 1;
        p.idle_flags = pick(s, "The equipment connected to this port idles using", &["marks", "flags"], was.map(|p| u8::from(p.idle_flags)))? == 1;
    }
    // A CIU's SNA ports are full duplex only.
    p.full_duplex = (bits && crate::ecs::ciu_slot(p.line).is_some()) || pick(s, "The equipment connected to this port is", &["full duplex", "half duplex"], was.map(|p| u8::from(!p.full_duplex)))? == 0;
    p.speed = pick(s, "Select line speed", SPEEDS, was.map(|p| p.speed))?;
    (p.flow, p.dce, p.access, p.auto_its, p.host, p.dial_in) = (None, false, String::new(), false, String::new(), String::new());
    Ok(())
}

fn save(s: &mut Session, was: Option<&str>, p: &Port, done: &str) -> Outcome {
    if !s.confirm(&format!("Confirm this {PORT} information"))? {
        return Ok(());
    }
    match s.server.put_port(was, p) {
        Err(e) => {
            s.say(&e.to_string())?;
            return Ok(());
        }
        Ok(Err(e)) => s.say(&format!("Name could not be updated in Clearinghouse: Clearinghouse reports {}", super::chs::problem(&e)))?,
        Ok(Ok(())) => {}
    }
    s.say(&format!("Done.  {PORT} {} has been {done}.", p.name))?;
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
    if s.server.delete_port(&p.name).is_err() {
        s.say(&format!("You MUST manually delete the entry {} from the Clearinghouse Data.", p.name))?;
    }
    s.say(&format!("Done.  {PORT} {} has been deleted.", p.name))?;
    Ok(())
}

fn use_text(p: &Port) -> &'static str {
    match p.usage {
        0 => "Asyn OUT",
        1 => "Asyn IN",
        2 => "Asyn IN/OUT",
        3 | 4 => "IBM3270",
        5 => "Siemens9750",
        6 => "Fujitsu6650",
        7 => "Hitachi560",
        8 => "Nec6300",
        9 => "Univac50",
        _ => "Unknown",
    }
}

/// A port's number as listings give it: the local line, or the CIU
/// port (A1 .. B4).
fn port_label(p: &Port) -> String {
    match crate::ecs::ciu_slot(p.line) {
        Some((_, slot)) => CIU_PORTS[usize::from(slot)].to_string(),
        None => p.line.to_string(),
    }
}

fn list_ports(s: &mut Session) -> Outcome {
    let ports = s.server.ecs.ports().unwrap_or_default();
    if ports.is_empty() {
        s.say("No RS232C ports found.")?;
        return Ok(());
    }
    let (local, on_cius): (Vec<&Port>, Vec<&Port>) = ports.iter().partition(|p| crate::ecs::ciu_slot(p.line).is_none());
    if !local.is_empty() {
        s.say("Local Ports")?;
        s.say("port   name   owning service type   description")?;
        for p in local {
            s.say(&format!(" {},  {},  {},  {}", port_label(p), p.name, use_text(p), p.description))?;
        }
    }
    for c in s.server.ecs.cius().unwrap_or_default() {
        let mine: Vec<&&Port> = on_cius.iter().filter(|p| crate::ecs::ciu_slot(p.line).is_some_and(|(n, _)| n == c.number)).collect();
        if mine.is_empty() {
            continue;
        }
        s.say(&format!("Ports on CIU: {}", c.name))?;
        s.say("port   name   owning service type   description")?;
        for p in mine {
            s.say(&format!(" {},  {},  {},  {}", port_label(p), p.name, use_text(p), p.description))?;
        }
    }
    Ok(())
}

/// List All RS232C Ports: every port the Clearinghouse knows in this
/// server's domain, whichever service owns it.
fn list_all_ports(s: &mut Session) -> Outcome {
    let all = registered_ports(s);
    if all.is_empty() {
        return s.say("No RS232C ports found.").map_err(Stop::from);
    }
    s.say("port   name   owning service type   description")?;
    for (name, line, description) in all {
        let line = match crate::ecs::ciu_slot(line) {
            Some((_, slot)) => CIU_PORTS[usize::from(slot)].to_string(),
            None => line.to_string(),
        };
        let usage = s.server.ecs.port(&name).ok().flatten().map_or("Unknown", |p| use_text(&p));
        s.say(&format!(" {line},  {name},  {usage},  {description}"))?;
    }
    Ok(())
}

/// The RS-232-C ports registered in this server's domain: name, line
/// and description.
fn registered_ports(s: &Session) -> Vec<(String, u16, String)> {
    let (d, o) = s.server.domain();
    let chs = &s.server.chs;
    chs.list_objects(&crate::chs::Name::new("*", &d, &o), crate::chs::property::RS232C_PORT)
        .unwrap_or_default()
        .into_iter()
        .map(|obj| {
            let n = crate::chs::Name::new(&obj, &d, &o);
            let description = chs.retrieve_item(&n, crate::chs::property::RS232C_PORT).ok().and_then(|(_, i)| crate::chs::item_string(&i)).unwrap_or_default();
            // RS232CData: cIUPort, owningClientType, preemptionAllowed, lineNumber.
            let line = chs.retrieve_item(&n, crate::chs::property::RS232C_DATA).ok().and_then(|(_, i)| i.get(3).copied()).unwrap_or(0);
            (format!("{obj}:{d}:{o}"), line, description)
        })
        .collect()
}

/// Delete Any RS232C Port: a port of this service, or any other's
/// Clearinghouse entry.
fn delete_any_port(s: &mut Session) -> Outcome {
    let all = registered_ports(s);
    if all.is_empty() {
        return s.say("No RS232C ports found.").map_err(Stop::from);
    }
    let names: Vec<String> = all.iter().map(|(n, _, _)| n.split(':').next().unwrap_or("").to_string()).collect();
    let Some(i) = s.choose("Choose RS-232-C port to delete", &names)? else { return Ok(()) };
    let (name, line, _) = &all[i];
    let mine = s.server.ecs.port(name).ok().flatten();
    if mine.is_some() && crate::ecs::ciu_slot(*line).is_some() && s.server.state(Service::ExternalCommunication) == Some(Run::Started) {
        return s.say("CIU ports cannot be deleted when ECS is started.  Stop ECS and try again.").map_err(Stop::from);
    }
    if mine.is_some() && !stopped(s)? {
        return Ok(());
    }
    if !s.confirm("Delete this port")? {
        return Ok(());
    }
    s.say(&format!("Attempting to Delete RS232C Port entry for {name} from Clearinghouse."))?;
    let r = if mine.is_some() { s.server.delete_port(name) } else { s.server.chs.delete_object(&crate::chs::Name::parse(name, &crate::chs::Name::default())).map(|_| ()) };
    if r.is_err() {
        s.say(&format!("You MUST manually delete the entry {name} from the Clearinghouse Data."))?;
    }
    s.say(&format!("Done.  {PORT} {name} has been deleted.")).map_err(Stop::from)
}

const CIU: &str = "Communication Interface Unit";

fn ask_ciu(s: &mut Session, was: Option<&Ciu>) -> Result<Option<Ciu>, Stop> {
    let name = s.ask_default("Name", was.map_or("", |c| c.name.split(':').next().unwrap_or("")))?;
    if name.is_empty() {
        return Ok(None);
    }
    let name = s.server.qualify(&name);
    if s.server.chs.lookup(&crate::chs::Name::parse(&name, &crate::chs::Name::default())).is_ok() && was.is_none_or(|c| !c.name.eq_ignore_ascii_case(&name)) {
        s.say("Duplicate name.  Try again.")?;
        return Ok(None);
    }
    let description = s.ask_default("Description", was.map_or("", |c| c.description.as_str()))?;
    let boards = pick(s, "Type of Communication Interface Unit", &["One Board", "Two Board"], was.map(|c| c.boards.saturating_sub(1)))? + 1;
    if was.is_some_and(|c| c.boards == 2) && boards == 1 {
        s.say("Warning,  RS232C ports, if any, assigned to board B will be ignored.")?;
    }
    let processor = loop {
        let a = s.ask_default("Processor number of Communication Interface Unit", was.map_or("", |c| c.processor.as_str()))?;
        if crate::prefix::profile::parse_processor(&a).is_some() {
            break a;
        }
        s.say("Please try again.")?;
    };
    let inactive = was.is_some() && s.confirm("Should this and all ports on this CIU be marked inactive")?;
    Ok(Some(Ciu { name, description, number: was.map_or(0, |c| c.number), boards, processor, inactive }))
}

fn save_ciu(s: &mut Session, was: Option<&str>, c: &Ciu, done: &str) -> Outcome {
    if !s.confirm(&format!("Confirm this {CIU} information"))? {
        return Ok(());
    }
    match s.server.put_ciu(was, c) {
        Err(e) => return s.say(&e.to_string()).map_err(Stop::from),
        Ok(Err(e)) => s.say(&format!("Name could not be updated in Clearinghouse: Clearinghouse reports {}", super::chs::problem(&e)))?,
        Ok(Ok(())) => {}
    }
    s.say(&format!("Done.  {CIU} {} has been {done}.", c.name)).map_err(Stop::from)
}

fn add_ciu(s: &mut Session) -> Outcome {
    if !stopped(s)? {
        return Ok(());
    }
    loop {
        if let Some(c) = ask_ciu(s, None)? {
            save_ciu(s, None, &c, "added")?;
        }
        if !s.confirm(&format!("Add another {CIU}"))? {
            return Ok(());
        }
    }
}

fn choose_ciu(s: &mut Session, title: &str) -> Result<Option<Ciu>, Stop> {
    let cius = s.server.ecs.cius().unwrap_or_default();
    if cius.is_empty() {
        s.say("No Communication Interface Units found.")?;
        return Ok(None);
    }
    let names: Vec<String> = cius.iter().map(|c| c.name.split(':').next().unwrap_or("").to_string()).collect();
    Ok(s.choose(title, &names)?.map(|i| cius[i].clone()))
}

fn change_ciu(s: &mut Session) -> Outcome {
    if !stopped(s)? {
        return Ok(());
    }
    let Some(was) = choose_ciu(s, "Choose Communication Interface Unit to change")? else { return Ok(()) };
    if let Some(c) = ask_ciu(s, Some(&was))? {
        save_ciu(s, Some(&was.name), &c, "changed")?;
    }
    Ok(())
}

fn delete_ciu(s: &mut Session) -> Outcome {
    if !stopped(s)? {
        return Ok(());
    }
    let Some(c) = choose_ciu(s, "Choose Communication Interface Unit to delete")? else { return Ok(()) };
    if s.server.ecs.ports().unwrap_or_default().iter().any(|p| crate::ecs::ciu_slot(p.line).is_some_and(|(n, _)| n == c.number)) {
        return s.say(&format!("Delete all RS232C ports assigned to {} before deleting Communication Interface Unit.", c.name)).map_err(Stop::from);
    }
    if !s.confirm("Are you sure?")? {
        return Ok(());
    }
    let _ = s.server.ecs.delete_ciu(&c.name);
    let _ = s.server.chs.delete_object(&crate::chs::Name::parse(&c.name, &crate::chs::Name::default()));
    s.say(&format!("Done.  {CIU} {} has been deleted.", c.name)).map_err(Stop::from)
}

fn list_cius(s: &mut Session) -> Outcome {
    let cius = s.server.ecs.cius().unwrap_or_default();
    if cius.is_empty() {
        return s.say("No Communication Interface Units found.").map_err(Stop::from);
    }
    let net = super::format::number(u64::from(u32::from_be_bytes(s.server.here().net)));
    for c in cius {
        let processor = crate::prefix::profile::parse_processor(&c.processor).map_or_else(|| c.processor.clone(), super::format::processor);
        s.say(&format!(" {}  Net {net}, Processor {processor}, {}", c.name, c.description))?;
    }
    Ok(())
}

fn describe_port(s: &mut Session) -> Outcome {
    let Some(p) = choose_port(s, "Which port")? else { return Ok(()) };
    let flow = p.flow.map_or("none".to_string(), |(on, off)| format!("XOff/XOn, XOn: {on:o}, XOff: {off:o}"));
    let mut lines = vec![
        format!("Name: {}", p.name),
        format!("Description: {}", p.description),
        match s.server.ecs.ciu_of(p.line) {
            Some(c) => format!("CIU port: {} {}", c.name, port_label(&p)),
            None => format!("Local port: {}", p.line),
        },
        format!("Port use: {}", USES[usize::from(p.usage).min(USES.len() - 1)]),
    ];
    if p.family().is_some() {
        lines.extend([
            format!("Line speed: {}", SPEEDS[usize::from(p.speed).min(SPEEDS.len() - 1)]),
            format!("Port duplex: {}", if p.full_duplex { "full duplex" } else { "half duplex" }),
        ]);
        if p.bit_synchronous() {
            lines.extend([
                format!("Encoding: {}", if p.nrzi { "nrzi" } else { "nrz" }),
                format!("Idles using: {}", if p.idle_flags { "flags" } else { "marks" }),
                format!("Autodialer: {}", if p.autodialer { "RS366" } else { "none" }),
            ]);
        }
        let hosts = s.server.ecs.hosts_on(&p.name).unwrap_or_default();
        let names: Vec<&str> = hosts.iter().map(|h| h.name.split(':').next().unwrap_or("")).collect();
        lines.push(format!("Hosts: {}", if names.is_empty() { "none".to_string() } else { names.join(", ") }));
        // A Siemens port's default host, controller by controller, as
        // Services' Describe gives it (ECSOperatorCommandImpl3 entry 8).
        let default = s.server.ecs.default_host(&p.name, crate::ecs::hosts::Family::Siemens9750).ok().flatten();
        if let Some(h) = default.and_then(|d| hosts.iter().find(|h| h.name.eq_ignore_ascii_case(&d))) {
            let n = crate::chs::Name::parse(&h.name, &crate::chs::Name::default());
            for c in &h.controllers {
                lines.extend(hosts::siemens_controller(c, h, &n));
            }
        }
    } else {
        lines.extend([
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
            format!("Dial-in address: {}", if p.dial_in.is_empty() { "none" } else { &p.dial_in }),
        ]);
    }
    s.say(&lines.join("\n"))?;
    Ok(())
}

/// Show RS232C Port Statistics (Services 11.2 ECServiceConfig): the
/// ports for asynchronous use and host emulation, with "All ports" after
/// them; an asynchronous port's session and since-boot statistics, a host
/// port's controller and device statistics.
fn show_statistics(s: &mut Session) -> Outcome {
    let ports: Vec<Port> = s.server.ecs.ports().unwrap_or_default().into_iter().filter(|p| p.emulation() || p.dial_in() || p.family().is_some()).collect();
    if ports.is_empty() {
        s.say("No RS232C ports found.")?;
        return Ok(());
    }
    let mut names: Vec<String> = ports.iter().map(|p| p.name.split(':').next().unwrap_or("").to_string()).collect();
    names.push("All ports".to_string());
    let Some(i) = s.choose("Which port", &names)? else { return Ok(()) };
    let all = i == ports.len();
    let now = crate::time::DateTime::now().unix_seconds();
    for p in ports.iter().enumerate().filter(|(n, _)| all || *n == i).map(|(_, p)| p) {
        let mut lines = Vec::new();
        // Drongo's words for the port's header (Services' are not known).
        if all || p.family().is_some() {
            lines.push(format!("Name: {}", p.name));
        }
        lines.extend(match p.family() {
            Some(f) => host_statistics(s, p, f, now),
            None => line_statistics(s, p, now),
        });
        s.say(&lines.join("\n"))?;
    }
    Ok(())
}

/// Whole minutes in `seconds`, with " minute" or " minutes".
fn minutes(seconds: i64) -> String {
    let m = seconds.max(0) / 60;
    format!("{m}{}", if m == 1 { " minute" } else { " minutes" })
}

/// An asynchronous port: its state, its present or last session, then
/// its use since the server started.  A Drongo line has no parity
/// errors, and "Percent utilized" is the connect time's share of the time
/// since boot (Drongo's reading).
fn line_statistics(s: &Session, p: &Port, now: i64) -> Vec<String> {
    let st = s.server.ecs.statistics(p.line);
    let n = |c: &std::sync::atomic::AtomicU64| c.load(Ordering::Relaxed);
    let listening = p.dial_in() && !p.dial_in.is_empty() && s.server.state(Service::ExternalCommunication) == Some(Run::Started);
    let state = match n(&st.in_use) {
        0 if listening => "listening",
        0 => "idle",
        _ => "in use",
    };
    let mut lines = vec![format!("Current state: {state}")];
    let session = st.session.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let current = session.as_ref().filter(|x| x.end.is_none()).map_or(0, |x| now - x.start);
    match session {
        None => lines.push("No session statistics available.".to_string()),
        Some(x) => {
            let user = if x.user.is_empty() { "no user" } else { &x.user };
            let (sent, received) = x.at_end.unwrap_or((n(&st.sent), n(&st.received)));
            lines.push(format!("User: {user}. Session Length: {}", minutes(x.end.unwrap_or(now) - x.start)));
            lines.push(format!("Total characters sent: {}. Total characters received: {}.", sent - x.at_start.0, received - x.at_start.1));
            lines.push("Parity errors: 0. Percentage of characters with parity error: 0%.".to_string());
        }
    }
    let c = *st.connect.lock().unwrap_or_else(|p| p.into_inner());
    let up = (now - s.server.started).max(1);
    let used = i64::try_from(c.total).unwrap_or(i64::MAX).saturating_add(current);
    lines.push(format!("Since boot: Total time: {}. Number of connections: {}. Percent utilized: {}%", minutes(up), n(&st.connections), (used * 100 / up).min(100)));
    let secs = |t: u64| minutes(i64::try_from(t).unwrap_or(i64::MAX));
    lines.push(format!("Connect time: Total: {}. Minimum: {}. Maximum: {}.", secs(c.total), secs(c.min.unwrap_or(0)), secs(c.max)));
    lines.push(format!("Total characters sent: {}. Total characters received: {}.", n(&st.sent), n(&st.received)));
    lines.push("Parity errors: 0. Percentage of characters with parity error: 0%.".to_string());
    lines
}

/// A host emulation port, as Services gives an SNA, BSC or Siemens line:
/// the controller's time since the emulation started, its users (out of
/// 8 devices, in Services' integer arithmetic) and errors (none on a
/// Drongo line), then each device used since the server started.  Only
/// while the family's emulation runs.
fn host_statistics(s: &Session, p: &Port, f: crate::ecs::hosts::Family, now: i64) -> Vec<String> {
    if s.server.state(Service::ExternalCommunication) != Some(Run::Started) || !s.server.ecs.emulating(f) {
        return vec!["No statistics available.".to_string()];
    }
    let sessions = s.server.ecs.sessions(f);
    let devices: Vec<(u16, crate::ecs::hosts::Device)> = s.server.ecs.hosts_on(&p.name).unwrap_or_default().iter().filter(|h| h.family == f).flat_map(|h| sessions.devices(&h.name)).collect();
    let users = devices.iter().filter(|(_, d)| d.end.is_none()).count();
    let since = sessions.started().unwrap_or(s.server.started);
    let mut lines = vec![
        format!("Controller: Total time: {}. Current number of users: {users}. Percent utilized: {}%", minutes(now - since), users * 1000 / 80),
        "Errors: 0, Percent transmission errors 0%.".to_string(),
    ];
    for (address, d) in devices {
        // An idle device's user has gone.
        let (user, state) = match d.end {
            None if !d.user.is_empty() => (d.user.as_str(), "in use"),
            None => ("no user", "in use"),
            Some(_) => ("no user", "idle"),
        };
        lines.push(format!("Device {address}: Display. User: {user}. Current state: {state}"));
        lines.push(format!("Total session time: {}. Number of busy rejects: {}", minutes(d.end.unwrap_or(now) - d.start), d.busy_rejects));
    }
    lines
}

fn verify(s: &mut Session) -> Outcome {
    let _all = s.confirm("Should all entries be verified?")?;
    for p in s.server.ecs.ports().unwrap_or_default() {
        s.say(&format!("Attempting to update entry for {}, {}.", PORT, p.name))?;
        if let Ok(Err(e)) = s.server.put_port(Some(&p.name), &p) {
            s.say(&format!("Name could not be updated in Clearinghouse: Clearinghouse reports {}", super::chs::problem(&e)))?;
        }
    }
    for f in crate::ecs::hosts::Family::ALL {
        // Services verifies the IBM and Siemens hosts only
        // (ECSOperatorCommandImpl5 entries 5 and 7); the later families'
        // entries are written only when a host is added or changed.
        for h in s.server.ecs.hosts(f).unwrap_or_default().into_iter().filter(|_| f.western()) {
            s.say(&format!("Attempting to update entry for {} Host, {}.", f.name(), h.name))?;
            let bsc = s.server.ecs.port(&h.port).ok().flatten().is_some_and(|p| p.usage == crate::ecs::BSC);
            if let Err(e) = crate::ecs::hosts::register(&s.server.chs, &h, bsc, s.server.courier_address()) {
                s.say(&format!("Name could not be updated in Clearinghouse: Clearinghouse reports {}", super::chs::problem(&e)))?;
            }
        }
    }
    s.say("Clearinghouse entry verification complete.")?;
    Ok(())
}

pub mod hosts;

#[cfg(test)]
mod tests;
