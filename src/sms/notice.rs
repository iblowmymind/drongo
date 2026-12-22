//! What the Server Monitor says of a server: the mail and the immediate
//! notice when one goes down or comes back, and its statistics.
//!
//! The words are those of Services 11.2 `SMFunXMessagesImpl`, put together
//! as `ServerMonitorNotify` does: entry 12 picks the two notices, entry 5
//! and entry 9 write the statistics that follow in the mail.

use super::{Change, Health, News, Record, Watched};
use crate::exec::format;

/// A moment, or "XXX" for one there is none of.
fn moment(t: Option<i64>) -> String {
    t.map_or_else(|| "XXX".into(), format::local_date)
}

fn span(from: i64, to: i64) -> String {
    format::elapsed(to - from, format::Finest::Minutes)
}

impl Change {
    /// "<server> is available." or "... is unavailable.": the mail's
    /// subject, and what a workstation is told at once.
    pub fn short(&self) -> String {
        let word = match self.news {
            News::Down { .. } => "unavailable",
            News::Back | News::BackAt { .. } | News::Restarted { .. } => "available",
        };
        format!("{} is {word}.", self.server.name)
    }

    /// What happened, in one sentence: the log's line and the mail's
    /// first.
    pub fn long(&self) -> String {
        let name = &self.server.name;
        match self.news {
            News::Down { answered, missed } => format!("{name} became unavailable some time between {} and {}.", moment(answered), moment(Some(missed))),
            News::Restarted { answered, booted } => format!("{name} was unavailable between {} and {}.", moment(answered), moment(Some(booted))),
            News::Back => format!("{name} became available with same restart time. Server was temporarily not responding to monitor."),
            News::BackAt { booted } => format!("{name} became available with restart time: {}.", moment(Some(booted))),
        }
    }

    /// The mail's text: the sentence, the server and its statistics, four
    /// blanks in.
    pub fn text(&self) -> String {
        let mut out = format!("{}\r[{}]", self.long(), place(&self.server.name, self.server.net, self.server.host));
        for line in statistics(&self.server, &self.record) {
            out.push_str("\r    ");
            out.push_str(&line);
        }
        out.push('\r');
        out
    }
}

/// "<name> (Net <net>,  Processor <processor>)".
pub fn place(name: &str, net: u32, host: [u8; 6]) -> String {
    format!("{name} (Net {},  Processor {})", format::number(u64::from(net)), format::processor(host))
}

/// A server's statistics, as the mail and Show Monitored Server Statistics
/// (`SMOperatorSupport` entry 26) both give them.
pub fn statistics(w: &Watched, r: &Record) -> [String; 10] {
    let checked = r.last_checked.unwrap_or_default();
    let now = match (r.health, r.last_restart, r.last_response) {
        (Health::Responding | Health::NotSure, Some(up), _) => format!("Up time: {}", span(up, checked)),
        (_, _, Some(answered)) => format!("Down time: {}", span(answered, checked)),
        (_, _, None) => "Down time: since session started".into(),
    };
    [
        format!("Monitoring session start time: {}", moment(r.session_start)),
        format!("Sampling rate (in minutes): {}", w.rate),
        format!("Server state: {}", r.health.text()),
        now,
        format!("Up-down count: {}", r.up_down_count),
        format!("Total up time: {}", span(0, r.up_time)),
        format!("Total down time: {}", span(0, r.down_time)),
        format!("Last response: {}", moment(r.last_response)),
        format!("Last checked: {}", moment(r.last_checked)),
        format!("Last restart: {}", moment(r.last_restart)),
    ]
}
