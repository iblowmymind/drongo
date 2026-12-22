//! The diagnostics the Test command makes available (Services 11.2
//! DiagnosticsConfig; Basic Troubleshooting of Network Services, "Server
//! on-line diagnostics"): Show Ethernet Statistics counts the services'
//! own interface; the tests of hardware Drongo has not got (an 873
//! Communication Interface Unit, an auto-dialer, RS-232C lines) answer
//! as the Services software does when that hardware is absent.

use super::format::{Misplaced, Place};
use super::{format, Access, Command, Outcome, Session, Stop};
use crate::chs::{self, Name};
use crate::net::EtherCount;
use crate::time::{host_utc_offset, DateTime};
use crate::xns::idp::Addr;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: None, access, when: diagnostics, run }
}

pub static COMMANDS: &[Command] = &[
    Command { words: "Test", context: None, access: Access::Enabled, when: super::always, run: test },
    cmd("Dialer", Access::Enabled, dialer),
    cmd("CIU", Access::Enabled, ciu),
    cmd("Echo", Access::Enabled, echo),
    cmd("List Servers", Access::Enabled, list_servers),
    cmd("Terminal", Access::Enabled, terminal),
    cmd("RS232C", Access::Enabled, rs232c),
    cmd("Show Ethernet Statistics", Access::Enabled, show_ethernet_statistics),
];

fn diagnostics(s: &Session) -> bool {
    s.diagnostics.is_some()
}

/// What the diagnostics keep for one Executive: the counters at the last
/// Reset statistics counters, and when.
#[derive(Clone, Copy, Debug, Default)]
pub struct Diagnostics {
    pub reset: Option<(EtherCount, i64)>,
}

fn test(s: &mut Session) -> Outcome {
    if s.diagnostics.is_none() {
        s.diagnostics = Some(Diagnostics::default());
    }
    s.say("The Diagnostics commands are now available.").map_err(Stop::from)
}

fn dialer(s: &mut Session) -> Outcome {
    s.say("No RS232C port with dialer found. Test aborted.").map_err(Stop::from)
}

fn rs232c(s: &mut Session) -> Outcome {
    // Drongo's ports are lines to Telnet hosts: there is no RS-232C
    // hardware to loop back.
    let line = match s.server.ecs.ports() {
        Ok(p) if !p.is_empty() => "The RS232C software is not running. Cannot do test.",
        _ => "No RS232C port found. Test aborted.",
    };
    s.say(line).map_err(Stop::from)
}

const CHOICES: [&str; 3] = ["Statistics since server was booted", "Incremental statistics since reset", "Reset statistics counters"];

/// Show Ethernet Statistics (Services 11.2 ShowEtherStatImpl): since boot
/// (entry 4) shows the counts with no rates; incremental (entry 8) shows
/// the counts since the reset and the rates, or, with no reset yet, the
/// heading and "No statistics first time around"; reset (entry 7) shows
/// what incremental would, then takes the counters as the new base and
/// says "Statistics counters reset".
fn show_ethernet_statistics(s: &mut Session) -> Outcome {
    let items: Vec<String> = CHOICES.iter().map(|c| (*c).to_string()).collect();
    let Some(choice) = s.choose("Interval choices:", &items)? else { return Ok(()) };
    let now = DateTime::now().unix_seconds();
    let count = s.server.ethernet.read();
    let booted = s.server.started;
    let diag = s.diagnostics.get_or_insert_with(Diagnostics::default);
    let text = match (choice, diag.reset) {
        (0, _) => statistics(Some((count, booted)), now, " since server was booted", false),
        (_, base) => statistics(base.map(|(b, at)| (count.since(b), at)), now, " since reset", true),
    };
    let text = if choice == 2 {
        diag.reset = Some((count, now));
        format!("{text}Statistics counters reset\n")
    } else {
        text
    };
    s.term.put(&text).map_err(Stop::from)
}

/// How long `seconds` is, as ShowEtherStatImpl entry 5 says it: days,
/// hours, minutes and seconds, each only when not 0, singular at 1, parted
/// by ", ".
pub fn elapsed(seconds: u64) -> String {
    let parts = [(seconds / 86400, "day"), (seconds / 3600 % 24, "hour"), (seconds / 60 % 60, "minute"), (seconds % 60, "second")];
    parts.iter().filter(|(n, _)| *n > 0).map(|(n, unit)| format!("{n} {unit}{}", if *n == 1 { "" } else { "s" })).collect::<Vec<_>>().join(", ")
}

