//! Files opened for reading: Star, ViewPoint and GlobalView documents
//! drawn as the workstation's screen shows them (`xerox_documents`),
//! Interpress masters as they print, and text.
//!
//! Pages leave here as pictures and text as text, so nothing in a file can
//! do anything where it is shown.

use super::files::{self, Entry, Kind, Place};
use super::{letters, mail, print, Client};
use crate::print::spooler::{picture, NoPreview};
use crate::xns::filing::attributes::T_TEXT;
use crate::xns::xchar;
use xerox_documents::icon::Dot;
use xerox_documents::{Document, DocumentError, View};

/// The file types a document has.
const DOCUMENT: u32 = 4353;
pub(super) const INTERPRESS: u32 = 4361;
/// Books and shared books of ViewPoint and of GlobalView, and the shared
/// ones as they stand in a drawer.
const BOOKS: [u32; 5] = [4444, 4534, 4531, 5152, 5640];
/// In baskets, without new mail and with it.
const IN_BASKETS: [u32; 3] = [4225, 4355, 4416];
/// The most text shown, in bytes.
const MAX_TEXT: usize = 1 << 20;
/// The width of a small picture, in pixels at least.
const SMALL: usize = 360;

/// Why a file cannot be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    File(files::Problem),
    Mail(mail::Problem),
    Print(print::Problem),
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

impl From<print::Problem> for Problem {
    fn from(p: print::Problem) -> Problem {
        Problem::Print(p)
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
    /// The width and the height of each page, in points.
    Pages { sizes: Vec<PageSize>, prints: bool },
    Text(String),
    /// What it holds, in order.
    Book(Vec<Chapter>),
}

/// A width and a height, in points.
pub type PageSize = (usize, usize);

/// A document of a book; `sizes` is empty if it cannot be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chapter {
    pub entry: Entry,
    pub sizes: Vec<PageSize>,
}

/// A picture of a page, counted from 1.
pub struct Page {
    pub page: usize,
    pub pages: usize,
    pub png: Vec<u8>,
}

/// An icon as the workstation shows it, 72 by 72 pixels with the name in
/// it: a bit for each pixel that is ink, and for each that is not desktop.
pub struct Icon {
    pub ink: Vec<u8>,
    pub mask: Vec<u8>,
}

impl Client {
    /// The icon of a file; none before icons are installed.
    pub fn icon(&self, file_type: u32, name: &str) -> Option<Icon> {
        // An in basket is named for a person or a list, and shows the
        // object alone.
        let name = if IN_BASKETS.contains(&file_type) { name.split(':').next().unwrap_or(name) } else { name };
        let codes: Vec<u16> = xchar::codes(&letters::typed_name(name).into_iter().map(char::from).collect::<String>()).collect();
        let dots = self.server.web.fonts.resources().icon(file_type, &codes)?;
        let bits = |on: fn(&Dot) -> bool| dots.chunks(8).map(|eight| eight.iter().enumerate().fold(0, |byte, (n, d)| byte | u8::from(on(d)) << (7 - n))).collect();
        Some(Icon { ink: bits(|d| *d == Dot::Ink), mask: bits(|d| *d != Dot::Clear) })
    }

    /// Its small picture for a list: 13 rows, the first column in the
    /// highest bit.
    pub fn small_icon(&self, file_type: u32) -> Option<Vec<u16>> {
        self.server.web.fonts.resources().icons.small(file_type).map(<[u16]>::to_vec)
    }

    /// The content of what is opened, and its type.
    pub(super) fn content(&self, which: &Which) -> Result<(u32, Vec<u8>)> {
        match which {
            Which::File(place) => {
                let (entry, source) = self.files().read(place)?;
                if source.len() > files::MAX_WRAPPED {
                    return Err(files::Problem::TooLarge.into());
                }
                let bytes = source.read_all(files::MAX_WRAPPED as usize).ok_or(files::Problem::Failed)?;
                let kind = if entry.file_type == files::MAIL_NOTE && !bytes.is_empty() { T_TEXT } else { entry.file_type };
                Ok((kind, bytes))
            }
            Which::Attached { letter, part } => {
                let item = self.attachment(*letter, *part)?;
                Ok((item.file_type, item.data))
            }
        }
    }

    pub fn open(&self, which: &Which) -> Result<Opened> {
        if let Which::File(place) = which {
            let e = self.files().find_entry(place)?;
            if e.kind == Kind::Folder {
                if !BOOKS.contains(&e.file_type) {
                    return Err(Problem::UnknownType);
                }
                let sizes = |key: &str| match self.open(&Which::File(place.child(key))) {
                    Ok(Opened::Pages { sizes, .. }) => sizes,
                    Ok(Opened::Text(_) | Opened::Book(_)) | Err(_) => Vec::new(),
                };
                return Ok(Opened::Book(self.files().chapters(place)?.into_iter().map(|entry| Chapter { sizes: sizes(&entry.key), entry }).collect()));
            }
        }
        let (kind, bytes) = self.content(which)?;
        match kind {
            DOCUMENT => {
                let d = Document::open(&bytes)?;
                self.server.web.note_missing(d.missing(&self.server.web.fonts.resources()));
                let sizes = (0..d.pages()).map(|n| d.page_size(n).map(|s| (s.width.unsigned_abs() as usize, s.height.unsigned_abs() as usize))).collect::<std::result::Result<_, _>>()?;
                Ok(Opened::Pages { sizes, prints: false })
            }
            INTERPRESS => {
                let first = self.server.spool.preview_master(&bytes, 1)?;
                Ok(Opened::Pages { sizes: vec![(612, 792); first.pages], prints: true })
            }
            T_TEXT => {
                let shown: String = bytes.get(..MAX_TEXT).unwrap_or(&bytes).iter().map(|b| char::from(*b)).collect();
                Ok(Opened::Text(letters::read(&shown.replace("\r\n", "\r"))))
            }
            _ => Err(Problem::UnknownType),
        }
    }

    /// A picture of page `page` of what is opened, counted from 1; `small`
    /// is for a row of them.
    pub fn page(&self, which: &Which, page: usize, small: bool) -> Result<Page> {
        // A book is known by its first page.
        if let (Which::File(place), 1, true) = (which, page, small) {
            let e = self.files().find_entry(place)?;
            if e.kind == Kind::Folder && BOOKS.contains(&e.file_type) {
                let first = self.files().chapters(place)?.into_iter().find(|c| c.kind != Kind::Folder).ok_or(Problem::NoSuchPage)?;
                return self.page(&Which::File(place.child(&first.key)), 1, true);
            }
        }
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
