//! P2, the message people exchange: a heading and a body in parts (X.420,
//! 1984).  Services 11.2 has it field by field in `P2Impl`, and gives the
//! kinds of body part ViewPoint has as parts agreed on within a country,
//! 310 for the United States.

use super::ber::{app, cons, ctx, int, prim, read, uni, Element, Malformed, Result, Tag, IA5, INTEGER, NUMERIC, OCTETS, PRINTABLE, SEQUENCE, SET, TELETEX};
use super::p1;
use crate::mail::rname::Gateway;

const MESSAGE_ID: Tag = app(11);
const OR_NAME: Tag = app(0);
/// The country whose agreement Xerox's body parts are under.
const XEROX: u32 = 310;
/// The countries' numbers (X.121).
const COUNTRIES: std::ops::RangeInclusive<u32> = 200..=799;

const MAX_NAMES: usize = 1000;
const MAX_BODIES: usize = crate::mail::MAX_PARTS;
/// The deepest one message is forwarded in others.
const MAX_FORWARDED: u32 = 8;
const MAX_TEXT: usize = 256;

/// XNS body part types, and the numbers they have under Xerox's agreement
/// (`MGWMessageConversionImplG` entries 10 and 18).
const KINDS: [(u32, u32); 21] = [
    (1, 11),
    (2, 12),
    (3, 13),
    (4, 14),
    (5, 15),
    (7, 16),
    (12, 17),
    (4910, 18),
    (4911, 19),
    (4920, 20),
    (4921, 21),
    (21, 22),
    (5001, 23),
    (5002, 24),
    (5003, 25),
    (5004, 26),
    (5005, 27),
    (5006, 28),
    (5007, 29),
    (5008, 30),
    (5009, 31),
];

/// Who a heading names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Descriptor {
    pub name: Option<Gateway>,
    /// The name as people write it, in Xerox's characters, which T.61's are
    /// among.
    pub free: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MessageId {
    pub user: Option<Gateway>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Body {
    /// Lines that end with a carriage return and a line feed.
    Ia5(Vec<u8>),
    /// Pages of T.61 text.
    Teletex(Vec<u8>),
    /// A body part of an XNS type.
    Xerox { kind: u32, data: Vec<u8> },
    Forwarded(Box<Message>),
    /// Any other, by its tag's number, as it came.
    Other(u32, Vec<u8>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    pub id: MessageId,
    pub originator: Option<Descriptor>,
    pub authorizing: Vec<Descriptor>,
    pub to: Vec<Descriptor>,
    pub copies: Vec<Descriptor>,
    pub blind: Vec<Descriptor>,
    pub in_reply_to: Option<MessageId>,
    pub subject: String,
    pub expires: Option<i64>,
    pub reply_by: Option<i64>,
    pub reply_to: Vec<Descriptor>,
    /// 0 is low, 1 normal and 2 high.
    pub importance: u32,
    /// 1 is personal, 2 private and 3 company confidential.
    pub sensitivity: Option<u32>,
    pub body: Vec<Body>,
}

/// What a P1 envelope holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    Message(Message),
    /// Tells that a message was read, or wasn't.
    Status,
}

fn bytes(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u32 as u8).collect()
}

fn message_id(tag: Tag, i: &MessageId) -> Vec<u8> {
    cons(tag, i.user.iter().map(|u| p1::name(OR_NAME, u)).chain([prim(PRINTABLE, &i.text)]))
}

fn descriptor(tag: Tag, d: &Descriptor) -> Vec<u8> {
    cons(tag, d.name.iter().map(|n| p1::name(OR_NAME, n)).chain(d.free.iter().map(|f| prim(ctx(0), bytes(f)))))
}

pub fn encode(m: &Message) -> Vec<u8> {
    message(ctx(0), m)
}

fn message(tag: Tag, m: &Message) -> Vec<u8> {
    let mut h = vec![message_id(MESSAGE_ID, &m.id)];
    h.extend(m.originator.as_ref().map(|o| descriptor(ctx(0), o)));
    for (n, names) in [(2, &m.to), (3, &m.copies), (4, &m.blind)] {
        if !names.is_empty() {
            h.push(cons(ctx(n), names.iter().map(|r| cons(SET, [descriptor(ctx(0), r)]))));
        }
    }
    h.extend(m.in_reply_to.as_ref().map(|i| message_id(ctx(5), i)));
    if !m.subject.is_empty() {
        h.push(cons(ctx(8), [prim(TELETEX, bytes(&m.subject))]));
    }
    if !m.reply_to.is_empty() {
        h.push(cons(ctx(11), m.reply_to.iter().map(|r| descriptor(SET, r))));
    }
    cons(tag, [cons(SET, h), cons(SEQUENCE, m.body.iter().map(body))])
}

fn body(b: &Body) -> Vec<u8> {
    match b {
        Body::Ia5(t) => cons(ctx(0), [cons(SET, [int(ctx(0), 5)]), prim(IA5, t)]),
        Body::Teletex(t) => cons(ctx(5), [cons(SET, [int(ctx(0), 1)]), cons(SEQUENCE, [prim(TELETEX, t)])]),
        Body::Xerox { kind, data } => match KINDS.iter().find(|k| k.0 == *kind) {
            Some((_, n)) => cons(ctx(XEROX), [int(INTEGER, *n), prim(OCTETS, data)]),
            None => prim(ctx(14), data),
        },
        Body::Forwarded(m) => cons(ctx(9), [cons(SET, [] as [&[u8]; 0]), message(SEQUENCE, m)]),
        Body::Other(n, data) => prim(ctx(*n), data),
    }
}

