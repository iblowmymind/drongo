//! Spreadsheets as Interpress masters, written as Xerox's VP Spreadsheet
//! writes them when a sheet is copied onto a printer: 12 points, on Letter
//! paper on its side, from the first cell in use to the last. All places
//! are in micas from the upper left corner.

use super::super::interpress::master::{op, variable, Master};
use super::super::interpress::Ends;
use super::super::screen_font::ScreenFonts;
use super::super::xchar::stands_over;
use super::super::letters::{Letters, Side, DOLLAR};
use super::drawing::codes;
use super::{Cell, Content, Line, LineStyle, Name, Sheet};

const WIDTH: i32 = 27_940;
const HEIGHT: i32 = 21_590;
/// The paper left free at each edge.
const EDGE: i32 = 1270;
const SIZE: i32 = 12;
/// The height of a row, which has nothing between it and the next.
const ROW: i32 = SIZE * 35_278 / 1000;
const ROWS: u16 = ((HEIGHT - 2 * EDGE) / ROW) as u16;
/// The space left free at each side of a cell.
const MARGIN: i32 = 70;
/// How far below its row's edge a line goes.
const LOWER: i32 = 80;

/// A column on paper.
struct Column {
    number: u16,
    at: i32,
    width: i32,
}

/// The way a line goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Across,
    Down,
}

impl Sheet {
    /// The sheet as an Interpress master. It has no colors, and like Xerox's
    /// no name either.
    pub fn interpress(&self, fonts: &ScreenFonts) -> Vec<u8> {
        let used = || self.cells.iter().filter(|(_, cell)| cell.content != Content::Empty).map(|(name, _)| name);
        let ends = |all: &mut dyn Iterator<Item = u16>| all.fold(None, |ends: Option<(u16, u16)>, n| Some(ends.map_or((n, n), |(first, last)| (first.min(n), last.max(n)))));
        let (rows, columns) = (ends(&mut used().map(|n| n.row)), ends(&mut used().map(|n| n.column)));
        self.print(fonts, rows.zip(columns))
    }

    /// Prints from the first to the last of some rows and of some columns.
    pub(super) fn print(&self, fonts: &ScreenFonts, part: Option<((u16, u16), (u16, u16))>) -> Vec<u8> {
        let mut paper = Paper { out: Master::new(), letters: Letters::new(fonts) };
        paper.begin();
        if let Some(((first, last), (left, right))) = part {
            let (columns, across) = self.across(left, right);
            let mut page = 0;
            for top in (first..=last).step_by(ROWS.into()) {
                for &(from, to) in &across {
                    page += 1;
                    paper.page(self, columns.get(from..=to).unwrap_or_default(), top, last.min(top + ROWS - 1), page);
                }
            }
        }
        paper.out.op(op::END);
        paper.out.finish()
    }

    /// The columns, and which are the first and last on each sheet of paper.
    fn across(&self, left: u16, right: u16) -> (Vec<Column>, Vec<(usize, usize)>) {
        let mut columns = Vec::new();
        // The first and last ones by turns.
        let mut ends = Vec::new();
        let (mut at, mut points) = (EDGE, 0);
        for (index, number) in (left..=right).enumerate() {
            let width = self.width(number);
            let wide = width * 1000 / 35_277;
            let end = at + width;
            points += wide;
            if at == EDGE {
                ends.push(index);
                points = wide;
            } else if end == WIDTH - EDGE {
                ends.push(index);
                points = 0;
            } else if end > WIDTH - EDGE {
                ends.extend([index - 1, index]);
                at = EDGE;
                points = wide;
            }
            columns.push(Column { number, at, width });
            at = EDGE + points * 35_278 / 1000;
        }
        ends.push(columns.len() - 1);
        // When the last column ends with the paper there is a further page
        // that has only its number.
        let pages = ends.chunks(2).map(|ends| (ends[0], ends.get(1).copied().unwrap_or(0))).collect();
        (columns, pages)
    }

