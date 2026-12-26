//! What a spreadsheet's window shows: the letters and numbers of its
//! columns and rows, and the cells.

use super::super::draw::Picture;
use super::super::screen_font::{Face, Glyph, ScreenFonts};
use super::super::reading;
use super::super::stroke::Area;
use super::super::breaks::begins_no_line;
use super::super::text::BLACK;
use super::super::xchar::{accented, stands_over};
use super::super::{unicode, DocumentError, Result, Size, LARGEST};
use super::decimal::{Decimal, DIGITS};
use super::formula::Expression;
use super::{Cell, Content, Digits, Line, LineStyle, Name, Position, Rounding, Sheet, Value};

/// The height of a row, and of the bar with the columns' letters.
const ROW: i32 = 18;
/// The width of the bar with the rows' numbers.
const NUMBERS: i32 = 30;
/// The pixels above the letters of a line.
const LEAD: i32 = 3;
/// The pixels left free at each side of a cell.
const MARGIN: i32 = 2;
/// Xerox's sign for any currency, which a keyboard's dollar is in ASCII, and
/// the dollar that is shown for it.
const CURRENCY: u16 = 0x24;
pub(super) const DOLLAR: u16 = 0xA4;
/// What a deleted character left behind on paper tape: it shows nothing.
const DELETED: u16 = 0x7F;
/// The most characters a number is shown with.
const LONGEST: usize = 255;
/// How far beyond the last cell in use the sheet is shown.
const COLUMNS: u16 = 6;
const ROWS: u16 = 20;

pub(super) fn codes(text: &str) -> Vec<u16> {
    text.bytes().map(u16::from).collect()
}

/// The micas and the printer's points in a hundred inches. The screen shows
/// one of these points as a pixel.
const MICAS: i32 = 254_000;
const POINTS: i32 = 7227;

fn pixels(micas: i32) -> i32 {
    (micas * POINTS + MICAS / 2) / MICAS
}

fn micas(pixels: i32) -> i32 {
    (pixels * MICAS + POINTS / 2) / POINTS
}

impl Sheet {
    /// The last row and column shown.
    fn end(&self) -> (u16, u16) {
        let used = self.cells.keys().chain(self.lines.keys().map(|(name, _)| name));
        used.fold((ROWS, COLUMNS), |(row, column), name| (row.max(name.row), column.max(name.column)))
    }

    /// Where the columns begin, and where the last one ends.
    pub(super) fn columns(&self) -> Vec<i32> {
        let mut at = 0;
        let mut edges = vec![0];
        for column in 1..=self.end().1 {
            at += pixels(self.width(column));
            edges.push(at);
        }
        edges
    }

    pub fn size(&self) -> Size {
        let width = self.columns().last().map_or(0, |end| end + 1);
        Size { width: NUMBERS + width, height: ROW + i32::from(self.end().0) * ROW + 1 }
    }

    /// The whole sheet, as its window shows it when it is large enough.
    pub fn draw(&self, fonts: &ScreenFonts) -> Result<Picture> {
        let size = self.size();
        if size.width > LARGEST || size.height > LARGEST {
            return Err(DocumentError::TooLarge);
        }
        let columns = self.columns();
        let Size { width, height } = size;
        let mut page = Page { picture: Picture::new(size), letters: Letters::new(fonts) };
        page.picture.fill(Area { x: 0, y: ROW - 1, width, height: 1 }, BLACK);
        page.picture.fill(Area { x: 0, y: 0, width, height: 1 }, BLACK);
        page.picture.fill(Area { x: 0, y: 0, width: 1, height }, BLACK);
        page.picture.fill(Area { x: NUMBERS - 1, y: 0, width: 1, height }, BLACK);
        for edge in &columns {
            page.picture.fill(Area { x: NUMBERS + edge, y: 0, width: 1, height }, BLACK);
        }
        for row in 0..=i32::from(self.end().0) {
            page.picture.fill(Area { x: 0, y: ROW + row * ROW, width, height: 1 }, BLACK);
        }
        for (column, edges) in (0u8..).zip(columns.windows(2)) {
            let letters = [column / 26, column % 26 + 1].into_iter().filter(|&n| n > 0).map(|n| u16::from(b'A' - 1 + n)).collect::<Vec<_>>();
            page.text(&letters, Area { x: NUMBERS + edges[0], y: 0, width: edges[1] - edges[0], height: ROW }, Side::Middle);
        }
        for row in 1..=i32::from(self.end().0) {
            page.text(&codes(&row.to_string()), Area { x: 0, y: row * ROW, width: NUMBERS, height: ROW }, Side::Middle);
        }
        // The mark of the half that is worked in, when a window is split.
        page.text(&codes("*"), Area { x: 0, y: 0, width: NUMBERS, height: ROW }, Side::Middle);
        for (text, place, side) in self.contents(page.letters) {
            page.text(&text, place, side);
        }
        for ((name, lower), line) in &self.lines {
            page.line(*line, *lower, *name, &columns);
        }
        Ok(page.picture)
    }

