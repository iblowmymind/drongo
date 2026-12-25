//! Delivery and non-delivery reports (SDS 14 `MSMessageMgtImpl`:
//! `SendNewReport`, `HandleOldReport`, `BadGroup`, `WriteReport`): a
//! message of contents type 6 whose envelope item 6 holds the original
//! envelope and what became of it, laid out as EnvelopeFormat1's Report.

use super::routing::BadList;
use super::{quoted_envelope, sequence, write_rname};
use crate::chs::Name;
use crate::mail::rname::RName;
use crate::mail::routing::{optional_item, Recipient};
use crate::mail::{heading, Body, Message};
use crate::prefix::Error;
use crate::xns::courier::{Malformed, Reader, Writer};

/// The report's envelope item, and the one with the sender's transport
/// options.
pub const ITEM: u32 = 6;
pub const TRANSPORT_OPTIONS: u32 = 11;

/// Why a recipient could not be given a message (EnvelopeFormat's Reason;
/// those the Mail Service gives).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    NoSuchRecipient = 0,
    NoMailbox = 1,
    IllegalName = 2,
    Timeout = 3,
    /// What another mail system says of a recipient or the message.
    TooLong = 5,
    Ambiguous = 6,
    /// An old Mail Service has no form for it.
    TooComplex = 8,
    Transient = 10,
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
    pub parts: Vec<(u32, Body)>,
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
fn options(envelope: &[u8]) -> Options {
    let v = optional_item(envelope, TRANSPORT_OPTIONS).unwrap_or_default();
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

fn fate(w: &mut Writer, here: &Name, m: &Message, f: &Fate) {
    match f {
        Fate::ContentsTruncated => w.word(0).word(0),
        Fate::NoProblem => w.word(0).word(1),
        Fate::NotDelivered(reason) => {
            w.word(1).word(*reason as u16);
            write_rname(w, here);
            w.long(m.xerox_time(crate::store::now_unix()))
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
fn contents(m: &Message, all: bool, part: impl Fn(usize) -> Result<Vec<u8>, Error>) -> Result<Vec<(u32, Body)>, Error> {
    let standard = m.contents_type == heading::STANDARD_MESSAGE;
    let n = match (all, standard) {
        (true, _) => m.parts.len(),
        (false, true) => m.parts.len().min(1),
        (false, false) => 0,
    };
    let mut parts: Vec<(u32, Vec<u8>)> = Vec::new();
    for (i, (kind, _)) in m.parts.iter().take(n).enumerate() {
        parts.push((*kind, part(i)?));
    }
    if let (true, [(_, only)]) = (standard, parts.as_mut_slice()) {
        *only = without_forwarded_headings(std::mem::take(only));
    }
    Ok(parts.into_iter().map(|(t, b)| (t, b.into())).collect())
}

/// `SendNewReport`: the reports a message's own recipients make, one, or
/// for a sender who wants the contents back one of those delivered and one
/// of those not.  The contents come back whole only when the sender asked
/// for them and nothing was delivered.
pub fn of_message(here: &Name, m: &Message, good: &[Delivered], bad: &[NonDelivered], part: impl Fn(usize) -> Result<Vec<u8>, Error>) -> Result<Vec<Written>, Error> {
    let o = options(&m.optional);
    let whole = o.contents && good.is_empty();
    if o.contents && !good.is_empty() && !bad.is_empty() {
        Ok(vec![of_recipients(here, m, good, &[], whole, &part)?, of_recipients(here, m, &[], bad, whole, &part)?])
    } else {
        Ok(vec![of_recipients(here, m, good, bad, whole, &part)?])
    }
}

fn of_recipients(here: &Name, m: &Message, good: &[Delivered], bad: &[NonDelivered], whole: bool, part: impl Fn(usize) -> Result<Vec<u8>, Error>) -> Result<Written, Error> {
    let o = options(&m.optional);
    let mut w = Writer::default();
    w.bytes(&quoted_envelope(here, m));
    fate(&mut w, here, m, &Fate::NoProblem);
    w.word(1).word(good.len() as u16);
    for g in good {
        recipient(&mut w, &g.recipient);
        w.long(m.xerox_time(g.at));
    }
    non_delivered(&mut w, bad);
    Ok(Written { optional: items(&w.done()), parts: contents(m, whole, part)?, returns_to_postmaster: o.alternate || whole, answerable: o.alternate })
}

/// `BadGroup`: the heading goes only to the message's own sender.
pub fn of_list(here: &Name, m: &Message, list: &BadList, to_sender: bool, part: impl Fn(usize) -> Result<Vec<u8>, Error>) -> Result<Written, Error> {
    let o = options(&m.optional);
    let mut w = Writer::default();
    w.bytes(&quoted_envelope(here, m));
    fate(&mut w, here, m, if o.contents { &Fate::ContentsTruncated } else { &Fate::NoProblem });
    w.word(0);
    write_rname(&mut w, &list.name);
    non_delivered(&mut w, &list.members);
    let parts = if to_sender { contents(m, false, part)? } else { Vec::new() };
    Ok(Written { optional: items(&w.done()), parts, returns_to_postmaster: o.alternate || o.contents, answerable: false })
}

/// `HandleOldReport`: a report that could not be delivered, with its own
/// fate changed to say so, and without the contents it brought.
pub fn returned(here: &Name, m: &Message, why: Reason) -> Written {
    let old = optional_item(&m.optional, ITEM).unwrap_or_default();
    let optional = items(&with_fate(&old, here, m, why).unwrap_or(old));
    Written { optional, parts: Vec::new(), returns_to_postmaster: false, answerable: false }
}

/// A report whose fate is now that it was not delivered.  One that already
/// says so keeps its fate; one that carried contents the sender had asked
/// for says that they are gone.  None if it can't be read.
fn with_fate(report: &[u8], here: &Name, m: &Message, why: Reason) -> Option<Vec<u8>> {
    let r = Report::read(report)?;
    let new = match r.fate {
        ReadFate::NotDelivered => return None,
        ReadFate::NoProblem if options(r.original).contents => Fate::ContentsTruncated,
        ReadFate::NoProblem | ReadFate::ContentsTruncated => Fate::NotDelivered(why),
    };
    let mut w = Writer::default();
    w.bytes(r.original);
    fate(&mut w, here, m, &new);
    w.bytes(r.kind);
    Some(w.done())
}

/// What a report says became of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReadFate {
    ContentsTruncated,
    NoProblem,
    NotDelivered,
}

/// The report item an old Mail Service's TransportProblem stands for
/// (`FillInNewEnvelopeFields`): delivered, about the recipients it lists.
pub fn from_problem(r: &mut Reader) -> Result<Vec<u8>, Malformed> {
    let failed = (0..r.word()?).map(|_| Ok((r.word()?, Name::read(r)?))).collect::<Result<Vec<_>, Malformed>>()?;
    // The old envelope has no table of contents.
    let mut original = vec![(3, vec![0, 0])];
    for _ in 0..r.word()? {
        let (kind, v) = (r.long()?, r.words()?);
        let v: Vec<u8> = v.iter().flat_map(|w| w.to_be_bytes()).collect();
        original.push(match kind {
            0 => (0, super::as_rname(&v)),
            2 => (2, Writer::default().long(crate::mail::old::new_contents_type(Reader::new(&v).long()?)).done()),
            3 => (4, v),
            4 => (5, super::as_rname(&v)),
            _ => (kind, v),
        });
    }
    original.sort_by_key(|(kind, _)| *kind);
    let mut w = Writer::default();
    w.bytes(&sequence(&original)).word(0).word(1).word(1).word(0).word(failed.len() as u16);
    for (id, (old, name)) in (0u16..).zip(failed) {
        write_rname(&mut w, &name);
        // MapOldToNewReason.
        w.word(id).word(0).word(match old {
            0 | 2 => old,
            5 => 3,
            7 => 5,
            _ => 16,
        });
    }
    Ok(w.done())
}

/// A report item, read as far as its report type.
pub struct Report<'a> {
    /// The envelope of the message it is about, a sequence of items.
    pub original: &'a [u8],
    fate: ReadFate,
    /// The report type and what it holds.
    kind: &'a [u8],
}

impl<'a> Report<'a> {
    pub fn read(report: &'a [u8]) -> Option<Report<'a>> {
        let mut r = Reader::new(report);
        for _ in 0..r.word().ok()? {
            r.long().ok()?;
            r.words().ok()?;
        }
        let original = &report[..report.len() - r.rest().len()];
        let fate = match (r.word().ok()?, r.word().ok()?) {
            (0, 0) => ReadFate::ContentsTruncated,
            (0, 1) => ReadFate::NoProblem,
            (1, _) => {
                super::read_rname(&mut r).ok()?;
                r.long().ok()?;
                ReadFate::NotDelivered
            }
            _ => return None,
        };
        Some(Report { original, fate, kind: &report[report.len() - r.rest().len()..] })
    }

    pub fn undelivered(&self) -> bool {
        self.fate == ReadFate::NotDelivered
    }

    pub fn about(&self) -> Result<About, Malformed> {
        let mut r = Reader::new(self.kind);
        let list = match r.word()? {
            0 => Some(RName::read(&mut r)?),
            1 => None,
            _ => return Err(Malformed),
        };
        let mut delivered = Vec::new();
        if list.is_none() {
            for _ in 0..r.word()? {
                let who = RName::read(&mut r)?;
                let id = r.word()?;
                r.word()?;
                delivered.push(Arrived { who, id, at: r.long()? });
            }
        }
        let failed = (0..r.word()?)
            .map(|_| {
                let who = RName::read(&mut r)?;
                let id = r.word()?;
                r.word()?;
                Ok(Failed { who, id, reason: r.word()? })
            })
            .collect::<Result<_, Malformed>>()?;
        Ok(match list {
            Some(name) => About::List { name, members: failed },
            None => About::Recipients { delivered, failed },
        })
    }

    /// Whether it tells of recipients who have the message.
    pub fn delivers(&self) -> bool {
        matches!(self.about(), Ok(About::Recipients { delivered, .. }) if !delivered.is_empty())
    }

    /// The message's recipients who did not get it, unless the report is
    /// about a list's members.
    pub fn failed(&self) -> Vec<Failed> {
        match self.about() {
            Ok(About::Recipients { failed, .. }) => failed,
            Ok(About::List { .. }) | Err(Malformed) => Vec::new(),
        }
    }
}

/// Whom a report is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum About {
    /// A distribution list, and its members that are no mailboxes.
    List { name: RName, members: Vec<Failed> },
    /// The message's own recipients.
    Recipients { delivered: Vec<Arrived>, failed: Vec<Failed> },
}

/// A name the message reached, the sender's number for it, and when, in
/// Xerox time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrived {
    pub who: RName,
    pub id: u16,
    pub at: u32,
}

/// A name the message did not reach, and the report's Reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    pub who: RName,
    pub id: u16,
    pub reason: u16,
}

/// A report's Reason as an old client knows it (`MapNewToOldReason`).
pub fn old_reason(new: u16) -> u16 {
    match new {
        0 | 1 | 6 => 0,
        2 => 2,
        3 | 10 => 5,
        5 | 12 => 7,
        _ => 8,
    }
}
