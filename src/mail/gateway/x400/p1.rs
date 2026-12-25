//! P1, what two message transfer agents exchange: a message in its
//! envelope, a report of what became of one, or a probe (X.411, 1984).
//! Services 11.2 has it field by field in `P1Impl`.

use super::ber::{app, bits, cons, ctx, int, prim, read, time, Element, Malformed, Result, Tag, IA5, NUMERIC, OCTETS, PRINTABLE, SEQUENCE, SET};
use crate::mail::rname::{Gateway, Person};
use crate::mail::routing::{Priority, Report as Wanted};

const OR_NAME: Tag = app(0);
const COUNTRY: Tag = app(1);
const ADMINISTRATION: Tag = app(2);
const DOMAIN: Tag = app(3);
const MESSAGE_ID: Tag = app(4);
const CONTENT_KINDS: Tag = app(5);
const CONTENT_TYPE: Tag = app(6);
const PRIORITY: Tag = app(7);
const FLAGS: Tag = app(8);
const TRACE: Tag = app(9);
const CONTENT_ID: Tag = app(10);
/// A P2 message is what an envelope holds.
const P2: u32 = 2;

/// The most recipients, places passed, and parts of a name.
const MAX_RECIPIENTS: usize = 1000;
const MAX_TRACE: usize = 100;
const MAX_PARTS: usize = 20;
/// The longest of a name's parts: a domain defined attribute's value.
const MAX_PART: usize = 128;

/// Attributes of a name Xerox has no field for, as Services 11.2 names them
/// among those only the gateway understands (`MGWMessageConversionImplC`).
const STANDARD: [(&str, u32, Tag); 3] = [("X121Address", 0, NUMERIC), ("TerminalID", 1, PRINTABLE), ("UAIdentifier", 4, NUMERIC)];

/// A management domain.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Domain {
    pub country: String,
    /// A blank when there is none.
    pub administration: String,
    pub private: String,
}

/// What tells a message from every other, given by the domain it is from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MessageId {
    pub domain: Domain,
    pub local: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipient {
    pub name: Gateway,
    /// Its number in the message, from 1.
    pub number: u32,
    /// Whether whoever gets this copy is to deliver it.
    pub responsible: bool,
    pub report: Wanted,
}

/// A domain a message passed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passed {
    pub domain: Domain,
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Envelope {
    pub id: MessageId,
    pub originator: Gateway,
    pub content_id: Option<String>,
    pub priority: Priority,
    pub disclose: bool,
    pub recipients: Vec<Recipient>,
    pub trace: Vec<Passed>,
}