/// One count as DiagnosticsImpl entry 16 puts it: the number right in ten
/// columns (format 0x200a: base 10, 10 columns), twelve blanks, the name.
fn count_line(out: &mut String, name: &str, n: u64) {
    out.push_str(&format!("{n:>10}{:12}{name}\n", ""));
}

/// The statistics as ShowEtherStatImpl entries 2 and 6 list them: the
/// heading "Statistics at <now><label>" and a blank line, then, with a
/// base, how long since it and " (since <base time>)", the echo server's
/// two counts, then each other counter only when it is not 0 (Packets
/// Received, Words Received, the receive errors, Packets sent, Words Sent,
/// the send errors, then packets sent after each number of collisions:
/// none on an emulated Ethernet), then, for an increment, the rates in
/// bits per second (entry 1: words times 16 over the seconds; none when no
/// time has passed).  With no base, "No statistics first time around".
pub fn statistics(counted: Option<(EtherCount, i64)>, now: i64, label: &str, rates: bool) -> String {
    let at = |t: i64| format::date(DateTime::from_unix(t + host_utc_offset()));
    let mut out = format!("Statistics at {}{label}\n\n", at(now));
    let Some((c, since)) = counted else {
        out.push_str("No statistics first time around--counters don't have a base time\n");
        return out;
    };
    let seconds = u64::try_from(now - since).unwrap_or(0);
    out.push_str(&format!("{} (since {})\n", elapsed(seconds), at(since)));
    count_line(&mut out, "Echo server packets echoed", c.echoed);
    count_line(&mut out, "Echo server bytes echoed", c.echo_bytes);
    for (name, n) in [("Packets Received", c.received), ("Words Received", c.words_received), ("Packets sent", c.sent), ("Words Sent", c.words_sent)] {
        if n != 0 {
            count_line(&mut out, name, n);
        }
    }
    if rates && seconds > 0 {
        let bps = |words: u64| if words < 0x1000_0000 { (words << 4) / seconds } else { (words / seconds) << 4 };
        count_line(&mut out, "Bits per second received", bps(c.words_received));
        count_line(&mut out, "Bits per second sent", bps(c.words_sent));
    }
    out
}

#[cfg(test)]
mod tests;

/// How long an echo is waited for before it counts as timed out
/// (Drongo's; the Services value is not known).
const ECHO_WAIT: std::time::Duration = std::time::Duration::from_secs(2);
/// The echo packet sizes Services asks for, in bytes; a packet's first
/// two are its sequence number (Services keeps the answer less 2).
const ECHO_SIZES: std::ops::RangeInclusive<u32> = 2..=512;
/// The longest delay between packets Services takes, in milliseconds.
const MAX_DELAY: u32 = 32767;
/// Results are shown this often while the test runs.
const INTERMEDIATE: std::time::Duration = std::time::Duration::from_secs(45);
const PATTERNS: [&str; 4] = ["All 0's", "All 1's", "Constant", "Incrementing"];

/// An echo test's counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EchoCounts {
    pub attempted: u64,
    pub good: u64,
    pub late: u64,
    pub timed_out: u64,
    pub unexpected: u64,
    pub bad_data: u64,
    /// Round trips of the good packets, in milliseconds.
    pub delay_total: u64,
}

impl EchoCounts {
    pub fn text(&self, title: &str) -> String {
        let avg = self.delay_total.checked_div(self.good).unwrap_or(0);
        let pct = (self.good * 100).checked_div(self.attempted).unwrap_or(0);
        format!(
            "{title}\nTotal number of packets attempted = {}\nTotal number of good packets received = {}\nNumber of late packets = {}\nNumber of timed-out packets = {}\nNumber of unexpected packets = {}\nAverage round trip delay in milliseconds = {avg}\nPercent packets transmitted that were received correctly = {pct}\n",
            self.attempted, self.good, self.late, self.timed_out, self.unexpected
        )
    }
}

/// The data of echo packet `n` bytes long in `pattern`.
pub fn echo_data(pattern: usize, constant: u8, n: usize) -> Vec<u8> {
    (0..n)
        .map(|i| match pattern {
            0 => 0,
            1 => 0xff,
            2 => constant,
            _ => i as u8,
        })
        .collect()
}

/// What "?" at the echo destination prompt shows.
const ECHO_HELP: &str = "examples of name: Ajax\n              or: Ajax:Acme South\n              or: Ajax:Acme South:Xerox\nexamples of address (in decimal): 0-065.2-852-457-127.\n               or     (in octal): 74B.25200004562B.\n               or       (in hex): 3CH.0AA000011H.\n               or (mixed format): 65D.2AA60B179H.";

