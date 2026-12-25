//! Where the characters of a line go across the paper, in 1/120 inch: the
//! rules were read off the strikes of the 860's own printer.
use super::code::{Code, End, Mark};
use super::format::{Format, Pitch, Stop, Tab};
use super::wheel::{self, UNKNOWN};
use std::ops::Range;

/// Where a tab goes that has no stop left: the end of the carriage.
const CARRIAGE: i32 = 1584;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shown {
    Character(char),
    /// Justifying stretches it.
    Space,
    CodedSpace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Marks {
    pub overstruck: bool,
    pub bold: bool,
    /// Which underline of the line; one goes on through tabs.
    pub underline: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cell {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub shown: Shown,
    pub marks: Marks,
}

/// An underline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Rule {
    pub x: Range<i32>,
    pub y: i32,
}

/// What holds a piece of a line in its place.
#[derive(Debug, Clone, Copy)]
enum Anchor {
    Left(i32),
    BetweenMargins,
    /// Its last character ends here.
    Right(i32),
    Column(Column),
}

/// A column of numbers, or of text that is centered in it.
#[derive(Debug, Clone, Copy)]
struct Column {
    left: i32,
    /// Where the numbers' points go, or their ends if it has no points.
    point: i32,
    right: i32,
    points: bool,
}

/// The characters since the last anchor, set from 0.
#[derive(Default)]
struct Piece {
    cells: Vec<Cell>,
    pen: i32,
}

impl Piece {
    fn shift(&mut self, by: i32) {
        for cell in &mut self.cells {
            cell.x += by;
        }
        self.pen += by;
    }

    /// Spreads `extra`, which may be less than nothing, over the spaces,
    /// a unit more to the first ones. (The printer gives it to the last
    /// ones of a line that it prints from right to left.)
    fn stretch(&mut self, extra: i32) {
        let spaces = self.cells.iter().filter(|c| c.shown == Shown::Space).count() as i32;
        if spaces == 0 {
            return;
        }
        let (each, over) = (extra / spaces, extra % spaces);
        let (mut moved, mut passed) = (0, 0);
        for cell in &mut self.cells {
            cell.x += moved;
            if cell.shown == Shown::Space {
                let by = each + if passed < over.abs() { extra.signum() } else { 0 };
                cell.width += by;
                moved += by;
                passed += 1;
            }
        }
        self.pen += moved;
    }
}

pub(super) struct Setter<'a> {
    format: &'a Format,
    /// The page's number.
    number: u16,
    y: i32,
    piece: Piece,
    anchor: Anchor,
    centered: bool,
    /// The rules under this column.
    ruled: i32,
    marks: Marks,
    underlines: usize,
    pub cells: Vec<Cell>,
    /// The cells of each line.
    pub lines: Vec<Range<usize>>,
    pub rules: Vec<Rule>,
}

