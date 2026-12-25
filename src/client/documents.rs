//! Files opened for reading: Star, ViewPoint and GlobalView documents
//! drawn as the workstation's screen shows them (`xerox_documents`),
//! Interpress masters as they print, and text.
//!
//! Pages leave here as pictures and text as text, so nothing in a file can
//! do anything where it is shown.

use super::files::{self, Place};
use super::{mail, Client};
use crate::print::spooler::{picture, NoPreview};
use crate::xns::filing::attributes::T_TEXT;
use xerox_documents::{xchar, Document, DocumentError, View};

/// The file types a document has.
const DOCUMENT: u32 = 4353;
const INTERPRESS: u32 = 4361;
/// The most text shown, in bytes.
const MAX_TEXT: usize = 1 << 20;
/// The width of a small picture, in pixels at least.
const SMALL: usize = 360;

/// Why a file cannot be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    File(files::Problem),
    Mail(mail::Problem),
    /// Nothing here draws files of its type.
    UnknownType,
    Damaged,
    NoSuchPage,
}

impl From<files::Problem> for Problem {
    fn from(p: files::Problem) -> Problem {
        Problem::File(p)
    }
}

impl From<mail::Problem> for Problem {
    fn from(p: mail::Problem) -> Problem {
        Problem::Mail(p)
    }
}

impl From<DocumentError> for Problem {
    fn from(e: DocumentError) -> Problem {
        match e {
            DocumentError::NotADocument | DocumentError::Damaged(_) | DocumentError::TooLarge => Problem::Damaged,
            DocumentError::NoSuchPage => Problem::NoSuchPage,
        }
    }
}

pub type Result<T> = std::result::Result<T, Problem>;

/// What is opened: a file of a volume, or one attached to a letter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Which {
    File(Place),
    Attached { letter: u32, part: usize },
}

/// How a file is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    /// This many pages, and the first's width and height in points.
    Pages { count: usize, size: (usize, usize) },
    Text(String),
}

/// A picture of a page, counted from 1.
pub struct Page {
    pub page: usize,
    pub pages: usize,
    pub png: Vec<u8>,
}

impl Client {
    /// The content of what is opened, and its type.
    fn content(&self, which: &Which) -> Result<(u32, Vec<u8>)> {
        match which {
            Which::File(place) => {
                let (entry, source) = self.files().read(place)?;
                if source.len() > files::MAX_WRAPPED {
                    return Err(files::Problem::TooLarge.into());
                }
                let bytes = source.read_all(files::MAX_WRAPPED as usize).ok_or(files::Problem::Failed)?;
                Ok((entry.file_type, bytes))
            }
            Which::Attached { letter, part } => {
                let item = self.attachment(*letter, *part)?;
                Ok((item.file_type, item.data))
            }
        }
    }

    pub fn open(&self, which: &Which) -> Result<Opened> {
        let (kind, bytes) = self.content(which)?;
        match kind {
            DOCUMENT => {
                let d = Document::open(&bytes)?;
                let size = d.page_size(0)?;
                Ok(Opened::Pages { count: d.pages(), size: (size.width.unsigned_abs() as usize, size.height.unsigned_abs() as usize) })
            }
            INTERPRESS => {
                let first = self.server.spool.preview_master(&bytes, 1)?;
                Ok(Opened::Pages { count: first.pages, size: (612, 792) })
            }
            T_TEXT => {
                let shown = bytes.get(..MAX_TEXT).unwrap_or(&bytes);
                Ok(Opened::Text(xchar::text(xchar::letters(shown)).replace("\r\n", "\n").replace('\r', "\n")))
            }
            _ => Err(Problem::UnknownType),
        }
    }

    /// A picture of page `page` of what is opened, counted from 1; `small`
    /// is for a row of them.
    pub fn page(&self, which: &Which, page: usize, small: bool) -> Result<Page> {
        let (kind, bytes) = self.content(which)?;
        match kind {
            DOCUMENT => {
                let d = Document::open(&bytes)?;
                let p = d.draw(page.checked_sub(1).ok_or(Problem::NoSuchPage)?, &self.server.web.fonts.resources(), View::Printed)?;
                let (w, h) = (p.size.width.unsigned_abs() as usize, p.size.height.unsigned_abs() as usize);
                // Whole pixels are averaged, so a small page has soft gray
                // text and no broken lines.
                let k = if small { (w / SMALL).max(1) } else { 1 };
                let at = |x: usize, y: usize| p.pixels.get(y * w + x).copied().unwrap_or([255; 3]);
                let (sw, sh) = (w.div_ceil(k), h.div_ceil(k));
                let png = picture(sw, sh, |x, y| {
                    let block = (y * k..((y + 1) * k).min(h)).flat_map(|y| (x * k..((x + 1) * k).min(w)).map(move |x| (x, y)));
                    let (sum, n) = block.fold(([0usize; 3], 0usize), |(s, n), (x, y)| (std::array::from_fn(|i| s[i] + usize::from(at(x, y)[i])), n + 1));
                    sum.map(|s| (s / n.max(1)) as u8)
                });
                Ok(Page { page, pages: d.pages(), png })
            }
            INTERPRESS => {
                let v = self.server.spool.preview_master(&bytes, page)?;
                Ok(Page { page, pages: v.pages, png: v.png })
            }
            _ => Err(Problem::UnknownType),
        }
    }
}

impl From<NoPreview> for Problem {
    fn from(p: NoPreview) -> Problem {
        match p {
            NoPreview::Missing => Problem::NoSuchPage,
            NoPreview::Held | NoPreview::NotKept | NoPreview::UnknownFont => Problem::UnknownType,
            NoPreview::Empty(_) | NoPreview::Failed(_) => Problem::Damaged,
        }
    }
}
