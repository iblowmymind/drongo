//! Text in the workstation's own font, as the cells of spreadsheets and
//! record files show it: a line, how much of a text it has, and where each
//! character stands.

use super::accent::{self, Both, Letter, Places};
use super::breaks::begins_no_line;
use super::layout::SPACE;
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
fn over(widths: impl Iterator<Item = i32>, room: i32) -> Option<usize> {
    let mut end = 0;
    widths.enumerate().find_map(|(at, width)| {
        end += width;
        (end > room).then_some(at)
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

/// A character, or a letter with its accents: where it ends in its text, its
/// pixels and micas, and its pictures, each with its place across and down and
/// the character it reads as.
struct Piece<'a> {
    end: usize,
    width: Both,
    glyphs: Vec<(i32, i32, char, Glyph<'a>)>,
}

/// The characters that are begun in a place, each with where it begins on the
/// baseline.
pub struct Placed<'a> {
    pub glyphs: Vec<(i32, i32, char, Glyph<'a>)>,
    /// How many of them are shown, and where the last one ends.
    pub shown: usize,
    pub end: i32,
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
        self.pieces(text).iter().fold((0, 0), |(width, micas), piece| (width + piece.width[0], micas + piece.width[1]))
    }

    /// The character a text begins with, or the letter with all its accents,
    /// where they go and how many codes they are.
    pub fn first(self, text: &[u16]) -> Option<(Letter, Places, usize)> {
        let face = self.face?;
        let &code = text.first()?;
        let (letter, count) = accent::letter(text, face).unwrap_or((Letter { code, accents: [0; 3] }, 1));
        let width = |code| self.glyph(code).map_or([0; 2], |glyph| [glyph.width, glyph.mica]);
        let [own, micas] = width(letter.code);
        let room = match text {
            // An accent alone keeps its space on the screen.
            [_, SPACE, ..] if stands_over(letter.code) => own + width(SPACE)[0],
            // A letter with its accent in it takes as much room as its picture.
            _ if count > 1 && letter.accents[0] == 0 => self.glyph(letter.code).map_or(0, |glyph| glyph.columns().len() as i32),
            _ => own,
        };
        Some((letter, self.fonts.accents.place(face, letter, [room, micas], width), count))
    }

    /// Each character, and each letter together with its accents.
    fn pieces(self, text: &[u16]) -> Vec<Piece<'a>> {
        let read = |c: Option<char>| c.unwrap_or(char::REPLACEMENT_CHARACTER);
        let mut pieces = Vec::new();
        let mut begin = 0;
        while let Some((letter, places, count)) = self.first(&text[begin..]) {
            begin += count;
            let accents = letter.accents.into_iter().zip(places.accents).filter_map(|(code, [across, down])| Some((across[0], down[0], read(accent::parts(code).find_map(unicode::accent)), self.glyph(code)?)));
            let own = self.glyph(letter.code).map(|glyph| (places.letter[0], 0, read(unicode::character(letter.code)), glyph));
            pieces.push(Piece { end: begin, width: places.width, glyphs: own.into_iter().chain(accents).collect() });
        }
        pieces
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
        let pieces = self.pieces(text);
        let Some(over) = over(pieces.iter().map(|piece| piece.width[0]), room) else { return Fitting { shown: text.len(), begun: text.len() } };
        // Where a letter with accents begins, and where the piece before it.
        let begins = |piece: usize| piece.checked_sub(1).map_or(0, |before| pieces[before].end);
        let (over, before) = (begins(over), begins(over.saturating_sub(1)));
        let shown = match word(text, over) {
            Some(shown) => shown,
            None if begins_no_line(text[over]) => return Fitting { shown: before, begun: over },
            None => over,
        };
        Fitting { shown, begun: shown }
    }

    /// The micas that each character is counted with when a text is cut or
    /// divided for paper. Hyphens and accents count for nothing.
    fn counts(self, text: &[u16]) -> Vec<i32> {
        text.iter().map(|&code| if code == u16::from(b'-') || stands_over(code) { 0 } else { self.measure(&[code]).1 }).collect()
    }

    /// How many characters of a text go on one printed line of a record file:
    /// of those that fit on the screen, those that also fit with their widths
    /// on paper, where the space behind a word has to fit too.
    pub fn dividing(self, text: &[u16], pixels: i32, micas: i32) -> usize {
        let text = &text[..self.fitting(text, pixels).shown];
        match over(self.counts(text).into_iter(), micas) {
            None => text.len(),
            Some(over) => over.checked_sub(1).and_then(|last| word(text, last)).unwrap_or(over),
        }
    }

    /// How many characters are printed in this many micas: of those that fit
    /// on the screen, those that also fit with their widths on paper.
    pub fn fitting_paper(self, text: &[u16], room: i32) -> usize {
        let pixels = room * POINTS / MICAS;
        let text = &text[..self.fitting(text, pixels).shown];
        if self.counts(text).iter().sum::<i32>() <= room {
            return text.len();
        }
        let Some(over) = over(self.counts(text).into_iter(), micas(pixels)) else { return text.len() };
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

    pub fn place(self, text: &[u16], place: Area, side: Side) -> Placed<'a> {
        let space = (place.width - self.measure(text).0).max(0);
        let mut x = place.x
            + match side {
                Side::Left => 0,
                Side::Middle => space / 2,
                Side::Right => space,
            };
        let baseline = place.y + self.glyph(u16::from(b'A')).map_or(0, |a| a.ascent);
        let fits = self.fitting(text, place.width);
        let mut placed = Placed { glyphs: Vec::new(), shown: 0, end: x };
        for piece in self.pieces(text).into_iter().take_while(|piece| piece.end <= fits.begun) {
            placed.glyphs.extend(piece.glyphs.iter().map(|&(across, down, c, glyph)| (x + across, baseline + down, c, glyph)));
            x += piece.width[0];
            if piece.end <= fits.shown {
                (placed.shown, placed.end) = (placed.glyphs.len(), x);
            }
        }
        placed
    }

    /// The characters shown in a place, as a line that can be read.
    pub fn line(self, text: &[u16], place: Area, side: Side) -> Option<reading::Line> {
        let Placed { glyphs: mut placed, shown, .. } = self.place(text, place, side);
        placed.truncate(shown);
        let (&(begin, baseline, ..), size) = (placed.first()?, self.face?.size);
        let (text, ends) = placed.iter().map(|&(x, _, c, glyph)| (c, (x + glyph.width - begin) as f32)).unzip();
        Some(reading::Line { at: (begin as f32, baseline as f32), toward: (1.0, 0.0), size: size.into(), text, ends })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::made;

    const ACUTE: u16 = 0xC2;
    const CEDILLA: u16 = 0xCB;

    fn fonts(font: &[u8]) -> ScreenFonts {
        let mut fonts = ScreenFonts::default();
        fonts.add(font).unwrap();
        fonts
    }

    #[test]
    fn a_letter_takes_no_more_room_however_many_accents_it_has() {
        let fonts = fonts(&made::system(10));
        let letters = Letters::new(&fonts);
        let w = u16::from(b'w');
        assert_eq!(letters.measure(&[ACUTE, w]), letters.measure(&[w]));
        assert_eq!(letters.measure(&[ACUTE, CEDILLA, ACUTE, w]), letters.measure(&[w]));
        // One without a letter behind it stands for itself.
        assert_eq!(letters.measure(&[w, ACUTE]).0, 20);
        // Before a space it is shown without one on paper alone.
        assert_eq!(letters.measure(&[ACUTE, SPACE]), (20, letters.measure(&[ACUTE]).1));
        assert_eq!(letters.fitting(&[w, CEDILLA, ACUTE, w], 19).shown, 1);
    }

    #[test]
    fn an_accent_stands_where_its_font_wants_it() {
        let mut fonts = fonts(&made::system(10));
        // Half a letter further to the right and a whole one higher.
        fonts.accents = crate::accent::tests::tables(&[0xC1, 0, 0, 0, 0, 0xC2, 0, 1024, 0, 0], &[0x77, 0x0101, 512, 0]);
        let placed = Letters::new(&fonts).place(&[ACUTE, u16::from(b'w')], Area { x: 0, y: 0, width: 50, height: 20 }, Side::Left);
        assert_eq!(placed.glyphs.iter().map(|&(x, y, c, _)| (x, y, c)).collect::<Vec<_>>(), [(0, 1, 'w'), (5, -9, '\u{301}')]);
        assert_eq!((placed.shown, placed.end), (2, 10));
    }

    #[test]
    fn a_letter_with_its_accent_in_it_is_as_wide_as_its_picture() {
        // The A and, in the set of letters with accents, the I with a tilde reach out at both sides.
        let mut font = made::with_sets(1, &[0, 0xF1], 10, 300);
        let space = font.windows(6).position(|w| w == [0, 2, 0, 1, 0, 1]).unwrap();
        font[space + 2 * usize::from(b'A' - b' ')] = 0xC0;
        let fonts = fonts(&made::of_the_workstation(font));
        let letters = Letters::new(&fonts);
        assert_eq!(letters.measure(&[0xC4, u16::from(b'I')]).0, 12);
        assert_eq!(letters.measure(&[u16::from(b'A')]).0, 10);
    }
}
