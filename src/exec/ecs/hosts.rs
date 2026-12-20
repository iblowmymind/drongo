//! The External Communication Service's host commands: Add, Change,
//! Delete, List and Assign for each emulated host family (IBM 3270,
//! Siemens 9750, Fujitsu 6650, Hitachi 560, NEC 6300, Univac 50), and
//! Start and Stop of each family's emulation.  The words are the
//! Services 11.2 ECServiceConfig messages', typos and all ("Emurated");
//! the order is the ECS booklet's IBM 3270 BSC and SNA screens'.  A
//! family's hosts are configured while its emulation is stopped, and its
//! emulation runs only while the service does.

use super::super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::ecs::hosts::{self, Controller, Family, Host, BSC_BUFFERS, BUFFERS, LANGUAGES, PORTS, SIEMENS_ADDRESSES, SIEMENS_BUFFER};
use crate::ecs::{Port, BSC};
use crate::server::Run;

fn family<const F: u8>() -> Family {
    Family::at(F).unwrap_or(Family::Ibm3270)
}

fn ecs_started(s: &Session) -> bool {
    s.server.state(Service::ExternalCommunication) == Some(Run::Started)
}

/// A family's emulation is running: the service is started and the
/// emulation is too.
fn running(s: &Session, f: Family) -> bool {
    ecs_started(s) && s.server.ecs.emulating(f)
}

/// A family's emulation was stopped without disconnecting its users and
/// some are still on (Services' quiescing state, 2): Stop may be given
/// again, and neither Start nor the configuration commands are offered
/// (ECSOperator entries 14 and 44, the families' state compared with 4,
/// stopped).
fn quiescing(s: &Session, f: Family) -> bool {
    ecs_started(s) && !s.server.ecs.emulating(f) && s.server.ecs.sessions(f).active() > 0
}

fn configurable<const F: u8>(s: &Session) -> bool {
    !running(s, family::<F>()) && !quiescing(s, family::<F>())
}

fn startable<const F: u8>(s: &Session) -> bool {
    ecs_started(s) && !s.server.ecs.emulating(family::<F>()) && !quiescing(s, family::<F>())
}

fn stoppable<const F: u8>(s: &Session) -> bool {
    running(s, family::<F>()) || quiescing(s, family::<F>())
}

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::ExternalCommunication), access, when, run }
}

/// One family's seven commands, with its own words for Assign and List.
macro_rules! family_commands {
    ($f:literal, $name:literal, $assign:literal, $list:literal) => {
        [
            cmd(concat!("Add ", $name, " Host"), Access::Enabled, configurable::<$f>, add::<$f>),
            cmd($assign, Access::Enabled, configurable::<$f>, assign::<$f>),
            cmd(concat!("Change ", $name, " Host"), Access::Enabled, configurable::<$f>, change::<$f>),
            cmd(concat!("Delete ", $name, " Host"), Access::Enabled, configurable::<$f>, delete::<$f>),
            cmd($list, Access::LoggedOn, super::super::always, list::<$f>),
            cmd(concat!("Start ", $name, " Emulation"), Access::Enabled, startable::<$f>, start::<$f>),
            cmd(concat!("Stop ", $name, " Emulation"), Access::Enabled, stoppable::<$f>, stop::<$f>),
        ]
    };
}

const IBM: [Command; 7] = family_commands!(0, "IBM 3270", "Assign IBM 3270 Default Host", "List IBM 3270 Hosts");
const SIEMENS: [Command; 7] = family_commands!(1, "Siemens 9750", "Assign Siemens 9750 Default Host", "List Siemens 9750 Hosts");
const FUJITSU: [Command; 7] = family_commands!(2, "Fujitsu 6650", "Assign Fujitsu 6650 Host", "List Fujitsu 6650 Host");
const HITACHI: [Command; 7] = family_commands!(3, "Hitachi 560", "Assign Hitachi 560 Host", "List Hitachi 560 Host");
const NEC: [Command; 7] = family_commands!(4, "NEC 6300", "Assign NEC 6300 Host", "List NEC 6300 Host");
const UNIVAC: [Command; 7] = family_commands!(5, "Univac 50", "Assign Univac 50 Host", "List Univac 50 Host");

