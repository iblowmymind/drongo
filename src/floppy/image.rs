//! The sectors of a floppy image file: ImageDisk (.imd), DMK (.dmk), or a
//! raw image (.img, .raw) of nothing but the sectors, track after track,
//! head 0 of each cylinder before head 1.  The kind is told from the
//! contents, not the file's name.
//!
//! Only sectors that were read without error are kept, so a page that is
//! missing here is one the floppy could not give.

use super::{be16, Unreadable, PAGE, SECTOR_NINE_SEAL};
use std::collections::HashMap;

/// Where a sector is: cylinder, head, and its number from 1.
pub type Place = (u8, u8, u8);

/// The larger of the two sizes a sector of track 0 head 0 can have in a
/// raw image: with 512-byte sectors, sector nine starts at 4096.
const RAW_NINE: [usize; 2] = [8 * 128, 8 * PAGE];

pub fn sectors(d: &[u8]) -> Result<HashMap<Place, Vec<u8>>, Unreadable> {
    if d.starts_with(b"IMD ") {
        imd(d).ok_or(Unreadable::Damaged)
    } else if let Some(s) = raw(d) {
        Ok(s)
    } else {
        dmk(d).ok_or(Unreadable::NotXerox)
    }
}

/// Takes bytes off the front of an image.
struct Rest<'a>(&'a [u8]);

impl<'a> Rest<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
}

/// ImageDisk: a comment, then for each track its sectors' numbers and
/// their contents.
fn imd(d: &[u8]) -> Option<HashMap<Place, Vec<u8>>> {
    let start = d.iter().position(|&b| b == 0x1a)? + 1;
    let mut r = Rest(&d[start..]);
    let mut out = HashMap::new();
    while !r.0.is_empty() {
        let [_mode, cylinder, head, count, size] = *r.take(5)? else { return None };
        let count = usize::from(count);
        let numbers = r.take(count)?;
        for map in [0x80, 0x40] {
            if head & map != 0 {
                r.take(count)?;
            }
        }
        let sizes: Vec<usize> = match size {
            0xff => r.take(count * 2)?.chunks(2).map(|b| usize::from(u16::from_le_bytes([b[0], b[1]]))).collect(),
            0..=6 => vec![128 << size; count],
            _ => return None,
        };
        for (&number, size) in numbers.iter().zip(sizes) {
            // Odd: the sector's bytes; even: one byte that fills it; 5 and
            // up: read with a data error.
            let kind = r.byte()?;
            let data = match kind {
                0 => continue,
                1 | 3 | 5 | 7 => r.take(size)?.to_vec(),
                2 | 4 | 6 | 8 => vec![r.byte()?; size],
                _ => return None,
            };
            if kind < 5 {
                out.insert((cylinder, head & 1, number), data);
            }
        }
    }
    Some(out)
}

/// A raw image of a Xerox floppy.  Track 0 has sectors of 128 bytes on
/// head 0 and 256 on head 1 on 8" and 5.25" floppies, and of 512 like the
/// rest on 3.5" ones; sector nine says how the rest is laid out.
fn raw(d: &[u8]) -> Option<HashMap<Place, Vec<u8>>> {
    let at = RAW_NINE.into_iter().find(|&at| d.get(at..at + 128).is_some_and(|s| be16(s, 0) == SECTOR_NINE_SEAL))?;
    let nine = &d[at..at + 128];
    let [cylinders, heads, count] = [4, 6, 8].map(|o| u8::try_from(be16(nine, o)).ok());
    let (cylinders, heads, count) = (cylinders?, heads?, count?);
    let track = usize::from(count) * PAGE;
    let rest = usize::from(cylinders).checked_sub(1)? * usize::from(heads) * track;
    let mut out = HashMap::from([((0, 0, 9), nine.to_vec())]);
    let track_0 = if at == RAW_NINE[1] { Some(usize::from(heads) * track) } else { d.len().checked_sub(rest) };
    // One cut short has nothing that can be found.
    let Some(mut pages) = track_0.and_then(|n| Some(d.get(n..)?.as_chunks::<PAGE>().0.iter())) else { return Some(out) };
    for c in 1..cylinders {
        for h in 0..heads {
            for s in 1..=count {
                match pages.next() {
                    Some(p) => out.insert((c, h, s), p.to_vec()),
                    None => return Some(out),
                };
            }
        }
    }
    Some(out)
}

/// The CRC of a floppy sector's marks and data (CCITT), as the disk
/// controllers compute it; 0 over a field and its own CRC.
fn crc(bytes: impl Iterator<Item = u8>) -> u16 {
    bytes.fold(0xffff, |crc, b| (0..8).fold(crc ^ u16::from(b) << 8, |c, _| if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 }))
}

/// DMK: each track as the drive saw it, behind a table of where its
/// sectors' ID fields are.
fn dmk(d: &[u8]) -> Option<HashMap<Place, Vec<u8>>> {
    const HEADER: usize = 16;
    const TABLE: usize = 128;
    /// The most bytes between an ID field and its data's mark.
    const GAP: usize = 60;
    let header = d.get(..HEADER)?;
    let (cylinders, flags) = (header[1], header[4]);
    let length = usize::from(u16::from_le_bytes([header[2], header[3]]));
    let heads = if flags & 0x10 != 0 { 1 } else { 2 };
    if !matches!(header[0], 0 | 0xff) || length <= TABLE || cylinders == 0 {
        return None;
    }
    let mut out = HashMap::new();
    let mut tracks = d[HEADER..].chunks_exact(length);
    for c in 0..cylinders {
        for h in 0..heads {
            let Some(t) = tracks.next() else { return Some(out) };
            for p in t[..TABLE].chunks(2).map(|p| u16::from_le_bytes([p[0], p[1]])).take_while(|&p| p != 0) {
                let mfm = p & 0x8000 != 0;
                // Single density bytes are written twice.
                let step = if mfm || flags & 0x40 != 0 { 1 } else { 2 };
                let field = || t[TABLE..].iter().copied().skip(usize::from(p & 0x3fff).saturating_sub(TABLE)).step_by(step);
                let marks = std::iter::repeat_n(0xa1, if mfm { 3 } else { 0 });
                let sound = |from: usize, n: usize| field().skip(from).take(n).count() == n && crc(marks.clone().chain(field().skip(from).take(n))) == 0;
                // The ID field: its mark, cylinder, head, number, size, CRC.
                if field().next() != Some(0xfe) || !sound(0, 7) {
                    continue;
                }
                let (Some(number), Some(code)) = (field().nth(3), field().nth(4)) else { continue };
                let size = 128 << code.min(6);
                let Some(at) = field().take(7 + GAP).skip(7).position(|b| matches!(b, 0xf8..=0xfb)) else { continue };
                if sound(7 + at, 1 + size + 2) {
                    out.insert((c, h, number), field().skip(7 + at + 1).take(size).collect());
                }
            }
        }
    }
    Some(out)
}
