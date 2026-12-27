//! Mail as clients before Services 10 send and read it (MailTransport 4,
//! Inbasket 1): a standard message (old contents type 0) is one Filing
//! serialized file whose attributes carry the heading (From, To, cc,
//! Reply-to, Subject as the file's name, In-Reply-to, the Note, and the
//! body's size and type as the file's own) and whose content and
//! children are the body file's.  Interlisp's Lafite (PARC
//! `[phylum]<LispLibrary>Lyric>NSMAIL`) writes and reads exactly this.
//!
//! Drongo keeps MailFormat 3 messages; these convert the way SDS 14
//! GVDS's `MSFormatConversionImplA.OldEnvelopeAndContentsToNew` and
//! `MSFormatConversionImplB.NewToOldAttributes` do: the old attributes
//! become the heading's primary attributes, BodySize and BodyType ride
//! as user-defined attributes 116 and 117 (`EncodeAttributeType`: old
//! type + 100), the Note becomes a multinational note body part, and a
//! body (BodyType other than 4, empty) becomes a serialized file body
//! part of `OldBodyTypeToNew`'s type, with every attribute the message
//! came with, so the file keeps its name and type.  `from_new` goes the
//! other way.

mod from_new;

use super::heading::{HEADING_PART, MULTINATIONAL_NOTE, STANDARD_MESSAGE};
use crate::xns::courier::{Malformed, Reader, Writer};
pub use from_new::{to_old, NewMessage, OldForm, UNDELIVERABLE};

/// The old mail attributes (Lafite's \NSMAIL.ATTRIBUTES; the SDS
/// `DecodeAttribute` table).
pub mod attr {
    pub const SUBJECT: u32 = 9;
    pub const BODY_SIZE: u32 = 16;
    pub const BODY_TYPE: u32 = 17;
    pub const FROM: u32 = 4672;
    pub const REPLY_TO: u32 = 4674;
    pub const TO: u32 = 4676;
    pub const CC: u32 = 4677;
    pub const NOTE: u32 = 4687;
    pub const IN_REPLY_TO: u32 = 4690;
}

/// MailFormat 3 heading attributes used here.
mod new {
    pub const MESSAGE_ID: u32 = 1;
    pub const ORIGINATOR: u32 = 2;
    pub const AUTHORIZING_USERS: u32 = 3;
    pub const PRIMARY_RECIPIENTS: u32 = 4;
    pub const COPY_RECIPIENTS: u32 = 5;
    pub const IN_REPLY_TO: u32 = 7;
    pub const SUBJECT: u32 = 10;
    pub const REPLY_TO_USERS: u32 = 13;
    /// User-defined attributes holding an old attribute (type + 100).
    pub const OLD_BODY_SIZE: u32 = 116;
    pub const OLD_BODY_TYPE: u32 = 117;
}

/// The old standard message's contents type, and Filing's serialized
/// file version (Lafite checks it).
pub const OLD_STANDARD_MESSAGE: u32 = 0;
pub const SERIALIZED_VERSION: u32 = 2;
/// BodyType for a message that is only its note.
pub const EMPTY_BODY: u32 = 4;
/// The type of the one body part that holds an old message whose contents
/// are not a standard message's (`OldEnvelopeAndContentsToNew`).
pub const WHOLE_CONTENTS: u32 = u32::MAX;
/// Body part types for files (MailFormat 3).
const VP_FOLDER: u32 = 1;
const VP_DOCUMENT: u32 = 3;
const OTHER_NS_FILE: u32 = 4;
/// The 860 document file type, and its body part type.
pub(crate) const FILE_860: u32 = 0x1400;
const PART_860: u32 = 0x15;

const MAX_ATTRIBUTES: usize = 500;
const MAX_NAMES: usize = 500;
const MAX_DEPTH: usize = 16;

/// An attribute: its type and value words, as bytes.
pub type Attribute = (u32, Vec<u8>);

/// A serialized file: its version, attributes, the content's bytes, and the
/// children as they were sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree {
    pub version: u32,
    pub attributes: Vec<Attribute>,
    pub data: Vec<u8>,
    pub children: Vec<u8>,
}

impl Default for Tree {
    fn default() -> Tree {
        Tree { version: SERIALIZED_VERSION, attributes: Vec::new(), data: Vec::new(), children: Vec::new() }
    }
}

fn read_attributes(r: &mut Reader) -> Result<Vec<Attribute>, Malformed> {
    let n = usize::from(r.word()?);
    if n > MAX_ATTRIBUTES {
        return Err(Malformed);
    }
    (0..n).map(|_| Ok((r.long()?, r.words()?.iter().flat_map(|w| w.to_be_bytes()).collect()))).collect()
}