/// Where a typed name or address is, as far as this server knows by
/// itself.
pub(super) enum Whereabouts {
    At(Addr),
    /// To be looked up in the Clearinghouse, and on another network than it
    /// says if one was typed.
    Named { net: Option<[u8; 4]>, name: String },
}

/// Take a typed name or address apart; what is left out is this server's
/// own, and so is "ME".
pub(super) fn whereabouts(server: &crate::server::Server, typed: &str) -> Result<Whereabouts, Misplaced> {
    let here = server.here();
    let at = |net: Option<[u8; 4]>, host: Option<[u8; 6]>| Whereabouts::At(Addr { net: net.unwrap_or(here.net), host: host.unwrap_or(here.host), socket: 0 });
    Ok(match format::place(typed)? {
        Place::Address { net, host } => at(net.map(u32::to_be_bytes), host),
        Place::Named { net, name } if name.eq_ignore_ascii_case("ME") => at(net.map(u32::to_be_bytes), None),
        Place::Named { net, name } => Whereabouts::Named { net: net.map(u32::to_be_bytes), name },
    })
}

/// Where an echo goes or comes from (`prompt`): a name looked up in the
/// Clearinghouse, or a network address.
fn echo_destination(s: &mut Session, prompt: &str) -> Result<Option<Addr>, Stop> {
    loop {
        let typed = s.ask_help(prompt, ECHO_HELP)?;
        if typed.is_empty() {
            return Ok(None);
        }
        let (net, name) = match whereabouts(&s.server, &typed) {
            Ok(Whereabouts::At(a)) => return Ok(Some(a)),
            Ok(Whereabouts::Named { net, name }) => (net, name),
            Err(part) => {
                again(s, match part {
                    Misplaced::Network => "! invalid net number format.",
                    Misplaced::Host => "! invalid host number format.",
                    Misplaced::Socket => "! invalid socket number format.",
                })?;
                continue;
            }
        };
        let (d, o) = s.server.domain();
        let n = Name::parse(&name, &Name::new("", &d, &o));
        let too_long = [
            (n.object.len() > chs::MAX_OBJECT, "! Local name is too long"),
            (n.domain.len() > chs::MAX_DOMAIN, "! Domain name is too long"),
            (n.organization.len() > chs::MAX_ORGANIZATION, "! Organization name is too long"),
        ];
        if let Some((_, why)) = too_long.into_iter().find(|(long, _)| *long) {
            again(s, why)?;
            continue;
        }
        if let Some((_, at)) = crate::xns::client::clearinghouse::locate(&s.server.client, &s.server.chs, &n, None) {
            return Ok(Some(Addr { net: net.unwrap_or(at.net), ..at }));
        }
        match s.server.chs.retrieve_item(&n, chs::property::ADDRESS_LIST) {
            Ok(_) | Err(chs::Error::Property(..)) => again(s, "! could not look up name in the Clearinghouse.")?,
            Err(e) => again(s, super::selfreg::clearinghouse_problem(&e))?,
        }
    }
}

/// Say what is wrong with an answer, which is then asked for again.
fn again(s: &mut Session, why: &str) -> Outcome {
    s.say(why)?;
    s.say("Please try again.").map_err(Stop::from)
}

