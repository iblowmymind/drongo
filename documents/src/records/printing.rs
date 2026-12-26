//! Views as Interpress masters, written as List Manager writes them: on
//! paper as wide as the view needs, in 12 points. Places are
//! reckoned in 72nds of an inch and printed as the nearest mica.

use super::super::interpress::master::op;
use super::super::interpress::plain::{Plain, Way};
use super::super::letters::Letters;
use super::super::screen_font::ScreenFonts;
use super::super::{DocumentError, Result};
use super::drawing::lines;
use super::{Records, View};

/// The font's size in micas.
const SIZE: i32 = 423;
/// From one line of text to the next in micas.
const LEADING: i32 = 527;
/// A row's height for each line of text, and more for all of them.
const LINE: i32 = 15;
const AROUND: i32 = 4;
/// Of the lines between rows and columns, and of the one under the names.
const THIN: i32 = 2;
const THICK: i32 = 4;
/// From the beginning of a column's line to its text, and to the next line
/// what a column takes besides its text.
const MARGIN: i32 = 3;
const SIDES: i32 = 4;
/// From a row's line down to the first baseline.
const BASELINE: i32 = 15;
/// The paper left free above and below, and on both sides together.
const EDGE: i32 = 34;
/// How far the last digit of the page's number is from the right and from the
/// end of the paper.
const NUMBER: (i32, i32) = (36, 8);

/// Paper as it lies.
#[derive(Clone, Copy)]
struct Sheet {
    width: i32,
    height: i32,
    way: Way,
}

/// The sheets there are, from the narrowest on. What is wider than the last
/// is printed on it all the same.
const SHEETS: [Sheet; 3] = [Sheet { width: 612, height: 792, way: Way::Upright }, Sheet { width: 792, height: 612, way: Way::Lying }, Sheet { width: 1008, height: 612, way: Way::Lying }];

/// A place in micas.
fn micas(points: i32) -> i32 {
    (points * 2540 + 36) / 72
}

/// Every line of each text of a row.
type Row = Vec<Vec<Vec<u16>>>;

struct Pages<'a> {
    out: Plain<'a>,
    paper: Sheet,
    /// Where the line before each column is, and the last one.
    across: Vec<i32>,
    names: Row,
    /// How far down the page is printed.
    y: i32,
    number: usize,
}

impl Records {
    /// A view as an Interpress master, 0 for the Base View. Like Xerox's it
    /// has no name. A view without records has no pages.
    pub fn interpress(&self, fonts: &ScreenFonts, view: usize) -> Result<Vec<u8>> {
        let letters = Letters::new(fonts);
        let View { columns, rows } = self.view(view)?;
        if rows.is_empty() {
            return Err(DocumentError::NoSuchPage);
        }
        let split = |texts: &mut dyn Iterator<Item = Vec<u16>>| texts.zip(columns).map(|(text, column)| printed(letters, &text, column.width)).collect::<Row>();
        let table: i32 = columns.iter().map(|column| column.width + SIDES).sum::<i32>() + THIN;
        let paper = SHEETS.into_iter().find(|sheet| table + EDGE <= sheet.width).unwrap_or(SHEETS[2]);
        let left = ((paper.width - table) / 2).max(EDGE / 2);
        let mut across = vec![left];
        across.extend(columns.iter().scan(across[0], |x, column| {
            *x += column.width + SIDES;
            Some(*x)
        }));
        let mut pages = Pages { out: Plain::new(letters, (SIZE, 1)), paper, across, names: split(&mut columns.iter().map(|column| self.fields[column.field].name.clone())), y: 0, number: 0 };
        pages.begin();
        let first = pages.y;
        for (&record, number) in rows.iter().zip(1..) {
            let row = split(&mut columns.iter().map(|column| self.records[record][column.field].shown(number)));
            if pages.y + height(&row) > paper.height - EDGE - THIN {
                pages.end();
                pages.begin();
            } else if pages.y > first {
                pages.level(THIN);
            }
            pages.row(&row);
        }
        pages.end();
        Ok(pages.out.finish())
    }
}

/// A text in lines. One that ends by beginning a new line has nothing more
/// here, though the screen shows an empty one.
fn printed(letters: Letters, text: &[u16], width: i32) -> Vec<Vec<u16>> {
    let mut lines = lines(text, |text| letters.dividing(text, micas(width)));
    if lines.len() > 1 {
        lines.pop_if(|last| last.is_empty());
    }
    lines
}

/// What the most lines of a row take.
fn height(row: &Row) -> i32 {
    LINE * row.iter().map(Vec::len).max().unwrap_or(1) as i32
}

impl Pages<'_> {
    /// The names of the fields between two lines.
    fn begin(&mut self) {
        self.out.page(self.paper.way, micas(self.paper.height));
        self.y = EDGE;
        self.number += 1;
        self.level(THIN);
        let names = std::mem::take(&mut self.names);
        self.row(&names);
        self.names = names;
        self.level(THICK);
    }

    fn rectangle(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.out.out.put(&[x, y, width, height].map(micas), op::MASKRECTANGLE);
    }

    /// A line under what is printed.
    fn level(&mut self, width: i32) {
        let [left, right] = [self.across[0], self.across[self.across.len() - 1]];
        self.rectangle(left, self.y, right + THIN - left, width);
        self.y += width;
    }

    fn row(&mut self, row: &Row) {
        for (text, x) in row.iter().zip(&self.across) {
            for (line, down) in text.iter().zip((0..).step_by(LEADING as usize)).filter(|(line, _)| !line.is_empty()) {
                self.out.out.put(&[micas(x + MARGIN), micas(self.y + BASELINE) + down], op::SETXY);
                self.out.show(line);
            }
        }
        self.y += height(row) + AROUND;
    }

    /// The last line, those of the columns, and the page's number, which
    /// begins with its last digit.
    fn end(&mut self) {
        self.level(THIN);
        for n in 0..self.across.len() {
            self.rectangle(self.across[n], EDGE, THIN, self.y - EDGE);
        }
        let mut x = self.paper.width - NUMBER.0;
        for digit in self.number.to_string().bytes().rev().map(u16::from) {
            self.out.out.put(&[micas(x), micas(self.paper.height - NUMBER.1)], op::SETXY);
            self.out.show(&[digit]);
            x -= self.out.letters.measure(&[digit]).0;
        }
        self.out.end();
    }
}
