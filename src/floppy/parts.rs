//! A file put together from its parts on several floppies, and the form
//! it is kept in until it is whole.
//!
//! Parts may come in any order, and pages a floppy could not give may come
//! from another copy of it.  They belong together when the leader pages
//! say the same of the file itself: its name, type, creation date and
//! client data.  They need not agree on its size: ViewPoint writes a file
//! as it makes it, so all its parts but the last carry a guess, and only
//! the last one (it ends where it says the file ends) knows.

use super::{be16, MAX_NAME, PAGE};
use crate::pcfa::Item;
use crate::xns::courier::{Malformed, Reader, Writer};
use crate::xns::filing::serial;
use crate::xns::filing::tree::split_version_at;
use std::collections::BTreeMap;

/// What a kept file starts with.
const SEAL: &[u8; 8] = b"XeroxPts";
const VERSION: u16 = 1;
/// The most client data a leader page holds, in words.
const MAX_CLIENT: usize = 187;
/// The largest file put together, in pages (32 MB).
const MAX_PAGES: u32 = 0x1_0000;
/// The first word of the client data XDE and ViewPoint write.
const CLIENT_VERSION: u16 = 2222;
/// The client data of a serialized file.
pub(super) const SERIALIZED: [u16; 4] = [CLIENT_VERSION, 0, 0, 1];

/// What every part of a file says of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    /// As it is on the floppy: [`Identity::place`] reads it.
    pub name: Vec<u8>,
    /// The NS file type.  XDE's files have Pilot's 65535, which GVWin
    /// keeps when it copies one to a file drawer.
    pub file_type: u16,
    /// Seconds since 1901, as in Filing.
    pub created: u32,
    /// What the program that wrote it added.
    pub client: Vec<u16>,
}

/// What the pages of a file hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contents {
    /// The file's bytes.
    Plain,
    /// A serialized NS file: its attributes, contents and children.
    Serialized,
}

impl Identity {
    pub fn contents(&self) -> Contents {
        match self.client[..] {
            [CLIENT_VERSION, _, _, 1] => Contents::Serialized,
            _ => Contents::Plain,
        }
    }

    /// What the name says.  Lisp and Smalltalk wrote a file server's whole
    /// name on a floppy: `<XAVIER>FTP.BOOT;1` is version 1 of `FTP.BOOT` in
    /// the folder `XAVIER`.  A serialized file's name is its own, whatever
    /// is in it.
    pub fn place(&self) -> Place<'_> {
        let (path, version) = match self.contents() {
            Contents::Serialized => return Place { folders: Vec::new(), name: &self.name, version: None },
            Contents::Plain => split_version_at(b';', &self.name),
        };
        let mut folders: Vec<&[u8]> = path.strip_prefix(b"<").unwrap_or(path).split(|b| *b == b'>').collect();
        match folders.pop() {
            Some(name) if !folders.is_empty() && !name.is_empty() && folders.iter().all(|f| !f.is_empty()) => Place { folders, name, version },
            Some(_) | None => Place { folders: Vec::new(), name: path, version },
        }
    }
}

/// Where a file of a floppy belongs, as its name says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place<'a> {
    /// The folders it is in, the outermost first.
    pub folders: Vec<&'a [u8]>,
    pub name: &'a [u8],
    pub version: Option<u16>,
}

/// The pages put together are no serialized file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotWhole;

/// How large the whole file is, as a part says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub pages: u32,
    pub bytes: u32,
    /// Whether the part ends the file: otherwise the size may be a guess.
    pub last_part: bool,
}

/// The pages of a file that are here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parts {
    pub file: Identity,
    /// When the file was last written: the floppy with its first page says.
    /// 0 when it does not, as Star's don't.
    pub written: u32,
    pub size: Size,
    pub held: BTreeMap<u32, Vec<u8>>,
}

/// Why a part cannot be added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mismatch {
    /// It is of another file, or another edition of this one.
    OtherFile,
    /// The file is larger than is put together.
    TooLarge,
}

impl Parts {
    /// Add the pages of `other`.  A page that is here already must be the
    /// same in both.
    pub fn add(&mut self, other: Parts) -> Result<(), Mismatch> {
        if self.file != other.file || other.held.iter().any(|(n, p)| self.held.get(n).is_some_and(|q| q != p)) {
            return Err(Mismatch::OtherFile);
        }
        if self.held.last_key_value().max(other.held.last_key_value()).is_some_and(|(&n, _)| n >= MAX_PAGES) {
            return Err(Mismatch::TooLarge);
        }
        if other.held.first_key_value().map(|f| f.0) < self.held.first_key_value().map(|f| f.0) {
            self.written = other.written;
        }
        let rank = |s: Size| (s.last_part, s.pages);
        if rank(other.size) > rank(self.size) {
            self.size = other.size;
        }
        self.held.extend(other.held);
        Ok(())
    }

    /// The file with its attributes, once every page is here: an error if
    /// they do not make one, as parts of two editions of a file don't.
    pub fn item(&self) -> Option<Result<Item, NotWhole>> {
        let data = self.whole()?;
        Some(match self.file.contents() {
            Contents::Serialized => serial::read(&data).ok_or(NotWhole),
            Contents::Plain => Ok(Item {
                name: self.file.place().name.to_vec(),
                file_type: self.file.file_type.into(),
                created: self.file.created,
                modified: self.written,
                data,
                ..Item::default()
            }),
        })
    }

