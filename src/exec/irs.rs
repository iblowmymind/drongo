//! The Internetwork Routing Service context (IRS): circuits to other
//! networks, with the prompts and listings of the Internetwork Routing
//! Service 10.0 booklet.  Circuit commands are there while the service is
//! started.  Drongo's lines are TCP connections, so it adds one prompt,
//! where a circuit's line goes; an auto-dialed circuit's phone numbers
//! are `host:port`.  X.25 circuits need an X.25 network, which Drongo
//! does not have.

use super::{format, Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::irs::{valid_line, Circuit, Kind, Snapshot, State, SPEEDS};
use crate::server::Run;
use crate::time::{host_utc_offset, DateTime};
use std::sync::atomic::Ordering::Relaxed;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::InternetworkRouting), access, when: started, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Circuit", Access::Enabled, add_circuit),
    cmd("Change Circuit", Access::Enabled, change_circuit),
    cmd("Delete Circuit", Access::Enabled, delete_circuit),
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

fn list_x25(s: &mut Session) -> Outcome {
    s.say(NO_X25).map_err(Stop::from)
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

fn add_circuit(s: &mut Session) -> Outcome {
    let kinds: Vec<&str> = Kind::ALL.iter().map(|k| k.text()).collect();
    let kind = Kind::ALL[pick(s, "Circuit types", &kinds, None)?];
    if kind == Kind::X25 {
        return s.say(NO_X25).map_err(Stop::from);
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
    match s.server.irs.start(&c) {
        Ok(()) => s.say("Done.")?,
        Err(why) => s.say(&why)?,
    }
    Ok(())
}

fn stop_circuit(s: &mut Session) -> Outcome {
    let Some(c) = choose(s, running)? else { return Ok(()) };
    s.server.irs.stop(c.id);
    s.say("Done.").map_err(Stop::from)
}

fn net_text(net: [u8; 4]) -> String {
    format::number(u64::from(u32::from_be_bytes(net)))
}

/// Where the circuit's line goes, as List Circuits shows a port.
fn location(c: &Circuit) -> String {
    match c.kind {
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
        out.push_str(&format!("Circuit: {}\n", c.description));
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
    s.term.put(&out).map_err(Stop::from)
}