/// Echo: packets to another machine's echo socket and back, until Break
/// (Ctrl-C), with the Services 11.2 diagnostics' questions in their order
/// (EchoTestImpl), feedback characters and results.  A remote source is
/// asked for, but Drongo starts no test on another server (Services does
/// that with Courier program 50).
fn echo(s: &mut Session) -> Outcome {
    use super::term::Term as _;
    let remote = s.choose_default("Echo Source:", &["Local", "Remote"], Some(0))? == 1;
    let here = s.server.here();
    let from = if remote {
        let Some(a) = echo_destination(s, "Echo source name or address")? else { return Ok(()) };
        a
    } else {
        Addr { net: here.net, host: here.host, socket: 0 }
    };
    let Some(to) = echo_destination(s, "Echo destination name or address")? else { return Ok(()) };
    if to.net == from.net && to.host == from.host {
        return s.say("Echo test source and destination identical.  Test not run.").map_err(Stop::from);
    }
    if from.net != here.net || from.host != here.host {
        return s.say("Echo source is remote.\nDrongo does not start an echo test on another server.  Test not run.").map_err(Stop::from);
    }
    let feedback = s.confirm("Display real-time feedback ?")?;
    let items: Vec<String> = PATTERNS.iter().map(|p| (*p).to_string()).collect();
    let pattern = s.choose("Data pattern:", &items)?.unwrap_or(0);
    let constant = if pattern == 2 { s.ask_number("Enter constant value", 0..=255, Some(170))? as u8 } else { 0 };
    let min = s.ask_number("Minimum packet size in bytes", ECHO_SIZES, Some(*ECHO_SIZES.start()))?;
    let max = s.ask_number("Maximum packet size in bytes", min..=*ECHO_SIZES.end(), Some(*ECHO_SIZES.end()))?;
    let wait = s.confirm("Wait for response before sending next packet")?;
    let delay = if wait { 0 } else { s.ask_number("Enter delay between packets in milliseconds", 0..=MAX_DELAY, Some(100))? };
    let addr = |a: Addr| format::host_address(u32::from_be_bytes(a.net), a.host, 0);
    let mut text = format!("  Echo Test Parameters\nEcho source is local.\nLocal network Address: {}\nEcho destination: {}\n", addr(Addr { net: here.net, host: here.host, socket: 0 }), addr(to));
    if to.net != here.net {
        text.push_str("Echo partners are on different networks\n");
    }
    text.push_str(&format!("Data pattern: {}\n", PATTERNS[pattern]));
    if wait {
        text.push_str("The test will wait for a response before sending the next packet.\n");
    } else {
        text.push_str(&format!("The test will NOT wait for a response before sending the next packet: Delay between packets = {delay}\n"));
    }
    if feedback {
        text.push_str("Real-time feedback keys:\n        Each '!' represents a successful echo operation.\n        Each '?' represents no packet echoed back during waiting period.\n        Each '#' represents a packet echoed back late.\n        Each '*' represents an unexpected packet received\n        Each '~' represents a packet echoed with bad data but good CRC.\n        Each ':' marks largest size packet has just been transmitted.\n");
    }
    s.term.put(&text)?;
    let echoer = match crate::xns::client::Echoer::open(&s.server.client) {
        Ok(e) => e,
        Err(_) => return s.say("the network is not reachable").map_err(Stop::from),
    };
    s.say("Echo test is started. Press Break key to stop.")?;
    let mut c = EchoCounts::default();
    // Sent and not yet answered: when, and what was sent.
    let mut pending: std::collections::HashMap<u16, (std::time::Instant, Vec<u8>)> = std::collections::HashMap::new();
    let mut timed_out: std::collections::HashSet<u16> = std::collections::HashSet::new();
    let (mut seq, mut size) = (0u16, min);
    let column = std::cell::Cell::new(0usize);
    let mut last_report = std::time::Instant::now();
    let mark = |s: &mut Session, ch: char| -> Result<(), Stop> {
        if feedback {
            s.term.put(&ch.to_string())?;
            column.set(column.get() + 1);
            if column.get() == 64 {
                column.set(0);
                s.term.put("\n")?;
            }
        }
        Ok(())
    };
    loop {
        // Break (Ctrl-C) stops the test; other keys are ignored.
        match s.term.byte_within(std::time::Duration::ZERO) {
            Ok(Some(3)) | Err(_) => break,
            _ => {}
        }
        seq = seq.wrapping_add(1);
        let data = echo_data(pattern, constant, size as usize - 2);
        c.attempted += 1;
        if echoer.send(to, seq, &data).is_ok() {
            pending.insert(seq, (std::time::Instant::now(), data));
        }
        // Answers until this packet's (waiting) or the delay is over.
        let started = std::time::Instant::now();
        let until = if wait { ECHO_WAIT } else { std::time::Duration::from_millis(delay as u64) };
        loop {
            let left = until.saturating_sub(started.elapsed());
            let Some(e) = echoer.recv(left) else { break };
            if let Some((when, sent)) = pending.remove(&e.seq) {
                if e.data.get(..sent.len()) == Some(&sent[..]) {
                    c.good += 1;
                    c.delay_total += when.elapsed().as_millis() as u64;
                    mark(s, '!')?;
                } else {
                    c.bad_data += 1;
                    mark(s, '~')?;
                }
            } else if timed_out.remove(&e.seq) {
                c.late += 1;
                mark(s, '#')?;
            } else {
                c.unexpected += 1;
                mark(s, '*')?;
            }
            if wait && !pending.contains_key(&seq) {
                break;
            }
        }
        let expired: Vec<u16> = pending.iter().filter(|(_, (when, _))| when.elapsed() >= ECHO_WAIT).map(|(k, _)| *k).collect();
        for k in expired {
            pending.remove(&k);
            timed_out.insert(k);
            c.timed_out += 1;
            mark(s, '?')?;
        }
        if timed_out.len() > 1000 {
            timed_out.clear();
        }
        if size >= max {
            mark(s, ':')?;
            size = min;
        } else {
            size = (size + 2).min(max);
        }
        if last_report.elapsed() >= INTERMEDIATE {
            last_report = std::time::Instant::now();
            s.term.put(&format!("\n{}", c.text("Intermediate Results")))?;
            column.set(0);
        }
    }
    s.term.put(&format!("\n{}", c.text("Final Results"))).map_err(Stop::from)
}