fn write_attributes(w: &mut Writer, a: &[Attribute]) {
    w.word(a.len() as u16);
    for (t, v) in a {
        w.long(*t).word((v.len() / 2) as u16).bytes(v);
    }
}

/// A StreamOfUnspecified and its lastByteIsSignificant flag.
fn read_content(r: &mut Reader) -> Result<Vec<u8>, Malformed> {
    let mut data = Vec::new();
    loop {
        let last = r.word()?;
        let words = r.words()?;
        if (data.len() + words.len() * 2) as u64 > super::MAX_MESSAGE {
            return Err(Malformed);
        }
        data.extend(words.iter().flat_map(|w| w.to_be_bytes()));
        match last {
            0 => continue,
            1 => break,
            _ => return Err(Malformed),
        }
    }
    if !r.bool()? {
        data.pop();
    }
    Ok(data)
}

fn write_content(w: &mut Writer, data: &[u8]) {
    for (i, chunk) in data.chunks(2 * 0x7ffe).enumerate() {
        let last = (i + 1) * 2 * 0x7ffe >= data.len();
        w.word(u16::from(last)).word(chunk.len().div_ceil(2) as u16).bytes(chunk);
        if chunk.len() % 2 == 1 {
            w.bytes(&[0]);
        }
    }
    if data.is_empty() {
        w.word(1).word(0);
    }
    w.bool(data.len().is_multiple_of(2));
}

fn skip_tree(r: &mut Reader, depth: usize) -> Result<(), Malformed> {
    if depth > MAX_DEPTH {
        return Err(Malformed);
    }
    read_attributes(r)?;
    read_content(r)?;
    for _ in 0..r.word()? {
        skip_tree(r, depth + 1)?;
    }
    Ok(())
}

fn read_tree(r: &mut Reader) -> Result<Tree, Malformed> {
    let version = r.long()?;
    let attributes = read_attributes(r)?;
    let data = read_content(r)?;
    let start = r.rest();
    for _ in 0..r.word()? {
        skip_tree(r, 1)?;
    }
    let children = start[..start.len() - r.rest().len()].to_vec();
    Ok(Tree { version, attributes, data, children })
}

fn write_tree(w: &mut Writer, t: &Tree) {
    write_attributes(w, &t.attributes);
    write_content(w, &t.data);
    if t.children.is_empty() {
        w.word(0);
    } else {
        w.bytes(&t.children);
    }
}

pub fn read_file(b: &[u8]) -> Result<Tree, Malformed> {
    read_tree(&mut Reader::new(b))
}

pub fn write_file(t: &Tree) -> Vec<u8> {
    let mut w = Writer::default();
    w.long(t.version);
    write_tree(&mut w, t);
    w.done()
}

fn words_of(v: &[u8]) -> Reader<'_> {
    Reader::new(v)
}

/// An old NAME.LIST (plain Clearinghouse names) as "o:d:g" strings; one
/// that ends early is as if it were not there (`NilAttribute`).
fn names(v: &[u8]) -> Vec<String> {
    let mut r = words_of(v);
    let n = r.word().unwrap_or(0);
    (0..n).map(|_| crate::chs::Name::read(&mut r).map(|n| n.to_string())).collect::<Result<_, _>>().unwrap_or_default()
}

fn name_list(names: &[String]) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(names.len() as u16);
    for n in names {
        plain(&mut w, n);
    }
    w.done()
}

fn plain(w: &mut Writer, n: &str) {
    let mut p = n.splitn(3, ':');
    let (o, d, g) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
    w.string(g).string(d).string(o);
}

/// An RName (MailFormat): CHOICE xns(0) of a Name.
fn rname(w: &mut Writer, n: &str) {
    w.word(0);
    plain(w, n);
}

fn rname_list(names: &[String]) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(names.len() as u16);
    for n in names {
        rname(&mut w, n);
    }
    w.done()
}

fn string(s: &str) -> Vec<u8> {
    Writer::default().string(s).done()
}

fn long(v: u32) -> Vec<u8> {
    Writer::default().long(v).done()
}

/// What the old attributes of a message say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OldHeading {
    pub from: Vec<String>,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub reply_to: Vec<String>,
    pub subject: String,
    pub in_reply_to: String,
    pub note: String,
    pub body_size: u32,
    pub body_type: u32,
}

