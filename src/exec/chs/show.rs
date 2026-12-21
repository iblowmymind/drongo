//! Listing and showing the objects of a kind.
//!
//! The kinds and what is shown of each are Services 11.2's
//! (ClearinghouseService messages 146-176 and 229-256), in the
//! order SDS 14's `ChSvcShow` and `ChSvcShowHostsAndPorts` show them.

use super::*;
use crate::ecs::hosts::{Family, SERVICES_LANGUAGES};
use crate::ecs::SPEEDS;
use crate::xns::courier::{Malformed, Reader};

/// A kind of object: the property that makes an object one (it holds the
/// description) and what one is called.
pub(super) struct Kind {
    pub property: u32,
    pub one: &'static str,
}

const fn kind(property: u32, one: &'static str) -> Kind {
    Kind { property, one }
}

pub(super) static KINDS: &[Kind] = &[
    kind(property::USER, "User"),
    kind(property::USER_GROUP, "Group"),
    kind(property::WORKSTATION, "Workstation"),
    kind(property::SERVER, "Server"),
    kind(property::CLEARINGHOUSE_SERVICE, "Clearinghouse Service"),
    kind(property::FILE_SERVICE, "File Service"),
    kind(property::PRINT_SERVICE, "Print Service"),
    kind(property::MAIL_SERVICE, "Mail Service"),
    kind(property::EXTERNAL_COMMUNICATIONS_SERVICE, "External Communication Service"),
    kind(property::INTERACTIVE_TERMINAL_SERVICE, "Interactive Terminal Service"),
    kind(property::INTERNETWORK_ROUTING_SERVICE, "Internetwork Routing Service"),
    kind(property::REMOTE_BATCH_SERVICE, "Remote Batch Service"),
    kind(property::BOOT_SERVICE, "Boot Service"),
    kind(property::GATEWAY_SERVICE, "Gateway Service"),
    kind(property::COMMUNICATIONS_MONITORING_SERVICE, "Communications Monitoring Service"),
    kind(property::MAIL_GATEWAY, "Mail Gateway"),
    kind(property::LIBRARIAN_SERVICE, "Librarian Service"),
    kind(property::ADOBE_SERVICE, "Adobe Service"),
    kind(property::AUTHENTICATION_SERVICE, "Authentication Service"),
    kind(property::RS232C_PORT, "RS232C Port"),
    kind(property::COMMUNICATIONS_INTERFACE_UNIT, "Communication Interface Unit"),
    kind(property::IBM3270_HOST, "IBM 3270 Host"),
    kind(property::SIEMENS_9750_HOST, "Siemens 9750 Host"),
    kind(property::FUJITSU_6650_HOST, "Fujitsu 6650 Host"),
    kind(property::HITACHI_560_HOST, "Hitachi 560 Host"),
    kind(property::NEC_6300_HOST, "Nec 6300 Host"),
    kind(property::UNIVAC_50_HOST, "Univac 50 Host"),
];

/// What an object with `property` is called.
pub(super) fn name_of_kind(property: u32) -> &'static str {
    KINDS.iter().find(|k| k.property == property).map_or("object", |k| k.one)
}

/// The kinds an object is of.
fn kinds_of(s: &Session, n: &Name) -> Vec<&'static str> {
    let props = s.server.chs.properties(n).map(|(_, p)| p).unwrap_or_default();
    KINDS.iter().filter(|k| props.contains(&k.property)).map(|k| k.one).collect()
}

/// The first kind an object is of.
pub(super) fn kind_of(s: &Session, n: &Name) -> &'static str {
    kinds_of(s, n).first().copied().unwrap_or("object")
}

// --- Listing ---

fn ask_pattern(s: &mut Session) -> Result<Name, Stop> {
    let typed = ask_name(s, "Pattern", Typed::Pattern)?;
    Ok(parse(s, if typed.is_empty() { "*" } else { &typed }))
}

/// Nothing of a kind was found: none at all, or none the pattern names.
fn none(s: &mut Session, what: &str, p: &Name) -> Outcome {
    let text = if p.object == "*" { format!("No {what} has been registered.") } else { format!("No {what} matching {p} is registered.") };
    s.say(&text).map_err(Stop::from)
}

/// List the objects of a kind a pattern names, each with its description.
pub(super) fn list<const PROPERTY: u32>(s: &mut Session) -> Outcome {
    let p = ask_pattern(s)?;
    let found = match s.server.chs.list_objects(&p, PROPERTY) {
        Ok(v) => v,
        Err(e) => return say_problem(s, &e),
    };
    if found.is_empty() {
        return none(s, name_of_kind(PROPERTY), &p);
    }
    let mut out = String::new();
    for o in found {
        let n = Name::new(&o, &p.domain, &p.organization);
        let d = description(s, &n, PROPERTY);
        out.push_str(&if d.is_empty() { format!("{n}\n") } else { format!("{n}, {d}\n") });
    }
    s.term.put(&out).map_err(Stop::from)
}

