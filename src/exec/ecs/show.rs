//! What the port commands show (Services 11.2 ShowPortImpl, DeletePorts
//! and ECSOperatorCommandImpl3 and 4): items after each other on a line,
//! parted by commas and ended with a period.

use super::super::{INDENT, Outcome, Session, Stop};
use super::short;
use crate::catalog::Service;
use crate::ecs::hosts::{self as host, Family, Host, LANGUAGES};
use crate::ecs::ssh::PrivateKey;
use crate::ecs::{ciu_slot, Port, Protocol, CIU_PORTS, DATA_BITS, PARITIES, SPEEDS, STOP_BITS, USES};
use crate::server::Run;
use std::sync::atomic::Ordering;

/// One line of items.
fn line<const N: usize>(items: [String; N]) -> String {
    format!("{}.", items.join(", "))
}

fn label(table: &[&'static str], n: u8) -> &'static str {
    table.get(usize::from(n)).copied().unwrap_or("ERROR[Enumeration]")
}

fn header(p: &Port) -> String {
    line([format!("Name: {}", short(&p.name)), description(p)])
}

fn description(p: &Port) -> String {
    format!("Description: {}", p.description)
}

/// "Local port: 2" or "CIU port: B2".
fn place(p: &Port) -> String {
    let what = if ciu_slot(p.line).is_some() { "CIU port" } else { "Local port" };
    format!("{what}: {}", port_number(p))
}

/// A port's number as listings give it: the local line, or the CIU
/// port (A1 .. B4).
fn port_number(p: &Port) -> String {
    ciu_slot(p.line).map_or_else(|| p.line.to_string(), |(_, slot)| CIU_PORTS[usize::from(slot)].to_string())
}

fn port_use(p: &Port) -> String {
    let name = match p.family() {
        None | Some(Family::Ibm3270) => label(USES, p.usage),
        Some(_) => use_text(p),
    };
    // A port for both is a dial-in one on which preemption is allowed.
    format!("Port use: {}", if p.dial_in() { USES[1] } else { name })
}

fn preemption(p: &Port) -> String {
    format!("Preemption: {}", if p.emulation() { "allowed" } else { "forbidden" })
}

fn speed(p: &Port) -> String {
    format!("Line speed: {}", label(SPEEDS, p.speed))
}

fn duplex(p: &Port) -> String {
    format!("Port duplex: {}", if p.full_duplex { "full duplex" } else { "half duplex" })
}

fn synchronous(p: &Port) -> String {
    let what = match (p.bit_synchronous(), p.bsc()) {
        (true, _) => "bit synchronous",
        (_, true) => "byte synchronous",
        _ => "asynchronous",
    };
    format!("Synchronous capability: {what}")
}

fn data_bits(p: &Port) -> String {
    format!("Data bits/character: {}", label(DATA_BITS, p.data_bits))
}

fn stop_bits(p: &Port) -> String {
    format!("Stop bits: {}", label(STOP_BITS, p.stop_bits))
}

fn parity(p: &Port) -> String {
    format!("Parity: {}", label(PARITIES, p.parity))
}

fn autodialer(p: &Port) -> String {
    format!("Autodialer: {}", p.dialer.label())
}

fn access(p: &Port) -> String {
    format!("Access control: {}", if p.access.is_empty() { "World" } else { &p.access })
}

fn port_type(p: &Port) -> String {
    format!("Port type: {}", if p.dce { "modem (DCE)" } else { "terminal (DTE)" })
}

fn encoding(p: &Port) -> String {
    format!("Encoding: {}", if p.nrzi { "nrzi" } else { "nrz" })
}

/// A character's code in octal, with its B.
fn octal(n: u8) -> String {
    format!("{n:o}{}", if n > 7 { "B" } else { "" })
}

fn flow_control(p: &Port) -> String {
    p.flow.map_or("Flow control: none".to_string(), |(on, off)| format!("Flow control: XOff/XOn, XOn: {}, XOff: {}", octal(on), octal(off)))
}

/// Drongo's own lines: where the port's line goes and how it talks there,
/// and where its callers come in.
fn addresses(s: &Session, p: &Port) -> Vec<String> {
    let given = |a: &str| if a.is_empty() { "none".to_string() } else { a.to_string() };
    let mut lines = Vec::new();
    if p.emulation() {
        lines.push(line([format!("Host address: {}", given(&p.host))]));
        if !p.host.is_empty() {
            let protocol = format!("Protocol: {}", p.protocol.label());
            lines.push(match p.protocol {
                Protocol::Raw => line([protocol]),
                Protocol::Automatic | Protocol::Telnet => line([protocol, format!("Terminal type: {}", given(&p.terminal_type))]),
                Protocol::Ssh => line([
                    protocol,
                    format!("Terminal type: {}", given(&p.terminal_type)),
                    format!("SSH user: {}", given(&p.ssh_user)),
                    format!("SSH key: {}", match p.ssh_key {
                        PrivateKey::None => "none",
                        PrivateKey::Pem(_) => "configured",
                        PrivateKey::Unreadable(_) => "can no longer be read",
                    }),
                    format!("SSH host's key: {}", s.server.ecs.host_key(p).map_or_else(|| "none yet".to_string(), |k| k.fingerprint)),
                ]),
            });
        }
    }
    if p.dial_in() {
        lines.push(line([format!("Dial-in address: {}", given(&p.dial_in))]));
    }
    lines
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

fn all_ports(s: &Session) -> Vec<Port> {
    s.server.ecs.ports().unwrap_or_default()
}

/// List RS232C Ports: the server's own ports, then each Communication
/// Interface Unit's.
pub(super) fn list_ports(s: &mut Session) -> Outcome {
    let ports = all_ports(s);
    let mut groups = vec![("Local Ports".to_string(), None)];
    groups.extend(s.server.ecs.cius().unwrap_or_default().iter().map(|c| (format!("Ports on CIU: {}", short(&c.name)), Some(c.number))));
    s.say("port   name   owning service type   description")?;
    for (title, ciu) in groups {
        s.say(&title)?;
        let mut none = true;
        for p in ports.iter().filter(|p| ciu_slot(p.line).map(|(n, _)| n) == ciu) {
            none = false;
            let description = if p.description.is_empty() { "None" } else { &p.description };
            s.say(&format!(" {},  {},  {},  {description}", port_number(p), short(&p.name), use_text(p)))?;
        }
        if none {
            s.say("None")?;
        }
    }
    Ok(())
}

/// List All RS232C Ports (DeletePorts entries 1 and 3): everything about
/// each port this server keeps.
pub(super) fn list_all_ports(s: &mut Session) -> Outcome {
    let ports = all_ports(s);
    if ports.is_empty() {
        return s.say("None").map_err(Stop::from);
    }
    for p in ports {
        let p = &p;
        let mut lines = vec![String::new(), header(p)];
        lines.push(if p.dial_in() { line([place(p), port_use(p), preemption(p)]) } else { line([place(p), port_use(p)]) });
        lines.push(line([speed(p), synchronous(p)]));
        let asynchronous = p.family().is_none();
        lines.push(if asynchronous { line([data_bits(p), parity(p), stop_bits(p)]) } else { line([data_bits(p), parity(p)]) });
        lines.push(line([access(p)]));
        lines.push(line([port_type(p), duplex(p), "Echoing: application".to_string()]));
        lines.push(if p.bit_synchronous() { line([autodialer(p), encoding(p)]) } else { line([autodialer(p)]) });
        if asynchronous {
            lines.push(line([flow_control(p)]));
        }
        lines.extend(addresses(s, p));
        s.say(&lines.join("\n"))?;
    }
    Ok(())
}

/// Describe RS232C Port (ECSOperatorCommandImpl3 entries 11 and 17).
pub(super) fn describe_port(s: &mut Session) -> Outcome {
    let Some(p) = super::choose_port(s, "Which port")? else { return Ok(()) };
    let p = &p;
    let mut lines = vec![
        line([format!("Name: {}", short(&p.name)), format!(" Line Number: {}", p.line)]),
        line([speed(p), format!(" {}", place(p))]),
        line([description(p)]),
        line([duplex(p), format!(" {}", synchronous(p))]),
        line([port_use(p)]),
    ];
    if let Some(f) = p.family() {
        if f == Family::Ibm3270 {
            if p.bit_synchronous() {
                lines.push(line([autodialer(p)]));
            }
            lines.push(line([encoding(p)]));
        }
        lines.extend(default_host(s, p, f));
    } else {
        if p.dial_in() {
            lines.push(line([preemption(p)]));
            let its = if p.auto_its { "Dial-in user will be automatically connected to local ITS." } else { "Dial-in user will be given choice of connections." };
            lines.push(its.to_string());
        }
        lines.push(line([data_bits(p), format!(" {}", stop_bits(p)), format!(" {}", parity(p))]));
        if p.emulation() {
            lines.push(line([autodialer(p)]));
            lines.push(line([access(p)]));
        }
        lines.push(line([port_type(p)]));
        if !p.dce {
            lines.push(line([flow_control(p)]));
        }
        lines.extend(addresses(s, p));
    }
    s.say(&lines.join("\n")).map_err(Stop::from)
}

/// The host a port reaches by default, controller by controller.
fn default_host(s: &Session, p: &Port, f: Family) -> Vec<String> {
    let name = s.server.ecs.default_host(&p.name, f).ok().flatten();
    let found = name.and_then(|n| s.server.ecs.host(f, &n).ok().flatten());
    let Some(h) = found else { return vec!["Default Host Name: None.".to_string()] };
    let mut lines = vec![format!("Default Host Name: {}.", short(&h.name))];
    if !h.phone.is_empty() {
        lines.push(format!("Phone Number:   {}.", h.phone));
    }
    lines.push(format!("Default Host Description: {}.", if h.description.is_empty() { "None" } else { &h.description }));
    lines.extend(controllers(&h, p));
    lines
}

fn controllers(h: &Host, p: &Port) -> Vec<String> {
    let n = crate::chs::Name::parse(&h.name, &crate::chs::Name::default());
    let link = host::link_text(host::link_word(h.family, p.bsc()));
    let mut lines = Vec::new();
    for c in &h.controllers {
        lines.push(line([format!("Controller Address: {}", c.address), format!(" Number of Ports on Controller: {}", c.ports)]));
        lines.push(line([format!("Language: {}", label(&LANGUAGES, c.language)), format!("  RS232C port: {}", short(&h.port))]));
        let size = format!("Buffer Size: {}", c.buffer);
        lines.push(match (h.family, c.xid.as_str()) {
            (Family::Ibm3270, "") => line([format!("Link Type: {link}"), format!(" {size}")]),
            (Family::Ibm3270, xid) => line([format!("Link Type: {link}"), format!("XID:  {xid}"), format!(" {size}")]),
            _ => line([format!("Link Type: {link}"), format!("      {size}")]),
        });
        lines.push("Access control: .".to_string());
        for i in 0..c.ports {
            let group = match c.group(i) {
                "" => "World".to_string(),
                g => crate::chs::Name::parse(g, &crate::chs::Name::new("", &n.domain, &n.organization)).to_string(),
            };
            lines.push(format!("    for port {i}:   {group}."));
        }
    }
    lines
}

/// Show RS232C Port Statistics, with "All ports" offered after the
/// ports: an asynchronous port's session and since-boot statistics, a host
/// port's controller and device statistics.
pub(super) fn show_statistics(s: &mut Session) -> Outcome {
    let ports = all_ports(s);
    if ports.is_empty() {
        return s.say("None").map_err(Stop::from);
    }
    let mut names: Vec<&str> = ports.iter().map(|p| short(&p.name)).collect();
    names.push("All ports");
    let i = s.choose_default("Which port", &names, None)?;
    let now = crate::time::DateTime::now().unix_seconds();
    for p in ports.get(i).map_or(ports.as_slice(), std::slice::from_ref) {
        let mut lines = vec![header(p)];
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

/// An asynchronous port (ECSOperatorCommandImpl4 entries 6 and 7): its
/// state, its session while it is in use, then its use since the server
/// started.  A Drongo line has no parity errors.
fn line_statistics(s: &Session, p: &Port, now: i64) -> Vec<String> {
    let st = s.server.ecs.statistics(p.line);
    let n = |c: &std::sync::atomic::AtomicU64| c.load(Ordering::Relaxed);
    let session = st.session.lock().unwrap_or_else(|p| p.into_inner()).clone().filter(|x| x.end.is_none());
    let listening = p.dial_in() && !p.dial_in.is_empty() && s.server.state(Service::ExternalCommunication) == Some(Run::Started);
    let state = match session {
        Some(_) => "in use",
        None if listening => "listening",
        None => "idle",
    };
    let mut lines = vec![format!("Current state: {state}")];
    let current = session.as_ref().map_or(0, |x| now - x.start);
    match session {
        None => lines.push("No session statistics available.".to_string()),
        Some(x) => {
            let user = if x.user.is_empty() { "no user" } else { &x.user };
            lines.push(format!("User: {user}. Session Length: {}", minutes(now - x.start)));
            lines.push(line([speed(p), data_bits(p), stop_bits(p), parity(p)]));
            lines.push(format!("Total characters sent: {}. Total characters received: {}.", n(&st.sent) - x.at_start.0, n(&st.received) - x.at_start.1));
            lines.push("Parity errors: 0. Percentage of characters with parity error: 0%.".to_string());
        }
    }
    let c = *st.connect.lock().unwrap_or_else(|p| p.into_inner());
    let up = (now - s.server.started).max(1);
    let used = i64::try_from(c.total).unwrap_or(i64::MAX).saturating_add(current);
    lines.push(format!("Since boot: Total time: {}. Number of connections: {}. Percent utilized: {}%", minutes(up), n(&st.connections), (used * 100 / up).min(100)));
    let secs = |t: u64| minutes(i64::try_from(t).unwrap_or(i64::MAX));
    lines.push(format!("{INDENT}Connect time: Total: {}. Minimum: {}. Maximum: {}.", secs(c.total), secs(c.min.unwrap_or(0)), secs(c.max)));
    lines.push(format!("{INDENT}Total characters sent: {}. Total characters received: {}.", n(&st.sent), n(&st.received)));
    lines.push(format!("{INDENT}Parity errors: 0. Percentage of characters with parity error: 0%."));
    lines
}

/// A host emulation port (ECSOperatorCommandImpl4 entries 5, 8 and 10):
/// the controller's time since the service started, its users (out of
/// 8 devices, in Services' integer arithmetic) and errors (none on a
/// Drongo line), then each device used since the server started.  Only
/// while the External Communication Service runs.
fn host_statistics(s: &Session, p: &Port, f: Family, now: i64) -> Vec<String> {
    if s.server.state(Service::ExternalCommunication) != Some(Run::Started) {
        return vec!["No statistics available.".to_string()];
    }
    let sessions = s.server.ecs.sessions(f);
    let devices: Vec<(u16, host::Device)> = s.server.ecs.hosts_on(&p.name).unwrap_or_default().iter().filter(|h| h.family == f).flat_map(|h| sessions.devices(&h.name)).collect();
    let users = devices.iter().filter(|(_, d)| d.end.is_none()).count();
    let since = sessions.started().unwrap_or(s.server.started);
    let mut lines = vec![
        format!("Controller: Total time: {}. Current number of users: {users}. Percent utilized: {}%", minutes(now - since), users * 1000 / 80),
        format!("{INDENT}Errors: 0, Percent transmission errors 0%."),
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