/// CIU: wait for an 873 Communication Interface Unit's boot request.
/// Drongo emulates no CIU, so none comes; Break gives up sooner.
fn ciu(s: &mut Session) -> Outcome {
    use super::term::Term as _;
    if s.server.state(crate::catalog::Service::ExternalCommunication) != Some(crate::server::Run::Started) {
        return s.say("NOTE: The External Communication Service's CIU Service is not running. Should run test on local ports only.").map_err(Stop::from);
    }
    s.say("Now manually boot the unit. The test will take 2 minutes.\nPress Break key to abort.")?;
    let end = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while std::time::Instant::now() < end {
        match s.term.byte_within(std::time::Duration::from_millis(500)) {
            Ok(Some(3)) | Err(_) => return Ok(()),
            _ => {}
        }
    }
    s.say("No boot request was received within the time limit.").map_err(Stop::from)
}

/// Terminal: a screen pattern, then each key typed shown back, until
/// Break.  Drongo's addition: Services 11.2 has the word "Terminal" among
/// its diagnostics texts but registers no such command (DiagnosticsImpl),
/// and the server's terminal is whatever reaches the Executive, so there
/// is no keyboard map to draw.
fn terminal(s: &mut Session) -> Outcome {
    let mut pattern = String::new();
    for row in 0..8u8 {
        let line: String = (0..72u8).map(|i| char::from(b'!' + (i + row) % 94)).collect();
        pattern.push_str(&line);
        pattern.push('\n');
    }
    s.term.put(&pattern)?;
    s.say("Press keys to test the keyboard.\nPress Break key to stop.")?;
    loop {
        let k = s.term.key()?;
        if k == 3 {
            return s.say("").map_err(Stop::from);
        }
        s.term.put(&format!("{k:03o} "))?;
    }
}

/// List Servers (Test): the servers registered under a pattern, with
/// their addresses in decimal, octal and hexadecimal (descriptions are
/// not listed: a server's description belongs to its services' entries).
fn list_servers(s: &mut Session) -> Outcome {
    let typed = s.ask_default("Pattern", "*")?;
    if typed.matches(':').count() > 2 {
        return s.say("Error: There are more than 2 \":\"s in name. ").map_err(Stop::from);
    }
    let (d, o) = s.server.domain();
    let pattern = crate::chs::Name::parse(&typed, &crate::chs::Name::new("*", &d, &o));
    // Services 11.2 ListServersImpl entry 2: DiagMessageImplA's messages 3
    // and 5.
    s.say("Press Break key to cancel.")?;
    s.say("Enquiring Network Servers from Clearinghouse...")?;
    let names = s.server.chs.list_objects(&pattern, crate::chs::property::ADDRESS_LIST).unwrap_or_default();
    if names.is_empty() {
        return s.say("No servers found.").map_err(Stop::from);
    }
    let mut out = if pattern.object == "*" { format!("Servers in {}:{}\n", pattern.domain, pattern.organization) } else { format!("Servers matching \"{typed}\"\n") };
    for n in names {
        let full = crate::chs::Name::new(&n, &pattern.domain, &pattern.organization);
        let addr = s.server.chs.retrieve_item(&full, crate::chs::property::ADDRESS_LIST).ok().and_then(|(_, item)| crate::xns::client::clearinghouse::read_addresses(&item).first().copied());
        out.push_str(&format!("{n}\n"));
        if let Some(a) = addr {
            let net = u32::from_be_bytes(a.net);
            let host = a.host.iter().fold(0u64, |h, &b| h << 8 | u64::from(b));
            out.push_str(&format!("    {}\n    {net:o}B.{host:o}B.\n    {}.\n", format::host_address(net, a.host, 0), hex_address(net, host)));
        }
    }
    s.term.put(&out).map_err(Stop::from)
}

/// `3CH.0AA000011H`: hexadecimal numbers start with a numeral.
fn hex_address(net: u32, host: u64) -> String {
    let h = |n: u64| {
        let t = format!("{n:X}");
        if t.starts_with(|c: char| c.is_ascii_digit()) { format!("{t}H") } else { format!("0{t}H") }
    };
    format!("{}.{}", h(u64::from(net)), h(host))
}
