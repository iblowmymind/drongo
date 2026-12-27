//! Files opened for reading (`crate::preview`): one of a volume, one
//! attached to a letter, or a book or a stack of cards with all it holds.

use super::files::{self, Entry, Kind, Place};
use super::{letters, mail, print, Client};
use crate::preview::{self, BOOKS, Contents, Page, PageSize};
use crate::print::text::Texts;
use crate::xns::filing::attributes as fa;
use crate::xns::xchar;
use xerox_documents::icon::Dot;
use xerox_documents::{Beside, BASE_VIEW, STACK, VIEW, VIEW_NUMBER};

/// In baskets, without new mail and with it.
const IN_BASKETS: [u32; 3] = [4225, 4355, 4416];

/// Why a file cannot be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    File(files::Problem),
    Mail(mail::Problem),
    Print(print::Problem),
    Preview(preview::Problem),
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

impl From<preview::Problem> for Problem {
    fn from(p: preview::Problem) -> Problem {
        Problem::Preview(p)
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
    File(preview::Opened),
    /// What it holds, in order.
    Book(Vec<Chapter>),
}

/// A document of a book; `sizes` is empty if it cannot be shown, and
/// `prints` is whether a printer takes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chapter {
    pub entry: Entry,
    pub sizes: Vec<PageSize>,
    pub prints: bool,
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

    fn bytes(&self, place: &Place) -> Result<(Entry, Vec<u8>)> {
        let (entry, source) = self.files().read(place)?;
        if source.len() > files::MAX_WRAPPED {
            return Err(files::Problem::TooLarge.into());
        }
        Ok((entry, source.read_all(files::MAX_WRAPPED as usize).ok_or(files::Problem::Failed)?))
    }

    /// What is opened, whatever it is.
    pub(super) fn contents(&self, which: &Which) -> Result<Contents> {
        Ok(match which {
            Which::File(place) => {
                let of = self.files().find_entry(place)?;
                if of.kind == Kind::Folder && of.file_type == STACK {
                    let made = |place: &Place| self.files().attribute(place, fa::CREATED_ON).and_then(|v| fa::read_long(&v).ok()).unwrap_or(0);
                    let mut all = Vec::new();
                    for e in self.files().list(place)?.iter().filter(|e| e.kind == Kind::File) {
                        let place = place.child(&e.key);
                        all.push((e.file_type, made(&place), self.bytes(&place)?.1));
                    }
                    return Ok(Contents::stack(all.into_iter())?);
                }
                let (entry, bytes) = self.bytes(place)?;
                if entry.file_type == VIEW {
                    let folder = place.parent().ok_or(files::Problem::NotFound)?;
                    let base = self.files().list(&folder)?.into_iter().find(|e| e.file_type == BASE_VIEW).ok_or(files::Problem::NotFound)?;
                    Contents::view(self.bytes(&folder.child(&base.key))?.1, self.files().attribute(place, VIEW_NUMBER))?
                } else {
                    Contents::of(entry.file_type, bytes, Beside::read(|number| self.files().attribute(place, number)))?
                }
            }
            Which::Attached { letter, part } => {
                let mut item = self.attachment(*letter, *part)?;
                let beside = Beside::read(|number| item.extended.remove(&number));
                Contents::of(item.file_type, item.data, beside)?
            }
        })
    }

    pub fn open(&self, which: &Which) -> Result<Opened> {
        Ok(match self.book(which)? {
            Some((_, chapters)) => Opened::Book(chapters),
            None => Opened::File(self.contents(which)?.open(&self.server)?),
        })
    }

    /// Where a book is and what it holds, in order; none for a file or a
    /// stack of cards, and any other folder is not opened.
    pub(super) fn book<'a>(&self, which: &'a Which) -> Result<Option<(&'a Place, Vec<Chapter>)>> {
        let Which::File(place) = which else { return Ok(None) };
        let e = self.files().find_entry(place)?;
        if e.kind != Kind::Folder {
            return Ok(None);
        }
        if e.file_type == STACK {
            return Ok(None);
        }
        if !BOOKS.contains(&e.file_type) {
            return Err(preview::Problem::UnknownType.into());
        }
        let chapter = |entry: Entry| {
            let (sizes, prints) = match self.open(&Which::File(place.child(&entry.key))) {
                Ok(Opened::File(preview::Opened::Pages { sizes, prints })) => (sizes, prints),
                Ok(Opened::File(preview::Opened::Picture(_) | preview::Opened::Text(_)) | Opened::Book(_)) | Err(_) => (Vec::new(), false),
            };
            Chapter { entry, sizes, prints }
        };
        Ok(Some((place, self.files().chapters(place)?.into_iter().map(chapter).collect())))
    }

    /// A picture of page `page` of what is opened, counted from 1; `small`
    /// is for a row of them.
    pub fn page(&self, which: &Which, page: usize, small: bool) -> Result<Page> {
        // A book is known by its first page.
        if let (Which::File(place), 1, true) = (which, page, small) {
            let e = self.files().find_entry(place)?;
            if e.kind == Kind::Folder && BOOKS.contains(&e.file_type) {
                let first = self.files().chapters(place)?.into_iter().find(|c| c.kind != Kind::Folder).ok_or(preview::Problem::NoSuchPage)?;
                return self.page(&Which::File(place.child(&first.key)), 1, true);
            }
        }
        Ok(self.contents(which)?.page(&self.server, page, small)?)
    }

    /// What the pages from `page` on say, as many as go in an answer.
    pub fn document_text(&self, which: &Which, page: usize) -> Result<Texts> {
        Ok(self.contents(which)?.text(&self.server, page)?)
    }
}
