//! An internet message as a workstation reads it: a heading, a note with
//! its text, and what was attached in a folder.
//!
//! Nothing is dropped in silence: a message this can't make sense of comes
//! as the file it is, and `Made::whole` says whether everything it says can
//! be read, which is what lets it be marked read at the provider.

use super::letters::{to_xerox, Written};
use crate::mail::format::{note, Heading};
use crate::its::files::T_VP_DOCUMENT;
use crate::mail::{heading, Body};
use crate::pcfa::{self, Item};
use crate::xns::filing::attributes::{T_DIRECTORY, T_TEXT, T_UNSPECIFIED};
use crate::xns::filing::serial;
use mail_parser::{AddressList, MessageParser, MessagePart, MessageRef, PartKind};

/// The longest text that goes in the note, in characters: SDS gives an old
/// client no more (`ConvertBodyParts`).  A longer one is a text file.
const MAX_NOTE: usize = 8000;
/// The most files one message brings, and names of a list kept.
const MAX_FILES: usize = 200;
const MAX_NAMES: usize = 100;
const MAX_SUBJECT: usize = 200;

/// Body part types for a folder, a document and another file.  GlobalView
/// opens a document only when it is told of as one.
const FOLDER: u32 = 1;
const DOCUMENT: u32 = 3;
const OTHER_FILE: u32 = 4;

/// The MIME type SDS 12's `gvxsend` gives a GlobalView file.
pub const NS_FORMAT: &str = "x-nsformat";

/// A message made for a mailbox.
#[derive(Debug)]
pub struct Made {
    /// The address it is from, as it answers to.
    pub from: String,
    pub subject: String,
    pub message_id: Option<String>,
    /// The message IDs of the conversation it is in.
    pub references: Vec<String>,
    pub parts: Vec<(u32, Body)>,
    pub whole: bool,
}

/// How an internet address is written as a Xerox name.
pub trait Names {
    fn name(&mut self, address: &str) -> String;
}

fn addresses(list: Option<AddressList>, names: &mut dyn Names) -> Vec<String> {
    list.into_iter().flat_map(|l| l.mailboxes()).filter_map(|m| m.address().filter(|a| super::is_address(a)).map(str::to_string)).take(MAX_NAMES).map(|a| names.name(&a)).collect()
}

fn heading_part(h: &Heading) -> (u32, Body) {
    (heading::HEADING_PART, h.encode().into())
}

fn one_line(s: &str) -> Written {
    to_xerox(&s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_SUBJECT).collect::<String>())
}

/// Make a message that came.  `me` is the name of whom it is for.
pub fn make(raw: &[u8], me: &str, names: &mut dyn Names) -> Made {
    let parsed = MessageParser::new().max_parts(1000).max_depth(20).parse(raw);
    let Some(m) = parsed.as_ref().filter(|m| m.from().is_some() || m.subject().is_some() || m.date().is_some()) else {
        return unreadable(raw, me);
    };
    let from = addresses(m.from(), names);
    let sender = m.from().and_then(|l| l.mailboxes().find_map(|m| m.address().filter(|a| super::is_address(a)))).unwrap_or_default().to_string();
    let mut whole = !from.is_empty();
    let subject = one_line(m.subject().unwrap_or_default());
    whole &= subject.readable();
    let to = addresses(m.to(), names);
    let h = Heading {
        originator: from.first().cloned(),
        to: if to.is_empty() { vec![me.to_string()] } else { to },
        copies: addresses(m.cc(), names),
        reply_to: addresses(m.reply_to(), names).into_iter().filter(|r| Some(r) != from.first()).collect(),
        subject: subject.text.clone(),
    };
    let (text, mut files, text_whole) = contents(m.root());
    whole &= text_whole;
    let w = to_xerox(text.trim_end());
    whole &= w.readable();
    let name = m.from().and_then(|l| l.first()).and_then(|f| f.name()).map(one_line).map(|n| n.text).unwrap_or_default();
    let mut words = String::new();
    // The heading has room for the address only.
    if !name.is_empty() && name != sender {
        words = format!("From: {name}\r\r");
    }
    let length = crate::xns::xchar::codes(&w.text).count();
    if length + words.len() > MAX_NOTE || w.text.len() > usize::from(u16::MAX) / 2 {
        files.insert(0, file(b"Message text".to_vec(), T_TEXT, bytes(&w.text)));
        words.push_str("The text of this message is in the attached file.");
    } else {
        words.push_str(&w.text);
    }
    // A text that lost its letters comes as it was sent, too.
    if !whole {
        files.push(original(raw));
    }
    let mut parts = vec![heading_part(&h)];
    if !words.is_empty() {
        parts.push((heading::MULTINATIONAL_NOTE, note(&words).into()));
    }
    parts.extend(attach(files, me));
    let ids = |l: Option<mail_parser::TextList>| l.into_iter().flat_map(|l| l.iter().map(str::to_string).collect::<Vec<_>>()).collect::<Vec<_>>();
    let mut references = ids(m.references());
    if references.is_empty() {
        references = ids(m.in_reply_to());
    }
    Made { from: sender, subject: subject.text, message_id: m.message_id().map(str::to_string), references, parts, whole }
}

/// A message that no sense can be made of: the file it is.
fn unreadable(raw: &[u8], me: &str) -> Made {
    const SUBJECT: &str = "Message that could not be read";
    let h = Heading { originator: Some(me.to_string()), to: vec![me.to_string()], subject: SUBJECT.into(), ..Heading::default() };
    let mut parts = vec![heading_part(&h), (heading::MULTINATIONAL_NOTE, note("Drongo could not read this internet message.  It is attached as it came.").into())];
    parts.extend(attach(vec![original(raw)], me));
    Made { from: String::new(), subject: SUBJECT.into(), message_id: None, references: Vec::new(), parts, whole: false }
}

