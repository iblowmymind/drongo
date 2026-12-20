//! The Internetwork Routing Service context (IRS): circuits to other
//! networks, with the prompts and listings of the Internetwork Routing
//! Service 10.0 booklet.  Circuit commands are there while the service is
//! started.  Drongo's lines are TCP connections, so it adds one prompt,
//! where a circuit's line goes; an auto-dialed circuit's phone numbers
//! are `host:port`.  X.25 SVCs need the X.25 network defined first (Add
//! X.25 Network, the booklet's Form IRS1 screen); there is no public data
//! network behind it, so an SVC's line is a TCP line too, asked after the
//! remote host's X.121 address.

use super::{format, Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::irs::{valid_line, x121_ok, Circuit, Kind, Snapshot, State, X25Network, MAX_SVCS, NETWORK_TYPES, SPEEDS, X25_SPEEDS};
use crate::server::Run;
use crate::time::{host_utc_offset, DateTime};
use std::sync::atomic::Ordering::Relaxed;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::InternetworkRouting), access, when: started, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Circuit", Access::Enabled, add_circuit),
    cmd("Add X.25 Network", Access::Enabled, add_x25),
    cmd("Change Circuit", Access::Enabled, change_circuit),
    cmd("Change X.25 Network", Access::Enabled, change_x25),
    cmd("Delete Circuit", Access::Enabled, delete_circuit),
    cmd("Delete X.25 Network", Access::Enabled, delete_x25),
    cmd("List Circuits", Access::Anyone, list_circuits),
    cmd("List Routes", Access::Anyone, list_routes),
    cmd("List X.25 Network", Access::Anyone, list_x25),
    cmd("Show Statistics", Access::Anyone, show_statistics),
    cmd("Start Circuit", Access::Enabled, start_circuit),
    cmd("Stop Circuit", Access::Enabled, stop_circuit),
];

fn started(s: &Session) -> bool {
    s.server.state(Service::InternetworkRouting) == Some(Run::Started)
}

const NO_X25: &str = "No X.25 network has been defined.";

/// A number in a range; RETURN keeps `current`.
fn bounded(s: &mut Session, prompt: &str, low: u16, high: u16, current: u16) -> Result<u16, Stop> {
    loop {
        let a = s.ask_default(prompt, &current.to_string())?;
        match a.trim().parse::<u16>() {
            Ok(n) if (low..=high).contains(&n) => return Ok(n),
            _ => s.say("Please try again.")?,
        }
    }
}

/// The X.25 network's settings, as the booklet's Add X25 Network screen
/// asks them; `was` gives the answers to keep.
fn ask_x25(s: &mut Session, was: Option<&X25Network>) -> Result<Option<X25Network>, Stop> {
    let mut n = was.cloned().unwrap_or_default();
    n.line = bounded(s, "Enter local port number (0-63)", 0, 63, n.line)?;
    n.autostart = s.confirm("Should this line be autostarted?")?;
    n.speed = pick(s, "Select line speed", &SPEEDS[..X25_SPEEDS], was.map(|w| usize::from(w.speed)))? as u8;
    n.local_address = loop {
        let a = s.ask_default("Local address", &n.local_address)?;
        if x121_ok(a.trim()) {
            break a.trim().to_string();
        }
        s.say("Please try again.")?;
    };
    n.timeout = bounded(s, "Retransmission timeout (3...20)", 3, 20, u16::from(n.timeout))? as u8;
    n.retransmissions = bounded(s, "Maximum number of retransmissions (1...100)", 1, 100, u16::from(n.retransmissions))? as u8;
    n.outstanding = bounded(s, "Maximum number of outstanding frames (1...7)", 1, 7, u16::from(n.outstanding))? as u8;
    n.network_type = pick(s, "Network types", &NETWORK_TYPES, was.map(|w| usize::from(w.network_type)))? as u8;
    n.protocol_id = loop {
        let a = s.ask_default("Protocol ID", &n.protocol_id)?;
        let a = a.trim();
        if !a.is_empty() && a.len() <= 8 && a.chars().all(|c| c.is_ascii_hexdigit()) {
            break a.to_ascii_uppercase();
        }
        s.say("Please try again.")?;
    };
    s.say("Switch virtual circuit range")?;
    n.svc_start = bounded(s, "   start (1-4095)", 1, 4095, n.svc_start)?;
    n.svc_stop = bounded(s, "   stop (2-4095)", (n.svc_start + 1).max(2), 4095, n.svc_stop.max(n.svc_start + 1))?;
    let d = s.ask_default("X25 network description", &n.description)?;
    if d.trim().is_empty() {
        return Ok(None);
    }
    n.description = d.trim().to_string();
    Ok(s.confirm("Confirm X25 network information")?.then_some(n))
}

