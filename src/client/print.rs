//! The Print Manager's work: the person's documents on the server's
//! printers, waiting and finished, and their pictures.
//!
//! Rule: every document is looked up through [`Client::document`], so that
//! someone else's is no more there than one that does not exist; who
//! administers the server sees them all.

use super::letters::typed_name;
use super::Client;
use crate::chs::Name;
use super::documents::{self, Chapter, Which};
use crate::preview;
use crate::print::spooler::{Document, Fineness, NoPreview, Options, Preview, Release, Submitted};
use crate::print::text::Texts;
use crate::print::Paper;
use xerox_documents::{Colors, Printing};

/// Why something was not done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    NotFound,
    WrongPassword,
    /// It no longer waits, or is not held.
    TooLate,
    QueueFull,
    Failed,
}

pub type Result<T> = std::result::Result<T, Problem>;

/// The person's documents.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Documents {
    /// In the order they are printed, printer by printer.
    pub queue: Vec<Document>,
    /// The newest first.
    pub history: Vec<Document>,
}

/// A printer, and what it has in its trays.
#[derive(Clone, Debug, PartialEq)]
pub struct Printer {
    pub name: String,
    pub papers: Vec<Paper>,
}

/// How something is printed.
#[derive(Clone, Debug, PartialEq)]
pub struct How {
    pub printer: String,
    pub copies: u32,
    /// The first and the last; all when none.
    pub pages: Option<(u16, u16)>,
    /// The document's own when none.
    pub paper: Option<Paper>,
    pub two_sided: Option<bool>,
}

/// The documents of a book that print, each with its own share of `pages`,
/// which count through the whole book as it is shown.
fn parts(chapters: &[Chapter], pages: Option<(u16, u16)>) -> Vec<(&Chapter, Option<(u16, u16)>)> {
    let mut before = 0;
    let mut out = Vec::new();
    for c in chapters {
        let count = u16::try_from(c.sizes.len()).unwrap_or(u16::MAX);
        let share = pages.map(|(first, last)| (first.saturating_sub(before).max(1), last.saturating_sub(before).min(count)));
        before = before.saturating_add(count);
        if c.prints && share.is_none_or(|(first, last)| first <= last) {
            out.push((c, share));
        }
    }
    out
}

impl Client {
    pub fn printers(&self) -> Result<Vec<Printer>> {
        let all = self.server.spool.printers().map_err(|_| Problem::Failed)?;
        Ok(all
            .into_iter()
            .map(|p| {
                let mut papers = vec![p.settings.paper];
                papers.extend(p.settings.papers.iter().copied().filter(|x| *x != p.settings.paper));
                Printer { name: p.name, papers }
            })
            .collect())
    }

    /// Queue a file, one attached to a letter, or what a book holds, each
    /// document by itself and in order: the documents' IDs.
    pub fn print(&self, which: &Which, name: &str, how: &How) -> documents::Result<Vec<i64>> {
        let printer = self.server.spool.printer(&how.printer).map_err(|_| Problem::Failed)?.ok_or(Problem::NotFound)?;
        let colors = if printer.model.has_color() { Colors::All } else { Colors::Black };
        let sender = self.user.to_string();
        let master = |which: &Which, name: &str| -> documents::Result<Vec<u8>> {
            Ok(self.contents(which)?.master(&self.server, Printing { name: &typed_name(name), sender: &typed_name(&sender), colors })?)
        };
        // Every master is made before the first is queued: a book is
        // printed whole or not at all.
        let masters = match self.book(which)? {
            None => vec![(name.to_string(), how.pages, master(which, name)?)],
            Some((place, chapters)) => parts(&chapters, how.pages)
                .into_iter()
                .map(|(c, pages)| Ok((c.entry.name.clone(), pages, master(&Which::File(place.child(&c.entry.key)), &c.entry.name)?)))
                .collect::<documents::Result<_>>()?,
        };
        if masters.is_empty() {
            return Err(preview::Problem::UnknownType.into());
        }
        let mut ids = Vec::new();
        for (name, pages, master) in &masters {
            let options = Options { pages: *pages, two_sided: how.two_sided, paper: how.paper, ..Options::default() };
            let why = match self.server.spool.submit_with(&how.printer, master.as_slice(), name, &sender, Some(how.copies), &options) {
                Ok(Submitted::Queued(id)) => {
                    ids.push(id);
                    continue;
                }
                Ok(Submitted::QueueFull) => Problem::QueueFull,
                Err(_) => Problem::Failed,
            };
            for id in ids {
                let _ = self.server.spool.cancel(id);
            }
            return Err(why.into());
        }
        Ok(ids)
    }

    /// Whether a document is the person's.  A sender given without a
    /// domain is one of the server's.
    fn sent(&self, d: &Document) -> bool {
        let (domain, organization) = self.server.domain();
        !d.sender.trim().is_empty() && Name::parse(&d.sender, &Name::new("", &domain, &organization)).same(&self.user)
    }

    pub fn documents(&self) -> Result<Documents> {
        let all = self.administers();
        let mut out = Documents::default();
        for p in self.printers()? {
            let of = |done| self.server.spool.documents(&p.name, done).map_err(|_| Problem::Failed);
            let mine = |d: &Document| all || self.sent(d);
            out.queue.extend(of(false)?.into_iter().filter(mine));
            out.history.extend(of(true)?.into_iter().filter(|d| d.status.is_final() && mine(d)));
        }
        out.history.sort_by_key(|d| std::cmp::Reverse((d.finished, d.id)));
        Ok(out)
    }

    fn document(&self, id: i64) -> Result<Document> {
        let d = self.server.spool.document(id).map_err(|_| Problem::Failed)?.ok_or(Problem::NotFound)?;
        if self.sent(&d) || self.administers() { Ok(d) } else { Err(Problem::NotFound) }
    }

    /// A picture of page `page` of a document, counted from 1.
    pub fn preview(&self, id: i64, page: usize, fineness: Fineness) -> std::result::Result<Preview, NoPreview> {
        self.server.spool.preview_document(&self.document(id).map_err(|_| NoPreview::Missing)?, page, fineness)
    }

    /// What a document says from page `page` on.
    pub fn text(&self, id: i64, page: usize) -> std::result::Result<Texts, NoPreview> {
        self.server.spool.document_text(&self.document(id).map_err(|_| NoPreview::Missing)?, page)
    }

    /// The printed copy of a finished document, a PDF.
    pub fn printed(&self, id: i64) -> Result<Vec<u8>> {
        std::fs::read(self.server.spool.history_file(&self.document(id)?)).map_err(|_| Problem::NotFound)
    }

    pub fn cancel(&self, id: i64) -> Result<()> {
        self.document(id)?;
        match self.server.spool.cancel(id) {
            Ok(true) => Ok(()),
            Ok(false) => Err(Problem::TooLate),
            Err(_) => Err(Problem::Failed),
        }
    }

    /// Print a held document, given its password.
    pub fn release(&self, id: i64, password: &str) -> Result<()> {
        self.document(id)?;
        match self.server.spool.release(id, password).map_err(|_| Problem::Failed)? {
            Release::Released => Ok(()),
            Release::WrongPassword => Err(Problem::WrongPassword),
            Release::NotHeld => Err(Problem::TooLate),
        }
    }
}
