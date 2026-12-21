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
//! part of `OldBodyTypeToNew`'s type holding the remaining attributes.

use super::heading::{HEADING_PART, IA5_NOTE, MULTINATIONAL_NOTE, STANDARD_MESSAGE};
use crate::xns::courier::{Malformed, Reader, Writer};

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
/// Body part types for files (MailFormat 3).
const VP_FOLDER: u32 = 1;
const OTHER_NS_FILE: u32 = 4;
/// The 860 document file type, and its body part type.
const FILE_860: u32 = 0x1400;
const PART_860: u32 = 0x15;

const MAX_ATTRIBUTES: usize = 500;
const MAX_NAMES: usize = 500;
const MAX_DEPTH: usize = 16;

/// An attribute: its type and value words, as bytes.
pub type Attribute = (u32, Vec<u8>);

/// A serialized tree: attributes, the content's bytes, and the children
/// as they were sent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tree {
    pub attributes: Vec<Attribute>,
    pub data: Vec<u8>,
    pub children: Vec<u8>,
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
        if data.len() + words.len() * 2 > super::MAX_MESSAGE {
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
    let attributes = read_attributes(r)?;
    let data = read_content(r)?;
    let start = r.rest();
    for _ in 0..r.word()? {
        skip_tree(r, 1)?;
    }
    let children = start[..start.len() - r.rest().len()].to_vec();
    Ok(Tree { attributes, data, children })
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

/// A serialized file: version, then the tree.
pub fn read_file(b: &[u8]) -> Result<Tree, Malformed> {
    let mut r = Reader::new(b);
    r.long()?;
    read_tree(&mut r)
}

pub fn write_file(t: &Tree) -> Vec<u8> {
    let mut w = Writer::default();
    w.long(SERIALIZED_VERSION);
    write_tree(&mut w, t);
    w.done()
}

fn words_of(v: &[u8]) -> Reader<'_> {
    Reader::new(v)
}

/// An old NAME.LIST (plain Clearinghouse names) as "o:d:g" strings.
fn names(v: &[u8]) -> Vec<String> {
    let mut r = words_of(v);
    let n = r.word().map_or(0, usize::from).min(MAX_NAMES);
    (0..n).map_while(|_| crate::chs::Name::read(&mut r).ok().map(|n| n.to_string())).collect()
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

fn read_rname(r: &mut Reader) -> Option<String> {
    (r.word().ok()? == 0).then_some(())?;
    crate::chs::Name::read(r).ok().map(|n| n.to_string())
}

fn rname_list(names: &[String]) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(names.len() as u16);
    for n in names {
        rname(&mut w, n);
    }
    w.done()
}