fn add_x25(s: &mut Session) -> Outcome {
    if s.server.irs.x25().ok().flatten().is_some() {
        return s.say("The X.25 network already is defined.").map_err(Stop::from);
    }
    let Some(n) = ask_x25(s, None)? else { return Ok(()) };
    match s.server.irs.put_x25(&n) {
        Ok(()) => s.say("Done.")?,
        Err(e) => s.say(&e.to_string())?,
    }
    Ok(())
}

fn change_x25(s: &mut Session) -> Outcome {
    let Some(was) = s.server.irs.x25().ok().flatten() else { return s.say(NO_X25).map_err(Stop::from) };
    if !s.server.irs.svcs().is_empty() {
        return s.say("Cannot change X.25 network; there are still X.25 SVCs defined.").map_err(Stop::from);
    }
    let Some(n) = ask_x25(s, Some(&was))? else { return Ok(()) };
    match s.server.irs.put_x25(&n) {
        Ok(()) => s.say("Done.")?,
        Err(e) => s.say(&e.to_string())?,
    }
    Ok(())
}

fn delete_x25(s: &mut Session) -> Outcome {
    if s.server.irs.x25().ok().flatten().is_none() {
        return s.say(NO_X25).map_err(Stop::from);
    }
    if !s.server.irs.svcs().is_empty() {
        return s.say("Cannot delete X.25 network, there are still X.25 SVCs defined.").map_err(Stop::from);
    }
    if s.confirm("Confirm deletion of X.25 network")? {
        let _ = s.server.irs.delete_x25();
        s.say("Done.")?;
    }
    Ok(())
}

fn list_x25(s: &mut Session) -> Outcome {
    let Some(n) = s.server.irs.x25().ok().flatten() else { return s.say(NO_X25).map_err(Stop::from) };
    let irs = s.server.irs.clone();
    // The line to the network is up while any SVC is connected over it.
    let up = irs.svcs().iter().any(|c| matches!(irs.state(c.id), State::Up { .. }));
    let acquired = irs.svcs().iter().any(|c| irs.state(c.id) != State::Stopped);
    let status = match (up, acquired) {
        (true, _) => "connection established with the PSDN",
        (false, true) => "connecting to the PSDN",
        (false, false) => "stopped",
    };
    let mut out = format!("X.25 network: {}\n", n.description);
    out.push_str(&format!("   Local port: {}\n", n.line));
    out.push_str(&format!("   Line is full duplex, {}.\n", SPEEDS[usize::from(n.speed)]));
    if n.autostart {
        out.push_str("   Line is auto-started.\n");
    }
    out.push_str(&format!("   Local address: {}\n", n.local_address));
    out.push_str(&format!("   Retransmission timeout: {} seconds\n", n.timeout));
    out.push_str(&format!("   Maximum number of retransmissions: {}\n", n.retransmissions));
    out.push_str(&format!("   Maximum number of outstanding frames: {}\n", n.outstanding));
    out.push_str(&format!("   Network type: {}\n", NETWORK_TYPES[usize::from(n.network_type)]));
    out.push_str(&format!("   Protocol ID: {}\n", n.protocol_id));
    out.push_str(&format!("   Switch virtual circuit range: {} - {}\n", n.svc_start, n.svc_stop));
    out.push_str(&format!("   Status: {status}.\n"));
    s.term.put(&out).map_err(Stop::from)
}

/// A numbered choice that must be made; an empty answer keeps `current`.
fn pick(s: &mut Session, title: &str, items: &[&str], current: Option<usize>) -> Result<usize, Stop> {
    let items: Vec<String> = items.iter().map(|i| i.to_string()).collect();
    loop {
        match (s.choose(title, &items)?, current) {
            (Some(i), _) => return Ok(i),
            (None, Some(c)) => return Ok(c),
            (None, None) => {}
        }
    }
}

fn ask_line(s: &mut Session, prompt: &str, current: &str) -> Result<String, Stop> {
    loop {
        let a = s.ask_default(prompt, current)?;
        if valid_line(&a) {
            return Ok(a);
        }
        s.say("Please try again.")?;
    }
}