/// The kinds of text in a body, as the envelope tells them.
pub fn kinds(m: &Message) -> u8 {
    m.body.iter().fold(0, |k, b| {
        k | match b {
            Body::Ia5(_) => 0x20,
            Body::Teletex(_) => 0x04,
            Body::Xerox { .. } | Body::Other(..) => 0x80,
            Body::Forwarded(m) => kinds(m),
        }
    })
}

fn short(e: &Element) -> Result<String> {
    Ok(e.text()?.chars().take(MAX_TEXT).collect())
}

fn read_message_id(e: &Element) -> Result<MessageId> {
    let mut i = MessageId::default();
    for c in e.children()? {
        match c.tag {
            OR_NAME => i.user = Some(p1::read_name(&c)?),
            PRINTABLE | NUMERIC | IA5 => i.text = short(&c)?,
            _ => {}
        }
    }
    Ok(i)
}

fn read_descriptor(e: &Element) -> Result<Descriptor> {
    let mut d = Descriptor::default();
    for c in e.children()? {
        match c.tag {
            OR_NAME => d.name = Some(p1::read_name(&c)?),
            t if t == ctx(0) => d.free = Some(short(&c)?),
            _ => {}
        }
    }
    Ok(d)
}

fn descriptors(e: &Element) -> Result<Vec<Descriptor>> {
    e.children()?.iter().take(MAX_NAMES).map(read_descriptor).collect()
}

/// A heading's recipients, each a descriptor in a set with what is asked
/// of it.
fn recipients(e: &Element) -> Result<Vec<Descriptor>> {
    e.children()?.iter().take(MAX_NAMES).map(|r| read_descriptor(r.children()?.iter().find(|c| c.tag == ctx(0)).ok_or(Malformed)?)).collect()
}

/// Read what an envelope holds.
pub fn decode(b: &[u8]) -> Result<Content> {
    let e = read(b)?;
    match e.tag {
        t if t == ctx(0) => read_message(&e, 0).map(Content::Message),
        t if t == ctx(1) => Ok(Content::Status),
        _ => Err(Malformed),
    }
}

fn read_message(e: &Element, depth: u32) -> Result<Message> {
    let both = e.children()?;
    let [heading, bodies] = both.as_slice() else { return Err(Malformed) };
    let mut m = Message { importance: 1, ..Message::default() };
    for c in heading.children()? {
        match c.tag {
            MESSAGE_ID => m.id = read_message_id(&c)?,
            Tag(super::ber::Class::Context, n) => match n {
                0 => m.originator = Some(read_descriptor(&c)?),
                1 => m.authorizing = descriptors(&c)?,
                2 => m.to = recipients(&c)?,
                3 => m.copies = recipients(&c)?,
                4 => m.blind = recipients(&c)?,
                5 => m.in_reply_to = Some(read_message_id(&c)?),
                8 => m.subject = short(&c.inner().unwrap_or(c))?,
                9 => m.expires = Some(c.time()?),
                10 => m.reply_by = Some(c.time()?),
                11 => m.reply_to = descriptors(&c)?,
                12 => m.importance = c.number()?,
                13 => m.sensitivity = Some(c.number()?),
                _ => {}
            },
            _ => {}
        }
    }
    let bodies = bodies.children()?;
    if bodies.len() > MAX_BODIES {
        return Err(Malformed);
    }
    m.body = bodies.iter().map(|b| read_body(b, depth)).collect::<Result<_>>()?;
    Ok(m)
}

fn read_body(e: &Element, depth: u32) -> Result<Body> {
    let Tag(super::ber::Class::Context, n) = e.tag else { return Err(Malformed) };
    Ok(match n {
        0 => match e.children()?.as_slice() {
            [_, text] => Body::Ia5(text.bytes()?),
            _ => return Err(Malformed),
        },
        5 => match e.children()?.as_slice() {
            // Each page is a string of its own.
            [_, pages] => {
                let mut text = Vec::new();
                for p in pages.children()? {
                    if !text.is_empty() {
                        text.push(b'\r');
                    }
                    text.extend(p.bytes()?);
                }
                Body::Teletex(text)
            }
            _ => return Err(Malformed),
        },
        9 if depth < MAX_FORWARDED => {
            let parts = e.children()?;
            let m = parts.last().filter(|m| m.tag == uni(16) || m.tag == ctx(0)).ok_or(Malformed)?;
            Body::Forwarded(Box::new(read_message(m, depth + 1)?))
        }
        XEROX => match e.children()?.as_slice() {
            [n, data] => match KINDS.iter().find(|k| Ok(k.1) == n.number()) {
                Some((kind, _)) => Body::Xerox { kind: *kind, data: data.bytes()? },
                None => Body::Other(XEROX, e.raw.to_vec()),
            },
            _ => Body::Other(XEROX, e.raw.to_vec()),
        },
        n if n < 15 || COUNTRIES.contains(&n) => Body::Other(n, e.bytes().unwrap_or_else(|_| e.raw.to_vec())),
        _ => return Err(Malformed),
    })
}
