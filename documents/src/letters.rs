//! Text in the workstation's own font, as the cells of spreadsheets and
//! record files show it: a line, how much of a text it has, and where each
//! character stands.

use super::breaks::begins_no_line;
use super::screen_font::{Face, Glyph, ScreenFonts};
use super::stroke::Area;
use super::xchar::stands_over;
use super::{reading, unicode};

/// Xerox's sign for any currency, which a keyboard's dollar is in ASCII, and
/// the dollar that is shown for it.
pub const CURRENCY: u16 = 0x24;
pub const DOLLAR: u16 = 0xA4;

/// The micas and the printer's points in a hundred inches. The screen shows
/// one of these points as a pixel.
const MICAS: i32 = 254_000;
const POINTS: i32 = 7227;

pub fn pixels(micas: i32) -> i32 {
    (micas * POINTS + MICAS / 2) / MICAS
}

pub fn micas(pixels: i32) -> i32 {
    (pixels * MICAS + POINTS / 2) / POINTS
}

/// The first character that ends beyond the room there is.
pub fn over(text: &[u16], room: i32, width: impl Fn(u16) -> i32) -> Option<usize> {
    let mut end = 0;
    (0..text.len()).find(|&at| {
        end += if over_letter(text, at) { 0 } else { width(text[at]) };
        end > room
    })
}

/// Whether the character there is an accent over a letter behind it.
pub fn over_letter(text: &[u16], at: usize) -> bool {
    stands_over(text[at]) && text[at..].iter().find(|&&code| !stands_over(code)).is_some_and(|&code| u8::try_from(code).is_ok_and(|c| c.is_ascii_alphabetic()))
}

/// How much of a line is shown when a word before the one that is over its
/// end can be its last. A space may stand beyond the edge.
pub fn word(text: &[u16], over: usize) -> Option<usize> {
    text[..=over].iter().rposition(|&code| code == u16::from(b' ')).map(|space| space + 1)
}

/// What begins a new line in a text.
const NEW: [u16; 2] = [0x0D, 0x1D];

/// A text in lines. `fits` is how much of a text one has.
pub fn lines(text: &[u16], fits: impl Fn(&[u16]) -> usize) -> Vec<Vec<u16>> {
    let mut lines = Vec::new();
    for mut paragraph in text.split(|code| NEW.contains(code)) {
        loop {
            let (line, rest) = paragraph.split_at(fits(paragraph).max(1).min(paragraph.len()));
            lines.push(line.to_vec());
            if rest.is_empty() {
                break;
            }
            paragraph = rest;
        }
    }
    lines
}

/// How many characters of a text are on its line, and how many the screen
/// begins: of the last ones it shows what reaches back into the others.
pub struct Fitting {
    pub shown: usize,
    pub begun: usize,
}

/// Where in its box a text stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

/// The font of the workstation's own words.
#[derive(Clone, Copy)]
pub struct Letters<'a> {
    fonts: &'a ScreenFonts,
    pub face: Option<Face>,
}

impl<'a> Letters<'a> {
    pub fn new(fonts: &'a ScreenFonts) -> Letters<'a> {
        Letters { fonts, face: fonts.system() }
    }

    fn glyph(self, code: u16) -> Option<Glyph<'a>> {
        self.fonts.glyph(self.face?, if code == CURRENCY { DOLLAR } else { code })
    }

    /// The pixels from one line to the next where the font alone decides, and
    /// how many of them are below the baseline.
    pub fn line_height(self) -> (i32, i32) {
        self.face.map_or((0, 0), |face| self.fonts.line_height(face))
    }

    /// The pixels a text takes on the screen and the micas on paper.
    pub fn measure(self, text: &[u16]) -> (i32, i32) {
        let glyphs = text.iter().enumerate().filter(|&(at, _)| !over_letter(text, at)).filter_map(|(_, &code)| self.glyph(code));
        glyphs.fold((0, 0), |(width, micas), glyph| (width + glyph.width, micas + glyph.mica))
    }

    /// The place of a line of text by where its baseline begins, as wide as
    /// the text.
    pub fn at(self, text: &[u16], (x, baseline): (i32, i32)) -> Area {
        let (height, _) = self.line_height();
        Area { x, y: baseline - self.glyph(u16::from(b'A')).map_or(0, |a| a.ascent), width: self.measure(text).0 + 1, height }
    }