pub static COMMANDS: [Command; 42] = {
    let mut all = [IBM[0]; 42];
    let families = [IBM, SIEMENS, FUJITSU, HITACHI, NEC, UNIVAC];
    let mut i = 0;
    while i < 42 {
        all[i] = families[i / 7][i % 7];
        i += 1;
    }
    all
};

fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

/// "IBM 3270 Host".
fn kind(f: Family) -> String {
    format!("{} Host", f.name())
}

fn short(name: &str) -> &str {
    name.split(':').next().unwrap_or("")
}

/// The family's message when a host is already in the configuration.
fn exists(f: Family, name: &str) -> String {
    if f.western() {
        format!("The {} named {name} already exists in configuration data file.", kind(f))
    } else {
        format!("The {} Named {name} is already exists in configuration data file.", kind(f))
    }
}

fn none_found(f: Family) -> String {
    format!("No {} Hosts found.", f.name())
}

/// "Emulated 3276 Controller", or the later families' "Emurated".
fn controller(f: Family) -> String {
    format!("Emulated {} Controller", f.controller())
}

fn another_controller(f: Family) -> String {
    if f.western() {
        format!("Add another {} to this {}", controller(f), kind(f))
    } else {
        format!("Add Another Emurated {} Controller to this {}", f.controller(), kind(f))
    }
}

fn another_host(f: Family) -> String {
    format!("Add Another {}", kind(f))
}

fn language_title(f: Family) -> String {
    if f.western() {
        format!("Language supported by this {} is", controller(f))
    } else {
        format!("Language supported by this {}", controller(f))
    }
}

/// The ports a family's hosts can be reached through.
fn family_ports(s: &Session, f: Family) -> Vec<Port> {
    s.server.ecs.ports().unwrap_or_default().into_iter().filter(|p| p.family() == Some(f)).collect()
}

fn choose_port(s: &mut Session, f: Family, current: Option<&str>) -> Result<Option<Port>, Stop> {
    let ports = family_ports(s, f);
    if ports.is_empty() {
        s.say("No RS232C ports found.")?;
        return Ok(None);
    }
    let names: Vec<String> = ports.iter().map(|p| short(&p.name).to_string()).collect();
    let keep = current.and_then(|c| ports.iter().position(|p| p.name.eq_ignore_ascii_case(c)));
    let chosen = s.choose("Choose the RS232C port name through which the Host is accessed", &names)?.or(keep);
    Ok(chosen.map(|i| ports[i].clone()))
}

/// A number in a range, the current one kept on RETURN.
fn number<T: std::str::FromStr + std::fmt::Display + PartialOrd + Copy>(s: &mut Session, prompt: &str, range: std::ops::RangeInclusive<T>, current: T) -> Result<T, Stop> {
    loop {
        let a = s.ask_default(prompt, &current.to_string())?;
        match a.trim().parse::<T>() {
            Ok(v) if range.contains(&v) => return Ok(v),
            _ => s.say("Please try again.")?,
        }
    }
}