fn read_rnames(v: &[u8]) -> Vec<String> {
    let mut r = Reader::new(v);
    let n = r.word().map_or(0, usize::from).min(MAX_NAMES);
    (0..n).map_while(|_| read_rname(&mut r)).collect()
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

/// Split a message's attributes into its heading and the rest (which
/// are the body file's own).
fn decode(attributes: Vec<Attribute>) -> (OldHeading, Vec<Attribute>) {
    let mut h = OldHeading { body_type: EMPTY_BODY, ..OldHeading::default() };
    let mut rest = Vec::new();
    for (t, v) in attributes {
        let text = || Reader::new(&v).string().unwrap_or_default();
        match t {
            attr::FROM => h.from = names(&v),
            attr::TO => h.to = names(&v),
            attr::CC => h.cc = names(&v),
            attr::REPLY_TO => h.reply_to = names(&v),
            attr::SUBJECT => h.subject = text(),
            attr::NOTE => h.note = text(),
            attr::IN_REPLY_TO => h.in_reply_to = text(),
            attr::BODY_SIZE => h.body_size = Reader::new(&v).long().unwrap_or(0),
            attr::BODY_TYPE => h.body_type = Reader::new(&v).long().unwrap_or(EMPTY_BODY),
            _ => rest.push((t, v)),
        }
    }
    (h, rest)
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

/// The old body type a file body part is (`GetOldBodyType`); another NS
/// file says its type in its own attributes.
fn old_body_type(part: u32, own: &[Attribute]) -> u32 {
    match part {
        1..=3 => part,
        PART_860 => FILE_860,
        _ => own.iter().find(|a| a.0 == attr::BODY_TYPE).and_then(|a| Reader::new(&a.1).long().ok()).unwrap_or(0),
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
    let (h, rest) = decode(tree.attributes);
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
        parts.push((MULTINATIONAL_NOTE, string(&h.note)));
    }
    if let Some(t) = body_part_type(h.body_type) {
        parts.push((t, write_file(&Tree { attributes: rest, data: tree.data, children: tree.children })));
    }
    Ok(parts)
}

/// Note body parts an old client can show (`IsCompatibleWithOldNote`).
fn is_old_note(t: u32) -> bool {
    t == MULTINATIONAL_NOTE || t == IA5_NOTE
}

/// Body parts an old client can hold as its body (`IsCompatibleWithOldBody`).
fn is_old_body(t: u32) -> bool {
    (VP_FOLDER..=OTHER_NS_FILE).contains(&t) || t == PART_860
}

/// Notes SDS can't put in an old note: ISO 6937 and JP1 text
/// (`IsISO6937Note`, `IsJP1TextNote`).
const ISO6937_NOTE: u32 = 11;
const JP1_NOTE: u32 = 0x1b8_0001;
/// The longest note `ConvertBodyParts` builds; a note that would make it
/// longer is left out.
const NOTE_LIMIT: usize = 8000;
/// The heading attribute holding forwarded messages' headings (MailFormat 3
/// forwardedHeadings).
const FORWARDED_HEADINGS: u32 = 20;
/// The dashes before the first level of forwarded messages; each level in
/// is five fewer (`AppendForwardedMessagesToNote` 60, `IndentDashes`).
const FORWARD_DASHES: usize = 60;

/// The words SDS 14 takes from the Mail Service's message file
/// (`MSMessageKeys`), which is not on the SDS CDs; these are Drongo's.
mod words {
    /// Key 253 (`PrependTooComplexMessage`), inside "[" and "].".
    pub const TOO_COMPLEX: &str = "Part of this message can only be read by a newer mail client";
    /// Keys 0x10a-0x113 (`FormatForwardedHeader`).
    pub const SENDER: &str = "Sender: ";
    pub const DATE: &str = "Date: ";
    pub const SUBJECT: &str = "Subject: ";
    pub const FROM: &str = "From: ";
    pub const TO: &str = "To: ";
    pub const CC: &str = "cc: ";
    pub const IN_REPLY_TO: &str = "In-Reply-to: ";
    pub const REPLY_TO: &str = "Reply-to: ";
    pub const NAME_SEPARATOR: &str = ", ";
}

/// A heading body part's attributes.
fn heading_attributes_of(b: &[u8]) -> Vec<Attribute> {
    let mut r = Reader::new(b);
    let n = r.word().map_or(0, usize::from).min(MAX_ATTRIBUTES);
    let mut a = Vec::new();
    for _ in 0..n {
        let (Ok(kind), Ok(v)) = (r.long(), r.words()) else { break };
        a.push((kind, v.iter().flat_map(|w| w.to_be_bytes()).collect()));
    }
    a
}

/// A heading's inReplyTo as old text: the unique string, and the
/// originator after it when there is one.
fn in_reply_to_text(v: &[u8]) -> String {
    let mut r = Reader::new(v);
    let who = read_rname(&mut r).unwrap_or_default();
    let unique = r.string().unwrap_or_default();
    if who.trim_matches(':').is_empty() {
        unique
    } else {
        format!("{unique} ({who})")
    }
}

/// One forwarded message (MailFormat 3 ForwardedMessageInfo): its
/// envelope's originator and posting time, its heading, the body parts
/// that are its own, and the forwarded message it was forwarded in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Forwarded {
    originator: Option<String>,
    posted: Option<u32>,
    heading: Vec<Attribute>,
    parts: Vec<usize>,
    parent: Option<usize>,
}

fn read_forwarded(v: &[u8]) -> Vec<Forwarded> {
    let mut r = Reader::new(v);
    let n = r.word().map_or(0, usize::from).min(MAX_ATTRIBUTES);
    let mut out = Vec::new();
    for _ in 0..n {
        let Some(f) = (|| -> Result<Forwarded, Malformed> {
            let mut f = Forwarded::default();
            for _ in 0..r.word()?.min(100) {
                let (kind, v) = (r.long()?, r.words()?);
                let v: Vec<u8> = v.iter().flat_map(|w| w.to_be_bytes()).collect();
                let mut vr = Reader::new(&v);
                match kind {
                    // postmark: [postedAt RName, time]
                    0 => {
                        if read_rname(&mut vr).is_some() {
                            f.posted = vr.long().ok();
                        }
                    }
                    // originator
                    5 => f.originator = read_rname(&mut vr),
                    _ => {}
                }
            }
            for _ in 0..r.word()?.min(150) {
                let (kind, v) = (r.long()?, r.words()?);
                f.heading.push((kind, v.iter().flat_map(|w| w.to_be_bytes()).collect()));
            }
            for _ in 0..r.word()?.min(500) {
                f.parts.push(usize::from(r.word()?));
            }
            f.parent = match r.word()? {
                0 => None,
                1 => Some(usize::from(r.word()?)),
                _ => return Err(Malformed),
            };
            Ok(f)
        })()
        .ok() else {
            break;
        };
        out.push(f);
    }
    out
}

/// Whether body part `i` is a forwarded message's own (`IsForwardedBodyPart`,
/// nested headings included).
fn is_forwarded_part(i: usize, heading: &[Attribute], depth: usize) -> bool {
    depth < MAX_DEPTH
        && heading.iter().filter(|a| a.0 == FORWARDED_HEADINGS).any(|a| {
            read_forwarded(&a.1).iter().any(|f| f.parts.contains(&i) || is_forwarded_part(i, &f.heading, depth + 1))
        })
}

/// A name as `FormatForwardedHeader` shows it: object, then domain and
/// organization each after a colon, leaving out any that is empty or,
/// when the forwarded message's sender is known, the same as the
/// sender's (`UnqualifyNameList`: domain and organization are compared
/// on their own).
fn shown_name(n: &str, sender: Option<&str>) -> String {
    let mut p = n.splitn(3, ':');
    let (o, mut d, mut g) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
    if let Some(s) = sender {
        let mut q = s.splitn(3, ':');
        let (_, sd, sg) = (q.next(), q.next().unwrap_or(""), q.next().unwrap_or(""));
        if d.eq_ignore_ascii_case(sd) {
            d = "";
        }
        if g.eq_ignore_ascii_case(sg) {
            g = "";
        }
    }
    let mut s = o.to_string();
    for part in [d, g] {
        if !part.is_empty() {
            s.push(':');
            s.push_str(part);
        }
    }
    s
}

/// A forwarded message's heading as text (`FormatForwardedHeader`): its
/// sender and posting time, a blank line, then subject, from, to, cc,
/// in-reply-to and reply-to, each on its line when present, and a blank
/// line.
fn forwarded_header(f: &Forwarded, note: &mut String) {
    if let Some(o) = &f.originator {
        note.push_str(words::SENDER);
        note.push_str(&shown_name(o, None));
        note.push('\r');
        note.push_str(words::DATE);
        if let Some(t) = f.posted {
            note.push_str(&crate::exec::format::local_date(i64::from(t) - crate::xns::filing::tree::XEROX_EPOCH));
        }
    }
    note.push('\r');
    let sender = f.originator.as_deref();
    let (mut subject, mut from, mut to, mut cc, mut reply_to, mut in_reply_to) = (String::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), String::new());
    for (kind, v) in &f.heading {
        match *kind {
            new::SUBJECT => subject = Reader::new(v).string().unwrap_or_default(),
            new::AUTHORIZING_USERS => from = read_rnames(v),
            new::PRIMARY_RECIPIENTS => to = read_rnames(v),
            new::COPY_RECIPIENTS => cc = read_rnames(v),
            new::REPLY_TO_USERS => reply_to = read_rnames(v),
            new::IN_REPLY_TO => in_reply_to = in_reply_to_text(v),
            _ => {}
        }
    }
    if from.is_empty() {
        from.extend(f.originator.clone());
    }
    if !subject.is_empty() {
        note.push_str(words::SUBJECT);
        note.push_str(&subject);
        note.push('\r');
    }
    let list = |note: &mut String, label: &str, names: &[String]| {
        if !names.is_empty() {
            note.push_str(label);
            note.push_str(&names.iter().map(|n| shown_name(n, sender)).collect::<Vec<_>>().join(words::NAME_SEPARATOR));
            note.push('\r');
        }
    };
    list(note, words::FROM, &from);
    list(note, words::TO, &to);
    list(note, words::CC, &cc);
    if !in_reply_to.is_empty() {
        note.push_str(words::IN_REPLY_TO);
        note.push_str(&in_reply_to);
        note.push('\r');
    }
    list(note, words::REPLY_TO, &reply_to);
    note.push('\r');
}