pub(super) fn list_aliases(s: &mut Session) -> Outcome {
    let p = ask_pattern(s)?;
    let db = s.server.chs.clone();
    match db.list_aliases(&p) {
        Ok(v) if v.is_empty() => none(s, "Alias", &p),
        Ok(v) => {
            let mut out = String::new();
            for a in v {
                let n = Name::new(&a, &p.domain, &p.organization);
                let target = db.lookup(&n).map(|t| t.to_string()).unwrap_or_default();
                let kinds = kinds_of(s, &n);
                out.push_str(&format!("{n} stands for {target} ({}).\n", if kinds.is_empty() { "object".to_string() } else { kinds.join(", ") }));
            }
            s.term.put(&out).map_err(Stop::from)
        }
        Err(e) => say_problem(s, &e),
    }
}

// --- Showing ---

fn yes(b: bool) -> &'static str {
    if b {
        "Yes"
    } else {
        "No"
    }
}

/// The addresses of an address list: networks, processors.
pub(super) fn addresses(item: &[u16]) -> Vec<(u32, [u8; 6])> {
    let n = usize::from(item.first().copied().unwrap_or(0));
    let addresses = item.get(1..).unwrap_or_default().chunks_exact(6).take(n);
    addresses
        .filter_map(|a| {
            let &[high, low, h0, h1, h2, _] = a else { return None };
            let [a, b] = h0.to_be_bytes();
            let [c, d] = h1.to_be_bytes();
            let [e, f] = h2.to_be_bytes();
            Some((u32::from(high) << 16 | u32::from(low), [a, b, c, d, e, f]))
        })
        .collect()
}

/// What every object starts with: its name, description and addresses.
fn heading(s: &Session, n: &Name, property: u32) -> String {
    let mut out = format!("Full Name: {n}\nDescription: {}\n", description(s, n, property));
    let list = s.server.chs.retrieve_item(n, property::ADDRESS_LIST).map(|(_, a)| a).unwrap_or_default();
    for (net, host) in addresses(&list) {
        out.push_str(&format!("Network Number: {}\nProcessor Number: {}\n", crate::exec::format::number(u64::from(net)), crate::exec::format::processor(host)));
    }
    out
}

/// And ends with: the authentication it supports, if it says.
fn authentication(s: &Session, n: &Name) -> String {
    let Ok((_, l)) = s.server.chs.retrieve_item(n, property::AUTHENTICATION_LEVEL) else { return String::new() };
    let has = |i: usize| yes(l.get(i).is_some_and(|w| *w != 0));
    format!("Simple Authentication Supported: {}\nStrong Authentication Supported: {}\n", has(0), has(1))
}

/// Show a service, a server or a workstation.
pub(super) fn show<const PROPERTY: u32>(s: &mut Session) -> Outcome {
    let Some(n) = ask_kind(s, "Name", PROPERTY)? else { return Ok(()) };
    let mut out = heading(s, &n, PROPERTY) + &authentication(s, &n);
    if PROPERTY == property::WORKSTATION {
        for w in s.server.chs.workstation(&n).map(|w| w.workarounds).unwrap_or_default() {
            out.push_str(&format!("Workaround: {}\n", w.name()));
        }
    }
    s.term.put(&out).map_err(Stop::from)
}

/// Who a port, a name or a device is for; an empty name is everyone.
fn access(n: &Name) -> String {
    let who = if n.object.is_empty() { String::new() } else { n.to_string() };
    format!("Access Control: {who}\n")
}

fn chosen(names: &[&'static str], word: u16, other: &'static str) -> &'static str {
    names.get(usize::from(word)).copied().unwrap_or(other)
}

/// CHEntries `PortClientType`.
const CLIENTS: [&str; 12] = [
    "Unassigned",
    "Out of service",
    "Interactive Terminal Service",
    "Internetwork Routing Service",
    "Gateway Service",
    "IBM 3270 Host",
    "TTY Emulation",
    "Remote Batch Service",
    "Fax Printer",
    "Mail Gateway",
    "Phototypesetter",
    "820 Emulation",
];
const DIALERS: [&str; 5] = ["none", "Racal-Vadic", "Hayes", "Ven-Tel", "rs366"];
const ECHOING: [&str; 3] = ["Application", "Communication Interface Unit", "Terminal"];
const PARITIES: [&str; 5] = ["none", "odd", "even", "one", "zero"];

