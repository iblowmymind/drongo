//! Floppies written by Xerox workstations: the 8010's 8", the 6085's
//! 5.25" and the XGV-PC's 3.5", read from an image file ([`image`]).
//!
//! The layout is Pilot's (`FloppyFormat.mesa`), in big-endian words, a
//! LONG with its low word first.  Pages of 512 bytes are numbered from 1
//! at cylinder 0, head 0, sector 1.  Sector nine of cylinder 0 holds the
//! floppy's geometry, its label and where its file list is; no file is on
//! that cylinder.  The file list gives each file's ID, type, first page
//! and size.
//!
//! A file with a name starts with a leader page (`AccessFloppy.mesa`):
//! its name, dates and type, and which pages of the whole file are here,
//! since a file too large for one floppy goes on over several.  What a
//! program adds there (its client data) says what the pages hold: a file
//! as it is, or, from ViewPoint on, a serialized NS file with every
//! attribute and everything inside it.  Files without a leader page are
//! the ones the workstation starts from; sector nine says which is which.
//!
//! Star's Copy to Floppy writes one object to a floppy, and no leader page:
//! a serialized file ([`star`]), which sector nine's root file leads to.
//!
//! [`parts`] puts a file's parts from several floppies together.

mod image;
pub mod incomplete;
pub mod parts;
#[cfg(test)]
pub(crate) mod tests;

use crate::xns::filing::attributes as fa;
use crate::xns::filing::serial;
use image::Place;
use parts::Parts;
use std::collections::{BTreeMap, HashMap};

/// The bytes of a page.
pub const PAGE: usize = 512;
/// The longest name (`AccessFloppy.maxNameLength`).
pub const MAX_NAME: usize = 100;

const SECTOR_NINE_SEAL: u16 = 0xc30c;
const FILE_LIST_SEAL: u16 = 0xb2cb;
const LEADER_SEAL: u16 = 0xaaaa;
/// The version of all three.
const VERSION: u16 = 1;
/// The file types (`CommonSoftwareFileTypes`) of a file with a leader page
/// and of the file list.
const LEADER_FILE: u16 = 0x0804;
const FILE_LIST: u16 = 0x0806;
/// The cylinder the initial microcode starts on.
const INITIAL_MICROCODE_CYLINDER: u32 = 5;
/// The version of the file Star's root file is: another one Star refuses.
const STAR_VERSION: u16 = 2;
/// Bytes before the first entry of the file list, and of an entry.
const LIST_HEADER: usize = 8;
const LIST_ENTRY: usize = 10;
/// Where the client data starts in a leader page: after its length and
/// its greatest length.
const CLIENT_DATA: usize = 138;

fn be16(b: &[u8], o: usize) -> u16 {
    u16::from_be_bytes([b[o], b[o + 1]])
}

/// A Mesa LONG: the low word first.
fn long(b: &[u8], o: usize) -> u32 {
    u32::from(be16(b, o + 2)) << 16 | u32::from(be16(b, o))
}

/// Why a floppy image cannot be opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unreadable {
    /// It is no floppy image, or one of another system's floppy.
    NotXerox,
    /// It is a Xerox floppy, but its file list cannot be read.
    Damaged,
}

/// A Xerox floppy's contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Floppy {
    pub label: String,
    pub files: Vec<File>,
}

/// A file on a floppy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum File {
    /// One with a name: all of it, or the part that is on this floppy.
    Named(Parts),
    /// One the workstation starts from, which has no name.
    Boot { role: BootRole, data: Vec<u8> },
}

/// What a file without a leader page is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootRole {
    InitialMicrocode,
    PilotMicrocode,
    DiagnosticMicrocode,
    Germ,
    BootFile,
    /// Nothing points to it; its number on the floppy.
    Other(u32),
}

/// The pages of a floppy whose geometry is known.
struct Pages {
    sectors: HashMap<Place, Vec<u8>>,
    heads: u32,
    per_track: u32,
}

impl Pages {
    fn page(&self, n: u32) -> Option<&[u8]> {
        let track = n.checked_sub(1)? / self.per_track;
        let place = (u8::try_from(track / self.heads).ok()?, u8::try_from(track % self.heads).ok()?, u8::try_from((n - 1) % self.per_track + 1).ok()?);
        self.sectors.get(&place).map(Vec::as_slice).filter(|s| s.len() == PAGE)
    }
}

/// A file as the file list gives it.
#[derive(Clone, Copy)]
struct Entry {
    id: u32,
    kind: u16,
    first: u32,
    size: u32,
}

