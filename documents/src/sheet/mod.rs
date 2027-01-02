//! Spreadsheets. The file is the list of commands that build the sheet
//! again: a cell to go to, how it looks, what is in it.

mod decimal;
mod drawing;
mod formula;
mod printing;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

pub use self::decimal::Decimal;
use self::formula::{Expression, Reckoner};
use super::{DocumentError, Result};

/// The type of its file.
pub const SPREADSHEET: u32 = 6131;

/// The last row and column a sheet can have.
const LAST: Name = Name { row: 999, column: 99 };
/// The micas a column is wide when nobody made it another width.
const WIDTH: i32 = 3810;
const WIDEST: i32 = 32738;
/// The micas of one letter where a column's width is given in letters.
const LETTER: i32 = 424;
/// The most letters a cell can hold.
const LONGEST: usize = 256;
const MOST_DECIMALS: u8 = 13;
/// A sheet with more bytes is none that Xerox's software made.
const LARGEST_FILE: usize = 4 << 20;
/// How many cells the formulas of a sheet may look at in all.
const MOST_WORK: u32 = 5_000_000;

/// A cell's place, both counted from 1. Cells go column by column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Name {
    row: u16,
    column: u16,
}

impl Ord for Name {
    fn cmp(&self, other: &Name) -> std::cmp::Ordering {
        (self.column, self.row).cmp(&(other.column, other.row))
    }
}

impl PartialOrd for Name {
    fn partial_cmp(&self, other: &Name) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Name {
    fn new(row: u16, column: u16) -> Option<Name> {
        ((1..=LAST.row).contains(&row) && (1..=LAST.column).contains(&column)).then_some(Name { row, column })
    }

    /// Reads a name such as B12, and says how long it is.
    fn read(text: &[u8]) -> Option<(Name, usize)> {
        let letters = text.iter().take_while(|c| c.is_ascii_uppercase()).count();
        let digits = text[letters..].iter().take_while(|c| c.is_ascii_digit()).count();
        let number = |digits: &[u8], base: u16, first: u8, zero: u8| {
            digits.iter().try_fold(0u16, |n, c| n.checked_mul(base)?.checked_add(u16::from(c - first + zero)))
        };
        let column = number(&text[..letters], 26, b'A', 1)?;
        let row = number(&text[letters..letters + digits], 10, b'0', 0)?;
        Some((Name::new(row, column)?, letters + digits))
    }
}

type Cells = BTreeMap<Name, Cell>;

/// What a formula comes to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Value {
    Number(Decimal),
    Truth(bool),
    Error,
    NotAvailable,
}

#[derive(Debug, Clone, PartialEq, Default)]
enum Content {
    #[default]
    Empty,
    Text(Vec<u16>),
    Formula(Expression),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Position {
    /// Text on the left, numbers on the right.
    #[default]
    Usual,
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Digits {
    /// As many as the number has.
    #[default]
    All,
    Decimals(u8, Rounding),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    Nearest,
    Down,
    Up,
}

/// A line along a cell's right or lower edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineStyle {
    Solid,
    Dashed,
    Dotted,
    Double,
    DashedAndDotted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Line {
    style: Option<LineStyle>,
    width: u8,
}

/// Which edge a line is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Right,
    Lower,
}

#[derive(Debug, Clone, PartialEq)]
struct Cell {
    content: Content,
    value: Value,
    position: Position,
    digits: Digits,
    commas: bool,
    /// A number is shown as that many stars.
    graph: bool,
    before: Vec<u16>,
    after: Vec<u16>,
}

impl Default for Cell {
    fn default() -> Cell {
        Cell {
            content: Content::Empty,
            value: Value::Number(Decimal::ZERO),
            position: Position::Usual,
            digits: Digits::All,
            commas: false,
            graph: false,
            before: Vec::new(),
            after: Vec::new(),
        }
    }
}

impl Cell {
    fn formula(&self) -> Option<&Expression> {
        match &self.content {
            Content::Formula(formula) => Some(formula),
            Content::Empty | Content::Text(_) => None,
        }
    }
}

/// The order in which formulas are worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Order {
    ByColumn,
    ByRow,
}

/// What a sheet is read for. A formula that uses cells further on may need to
/// be worked out more than once, and Xerox's software does so a fixed number
/// of times: less often to print a sheet than to open its window. So what it
/// prints can differ from what it shows, and ours does the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Window,
    Paper,
}

impl Purpose {
    fn recalculations(self) -> usize {
        match self {
            Purpose::Window => 3,
            Purpose::Paper => 1,
        }
    }
}

