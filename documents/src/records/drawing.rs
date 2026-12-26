//! What a view's window shows: a table with the names of the fields, an
//! empty row to fill in, and the records.

use super::super::draw::Picture;
use super::super::letters::{Letters, Side};
use super::super::reading;
use super::super::screen_font::ScreenFonts;
use super::super::stroke::Area;
use super::super::text::BLACK;
use super::super::{DocumentError, Result, Size};
use super::{Records, View};

/// The pixels of a line around a cell, and of the one under the names.
const LINE: i32 = 2;
const THICK: i32 = 4;
/// The pixels left free around a cell's text.
const MARGIN: i32 = 2;
/// Between that and the tallest letters.
const LEAD: i32 = 3;
/// From one line of text to the next.
const LEADING: i32 = 16;
/// What begins a new line in a text.
const NEW: [u16; 2] = [0x0D, 0x1D];
/// The most pixels of a table.
const TALLEST: i32 = 60_000;

/// A cell's text in lines, each where it is in the table.
struct Cell {
    lines: Vec<(Vec<u16>, Area)>,
}

struct Table {
    size: Size,
    /// Where each column's and row's line begins, and the last ones.
    across: Vec<i32>,
    down: Vec<i32>,
    cells: Vec<Cell>,
}

impl Records {
    /// The size of a view, 0 for the Base View.
    pub fn size(&self, fonts: &ScreenFonts, view: usize) -> Result<Size> {
        Ok(self.table(Letters::new(fonts), self.view(view)?)?.size)
    }

    /// All of a view, as its window shows it when it is large enough.
    pub fn draw(&self, fonts: &ScreenFonts, view: usize) -> Result<Picture> {
        let letters = Letters::new(fonts);
        let Table { size, across, down, cells } = self.table(letters, self.view(view)?)?;
        let mut picture = Picture::new(size);
        for x in across {
            picture.fill(Area { x, y: 0, width: LINE, height: size.height }, BLACK);
        }
        for (row, y) in down.into_iter().enumerate() {
            let height = if row == 1 { THICK } else { LINE };
            picture.fill(Area { x: 0, y, width: size.width, height }, BLACK);
        }
        for (text, place) in cells.iter().flat_map(|cell| &cell.lines) {
            for (x, baseline, _, glyph) in letters.place(text, *place, Side::Left).0 {
                for row in 0..glyph.height {
                    for column in glyph.columns().filter(|&column| glyph.black(column, row)) {
                        picture.set(x + column, baseline - glyph.ascent + row, BLACK);
                    }
                }
            }
        }
        Ok(picture)
    }

    /// The text of a view, where `draw` shows it.
    pub fn text(&self, fonts: &ScreenFonts, view: usize) -> Result<Vec<reading::Line>> {
        let letters = Letters::new(fonts);
        let table = self.table(letters, self.view(view)?)?;
        let mut left = reading::MOST;
        Ok(table.cells.iter().flat_map(|cell| &cell.lines).filter_map(|(text, place)| letters.line(text, *place, Side::Left)).take_while(|line| {
            let fits = line.ends.len() <= left;
            left = left.saturating_sub(line.ends.len());
            fits
        }).collect())
    }

    fn table(&self, letters: Letters, view: &View) -> Result<Table> {
        let mut across = vec![0];
        across.extend(view.columns.iter().scan(0, |x, column| {
            *x += column.width + 2 * MARGIN + LINE;
            Some(*x)
        }));
        let names = view.columns.iter().map(|column| self.fields[column.field].name.clone()).collect::<Vec<_>>();
        let records = view.rows.iter().zip(1..).map(|(&record, number)| {
            view.columns.iter().map(|column| self.records[record][column.field].shown(number)).collect()
        });
        let mut down = vec![0];
        let mut cells = Vec::new();
        let mut y = 0;
        for texts in [names, Vec::new()].into_iter().chain(records) {
            let mut most = 1;
            for ((text, column), x) in texts.iter().zip(&view.columns).zip(&across) {
                let lines = lines(text, |text| letters.fitting(text, column.width).shown);
                most = most.max(lines.len());
                let at = |line| Area { x: x + LINE + MARGIN, y: y + LINE + MARGIN + LEAD + LEADING * line, width: column.width, height: LEADING };
                cells.push(Cell { lines: lines.into_iter().zip(0..).map(|(text, line)| (text, at(line))).collect() });
            }
            y += LINE + 2 * MARGIN + LEADING * most as i32;
            if y > TALLEST {
                return Err(DocumentError::TooLarge);
            }
            down.push(y);
        }
        let size = Size { width: across.last().map_or(0, |x| x + LINE), height: y + LINE };
        Ok(Table { size, across, down, cells })
    }
}

/// A text in lines. `fits` is how much of a text one has.
pub(super) fn lines(text: &[u16], fits: impl Fn(&[u16]) -> usize) -> Vec<Vec<u16>> {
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
