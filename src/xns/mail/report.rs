//! Delivery and non-delivery reports (SDS 14 `MSMessageMgtImpl`:
//! `SendNewReport`, `HandleOldReport`, `BadGroup`, `WriteReport`): a
//! message of contents type 6 whose envelope item 6 holds the original
//! envelope and what became of it, laid out as EnvelopeFormat1's Report.

use super::routing::BadList;
use super::{envelope, sequence, write_rname};
use crate::chs::Name;
use crate::mail::routing::{optional_item, Recipient};
use crate::mail::{heading, Message};
use crate::prefix::Error;
use crate::xns::courier::{Reader, Writer};
use crate::xns::filing::tree::XEROX_EPOCH;

/// The report's envelope item, and the one with the sender's transport
/// options.
pub const ITEM: u32 = 6;
const TRANSPORT_OPTIONS: u32 = 11;

/// Why a recipient could not be given a message (EnvelopeFormat's Reason;
/// those the Mail Service gives).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    NoSuchRecipient = 0,
    NoMailbox = 1,
    IllegalName = 2,
    Timeout = 3,
    TooManyRecipients = 12,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NonDelivered {
    pub recipient: Recipient,
    pub reason: Reason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivered {
    pub recipient: Recipient,
    /// Unix seconds.
    pub at: i64,
}

/// A report ready to post.
pub struct Written {
    pub optional: Vec<u8>,
    pub parts: Vec<(u32, Vec<u8>)>,
    /// Whether it names the dead letter box as where it returns to.
    pub returns_to_postmaster: bool,
    /// Whether the dead letter box hears if the report can't be delivered.
    pub answerable: bool,
}

/// Fate, for a report that was delivered (DelType) or came back.
enum Fate {
    ContentsTruncated,
    NoProblem,
    NotDelivered(Reason),
}

struct Options {
    contents: bool,
    alternate: bool,
}

/// What the sender's transport options say; without them the contents are
/// not returned and an alternate recipient is allowed
/// (`GetTransportOptions`, which is not the protocol's "default all TRUE").
fn options(m: &Message) -> Options {
    let v = optional_item(&m.optional, TRANSPORT_OPTIONS).unwrap_or_default();
    let mut r = Reader::new(&v);
    match (r.bool(), r.bool()) {
        (Ok(contents), Ok(alternate)) => Options { contents, alternate },
        _ => Options { contents: false, alternate: true },
    }
}

fn recipient(w: &mut Writer, r: &Recipient) {
    write_rname(w, &r.name);
    w.word(r.id).word(r.report as u16);
}

fn non_delivered(w: &mut Writer, v: &[NonDelivered]) {
    w.word(v.len() as u16);
    for b in v {
        recipient(w, &b.recipient);
        w.word(b.reason as u16);
    }
}

fn fate(w: &mut Writer, here: &Name, f: &Fate) {
    match f {
        Fate::ContentsTruncated => w.word(0).word(0),
        Fate::NoProblem => w.word(0).word(1),
        Fate::NotDelivered(reason) => {
            w.word(1).word(*reason as u16);
            write_rname(w, here);
            w.long((crate::store::now_unix() + XEROX_EPOCH) as u32)
        }
    };
}

/// The optional items holding one report.
fn items(report: &[u8]) -> Vec<u8> {
    sequence(&[(ITEM, report.to_vec())])
}

/// A standard message's heading without the headings of the messages
/// forwarded in it (`WriteReport` drops them when the heading is the only
/// body part returned); one that can't be read is left alone.
fn without_forwarded_headings(heading: Vec<u8>) -> Vec<u8> {
    let mut r = Reader::new(&heading);
    let Ok(n) = r.word() else { return heading };
    let mut kept = Vec::new();
    for _ in 0..n {
        let (Ok(kind), Ok(value)) = (r.long(), r.words()) else { return heading };
        if kind != heading::FORWARDED_HEADINGS {
            kept.push((kind, value));
        }
    }
    if kept.len() == usize::from(n) {
        return heading;
    }
    let mut w = Writer::default();
    w.word(kept.len() as u16);
    for (kind, value) in kept {
        w.long(kind).words(&value);
    }
    w.done()
}

/// The body parts returned: all, or a standard message's heading.
fn contents(m: &Message, all: bool, part: impl Fn(usize) -> Result<Vec<u8>, Error>) -> Result<Vec<(u32, Vec<u8>)>, Error> {
    let standard = m.contents_type == heading::STANDARD_MESSAGE;
    let n = match (all, standard) {
        (true, _) => m.parts.len(),
        (false, true) => m.parts.len().min(1),
        (false, false) => 0,
    };
    let mut parts = Vec::new();
    for (i, (kind, _)) in m.parts.iter().take(n).enumerate() {
        parts.push((*kind, part(i)?));
    }
    if let (true, [(_, only)]) = (standard, parts.as_mut_slice()) {
        *only = without_forwarded_headings(std::mem::take(only));
    }
    Ok(parts)
}

/// The reports a message's own recipients make: one, or for a sender who
/// wants the contents back one of those delivered and one of those not.
pub fn halves<'a>(m: &Message, good: &'a [Delivered], bad: &'a [NonDelivered]) -> Vec<(&'a [Delivered], &'a [NonDelivered])> {
    if options(m).contents && !good.is_empty() && !bad.is_empty() {
        vec![(good, &bad[..0]), (&good[..0], bad)]
    } else {
        vec![(good, bad)]
    }
}

