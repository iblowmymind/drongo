//! The diagnostics the Test command makes available (Services 11.2
//! DiagnosticsConfig; Basic Troubleshooting of Network Services, "Server
//! on-line diagnostics"): Show Ethernet Statistics counts the services'
//! own interface; the tests of hardware Drongo has not got (an 873
//! Communication Interface Unit, an auto-dialer, RS-232C lines) answer
//! as the Services software does when that hardware is absent.

use super::{format, Access, Command, Outcome, Session, Stop};
use crate::net::EtherCount;
use crate::time::{host_utc_offset, DateTime};

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: None, access, when: diagnostics, run }
}

pub static COMMANDS: &[Command] = &[
    Command { words: "Test", context: None, access: Access::Enabled, when: super::always, run: test },
    cmd("Dialer", Access::Enabled, dialer),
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

fn show_ethernet_statistics(s: &mut Session) -> Outcome {
    let items: Vec<String> = CHOICES.iter().map(|c| (*c).to_string()).collect();
    let Some(choice) = s.choose("Interval choices:", &items)? else { return Ok(()) };
    let now = DateTime::now().unix_seconds();
    let count = s.server.ethernet.read();
    let diag = s.diagnostics.get_or_insert_with(Diagnostics::default);
    let (counted, since, label) = match choice {
        0 => (count, s.server.started, " since server was booted"),
        1 => match diag.reset {
            Some((base, at)) => (count.since(base), at, " since reset"),
            None => return s.say("No statistics first time around--counters don't have a base time").map_err(Stop::from),
        },
        _ => {
            diag.reset = Some((count, now));
            return s.say("Statistics counters reset").map_err(Stop::from);
        }
    };
    let text = statistics(counted, now, since, label);
    s.term.put(&text).map_err(Stop::from)
}

/// The statistics as Show Ethernet Statistics lists them: the problem
/// indicators (none on an emulated Ethernet), the collisions, then the
/// station's load.
pub fn statistics(c: EtherCount, now: i64, since: i64, label: &str) -> String {
    let at = |t: i64| format::date(DateTime::from_unix(t + host_utc_offset()));
    let seconds = u64::try_from((now - since).max(1)).unwrap_or(1);
    let mut out = format!("Statistics at {}{label} (since {})\n", at(now), at(since));
    let line = |out: &mut String, name: &str, n: u64| out.push_str(&format!("{name:<40}{n:>12}\n"));
    for name in [
        "Software Receive Overrun",
        "Packets With Bad CRC",
        "Bad Alignment, CRC ok",
        "Bad CRC, Bad Alignment",
        "CRC ok But Trailing Bits",
        "Packet longer than 576 bytes",
        "Hardware Receive Overrun",
        "Bad Receive Status",
        "Too Many Collisions",
        "Late Collision",
        "Stuck Output",
        "Hardware Send Underrun",
        "Ethernet Quiet",
        "Bad Send Status",
    ] {
        line(&mut out, name, 0);
    }
    for n in 1..=15 {
        line(&mut out, &format!("Packets sent after {n} collisions"), 0);
    }
    line(&mut out, "Packets Received", c.received);
    line(&mut out, "Words Received", c.words_received);
    line(&mut out, "Bits per second received", c.words_received * 16 / seconds);
    line(&mut out, "Packets sent", c.sent);
    line(&mut out, "Words Sent", c.words_sent);
    line(&mut out, "Bits per second sent", c.words_sent * 16 / seconds);
    line(&mut out, "Echo server packets echoed", c.echoed);
    line(&mut out, "Echo server bytes echoed", c.echo_bytes);
    out
}

#[cfg(test)]
mod tests;
