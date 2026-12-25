//! The Xerox printer fonts that GlobalView's InterpressPrinterFonts folder
//! carries besides Interpress font masters (NS file types 4298 and 4500,
//! the types SDS 14's Print Service accepts besides 4499 Interpress masters,
//! `FontController.KnownFontFileType`): the licensed faces (Optima, Times,
//! Helvetica, Univers, Quartz), Classic Thin, the Printwheel and Terminal
//! faces and the Arabic, Hebrew, Chinese and Japanese sets.  Each holds
//! character bitmaps at 300 dots per inch, in one or more sizes.
//!
//! The layout is as Services 11.0's Print Service reads it
//! (`FontDictionaryBImpl` in IPKernelConfig, entries 1, 2 and 4; its own
//! fonts and every one on the GVX 2.1 CD agree), all big-endian:
//!
//! - an index of entries, each beginning with a word of its type (the high
//!   4 bits) and its length in words (the low 12). The first is passed over
//!   whatever its type: the family's code, 0 or 1, and its name (`OPTIMA`)
//!   with a length byte before it. Type 0 ends the index, type 3 is a
//!   segment, others are passed over;
//! - a segment's entry, 11 words: the family's code and the style, a byte
//!   each (0 roman, 1 italic, 2 bold, 3 bold italic; 250 once a printer has
//!   installed it), the first and last character code, the size in micas
//!   (212 is 6 point), the rotation in minutes of arc, the segment's offset
//!   and length in words from the start (two words each), a word not read,
//!   and the character set times ten. Over 2560 that last word is no set
//!   but a resolution (3000), and the font has only set 0;
//! - a segment: for each code first..last a record of 8 words (the
//!   escapement along x and along y, each a whole number of dots and 65536ths, the
//!   box's x and y from the origin, its width and height), then a 32-bit
//!   offset per code, in words from the start of the offsets, to its
//!   bitmap. A character with a side below 0 is not in the font;
//! - a bitmap: a word holding the words per scan line in its high 6 bits
//!   and the scan lines in its low 10, then the scan lines, the most
//!   significant bit first.
//!
//! x and y are the page's, y up, of a page standing as its rotation says;
//! a scan line runs up the page and they follow each other to the right.
//! At rotation 5400 (90 degrees, on GlobalView's CD) a line of text runs up
//! the page, so the scan lines are the characters' rows; at 0 (the fonts of
//! Services 11.0, and the CD's Arabic, Chinese and Japanese ones) they are
//! its columns.
//!
//! Installing a font writes each bitmap's size over the 65536ths of the
//! escapement that is across the line, so those are never read.

use super::{PixelArray, Tf};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const DPI: f64 = 300.0;
const MICAS_PER_INCH: f64 = 2540.0;
/// The type of a segment's entry in the index.
const SEGMENT: u16 = 3;
/// The highest set times ten; a resolution is higher.
const LAST_SET: u16 = 2560;
const RECORD: usize = 16;

/// Whether `data` is such a printer font (its first four bytes: the
/// name's entry, 12 words long, and the family's code).
pub fn is_printer_font(data: &[u8]) -> bool {
    matches!(data.get(..4), Some([0x00 | 0x10, 0x0c, 0x00, 0x00 | 0x01]))
}

/// How the characters lie on the page a font's file describes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rotation {
    /// Upright: a scan line is a column, from its foot up.
    Upright,
    /// A quarter turn to the left: a scan line is a row.
    Quarter,
}

impl Rotation {
    /// The rotation of a segment's entry; None for one no font has.
    fn of(minutes: u16) -> Option<Rotation> {
        match minutes {
            0 => Some(Rotation::Upright),
            5400 => Some(Rotation::Quarter),
            _ => None,
        }
    }
}

/// One size of one character set: codes first..=last.
#[derive(Debug)]
struct Segment {
    set: u16,
    first: u8,
    last: u8,
    /// Dots per em.
    em: f64,
    rotation: Rotation,
    /// Byte offset and length in the file.
    at: usize,
    len: usize,
}

/// A character's bitmap and metrics, in dots.
#[derive(Debug)]
pub struct Glyph {
    pub escapement: (f64, f64),
    pub top: i32,
    pub left: i32,
    pub height: usize,
    pub width: usize,
    /// Rows top first, one bool per dot; empty when it has no bitmap.
    pub dots: Vec<bool>,
}

/// A printer font file, read as its characters are asked for.
#[derive(Debug)]
pub struct PrinterFont {
    pub name: String,
    data: Rc<[u8]>,
    segments: Vec<Segment>,
    glyphs: RefCell<HashMap<(usize, u16), Option<Rc<Glyph>>>>,
}

fn word(d: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes(d.get(i..i + 2)?.try_into().ok()?))
}

fn long(d: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(i..i + 4)?.try_into().ok()?))
}