/// What a port's rs232CData (20001) says, line by line.
fn port_lines(item: &[u16]) -> Result<String, Malformed> {
    let bytes: Vec<u8> = item.iter().flat_map(|w| w.to_be_bytes()).collect();
    let mut r = Reader::new(&bytes);
    let mut out = String::new();
    let mut line = |label: &str, value: &str| out.push_str(&format!("{label}: {value}\n"));
    line("CIU Port", yes(r.word()? != 0));
    line("Owning Client Type", chosen(&CLIENTS, r.word()?, "?"));
    line("Preemption Allowed", yes(r.word()? != 0));
    line("Line Number", &r.word()?.to_string());
    line("Dialer Number", &r.word()?.to_string());
    line("Duplexity", chosen(&["full duplex", "half duplex"], r.word()?, "?"));
    line("Dialing Hardware", chosen(&DIALERS, r.word()?, "none"));
    line("Character Length", &(u32::from(r.word()?) + 5).to_string());
    line("Echoing Location", chosen(&ECHOING, r.word()?, "?"));
    let (flow, on, off) = (r.word()?, r.word()?, r.word()?);
    if flow == 1 {
        line("XOn Flow Control", &format!("{on:o}B"));
        line("XOff Flow Control", &format!("{off:o}B"));
    } else {
        line("Flow Control", "none");
    }
    line("Line Speed", chosen(SPEEDS, r.word()?, "?"));
    line("Parity", chosen(&PARITIES, r.word()?, "none"));
    line("Stop Bits", &(u32::from(r.word()?) + 1).to_string());
    line("Port Acts As DCE", yes(r.word()? != 0));
    out.push_str(&access(&Name::read(&mut r)?));
    let speeds = (0..r.word()?).map(|_| r.word().map(|w| chosen(SPEEDS, w, "?"))).collect::<Result<Vec<_>, _>>()?;
    out.push_str(&format!("Valid Line Speeds: {}\n", speeds.join(", ")));
    Ok(out)
}

/// What a host's controllers (`ecs::hosts::data_item`) say, line by line.
fn host_lines(item: &[u16]) -> Result<String, Malformed> {
    const MODELS: [&str; 8] = ["Unused", "Model1", "Model2", "Model3", "Model4", "Model5", "Printer", "Other"];
    let bytes: Vec<u8> = item.iter().flat_map(|w| w.to_be_bytes()).collect();
    let mut r = Reader::new(&bytes);
    let mut out = String::new();
    for _ in 0..r.word()? {
        out.push_str(&format!("Controller Address: {}\n", r.word()?));
        out.push_str(&format!("Ports On Controller: {}\n", r.word()?));
        out.push_str(&format!("Link Type: {}\n", chosen(&["SDLC", "BSC"], r.word()?, "?")));
        out.push_str(&format!("Language: {}\n", chosen(&SERVICES_LANGUAGES, r.word()?, "?")));
        for _ in 0..r.word()? {
            out.push_str(&format!("Model: {}\n", chosen(&MODELS, r.word()?, "?")));
            out.push_str(&access(&Name::read(&mut r)?));
        }
    }
    Ok(out)
}

/// An item's lines; one that is not laid out as it should be is said so.
fn detail(s: &Session, n: &Name, property: u32, lines: fn(&[u16]) -> Result<String, Malformed>) -> String {
    let Ok((_, item)) = s.server.chs.retrieve_item(n, property) else { return String::new() };
    lines(&item).unwrap_or_else(|_| format!("Clearinghouse problem.  Code = [property {property} is malformed]\n"))
}

pub(super) fn show_rs232c_port(s: &mut Session) -> Outcome {
    let Some(n) = ask_kind(s, "Name", property::RS232C_PORT)? else { return Ok(()) };
    let out = heading(s, &n, property::RS232C_PORT) + &detail(s, &n, property::RS232C_DATA, port_lines) + &authentication(s, &n);
    s.term.put(&out).map_err(Stop::from)
}

/// Show a mainframe host of the family at `FAMILY` (`Family::at`).
pub(super) fn show_host<const FAMILY: u8>(s: &mut Session) -> Outcome {
    let Some(family) = Family::at(FAMILY) else { return Ok(()) };
    let Some(n) = ask_kind(s, "Name", family.property())? else { return Ok(()) };
    let out = heading(s, &n, family.property()) + &detail(s, &n, family.data_property(), host_lines) + &authentication(s, &n);
    s.term.put(&out).map_err(Stop::from)
}
