//! Messages across the gateway: a standard message of XNS mail as a P2
//! message and back.  As Services 11.2 (`MGWMessageConversionImplE` to
//! `G`), a note goes as text other systems read, and every other body part
//! as one of Xerox's own.  What Services drops of a message that comes, a
//! part it doesn't know or when a reply is wanted, is kept here: a file, or
//! a line of the note.

use super::p2::{Body, Descriptor, Message, MessageId};
use crate::chs::Name;
use crate::mail::arriving::{add_text, file, parts};
use crate::mail::format::{note_text, Heading};
use crate::mail::internet::letters::{to_unicode, to_xerox};
use crate::mail::rname::Gateway;
use crate::mail::{self, heading};
use crate::xns::filing::attributes::T_UNSPECIFIED;

/// The most names of a list kept, and characters of a subject.
const MAX_NAMES: usize = 100;
const MAX_SUBJECT: usize = 200;
/// Starts a character of another set, which only Xerox has.
const SHIFT: char = '\u{FF}';

/// How a name here is known in X.400.
pub type Abroad<'a> = &'a dyn Fn(&Name) -> Gateway;
/// How a name in X.400 is written here.
pub type Here<'a> = &'a dyn Fn(&Gateway) -> String;

/// Text without characters of other sets, which T.61 has none of.
fn t61(s: &str) -> String {
    if s.contains(SHIFT) { to_unicode(s).chars().map(|c| if c.is_ascii() { c } else { '?' }).collect() } else { s.into() }
}

/// A note as the plainest text that holds it.
fn text(kind: u32, data: Vec<u8>) -> Body {
    let s = note_text(&data);
    let unicode = to_unicode(&s);
    if unicode.is_ascii() {
        Body::Ia5(unicode.replace('\n', "\r\n").into_bytes())
    } else if s.contains(SHIFT) {
        Body::Xerox { kind, data }
    } else {
        Body::Teletex(s.replace('\r', "\r\n").chars().map(|c| c as u32 as u8).collect())
    }
}

/// Make the message that goes out.
pub fn outgoing(m: &mail::Message, id: &str, abroad: Abroad, part: &dyn Fn(usize) -> mail::Result<Vec<u8>>) -> mail::Result<Message> {
    let mut h = Heading::default();
    let mut body = Vec::new();
    for (n, (kind, _)) in m.parts.iter().enumerate() {
        let data = part(n)?;
        match *kind {
            heading::HEADING_PART if n == 0 => h = Heading::decode(&data),
            heading::MULTINATIONAL_NOTE | heading::IA5_NOTE => body.push(text(*kind, data)),
            kind => body.push(Body::Xerox { kind, data }),
        }
    }
    let name = |s: &str| Name::parse(s, &Name::default());
    let descriptor = |s: &String| {
        let n = name(s);
        Descriptor { name: Some(abroad(&n)), free: Some(t61(&n.object)).filter(|f| !f.is_empty()) }
    };
    let all = |names: &[String]| names.iter().map(descriptor).collect();
    let from = h.originator.as_ref().unwrap_or(&m.originator);
    Ok(Message {
        id: MessageId { user: Some(abroad(&name(&m.originator))), text: id.into() },
        originator: Some(descriptor(from)),
        to: all(&h.to),
        copies: all(&h.copies),
        reply_to: all(&h.reply_to),
        subject: t61(&h.subject),
        importance: 1,
        body,
        ..Message::default()
    })
}

fn person(d: &Descriptor, here: Here) -> Option<String> {
    d.name.as_ref().map(here).or_else(|| d.free.as_deref().map(xerox))
}

fn people(all: &[Descriptor], here: Here) -> Vec<String> {
    all.iter().take(MAX_NAMES).filter_map(|d| person(d, here)).collect()
}

/// Text of T.61 as Xerox has it: the same codes, but for its line ends.
fn xerox(s: &str) -> String {
    s.replace("\r\n", "\r").replace('\n', "\r").chars().filter(|c| !matches!(c, '\0'..='\u{8}' | '\u{B}' | '\u{C}' | '\u{E}'..='\u{1F}' | '\u{80}'..='\u{9F}' ) && *c != SHIFT).collect()
}

fn characters(b: &[u8]) -> String {
    b.iter().map(|c| char::from(*c)).collect()
}