impl<'a> Setter<'a> {
    pub(super) fn new(format: &'a Format, number: u16) -> Setter<'a> {
        Setter {
            format,
            number,
            y: 0,
            piece: Piece::default(),
            anchor: Anchor::Left(0),
            centered: false,
            ruled: 0,
            marks: Marks::default(),
            underlines: 0,
            cells: Vec::new(),
            lines: Vec::new(),
            rules: Vec::new(),
        }
    }

    /// Sets a line at `y`. `next` is what the line after it begins with.
    pub(super) fn line(&mut self, codes: &[Code], y: i32, format: &'a Format, next: Option<&Code>) {
        self.format = format;
        self.y = y;
        self.centered = false;
        self.marks = Marks::default();
        let left = format.left * format.cell;
        self.anchor = self.stop(left, format.tabs.iter().skip_while(|t| t.column <= format.left).copied());
        let first = self.cells.len();
        let mut end = None;
        let mut codes = codes.iter();
        while let Some(code) = codes.next() {
            match code {
                Code::End(e) => end = Some(*e),
                _ => self.take(code, &codes),
            }
        }
        // The last line of a paragraph is not.
        let justified = format.justified && end == Some(End::Soft) && !matches!(next, Some(Code::Indent | Code::End(End::Soft | End::Hard)));
        if let (true, Anchor::Left(x)) = (justified, self.anchor) {
            self.piece.stretch((format.right + 1) * format.cell - x - self.piece.pen);
        }
        self.place();
        self.underline(first);
        self.lines.push(first..self.cells.len());
    }

    fn take(&mut self, code: &Code, after: &std::slice::Iter<'_, Code>) {
        let cell = self.format.cell;
        match code {
            Code::Character(b'`') => self.character('¢', self.width(b'`')),
            Code::Character(byte) => self.character(char::from(*byte), self.width(*byte)),
            Code::Coded(byte) => self.character(coded(*byte), cell),
            Code::Space => self.put(Shown::Space, self.width(b' ')),
            Code::CodedSpace => self.put(Shown::CodedSpace, self.width(b' ')),
            Code::SoftHyphen if after.clone().find(|c| !matches!(c, Code::Begin(_) | Code::Stop(_))).is_some_and(|c| matches!(c, Code::End(_))) => self.character('-', self.width(b'-')),
            Code::Begin(mark) => self.mark(*mark, true),
            Code::Stop(mark) => self.mark(*mark, false),
            Code::PageNumber => {
                for digit in self.number.to_string().bytes() {
                    self.character(char::from(digit), self.width(digit));
                }
            }
            Code::ColumnRule => {
                if let Anchor::Column(column) = self.anchor {
                    // A second one is a second line under the first.
                    self.rules.push(Rule { x: column.left..column.right, y: self.y + 2 * self.ruled });
                    self.ruled += 1;
                }
            }
            Code::CenterColumns => self.centered = true,
            Code::CenterBetweenMargins => {
                self.place();
                self.anchor = Anchor::BetweenMargins;
            }
            Code::FlushRight => {
                let pen = self.place();
                self.anchor = Anchor::Right(pen + cell);
            }
            Code::Tab | Code::Indent => {
                let pen = self.place();
                let mut tabs = self.format.tabs.iter().copied().skip_while(|t| t.stop == Stop::Number || t.column * cell <= pen);
                self.anchor = match tabs.next() {
                    Some(tab) => self.stop(tab.column * cell, tabs),
                    None => Anchor::Left(CARRIAGE),
                };
            }
            Code::Index(by) => self.y += by,
            Code::Nudge => self.piece.pen -= 1,
            Code::Back => self.piece.pen -= cell,
            // A format within a line is the next line's.
            Code::SoftHyphen | Code::End(_) | Code::Format(_) => {}
        }
    }

    fn mark(&mut self, mark: Mark, on: bool) {
        match mark {
            Mark::Overstruck => self.marks.overstruck = on,
            Mark::Bold => self.marks.bold = on,
            Mark::Underlined => {
                self.underlines += usize::from(on);
                self.marks.underline = on.then_some(self.underlines);
            }
        }
    }

    fn width(&self, character: u8) -> i32 {
        match self.format.pitch {
            Pitch::Fixed => self.format.cell,
            Pitch::Proportional => wheel::width(character).unwrap_or(self.format.cell),
        }
    }

    fn character(&mut self, character: char, width: i32) {
        self.put(Shown::Character(character), width);
    }

    fn put(&mut self, shown: Shown, width: i32) {
        self.piece.cells.push(Cell { x: self.piece.pen, y: self.y, width, shown, marks: self.marks });
        self.piece.pen += width;
    }

    /// The anchor of a stop at `left` with `rest` after it.
    fn stop(&self, left: i32, rest: impl Iterator<Item = Tab>) -> Anchor {
        let mut numbers = rest.take_while(|t| t.stop == Stop::Number).map(|t| t.column * self.format.cell);
        match (numbers.next(), numbers.next()) {
            (None, _) => Anchor::Left(left),
            (Some(right), None) => Anchor::Column(Column { left, point: right, right, points: false }),
            (Some(point), Some(right)) => Anchor::Column(Column { left, point, right, points: true }),
        }
    }

    /// Moves the piece to its anchor. Returns where it ends.
    fn place(&mut self) -> i32 {
        let mut piece = std::mem::take(&mut self.piece);
        self.ruled = 0;
        let Format { left, right, cell, .. } = *self.format;
        match self.anchor {
            Anchor::Left(x) => piece.shift(x),
            // Text too long for it begins at the edge.
            Anchor::Right(x) => piece.shift((x - piece.pen).max(0)),
            // To both sides of the middle column.
            Anchor::BetweenMargins => piece.shift(left * cell + (((right - left) / 2 * 2 + 1) * cell - piece.pen) / 2),
            Anchor::Column(column) if self.centered => piece.shift(column.left + (column.right - column.left - piece.pen) / 2),
            Anchor::Column(column) => column.align(&mut piece, cell),
        }
        self.cells.append(&mut piece.cells);
        piece.pen
    }

    /// Draws the underlines of the cells from `first` on, each through its tabs.
    fn underline(&mut self, first: usize) {
        for line in self.cells[first..].chunk_by(|a, b| a.marks.underline == b.marks.underline && a.y == b.y) {
            if let ([start, ..], [.., end]) = (line, line) {
                if start.marks.underline.is_some() {
                    self.rules.push(Rule { x: start.x..end.x + end.width, y: start.y });
                }
            }
        }
    }
}

impl Column {
    /// Text up to the first digit or sign stays at the left. The number
    /// after it ends, or has its first point, at `point`; what follows the
    /// number hangs over.
    fn align(self, piece: &mut Piece, cell: i32) {
        let numeric = |c: &Cell| match c.shown {
            Shown::Character(c) => matches!(c, '(' | '+'..='='),
            Shown::Space | Shown::CodedSpace => true,
        };
        piece.shift(self.left);
        let Some(start) = piece.cells.iter().position(numeric) else { return };
        // Figures and signs are a full column wide, also on the proportional wheel.
        let mut wider = 0;
        for c in &mut piece.cells[start..] {
            c.x += wider;
            if matches!(c.shown, Shown::Character('('..='=')) {
                wider += cell - c.width;
                c.width = cell;
            }
        }
        piece.pen += wider;
        let number = &piece.cells[start..];
        let length = number.iter().take_while(|c| numeric(c)).take_while(|c| !self.points || c.shown != Shown::Character('.')).count();
        let point = number.get(length).map_or(piece.pen, |c| c.x);
        let by = (self.point - point).max(0);
        for c in &mut piece.cells[start..] {
            c.x += by;
        }
        piece.pen += by;
    }
}

/// The character of one typed with CODE.
fn coded(byte: u8) -> char {
    match byte {
        b'(' | b')' | b',' | b'-' | b'.' => char::from(byte),
        b'/' => '.',
        0x34 => '©',
        0x3B => '¼',
        0x3D => '½',
        _ => UNKNOWN,
    }
}
