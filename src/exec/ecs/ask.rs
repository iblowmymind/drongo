//! Add and Change RS232C Port's questions (Services 11.2 AskPortInfoImpl,
//! in the order of ECSOperatorCommandImpl2 entries 9 and 10).  A question
//! asked again offers what was answered before.

use super::super::{Session, Stop};
use super::{pick, short};
use crate::ecs::ssh::PrivateKey;
use crate::ecs::{ciu_slot, terminal_type_fits, Dialer, Port, Protocol, BSC, CIU_PORTS, DATA_BITS, LAST_LOCAL_LINE, PARITIES, PROTOCOLS, SNA, SPEEDS, STOP_BITS, USES};

/// The parities as the menu gives them, by their numbers.
const PARITY_MENU: [u8; 3] = [2, 1, 0];
/// The line speeds a line may have, by their places in SPEEDS: 75 to
/// 19200 bps asynchronous and 300 to 56000 bps synchronous on the
/// server's own ports, up to 9600 bps on a Communication Interface Unit's.
const LOWEST_ASYNCHRONOUS: u8 = 1;
const LOWEST_SYNCHRONOUS: u8 = 5;
const HIGHEST_ON_CIU: u8 = 12;
const HIGHEST_ASYNCHRONOUS: u8 = 13;
const HIGHEST_SYNCHRONOUS: u8 = 17;

/// What a port being asked about starts from.
#[derive(Clone, Copy)]
pub(super) struct From<'a> {
    /// The answers offered: the port under change, or what was answered
    /// before No to the confirmation.
    pub offered: Option<&'a Port>,
    /// The name of the port under change, which may keep its name.
    pub changing: Option<&'a str>,
}

pub(super) fn ask_port(s: &mut Session, from: From) -> Result<Port, Stop> {
    let was = from.offered;
    let mut p = Port { name: ask_port_name(s, from)?, ..was.cloned().unwrap_or_default() };
    p.line = ask_line(s, was)?;
    let on_ciu = ciu_slot(p.line).is_some();
    // Only IBM 3270 SNA, of the hosts, is reached through a CIU.
    let uses = if on_ciu { &USES[..BSC.into()] } else { USES };
    p.usage = pick(s, "Type of use for which port is intended", uses, was.map(|w| w.usage))?;
    p.auto_its = p.dial_in() && ask_yes(s, "Should dial-in users be automatically connected to the local ITS", was.map(|w| w.auto_its))?;
    p.description = s.ask_default("Description", was.map_or("", |w| w.description.as_str()))?;
    if p.family().is_some() {
        ask_synchronous(s, &mut p, was, on_ciu)?;
    } else {
        ask_asynchronous(s, &mut p, was, on_ciu)?;
    }
    Ok(p)
}

fn ask_yes(s: &mut Session, question: &str, was: Option<bool>) -> Result<bool, Stop> {
    match was {
        Some(yes) => s.confirm_default(question, yes),
        None => s.confirm(question),
    }
}

/// A name no other port has, nor anything else in the Clearinghouse
/// (ECSOperatorCommandImpl2 entry 6).
fn ask_port_name(s: &mut Session, from: From) -> Result<String, Stop> {
    loop {
        let typed = s.ask_needed("Enter RS-232-C port name", from.offered.map_or("", |w| short(&w.name)))?;
        let name = s.server.qualify(&typed);
        if from.changing.is_some_and(|w| w.eq_ignore_ascii_case(&name)) {
            return Ok(name);
        }
        if s.server.ecs.port(&name).ok().flatten().is_none() && !super::appropriated(s, &name, crate::chs::property::RS232C_PORT)? {
            return Ok(name);
        }
        s.say("Duplicate name.  Try again.")?;
    }
}

