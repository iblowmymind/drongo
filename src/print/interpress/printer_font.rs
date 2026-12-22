//! The Xerox printer fonts that GlobalView's InterpressPrinterFonts folder
//! carries besides Interpress font masters (NS file types 4298 and 4500,
//! the types SDS 14's Print Service accepts besides 4499 Interpress masters,
//! `FontController.KnownFontFileType`): the licensed faces (Optima, Times,
//! Helvetica, Univers, Quartz), Classic Thin, the Printwheel and Terminal
//! faces and the Arabic, Hebrew, Chinese and Japanese sets.  Each holds
//! character bitmaps at 300 dots per inch, in one or more sizes.
//!
//! The layout, read from the files themselves (every such file on the GVX
//! 2.1 CD reads this way), all big-endian:
//!
//! - word 0: 000CH or 100CH; word 1: 1; byte 4: the name's length, then the
//!   name (`OPTIMA`), the header being 24 bytes;
//! - from byte 24, a 22-byte entry per segment while the entry starts
//!   30H 0BH: a byte 1, the style (0 roman, 1 italic, 2 bold, 3 bold
//!   italic), the first and last character code, the size in micas (212 is
//!   6 point), the resolution in dots per 18 inches (5400; 0 for 300), the
//!   segment's offset and length in words from the start, a word not used
//!   here, and the character set times ten (2380 is set 356B);
//! - a segment: for each code first..last a 16-byte record (two words not
//!   used here, the escapement x and y in dots, the top of the bitmap from
//!   the baseline, down positive, its left from the origin, its height and
//!   its width, all in dots), then a 32-bit offset per code, in words from
//!   the start of the offsets, to its bitmap, -1 for none;
//! - a bitmap: a word holding four times the words per row in its high
//!   byte and the rows in its low byte, then the rows top first, the most
//!   significant bit leftmost.
//!
//! A segment whose resolution is 0 (every one of the Arabic, Chinese and
//! Japanese files, no other) holds its characters turned a quarter
//! clockwise, for a line of text running down the raster: x in the record
//! and the bitmap is height above the baseline, y the way along it.  Its
//! escapement is the y one, or, in the Japanese files, the x one or the
//! first of the words not used elsewhere.

use super::{PixelArray, Tf};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// The dots per inch a resolution field of 0 stands for.
const DEFAULT_DPI: f64 = 300.0;
const MICAS_PER_INCH: f64 = 2540.0;
const ENTRY: usize = 22;
const RECORD: usize = 16;

/// Whether `data` is such a printer font (its first four bytes).
pub fn is_printer_font(data: &[u8]) -> bool {
    matches!(data.get(..4), Some([0x00 | 0x10, 0x0c, 0x00, 0x01]))
}

/// One size of one character set: codes first..=last.
#[derive(Debug)]
struct Segment {
    set: u16,
    first: u8,
    last: u8,
    /// Dots per em: the size at the resolution.
    em: f64,
    /// Its characters lie on their sides.
    turned: bool,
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
        let mut i = 24;
        while data.get(i..i + 2) == Some(&[0x30, 0x0b]) {
            let e = data.get(i..i + ENTRY)?;
            let (first, last) = (e[4], e[5]);
            let micas = f64::from(word(e, 6)?);
            let res = word(e, 8)?;
            let dpi = if res == 0 { DEFAULT_DPI } else { f64::from(res) / 18.0 };
            let at = usize::try_from(long(e, 10)?).ok()?.checked_mul(2)?;
            let len = usize::try_from(long(e, 14)?).ok()?.checked_mul(2)?;
            let set = word(e, 20)? / 10;
            if first <= last && micas > 0.0 && at.checked_add(len).is_some_and(|end| end <= data.len()) {
                segments.push(Segment { set, first, last, em: micas * dpi / MICAS_PER_INCH, turned: res == 0, at, len });
            }
            i += ENTRY;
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
    /// nearest `em` dots per em that has it.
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
        let sw = |k: usize| word(r, k).map(|w| i32::from(w as i16));
        let (ex, ey, top, left) = (sw(4)?, sw(6)?, sw(8)?, sw(10)?);
        let height = usize::try_from(sw(12)?).unwrap_or(0);
        let width = usize::try_from(sw(14)?).unwrap_or(0);
        let mut g = Glyph { escapement: (f64::from(ex), f64::from(ey)), top, left, height, width, dots: Vec::new() };
        if s.turned {
            let along = [ey, ex].into_iter().find(|e| *e != 0).or_else(|| sw(0).filter(|_| sw(2) == Some(0))).unwrap_or(0);
            g = Glyph { escapement: (f64::from(along), 0.0), top: -(left + sw(14)?), left: top, height: width, width: height, dots: Vec::new() };
        }
        let table = n * RECORD;
        let off = long(d, table + i * 4)?;
        if off == u32::MAX || height == 0 || width == 0 {
            return Some(g);
        }
        let p = table + usize::try_from(off).ok()? * 2;
        let head = word(d, p)?;
        let stride = usize::from(head >> 8) / 2;
        if stride * 8 < width {
            return Some(g);
        }
        let rows = d.get(p + 2..p + 2 + stride * height)?;
        let dot = |x: usize, y: usize| rows[y * stride + x / 8] & (0x80 >> (x % 8)) != 0;
        g.dots = if s.turned {
            (0..width).rev().flat_map(|x| (0..height).map(move |y| dot(x, y))).collect()
        } else {
            (0..height).flat_map(|y| (0..width).map(move |x| dot(x, y))).collect()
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

    /// A font of one "A": `record` its words, `rows` its bitmap, a word each.
    fn font(resolution: u16, record: [i16; 8], rows: &[u16]) -> PrinterFont {
        let mut d = vec![0x10, 0x0c, 0x00, 0x01, 1, b'T'];
        d.resize(24, 0);
        d.extend([0x30, 0x0b, 0x01, 0x00, b'A', b'A']);
        let words = 8 + 2 + 1 + rows.len() as u16;
        for w in [423, resolution, 0, 24, 0, words, 0, 0, 0] {
            d.extend(w.to_be_bytes());
        }
        for w in record {
            d.extend(w.to_be_bytes());
        }
        d.extend([0, 0, 0, 2, 4, rows.len() as u8]);
        rows.iter().for_each(|r| d.extend(r.to_be_bytes()));
        PrinterFont::parse(d.into()).unwrap()
    }

    #[test]
    fn characters_that_lie_on_their_sides_are_stood_up() {
        // An L, 2 wide and 4 high, a dot from the origin.
        let turned = |record| {
            let (g, _) = font(0, record, &[0xf000, 0x8000]).glyph(u16::from(b'A'), 50.0).unwrap();
            assert_eq!((g.width, g.height, g.left, g.top), (2, 4, 1, -4));
            assert_eq!(g.dots, [true, false, true, false, true, false, true, true]);
            g.escapement
        };
        assert_eq!(turned([20, -23643, 0, 3, 1, 0, 2, 4]), (3.0, 0.0), "Arabic");
        assert_eq!(turned([53, 0, 0, 0, 1, 0, 2, 4]), (53.0, 0.0), "Japanese");
        assert_eq!(turned([53, 0, 50, 0, 1, 0, 2, 4]), (50.0, 0.0), "Japanese rules");
        let upright = font(5400, [0, 0, 3, 0, 1, 0, 2, 4], &[0xf000, 0x8000]);
        assert_eq!(upright.codes(), [u16::from(b'A')]);
        assert_eq!(upright.glyph(u16::from(b'A'), 50.0).map(|(g, _)| (g.width, g.top, g.escapement)), Some((4, 1, (3.0, 0.0))));
    }
}