/// A line of dashes on its own line (`AppendDashes`).
fn dashes(note: &mut String, n: usize) {
    note.push('\r');
    note.push_str(&"-".repeat(n));
    note.push('\r');
}

/// The forwarded messages a heading names, each with its heading and its
/// own notes, nested ones five dashes in (`AppendForwardedMessages`).
fn forwarded_messages(heading: &[Attribute], parts: &[(u32, Vec<u8>)], indent: usize, note: &mut String, depth: usize) {
    if depth >= MAX_DEPTH {
        return;
    }
    for (_, v) in heading.iter().filter(|a| a.0 == FORWARDED_HEADINGS) {
        let list = read_forwarded(v);
        let mut i = 0;
        while i < list.len() {
            let next = forwarded_group(&list, i, None, indent, parts, note, depth);
            i = next.max(i + 1);
        }
    }
}

/// `ProcessForwardedHeadings`: the messages from `i` on that were
/// forwarded in `parent`, each followed by those forwarded in it; it stops
/// at the first that belongs elsewhere and answers where it stopped.
fn forwarded_group(list: &[Forwarded], mut i: usize, parent: Option<usize>, indent: usize, parts: &[(u32, Vec<u8>)], note: &mut String, depth: usize) -> usize {
    while i < list.len() {
        let f = &list[i];
        match f.parent {
            None if parent.is_some() => return i,
            Some(p) if Some(p) != parent => {
                if p + 1 == i && indent > 5 && depth < MAX_DEPTH {
                    i = forwarded_group(list, i, Some(p), indent - 5, parts, note, depth + 1);
                    continue;
                }
                // A parent that is neither this level's nor the message
                // just before: SDS signals and goes on past it.
                return i + 1;
            }
            _ => {}
        }
        note.push('\r');
        dashes(note, indent);
        forwarded_header(f, note);
        for &j in &f.parts {
            if let Some((t, b)) = parts.get(j) {
                if is_old_note(*t) {
                    note.push_str(&super::format::note_text(b));
                }
            }
        }
        if indent > 5 {
            forwarded_messages(&f.heading, parts, indent - 5, note, depth + 1);
        }
        i += 1;
    }
    i
}

