//! Masters of plain text in one font: what List
//! Manager and VP Spreadsheet print. Places are in micas from the upper left
//! corner.

use super::super::accent::{self, Letter, Places};
use super::super::letters::{Letters, DOLLAR};
use super::super::screen_font::Face;
use super::super::xchar::stands_over;
use super::master::{op, Master, NEWEST};
use super::typeface;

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
    pub fn new(letters: Letters<'a>, size: (i32, i32)) -> Plain<'a> {
        Plain::with(letters, size, &[])
    }

    /// Begins one with other fonts too, which are numbered from 1 on.
    pub fn with(letters: Letters<'a>, size: (i32, i32), others: &[Face]) -> Plain<'a> {
        /// The micas and the points of an inch.
        const MICAS: i32 = 2540;
        const POINTS: i32 = 72;
        let mut out = Master::new(NEWEST);
        out.op(op::BEGIN);
        out.op(op::LBRACE);
        let own = [(("XC1-1-1", String::from("Modern")), size)];
        let others = others.iter().map(|&face| (typeface::name(face), (i32::from(face.size) * MICAS, POINTS)));
        for (number, ((library, name), (above, below))) in (0..).zip(own.into_iter().chain(others)) {
            out.name(&["Xerox", library, &name]);
            out.op(op::FINDFONT);
            out.ratio(above, below);
            out.ratio(-above, below);
            out.op(op::SCALE2);
            out.op(op::MODIFYFONT);
            out.put(&[number], op::FSET);
        }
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
    /// their own, with what is between them even when that is nothing. A letter
    /// with accents begins a string too, and an accent without a letter has
    /// the next one over it.
    pub fn show(&mut self, text: &[u16]) {
        /// The set of the letters that have their accent in them, and how a
        /// string changes to it and back. What is behind each of them begins
        /// in it.
        const ACCENTED: [u8; 2] = [0xFF, 0xF1];
        const PLAIN: [u8; 2] = [0xFF, 0];
        /// The one code among the accents that has none.
        const NO_ACCENT: u16 = 0xC9;
        // Nothing at first, and behind a letter with accents.
        let mut part: Option<Vec<u8>> = None;
        let mut rest = text;
        while let Some(&first) = rest.first() {
            let (code, count) = match self.letters.first(rest) {
                Some((letter, places, count)) if !places.accents.is_empty() => {
                    if let Some(part) = part.take() {
                        self.string(&part);
                    }
                    self.accented(letter, &places);
                    rest = &rest[count..];
                    continue;
                }
                Some((Letter { code, .. }, _, count)) => (code, count),
                None => (first, 1),
            };
            // Two accents with no letter behind them are one character too.
            let double = self.letters.face.zip(rest.get(1)).and_then(|(face, &next)| accent::double(code, next, face));
            let (code, count) = double.map_or((code, count), |double| (double, 2));
            rest = &rest[count..];
            let own = match (printed(code), code.to_be_bytes()) {
                (same, [0, low]) if same == code && code != NO_ACCENT && !stands_over(code) => {
                    let part = part.get_or_insert_default();
                    if part[..] == ACCENTED {
                        part.extend(PLAIN);
                    }
                    part.push(low);
                    continue;
                }
                (printed, _) => coded(printed),
            };
            self.string(&part.take().unwrap_or_default());
            self.string(&own);
            part = Some(if own.starts_with(&ACCENTED) { ACCENTED.to_vec() } else { Vec::new() });
            if stands_over(code) && count == 1 || double.is_some() {
                self.go_on(-self.letters.measure(&[code]).1, 0);
            }
        }
        self.string(&part.unwrap_or_default());
    }

    /// A letter and then its accents.
    fn accented(&mut self, letter: Letter, places: &Places) {
        let letters = self.letters;
        let (mut x, mut y) = (0, 0);
        let accents = letter.accents.into_iter().zip(places.accents.iter().map(|[across, down]| [across[1], down[1]]));
        for (code, [across, down]) in std::iter::once((letter.code, [places.letter[1], 0])).chain(accents) {
            self.go_on(across - x, down - y);
            self.string(&coded(code));
            (x, y) = (across + letters.measure(&[code]).1, down);
        }
        self.go_on(places.width[1] - x, -y);
    }

    fn go_on(&mut self, x: i32, y: i32) {
        match (x, y) {
            (0, 0) => {}
            (x, 0) => self.out.put(&[x], op::SETXREL),
            (0, y) => self.out.put(&[y], op::SETYREL),
            (x, y) => self.out.put(&[x, y], op::SETXYREL),
        }
    }

    fn string(&mut self, bytes: &[u8]) {
        self.out.string(bytes);
        self.out.op(op::SHOW);
    }
}

/// A character in a string, with its set unless that is the first.
fn coded(code: u16) -> Vec<u8> {
    match code.to_be_bytes() {
        [0, low] => vec![low],
        [set, low] => vec![0xFF, set, low],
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
