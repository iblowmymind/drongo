//! The format block at the head of a page: margins, tabs, spacing, paper,
//! and the lines above and below every page.
//!
//! `90 30 60 40`, then fields that each begin with `FD` and a digit, then
//! `FD 90`. Numbers are two characters of six bits, the high one first.
use super::code::{Code, Codes};
use super::LINE;
use std::rc::Rc;

/// Columns a line can have.
const COLUMNS: i32 = 132;

/// How wide characters are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pitch {
    /// Every character as wide as a column.
    Fixed,
    /// "PS": each as wide as it is on the proportional print wheel.
    Proportional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stop {
    Plain,
    /// In a column of numbers: the first is where their points go, the
    /// second, if there is one, where the column ends.
    Number,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Tab {
    pub column: i32,
    pub stop: Stop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Format {
    /// The first and last column of the text.
    pub left: i32,
    pub right: i32,
    pub tabs: Vec<Tab>,
    /// From one line to the next, in 1/48 inch.
    pub spacing: i32,
    pub justified: bool,
    pub pitch: Pitch,
    /// The width of a column, in 1/120 inch.
    pub cell: i32,
    /// None in a block that begins within a page: it is the page's.
    pub page: Option<Rc<Page>>,
}

/// What a format says of whole pages. Lines are six to the inch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Page {
    pub top: i32,
    pub bottom: i32,
    pub paper: i32,
    /// The number of the document's first page.
    pub number: u16,
    pub header: Vec<Code>,
    pub trailer: Vec<Code>,
}

impl Default for Page {
    fn default() -> Page {
        Page { top: 6, bottom: 6, paper: 66, number: 1, header: Vec::new(), trailer: Vec::new() }
    }
}

impl Default for Format {
    /// What the 860 gives a new document.
    fn default() -> Format {
        Format {
            left: 12,
            right: 84,
            tabs: Vec::new(),
            spacing: LINE,
            justified: false,
            pitch: Pitch::Proportional,
            cell: 10,
            page: None,
        }
    }
}

/// The number in two characters.
fn number(field: &[u8], at: usize) -> Option<i32> {
    Some(i32::from(field.get(at)? & 0x3F) << 6 | i32::from(field.get(at + 1)? & 0x3F))
}

impl Format {
    /// The block `bytes` begin with, and its length.
    pub(super) fn open(bytes: &[u8]) -> Option<(Format, usize)> {
        if bytes.first() != Some(&0x90) || bytes.get(2) != Some(&0x60) {
            return None;
        }
        // Nothing within a block is a 90, so no search goes past the next one.
        let end = 4 + bytes.get(4..)?.iter().position(|&b| b == 0x90)?;
        let fields = bytes[4..end].strip_suffix(&[0xFD])?;
        let mut format = Format::default();
        let mut page = None;
        for field in fields.split(|&b| b == 0xFD) {
            let Some((digit, field)) = field.split_first() else { continue };
            match digit {
                b'8' | b'9' => page.get_or_insert_with(Page::default).take(*digit, field),
                _ => format.take(*digit, field),
            }
        }
        format.page = page.map(Rc::new);
        Some((format, end + 1))
    }

    fn take(&mut self, digit: u8, field: &[u8]) {
        match digit {
            b'1' => {
                self.left = number(field, 0).unwrap_or(self.left).min(COLUMNS - 1);
                self.right = number(field, 2).unwrap_or(self.right).clamp(self.left, COLUMNS - 1);
            }
            b'2' => self.tabs = tabs(field),
            b'3' => self.spacing = field.first().map_or(self.spacing, |b| i32::from(b & 0x3F)),
            b'4' => {
                self.justified = field.first().is_some_and(|b| b & 1 == 1);
                if let Some(b) = field.get(1) {
                    self.pitch = if b & 0x20 == 0 { Pitch::Fixed } else { Pitch::Proportional };
                    self.cell = i32::from(b & 0x1F).max(4);
                }
            }
            _ => {}
        }
    }
}

impl Page {
    fn take(&mut self, digit: u8, field: &[u8]) {
        let lines = |at, most| number(field, at).map(|n| (n / LINE).clamp(0, most));
        match digit {
            b'8' => {
                self.paper = lines(4, super::LONGEST_PAPER).unwrap_or(self.paper).max(LINES_PER_INCH);
                let most = self.paper - LINES_PER_INCH;
                self.top = lines(0, most).unwrap_or(self.top);
                self.bottom = lines(2, most).unwrap_or(self.bottom);
                // As the 860 and ViewPoint do: margins that leave no inch are none.
                if self.top + self.bottom > most {
                    (self.top, self.bottom) = (0, 0);
                }
            }
            b'9' => {
                self.number = number(field, 1).map_or(1, |n| n as u16 + 1);
                let mut texts = field.get(4..).unwrap_or_default().splitn(3, |&b| b == 0xFC).map(|text| Codes::new(text.strip_suffix(&[0xFB]).unwrap_or(text)).collect());
                self.header = texts.next().unwrap_or_default();
                self.trailer = texts.next().unwrap_or_default();
            }
            _ => {}
        }
    }
}

const LINES_PER_INCH: i32 = 6;

/// The stops of the tab field: `30` to `3F` skip one to sixteen groups of
/// three columns, `40` to `7F` are a group with stops, two bits a column.
fn tabs(field: &[u8]) -> Vec<Tab> {
    let mut tabs = Vec::new();
    let mut column = 0;
    for &b in field {
        if column >= COLUMNS {
            break;
        }
        if b & 0x40 == 0 {
            column += 3 * (i32::from(b & 0x0F) + 1);
            continue;
        }
        for n in 0..3 {
            match b >> (4 - 2 * n) & 3 {
                1 => tabs.push(Tab { column: column + n, stop: Stop::Plain }),
                2 => tabs.push(Tab { column: column + n, stop: Stop::Number }),
                _ => {}
            }
        }
        column += 3;
    }
    tabs
}