/// What a message's attributes say of it (`DecodeAttributeList`): one that
/// can't be read is as if it were not there, and a message that doesn't say
/// what its body is has one of type 0.
fn decode(attributes: &[Attribute]) -> OldHeading {
    let mut h = OldHeading::default();
    for (t, v) in attributes {
        let text = || Reader::new(v).string().unwrap_or_default();
        match *t {
            attr::FROM => h.from = names(v),
            attr::TO => h.to = names(v),
            attr::CC => h.cc = names(v),
            attr::REPLY_TO => h.reply_to = names(v),
            attr::SUBJECT => h.subject = text(),
            attr::NOTE => h.note = text(),
            attr::IN_REPLY_TO => h.in_reply_to = text(),
            attr::BODY_SIZE => h.body_size = Reader::new(v).long().unwrap_or(0),
            attr::BODY_TYPE => h.body_type = Reader::new(v).long().unwrap_or(0),
            _ => {}
        }
    }
    h
}

/// An old message's heading and its body's data.
pub fn open(file: &[u8]) -> Option<(OldHeading, Vec<u8>)> {
    let tree = read_file(file).ok()?;
    Some((decode(&tree.attributes), tree.data))
}

/// An old message of this heading and body.
pub fn compose(h: &OldHeading, data: Vec<u8>) -> Vec<u8> {
    write_file(&Tree { attributes: from_new::attributes_of(h), data, ..Tree::default() })
}

/// The body part type an old body type becomes (`OldBodyTypeToNew`):
/// folder, text file and document keep their numbers, the empty body
/// has none, an 860 document is 0x15, anything else another NS file.
pub fn body_part_type(old: u32) -> Option<u32> {
    match old {
        1..=3 => Some(old),
        EMPTY_BODY => None,
        FILE_860 => Some(PART_860),
        _ => Some(OTHER_NS_FILE),
    }
}

/// An IPMessageID: the originator's RName and a unique string.
fn message_id(originator: &str, unique: &str) -> Vec<u8> {
    let mut w = Writer::default();
    rname(&mut w, originator);
    w.string(unique);
    w.done()
}

/// Convert an old standard message posted by `poster` into MailFormat 3
/// body parts; `id` makes the heading's unique message ID, and `untitled`
/// is the subject of one without.
pub fn to_new(content: &[u8], poster: &str, id: &str, untitled: &str) -> Result<Vec<(u32, Vec<u8>)>, Malformed> {
    let tree = read_file(content)?;
    let h = decode(&tree.attributes);
    let mut heading: Vec<Attribute> = vec![(new::MESSAGE_ID, message_id(poster, id)), (new::ORIGINATOR, {
        let mut w = Writer::default();
        rname(&mut w, poster);
        w.done()
    })];
    for (t, list) in [(new::AUTHORIZING_USERS, &h.from), (new::PRIMARY_RECIPIENTS, &h.to), (new::COPY_RECIPIENTS, &h.cc)] {
        if !list.is_empty() {
            heading.push((t, rname_list(list)));
        }
    }
    if !h.in_reply_to.is_empty() {
        heading.push((new::IN_REPLY_TO, message_id("", &h.in_reply_to)));
    }
    let subject = if h.subject.is_empty() { untitled } else { &h.subject };
    if !subject.is_empty() {
        heading.push((new::SUBJECT, string(subject)));
    }
    if !h.reply_to.is_empty() {
        heading.push((new::REPLY_TO_USERS, rname_list(&h.reply_to)));
    }
    if h.body_size != 0 && h.body_size != u32::MAX {
        heading.push((new::OLD_BODY_SIZE, long(h.body_size)));
    }
    if h.body_type != 0 {
        heading.push((new::OLD_BODY_TYPE, long(h.body_type)));
    }
    let mut w = Writer::default();
    write_attributes(&mut w, &heading);
    let mut parts = vec![(HEADING_PART, w.done())];
    if !h.note.is_empty() {
        parts.push((MULTINATIONAL_NOTE, crate::mail::format::note(&h.note)));
    }
    if let Some(t) = body_part_type(h.body_type) {
        parts.push((t, write_file(&Tree { version: SERIALIZED_VERSION, ..tree })));
    }
    Ok(parts)
}

/// An old contents type as a new one (`ConvertToNewContentType`: the
/// standard message is 4, 1 to 3 keep their numbers; SDS makes any other
/// an invalid type, Drongo keeps it), and back.
pub fn new_contents_type(old: u32) -> u32 {
    if old == OLD_STANDARD_MESSAGE {
        STANDARD_MESSAGE
    } else {
        old
    }
}

pub fn old_contents_type(new: u32) -> u32 {
    if new == STANDARD_MESSAGE {
        OLD_STANDARD_MESSAGE
    } else {
        new
    }
}

#[cfg(test)]
pub mod tests;