/// Open the image `d` of a floppy.
pub fn open(d: &[u8]) -> Result<Floppy, Unreadable> {
    let sectors = image::sectors(d)?;
    let nine = sectors.get(&(0, 0, 9)).filter(|s| s.len() >= 128 && be16(s, 0) == SECTOR_NINE_SEAL && be16(s, 2) == VERSION).ok_or(Unreadable::NotXerox)?.clone();
    let word = |i: usize| u32::from(be16(&nine, 2 * i));
    let pages = Pages { sectors, heads: word(3), per_track: word(4) };
    if pages.heads == 0 || pages.per_track == 0 {
        return Err(Unreadable::Damaged);
    }
    let label = nine.get(44..44 + usize::from(be16(&nine, 42)).min(40)).unwrap_or_default();
    let list: Vec<u8> = (word(5)..word(5) + word(8).min(64)).map(|p| pages.page(p)).collect::<Option<Vec<_>>>().ok_or(Unreadable::Damaged)?.concat();
    if list.len() < PAGE || be16(&list, 0) != FILE_LIST_SEAL || be16(&list, 2) != VERSION {
        return Err(Unreadable::Damaged);
    }
    let entries = list[LIST_HEADER..].as_chunks::<LIST_ENTRY>().0.iter().take(usize::from(be16(&list, 4)));
    let entries: Vec<Entry> = entries.map(|e| Entry { id: long(e, 0), kind: be16(e, 4), first: be16(e, 6).into(), size: be16(e, 8).into() }).collect();
    let label = String::from_utf8_lossy(label).trim_end().to_string();
    if let Some(object) = star(&pages, &entries, long(&nine, 18)) {
        return Ok(Floppy { label, files: vec![File::Named(object)] });
    }
    let starts = [
        (pages.heads * pages.per_track * INITIAL_MICROCODE_CYLINDER + 1, BootRole::InitialMicrocode),
        (word(12), BootRole::PilotMicrocode),
        (word(13), BootRole::DiagnosticMicrocode),
        (word(14), BootRole::Germ),
        (word(15), BootRole::BootFile),
    ];
    let files = entries.iter().filter_map(|&Entry { id, kind, first, size }| match kind {
        FILE_LIST => None,
        LEADER_FILE => named(&pages, first, size).map(File::Named),
        _ => {
            // The microcode may start past the file's first page.
            let role = starts.iter().find(|(at, _)| (first..first + size).contains(at)).map_or(BootRole::Other(id), |s| s.1);
            let data = (first..first + size).map(|p| pages.page(p)).collect::<Option<Vec<_>>>()?.concat();
            Some(File::Boot { role, data })
        }
    });
    Ok(Floppy { label, files: files.collect() })
}

/// The object Star's Copy to Floppy wrote, whose root file's ID is `root`.
/// That file is a page: its version, the ID of the file with the object and
/// how many bytes of it count; what follows is left over from other uses.
/// The object is a serialized file, all of it on this floppy (Star refuses
/// one that is larger).  It doesn't say when it was last changed.
fn star(pages: &Pages, entries: &[Entry], root: u32) -> Option<Parts> {
    let entry = |id: u32| entries.iter().find(|e| id != 0 && e.id == id);
    let head = pages.page(entry(root)?.first).filter(|h| be16(h, 0) == STAR_VERSION)?;
    let (object, bytes) = (entry(long(head, 2))?, long(head, 6));
    let total = bytes.div_ceil(PAGE as u32);
    if total > object.size {
        return None;
    }
    let held: BTreeMap<u32, Vec<u8>> = (0..total).filter_map(|i| Some((i, pages.page(object.first + i)?.to_vec()))).collect();
    let start: Vec<u8> = held.iter().zip(0..).take_while(|((n, _), i)| *n == i).flat_map(|((_, p), _)| p).copied().collect();
    let attributes = serial::attributes(&start)?;
    let value = |kind| attributes.iter().find(|a| a.kind == kind).map(|a| &a.value);
    let number = |kind| value(kind).and_then(|v| fa::read_long(v).ok());
    let name = fa::read_string(value(fa::NAME)?).ok().filter(|n| (1..=MAX_NAME).contains(&n.len()))?;
    let file_type = u16::try_from(number(fa::TYPE)?).unwrap_or(u16::MAX);
    Some(Parts {
        file: parts::Identity { name, file_type, created: number(fa::CREATED_ON).unwrap_or(0), client: parts::SERIALIZED.to_vec() },
        written: 0,
        size: parts::Size { pages: total, bytes, last_part: true },
        held,
    })
}

/// The file whose leader page is `first`, with the pages of it that can
/// be read; None when the leader page is damaged.
fn named(pages: &Pages, first: u32, room: u32) -> Option<Parts> {
    let l = pages.page(first)?;
    let name = l.get(34..34 + usize::from(be16(l, 30)).min(MAX_NAME))?;
    if be16(l, 0) != LEADER_SEAL || be16(l, 2) != VERSION || name.is_empty() {
        return None;
    }
    let client = l[CLIENT_DATA..].as_chunks::<2>().0.iter().take(usize::from(be16(l, 134))).map(|w| be16(w, 0)).collect();
    // More room may be set aside for a file than it fills.
    let size = long(l, 14).min(room.saturating_sub(1));
    let offset = long(l, 18);
    let held: BTreeMap<u32, Vec<u8>> = (0..size).filter_map(|i| Some((offset.checked_add(i)?, pages.page(first + 1 + i)?.to_vec()))).collect();
    let (total, bytes) = (long(l, 22), long(l, 26));
    Some(Parts {
        file: parts::Identity { name: name.to_vec(), file_type: be16(l, 4), created: long(l, 6), client },
        written: long(l, 10),
        size: parts::Size { pages: total, bytes, last_part: offset.checked_add(size) == Some(total) },
        held,
    })
}