/// The circuit's settings, in the booklet's order; `was` gives the
/// answers to keep.
fn ask_circuit(s: &mut Session, kind: Kind, was: Option<&Circuit>) -> Result<Option<Circuit>, Stop> {
    if kind == Kind::X25 {
        return ask_svc(s, was);
    }
    let mut c = was.cloned().unwrap_or(Circuit { kind, ..Circuit::default() });
    if kind != Kind::AutoDialed {
        c.autostart = s.confirm("Should this line be autostarted?")?;
    }
    c.speed = pick(s, "Select line speed", SPEEDS, was.map(|w| usize::from(w.speed)))? as u8;
    c.full_duplex = pick(s, "The equipment connected to this port is", &["full duplex", "half duplex"], was.map(|w| usize::from(!w.full_duplex)))? == 0;
    if kind != Kind::AutoDialed {
        c.line = ask_line(s, "Line goes to (host:port to call, :port to answer)", &c.line)?;
    }
    let d = s.ask_default("Description", &c.description)?;
    if d.is_empty() {
        return Ok(None);
    }
    c.description = d;
    match kind {
        Kind::AutoDialed => {
            let mut q = "Want to add a number to the current phone list?";
            while s.confirm(q)? {
                let n = ask_line(s, "Phone number", "")?;
                let d = s.ask("Phone number description")?;
                c.phones.push((n, d));
                q = "Want to add another number to the current phone list?";
            }
            if c.phones.is_empty() {
                s.say("An auto-dialed circuit needs a phone number.")?;
                return Ok(None);
            }
        }
        Kind::Dedicated => {
            c.clusternet = None;
            if s.confirm("Is this circuit part of a clusternet?")? {
                loop {
                    let a = s.ask_default("Clusternet number", &was.and_then(|w| w.clusternet).map(|n| format::number(u64::from(n))).unwrap_or_default())?;
                    match format::parse_number(&a).and_then(|n| u32::try_from(n).ok()).filter(|&n| n != 0) {
                        Some(n) => {
                            s.say(&format!("Circuit added to clusternet number {}.", format::number(u64::from(n))))?;
                            c.clusternet = Some(n);
                            break;
                        }
                        None => s.say("Please try again.")?,
                    }
                }
            }
        }
        Kind::ManuallyDialed | Kind::X25 => {}
    }
    Ok(s.confirm("Confirm circuit information")?.then_some(c))
}

/// An X.25 SVC, as the booklet's circuit type 1 screen asks it: the
/// remote host's X.121 address (kept as the circuit's one number), then
/// Drongo's line, autostart and description.  It runs at the network's
/// speed, full duplex.
fn ask_svc(s: &mut Session, was: Option<&Circuit>) -> Result<Option<Circuit>, Stop> {
    let Some(net) = s.server.irs.x25().ok().flatten() else {
        s.say(NO_X25)?;
        return Ok(None);
    };
    let mut c = was.cloned().unwrap_or(Circuit { kind: Kind::X25, ..Circuit::default() });
    let remote = loop {
        let a = s.ask_default("X25 network address of remote host", c.phones.first().map_or("", |p| p.0.as_str()))?;
        if x121_ok(a.trim()) {
            break a.trim().to_string();
        }
        s.say("Please try again.")?;
    };
    c.phones = vec![(remote, "X.25 network address".into())];
    c.line = ask_line(s, "Line goes to (host:port to call, :port to answer)", &c.line)?;
    c.autostart = s.confirm("Autostart?")?;
    let d = s.ask_default("Circuit description", &c.description)?;
    if d.trim().is_empty() {
        return Ok(None);
    }
    c.description = d.trim().to_string();
    (c.speed, c.full_duplex, c.clusternet) = (net.speed, true, None);
    Ok(s.confirm("Confirm circuit information")?.then_some(c))
}

fn add_circuit(s: &mut Session) -> Outcome {
    let kinds: Vec<&str> = Kind::ALL.iter().map(|k| k.text()).collect();
    let kind = Kind::ALL[pick(s, "Circuit types", &kinds, None)?];
    if kind == Kind::X25 && s.server.irs.svcs().len() >= MAX_SVCS {
        return s.say("The circuit is already defined.").map_err(Stop::from);
    }
    let Some(c) = ask_circuit(s, kind, None)? else { return Ok(()) };
    match s.server.irs.put(&c) {
        Ok(_) => s.say("Done.")?,
        Err(e) => s.say(&e.to_string())?,
    }
    Ok(())
}

