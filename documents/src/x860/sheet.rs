//! Which lines are on which sheet of paper, and how far down.
use super::code::{Code, End};
use super::format::{Format, Page};
use super::LINE;
use std::ops::Range;
use std::rc::Rc;

pub(super) struct Line {
    pub codes: Range<usize>,
    /// Down to the foot of the line, in 1/48 inch.
    pub y: i32,
    /// Which of the document's formats it is set by.
    pub format: usize,
}

pub(super) struct Sheet {
    pub lines: Vec<Line>,
    pub page: Rc<Page>,
    /// None for a sheet that the text of the last one ran on to.
    pub number: Option<u16>,
}

/// A document cut into lines and sheets.
pub(super) struct Sheets {
    pub codes: Vec<Code>,
    pub formats: Vec<Format>,
    pub sheets: Vec<Sheet>,
}

/// The lines a header or trailer ends.
fn returns(codes: &[Code]) -> i32 {
    codes.iter().filter(|c| matches!(c, Code::End(_))).count() as i32
}

/// The lines of a header or trailer, from `y` down: always in single
/// spacing, whatever the text is in.
pub(super) fn aside(codes: &[Code], mut y: i32) -> Vec<(&[Code], i32)> {
    codes.split_inclusive(|c| matches!(c, Code::End(_))).map(|line| {
        let at = y;
        y += LINE + moved(line);
        (line, at)
    }).collect()
}

/// How far a line's codes move the paper, besides its end.
fn moved(codes: &[Code]) -> i32 {
    codes.iter().map(|c| if let Code::Index(by) = c { *by } else { 0 }).sum()
}

impl Page {
    /// Down to the header's first line, or the text's if there is none.
    pub(super) fn head(&self) -> i32 {
        (self.top + 1) * LINE
    }

    /// Down to the trailer's first line: its last is the last above the margin.
    pub(super) fn tail(&self) -> i32 {
        (self.paper - self.bottom - returns(&self.trailer)) * LINE
    }

    /// Down to the first line of text. A line stays free under a header.
    fn text(&self, header_returns: i32) -> i32 {
        self.head() + if self.header.is_empty() { 0 } else { (header_returns + 1) * LINE }
    }
}

impl Sheets {
    pub(super) fn cut(mut codes: Vec<Code>) -> Sheets {
        let mut formats = vec![Format::default()];
        let mut page = Rc::new(Page::default());
        // The page's header's lines, and the pages ended.
        let (mut returned, mut number) = (0, 0u16);
        let mut sheets = Vec::new();
        let mut y = page.text(returned);
        let mut line = Line { codes: 0..0, y, format: 0 };
        let mut sheet = Sheet { lines: Vec::new(), page: page.clone(), number: Some(number) };
        // Whether the line has more than formats in it.
        let mut begun = false;
        for (at, code) in codes.iter_mut().enumerate() {
            line.codes.end = at + 1;
            match code {
                Code::Format(format) => {
                    // It moves to the list.
                    let format = std::mem::take(&mut **format);
                    if let Some(new) = &format.page {
                        page = new.clone();
                        returned = returns(&page.header);
                    }
                    formats.push(format);
                    if !begun {
                        line.format = formats.len() - 1;
                        if sheet.lines.is_empty() && sheet.number.is_some() {
                            sheet.page = page.clone();
                            y = page.text(returned);
                            line.y = y;
                        }
                    }
                }
                Code::Index(by) => {
                    y += *by;
                    begun = true;
                }
                Code::End(end) => {
                    let format = formats.len() - 1;
                    let paper = sheet.page.paper * LINE;
                    y += formats[format].spacing;
                    let next = match end {
                        End::Page => {
                            number = number.saturating_add(1);
                            y = page.text(returned);
                            Some(Sheet { lines: Vec::new(), page: page.clone(), number: Some(number) })
                        }
                        // More lines than the paper has go on to the next sheet.
                        End::Soft | End::Hard if y > paper => {
                            y -= paper;
                            Some(Sheet { lines: Vec::new(), page: sheet.page.clone(), number: None })
                        }
                        End::Soft | End::Hard => None,
                    };
                    sheet.lines.push(std::mem::replace(&mut line, Line { codes: at + 1..at + 1, y, format }));
                    if let Some(next) = next {
                        sheets.push(std::mem::replace(&mut sheet, next));
                    }
                    begun = false;
                }
                _ => begun = true,
            }
        }
        if begun {
            sheet.lines.push(line);
        }
        // The page after the last page end counts if anything prints on it.
        let aside = sheet.number.is_some() && !(sheet.page.header.is_empty() && sheet.page.trailer.is_empty());
        if aside || !sheet.lines.is_empty() || sheets.is_empty() {
            sheets.push(sheet);
        }
        for sheet in &mut sheets {
            sheet.number = sheet.number.map(|n| n.saturating_add(sheet.page.number));
        }
        Sheets { codes, formats, sheets }
    }
}