    /// How many characters of a text a line on the screen has, this many
    /// pixels wide. What doesn't fit goes to a next line, which nobody sees,
    /// together with the rest of its word.
    pub fn fitting(self, text: &[u16], room: i32) -> Fitting {
        let Some(over) = over(text, room, |code| self.measure(&[code]).0) else { return Fitting { shown: text.len(), begun: text.len() } };
        let shown = match word(text, over) {
            Some(shown) => shown,
            None if begins_no_line(text[over]) => return Fitting { shown: over.saturating_sub(1), begun: over },
            // An accent stays with its letter.
            None if over > 0 && stands_over(text[over - 1]) => over - 1,
            None => over,
        };
        Fitting { shown, begun: shown }
    }

    /// The micas that one character is counted with when a text is cut or
    /// divided for paper. Hyphens and accents count for nothing.
    fn counted(self, code: u16) -> i32 {
        if code == u16::from(b'-') || stands_over(code) { 0 } else { self.measure(&[code]).1 }
    }

    /// How many characters of a text go on one line of this many micas. The
    /// space behind a word has to fit too, unlike on the screen.
    pub fn dividing(self, text: &[u16], room: i32) -> usize {
        match over(text, room, |code| self.counted(code)) {
            None => text.len(),
            Some(over) => over.checked_sub(1).and_then(|last| word(text, last)).unwrap_or(over),
        }
    }

    /// How many characters are printed in this many micas: of those that fit
    /// on the screen, those that also fit with their widths on paper.
    pub fn fitting_paper(self, text: &[u16], room: i32) -> usize {
        let pixels = room * POINTS / MICAS;
        let text = &text[..self.fitting(text, pixels).shown];
        let width = |code| self.counted(code);
        if text.iter().map(|&code| width(code)).sum::<i32>() <= room {
            return text.len();
        }
        let Some(over) = over(text, micas(pixels), width) else { return text.len() };
        let before = |back| over.checked_sub(back).map(|at| text[at]);
        if over > 0 && over_letter(text, over - 1) {
            return over - 1;
        }
        match word(text, over) {
            Some(shown) => shown,
            None if !(begins_no_line(text[over]) || text[over] == CURRENCY) || before(1).is_some_and(stands_over) => over,
            None if before(1).is_some_and(|code| code != u16::from(b'-') && begins_no_line(code)) => over.saturating_sub(2),
            None => over.saturating_sub(1),
        }
    }

    /// The characters that are begun in a place, each with where it begins on
    /// the baseline, and how many of them are shown.
    pub fn place(self, text: &[u16], place: Area, side: Side) -> (Vec<(i32, i32, u16, Glyph<'a>)>, usize) {
        let space = (place.width - self.measure(text).0).max(0);
        let mut x = place.x
            + match side {
                Side::Left => 0,
                Side::Middle => space / 2,
                Side::Right => space,
            };
        let baseline = place.y + self.glyph(u16::from(b'A')).map_or(0, |a| a.ascent);
        let glyphs: Vec<_> = text.iter().filter_map(|&code| Some((code, self.glyph(code)?))).collect();
        let codes: Vec<u16> = glyphs.iter().map(|&(code, _)| code).collect();
        let fits = self.fitting(&codes, place.width);
        let mut placed = Vec::new();
        for (at, &(code, glyph)) in glyphs.iter().take(fits.begun).enumerate() {
            if over_letter(&codes, at) {
                let letter = glyphs[at..].iter().find(|(code, _)| !stands_over(*code)).map_or(0, |(_, letter)| letter.width);
                placed.push((x + (letter - glyph.width) / 2, baseline, code, glyph));
            } else {
                placed.push((x, baseline, code, glyph));
                x += glyph.width;
            }
        }
        (placed, fits.shown)
    }
    /// The characters shown in a place, as a line that can be read.
    pub fn line(self, text: &[u16], place: Area, side: Side) -> Option<reading::Line> {
        let (mut placed, shown) = self.place(text, place, side);
        placed.truncate(shown);
        let (&(begin, baseline, ..), size) = (placed.first()?, self.face?.size);
        let (text, ends) = placed.iter().map(|&(x, _, code, glyph)| (unicode::character(code).unwrap_or(char::REPLACEMENT_CHARACTER), (x + glyph.width - begin) as f32)).unzip();
        Some(reading::Line { at: (begin as f32, baseline as f32), toward: (1.0, 0.0), size: size.into(), text, ends })
    }
}