    fn line(&self, row: u16, column: u16, way: Way) -> Line {
        self.lines.get(&(Name { row, column }, way == Way::Across)).copied().unwrap_or_default()
    }
}

struct Paper<'a> {
    out: Master,
    letters: Letters<'a>,
}

impl Paper<'_> {
    fn begin(&mut self) {
        const MICAS: i32 = 635;
        const POINTS: i32 = 18;
        self.out.op(op::BEGIN);
        self.out.op(op::LBRACE);
        self.out.name(&["Xerox", "XC1-1-1", "Modern"]);
        self.out.op(op::FINDFONT);
        self.out.ratio(SIZE * MICAS, POINTS);
        self.out.ratio(-SIZE * MICAS, POINTS);
        self.out.op(op::SCALE2);
        self.out.op(op::MODIFYFONT);
        self.out.put(&[0], op::FSET);
        self.out.op(op::RBRACE);
    }

    fn page(&mut self, sheet: &Sheet, columns: &[Column], top: u16, last: u16, number: usize) {
        self.out.op(op::LBRACE);
        self.out.ratio(1, 100_000);
        self.out.op(op::SCALE);
        self.out.op(op::CONCATT);
        self.out.put(&[90], op::ROTATE);
        self.out.op(op::CONCATT);
        self.out.ratio(1, 1);
        self.out.ratio(-1, 1);
        self.out.op(op::SCALE2);
        self.out.op(op::CONCATT);
        self.out.put(&[25, 0], op::SETCORRECTTOLERANCE);
        self.out.put(&[0], op::SETFONT);
        for (row, y) in (top..=last).zip((EDGE + ROW..).step_by(ROW as usize)) {
            for (index, column) in columns.iter().enumerate() {
                if let Some(cell) = sheet.cells.get(&Name { row, column: column.number }) {
                    let empty = |c: &&Column| sheet.cells.get(&Name { row, column: c.number }).is_none_or(|cell| cell.content == Content::Empty);
                    let further = columns[index + 1..].iter().take_while(empty).map(|c| c.width);
                    self.cell(cell, column, further, y);
                }
            }
        }
        if let (Some(first), Some(end)) = (columns.first(), columns.last()) {
            for (row, y) in (top - 1..=last).zip((EDGE..).step_by(ROW as usize)) {
                let parts = columns.iter().map(|c| (sheet.line(row, c.number, Way::Across), c.at));
                self.lines(Way::Across, y, parts, end.at + end.width);
            }
            let sides = std::iter::once((first.number - 1, first.at)).chain(columns.iter().map(|c| (c.number, c.at + c.width)));
            for (column, x) in sides {
                let parts = (top..=last).zip((EDGE..).step_by(ROW as usize)).map(|(row, y)| (sheet.line(row, column, Way::Down), y));
                self.lines(Way::Down, x, parts, EDGE + i32::from(last - top + 1) * ROW);
            }
        }
        self.out.put(&[WIDTH / 2, HEIGHT - EDGE / 2], op::SETXY);
        self.show(&codes(&number.to_string()));
        self.out.op(op::RBRACE);
    }

    /// Text may go on over the empty cells behind its own; `further` is how
    /// wide they are.
    fn cell(&mut self, cell: &Cell, column: &Column, further: impl Iterator<Item = i32>, y: i32) {
        let Column { at, width, .. } = *column;
        let shown = cell.shown();
        if shown.is_empty() {
            return;
        }
        let alike = |text: &[u16]| text.iter().map(|&code| printed(code)).collect::<Vec<_>>();
        let number = cell.formula().is_some();
        let text = if number && !cell.graph && self.letters.too_wide(&shown, &alike(&shown), width) { codes(">>") } else { shown };
        let long = self.letters.measure(&alike(&text)).1;
        let side = cell.side();
        // Numbers are never cut.
        let room = match (side, number) {
            (Side::Left, false) => {
                let mut room = width;
                for more in further {
                    if long + 2 * MARGIN < room {
                        break;
                    }
                    room += more;
                }
                Some(room - MARGIN)
            }
            (Side::Left, true) if cell.graph => Some(width - MARGIN),
            (_, true) if !cell.graph => None,
            _ => Some(width - 2 * MARGIN),
        };
        let space = (width - 2 * MARGIN - long).max(0);
        let x = match side {
            Side::Left => 0,
            Side::Middle => space / 2,
            Side::Right => space,
        };
        self.out.put(&[at + x + MARGIN, y], op::SETXY);
        let fits = room.map_or(text.len(), |room| self.letters.fitting_paper(&text, room));
        self.show(&text[..fits]);
    }

    /// Characters printed as others, and those of another set, are strings of
    /// their own, with what is between them even when that is nothing. The
    /// letter behind an accent goes over it.
    fn show(&mut self, text: &[u16]) {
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

    /// The lines at one height or side: each goes on as long as the next
    /// cell's is alike.
    fn lines(&mut self, way: Way, at: i32, parts: impl Iterator<Item = (Line, i32)>, end: i32) {
        let (mut line, mut start) = (Line::default(), None);
        for (next, along) in parts {
            if next != line {
                self.stroke(way, line, at, start.unwrap_or(along), along);
                (line, start) = (next, Some(along));
            }
            start = start.or(Some(along));
        }
        self.stroke(way, line, at, start.unwrap_or(end), end);
    }

    fn stroke(&mut self, way: Way, line: Line, at: i32, start: i32, end: i32) {
        let Some(style) = line.style else { return };
        let width = match line.width {
            1 => 20,
            2 => 30,
            3 => 45,
            4 => 60,
            5 => 80,
            6 => 100,
            _ => 200,
        };
        let width = if style == LineStyle::Double { width / 2 } else { width };
        self.out.put(&[width, variable::STROKE_WIDTH], op::ISET);
        self.out.put(&[Ends::Round as i32, variable::STROKE_END], op::ISET);
        // How long the parts are, each with the gap behind it.
        let parts: &[(i32, i32)] = match style {
            LineStyle::Solid => return self.part(way, at, start, end),
            LineStyle::Double => {
                let apart = width.max(15);
                self.part(way, at - apart, start, end);
                return self.part(way, at + apart, start, end);
            }
            LineStyle::Dashed => &[(200, 100 + width)],
            LineStyle::Dotted => &[(20, 20 + width)],
            LineStyle::DashedAndDotted => &[(500, 100 + width), (100, 100 + width)],
        };
        let whole: i32 = parts.iter().map(|(part, gap)| part + gap).sum();
        let mut along = start;
        while along + whole < end {
            for (part, gap) in parts {
                self.part(way, at, along, along + part);
                along += part + gap;
            }
        }
        // Xerox's software forgets here that lines go lower than their row.
        let short = if style == LineStyle::DashedAndDotted && way == Way::Down { LOWER } else { 0 };
        for (part, gap) in parts {
            self.part(way, at, along, if along + part < end { along + part } else { end - short });
            along += part + gap;
            if along >= end {
                break;
            }
        }
    }

    fn part(&mut self, way: Way, at: i32, start: i32, end: i32) {
        match way {
            Way::Across => {
                self.out.put(&[start, at + LOWER], op::MOVETO);
                self.out.put(&[end], op::LINETOX);
            }
            Way::Down => {
                self.out.put(&[at, start + LOWER], op::MOVETO);
                self.out.put(&[end + LOWER], op::LINETOY);
            }
        }
        self.out.op(op::MASKSTROKE);
    }
}

/// The character printed for one: a true hyphen for the keyboard's, and a
/// dollar where Xerox's own characters have the sign for any currency.
fn printed(code: u16) -> u16 {
    const HYPHEN: u16 = 0x213E;
    match u8::try_from(code) {
        Ok(b'-') => HYPHEN,
        Ok(b'$') => DOLLAR,
        _ => code,
    }
}