/// One controller's information, as the booklet's screens ask it; None
/// when it is to be ignored.
fn ask_controller(s: &mut Session, f: Family, bsc: bool, dial_up: bool, was: &Controller) -> Result<Option<Controller>, Stop> {
    loop {
        let mut c = was.clone();
        // A switched SDLC line names its controller by XID.  The later
        // families share FujiHostPrivateImpl's prompt (entry 5), which is
        // the Fujitsu 6651's for all four.
        if dial_up {
            let named = if f.western() { f } else { Family::Fujitsu6650 };
            c.xid = loop {
                let x = s.ask_default(&format!("Enter {}'s XID", controller(named)), &was.xid)?;
                if hosts::xid_ok(x.trim()) {
                    break x.trim().to_ascii_uppercase();
                }
                s.say("Illegal XID. Only Hex digits are allowed.")?;
            };
        } else {
            c.xid.clear();
        }
        // A Siemens 8171 is addressed 0-7 (its old address, no higher
        // than 7, offered), a BSC controller 0-31, an SDLC one 1-255.
        if f == Family::Siemens9750 {
            c.address = number(s, &format!("Enter the {}'s address (0-7)", controller(f)), SIEMENS_ADDRESSES, was.address.min(*SIEMENS_ADDRESSES.end()))?;
        } else {
            let (range, text) = if bsc { (0..=31, "0-31") } else { (1..=255, "1-255") };
            let address = if range.contains(&was.address) { was.address } else { *range.start() };
            c.address = number(s, &format!("Enter the {}'s address ({text})", controller(f)), range, address)?;
        }
        // The buffers: Siemens offers one size, BSC three, SDLC any
        // number from 60 to 512.
        c.buffer = if f == Family::Siemens9750 {
            s.choose_default(&format!("Size of buffers to {}", kind(f)), &["256"], Some(0))?;
            SIEMENS_BUFFER
        } else if bsc {
            let sizes: Vec<String> = BSC_BUFFERS.iter().map(u16::to_string).collect();
            let sizes: Vec<&str> = sizes.iter().map(String::as_str).collect();
            let i = s.choose_default(&format!("Size of buffers to {}", kind(f)), &sizes, BSC_BUFFERS.iter().position(|b| *b == was.buffer))?;
            BSC_BUFFERS[i]
        } else {
            // The later families' SDLC prompt names the Hitachi 560 host
            // for all four (FujiHostPrivateImpl entries 11 and 12).
            let named = if f.western() { f } else { Family::Hitachi560 };
            number(s, &format!("Enter the size of buffers to {} (60-512)", kind(named)), BUFFERS, was.buffer)?
        };
        c.ports = number(s, &format!("Enter the number of ports on the emulated {} Controller (1-8)", f.controller()), PORTS, was.ports)?;
        c.access = vec![String::new(); usize::from(c.ports)];
        if s.confirm("Is access control desired?")? {
            if s.confirm("Is the access control the same for all ports?")? {
                let g = s.ask_default("Enter the name of the group allowed to access all ports", was.group(0))?;
                c.access = vec![g.trim().to_string(); usize::from(c.ports)];
            } else {
                for n in 0..c.ports {
                    let g = s.ask_default(&format!("Enter the name of the group allowed access to port {n}"), was.group(n))?;
                    c.access[usize::from(n)] = g.trim().to_string();
                }
            }
        }
        let names: Vec<String> = LANGUAGES.iter().map(|l| l.to_string()).collect();
        c.language = loop {
            match s.choose(&language_title(f), &names)? {
                Some(i) => break i as u8,
                None if usize::from(was.language) < LANGUAGES.len() => break was.language,
                None => {}
            }
        };
        if s.confirm(&format!("Is all the {} information correct?", controller(f)))? {
            return Ok(Some(c));
        }
        if s.confirm(&format!("Do you wish to ignore this {} information altogether?", controller(f)))? {
            return Ok(None);
        }
    }
}

/// A new host's name (IBMHostSvcUserInterfaceImpl entry 21, Fuji entry
/// 8): asked again while it is refused; None when nothing is typed.
fn ask_name(s: &mut Session, f: Family) -> Result<Option<String>, Stop> {
    loop {
        let typed = s.ask("Name")?;
        let typed = typed.trim();
        if typed.is_empty() {
            return Ok(None);
        }
        if typed.contains(['*', ':']) || typed.len() > 40 {
            s.say("Illegal Character in name.")?;
            continue;
        }
        let name = s.server.qualify(typed);
        if s.server.ecs.any_host(&name).ok().flatten().is_some() {
            s.say(&exists(f, typed))?;
            continue;
        }
        if !hosts::name_free(&s.server.chs, &name, None) {
            let said = if f == Family::Siemens9750 { format!("{typed} is already registered as an Siemens Host in the Clearinghouse.") } else { format!("{typed} is already in use in the Clearinghouse.") };
            s.say(&said)?;
            continue;
        }
        return Ok(Some(name));
    }
}