/// Why a message is not here but only told of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It has this many bytes.
    Size(u64),
    /// The provider would not give it.
    Trouble,
}

/// Tell of a message that is not brought in, as far as its header is known.
pub fn not_fetched(header: &[u8], why: Why, me: &str, address: &str, names: &mut dyn Names) -> Made {
    let why = match why {
        Why::Size(n) => format!("is too large for Drongo ({} megabytes)", n.div_ceil(1 << 20)),
        Why::Trouble => "could not be fetched".to_string(),
    };
    let mut raw = header.strip_suffix(b"\r\n\r\n").unwrap_or(header).to_vec();
    if raw.is_empty() {
        raw.extend(b"Subject: Message not fetched");
    }
    raw.extend(format!("\r\n\r\nThis message {why}.  It is still at {address}.").bytes());
    let mut made = make(&raw, me, names);
    // The header made here is no original.
    made.parts.truncate(2);
    Made { whole: false, ..made }
}

/// The message's own text, and its files.
fn contents(m: MessageRef) -> (String, Vec<Item>, bool) {
    let mut text = String::new();
    let mut whole = true;
    for p in m.text_body() {
        match p.kind() {
            PartKind::Text | PartKind::Html => {
                let Some((t, problems)) = p.text_checked() else {
                    whole = false;
                    continue;
                };
                whole &= problems.is_empty();
                if !text.is_empty() {
                    text.push_str("\n\n");
                }
                text.push_str(&if matches!(p.kind(), PartKind::Html) { mail_parser::html_to_text(&t).into() } else { t });
            }
            PartKind::Binary | PartKind::InlineBinary | PartKind::Multipart | PartKind::Message(_) => {}
        }
    }
    let mut files = Vec::new();
    for p in m.attachments() {
        if files.len() >= MAX_FILES {
            whole = false;
            break;
        }
        files.push(attached(&p, files.len() + 1, &mut whole));
    }
    (text, files, whole)
}

/// One attachment as a file.
fn attached(p: &MessagePart, n: usize, whole: &mut bool) -> Item {
    let (data, problems) = p.decoded_checked();
    *whole &= problems.is_empty();
    let kind = p.content_type();
    let subtype = kind.and_then(|k| k.subtype()).unwrap_or_default().to_ascii_lowercase();
    if subtype == NS_FORMAT || data.starts_with(&pcfa::SEAL.to_be_bytes()) {
        if let Ok(it) = pcfa::parse(&data) {
            return it;
        }
    }
    let name = match (p.attachment_name(), p.kind()) {
        (Some(n), _) if !n.trim().is_empty() => one_line(n).text,
        (_, PartKind::Message(m)) => format!("{}.eml", m.subject().map(one_line).map_or_else(|| format!("Message {n}"), |s| s.text)),
        (_, PartKind::Text | PartKind::Html | PartKind::Binary | PartKind::InlineBinary | PartKind::Multipart) => format!("Attachment {n}"),
    };
    let plain = subtype == "plain" && matches!(p.kind(), PartKind::Text);
    if let Some(t) = p.text().filter(|_| plain).map(|t| to_xerox(&t)).filter(Written::readable) {
        return file(bytes(&name), T_TEXT, bytes(&t.text));
    }
    let data = if matches!(p.kind(), PartKind::Message(_)) { p.raw_body().to_vec() } else { data.into_owned() };
    file(bytes(&name), T_UNSPECIFIED, data)
}

fn original(raw: &[u8]) -> Item {
    file(b"Original message.eml".to_vec(), T_UNSPECIFIED, raw.to_vec())
}

/// The bytes of Xerox text, which is kept a byte to a character.
fn bytes(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u32 as u8).collect()
}

/// A file with a name the File Service takes.
fn file(name: Vec<u8>, file_type: u32, data: Vec<u8>) -> Item {
    let mut name: Vec<u8> = name.into_iter().map(|b| if matches!(b, b'/' | b'!' | b'*' | b'#') { b'-' } else { b }).filter(|b| *b >= b' ').collect();
    let ending = name.iter().rposition(|b| *b == b'.').filter(|at| name.len() - at <= 8).map(|at| name[at..].to_vec()).unwrap_or_default();
    if name.len() > pcfa::MAX_NAME {
        name.truncate(pcfa::MAX_NAME - ending.len());
        name.extend(ending);
    }
    let now = crate::xns::filing::tree::now(0);
    Item { name, file_type, created: now, modified: now, data, ..Item::default() }
}

/// The files as a body part, in a folder: GlobalView opens a message with
/// one plain file as that file, and its note is not seen.  A GlobalView
/// object comes as itself.
fn attach(mut files: Vec<Item>, me: &str) -> Option<(u32, Body)> {
    let user = crate::chs::Name::parse(me, &crate::chs::Name::default());
    let user = [user.object, user.domain, user.organization];
    let created = files.first()?.created;
    let alone = files.len() == 1 && !matches!(files[0].file_type, T_TEXT | T_UNSPECIFIED);
    let it = if alone {
        files.remove(0)
    } else {
        Item { name: b"Attachments".to_vec(), file_type: T_DIRECTORY, is_dir: true, created, modified: created, children: files, ..Item::default() }
    };
    let kind = match it.file_type {
        T_DIRECTORY => FOLDER,
        T_VP_DOCUMENT => DOCUMENT,
        _ => OTHER_FILE,
    };
    Some((kind, serial::write(&it, &user).into()))
}

#[cfg(test)]
mod tests;
