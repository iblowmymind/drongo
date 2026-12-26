//! Masters of plain text in one font: what List
//! Manager and VP Spreadsheet print. Places are in micas from the upper left
//! corner.

use super::super::letters::{Letters, DOLLAR};
use super::super::xchar::stands_over;
use super::master::{op, Master, NEWEST};

/// How the paper lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    Upright,
    Lying,
}

pub(crate) struct Plain<'a> {
    pub out: Master,
    pub letters: Letters<'a>,
}

impl<'a> Plain<'a> {
    /// Begins one with a font of this size in micas, a fraction.
    pub fn new(letters: Letters<'a>, (above, below): (i32, i32)) -> Plain<'a> {
        let mut out = Master::new(NEWEST);
        out.op(op::BEGIN);
        out.op(op::LBRACE);
        out.name(&["Xerox", "XC1-1-1", "Modern"]);
        out.op(op::FINDFONT);
        out.ratio(above, below);
        out.ratio(-above, below);
        out.op(op::SCALE2);
        out.op(op::MODIFYFONT);
        out.put(&[0], op::FSET);
        out.op(op::RBRACE);
        Plain { out, letters }
    }

    /// Begins a page this many micas high.
    pub fn page(&mut self, way: Way, height: i32) {
        self.out.op(op::LBRACE);
        self.out.ratio(1, 100_000);
        self.out.op(op::SCALE);
        self.out.op(op::CONCATT);
        match way {
            Way::Upright => self.out.put(&[0, height], op::TRANSLATE),
            Way::Lying => self.out.put(&[90], op::ROTATE),
        }
        self.out.op(op::CONCATT);
        self.out.ratio(1, 1);
        self.out.ratio(-1, 1);
        self.out.op(op::SCALE2);
        self.out.op(op::CONCATT);
        self.out.put(&[25, 0], op::SETCORRECTTOLERANCE);
        self.out.put(&[0], op::SETFONT);
    }

    pub fn end(&mut self) {
        self.out.op(op::RBRACE);
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.out.op(op::END);
        self.out.finish()
    }

    /// Characters printed as others, and those of another set, are strings of
    /// their own, with what is between them even when that is nothing. The
    /// letter behind an accent goes over it.
    pub fn show(&mut self, text: &[u16]) {
        /// The set of the letters that have their accent in them. Each has an
        /// empty string of that set behind it.
        const ACCENTED: u8 = 0xF1;
        /// The one code among the accents that has none.
        const NO_ACCENT: u16 = 0xC9;
        let mut part = Some(Vec::new());
        for &code in text {
            let own = match (printed(code), printed(code).to_be_bytes()) {
                (same, [0, low]) if same == code && code != NO_ACCENT && !stands_over(code) => {
                    part.get_or_insert_default().push(low);
                    continue;
                }
                (_, [0, low]) => vec![low],
                (_, [set, low]) => vec![0xFF, set, low],
            };
            if let Some(part) = part.replace(Vec::new()) {
                self.string(&part);
            }
            self.string(&own);
            if own.starts_with(&[0xFF, ACCENTED]) {
                self.string(&[0xFF, ACCENTED]);
                part = None;
            } else if stands_over(code) {
                self.out.put(&[-self.letters.measure(&[code]).1], op::SETXREL);
            }
        }
        if let Some(part) = part {
            self.string(&part);
        }
    }

    fn string(&mut self, bytes: &[u8]) {
        self.out.string(bytes);
        self.out.op(op::SHOW);
    }
}

/// The character printed for one: a true hyphen for the keyboard's, and a
/// dollar where Xerox's own characters have the sign for any currency.
pub(crate) fn printed(code: u16) -> u16 {
    const HYPHEN: u16 = 0x213E;
    match u8::try_from(code) {
        Ok(b'-') => HYPHEN,
        Ok(b'$') => DOLLAR,
        _ => code,
    }
}
