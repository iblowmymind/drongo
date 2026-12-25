//! MailFormat 3 (PARC MailFormat3.cr): a standard message (contents type
//! 4) is a heading body part (a sequence of at most 150 attributes, each
//! a type and a sequence of words) followed by the other body parts; a
//! note is a multinational or IA5 note, each a STRING.

use super::heading::*;
use super::rname::RName;
use crate::xns::courier::{Reader, Writer};

/// The most attributes a heading holds.
pub const MAX_ATTRIBUTES: usize = 150;

/// What a heading says, as far as a terminal shows it; names are
/// "object:domain:organization".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Heading {
    pub originator: Option<String>,
    pub to: Vec<String>,
    pub copies: Vec<String>,
    pub reply_to: Vec<String>,
    pub subject: String,
}

/// An RName: CHOICE xns(0) of a Clearinghouse Name, whose record is
/// organization, domain, object.
fn rname(w: &mut Writer, n: &str) {
    let mut parts = n.splitn(3, ':');
    let (o, d, g) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    w.word(0).string(g).string(d).string(o);
}

fn read_names(v: &[u8]) -> Vec<String> {
    RName::read_list(v).iter().map(RName::to_string).collect()
}

impl Heading {
    /// The attributes in the order SDS 14's `SerializePrimaryAttributes`
    /// writes them; one with nothing in it is left out.
    pub fn encode(&self) -> Vec<u8> {
        let mut attrs: Vec<(u32, Vec<u8>)> = Vec::new();
        let mut v = Writer::default();
        for (kind, names) in [(REPLY_TO_USERS, &self.reply_to), (COPY_RECIPIENTS, &self.copies), (PRIMARY_RECIPIENTS, &self.to)] {
            if names.is_empty() {
                continue;
            }
            v.word(names.len() as u16);
            for n in names {
                rname(&mut v, n);
            }
            attrs.push((kind, v.done()));
        }
        if let Some(o) = &self.originator {
            rname(&mut v, o);
            attrs.push((ORIGINATOR, v.done()));
        }
        if !self.subject.is_empty() {
            v.string(&self.subject);
            attrs.push((SUBJECT, v.done()));
        }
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
                ORIGINATOR => h.originator = RName::read(&mut Reader::new(value)).ok().map(|n| n.to_string()),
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

/// A note body part's text: the part is the text and nothing else, as XWS
/// 3.2 and GlobalView post it and show it.  One that begins with its own
/// length, as a STRING does, is read without it.
pub fn note_text(b: &[u8]) -> String {
    let counted = b.first_chunk().map(|n| usize::from(u16::from_be_bytes(*n))).filter(|n| *n > 0 && b.len() == 2 + n.next_multiple_of(2));
    let text = counted.and_then(|n| b.get(2..2 + n)).unwrap_or(b);
    text.iter().map(|c| char::from(*c)).collect()
}

/// A note as a body part.
pub fn note(text: &str) -> Vec<u8> {
    text.chars().map(|c| u8::try_from(c).unwrap_or(b'?')).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_leaves_out_what_is_empty_and_lists_replies_first_as_sds_does() {
        let h = Heading { originator: Some("Ann:D:O".into()), to: vec!["Tom:D:O".into()], reply_to: vec!["Bea:D:O".into()], ..Heading::default() };
        let b = h.encode();
        let mut r = Reader::new(&b);
        let kinds: Vec<u32> = (0..r.word().unwrap())
            .map(|_| {
                let kind = r.long().unwrap();
                for _ in 0..r.word().unwrap() {
                    r.word().unwrap();
                }
                kind
            })
            .collect();
        assert_eq!(kinds, [REPLY_TO_USERS, PRIMARY_RECIPIENTS, ORIGINATOR]);
        assert_eq!(Heading::decode(&b), h);
    }

    #[test]
    fn a_heading_shows_every_name_of_a_long_list_and_none_of_a_broken_one() {
        let heading = |names: &[u8]| {
            let mut w = Writer::default();
            w.word(1).long(COPY_RECIPIENTS).word((names.len() / 2) as u16).bytes(names);
            Heading::decode(&w.done()).copies
        };
        let mut names = Writer::default();
        names.word(600);
        for _ in 0..600 {
            rname(&mut names, "Tom:D:O");
        }
        let names = names.done();
        assert_eq!(heading(&names).len(), 600);
        assert!(heading(&names[..names.len() - 4]).is_empty());
    }

    #[test]
    fn a_heading_shows_the_names_that_came_through_a_gateway() {
        let mut names = Writer::default();
        names.word(2);
        crate::mail::rname::tests::write_gateway(&mut names);
        rname(&mut names, "Tom:D:O");
        let names = names.done();
        let mut w = Writer::default();
        w.word(1).long(PRIMARY_RECIPIENTS).word((names.len() / 2) as u16).bytes(&names);
        let to = Heading::decode(&w.done()).to;
        assert_eq!(to, ["US:ATT::Acme:R':D:Lee;Ann;;;TTY;7", "Tom:D:O"]);
    }

    #[test]
    fn a_note_is_its_text_alone_and_one_with_a_length_before_it_is_read_too() {
        assert_eq!(note("It\u{B9}s a test."), b"It\xB9s a test.");
        assert_eq!(note_text(b"From XWS"), "From XWS");
        assert_eq!(note_text(b"\0\x03One\0"), "One");
        assert_eq!(note_text(b"\0\x04Four"), "Four");
        assert_eq!(note_text(b""), "");
    }
}
