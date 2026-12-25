//! A message of a workstation as an internet message: its note is the text,
//! and each file with it an attachment.

use crate::xns::unicode::to_unicode;
use super::{Account, Answers};
use crate::mail::format::{self, Heading};
use crate::mail::{heading, Message};
use crate::pcfa::{self, Item};
use crate::xns::filing::attributes::T_TEXT;
use crate::xns::filing::serial;
use mail_builder::headers::address::Address;
use mail_builder::headers::message_id::MessageId;
use mail_builder::mime::{BodyPart, MimePart};
use mail_builder::MessageBuilder;

/// Files whose bytes a PC reads as they are: unspecified, and what
/// GlobalView calls a binary file; an Interpress master.
const PLAIN: [u32; 2] = [0, 4101];
const INTERPRESS: u32 = 4361;

/// What the text of a message that carries GlobalView files ends with, as
/// `gvxsend` writes it at the beginning.
const HOW_TO_READ: &str = "Files whose names end in .VP are GlobalView documents.  Import them with GlobalView's PC File Access.";

/// A user as their mail shows them.
pub struct Sender<'a> {
    pub account: &'a Account,
    /// The object of their name.
    pub name: &'a str,
}

/// The message ID a message goes out with: the same each time it is tried.
pub fn message_id(m: &Message, address: &str) -> String {
    let domain = address.rsplit_once('@').map_or("localhost", |(_, d)| d);
    format!("drongo.{:x}.{:x}@{domain}", m.id, m.posted)
}

/// Write a message out.  `address` gives the internet address of a name in
/// the heading, if it has one: the others can't be answered from outside
/// and are named in the text.
pub fn write(m: &Message, from: &Sender, answers: Option<&Answers>, address: &dyn Fn(&str) -> Option<String>, part: &dyn Fn(usize) -> crate::mail::Result<Vec<u8>>) -> crate::mail::Result<Vec<u8>> {
    let mut h = Heading::default();
    let mut text = String::new();
    let mut files: Vec<MimePart> = Vec::new();
    let mut globalview = false;
    for (n, (kind, _)) in m.parts.iter().enumerate() {
        let b = part(n)?;
        match *kind {
            heading::HEADING_PART if n == 0 => h = Heading::decode(&b),
            heading::MULTINATIONAL_NOTE | heading::IA5_NOTE => text.push_str(&to_unicode(&format::note_text(&b))),
            _ => files.push(match serial::read(&b) {
                Some(it) => attachment(&it, m, &mut globalview),
                None => MimePart::new("application/octet-stream", b).attachment(format!("Part {n}")),
            }),
        }
    }
    let mut unknown = Vec::new();
    let mut listed = |names: &[String]| -> Vec<Address<'static>> {
        let mut out = Vec::new();
        for n in names {
            match address(n) {
                Some(a) => out.push(Address::new_address(None::<String>, a)),
                None => unknown.push(to_unicode(n)),
            }
        }
        out
    };
    let (to, copies, reply_to) = (listed(&h.to), listed(&h.copies), listed(&h.reply_to));
    if !unknown.is_empty() {
        text.push_str(&format!("\n\nAlso sent to: {}", unknown.join(", ")));
    }
    if globalview {
        text.push_str(&format!("\n\n{HOW_TO_READ}"));
    }
    if !text.ends_with('\n') {
        text.push('\n');
    }
    let mut out = MessageBuilder::new()
        .from(Address::new_address(Some(to_unicode(from.name)), from.account.address.clone()))
        .date(m.posted)
        .message_id(message_id(m, &from.account.address))
        .subject(to_unicode(&h.subject).replace(['\n', '\t'], " "));
    out = if to.is_empty() { out.to(Address::new_group(Some("undisclosed-recipients"), Vec::new())) } else { out.to(Address::new_list(to)) };
    if !copies.is_empty() {
        out = out.cc(Address::new_list(copies));
    }
    if !reply_to.is_empty() {
        out = out.reply_to(Address::new_list(reply_to));
    }
    if let Some(a) = answers {
        out = out.in_reply_to(a.message_id.clone()).references(MessageId::new_list(a.chain.iter().filter(|c| **c != a.message_id).chain([&a.message_id]).cloned()));
    }
    let text = MimePart::new("text/plain", BodyPart::Text(text.into()));
    if globalview {
        // What `gvxdecode` looks for.
        out = out.header("X-Gvdoc", mail_builder::headers::raw::Raw::new("NSInterop"));
    }
    let body = if files.is_empty() { text } else { MimePart::new("multipart/mixed", [vec![text], files].concat()) };
    Ok(out.body(body).write_to_vec()?)
}

fn attachment(it: &Item, m: &Message, globalview: &mut bool) -> MimePart<'static> {
    let name = to_unicode(&it.name.iter().map(|b| char::from(*b)).collect::<String>()).replace(['/', '\n', '\t'], "-");
    let with = |ending: &str| if name.to_ascii_lowercase().ends_with(ending) { name.clone() } else { format!("{name}{ending}") };
    match it.file_type {
        _ if it.is_dir => {}
        T_TEXT => {
            let text = to_unicode(&it.data.iter().map(|b| char::from(*b)).collect::<String>());
            return MimePart::new("text/plain", BodyPart::Text(text.into())).attachment(with(".txt"));
        }
        INTERPRESS => return MimePart::new("application/octet-stream", it.data.clone()).attachment(with(".ip")),
        t if PLAIN.contains(&t) => return MimePart::new("application/octet-stream", it.data.clone()).attachment(name),
        _ => {}
    }
    *globalview = true;
    MimePart::new("application/x-nsformat", pcfa::write(it, m.xerox_time(m.posted))).attachment(pcfa::file_name(&name))
}

#[cfg(test)]
mod tests;
