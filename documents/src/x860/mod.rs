//! Documents of the Xerox 860 word processor: opened read only and drawn as
//! its printer sets them. docs/DOCUMENTS.md says how that was compared.
//!
//! The 860 files a document as the bytes of its text: a format block, then
//! characters and codes, with a new block where the format changes.

mod code;
mod draw;
mod format;
mod line;
mod sheet;
mod wheel;

#[cfg(test)]
pub(super) mod tests;

use super::{DocumentError, Picture, Result, Size};
use code::Codes;
use format::Format;
use line::{Cell, Rule, Setter, Shown};
use sheet::{aside, Sheet, Sheets};

/// From one line to the next in single spacing, in 1/48 inch.
const LINE: i32 = 8;
/// The most lines drawn on a sheet: 22 inches.
const LONGEST_PAPER: i32 = 132;
/// No 860 disc holds more.
const LARGEST: usize = 1 << 20;

/// An open document.
pub struct Document {
    text: Sheets,
}

impl Document {
    /// Whether the bytes begin as an 860 document does.
    pub fn is_one(bytes: &[u8]) -> bool {
        Format::open(bytes).is_some()
    }

    pub fn open(bytes: &[u8]) -> Result<Document> {
        if !Document::is_one(bytes) {
            return Err(DocumentError::NotADocument);
        }
        if bytes.len() > LARGEST {
            return Err(DocumentError::TooLarge);
        }
        Ok(Document { text: Sheets::cut(Codes::new(bytes).collect()) })
    }

    pub fn pages(&self) -> usize {
        self.text.sheets.len()
    }

    fn sheet(&self, n: usize) -> Result<&Sheet> {
        self.text.sheets.get(n).ok_or(DocumentError::NoSuchPage)
    }

    /// The format of a sheet's first line.
    fn format(&self, sheet: &Sheet) -> &Format {
        // Only the last sheet can be without lines.
        let first = sheet.lines.first().map_or(self.text.formats.len() - 1, |line| line.format);
        &self.text.formats[first]
    }

    /// The paper's size in points. The width is not in a document: it is
    /// the narrowest paper that has the right margin on it.
    pub fn page_size(&self, n: usize) -> Result<Size> {
        const INCH: i32 = 72;
        let sheet = self.sheet(n)?;
        let format = self.format(sheet);
        let width = match (format.right + 1) * format.cell {
            ..=1020 => 17 * INCH / 2,
            1021..=1320 => 11 * INCH,
            _ => 14 * INCH,
        };
        Ok(Size { width, height: sheet.page.paper * INCH / 6 })
    }

    /// The characters and lines of page `n`.
    fn set(&self, n: usize) -> Result<(Vec<Cell>, Vec<Rule>)> {
        let sheet = self.sheet(n)?;
        let format = self.format(sheet);
        let mut setter = Setter::new(format, sheet.number.unwrap_or_default());
        if sheet.number.is_some() {
            let page = &sheet.page;
            for (line, y) in aside(&page.header, page.head()).into_iter().chain(aside(&page.trailer, page.tail())) {
                setter.line(line, y, format, None);
            }
        }
        let Sheets { codes, formats, .. } = &self.text;
        for line in &sheet.lines {
            setter.line(&codes[line.codes.clone()], line.y, &formats[line.format], codes.get(line.codes.end));
        }
        Ok((setter.cells, setter.rules))
    }

    /// Page `n`, from 0, as the 860 prints it, 120 pixels to the inch.
    pub fn draw(&self, n: usize) -> Result<Picture> {
        let (cells, rules) = self.set(n)?;
        Ok(draw::page(self.page_size(n)?, &cells, &rules))
    }

    /// The text of page `n`, line by line.
    pub fn text(&self, n: usize) -> Result<String> {
        let mut text = String::new();
        let (cells, _) = self.set(n)?;
        for (at, cell) in cells.iter().enumerate() {
            if let Some(before) = at.checked_sub(1).map(|n| &cells[n]) {
                if (cell.y - before.y).abs() >= LINE {
                    text.push('\n');
                } else if cell.x > before.x + before.width {
                    text.push('\t');
                }
            }
            match cell.shown {
                Shown::Character(c) => text.push(c),
                Shown::Space | Shown::CodedSpace => text.push(' '),
            }
        }
        Ok(text)
    }
}