    /// What each cell shows, where, and at which side of that place.
    fn contents<'a>(&'a self, letters: Letters<'a>) -> impl Iterator<Item = (Vec<u16>, Area, Side)> + 'a {
        let columns = self.columns();
        self.cells.iter().map(move |(name, cell)| {
            let column = usize::from(name.column);
            let x = NUMBERS + columns[column - 1] + MARGIN;
            let width = columns[column] - columns[column - 1] - 2 * MARGIN;
            let place = Area { x, y: i32::from(name.row) * ROW, width, height: ROW };
            let text = cell.shown();
            let too_wide = cell.formula().is_some() && !cell.graph && letters.too_wide(&text, &text, self.width(name.column));
            (if too_wide { codes(">>") } else { text }, place, cell.side())
        })
    }

    /// The text of the cells, where `draw` shows it.
    pub fn text(&self, fonts: &ScreenFonts) -> Vec<reading::Line> {
        let letters = Letters::new(fonts);
        let cells = self.contents(letters).filter_map(|(text, place, side)| {
            let (mut placed, shown) = letters.place(&text, place, side);
            placed.truncate(shown);
            let (&(begin, baseline, ..), size) = (placed.first()?, letters.face?.size);
            let (text, ends) = placed.iter().map(|&(x, _, code, glyph)| (unicode::character(code).unwrap_or(char::REPLACEMENT_CHARACTER), (x + glyph.width - begin) as f32)).unzip();
            Some(reading::Line { at: (begin as f32, baseline as f32), toward: (1.0, 0.0), size: size.into(), text, ends })
        });
        let mut left = reading::MOST;
        cells.take_while(|line| {
            let fits = line.ends.len() <= left;
            left = left.saturating_sub(line.ends.len());
            fits
        }).collect()
    }
}

/// The first character that ends beyond the room there is.
fn over(text: &[u16], room: i32, width: impl Fn(u16) -> i32) -> Option<usize> {
    let mut end = 0;
    (0..text.len()).find(|&at| {
        end += if over_letter(text, at) { 0 } else { width(text[at]) };
        end > room
    })
}

/// Whether the character there is an accent over a letter behind it.
fn over_letter(text: &[u16], at: usize) -> bool {
    stands_over(text[at]) && text[at..].iter().find(|&&code| !stands_over(code)).is_some_and(|&code| u8::try_from(code).is_ok_and(|c| c.is_ascii_alphabetic()))
}

/// How much of a line is shown when a word before the one that is over its
/// end can be its last. A space may stand beyond the edge.
fn word(text: &[u16], over: usize) -> Option<usize> {
    text[..=over].iter().rposition(|&code| code == u16::from(b' ')).map(|space| space + 1)
}

/// How many characters of a text are on its line, and how many the screen
/// begins: of the last ones it shows what reaches back into the others.
struct Fitting {
    shown: usize,
    begun: usize,
}

/// Where in its box a text stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Left,
    Middle,
    Right,
}

/// The font all of a sheet is shown in.
#[derive(Clone, Copy)]
pub(super) struct Letters<'a> {
    fonts: &'a ScreenFonts,
    face: Option<Face>,
}

impl<'a> Letters<'a> {
    pub(super) fn new(fonts: &'a ScreenFonts) -> Letters<'a> {
        Letters { fonts, face: fonts.system() }
    }

    fn glyph(self, code: u16) -> Option<Glyph<'a>> {
        self.fonts.glyph(self.face?, if code == CURRENCY { DOLLAR } else { code })
    }

    /// The pixels a text takes on the screen and the micas on paper.
    pub(super) fn measure(self, text: &[u16]) -> (i32, i32) {
        let glyphs = text.iter().enumerate().filter(|&(at, _)| !over_letter(text, at)).filter_map(|(_, &code)| self.glyph(code));
        glyphs.fold((0, 0), |(width, micas), glyph| (width + glyph.width, micas + glyph.mica))
    }

    /// Whether a number doesn't fit in its column, on the screen or on paper.
    /// `printed` is what is printed for `text`.
    pub(super) fn too_wide(self, text: &[u16], printed: &[u16], column: i32) -> bool {
        let (screen, paper) = (self.measure(text).0, self.measure(printed).1);
        column < paper.max(micas(screen)) + 2 * micas(MARGIN)
    }