/// A host's information; `was` gives the answers to keep.  Add asks for
/// a name; Change keeps the chosen host's (IBMHostSvcUserInterfaceImpl
/// entry 7 asks for one only when adding), so a host is never renamed.
/// None when nothing is to be kept.
fn ask_host(s: &mut Session, f: Family, was: Option<&Host>) -> Result<Option<Host>, Stop> {
    let name = match was {
        Some(w) => w.name.clone(),
        None => match ask_name(s, f)? {
            Some(n) => n,
            None => return Ok(None),
        },
    };
    let description = s.ask_default("Description", was.map_or("", |h| h.description.as_str()))?;
    let Some(port) = choose_port(s, f, was.map(|h| h.port.as_str()))? else { return Ok(None) };
    let bsc = port.usage == BSC;
    // Siemens asks no dial-up question (SiemensHostSvcUserInterfaceImpl
    // entry 5 goes from the port to the controllers), nor does a BSC line.
    let phone = if !bsc && f != Family::Siemens9750 && s.confirm("Is this a dial-up line?")? {
        loop {
            let p = s.ask_default("Enter the phone number to be dialed", was.map_or("", |h| h.phone.as_str()))?;
            if hosts::phone_ok(p.trim()) {
                break p.trim().to_string();
            }
            s.say("Illegal phone number.\n    \tLegal characters are 0..9 # * = less-than greater-than")?;
        }
    } else {
        String::new()
    };
    let mut controllers = Vec::new();
    let olds = was.map(|h| h.controllers.clone()).unwrap_or_default();
    loop {
        let base = olds.get(controllers.len()).cloned().unwrap_or_default();
        if let Some(c) = ask_controller(s, f, bsc, !phone.is_empty(), &base)? {
            controllers.push(c);
        }
        if controllers.len() >= hosts::MAX_CONTROLLERS || !s.confirm(&format!("{}?", another_controller(f)))? {
            break;
        }
    }
    if controllers.is_empty() {
        return Ok(None);
    }
    // Drongo's: where the host's sessions go.
    let address = if f == Family::Ibm3270 { s.ask_default("TN3270 host address (host:port)", was.map_or("", |h| h.address.as_str()))?.trim().to_string() } else { String::new() };
    Ok(Some(Host { family: f, name, description, port: port.name, phone, controllers, address }))
}

/// Whether the host's information is to be kept: "Confirm this ...
/// information?" (IBMHostSvcUtilitiesImpl entry 18, Fuji entry 23); on No
/// Services starts the command over.
fn confirmed(s: &mut Session, f: Family) -> Result<bool, Stop> {
    s.confirm(&format!("Confirm this {} information?", kind(f)))
}

/// Keep a host and register it.
fn save(s: &mut Session, was: Option<&Host>, h: &Host, done: &str) -> Outcome {
    let f = h.family;
    if let Err(e) = s.server.ecs.put_host(was.map(|w| w.name.as_str()), h) {
        s.say(&format!("Not enough room in configuration data file to add {}.", kind(f)))?;
        s.server.log("External Communication Service", &e.to_string());
        return Ok(());
    }
    if f.property().is_some() {
        let bsc = s.server.ecs.port(&h.port).ok().flatten().is_some_and(|p| p.usage == BSC);
        match hosts::register(&s.server.chs, h, bsc, s.server.courier_address()) {
            Ok(()) => s.say("Clearinghouse update complete")?,
            Err(e) => s.say(&format!("Name could not be updated in Clearinghouse: Clearinghouse reports {}", super::super::chs::problem(&e)))?,
        }
    }
    say(s, &format!("Done.  {} ({}) {done}.", short(&h.name), kind(f)))
}