/// What a new message says in old terms: its old heading and body file
/// (`ConvertBodyParts`, `NewToOldAttributes`).  Every note that is not a
/// forwarded message's own goes into the Note, a blank line between two,
/// as long as the Note stays within 8000 characters; the first file an
/// old client can hold is the body, its type its part's
/// (`MaybeGetOldBodyInfo`) unless the heading keeps an old BodyType (117,
/// `GetOldBodyType`).  The forwarded messages' headings and notes follow
/// the Note (`AppendForwardedMessagesToNote`).  A second body, a part of
/// another kind or a heading attribute an old client has no place for
/// puts "[...]." before the Note, and so do an ISO 6937 note, a JP1 note
/// and a note left out for length, each once
/// (`PrependTooComplexMessage`).
/// The subject an old client is shown for a message that has none
/// (SDS 14 `MSFormatConversionImplB`, a literal, not a message file text).
pub const UNDELIVERABLE: &str = "Undeliverable Mail";

fn old_message(parts: &[(u32, Vec<u8>)], originator: &str) -> (OldHeading, Tree) {
    let mut h = OldHeading { body_type: EMPTY_BODY, ..OldHeading::default() };
    let mut authorizing = Vec::new();
    let mut kept_type = None;
    let mut body: Option<Tree> = None;
    let mut heading: Vec<Attribute> = Vec::new();
    // (signal, ISO 6937, JP1, too long), as ConvertBodyParts keeps them.
    let mut too_complex = [false; 4];
    let mut note = String::new();
    let mut have_note = false;
    if let Some((HEADING_PART, b)) = parts.first() {
        heading = heading_attributes_of(b);
    }
    for (kind, v) in &heading {
        match *kind {
            new::AUTHORIZING_USERS => authorizing = read_rnames(v),
            new::PRIMARY_RECIPIENTS => h.to = read_rnames(v),
            new::COPY_RECIPIENTS => h.cc = read_rnames(v),
            new::REPLY_TO_USERS => h.reply_to = read_rnames(v),
            new::SUBJECT => h.subject = Reader::new(v).string().unwrap_or_default(),
            new::IN_REPLY_TO => h.in_reply_to = in_reply_to_text(v),
            new::OLD_BODY_TYPE => kept_type = Reader::new(v).long().ok(),
            // MailFormat's interpreted attributes and old ones riding as
            // type + 100 have a place; any other is too complex.
            k if k <= FORWARDED_HEADINGS || (100..200).contains(&k) => {}
            _ => too_complex[0] = true,
        }
    }
    for (i, (t, b)) in parts.iter().enumerate().skip(1) {
        let t = *t;
        if is_old_note(t) {
            if is_forwarded_part(i, &heading, 0) {
                continue;
            }
            let text = super::format::note_text(b);
            let sep = if have_note { 2 } else { 0 };
            if note.len() + sep + text.len() > NOTE_LIMIT {
                too_complex[3] = true;
                continue;
            }
            if have_note {
                note.push_str("\r\r");
            }
            have_note = true;
            note.push_str(&text);
        } else if is_old_body(t) {
            match (&body, read_file(b)) {
                (None, Ok(tree)) => {
                    h.body_type = old_body_type(t, &tree.attributes);
                    h.body_size = tree.data.len() as u32;
                    body = Some(tree);
                }
                _ => too_complex[0] = true,
            }
        } else if t == ISO6937_NOTE {
            too_complex[1] = true;
        } else if t == JP1_NOTE {
            too_complex[2] = true;
        } else {
            too_complex[0] = true;
        }
    }
    if heading.iter().any(|a| a.0 == FORWARDED_HEADINGS) {
        forwarded_messages(&heading, parts, FORWARD_DASHES, &mut note, 0);
        dashes(&mut note, FORWARD_DASHES);
    }
    if let (Some(k), Some(_)) = (kept_type, &body) {
        h.body_type = k;
    }
    h.from = if authorizing.is_empty() { vec![originator.to_string()] } else { authorizing };
    let mut prefix = String::new();
    for _ in too_complex.iter().filter(|c| **c) {
        prefix.push_str(&format!("[{}].\r\r", words::TOO_COMPLEX));
    }
    h.note = prefix + &note;
    // `NewToOldAttributes`: a message with no subject gets "Undeliverable
    // Mail" when the caller gives no extra text, which every reader of
    // old messages (`InbasketOldServerImpl`, `ConvertMailFormat` with a
    // NIL fourth argument) does.
    if h.subject.is_empty() {
        h.subject = UNDELIVERABLE.to_string();
    }
    (h, body.unwrap_or_default())
}

