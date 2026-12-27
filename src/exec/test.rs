//! The diagnostics, the context Test (Services 11.2 DiagnosticsConfig;
//! Basic Troubleshooting of Network Services, "Server on-line
//! diagnostics"), whose commands anyone may give (`DiagnosticsImpl` entry
//! 13 registers them without a test of who asks): the echo test, the
//! servers there are and the Ethernet's counters.  The tests of hardware
//! Drongo has not got (an 873 Communication Interface Unit, an
//! auto-dialer, RS-232C lines) answer as the Services software does when
//! that hardware is absent.

use super::format::{Misplaced, Place};
use super::{format, Access, Command, Context, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{self, Name};
use crate::net::EtherCount;
use crate::server::Run;
use crate::time::DateTime;
use crate::xns::client;
use crate::xns::diagnostics::{Counts, EchoTest, Event, Failure, Pace, Pattern, Plan};
use crate::xns::idp::Addr;
use std::time::{Duration, Instant};

const fn cmd(words: &'static str, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Test), access: Access::Anyone, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Dialer", dialer),
    cmd("CIU", ciu),
    cmd("Echo", echo),
    cmd("List Servers", list_servers),
    cmd("Terminal", terminal),
    cmd("RS232C", rs232c),
    cmd("Show Ethernet Statistics", show_ethernet_statistics),
];

/// What the context says when it is set.
pub(super) const AVAILABLE: &str = "The Diagnostics commands are now available.";
/// The last line of the longer tests.
const DONE: &str = "Done.";

/// Whether the RS-232C tests can begin, once what keeps them is said
/// (`RS232CTestImpl` entry 3): not without the External Communication
/// Service; while it is only stopped, they are for local ports.
fn lines_run(s: &mut Session) -> Result<bool, Stop> {
    let (line, run) = match s.server.state(Service::ExternalCommunication) {
        None => ("The RS232C software is not running. Cannot do test.", false),
        Some(Run::Started) => return Ok(true),
        Some(_) => ("NOTE: The External Communication Service's CIU Service is not running. Should run test on local ports only.", true),
    };
    s.say(line)?;
    Ok(run)
}

/// Dialer: a port of the External Communication Service is a line to a
/// host's Telnet server, so none has a dialer.
fn dialer(s: &mut Session) -> Outcome {
    if lines_run(s)? {
        s.say("No RS232C port with dialer found. Test aborted.")?;
    }
    Ok(())
}

/// RS232C: nor is any port an RS-232C line that could be looped back.
fn rs232c(s: &mut Session) -> Outcome {
    if lines_run(s)? {
        s.say("No RS232C port found. Test aborted.")?;
    }
    Ok(())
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
    let text = match (choice, s.statistics_reset) {
        (0, _) => statistics(Some((count, booted)), now, " since server was booted", false),
        (_, base) => statistics(base.map(|(b, at)| (count.since(b), at)), now, " since reset", true),
    };
    let text = if choice == 2 {
        s.statistics_reset = Some((count, now));
        format!("{text}Statistics counters reset\n")
    } else {
        text
    };
    s.term.put(&text)?;
    s.say(DONE).map_err(Stop::from)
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
/// heading `Statistics at <now><label>` and a blank line, then, with a
/// base, how long since it and " (since <base time>)", the echo server's
/// two counts, then each other counter only when it is not 0 (Packets
/// Received, Words Received, the receive errors, Packets sent, Words Sent,
/// the send errors, then packets sent after each number of collisions:
/// none on an emulated Ethernet), then, for an increment, the rates in
/// bits per second (entry 1: words times 16 over the seconds; none when no
/// time has passed).  With no base, "No statistics first time around".
pub fn statistics(counted: Option<(EtherCount, i64)>, now: i64, label: &str, rates: bool) -> String {
    let at = format::local_date;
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

/// The echo packet sizes Services asks for, in bytes, the sequence number
/// included.
const ECHO_SIZES: std::ops::RangeInclusive<u32> = 2..=512;
/// The longest delay between packets Services takes, in milliseconds.
const MAX_DELAY: u32 = 32767;
/// How long an echo test sends (`EchoTestImpl` entry 20): five minutes,
/// and no more packets than a CARDINAL counts.
const ECHO_DURATION: Duration = Duration::from_secs(300);
/// Results are shown this often while the test runs.
const INTERMEDIATE: Duration = Duration::from_secs(45);
/// How often the keys are looked at while it runs.
const TURN: Duration = Duration::from_millis(50);
/// The data patterns as they are offered (entry 19).
const PATTERNS: [&str; 4] = ["Incrementing", "All 0's", "All 1's", "Constant"];

/// An echo test's counts as `EchoTestImpl` entry 15 shows them: a title
/// between blank lines, the packets attempted and good, what went wrong
/// only when it did, and at the end the average delay and the percentage.
/// Bad data is not told of here.
pub fn echo_results(c: &Counts, last: bool) -> String {
    let mut out = format!("\n{}\n\n", if last { "Final Results" } else { "Intermediate Results" });
    count_line(&mut out, "Total number of packets attempted", c.attempted.into());
    count_line(&mut out, "Total number of good packets received", c.good.into());
    for (name, n) in [("Number of timed-out packets", c.timed_out), ("Number of late packets", c.late), ("Number of unexpected packets", c.unexpected)] {
        if n > 0 {
            count_line(&mut out, name, n.into());
        }
    }
    if last {
        count_line(&mut out, "Average round trip delay in milliseconds", c.average_delay.into());
        let good = (u64::from(c.good) * 100).checked_div(c.attempted.into()).unwrap_or(0);
        count_line(&mut out, "Percent packets transmitted that were received correctly", good);
    }
    out
}

/// A network address in decimal, octal and hexadecimal, three blanks in
/// (`EchoTestImpl` entry 1, `ListServersImpl` entry 4).
fn three_ways(a: Addr) -> String {
    let net = u32::from_be_bytes(a.net);
    let host = a.host.iter().fold(0u64, |h, &b| h << 8 | u64::from(b));
    format!("    = {}. = {net:o}B.{host:o}B. = {}.\n", format::net_and_host(net, a.host), hex_address(net, host))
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

/// One end of an echo test: what it was called, and where it is.
#[derive(Clone)]
struct Partner {
    name: String,
    at: Addr,
}

/// Where an echo goes or comes from (`prompt`): a name looked up in the
/// Clearinghouse, or a network address.
///
/// Offers `last` when there is one, and takes nothing typed for `none`.
fn echo_partner(s: &mut Session, prompt: &str, last: Option<Partner>, none: Option<Partner>) -> Result<Partner, Stop> {
    let offered = last.as_ref().map_or("", |p| p.name.as_str()).to_string();
    loop {
        let typed = super::input::ask_helped(&mut s.term, prompt, super::Echo::Plain, &offered, &mut |t| t.put(&format!("{ECHO_HELP}\n")))?;
        if let Some(last) = last.as_ref().filter(|p| p.name == typed) {
            return Ok(last.clone());
        }
        if typed.is_empty() {
            match &none {
                Some(p) => return Ok(p.clone()),
                None => continue,
            }
        }
        let (net, name) = match whereabouts(&s.server, &typed) {
            Ok(Whereabouts::At(at)) => return Ok(Partner { name: typed, at }),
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
        if let Some((found, at)) = client::clearinghouse::locate(&s.server.client, &s.server.chs, &n, None) {
            return Ok(Partner { name: found.to_string(), at: Addr { net: net.unwrap_or(at.net), ..at } });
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

/// Echo (`EchoTestImpl` entry 20): packets from this server or another to
/// a third machine's echo socket and back, until Break (Ctrl-C).
fn echo(s: &mut Session) -> Outcome {
    let remote = s.choose_default("Echo Source:", &["Local", "Remote"], Some(0))? == 1;
    let here = Partner { name: s.server.name(), at: Addr { net: s.server.here().net, host: s.server.here().host, socket: 0 } };
    // This server named as the source, or none, is local all the same.
    let from = if remote { echo_partner(s, "Echo source name or address", None, Some(here.clone()))? } else { here.clone() };
    let from = Some(from).filter(|f| f.at.host != here.at.host);
    let listed = s.server.echo_tests.listed.lock().ok().and_then(|l| l.clone()).map(|(name, at)| Partner { name, at });
    let to = echo_partner(s, "Echo destination name or address", listed, None)?;
    let feedback = from.is_none() && s.confirm_default("Display real-time feedback ?", false)?;
    let pattern = s.choose_default("Data pattern:", &PATTERNS, Some(0))?;
    let data = match pattern {
        0 => Pattern::Incrementing,
        1 => Pattern::Zeros,
        2 => Pattern::Ones,
        _ => Pattern::Constant(s.ask_number("Enter constant value", 0..=255, Some(170))? as u16),
    };
    let min = s.ask_number("Minimum packet size in bytes", ECHO_SIZES, Some(*ECHO_SIZES.start()))?;
    let max = s.ask_number("Maximum packet size in bytes", ECHO_SIZES, Some(*ECHO_SIZES.end()))?;
    let pace = if s.confirm_default("Wait for response before sending next packet", true)? {
        Pace::Answered
    } else {
        Pace::Every(Duration::from_millis(s.ask_number("Enter delay between packets in milliseconds", 0..=MAX_DELAY, Some(100))?.into()))
    };
    let plan = Plan { to: to.at, count: u16::MAX, duration: ECHO_DURATION, sizes: (min as u16, max as u16), pattern: data, pace, check: true };
    let text = echo_parameters(&here, from.as_ref(), &to, &plan, PATTERNS[pattern], feedback);
    s.term.put(&text)?;
    if from.as_ref().unwrap_or(&here).at.host == to.at.host {
        return s.say("Echo test source and destination identical.  Test not run.").map_err(Stop::from);
    }
    let ep = s.server.client.clone();
    let test = match &from {
        None => EchoTest::here(&ep, plan, feedback),
        Some(f) => EchoTest::there(&ep, f.at, plan),
    };
    match test {
        Ok(test) => {
            if !test.as_planned() {
                s.say("The echo source uses its own parameters.")?;
            }
            match watch(s, &test)? {
            Ok(last) => {
                s.term.put(&echo_results(&last, true))?;
                s.say(DONE).map_err(Stop::from)
            }
            Err(f) => s.say(failure(&f)).map_err(Stop::from),
            }
        }
        Err(f) => s.say(failure(&f)).map_err(Stop::from),
    }
}

/// The parameters of a test as `EchoTestImpl` entry 14 shows them before
/// it starts.
fn echo_parameters(here: &Partner, from: Option<&Partner>, to: &Partner, plan: &Plan, pattern: &str, feedback: bool) -> String {
    let partner = |label: &str, p: &Partner| format!("{label}{}\n{}", p.name, three_ways(p.at));
    let mut text = format!("{}\n  Echo Test Parameters\n\n", format::local_date(crate::store::now_unix()));
    text.push_str(&partner("Local network Address: ", here));
    text.push_str(&partner("Echo Source: ", from.unwrap_or(here)));
    text.push_str(if from.is_some() { "Echo source is remote.\n" } else { "Echo source is local.\n" });
    text.push_str(&partner("Echo destination: ", to));
    if to.at.net != from.unwrap_or(here).at.net {
        text.push_str("Echo partners are on different networks\n");
    }
    text.push_str(&format!("Data pattern: {pattern}"));
    if let Pattern::Constant(c) = plan.pattern {
        text.push_str(&format!(" = {c}"));
    }
    text.push_str(&format!("\nMinimum packet size in bytes: {}\nMaximum packet size in bytes: {}\n", plan.sizes.0, plan.sizes.1));
    match plan.pace {
        Pace::Answered => text.push_str("The test will wait for a response before sending the next packet.\n"),
        Pace::Every(d) => text.push_str(&format!("The test will NOT wait for a response before sending the next packet: Delay between packets = {}\n", d.as_millis())),
    }
    if feedback {
        text.push_str("Real-time feedback keys:\n");
        for (event, means) in [
            (Event::Good, "represents a successful echo operation."),
            (Event::TimedOut, "represents no packet echoed back during waiting period."),
            (Event::Late, "represents a packet echoed back late."),
            (Event::BadData, "represents a packet echoed with bad data but good CRC."),
            (Event::Largest, "marks largest size packet has just been transmitted."),
            (Event::Unexpected, "represents an unexpected packet received"),
        ] {
            text.push_str(&format!("        Each '{}' {means}\n", event.mark()));
        }
    }
    text
}

/// Show how a test goes until Break, and give its last counts; or why
/// the server it runs on can't.
fn watch(s: &mut Session, test: &EchoTest) -> Result<Result<Counts, Failure>, Stop> {
    use super::term::{Term as _, CTRL_C};
    s.say("Echo test is started. Press Break key to stop.")?;
    let mut shown = Instant::now();
    loop {
        let marks: String = test.events().into_iter().map(Event::mark).collect();
        if !marks.is_empty() {
            s.term.put(&marks)?;
        }
        // Other keys than Break are ignored.
        match s.term.key_within(TURN) {
            Ok(Some(CTRL_C)) => return Ok(test.counts(true)),
            Ok(_) => {}
            Err(_) => {
                let _ = test.counts(true);
                return Err(Stop::Hangup);
            }
        }
        if shown.elapsed() >= INTERMEDIATE {
            shown = Instant::now();
            match test.counts(false) {
                Ok(c) => s.term.put(&echo_results(&c, false))?,
                Err(f) => return Ok(Err(f)),
            }
        }
    }
}

/// What the Executive says when a test can't go on.
fn failure(f: &Failure) -> &'static str {
    match f {
        Failure::NotServed | Failure::NotThisVersion => "No diagnostic at remote or remote diagnostic has wrong version.",
        Failure::Refused => client::filing::Failure::Protocol.message(),
        Failure::Net(e) => client::filing::Failure::Net(e.clone()).message(),
    }
}

/// CIU (`CIUTestImpl` entry 1): wait two minutes, or until Break, for an
/// 873 Communication Interface Unit's boot request.  Drongo emulates no
/// CIU, so none comes.
fn ciu(s: &mut Session) -> Outcome {
    use super::term::{Term as _, CTRL_C};
    if !lines_run(s)? {
        return Ok(());
    }
    s.say("Now manually boot the unit. The test will take 2 minutes.\nPress Break key to abort.")?;
    let end = Instant::now() + Duration::from_secs(120);
    while Instant::now() < end {
        match s.term.key_within(Duration::from_millis(500)) {
            Ok(Some(CTRL_C)) => break,
            Ok(_) => {}
            Err(_) => return Err(Stop::Hangup),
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

/// List Servers (`ListServersImpl` entry 2): the servers a pattern names,
/// domain by domain, each with its description and its address.
fn list_servers(s: &mut Session) -> Outcome {
    let (d, o) = s.server.domain();
    let pattern = loop {
        let typed = s.ask_default("Pattern", "*")?;
        let n = Name::parse(&typed, &Name::new("*", &d, &o));
        let wrong = if typed.matches(':').count() > 2 {
            "Error: There are more than 2 \":\"s in name. "
        } else if n.object.len() > chs::MAX_OBJECT || n.domain.len() > chs::MAX_DOMAIN || n.organization.len() > chs::MAX_ORGANIZATION {
            " Error: Invalid name. "
        } else {
            break n;
        };
        s.say(&format!("{wrong}Please try again."))?;
    };
    s.say(&format!("Servers matching \"{pattern}\"\n\nPress Break key to cancel.\nEnquiring Network Servers from Clearinghouse..."))?;
    let (found, complete) = crate::greeter::matching(&s.server, &pattern, chs::property::SERVER);
    if !complete {
        s.say("All clearinghouses serving that domain are unavailable.")?;
    }
    if let (Some(f), Ok(mut listed)) = (found.first(), s.server.echo_tests.listed.lock()) {
        *listed = Some((f.name.to_string(), f.at));
    }
    let mut out = String::new();
    let mut under: Option<(&str, &str)> = None;
    for f in &found {
        let domain = (f.name.domain.as_str(), f.name.organization.as_str());
        if under != Some(domain) {
            under = Some(domain);
            out.push_str(&format!("\nServers in {}:{}\n", domain.0, domain.1));
        }
        out.push_str(&format!("{}  ({})\n{}", f.name.object, f.description, three_ways(f.at)));
    }
    if found.is_empty() {
        out.push_str("No servers found.\n");
    }
    s.term.put(&out)?;
    s.say(DONE).map_err(Stop::from)
}

/// `3CH.0AA000011H`: hexadecimal numbers start with a numeral.
fn hex_address(net: u32, host: u64) -> String {
    let h = |n: u64| {
        let t = format!("{n:X}");
        if t.starts_with(|c: char| c.is_ascii_digit()) { format!("{t}H") } else { format!("0{t}H") }
    };
    format!("{}.{}", h(u64::from(net)), h(host))
}