/// Why a message was not delivered: X.411's reason and diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failure {
    pub reason: u32,
    pub diagnostic: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Delivered(i64),
    Failed(Failure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reported {
    pub recipient: Recipient,
    /// When the message got to who tried to deliver it.
    pub arrived: i64,
    pub outcome: Outcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryReport {
    pub id: MessageId,
    /// Whom it is for: the originator of the message.
    pub to: Gateway,
    pub trace: Vec<Passed>,
    pub about: MessageId,
    pub content_id: Option<String>,
    pub recipients: Vec<Reported>,
}

/// What crosses in one transfer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mpdu {
    User(Envelope, Vec<u8>),
    Report(DeliveryReport),
    /// Asks whether a message could be delivered: who asks.
    Probe(Gateway),
}

/// A string of digits, or any other.
fn choice(s: &str) -> Vec<u8> {
    let digits = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    prim(if digits { NUMERIC } else { PRINTABLE }, s)
}

fn part(e: &Element) -> Result<String> {
    let s = e.text()?;
    if s.len() > MAX_PART { Err(Malformed) } else { Ok(s) }
}

fn domain(d: &Domain) -> Vec<u8> {
    let mut parts = vec![cons(COUNTRY, [choice(&d.country)]), cons(ADMINISTRATION, [choice(&d.administration)])];
    if !d.private.is_empty() {
        parts.push(choice(&d.private));
    }
    cons(DOMAIN, parts)
}

fn read_domain(e: &Element) -> Result<Domain> {
    let mut d = Domain::default();
    for c in e.children()? {
        match c.tag {
            COUNTRY => d.country = part(&c.inner()?)?,
            ADMINISTRATION => d.administration = part(&c.inner()?)?,
            NUMERIC | PRINTABLE => d.private = part(&c)?,
            _ => return Err(Malformed),
        }
    }
    Ok(d)
}

fn message_id(i: &MessageId) -> Vec<u8> {
    cons(MESSAGE_ID, [domain(&i.domain), prim(IA5, &i.local)])
}

fn read_message_id(e: &Element) -> Result<MessageId> {
    match e.children()?.as_slice() {
        [d, local] if d.tag == DOMAIN => Ok(MessageId { domain: read_domain(d)?, local: part(local)? }),
        _ => Err(Malformed),
    }
}

/// An originator/recipient name, under its own tag or another.
pub fn name(tag: Tag, g: &Gateway) -> Vec<u8> {
    let mut standard = Vec::new();
    if !g.country.is_empty() {
        standard.push(cons(COUNTRY, [choice(&g.country)]));
    }
    if !g.administration.is_empty() {
        standard.push(cons(ADMINISTRATION, [choice(&g.administration)]));
    }
    let own = |wanted: u32| {
        STANDARD.iter().filter(move |s| s.1 == wanted).flat_map(|(kind, number, _)| g.specific.iter().filter(move |(k, _)| k == kind).map(move |(_, v)| prim(ctx(*number), v)))
    };
    standard.extend(own(0).chain(own(1)));
    if !g.private.is_empty() {
        standard.push(cons(ctx(2), [choice(&g.private)]));
    }
    if !g.organization.is_empty() {
        standard.push(prim(ctx(3), &g.organization));
    }
    standard.extend(own(4));
    let parts = g.person.parts();
    if !parts[2].is_empty() {
        // The surname is the first in X.400, the third in Xerox's names.
        let order = [(0, &parts[2]), (1, &parts[0]), (2, &parts[1]), (3, &parts[3])];
        standard.push(cons(ctx(5), order.into_iter().filter(|(_, p)| !p.is_empty()).map(|(n, p)| prim(ctx(n), p))));
    }
    if !g.units.is_empty() {
        standard.push(cons(ctx(6), g.units.iter().map(|u| prim(PRINTABLE, u))));
    }
    let defined: Vec<_> = g.specific.iter().filter(|(k, _)| !STANDARD.iter().any(|s| s.0 == k)).map(|(k, v)| cons(SEQUENCE, [prim(PRINTABLE, k), prim(PRINTABLE, v)])).collect();
    let mut lists = vec![cons(SEQUENCE, standard)];
    if !defined.is_empty() {
        lists.push(cons(SEQUENCE, defined));
    }
    cons(tag, lists)
}

pub fn read_name(e: &Element) -> Result<Gateway> {
    let lists = e.children()?;
    let (standard, defined) = match lists.as_slice() {
        [s] => (s.children()?, Vec::new()),
        [s, d] => (s.children()?, d.children()?),
        _ => return Err(Malformed),
    };
    let mut g = Gateway::default();
    for c in standard {
        match c.tag {
            COUNTRY => g.country = part(&c.inner()?)?,
            ADMINISTRATION => g.administration = part(&c.inner()?)?,
            t if t == ctx(2) => g.private = part(&c.inner()?)?,
            t if t == ctx(3) => g.organization = part(&c)?,
            t if t == ctx(5) => {
                let mut p = [const { String::new() }; 4];
                for c in c.children()? {
                    let at = [ctx(1), ctx(2), ctx(0), ctx(3)].iter().position(|t| *t == c.tag).ok_or(Malformed)?;
                    p[at] = part(&c)?;
                }
                g.person = Person::Parts(p);
            }
            t if t == ctx(6) => g.units = c.children()?.iter().take(MAX_PARTS).map(part).collect::<Result<_>>()?,
            t => {
                let (kind, ..) = STANDARD.iter().find(|s| ctx(s.1) == t).ok_or(Malformed)?;
                g.specific.push((kind.to_string(), part(&c)?));
            }
        }
    }
    for d in defined.iter().take(MAX_PARTS) {
        match d.children()?.as_slice() {
            [k, v] => g.specific.push((part(k)?, part(v)?)),
            _ => return Err(Malformed),
        }
    }
    Ok(g)
}

/// Figure 23 of X.411: whose copy it is, then what the domains and what the
/// user want to hear, two bits each.
fn recipient_flags(tag: Tag, r: &Recipient) -> Vec<u8> {
    let responsible = if r.responsible { 0x80 } else { 0 };
    let wanted = match r.report {
        // The domains always hear of what failed.
        Wanted::Never => 0b0010_0000,
        Wanted::NonDelivery => 0b0010_1000,
        Wanted::All => 0b0101_0000,
    };
    bits(tag, responsible | wanted, 8)
}

fn read_flags(e: &Element) -> Result<(bool, Wanted)> {
    let b = e.bits()?;
    let wanted = match b >> 3 & 3 {
        0 => Wanted::Never,
        1 => Wanted::NonDelivery,
        _ => Wanted::All,
    };
    Ok((b & 0x80 != 0, wanted))
}

fn trace(t: &[Passed]) -> Vec<u8> {
    cons(TRACE, t.iter().map(|p| cons(SEQUENCE, [domain(&p.domain), cons(SET, [time(ctx(0), p.at), int(ctx(2), 0)])])))
}

fn read_trace(e: &Element) -> Result<Vec<Passed>> {
    e.children()?
        .iter()
        .take(MAX_TRACE)
        .map(|p| match p.children()?.as_slice() {
            [d, info] => {
                let at = info.children()?.iter().find(|c| c.tag == ctx(0)).ok_or(Malformed)?.time()?;
                Ok(Passed { domain: read_domain(d)?, at })
            }
            _ => Err(Malformed),
        })
        .collect()
}

fn read_recipient(e: &Element) -> Result<Recipient> {
    let mut found = (None, None, (true, Wanted::NonDelivery));
    for c in e.children()? {
        match c.tag {
            OR_NAME => found.0 = Some(read_name(&c)?),
            t if t == ctx(0) => found.1 = Some(c.number()?),
            t if t == ctx(1) => found.2 = read_flags(&c)?,
            _ => {}
        }
    }
    let (Some(name), Some(number), (responsible, report)) = found else { return Err(Malformed) };
    Ok(Recipient { name, number, responsible, report })
}

fn read_envelope(e: &Element) -> Result<Envelope> {
    let (mut id, mut originator, mut recipients, mut passed) = (None, None, None, Vec::new());
    let (mut content_id, mut priority, mut disclose) = (None, Priority::Normal, false);
    for c in e.children()? {
        match c.tag {
            MESSAGE_ID => id = Some(read_message_id(&c)?),
            OR_NAME => originator = Some(read_name(&c)?),
            CONTENT_TYPE if c.number()? != P2 => return Err(Malformed),
            CONTENT_ID => content_id = Some(part(&c)?),
            PRIORITY => {
                priority = match c.number()? {
                    1 => Priority::NonUrgent,
                    2 => Priority::Urgent,
                    _ => Priority::Normal,
                }
            }
            FLAGS => disclose = c.bits()? & 0x80 != 0,
            TRACE => passed = read_trace(&c)?,
            t if t == ctx(2) => {
                let all = c.children()?;
                if all.is_empty() || all.len() > MAX_RECIPIENTS {
                    return Err(Malformed);
                }
                recipients = Some(all.iter().map(read_recipient).collect::<Result<_>>()?);
            }
            _ => {}
        }
    }
    let (Some(id), Some(originator), Some(recipients)) = (id, originator, recipients) else { return Err(Malformed) };
    Ok(Envelope { id, originator, content_id, priority, disclose, recipients, trace: passed })
}

/// A message in its envelope, with the kinds of text it holds (X.411's
/// `EncodedInformationTypes`).
pub fn user(e: &Envelope, kinds: u8, content: &[u8]) -> Vec<u8> {
    let priority = match e.priority {
        Priority::Normal | Priority::Unspecified => 0,
        Priority::NonUrgent => 1,
        Priority::Urgent => 2,
    };
    let mut set = vec![message_id(&e.id), name(OR_NAME, &e.originator), cons(CONTENT_KINDS, [bits(ctx(0), kinds, 8)]), int(CONTENT_TYPE, P2)];
    set.extend(e.content_id.as_ref().map(|c| prim(CONTENT_ID, c)));
    set.push(int(PRIORITY, priority));
    set.push(bits(FLAGS, if e.disclose { 0x80 } else { 0 }, 4));
    set.push(cons(ctx(2), e.recipients.iter().map(|r| cons(SET, [name(OR_NAME, &r.name), int(ctx(0), r.number), recipient_flags(ctx(1), r)]))));
    set.push(trace(&e.trace));
    cons(ctx(0), [cons(SET, set), prim(OCTETS, content)])
}

pub fn report(r: &DeliveryReport) -> Vec<u8> {
    let recipients = r.recipients.iter().map(|p| {
        let fate = match p.outcome {
            Outcome::Delivered(at) => cons(ctx(0), [time(ctx(0), at), int(ctx(1), 1)]),
            Outcome::Failed(f) => cons(ctx(1), [Some(int(ctx(0), f.reason)), f.diagnostic.map(|d| int(ctx(1), d))].into_iter().flatten()),
        };
        cons(SET, [name(ctx(0), &p.recipient.name), int(ctx(1), p.recipient.number), recipient_flags(ctx(2), &p.recipient), cons(ctx(3), [time(ctx(0), p.arrived), cons(ctx(1), [fate])])])
    });
    let envelope = cons(SET, [message_id(&r.id), name(OR_NAME, &r.to), trace(&r.trace)]);
    let mut content = vec![message_id(&r.about)];
    content.extend(r.content_id.as_ref().map(|c| prim(CONTENT_ID, c)));
    content.push(cons(ctx(0), recipients));
    cons(ctx(1), [envelope, cons(SET, content)])
}

fn read_reported(e: &Element) -> Result<Reported> {
    let (mut name, mut number, mut flags, mut last) = (None, None, (true, Wanted::NonDelivery), None);
    for c in e.children()? {
        match c.tag {
            t if t == ctx(0) => name = Some(read_name(&c)?),
            t if t == ctx(1) => number = Some(c.number()?),
            t if t == ctx(2) => flags = read_flags(&c)?,
            t if t == ctx(3) => {
                let (mut arrived, mut outcome) = (None, None);
                for c in c.children()? {
                    if c.tag == ctx(0) {
                        arrived = Some(c.time()?);
                    } else if c.tag == ctx(1) {
                        outcome = Some(read_outcome(&c.inner()?)?);
                    }
                }
                last = arrived.zip(outcome);
            }
            _ => {}
        }
    }
    let (Some(name), Some(number), Some((arrived, outcome))) = (name, number, last) else { return Err(Malformed) };
    Ok(Reported { recipient: Recipient { name, number, responsible: flags.0, report: flags.1 }, arrived, outcome })
}

fn read_outcome(e: &Element) -> Result<Outcome> {
    let of = |n: u32| Ok(e.children()?.into_iter().find(|c| c.tag == ctx(n)));
    match e.tag {
        t if t == ctx(0) => Ok(Outcome::Delivered(of(0)?.ok_or(Malformed)?.time()?)),
        t if t == ctx(1) => Ok(Outcome::Failed(Failure { reason: of(0)?.ok_or(Malformed)?.number()?, diagnostic: of(1)?.map(|d| d.number()).transpose()? })),
        _ => Err(Malformed),
    }
}

fn read_report(e: &Element) -> Result<DeliveryReport> {
    let both = e.children()?;
    let [envelope, content] = both.as_slice() else { return Err(Malformed) };
    let (mut id, mut to, mut passed) = (None, None, Vec::new());
    for c in envelope.children()? {
        match c.tag {
            MESSAGE_ID => id = Some(read_message_id(&c)?),
            OR_NAME => to = Some(read_name(&c)?),
            TRACE => passed = read_trace(&c)?,
            _ => {}
        }
    }
    let (mut about, mut content_id, mut recipients) = (None, None, Vec::new());
    for c in content.children()? {
        match c.tag {
            MESSAGE_ID => about = Some(read_message_id(&c)?),
            CONTENT_ID => content_id = Some(part(&c)?),
            t if t == ctx(0) => recipients = c.children()?.iter().take(MAX_RECIPIENTS).map(read_reported).collect::<Result<_>>()?,
            _ => {}
        }
    }
    let (Some(id), Some(to), Some(about)) = (id, to, about) else { return Err(Malformed) };
    Ok(DeliveryReport { id, to, trace: passed, about, content_id, recipients })
}

/// What a report of a message needs to know of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    pub id: MessageId,
    pub content_id: Option<String>,
    pub originator: Gateway,
}