    /// The files directly in the folder this file is, each whole and with
    /// every attribute; none for other files and while pages are missing.
    pub fn children(&self) -> Vec<Parts> {
        let inside = || -> Option<Vec<Parts>> {
            let folder = self.item()?.ok().filter(|i| i.is_dir)?;
            let files = serial::children(&self.whole()?)?;
            Some(folder.children.into_iter().zip(files).map(|(i, bytes)| self.child(i, &bytes)).collect())
        };
        inside().unwrap_or_default()
    }

    fn child(&self, i: Item, bytes: &[u8]) -> Parts {
        let page = |c: &[u8]| {
            let mut p = c.to_vec();
            p.resize(PAGE, 0);
            p
        };
        let held: BTreeMap<u32, Vec<u8>> = (0..).zip(bytes.chunks(PAGE).map(page)).collect();
        Parts {
            // A type with no room here is in the file's own attributes.
            file: Identity { name: i.name, file_type: u16::try_from(i.file_type).unwrap_or(u16::MAX), created: i.created, client: self.file.client.clone() },
            written: if i.modified == 0 { self.written } else { i.modified },
            size: Size { pages: held.len() as u32, bytes: bytes.len() as u32, last_part: true },
            held,
        }
    }

    /// The file's bytes, once every page is here.
    pub fn whole(&self) -> Option<Vec<u8>> {
        let pages = usize::try_from(self.size.pages).ok()?;
        if !self.size.last_part || self.held.len() != pages || self.held.keys().zip(0..).any(|(&a, b)| a != b) {
            return None;
        }
        let mut all = self.held.values().flatten().copied().collect::<Vec<u8>>();
        all.truncate(usize::try_from(self.size.bytes).ok()?);
        Some(all)
    }

    /// The runs of pages that are here: the first and last page of each.
    pub fn runs(&self) -> Vec<(u32, u32)> {
        let mut runs: Vec<(u32, u32)> = Vec::new();
        for &n in self.held.keys() {
            match runs.last_mut() {
                Some((_, end)) if *end + 1 == n => *end = n,
                _ => runs.push((n, n)),
            }
        }
        runs
    }

    /// The form an incomplete file is kept in, in a volume and as a
    /// `.incomplete` file: what the leader pages said, the runs of pages
    /// that are here, and from the next multiple of 512 those pages as
    /// they are.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.bytes(SEAL).word(VERSION);
        w.word(self.file.name.len() as u16).bytes(&self.file.name);
        w.word(self.file.file_type).long(self.file.created).long(self.written);
        w.word(self.file.client.len() as u16).plain(&self.file.client);
        w.long(self.size.pages).long(self.size.bytes).bool(self.size.last_part);
        let runs = self.runs();
        w.long(runs.len() as u32);
        for (first, last) in runs {
            w.long(first).long(last);
        }
        let mut out = w.done();
        out.resize(out.len().next_multiple_of(PAGE), 0);
        out.extend(self.held.values().flatten());
        out
    }

    /// Read what `encode` wrote; None if it is not that, or is damaged.
    pub fn decode(d: &[u8]) -> Option<Parts> {
        let (head, start) = Head::read(d)?;
        let (pages, rest) = d.get(start..)?.as_chunks::<PAGE>();
        let mut pages = pages.iter();
        let mut held = BTreeMap::new();
        for &(first, last) in &head.runs {
            for n in first..=last {
                held.insert(n, pages.next()?.to_vec());
            }
        }
        (pages.next().is_none() && rest.is_empty()).then_some(Parts { file: head.file, written: head.written, size: head.size, held })
    }
}

/// What a kept file says before its pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    pub file: Identity,
    pub written: u32,
    pub size: Size,
    pub runs: Vec<(u32, u32)>,
}

impl Head {
    /// Read it from the start of what `Parts::encode` wrote, and where the
    /// pages begin.
    pub fn read(d: &[u8]) -> Option<(Head, usize)> {
        Self::parse(d).ok()
    }

    fn parse(d: &[u8]) -> Result<(Head, usize), Malformed> {
        let mut r = Reader::new(d);
        if r.take(SEAL.len())? != SEAL || r.word()? != VERSION {
            return Err(Malformed);
        }
        let name = match usize::from(r.word()?) {
            n @ 1..=MAX_NAME => r.take(n)?.to_vec(),
            _ => return Err(Malformed),
        };
        let (file_type, created, written) = (r.word()?, r.long()?, r.long()?);
        let client = match usize::from(r.word()?) {
            n @ 0..=MAX_CLIENT => r.take(n * 2)?.as_chunks::<2>().0.iter().map(|w| be16(w, 0)).collect(),
            _ => return Err(Malformed),
        };
        let size = Size { pages: r.long()?, bytes: r.long()?, last_part: r.bool()? };
        let mut runs: Vec<(u32, u32)> = Vec::new();
        for _ in 0..r.long()? {
            let (first, last) = (r.long()?, r.long()?);
            // In order, so no page twice.
            if last < first || last >= MAX_PAGES || runs.last().is_some_and(|&(_, end)| end >= first) {
                return Err(Malformed);
            }
            runs.push((first, last));
        }
        let start = (d.len() - r.rest().len()).next_multiple_of(PAGE);
        Ok((Head { file: Identity { name, file_type, created, client }, written, size, runs }, start))
    }

    /// The pages that are here.
    pub fn pages(&self) -> u32 {
        self.runs.iter().map(|(first, last)| last - first + 1).sum()
    }
}
