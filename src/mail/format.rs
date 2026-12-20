//! MailFormat 3 (PARC MailFormat3.cr): a standard message (contents type
//! 4) is a heading body part (a sequence of at most 150 attributes, each
//! a type and a sequence of words) followed by the other body parts; a
//! note is a multinational or IA5 note, each a STRING.

use super::heading::*;
use crate::xns::courier::{Reader, Writer};

/// The most attributes a heading holds.
pub const MAX_ATTRIBUTES: usize = 150;
/// The most names one attribute lists.
const MAX_NAMES: usize = 500;

/// What a heading says, as far as a terminal shows it; names are
/// "object:domain:organization".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Heading {
    pub originator: Option<String>,
    pub to: Vec<String>,
    pub copies: Vec<String>,
    pub reply_to: Vec<String>,
    pub subject: String,
    /// Whom an answer went back to: the answered message's ID's text.
    pub in_reply_to: Option<String>,
}

/// An RName: CHOICE xns(0) of a Clearinghouse Name, whose record is
/// organization, domain, object.
fn rname(w: &mut Writer, n: &str) {
    let mut parts = n.splitn(3, ':');
    let (o, d, g) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    w.word(0).string(g).string(d).string(o);
}

fn read_rname(r: &mut Reader) -> Option<String> {
    // RName = CHOICE { xns(0) => Name }; other choices (X.400) are not
    // names a terminal can use.
    (r.word().ok()? == 0).then_some(())?;
    let (g, d, o) = (r.string().ok()?, r.string().ok()?, r.string().ok()?);
    Some(format!("{o}:{d}:{g}"))
}

fn read_names(v: &[u8]) -> Vec<String> {
    let mut r = Reader::new(v);
    let n = r.word().map_or(0, usize::from).min(MAX_NAMES);
    (0..n).map_while(|_| read_rname(&mut r)).collect()
}

impl Heading {
    pub fn encode(&self) -> Vec<u8> {
        let mut attrs: Vec<(u32, Vec<u8>)> = Vec::new();
        let mut v = Writer::default();
        if let Some(o) = &self.originator {
            rname(&mut v, o);
            attrs.push((ORIGINATOR, v.done()));
        }
        for (kind, names) in [(PRIMARY_RECIPIENTS, &self.to), (COPY_RECIPIENTS, &self.copies), (REPLY_TO_USERS, &self.reply_to)] {
            if names.is_empty() && kind != PRIMARY_RECIPIENTS {
                continue;
            }
            v.word(names.len() as u16);
            for n in names {
                rname(&mut v, n);
            }
            attrs.push((kind, v.done()));
        }
        v.string(&self.subject);
        attrs.push((SUBJECT, v.done()));
        let mut h = Writer::default();
        h.word(attrs.len() as u16);
        for (kind, value) in attrs {
            h.long(kind).word((value.len() / 2) as u16).bytes(&value);
        }
        h.done()
    }

    /// Read a heading body part; what can't be read is left out.
    pub fn decode(b: &[u8]) -> Heading {
        let mut h = Heading::default();
        let mut r = Reader::new(b);
        let n = r.word().map_or(0, usize::from).min(MAX_ATTRIBUTES);
        for _ in 0..n {
            let Ok(kind) = r.long() else { break };
            let Ok(len) = r.word() else { break };
            let rest = r.rest();
            let take = (usize::from(len) * 2).min(rest.len());
            let value = &rest[..take];
            r = Reader::new(&rest[take..]);
            match kind {
                ORIGINATOR => h.originator = read_rname(&mut Reader::new(value)),
                PRIMARY_RECIPIENTS => h.to = read_names(value),
                COPY_RECIPIENTS => h.copies = read_names(value),
                REPLY_TO_USERS => h.reply_to = read_names(value),
                SUBJECT => h.subject = Reader::new(value).string().unwrap_or_default(),
                _ => {}
            }
        }
        h
    }
}

/// A note body part's text (a STRING).
pub fn note_text(b: &[u8]) -> String {
    Reader::new(b).string().unwrap_or_default()
}

/// A note as a body part.
pub fn note(text: &str) -> Vec<u8> {
    let t: String = text.chars().take(u16::MAX as usize).collect();
    Writer::default().string(&t).done()
}