/// Choose a circuit from those `fits` allows; None when there is none.
fn choose(s: &mut Session, fits: fn(&State) -> bool) -> Result<Option<Circuit>, Stop> {
    let all: Vec<Circuit> = s.server.irs.circuits().unwrap_or_default().into_iter().filter(|c| fits(&s.server.irs.state(c.id))).collect();
    if all.is_empty() {
        s.say("No circuits.")?;
        return Ok(None);
    }
    let labels: Vec<String> = all.iter().map(Circuit::label).collect();
    Ok(s.choose("Circuits", &labels)?.map(|i| all[i].clone()))
}

fn stopped(st: &State) -> bool {
    *st == State::Stopped
}

fn running(st: &State) -> bool {
    *st != State::Stopped
}

fn change_circuit(s: &mut Session) -> Outcome {
    let Some(was) = choose(s, stopped)? else { return Ok(()) };
    let Some(c) = ask_circuit(s, was.kind, Some(&was))? else { return Ok(()) };
    match s.server.irs.put(&c) {
        Ok(_) => s.say("Done.")?,
        Err(e) => s.say(&e.to_string())?,
    }
    Ok(())
}

fn delete_circuit(s: &mut Session) -> Outcome {
    let Some(c) = choose(s, stopped)? else { return Ok(()) };
    if s.confirm("Confirm deletion of circuit")? {
        let _ = s.server.irs.delete(c.id);
        s.say("Done.")?;
    }
    Ok(())
}

fn start_circuit(s: &mut Session) -> Outcome {
    let Some(c) = choose(s, stopped)? else { return Ok(()) };
    s.say(&format!("Acquire connection for \"{}\"", c.label()))?;
    match (s.server.irs.start(&c), c.kind) {
        (Ok(()), Kind::X25) => s.say(&format!("X.25 SVC call to {} has been started.", remote(&c)))?,
        (Ok(()), _) => s.say("Done.")?,
        (Err(why), _) => s.say(&why)?,
    }
    Ok(())
}

/// An X.25 SVC's remote host (its X.121 address).
fn remote(c: &Circuit) -> &str {
    c.phones.first().map_or("", |p| p.0.as_str())
}

fn stop_circuit(s: &mut Session) -> Outcome {
    let Some(c) = choose(s, running)? else { return Ok(()) };
    s.server.irs.stop(c.id);
    if c.kind == Kind::X25 {
        return s.say(&format!("X.25 SVC call to {} has been stopped. Circuit: {}", remote(&c), c.description)).map_err(Stop::from);
    }
    s.say("Done.").map_err(Stop::from)
}

fn net_text(net: [u8; 4]) -> String {
    format::number(u64::from(u32::from_be_bytes(net)))
}

/// Where the circuit's line goes, as List Circuits shows a port.
fn location(c: &Circuit) -> String {
    match c.kind {
        Kind::X25 => format!("X.25 SVC to {}, line to {}", remote(c), c.line),
        Kind::AutoDialed => format!("{}, {} phone number(s)", c.kind.text(), c.phones.len()),
        _ if c.line.starts_with(':') => format!("{}, answering at port {}", c.kind.text(), &c.line[1..]),
        _ => format!("{}, line to {}", c.kind.text(), c.line),
    }
}

fn list_circuits(s: &mut Session) -> Outcome {
    let irs = s.server.irs.clone();
    let mut out = String::new();
    for c in irs.circuits().unwrap_or_default() {
        out.push_str(&format!("{} ({})\n", c.description, location(&c)));
        out.push_str(&format!("   Circuit is {}, {}bps.\n", if c.full_duplex { "full duplex" } else { "half duplex" }, c.bps()));
        if c.autostart {
            out.push_str("   Circuit is auto-started.\n");
        }
        if let Some(n) = c.clusternet {
            out.push_str(&format!("   Circuit is part of clusternet {}.\n", format::number(u64::from(n))));
        }
        match irs.state(c.id) {
            State::Stopped => out.push_str("   Status: stopped.\n"),
            State::Acquired => out.push_str("   Status: port has been acquired.\n"),
            State::Up { name, address, net } => {
                out.push_str(&format!("   Status: connected to {name} ({address}).\n"));
                let mut nets = vec![net_text(net)];
                nets.extend(irs.routes().iter().filter(|r| r.circuit == c.id && r.net != net).map(|r| net_text(r.net)));
                out.push_str(&format!("   Networks reached: {}.\n", nets.join(", ")));
            }
        }
    }
    out.push_str("Done.\n");
    s.term.put(&out).map_err(Stop::from)
}