/// A Communication Interface Unit's port, if there are such units, or one
/// of the server's own.
fn ask_line(s: &mut Session, was: Option<&Port>) -> Result<u16, Stop> {
    let cius = s.server.ecs.cius().unwrap_or_default();
    let had = was.and_then(|w| ciu_slot(w.line));
    if !cius.is_empty() {
        let on = pick(s, "Port is connected to", &["a Xerox 873 Communication Interface unit", "a Xerox 8000 Processor"], was.map(|_| u8::from(had.is_none())))?;
        if on == 0 {
            let names: Vec<&str> = cius.iter().map(|c| short(&c.name)).collect();
            let current = had.and_then(|(n, _)| cius.iter().position(|c| c.number == n)).and_then(|i| u8::try_from(i).ok());
            let ciu = &cius[usize::from(pick(s, "Select 873 Communication Interface unit that controls the port", &names, current)?)];
            let slots = &CIU_PORTS[..if ciu.boards == 2 { 8 } else { 4 }];
            let current = had.filter(|(n, _)| *n == ciu.number).map(|(_, slot)| slot);
            return Ok(ciu.line(pick(s, "Select port number", slots, current)?));
        }
    }
    let current = was.map_or(0, |w| if had.is_some() { 0 } else { w.line });
    let n = s.ask_number("Enter local port number", 0..=u32::from(LAST_LOCAL_LINE), Some(u32::from(current)))?;
    Ok(u16::try_from(n).unwrap_or(LAST_LOCAL_LINE))
}

fn ask_octal(s: &mut Session, prompt: &str, current: Option<u8>) -> Result<u8, Stop> {
    let offered = current.map(|c| format!("{c:o}")).unwrap_or_default();
    s.ask_until(prompt, &offered, |a| u8::from_str_radix(a, 8).ok().filter(|v| *v < 0o200).ok_or("Number out of range"))
}

fn ask_duplex(s: &mut Session, was: Option<&Port>) -> Result<bool, Stop> {
    Ok(pick(s, "The equipment connected to this port is", &["full duplex", "half duplex"], was.map(|w| u8::from(!w.full_duplex)))? == 0)
}

/// A speed from `lowest` to `highest`; one that was outside them is not
/// offered.
fn ask_speed(s: &mut Session, was: Option<&Port>, lowest: u8, highest: u8) -> Result<u8, Stop> {
    let current = was.and_then(|w| w.speed.checked_sub(lowest)).filter(|i| *i <= highest - lowest);
    Ok(lowest + pick(s, "Select line speed", &SPEEDS[usize::from(lowest)..=usize::from(highest)], current)?)
}

/// The autodialer, by its kind when several can be there: any on port 0,
/// all but RS366 on the server's other ports, Racal-Vadic or Ven-Tel on
/// a Communication Interface Unit's.
fn ask_dialer(s: &mut Session, was: Option<&Port>, kinds: &[Dialer]) -> Result<Dialer, Stop> {
    if !ask_yes(s, "Does this equipment have autodialer hardware", was.map(|w| w.dialer != Dialer::None))? {
        return Ok(Dialer::None);
    }
    if let [only] = kinds {
        return Ok(*only);
    }
    let labels: Vec<&str> = kinds.iter().map(|k| k.label()).collect();
    let current = was.and_then(|w| kinds.iter().position(|k| *k == w.dialer)).and_then(|i| u8::try_from(i).ok());
    Ok(kinds[usize::from(pick(s, "Autodialer type is", &labels, current)?)])
}