impl PrinterFont {
    /// Read the header and segment table; None if it is not one.
    pub fn parse(data: Rc<[u8]>) -> Option<PrinterFont> {
        if !is_printer_font(&data) {
            return None;
        }
        let n = usize::from(*data.get(4)?).min(19);
        let name = String::from_utf8_lossy(data.get(5..5 + n)?).into_owned();
        let mut segments = Vec::new();
        let mut i = 0;
        loop {
            i += usize::from(word(&data, i)? & 0xfff) * 2;
            let kind = word(&data, i)?;
            if kind >> 12 == 0 {
                break;
            }
            if kind & 0xfff == 0 {
                return None;
            }
            if kind >> 12 != SEGMENT {
                continue;
            }
            let (Some(&[first, last]), Some(rotation)) = (data.get(i + 4..i + 6), Rotation::of(word(&data, i + 8)?)) else { continue };
            let em = f64::from(word(&data, i + 6)?) * DPI / MICAS_PER_INCH;
            let at = usize::try_from(long(&data, i + 10)?).ok()?.checked_mul(2)?;
            let len = usize::try_from(long(&data, i + 14)?).ok()?.checked_mul(2)?;
            let set = word(&data, i + 20)?;
            let set = if set <= LAST_SET { set / 10 } else { 0 };
            if first <= last && em > 0.0 && at.checked_add(len).is_some_and(|end| end <= data.len()) {
                segments.push(Segment { set, first, last, em, rotation, at, len });
            }
        }
        (!segments.is_empty()).then(|| PrinterFont { name, data, segments, glyphs: RefCell::new(HashMap::new()) })
    }

    /// The sizes it has, in dots per em, smallest first.
    pub fn sizes(&self) -> Vec<f64> {
        let mut v: Vec<f64> = self.segments.iter().map(|s| s.em).collect();
        v.sort_by(f64::total_cmp);
        v.dedup();
        v
    }

    /// The codes of the characters it has a bitmap for, lowest first.
    pub fn codes(&self) -> Vec<u16> {
        let mut v: Vec<u16> = Vec::new();
        for s in &self.segments {
            let Ok(set) = u8::try_from(s.set) else { continue };
            let table = s.at + (usize::from(s.last - s.first) + 1) * RECORD;
            let drawn = |c: u8| {
                let i = usize::from(c - s.first);
                let side = |k: usize| word(&self.data, s.at + i * RECORD + k).is_some_and(|w| w as i16 > 0);
                side(12) && side(14) && long(&self.data, table + i * 4).is_some_and(|off| off != u32::MAX)
            };
            v.extend((s.first..=s.last).filter(|c| drawn(*c)).map(|c| u16::from_be_bytes([set, c])));
        }
        v.sort_unstable();
        v.dedup();
        v
    }

    /// The character `code` (character set in the high byte) in the size
    /// nearest `em` dots per em; None if that size has not got it.
    pub fn glyph(&self, code: u16, em: f64) -> Option<(Rc<Glyph>, f64)> {
        let [set, c] = code.to_be_bytes();
        let best = self
            .segments
            .iter()
            .enumerate()
            .filter(|(_, s)| s.set == u16::from(set) && (s.first..=s.last).contains(&c))
            .min_by(|a, b| (a.1.em - em).abs().total_cmp(&(b.1.em - em).abs()))?;
        let (k, s) = best;
        let key = (k, code);
        if let Some(g) = self.glyphs.borrow().get(&key) {
            return g.clone().map(|g| (g, s.em));
        }
        let g = self.read(s, c).map(Rc::new);
        self.glyphs.borrow_mut().insert(key, g.clone());
        g.map(|g| (g, s.em))
    }

    fn read(&self, s: &Segment, c: u8) -> Option<Glyph> {
        let d = self.data.get(s.at..s.at + s.len)?;
        let n = usize::from(s.last - s.first) + 1;
        let i = usize::from(c - s.first);
        let r = d.get(i * RECORD..(i + 1) * RECORD)?;
        let sw = |k: usize| word(r, k).map(|w| w as i16);
        let (x, y) = (i32::from(sw(8)?), i32::from(sw(10)?));
        // The box as scan lines: how many, and the dots of each.
        let (lines, dots) = (usize::try_from(sw(12)?).ok()?, usize::try_from(sw(14)?).ok()?);
        let along = |k: usize| Some(f64::from(sw(k)?) + f64::from(word(r, k + 2)?) / 65536.0);
        let mut g = match s.rotation {
            Rotation::Upright => Glyph { escapement: (along(0)?, -f64::from(sw(4)?)), top: -(y + i32::try_from(dots).ok()?), left: x, height: dots, width: lines, dots: Vec::new() },
            Rotation::Quarter => Glyph { escapement: (along(4)?, f64::from(sw(0)?)), top: x, left: y, height: lines, width: dots, dots: Vec::new() },
        };
        let table = n * RECORD;
        let off = long(d, table + i * 4)?;
        if off == u32::MAX || lines == 0 || dots == 0 {
            return Some(g);
        }
        let p = table + usize::try_from(off).ok()?.checked_mul(2)?;
        let stride = usize::from(word(d, p)? >> 10) * 2;
        if stride * 8 < dots {
            return Some(g);
        }
        let raster = d.get(p + 2..p + 2 + stride * lines)?;
        let dot = |line: usize, dot: usize| raster[line * stride + dot / 8] & (0x80 >> (dot % 8)) != 0;
        g.dots = match s.rotation {
            Rotation::Upright => (0..dots).rev().flat_map(|y| (0..lines).map(move |x| dot(x, y))).collect(),
            Rotation::Quarter => (0..lines).flat_map(|y| (0..dots).map(move |x| dot(y, x))).collect(),
        };
        Some(g)
    }
}