fn add<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    loop {
        if let Some(h) = ask_host(s, f, None)? {
            if !confirmed(s, f)? {
                continue;
            }
            save(s, None, &h, "added")?;
        }
        if !s.confirm(&format!("{}?", another_host(f)))? {
            return Ok(());
        }
    }
}

/// Choose one of a family's hosts from the list ("Possible ... Hosts
/// are"), as Change, Delete and Assign do; `none` is said when the family
/// has none.
fn choose_host(s: &mut Session, f: Family, none: &str) -> Result<Option<Host>, Stop> {
    let all = s.server.ecs.hosts(f).unwrap_or_default();
    if all.is_empty() {
        s.say(none)?;
        return Ok(None);
    }
    let names: Vec<String> = all.iter().map(|h| short(&h.name).to_string()).collect();
    Ok(s.choose(&format!("Possible {} Hosts are", f.name()), &names)?.map(|i| all[i].clone()))
}

/// Change ... Host: the host is chosen from the family's list, its
/// answers offered again; on No to the confirmation the command starts
/// over at the list.
fn change<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    loop {
        let Some(was) = choose_host(s, f, &none_found(f))? else { return Ok(()) };
        let Some(h) = ask_host(s, f, Some(&was))? else { return Ok(()) };
        if confirmed(s, f)? {
            return save(s, Some(&was), &h, "changed");
        }
    }
}

/// Delete ... Host (ECServiceConfig's IBMHostSvcUserInterfaceImpl entry
/// 9, SiemensHostSvcUserInterfaceImpl entry 7, FujiHostSvcUserInterfaceImpl
/// entries 18, 15, 12 and 22): the host is chosen from the family's list
/// (the "Enter the name of the ... Host to delete" texts are never used);
/// its Clearinghouse entry is deleted first, then the configuration's,
/// which asks before deleting a port's default host.  When the
/// Clearinghouse entry cannot be deleted, IBM and Siemens ask whether to
/// delete the configuration's anyway, and the later families ask with
/// their warning.  Siemens says "No RS232C ports found." when it has no
/// hosts, as its catch phrase does.
fn delete<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    let none = if f == Family::Siemens9750 { "No RS232C ports found.".to_string() } else { none_found(f) };
    let Some(h) = choose_host(s, f, &none)? else { return Ok(()) };
    let name = short(&h.name).to_string();
    if f.property().is_some() {
        let n = crate::chs::Name::parse(&h.name, &crate::chs::Name::default());
        if s.server.chs.delete_object(&n).is_err() && s.server.chs.lookup(&n).is_ok() {
            let anyway = if f.western() {
                format!("{name} can't be deleted from Clearinghouse. Delete from configuration data file anyway?")
            } else {
                format!("Warning: The {} Host entry for {name} could not be deleted from the Clearinghouse", f.name().split(' ').next().unwrap_or(""))
            };
            if !s.confirm(&anyway)? {
                return Ok(());
            }
        }
    }
    if s.server.ecs.is_default_host(&h.name).unwrap_or(false) && !s.confirm(&format!("Warning: {name} is the default host for a port. Delete it?"))? {
        return Ok(());
    }
    let _ = s.server.ecs.delete_host(&h.name);
    let period = if f.western() { "." } else { "" };
    say(s, &format!("The {} named {name} has been deleted{period}", kind(f)))
}

/// Make one of a port's hosts the one it reaches by default.
fn assign<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    let Some(port) = choose_port(s, f, None)? else { return Ok(()) };
    let all: Vec<Host> = s.server.ecs.hosts(f).unwrap_or_default().into_iter().filter(|h| h.port.eq_ignore_ascii_case(&port.name)).collect();
    if all.is_empty() {
        return say(s, &format!("No {} lists {} as the RS232C port through which it is accessed.", kind(f), short(&port.name)));
    }
    let names: Vec<String> = all.iter().map(|h| short(&h.name).to_string()).collect();
    let Some(i) = s.choose(&format!("Possible {} Hosts are", f.name()), &names)? else { return Ok(()) };
    if let Err(e) = s.server.ecs.set_default_host(&port.name, f, &all[i].name) {
        return say(s, &e.to_string());
    }
    say(s, "Done.")
}

