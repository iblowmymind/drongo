//! The Japanese characters of a plain face.  A document asks for
//! "Xerox/XC1-1-1/Classic" and shows Latin letters and kanji alike; the
//! kanji are in fonts of their own, under the character code version XC1K:
//! `Xerox.XC1K.Classic+Japanese.12Point`, one file a size, or
//! `Xerox.XC1K.Classic`.  Xerox's imager joins the XC1K fonts of a face to
//! the face it finds (ImagerTypefaceExtrasImpl.GeneralXCCreate).

use super::printer_font::{Glyph, PrinterFont};
use std::rc::Rc;

/// The font name of the table of level 1's kanji.  It is Xerox's, so Drongo
/// has none of its own: whoever has the fonts installs it with them.
pub const TABLE: &str = "xerox/xc1k/kanji";
const HEADER: &str = "XC1K kanji";
/// The kanji of level 1.
const LEVEL_1: usize = 2965;

/// Cells in a row of the standard's kanji, and in a set of XC1K's.
const ROW: u16 = 94;
const INTERIM_SET: u16 = 255;

/// Whether a file is the table: a line `XC1K kanji`.
pub fn is_table(file: &[u8]) -> bool {
    file.starts_with(HEADER.as_bytes())
}

/// The table's codes, after its first line: for each kanji of level 1, in
/// the standard's order, the code of it in the XC1K fonts, in hexadecimal.
pub fn level_1(file: &[u8]) -> Option<Vec<u16>> {
    let codes = std::str::from_utf8(file).ok()?.strip_prefix(HEADER)?.split_whitespace();
    let codes: Vec<u16> = codes.take(LEVEL_1 + 1).map(|c| u16::from_str_radix(c, 16).ok()).collect::<Option<_>>()?;
    (codes.len() == LEVEL_1).then_some(codes)
}

/// Why the Japanese fonts do not give a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Absent {
    Missing,
    /// It is a kanji of level 1, and the table is not installed.
    Uncoded,
}

/// The code in an XC1K font of the standard's character `c`.
///
/// The two agree but for the kanji.  XC1K packs those of level 2 (sets
/// 120B to 163B) one after the other from set 74B.  It has those of level 1
/// (60B to 117B) in an order of its own, which no rule gives.
fn interim(c: u16, level_1: Option<&[u16]>) -> Result<u16, Absent> {
    let [set, code] = c.to_be_bytes();
    let (first, table) = match set {
        0x30..=0x4f => (0x30, true),
        0x50..=0x73 => (0x50, false),
        _ => return Ok(c),
    };
    let cell = u16::from(code).checked_sub(0x21).filter(|c| *c < ROW).ok_or(Absent::Missing)?;
    let n = u16::from(set - first) * ROW + cell;
    if table {
        level_1.ok_or(Absent::Uncoded)?.get(usize::from(n)).copied().ok_or(Absent::Missing)
    } else {
        Ok(((n / INTERIM_SET + 0x3c) << 8) | (n % INTERIM_SET))
    }
}

/// Whether the font `key` holds Japanese characters of `face`, a font's
/// name with or without a weight: they come in one weight.
pub fn extends(key: &str, face: &str) -> bool {
    let family = |k: &str| k.rsplit('/').next().and_then(|f| f.split(['-', '+']).next()).unwrap_or("").to_string();
    let Some((_, own)) = key.split_once("/xc1k/") else { return false };
    let family = family(face);
    !family.is_empty() && own.strip_prefix(&family).is_some_and(|rest| rest.is_empty() || rest == "+japanese" || rest.starts_with("+japanese-"))
}

/// The XC1K fonts of a face.
#[derive(Debug)]
pub struct Japanese {
    pub fonts: Vec<Rc<PrinterFont>>,
    /// `level_1`, if the table is installed.
    pub level_1: Option<Vec<u16>>,
}

impl Japanese {
    /// The character `c` of the standard, in the size nearest `em` dots
    /// per em.
    pub fn glyph(&self, c: u16, em: f64) -> Result<(Rc<Glyph>, f64), Absent> {
        let c = interim(c, self.level_1.as_deref())?;
        self.fonts.iter().filter_map(|f| f.glyph(c, em)).min_by(|a, b| (a.1 - em).abs().total_cmp(&(b.1 - em).abs())).ok_or(Absent::Missing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kanji_of_level_2_has_its_place_in_xc1k_counted_out() {
        assert_eq!([0x5021, 0x507e, 0x5121, 0x5263, 0x5264].map(|c| interim(c, None)), [0x3c00, 0x3c5d, 0x3c5e, 0x3cfe, 0x3d00].map(Ok));
        assert_eq!([0x2421, 0x2f21, 0x5020].map(|c| interim(c, None)), [Ok(0x2421), Ok(0x2f21), Err(Absent::Missing)]);
    }

    #[test]
    fn a_kanji_of_level_1_has_the_place_the_installed_table_says() {
        let table = |n: u16| format!("{HEADER}\n{}", (0..n).map(|i| format!("{:04X} ", 0x3000 + i)).collect::<String>());
        let codes = level_1(table(2965).as_bytes()).unwrap();
        assert_eq!([0x3021, 0x3122, 0x4f53, 0x4f54].map(|c| interim(c, Some(&codes))), [Ok(0x3000), Ok(0x3000 + 95), Ok(0x3000 + 2964), Err(Absent::Missing)]);
        assert_eq!(interim(0x3021, None), Err(Absent::Uncoded));
        for wrong in [table(2964), table(2966), table(2965).replace("3001", "3zz1"), String::new()] {
            assert_eq!(level_1(wrong.as_bytes()), None);
        }
    }

    #[test]
    fn a_face_takes_the_xc1k_fonts_of_its_family() {
        for font in ["xerox/xc1k/classic", "xerox/xc1k/classic+japanese-12point"] {
            assert!(extends(font, "xerox/xc1-3-3/classic-bold"), "{font}");
        }
        for font in ["xerox/xc1k/classic+chinese-12point", "xerox/xc1k/modern", "xerox/xc1-3-3/classic", "xerox/xc1k/classic-thin"] {
            assert!(!extends(font, "xerox/xc1-3-3/classic"), "{font}");
        }
    }
}