impl Glyph {
    /// Its bitmap as a one-bit pixel array whose pixel (x, y) is column x
    /// of row y, placed in character coordinates (an em is 1, y up) for a
    /// font of `em` dots per em.
    pub fn pixel_array(&self, em: f64) -> Option<PixelArray> {
        if self.dots.is_empty() {
            return None;
        }
        let mut samples = Vec::with_capacity(self.width * self.height);
        for x in 0..self.width {
            for y in 0..self.height {
                samples.push(u16::from(self.dots[y * self.width + x]));
            }
        }
        let m = Tf { a: 1.0 / em, b: 0.0, c: f64::from(self.left) / em, d: 0.0, e: -1.0 / em, f: -f64::from(self.top) / em };
        Some(PixelArray { x_pixels: self.width, y_pixels: self.height, per_pixel: 1, max: vec![1.0], interleaved: false, m, samples: Rc::new(samples) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A font of one "A": the family's code, the rotation, the last word
    /// of its entry, the words of its record, and its scan lines, a word
    /// each.
    fn font(family: u8, rotation: u16, set: u16, record: [i16; 8], lines: &[u16]) -> PrinterFont {
        let mut d = vec![0x10, 0x0c, 0x00, family, 1, b'T'];
        d.resize(24, 0);
        // An entry of a type that is not a segment's is passed over.
        d.extend([0x20, 0x02, 0xff, 0xff]);
        d.extend([0x30, 0x0b, family, 0x00, b'A', b'A']);
        let words = 8 + 2 + 1 + lines.len() as u16;
        for w in [423, rotation, 0, 26, 0, words, 11340, set, 0] {
            d.extend(w.to_be_bytes());
        }
        for w in record {
            d.extend(w.to_be_bytes());
        }
        d.extend([0, 0, 0, 2]);
        d.extend((1 << 10 | lines.len() as u16).to_be_bytes());
        lines.iter().for_each(|r| d.extend(r.to_be_bytes()));
        PrinterFont::parse(d.into()).unwrap()
    }

    const A: u16 = b'A' as u16;

    #[test]
    fn a_font_drawn_upright_or_turned_gives_the_same_character() {
        // An L, 2 wide and 4 high, a dot from the origin, and 3 and a half
        // dots on to the next character.
        let upright = font(0, 0, 0, [3, i16::MIN, 0, 0, 1, 0, 2, 4], &[0xf000, 0x8000]);
        let turned = font(1, 5400, 0, [0, 0, 3, i16::MIN, -4, 1, 4, 2], &[0x8000, 0x8000, 0x8000, 0xc000]);
        for f in [upright, turned] {
            assert_eq!(f.codes(), [A]);
            let (g, _) = f.glyph(A, 50.0).unwrap();
            assert_eq!((g.width, g.height, g.left, g.top), (2, 4, 1, -4));
            assert_eq!(g.dots, [true, false, true, false, true, false, true, true]);
            assert_eq!(g.escapement, (3.5, 0.0));
        }
    }

    #[test]
    fn the_bitmap_size_an_installed_font_keeps_in_its_record_is_no_escapement() {
        let escapement = |rotation, record| font(0, rotation, 0, record, &[0xf000, 0x8000]).glyph(A, 50.0).unwrap().0.escapement;
        assert_eq!(escapement(0, [20, 0, 0, 2, 0, 0, 2, 4]), (20.0, 0.0));
        assert_eq!(escapement(5400, [0, 2, 20, 0, 0, 0, 2, 4]), (20.0, 0.0));
        assert_eq!(escapement(0, [2, 0, 16, 0, 0, 0, 2, 4]), (2.0, -16.0), "up the page, as line drawing characters go");
    }

    #[test]
    fn a_character_with_no_width_is_not_in_the_font() {
        for record in [[0, 0, 0, 0, 0, 0, 0, -1], [-1; 8]] {
            let f = font(0, 0, 0, record, &[]);
            assert!(f.glyph(A, 50.0).is_none());
            assert!(f.codes().is_empty());
        }
        let space = font(0, 0, 0, [11, 0, 0, 0, 0, 0, 0, 0], &[]).glyph(A, 50.0).unwrap().0;
        assert_eq!((space.escapement, space.dots.is_empty()), ((11.0, 0.0), true));
    }

    #[test]
    fn a_resolution_in_place_of_a_character_set_is_set_0() {
        let l = [3, 0, 0, 0, 1, 0, 2, 4];
        assert_eq!(font(1, 0, 3000, l, &[0xf000, 0x8000]).codes(), [A]);
        assert_eq!(font(1, 0, 2380, l, &[0xf000, 0x8000]).codes(), [0xee00 | A]);
    }
}
