//! Documents of the Xerox 860 word processor: opened read only and drawn as
//! its printer sets them. docs/DOCUMENTS.md says how that was compared.
//!
//! The 860 files a document as the bytes of its text: a format block, then
//! characters and codes, with a new block where the format changes.

mod code;
mod draw;
mod format;
mod line;
mod reading;
mod sheet;
mod wheel;

#[cfg(test)]
pub(super) mod tests;

use super::reading::Line;
use super::{DocumentError, Picture, Result, Size};
use code::Codes;
use format::Format;
use line::Setter;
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

    /// Page `n` with everything in its place, in the order it is read.
    fn set(&self, n: usize) -> Result<Setter<'_>> {
        let sheet = self.sheet(n)?;
        let format = self.format(sheet);
        let mut setter = Setter::new(format, sheet.number.unwrap_or_default());
        let page = &sheet.page;
        let (header, trailer) = match sheet.number {
            Some(_) => (aside(&page.header, page.head()), aside(&page.trailer, page.tail())),
            None => Default::default(),
        };
        for (line, y) in header {
            setter.line(line, y, format, None);
        }
        let Sheets { codes, formats, .. } = &self.text;
        for line in &sheet.lines {
            setter.line(&codes[line.codes.clone()], line.y, &formats[line.format], codes.get(line.codes.end));
        }
        for (line, y) in trailer {
            setter.line(line, y, format, None);
        }
        Ok(setter)
    }

    /// Page `n`, from 0, as the 860 prints it, 120 pixels to the inch.
    pub fn draw(&self, n: usize) -> Result<Picture> {
        let Setter { cells, rules, .. } = self.set(n)?;
        Ok(draw::page(self.page_size(n)?, &cells, &rules))
    }

    /// The text of page `n`, from 0, where `draw` shows it.
    pub fn text(&self, n: usize) -> Result<Vec<Line>> {
        let Setter { cells, lines, .. } = self.set(n)?;
        Ok(lines.into_iter().flat_map(|line| reading::lines(&cells[line])).collect())
    }
}