/// `SendNewReport`: the contents come back whole only when the sender
/// asked for them and nothing was delivered.
pub fn of_message(here: &Name, m: &Message, good: &[Delivered], bad: &[NonDelivered], part: impl Fn(usize) -> Result<Vec<u8>, Error>) -> Result<Written, Error> {
    let o = options(m);
    let mut w = Writer::default();
    w.bytes(&envelope(here, m));
    fate(&mut w, here, &Fate::NoProblem);
    w.word(1).word(good.len() as u16);
    for g in good {
        recipient(&mut w, &g.recipient);
        w.long((g.at + XEROX_EPOCH) as u32);
    }
    non_delivered(&mut w, bad);
    let whole = o.contents && good.is_empty();
    Ok(Written { optional: items(&w.done()), parts: contents(m, whole, part)?, returns_to_postmaster: o.alternate || whole, answerable: o.alternate })
}

/// `BadGroup`: the heading goes only to the message's own sender.
pub fn of_list(here: &Name, m: &Message, list: &BadList, to_sender: bool, part: impl Fn(usize) -> Result<Vec<u8>, Error>) -> Result<Written, Error> {
    let o = options(m);
    let mut w = Writer::default();
    w.bytes(&envelope(here, m));
    fate(&mut w, here, if o.contents { &Fate::ContentsTruncated } else { &Fate::NoProblem });
    w.word(0);
    write_rname(&mut w, &list.name);
    non_delivered(&mut w, &list.members);
    let parts = if to_sender { contents(m, false, part)? } else { Vec::new() };
    Ok(Written { optional: items(&w.done()), parts, returns_to_postmaster: o.alternate || o.contents, answerable: false })
}

/// `HandleOldReport`: a report that could not be delivered, with its own
/// fate changed to say so.
pub fn returned(here: &Name, m: &Message, why: Reason, part: impl Fn(usize) -> Result<Vec<u8>, Error>) -> Result<Written, Error> {
    let old = optional_item(&m.optional, ITEM).unwrap_or_default();
    let optional = items(&with_fate(&old, here, why).unwrap_or(old));
    Ok(Written { optional, parts: contents(m, true, part)?, returns_to_postmaster: false, answerable: false })
}

/// A report with its fate replaced; None if it can't be read.
fn with_fate(report: &[u8], here: &Name, why: Reason) -> Option<Vec<u8>> {
    let mut r = Reader::new(report);
    for _ in 0..r.word().ok()? {
        r.long().ok()?;
        r.words().ok()?;
    }
    let original = &report[..report.len() - r.rest().len()];
    match r.word().ok()? {
        0 => {
            r.word().ok()?;
        }
        1 => {
            r.word().ok()?;
            super::read_rname(&mut r).ok()?;
            r.long().ok()?;
        }
        _ => return None,
    }
    let mut w = Writer::default();
    w.bytes(original);
    fate(&mut w, here, &Fate::NotDelivered(why));
    w.bytes(r.rest());
    Some(w.done())
}
