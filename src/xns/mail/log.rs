//! What the Mail Service writes in its log of each message, in SDS 14's
//! words (`MailTransportServerImpl`, `MSQueueReaderImpl.LogInputProcessed`,
//! `LogForward` and `LogTimeout`, `MSMessageMgtImpl.LogReturn`,
//! `MSInterserverImpl.LogReceivedInternal`).  A message goes by its message
//! ID, the same on every Mail Service it passes.

use super::routing::Routes;
use crate::chs::Name;
use crate::mail::routing::{Destination, Priority};
use crate::mail::Message;

/// A message ID as the log has it (`MSMessageMgtImpl.AppendMsgID`): its
/// words in octal.
pub(super) fn id(value: &[u8]) -> String {
    value.as_chunks().0.iter().map(|&w| format!("{:o}", u16::from_be_bytes(w))).collect::<Vec<_>>().join("-")
}

pub(super) fn message(here: &Name, m: &Message) -> String {
    let items = super::envelope_items(here, m);
    items.iter().find(|(kind, _)| *kind == super::MESSAGE_ID).map(|(_, v)| id(v)).unwrap_or_default()
}

fn priority(p: Priority) -> &'static str {
    match p {
        Priority::NonUrgent => "non-urgent.",
        Priority::Normal => "normal.",
        Priority::Urgent => "urgent.",
        Priority::Unspecified => "unspecified.",
    }
}

/// A message posted here.
pub(super) fn posted(here: &Name, m: &Message, recipients: usize) -> String {
    let bytes: u64 = m.parts.iter().map(|p| u64::from(p.1)).sum();
    format!("Received  {} sender: {}, {recipients} recipients, {bytes} bytes, priority: {}", message(here, m), m.originator, priority(m.priority()))
}

/// A message another Mail Service forwarded here, by its message ID there.
pub(super) fn received(id_value: &[u8], from: &Name, bytes: u64, p: Priority) -> String {
    let p = match p {
        Priority::NonUrgent => "non urgent",
        Priority::Normal => "normal",
        Priority::Urgent => "urgent",
        Priority::Unspecified => "unspecified",
    };
    format!("Received {} from {from}: {bytes} bytes, priority: {p}", id(id_value))
}

/// A forwarded message that can't be read.
pub(super) fn illegal(from: &Name) -> String {
    format!("Illegal mail input request from host {from}")
}

/// Someone opens their mailbox.
pub(super) fn retrieving(mailbox: &str) -> String {
    format!("{mailbox} is retrieving.")
}

/// A message sent on from a mailbox that moved.
pub(crate) fn remailed(here: &Name, m: &Message, user: &Name) -> String {
    format!("Remailed  {}: recipient {user}", message(here, m))
}

/// Where a message went: how many recipients each way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Tally {
    local: usize,
    remote: usize,
    gateway: usize,
    internet: usize,
    pending: usize,
    bad: usize,
}

impl Tally {
    pub fn add(&mut self, routes: &Routes) {
        for d in &routes.to {
            *match d {
                Destination::Mailbox(_) => &mut self.local,
                Destination::Elsewhere { .. } => &mut self.remote,
                Destination::Gateway(_) => &mut self.gateway,
                Destination::Internet(_) => &mut self.internet,
                Destination::Pending(_) => &mut self.pending,
            } += 1;
        }
        self.bad += routes.bad.len();
    }

    /// Recipients on another Mail Service or behind a gateway, or
    /// on the internet.
    pub fn sent_on(self) -> u64 {
        (self.remote + self.gateway + self.internet) as u64
    }

    pub fn bad(self) -> u64 {
        self.bad as u64
    }
}

impl<'a> FromIterator<&'a Routes> for Tally {
    fn from_iter<I: IntoIterator<Item = &'a Routes>>(all: I) -> Tally {
        let mut t = Tally::default();
        all.into_iter().for_each(|r| t.add(r));
        t
    }
}

/// A message taken off the input or pending queue.
pub(super) fn delivered(here: &Name, m: &Message, t: Tally) -> String {
    let ways = [(t.local, "local"), (t.remote, "remote"), (t.gateway, "gateway"), (t.internet, "internet"), (t.pending, "pending"), (t.bad, "bad")];
    let ways: Vec<String> = ways.iter().filter(|(n, _)| *n > 0).map(|(n, way)| format!("{n} {way}")).collect();
    let ways = if ways.is_empty() { " no recipients".into() } else { ways.join(", ") };
    format!("Delivered {} - {ways}", message(here, m))
}

/// A report of what became of a message, sent to whoever is to hear.
pub(super) fn returned(here: &Name, m: &Message, to: &Name, good: usize, bad: usize) -> String {
    format!("Returned {} to {to}: {good} good, {bad} bad", message(here, m))
}

/// A message whose time ran out.
pub(super) fn timeout(here: &Name, m: &Message) -> String {
    format!("Timeout on {}, priority: {}", message(here, m), priority(m.priority()).trim_end_matches('.').replace('-', " "))
}

/// A report that can't be delivered and says nobody is to hear.
pub(super) fn dead_letter(here: &Name, m: &Message) -> String {
    format!("Deleted dead letter: {}", message(here, m))
}

/// How forwarding a message to another Mail Service went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Forwarding<'a> {
    /// Its heap is short.
    Rejected,
    /// Why, which SDS does not say.
    Failed(&'a str),
    Forwarded,
    /// The other server takes no message that long.
    Overshot,
    /// It takes only old messages, which can't say what this one does.
    TooComplex,
    TryingAgain,
}

pub(super) fn forwarding(here: &Name, m: &Message, to: &str, how: Forwarding) -> String {
    let why = if let Forwarding::Failed(why) = how { format!(" ({why})") } else { String::new() };
    let how = match how {
        Forwarding::Rejected => "Forwarding rejected:  ",
        Forwarding::Failed(_) => "Forwarding failed:  ",
        Forwarding::Forwarded => "Forwarded  ",
        Forwarding::Overshot => "Forwarding overshot:  ",
        Forwarding::TooComplex => "Forwarding too complex (Report generated):  ",
        Forwarding::TryingAgain => "Forwarding failed, trying again: ",
    };
    format!("{how}{} to {to}{why}", message(here, m))
}

/// What a call between gateways came to (`MGWQueueReaderImpl.LogActivity`),
/// after the other gateway's number or address.
#[derive(Clone, Copy, Debug)]
pub(super) enum Gateway<'a> {
    Opened,
    Forwarded(&'a str),
    /// One that the other gateway did not take.
    Refused(&'a str),
    Received(&'a str),
    Closed,
    Input,
    InputEnded,
}

pub(super) fn gateway(did: Gateway, other: &str) -> String {
    let (did, failed) = match did {
        Gateway::Opened => ("opened connection to".into(), ""),
        Gateway::Forwarded(id) => (format!("forwarded {id} to"), ""),
        Gateway::Refused(id) => (format!("forwarded {id} to"), ": failed - unknown reason"),
        Gateway::Received(id) => (format!("received {id} from"), ""),
        Gateway::Closed => ("closed connection to".into(), ""),
        Gateway::Input => ("input from".into(), ""),
        Gateway::InputEnded => ("input ended from".into(), ""),
    };
    format!("Gateway {did} {other}{failed}")
}

/// A message all of whose recipients a gateway has sent it to already.
pub(super) fn all_served(id: &str) -> String {
    format!("Gateway found zero recipients for {id}")
}
