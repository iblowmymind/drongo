//! A Pilot floppy disk, read from an image: the files on it, as the
//! Services floppy commands (List Floppy Files, Retrieve Floppy Files)
//! see them.  Drongo's floppy drive holds an image file (Insert Floppy).
//!
//! The image is ImageDisk (.IMD), or a raw dump laid out as the disk is:
//! track 0 with 26 sectors of 128 bytes on side 0 and 26 of 256 on side
//! 1, then 512-byte sectors (15 a track on 8-inch disks, 9 on 5¼-inch).
//! Pages are numbered from 1 in 512-byte units, track 0 counting as one
//! cylinder of 512-byte pages.
//!
//! The volume: sector 9 of track 0 side 0 (the Pilot "sector nine")
//! has seal 0xC30C, the geometry, the file list's page and size, and the
//! volume label.  The file list (seal 0xB2CB) has an entry of five words
//! for each file: its type (2052 an ordinary file), its first page and its
//! page count.  A file's first page is its leader (seal 0xAAAA): name,
//! times, its data pages here, and for a file spread over several disks
//! the place of this piece in the whole.

use std::collections::HashMap;
use std::path::Path;

/// Seconds from the Pilot epoch (1 January 1901) to the Unix one.
const PILOT_EPOCH: i64 = 2_177_452_800;
const SECTOR_NINE_SEAL: u16 = 0xC30C;
const FILE_LIST_SEAL: u16 = 0xB2CB;
const LEADER_SEAL: u16 = 0xAAAA;
const ORDINARY_FILE: u16 = 2052;
/// The most pages a disk or a file list may claim (a 1.2 MB disk has
/// 2,310).
const MAX_PAGES: usize = 4096;

/// What is wrong with an image, worded as the Services messages are.
#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    /// Not an image at all, or one cut short.
    Bad,
    OneSided,
    /// Sector nine or the file list is not what it should be.
    Invalid,
    NotFound,
}

impl Problem {
    pub fn message(&self) -> &'static str {
        match self {
            Problem::Bad => "Floppy disk is bad.",
            Problem::OneSided => "Floppy disk has only 1 side.",
            Problem::Invalid => "Floppy image is invalid.",
            Problem::NotFound => "Floppy file not found.",
        }
    }
}

/// A file on the disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub name: String,
    /// Seconds since 1970.
    pub created: i64,
    /// Text (1) or binary (2), from the leader.
    pub text: bool,
    /// The whole file's length in bytes (all of its disks).
    pub length: u64,
    /// This disk's piece: its first byte in the whole file, and its bytes.
    pub offset: u64,
    leader: usize,
    pages: usize,
}

pub struct Floppy {
    pub label: String,
    pub files: Vec<File>,
    sectors: HashMap<(usize, usize, usize), Vec<u8>>,
    per_track: usize,
}

fn word(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}

/// A Mesa LONG CARDINAL: low word first.
fn long(b: &[u8], at: usize) -> u32 {
    u32::from(word(b, at)) | u32::from(word(b, at + 2)) << 16
}

impl Floppy {
    pub fn open(path: &Path) -> Result<Floppy, Problem> {
        let data = std::fs::read(path).map_err(|_| Problem::Bad)?;
        Floppy::parse(&data)
    }

    pub fn parse(data: &[u8]) -> Result<Floppy, Problem> {
        let sectors = if data.starts_with(b"IMD") { imd(data)? } else { raw(data)? };
        let nine = sectors.get(&(0, 0, 9)).filter(|s| s.len() >= 128).ok_or(Problem::Bad)?;
        if word(nine, 0) != SECTOR_NINE_SEAL {
            return Err(Problem::Invalid);
        }
        if nine[7] != 2 {
            return Err(Problem::OneSided);
        }
        let per_track = usize::from(nine[9]);
        if !(1..=32).contains(&per_track) {
            return Err(Problem::Invalid);
        }
        let label_len = usize::from(nine[43]).min(84);
        let label = String::from_utf8_lossy(&nine[44..44 + label_len]).into_owned();
        let list_page = usize::from(word(nine, 10));
        let list_pages = usize::from(nine[17]);
        let mut f = Floppy { label, files: Vec::new(), sectors, per_track };
        let list = f.pages(list_page, list_pages.max(1))?;
        if word(&list, 0) != FILE_LIST_SEAL {
            return Err(Problem::Invalid);
        }
        let count = usize::from(word(&list, 4));
        if 8 + count * 10 > list.len() {
            return Err(Problem::Invalid);
        }
        for i in 0..count {
            let e = 8 + i * 10;
            if word(&list, e + 4) != ORDINARY_FILE {
                continue;
            }
            let page = usize::from(word(&list, e + 6));
            let leader = f.pages(page, 1)?;
            if word(&leader, 0) != LEADER_SEAL {
                return Err(Problem::Invalid);
            }
            let name_len = usize::from(leader[31]).min(100);
            let name = String::from_utf8_lossy(&leader[34..34 + name_len]).into_owned();
            let pages = long(&leader, 14) as usize;
            let start = u64::from(long(&leader, 18));
            if pages > MAX_PAGES {
                return Err(Problem::Invalid);
            }
            f.files.push(File {
                name,
                created: i64::from(long(&leader, 6)) - PILOT_EPOCH,
                text: leader[141] == 1,
                length: u64::from(long(&leader, 26)),
                offset: start * 512,
                leader: page,
                pages,
            });
        }
        Ok(f)
    }