    /// How many characters of a text a line on the screen has, this many
    /// pixels wide. What doesn't fit goes to a next line, which nobody sees,
    /// together with the rest of its word.
    fn fitting(self, text: &[u16], room: i32) -> Fitting {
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

    /// How many characters are printed in this many micas: of those that fit
    /// on the screen, those that also fit with their widths on paper, where
    /// hyphens and accents count for nothing.
    pub(super) fn fitting_paper(self, text: &[u16], room: i32) -> usize {
        let pixels = room * POINTS / MICAS;
        let text = &text[..self.fitting(text, pixels).shown];
        let width = |code| if code == u16::from(b'-') || stands_over(code) { 0 } else { self.measure(&[code]).1 };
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
    fn place(self, text: &[u16], place: Area, side: Side) -> (Vec<(i32, i32, u16, Glyph<'a>)>, usize) {
        let space = (place.width - self.measure(text).0).max(0);
        let mut x = place.x
            + match side {
                Side::Left => 0,
                Side::Middle => space / 2,
                Side::Right => space,
            };
        let baseline = place.y + LEAD + self.glyph(u16::from(b'A')).map_or(0, |a| a.ascent);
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
}

struct Page<'a> {
    picture: Picture,
    letters: Letters<'a>,
}

impl Page<'_> {
    fn text(&mut self, text: &[u16], place: Area, side: Side) {
        let (placed, shown) = self.letters.place(text, place, side);
        // Nothing goes on behind the last character shown.
        let end = shown.checked_sub(1).map_or(place.x, |last| placed[last].0 + placed[last].3.width);
        for (x, baseline, _, glyph) in placed {
            for row in 0..glyph.height {
                for column in glyph.columns().filter(|&column| x + column < end && glyph.black(column, row)) {
                    self.picture.set(x + column, baseline - glyph.ascent + row, BLACK);
                }
            }
        }
    }

    fn line(&mut self, line: Line, lower: bool, name: Name, columns: &[i32]) {
        let Some(style) = line.style else { return };
        let thickness = i32::from(line.width);
        let size = usize::from(line.width.saturating_sub(1) / 2);
        let dashes: &[i32] = match style {
            LineStyle::Solid | LineStyle::Double => &[100, 0],
            LineStyle::Dashed => [&[4, 2], &[6, 3], &[8, 4]][size],
            LineStyle::Dotted => [&[1, 1], &[2, 2], &[3, 3]][size],
            // The next one begins as this one ends.
            LineStyle::DashedAndDotted => [&[5, 2, 2, 2, 5, 0], &[6, 3, 3, 3, 6, 0], &[7, 4, 4, 4, 7, 0]][size],
        };
        let offsets = match (style, line.width) {
            (LineStyle::Double, width) => [-1 - i32::from(width / 2) * 2, 1 + i32::from(width % 2)].map(Some),
            (_, width) => [Some(1 - i32::from(width / 2)), None],
        };
        let column = usize::from(name.column);
        let start = NUMBERS + if column == 0 { 0 } else { columns[column - 1] };
        let (x, y) = (NUMBERS + columns[column], ROW + i32::from(name.row) * ROW);
        let whole = if lower { Area { x: start, y, width: x - start, height: 0 } } else { Area { x, y: y - ROW, width: 0, height: ROW } };
        for offset in offsets.into_iter().flatten() {
            let (mut along, end) = (1, whole.width.max(whole.height) + 2);
            for (at, dash) in dashes.iter().cycle().enumerate() {
                if along >= end {
                    break;
                }
                let len = (*dash).min(end - along);
                if at % 2 == 0 {
                    let area = if lower {
                        Area { x: start + along, y: y + offset, width: len, height: thickness }
                    } else {
                        Area { x: x + offset, y: whole.y + along, width: thickness, height: len }
                    };
                    self.picture.fill(area, BLACK);
                }
                along += dash;
            }
        }
    }
}

impl Cell {
    pub(super) fn side(&self) -> Side {
        match (self.position, self.formula()) {
            (Position::Left, _) | (Position::Usual, None) => Side::Left,
            (Position::Usual, Some(_)) if self.graph => Side::Left,
            (Position::Right, _) | (Position::Usual, Some(_)) => Side::Right,
            (Position::Center, _) => Side::Middle,
        }
    }

    /// The text the sheet shows for the cell.
    pub(super) fn shown(&self) -> Vec<u16> {
        let text = match &self.content {
            Content::Empty => return Vec::new(),
            // One quote before it says that it is a text.
            Content::Text(text) => text.strip_prefix(&[u16::from(b'"')]).unwrap_or(text).to_vec(),
            Content::Formula(Expression::NotAvailable) => codes("NA"),
            Content::Formula(_) if self.graph => self.stars(),
            Content::Formula(_) => {
                let text = codes(&self.value.text(self.digits));
                if self.commas { with_commas(text) } else { text }
            }
        };
        let mut shown: Vec<u16> = Vec::new();
        for &code in [&self.before, &text, &self.after].into_iter().flatten().filter(|&&code| code != DELETED) {
            match shown.last_mut().and_then(|last| Some((accented(*last, code)?, last))) {
                Some((one, last)) => *last = one,
                None => shown.push(code),
            }
        }
        shown
    }

    fn stars(&self) -> Vec<u16> {
        match self.value {
            Value::Number(number) => match number.nearest() {
                Some(count) => vec![u16::from(b'*'); usize::try_from(count).unwrap_or(0).min(LONGEST - 1)],
                // A space and more arrows than any cell can show.
                None => codes(" "),
            },
            value => codes(&value.text(Digits::All)),
        }
    }
}

/// Puts a comma before every third digit from the point.
fn with_commas(text: Vec<u16>) -> Vec<u16> {
    let point = text.iter().position(|&c| c == u16::from(b'.')).unwrap_or(text.len());
    let mut result = Vec::new();
    for (at, &c) in text.iter().enumerate() {
        result.push(c);
        if at + 3 < point + 1 && (point - at) % 3 == 1 && point - at > 1 {
            result.push(u16::from(b','));
        }
    }
    result
}

impl Value {
    fn text(self, digits: Digits) -> String {
        match (self, digits) {
            (Value::Number(number), Digits::All) => number.in_full(),
            (Value::Number(number), Digits::Decimals(decimals, rounding)) => number.with_decimals(decimals, rounding),
            (Value::Truth(true), _) => "TRUE".into(),
            (Value::Truth(false), _) => " FALSE".into(),
            (Value::Error, _) => "ERROR".into(),
            (Value::NotAvailable, _) => " NA".into(),
        }
    }
}

impl Decimal {
    fn sign(self) -> &'static str {
        if self.is_negative() { "-" } else { "" }
    }

    /// The digits without the zeros behind them.
    fn letters(self) -> String {
        let digits: String = self.digits().iter().map(|d| char::from(b'0' + d)).collect();
        digits.trim_end_matches('0').to_owned()
    }

    fn with_exponent(self) -> String {
        let digits = self.letters();
        format!("{}{}.{}E{}", self.sign(), &digits[..1], &digits[1..], self.exponent())
    }

    fn in_full(self) -> String {
        if self.is_zero() {
            return "0".into();
        }
        let digits = self.letters();
        match usize::try_from(self.exponent()) {
            Ok(exponent) if exponent < DIGITS => {
                if exponent + 1 >= digits.len() {
                    format!("{}{digits:0<width$}", self.sign(), width = exponent + 1)
                } else {
                    format!("{}{}.{}", self.sign(), &digits[..=exponent], &digits[exponent + 1..])
                }
            }
            _ => self.with_exponent(),
        }
    }

    fn with_decimals(self, decimals: u8, rounding: Rounding) -> String {
        if self.is_zero() {
            return "0".into();
        }
        let last = -(i32::from(decimals) + 1);
        // A half below zero is rounded to the greater number.
        let more = match rounding {
            Rounding::Nearest if self.is_negative() => Decimal::digit(4, last).map(Decimal::negated),
            Rounding::Nearest => Decimal::digit(5, last),
            Rounding::Up => Decimal::digit(9, last),
            Rounding::Down => None,
        };
        let Some(number) = more.map_or(Some(self), |more| self.plus(more)) else { return "ERROR".into() };
        if number.is_zero() {
            return "0".into();
        }
        let decimals = usize::from(decimals);
        let digits = number.letters();
        let point = if decimals > 0 { "." } else { "" };
        let text = match usize::try_from(number.exponent()) {
            Ok(256..) => return number.with_exponent(),
            Ok(exponent) => {
                let whole = &digits[..digits.len().min(exponent + 1)];
                let rest: String = digits.chars().skip(exponent + 1).take(decimals).collect();
                format!("{whole:0<width$}{point}{rest:0<decimals$}", width = exponent + 1)
            }
            Err(_) => {
                let zeros = number.exponent().unsigned_abs() as usize - 1;
                let all = "0".repeat(zeros.min(decimals)) + &number.digits().map(|d| char::from(b'0' + d)).iter().collect::<String>();
                format!("0.{}", all.chars().take(decimals).collect::<String>())
            }
        };
        if text.bytes().all(|c| matches!(c, b'0' | b'.')) {
            return "0".into();
        }
        number.sign().to_owned() + &text
    }
}