/// What a workstation's heading has no place for, a line each.
fn said(m: &Message, here: Here) -> Vec<String> {
    let date = crate::exec::format::local_date;
    let mut lines = Vec::new();
    for (what, who) in [("Authorized by", &m.authorizing), ("Blind copies", &m.blind)] {
        if !who.is_empty() {
            lines.push(format!("{what}: {}", people(who, here).join(", ")));
        }
    }
    if let Some(i) = m.in_reply_to.as_ref().filter(|i| !i.text.is_empty()) {
        lines.push(format!("In reply to: {}", xerox(&i.text)));
    }
    lines.extend(m.reply_by.map(|t| format!("Reply by: {}", date(t))));
    lines.extend(m.expires.map(|t| format!("Expires: {}", date(t))));
    match m.importance {
        0 => lines.push("Importance: low".into()),
        2 => lines.push("Importance: high".into()),
        _ => {}
    }
    let sensitivity = match m.sensitivity {
        Some(1) => Some("personal"),
        Some(2) => Some("private"),
        Some(3) => Some("company confidential"),
        _ => None,
    };
    lines.extend(sensitivity.map(|s| format!("Sensitivity: {s}")));
    lines
}

/// What a message's body comes to, with those of the messages forwarded in
/// it.
#[derive(Default)]
struct Found {
    text: String,
    files: Vec<crate::pcfa::Item>,
    parts: Vec<(u32, mail::Body)>,
}

impl Found {
    fn paragraph(&mut self, s: &str) {
        let s = s.trim_end_matches(['\r', ' ']);
        if !self.text.is_empty() && !s.is_empty() {
            self.text.push_str("\r\r");
        }
        self.text.push_str(s);
    }

    fn read(&mut self, m: &Message, here: Here) {
        for b in &m.body {
            match b {
                Body::Ia5(t) => self.paragraph(&to_xerox(&characters(t)).text),
                Body::Teletex(t) => self.paragraph(&xerox(&characters(t))),
                Body::Xerox { kind: heading::MULTINATIONAL_NOTE | heading::IA5_NOTE, data } => self.paragraph(&note_text(data)),
                Body::Xerox { kind, data } => self.parts.push((*kind, data.clone().into())),
                Body::Forwarded(f) => {
                    let from = f.originator.as_ref().and_then(|o| person(o, here)).unwrap_or_default();
                    let to = people(&f.to, here);
                    let mut lines = vec![format!("From: {from}"), format!("To: {}", to.join(", ")), format!("Subject: {}", xerox(&f.subject))];
                    lines.extend(said(f, here));
                    self.paragraph(&lines.join("\r"));
                    self.read(f, here);
                }
                Body::Other(kind, data) => {
                    let name = format!("X.400 body part {} (type {kind})", self.files.len() + 1);
                    self.files.push(file(name.into_bytes(), T_UNSPECIFIED, data.clone()));
                }
            }
        }
    }
}

/// Make the body parts of a message that came for `me`.
pub fn incoming(m: &Message, sender: &str, me: &str, here: Here) -> Vec<(u32, mail::Body)> {
    let originator = m.originator.as_ref().and_then(|o| person(o, here)).unwrap_or_else(|| sender.into());
    let to = people(&m.to, here);
    let h = Heading {
        to: if to.is_empty() { vec![me.into()] } else { to },
        copies: people(&m.copies, here),
        reply_to: people(&m.reply_to, here).into_iter().filter(|r| *r != originator).collect(),
        subject: xerox(&m.subject).replace('\r', " ").chars().take(MAX_SUBJECT).collect(),
        originator: Some(originator),
    };
    let mut found = Found::default();
    found.read(m, here);
    let mut words = said(m, here).join("\r");
    if !words.is_empty() {
        words.push_str("\r\r");
    }
    let Found { text, mut files, parts: more } = found;
    if !text.is_empty() {
        add_text(&mut words, &text, &mut files);
    }
    let mut all = parts(&h, &words, files, me);
    all.extend(more);
    all.truncate(mail::MAX_PARTS);
    all
}

/// Contents that no sense can be made of: the file they are.
pub fn unreadable(content: Vec<u8>, sender: &str, me: &str) -> Vec<(u32, mail::Body)> {
    let h = Heading { originator: Some(sender.into()), to: vec![me.into()], subject: "Message that could not be read".into(), ..Heading::default() };
    parts(&h, "Drongo could not read this X.400 message.  It is attached as it came.", vec![file(b"Original message".to_vec(), T_UNSPECIFIED, content)], me)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_workstations_heading_has_no_place_for_is_said_in_the_note() {
        let free = |s: &str| Descriptor { free: Some(s.into()), ..Descriptor::default() };
        let in_reply_to = Some(MessageId { text: "17".into(), ..MessageId::default() });
        let m = Message { authorizing: vec![free("Ann"), free("Jim")], blind: vec![free("Kay")], in_reply_to, importance: 2, sensitivity: Some(2), body: vec![Body::Ia5(b"Hello".to_vec())], ..Message::default() };
        let mut parts = incoming(&m, "Ann", "Kay", &|g| format!("{g}"));
        let note = note_text(&parts.remove(1).1.read().unwrap());
        assert_eq!(note, "Authorized by: Ann, Jim\rBlind copies: Kay\rIn reply to: 17\rImportance: high\rSensitivity: private\r\rHello");
    }
}