    /// `n` pages from page `first` (numbered from 1).
    fn pages(&self, first: usize, n: usize) -> Result<Vec<u8>, Problem> {
        if first == 0 || n > MAX_PAGES || first + n > MAX_PAGES {
            return Err(Problem::Invalid);
        }
        let mut out = Vec::with_capacity(n * 512);
        for p in first..first + n {
            let lba = p - 1;
            let (cyl, head, sector) = (lba / (2 * self.per_track), lba / self.per_track % 2, lba % self.per_track + 1);
            let s = self.sectors.get(&(cyl, head, sector)).filter(|s| s.len() == 512).ok_or(Problem::Bad)?;
            out.extend_from_slice(s);
        }
        Ok(out)
    }

    /// This disk's piece of a file: its bytes, ending where the file ends.
    pub fn read(&self, f: &File) -> Result<Vec<u8>, Problem> {
        let mut data = self.pages(f.leader + 1, f.pages)?;
        let here = f.length.saturating_sub(f.offset);
        data.truncate(usize::try_from(here).unwrap_or(usize::MAX).min(data.len()));
        Ok(data)
    }

    pub fn find(&self, name: &str) -> Result<&File, Problem> {
        self.files.iter().find(|f| f.name.eq_ignore_ascii_case(name)).ok_or(Problem::NotFound)
    }
}

/// An ImageDisk image's sectors by cylinder, head and sector number.
fn imd(d: &[u8]) -> Result<HashMap<(usize, usize, usize), Vec<u8>>, Problem> {
    let mut p = d.iter().position(|&b| b == 0x1a).ok_or(Problem::Bad)? + 1;
    let mut out = HashMap::new();
    let take = |p: &mut usize, n: usize| -> Result<std::ops::Range<usize>, Problem> {
        let r = *p..p.checked_add(n).filter(|&e| e <= d.len()).ok_or(Problem::Bad)?;
        *p = r.end;
        Ok(r)
    };
    while p < d.len() {
        let h = take(&mut p, 5)?;
        let (cyl, flags, count, size) = (usize::from(d[h.start + 1]), d[h.start + 2], usize::from(d[h.start + 3]), d[h.start + 4]);
        let numbers = d[take(&mut p, count)?].to_vec();
        if flags & 0x80 != 0 {
            take(&mut p, count)?;
        }
        if flags & 0x40 != 0 {
            take(&mut p, count)?;
        }
        if size > 6 {
            return Err(Problem::Bad);
        }
        let size = 128usize << size;
        for &r in &numbers {
            let kind = d[take(&mut p, 1)?.start];
            let data = match kind {
                0 => vec![0; size],
                1 | 3 | 5 | 7 => d[take(&mut p, size)?].to_vec(),
                2 | 4 | 6 | 8 => vec![d[take(&mut p, 1)?.start]; size],
                _ => return Err(Problem::Bad),
            };
            out.insert((cyl, usize::from(flags & 1), usize::from(r)), data);
        }
    }
    Ok(out)
}

/// A raw dump: track 0 in its small sectors, then 512-byte sectors.
fn raw(d: &[u8]) -> Result<HashMap<(usize, usize, usize), Vec<u8>>, Problem> {
    let (track0, per_track) = match d.len() {
        n if n > 600_000 => (26, 15),
        n if n > 300_000 => (16, 9),
        _ => return Err(Problem::Bad),
    };
    let mut out = HashMap::new();
    let mut p = 0;
    for (head, size) in [(0, 128), (1, 256)] {
        for r in 1..=track0 {
            out.insert((0, head, r), d.get(p..p + size).ok_or(Problem::Bad)?.to_vec());
            p += size;
        }
    }
    let mut cyl = 1;
    while p + 512 * per_track * 2 <= d.len() {
        for head in 0..2 {
            for r in 1..=per_track {
                out.insert((cyl, head, r), d[p..p + 512].to_vec());
                p += 512;
            }
        }
        cyl += 1;
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests;