/// A spreadsheet.
#[derive(Debug)]
pub struct Sheet {
    cells: Cells,
    /// Lines by the cell whose edge they are on; row and column 0 are the
    /// sheet's own upper and left edge.
    lines: BTreeMap<(Name, bool), Line>,
    /// The micas of the columns that are not of the usual width.
    widths: BTreeMap<u16, i32>,
}

impl Sheet {
    pub fn read(file: &[u8], purpose: Purpose) -> Result<Sheet> {
        if file.len() > LARGEST_FILE {
            return Err(DocumentError::Damaged("a spreadsheet of this length"));
        }
        let mut loading = Loading {
            sheet: Sheet { cells: Cells::new(), lines: BTreeMap::new(), widths: BTreeMap::new() },
            at: Name { row: 1, column: 1 },
            order: Order::ByColumn,
            work: std::cell::Cell::new(MOST_WORK),
        };
        let mut lines = 0;
        for line in lines_of(file) {
            lines += usize::from(loading.line(&line));
        }
        if lines == 0 && !file.is_empty() {
            return Err(DocumentError::Damaged("a spreadsheet without cells"));
        }
        for _ in 0..purpose.recalculations() {
            loading.recalculate();
        }
        Ok(loading.sheet)
    }

    fn width(&self, column: u16) -> i32 {
        self.widths.get(&column).copied().unwrap_or(WIDTH)
    }
}

/// The lines of the file, as Xerox's 16-bit characters.
fn lines_of(file: &[u8]) -> Vec<Vec<u16>> {
    let (mut lines, mut line, mut set) = (Vec::new(), Vec::new(), 0);
    let mut bytes = file.iter();
    while let Some(&byte) = bytes.next() {
        match (set, byte) {
            (_, 0xFF) => set = bytes.next().copied().unwrap_or(0),
            (0, b'\r') => lines.push(std::mem::take(&mut line)),
            (0, 0 | b'\n') => {}
            _ => line.push(u16::from_be_bytes([set, byte])),
        }
    }
    lines.push(line);
    lines
}

/// A character of the first set, as a capital; 0 for any other.
fn capital(code: u16) -> u8 {
    u8::try_from(code).unwrap_or(0).to_ascii_uppercase()
}

fn capitals(text: &[u16]) -> Vec<u8> {
    text.iter().map(|&c| capital(c)).collect()
}

/// The three kinds of quotation mark that say a cell holds text.
fn is_quote(code: u16) -> bool {
    matches!(code, 0x22 | 0xAA | 0xBA)
}

/// A sheet being built from its commands.
struct Loading {
    sheet: Sheet,
    at: Name,
    order: Order,
    work: std::cell::Cell<u32>,
}

impl Loading {
    /// Follows a line's commands; false if it is none.
    fn line(&mut self, line: &[u16]) -> bool {
        let mut rest = line;
        let capitals = capitals(line);
        if capitals.first() == Some(&b'>') {
            let Some((name, len)) = Name::read(&capitals[1..]) else { return false };
            self.at = name;
            rest = &line[1 + len..];
            rest = rest.strip_prefix(&[u16::from(b':')]).unwrap_or(rest);
        }
        while let Some(more) = self.command(rest) {
            rest = more;
        }
        rest.len() < line.len()
    }