impl Origin {
    pub fn encode(&self) -> Vec<u8> {
        let mut parts = vec![message_id(&self.id), name(OR_NAME, &self.originator)];
        parts.extend(self.content_id.as_ref().map(|c| prim(CONTENT_ID, c)));
        cons(SEQUENCE, parts)
    }

    pub fn read(b: &[u8]) -> Result<Origin> {
        let parts = read(b)?.children()?;
        let [id, originator, content_id @ ..] = parts.as_slice() else { return Err(Malformed) };
        Ok(Origin { id: read_message_id(id)?, originator: read_name(originator)?, content_id: content_id.first().map(part).transpose()? })
    }
}

/// Read what a transfer brought.
pub fn decode(b: &[u8]) -> Result<Mpdu> {
    let e = read(b)?;
    match e.tag {
        t if t == ctx(0) => match e.children()?.as_slice() {
            [envelope, content] if content.tag == OCTETS => Ok(Mpdu::User(read_envelope(envelope)?, content.bytes()?)),
            _ => Err(Malformed),
        },
        t if t == ctx(1) => read_report(&e).map(Mpdu::Report),
        t if t == ctx(2) => {
            let who = e.children()?.into_iter().find(|c| c.tag == OR_NAME).ok_or(Malformed)?;
            read_name(&who).map(Mpdu::Probe)
        }
        _ => Err(Malformed),
    }
}