/// The old attributes of a heading, in the order Lafite writes them.
fn heading_attributes(h: &OldHeading) -> Vec<Attribute> {
    let mut a = vec![(attr::FROM, name_list(&h.from))];
    if !h.reply_to.is_empty() {
        a.push((attr::REPLY_TO, name_list(&h.reply_to)));
    }
    a.push((attr::TO, name_list(&h.to)));
    if !h.cc.is_empty() {
        a.push((attr::CC, name_list(&h.cc)));
    }
    a.push((attr::SUBJECT, string(&h.subject)));
    if !h.in_reply_to.is_empty() {
        a.push((attr::IN_REPLY_TO, string(&h.in_reply_to)));
    }
    if !h.note.is_empty() {
        a.push((attr::NOTE, string(&h.note)));
    }
    a.push((attr::BODY_SIZE, long(h.body_size)));
    a.push((attr::BODY_TYPE, long(h.body_type)));
    a
}

/// A MailFormat 3 message as an old client reads it: the serialized
/// file, and its attributes (for Inbasket 1's List).  The heading's
/// attributes take the place of the body file's attributes of the same
/// type (`MergeMailingAndFilingAttributes`).
pub fn to_old(parts: &[(u32, Vec<u8>)], originator: &str) -> (Vec<u8>, Vec<Attribute>) {
    let (h, mut body) = old_message(parts, originator);
    let mut attributes = heading_attributes(&h);
    let mailing: Vec<u32> = attributes.iter().map(|a| a.0).collect();
    attributes.extend(body.attributes.into_iter().filter(|(t, _)| !mailing.contains(t)));
    body.attributes = attributes.clone();
    (write_file(&body), attributes)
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