fn ask_asynchronous(s: &mut Session, p: &mut Port, was: Option<&Port>, on_ciu: bool) -> Result<(), Stop> {
    // Only a CIU's port may be a modem; the server's own are terminals.
    p.dce = on_ciu && pick(s, "Should this port behave as a", &["modem (DCE)", "terminal (DTE)"], was.map(|w| u8::from(!w.dce)))? == 0;
    p.data_bits = pick(s, "Select number of data bits in each character", DATA_BITS, was.map(|w| w.data_bits))?;
    p.stop_bits = pick(s, "Select number of stop bits in each character", STOP_BITS, was.map(|w| w.stop_bits))?;
    let labels = PARITY_MENU.map(|n| PARITIES[usize::from(n)]);
    let current = was.and_then(|w| PARITY_MENU.iter().position(|n| *n == w.parity)).and_then(|i| u8::try_from(i).ok());
    p.parity = PARITY_MENU[usize::from(pick(s, "Select parity", &labels, current)?)];
    p.dialer = if p.dce && !p.emulation() {
        Dialer::None
    } else if on_ciu {
        ask_dialer(s, was, &[Dialer::RacalVadic, Dialer::VenTel])?
    } else {
        let kinds = [Dialer::VenTel, Dialer::RacalVadic, Dialer::V25bis, Dialer::HayesPulse, Dialer::HayesTouchTone, Dialer::Rs366];
        ask_dialer(s, was, if p.line == 0 { &kinds } else { &kinds[..5] })?
    };
    p.flow = if ask_yes(s, "Does equipment support XOn/XOff flow control", was.map(|w| w.flow.is_some()))? {
        let had = was.and_then(|w| w.flow);
        let on = ask_octal(s, "Enter OCTAL value for XOn character", had.map(|f| f.0))?;
        Some((on, ask_octal(s, "Enter OCTAL value for XOff character", had.map(|f| f.1))?))
    } else {
        None
    };
    p.full_duplex = on_ciu || ask_duplex(s, was)?;
    p.speed = ask_speed(s, was, LOWEST_ASYNCHRONOUS, if on_ciu { HIGHEST_ON_CIU } else { HIGHEST_ASYNCHRONOUS })?;
    p.access = if p.emulation() && s.confirm("Is access control desired")? {
        let group = s.ask_needed("Enter the name of the group allowed access to this port", "")?;
        let group = s.server.qualify(&group);
        s.say(&format!("Access group is {group}."))?;
        group
    } else {
        String::new()
    };
    // Drongo's: where the line goes and how it talks there, and where
    // dial-in callers come in.
    p.host = if p.emulation() { s.ask_default("Host address (host:port)", was.map_or("", |w| w.host.as_str()))? } else { String::new() };
    if p.host.is_empty() {
        (p.protocol, p.terminal_type, p.ssh_user, p.ssh_key) = Default::default();
    } else {
        (p.protocol, p.terminal_type, p.ssh_user) = ask_protocol(s, was)?;
        if p.protocol != Protocol::Ssh {
            p.ssh_key = PrivateKey::None;
        }
    }
    p.dial_in = if p.dial_in() { s.ask_default("Dial-in address (host:port)", was.map_or("", |w| w.dial_in.as_str()))? } else { String::new() };
    (p.nrzi, p.idle_flags) = (false, false);
    Ok(())
}

/// How the port talks to its host, and unless that is raw TCP the terminal
/// type a Telnet or SSH host is given (plus optional SSH username).
fn ask_protocol(s: &mut Session, was: Option<&Port>) -> Result<(Protocol, String, String), Stop> {
    let current = was.map_or(Protocol::Automatic, |w| w.protocol);
    let protocol = Protocol::at(pick(s, "Select protocol of the host", PROTOCOLS, Some(current as u8))?).unwrap_or_default();
    if protocol == Protocol::Raw {
        return Ok((protocol, String::new(), String::new()));
    }
    let prompt = if protocol == Protocol::Ssh { "Terminal type given to the SSH host" } else { "Terminal type given to a Telnet host" };
    let name = s.ask_until(prompt, was.map_or("", |w| w.terminal_type.as_str()), |a| {
        if terminal_type_fits(a) { Ok(a.to_string()) } else { Err("A terminal type is up to 40 characters, with no spaces.") }
    })?;
    let ssh_user = if protocol == Protocol::Ssh {
        s.ask_default("SSH user name (blank to prompt on terminal)", was.map_or("", |w| w.ssh_user.as_str()))?
    } else {
        String::new()
    };
    Ok((protocol, name, ssh_user))
}

/// A host emulation port's line.  Only an SNA one of the server's own is
/// asked for its autodialer (an RS366) and its encoding; every line idles
/// with flags.  The hosts it reaches are added with Add ... Host.
fn ask_synchronous(s: &mut Session, p: &mut Port, was: Option<&Port>, on_ciu: bool) -> Result<(), Stop> {
    let own_sna = p.usage == SNA && !on_ciu;
    p.dialer = if own_sna { ask_dialer(s, was, &[Dialer::Rs366])? } else { Dialer::None };
    p.nrzi = own_sna && pick(s, "The equipment connected to this port encodes data using", &["nrz", "nrzi"], was.map(|w| u8::from(w.nrzi)))? == 1;
    p.idle_flags = true;
    p.full_duplex = on_ciu || ask_duplex(s, was)?;
    p.speed = ask_speed(s, was, LOWEST_SYNCHRONOUS, if on_ciu { HIGHEST_ON_CIU } else { HIGHEST_SYNCHRONOUS })?;
    (p.flow, p.dce, p.access, p.host, p.dial_in) = (None, false, String::new(), String::new(), String::new());
    (p.protocol, p.terminal_type, p.ssh_user, p.ssh_key) = Default::default();
    Ok(())
}