/// List ... Host(s) (IBMHostSvcUserInterfaceImpl entries 17 and 25, and
/// the Siemens and Fuji kin): each of the family's hosts on a line, its
/// name and its description ("<1>   <2>"); "None" when there are none
/// (CommunicationServicesArea text 0x2317, mapped to "None" from its
/// uses, not from the message module).
fn list<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    let all = s.server.ecs.hosts(f).unwrap_or_default();
    if all.is_empty() {
        return say(s, "None");
    }
    for h in all {
        s.say(&format!("{}   {}", short(&h.name), h.description))?;
    }
    Ok(())
}

/// A Siemens controller as Describe RS232C Port gives a Siemens port's
/// default host (ECSOperatorCommandImpl3 entry 8, which entry 11, the
/// command, calls; label and value parted by ": "): its address and ports, its
/// language, the port, the link type and the buffer size, then each
/// port's group ("for port 2: Marketing:Drongo:Xerox"); a port open to
/// everyone is not listed.
pub(super) fn siemens_controller(c: &Controller, h: &Host, n: &crate::chs::Name) -> Vec<String> {
    let mut lines = vec![
        format!("Controller Address: {}", c.address),
        format!("Number of Ports on Controller: {}", c.ports),
        format!("Language: {}", LANGUAGES[usize::from(c.language).min(LANGUAGES.len() - 1)]),
        format!("RS232C port: {}", short(&h.port)),
        format!("Link Type: {}", hosts::link_text(hosts::link_word(h.family, false))),
        format!("Buffer Size: {}", c.buffer),
    ];
    for (i, g) in c.access.iter().enumerate().filter(|(_, g)| !g.is_empty()) {
        let g = crate::chs::Name::parse(g, &crate::chs::Name::new("", &n.domain, &n.organization));
        lines.push(format!("for port {i}: {}:{}:{}", g.object, g.domain, g.organization));
    }
    lines
}

/// What the service says when a family's emulation has started: IBM's and
/// Siemens' "... Emulation is started."; the later families say the
/// Start command's own words (ECSOperatorSupportImpl6 entry 8 puts
/// "Start Fujitsu 6650 Emulation", there being no "is started" text).
fn started_text(f: Family) -> String {
    if f.western() {
        format!("{} Emulation is started.", f.name())
    } else {
        format!("Start {} Emulation", f.name())
    }
}

/// And when it has stopped (ECSOperatorSupportImpl2 entry 12, Impl4's,
/// Impl6 entry 11 with the Stop command's words).
fn stopped_text(f: Family) -> String {
    if f.western() {
        format!("{} Emulation is stopped.", f.name())
    } else {
        format!("Stop {} Emulation", f.name())
    }
}

fn start<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    if let Err(e) = s.server.ecs.set_emulating(f, true) {
        return say(s, &e.to_string());
    }
    say(s, &started_text(f))
}

/// Stop ... Emulation (ECSOperator entry 45 and its kin): "Disconnect
/// active users"; No says the emulation is quiescing before the stop is
/// begun, whether or not anyone is on, and the stop is said once the last
/// user is off.  New sessions are refused at once either way.
fn stop<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    let disconnect = s.confirm("Disconnect active users?")?;
    let sessions = s.server.ecs.sessions(f);
    if let Err(e) = s.server.ecs.set_emulating(f, false) {
        return say(s, &e.to_string());
    }
    if disconnect {
        sessions.stop();
    } else {
        s.say(&format!("{} Emulation is quiescing.", f.name()))?;
        if sessions.active() > 0 {
            return Ok(());
        }
    }
    say(s, &stopped_text(f))
}

#[cfg(test)]
mod tests;
