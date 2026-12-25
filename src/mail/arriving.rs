//! What a message from another kind of network becomes, for a workstation
//! to read: a heading, a note with its text, and its files in a folder.

use super::format::{note, Heading};
use super::{heading, Body};
use crate::its::files::T_VP_DOCUMENT;
use crate::pcfa::{self, Item};
use crate::xns::filing::attributes::{T_DIRECTORY, T_TEXT, T_UNSPECIFIED};
use crate::xns::filing::serial;

/// The longest text that goes in the note, in characters: SDS gives an old
/// client no more (`ConvertBodyParts`).  A longer one is a text file.
const MAX_NOTE: usize = 8000;

/// Body part types for a folder, a document and another file.  GlobalView
/// opens a document only when it is told of as one.
const FOLDER: u32 = 1;
const DOCUMENT: u32 = 3;
const OTHER_FILE: u32 = 4;

/// The bytes of Xerox text, which is kept a byte to a character.
pub fn bytes(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u32 as u8).collect()
}

/// Add a message's text to the words its note begins with, or as a file
/// when it is too long.
pub fn add_text(words: &mut String, text: &str, files: &mut Vec<Item>) {
    let length = crate::xns::xchar::codes(text).count();
    if length + words.len() > MAX_NOTE || text.len() > usize::from(u16::MAX) / 2 {
        files.insert(0, file(b"Message text".to_vec(), T_TEXT, bytes(text)));
        words.push_str("The text of this message is in the attached file.");
    } else {
        words.push_str(text);
    }
}

/// The body parts of a message for `me`.
pub fn parts(h: &Heading, words: &str, files: Vec<Item>, me: &str) -> Vec<(u32, Body)> {
    let mut parts = vec![(heading::HEADING_PART, h.encode().into())];
    if !words.is_empty() {
        parts.push((heading::MULTINATIONAL_NOTE, note(words).into()));
    }
    parts.extend(attach(files, me));
    parts
}

/// A file with a name the File Service takes.
pub fn file(name: Vec<u8>, file_type: u32, data: Vec<u8>) -> Item {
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