    /// Follows the first command and gives what is behind it, until the
    /// cell's content ends the line.
    fn command<'a>(&mut self, text: &'a [u16]) -> Option<&'a [u16]> {
        let first = [0, 1, 2].map(|i| text.get(i).map_or(0, |&c| capital(c)));
        let behind = text.get(3..).unwrap_or_default();
        match first {
            [0, ..] => None,
            // What kind of content the cell takes says nothing about what
            // it holds.
            [b'A' | b'N' | b'F' | b'T' | b'D', b':', _] => Some(&text[2..]),
            [b'L', b'V' | b'H', _] => {
                let len = text[2..].iter().position(|&c| c == u16::from(b':')).unwrap_or(text.len() - 2);
                self.edge(if first[1] == b'V' { Edge::Right } else { Edge::Lower }, &capitals(&text[2..2 + len]));
                text.get(2 + len + 1..)
            }
            [b'/', b'V', to] => {
                self.cell().position = match to {
                    b'R' => Position::Right,
                    b'L' => Position::Left,
                    b'C' | b'J' => Position::Center,
                    _ => Position::Usual,
                };
                Some(behind)
            }
            [b'/', b'$', how] => {
                let rounding = match how {
                    b'U' => Rounding::Up,
                    b'D' => Rounding::Down,
                    _ => Rounding::Nearest,
                };
                let (decimals, len) = number(behind);
                self.cell().digits = Digits::Decimals(decimals.min(MOST_DECIMALS.into()) as u8, rounding);
                Some(&behind[len..])
            }
            [b'/', b'F', how] => self.format(how, behind),
            [b'/', b'A', b'H' | b'T'] => {
                let len = behind.iter().position(|&c| c == u16::from(b'\\')).unwrap_or(behind.len());
                let added = behind[..len].iter().copied().take(LONGEST).collect();
                if first[2] == b'H' {
                    self.cell().before = added;
                } else {
                    self.cell().after = added;
                }
                behind.get(len + 1..)
            }
            [b'/', b'B', _] => {
                self.cell().content = Content::Empty;
                None
            }
            [b'/', b'G', b'O'] => {
                self.order = if behind.first().is_some_and(|&c| capital(c) == b'R') { Order::ByRow } else { Order::ByColumn };
                None
            }
            // Where the cursor goes next, and when formulas are worked out.
            [b'/', ..] => None,
            _ => {
                self.fill(text);
                None
            }
        }
    }

    fn cell(&mut self) -> &mut Cell {
        self.sheet.cells.entry(self.at).or_default()
    }

    fn format<'a>(&mut self, how: u8, rest: &'a [u16]) -> Option<&'a [u16]> {
        match how {
            b'*' => self.cell().graph = true,
            b'T' => self.cell().commas = true,
            b'I' => self.cell().digits = Digits::Decimals(0, Rounding::Nearest),
            b'$' => self.cell().digits = Digits::Decimals(2, Rounding::Nearest),
            b'L' => self.cell().position = Position::Left,
            b'R' => self.cell().position = Position::Right,
            b'W' | b'C' => {
                let (n, len) = number(rest);
                let micas = if how == b'C' { n.saturating_mul(LETTER) } else { n };
                self.sheet.widths.insert(self.at.column, micas.min(WIDEST));
                return Some(&rest[len..]);
            }
            _ => {
                let cell = self.cell();
                (cell.graph, cell.commas, cell.digits) = (false, false, Digits::All);
            }
        }
        Some(rest)
    }

    /// A line on the cell's right or lower edge, or, without an S, on that
    /// of the cell before it both ways.
    fn edge(&mut self, edge: Edge, how: &[u8]) {
        let own = how.contains(&b'S');
        let back = u16::from(!own);
        let line = Line {
            style: how.iter().find_map(|c| match c {
                b'A' => Some(LineStyle::Solid),
                b'B' => Some(LineStyle::Dashed),
                b'C' => Some(LineStyle::Dotted),
                b'D' => Some(LineStyle::Double),
                b'E' => Some(LineStyle::DashedAndDotted),
                _ => None,
            }),
            width: how.iter().find(|c| c.is_ascii_digit()).map_or(0, |c| c - b'0').min(6),
        };
        let name = Name { row: self.at.row - back, column: self.at.column - back };
        self.sheet.lines.insert((name, edge == Edge::Lower), line);
    }

    fn fill(&mut self, text: &[u16]) {
        let formula = match text {
            [first, rest @ ..] if matches!(capital(*first), b'#' | b'+') => rest,
            [first, ..] if matches!(capital(*first), b'0'..=b'9' | b'-' | b'@' | b'(' | b'.') => text,
            _ => {
                let text = if is_quote(text[0]) { &text[1..] } else { text };
                if text.len() <= LONGEST {
                    self.cell().content = Content::Text(text.to_vec());
                }
                return;
            }
        };
        if let Some(formula) = Expression::read(&capitals(formula)) {
            let value = self.reckoner().value(&formula);
            let cell = self.cell();
            (cell.content, cell.value) = (Content::Formula(formula), value);
        }
    }

    fn reckoner(&self) -> Reckoner<'_> {
        Reckoner { cells: &self.sheet.cells, left: &self.work }
    }

    fn recalculate(&mut self) {
        let mut names: Vec<Name> = self.sheet.cells.iter().filter(|(_, c)| c.formula().is_some()).map(|(n, _)| *n).collect();
        if self.order == Order::ByRow {
            names.sort_by_key(|n| (n.row, n.column));
        }
        for name in names {
            let value = self.sheet.cells[&name].formula().map(|formula| self.reckoner().value(formula));
            if let (Some(value), Some(cell)) = (value, self.sheet.cells.get_mut(&name)) {
                cell.value = value;
            }
        }
    }
}

/// The number at the front, and how many digits it has.
fn number(text: &[u16]) -> (i32, usize) {
    let digits = text.iter().take_while(|&&c| capital(c).is_ascii_digit());
    let len = digits.clone().count();
    (digits.fold(0i32, |n, &c| n.saturating_mul(10).saturating_add(i32::from(c) - 48)), len)
}