fn list_routes(s: &mut Session) -> Outcome {
    let irs = s.server.irs.clone();
    let circuits = irs.circuits().unwrap_or_default();
    let routes = irs.routes();
    if routes.is_empty() {
        return s.say("No networks are reached through the Internetwork Routing Service.").map_err(Stop::from);
    }
    let mut out = format!("{:<16}{:<8}{}\n", "Network", "Hops", "Circuit");
    for r in routes {
        let via = circuits.iter().find(|c| c.id == r.circuit).map(Circuit::label).unwrap_or_default();
        out.push_str(&format!("{:<16}{:<8}{via}\n", net_text(r.net), r.delay - 1));
    }
    out.push_str("Done.\n");
    s.term.put(&out).map_err(Stop::from)
}

fn date(unix: i64) -> String {
    let t = DateTime::from_unix(unix + host_utc_offset());
    format!("{} {}, {:02} {:02}:{:02}:{:02}", ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][(t.month as usize).clamp(1, 12) - 1], t.day, t.year.rem_euclid(100), t.hour, t.minute, t.second)
}

fn show_statistics(s: &mut Session) -> Outcome {
    const CHOICES: [&str; 3] = ["Statistics since server was booted", "Incremental statistics since reset", "Reset statistics counters"];
    let Some(i) = s.choose("Interval choices", &CHOICES.map(String::from))? else { return Ok(()) };
    let irs = s.server.irs.clone();
    if i == 2 {
        irs.reset_statistics();
    }
    let now = crate::store::now_unix();
    let mut out = format!("Statistics at {}  {}\n", date(now), CHOICES[i]);
    let circuits = irs.circuits().unwrap_or_default();
    let (base, packets, bytes) = if i == 0 {
        (s.server.started, irs.forwarded_packets.load(Relaxed), irs.forwarded_bytes.load(Relaxed))
    } else {
        let (t, p, b, _) = irs.since_reset(0);
        (t, p, b)
    };
    let span = (now - base).max(0);
    out.push_str(&format!("{} days, {} hours, {} minutes (since {})\n", span / 86_400, span % 86_400 / 3600, span % 3600 / 60, date(base)));
    out.push_str(&format!("{packets:>9}  packets forwarded\n{bytes:>9}  bytes forwarded\n"));
    for c in circuits.iter().filter(|c| irs.state(c.id) != State::Stopped || irs.counters(c.id).snapshot() != Snapshot::default()) {
        let n = if i == 0 { irs.counters(c.id).snapshot() } else { irs.since_reset(c.id).3 };
        let secs = span.max(1) as u64;
        match (c.kind, irs.x25().ok().flatten()) {
            (Kind::X25, Some(net)) => out.push_str(&format!("{} (X.25 SVC, X.25 network \"{}\").\n", c.description, net.description)),
            _ => out.push_str(&format!("Circuit: {}\n", c.description)),
        }
        for (v, what) in [
            (n.packets_sent, "packets sent"),
            (n.bytes_sent, "bytes sent"),
            (n.packets_received, "packets received"),
            (n.bytes_received, "bytes received"),
            (n.packets_rejected, "packets rejected"),
            (n.connections, "connection established count"),
            (n.no_answer, "no response count"),
            (n.bytes_sent * 8 / secs, "bps sent"),
            (n.bytes_received * 8 / secs, "bps received"),
            ((n.bytes_sent + n.bytes_received) * 8 / secs, "bps throughput (sent plus received)"),
        ] {
            if v != 0 || matches!(what, "packets sent" | "packets received") {
                out.push_str(&format!("{v:>9}  {what}\n"));
            }
        }
    }
    if let Some(net) = irs.x25().ok().flatten() {
        out.push_str(&format!("Statistics for X.25 network: {}.\n", net.description));
        if !irs.svcs().iter().any(|c| irs.state(c.id) != State::Stopped) {
            out.push_str("X.25 network not started.\n");
        }
    }
    s.term.put(&out).map_err(Stop::from)
}
