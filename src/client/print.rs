//! The Print Manager's work: the person's documents on the server's
//! printers, waiting and finished, and their pictures.
//!
//! Rule: every document is looked up through [`Client::document`], so that
//! someone else's is no more there than one that does not exist; who
//! administers the server sees them all.

use super::letters::typed_name;
use super::Client;
use crate::chs::Name;
use super::documents::{self, Which};
use crate::preview;
use crate::print::spooler::{Document, Fineness, NoPreview, Options, Preview, Release, Submitted};
use crate::print::text::Texts;
use crate::print::Paper;
use xerox_documents::{bound, Colors, Printing};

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

/// Of a book's documents, each with its pages and whether it prints: which
/// of the pages that print `pages` are, which count through the whole
/// book as it is shown; none if they are of documents that do not print.
fn printed(chapters: &[(usize, bool)], (first, last): (u16, u16)) -> Option<(u16, u16)> {
    let before = |page: u16| chapters.iter().flat_map(|&(pages, prints)| std::iter::repeat_n(prints, pages)).take(page.into()).filter(|prints| *prints).count();
    let (first, last) = (before(first.saturating_sub(1)) + 1, before(last));
    if first > last {
        return None;
    }
    Some((u16::try_from(first).ok()?, u16::try_from(last).ok()?))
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

    /// Queue a file, one attached to a letter, or what a book holds as one
    /// document, as GlobalView prints a book: the document's ID.
    pub fn print(&self, which: &Which, name: &str, how: &How) -> documents::Result<i64> {
        let printer = self.server.spool.printer(&how.printer).map_err(|_| Problem::Failed)?.ok_or(Problem::NotFound)?;
        let colors = if printer.model.has_color() { Colors::All } else { Colors::Black };
        let sender = self.user.to_string();
        let master = |which: &Which, name: &str| -> documents::Result<Vec<u8>> {
            Ok(self.contents(which)?.master(&self.server, Printing { name: &typed_name(name), sender: &typed_name(&sender), colors })?)
        };
        let (master, pages) = match self.book(which)? {
            None => (master(which, name)?, how.pages),
            Some((place, chapters)) => {
                let none = preview::Problem::UnknownType;
                let pages = how.pages.map(|pages| printed(&chapters.iter().map(|c| (c.sizes.len(), c.prints)).collect::<Vec<_>>(), pages).ok_or(none)).transpose()?;
                let masters = chapters
                    .iter()
                    .filter(|c| c.prints)
                    .map(|c| master(&Which::File(place.child(&c.entry.key)), &c.entry.name))
                    .collect::<documents::Result<Vec<_>>>()?;
                if masters.is_empty() {
                    return Err(none.into());
                }
                (bound(&masters).ok_or(none)?, pages)
            }
        };
        let options = Options { pages, two_sided: how.two_sided, paper: how.paper, ..Options::default() };
        match self.server.spool.submit_with(&how.printer, master.as_slice(), name, &sender, Some(how.copies), &options) {
            Ok(Submitted::Queued(id)) => Ok(id),
            Ok(Submitted::QueueFull) => Err(Problem::QueueFull.into()),
            Err(_) => Err(Problem::Failed.into()),
        }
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

#[cfg(test)]
mod tests {
    use super::printed;

    #[test]
    fn pages_of_what_does_not_print_are_passed_over() {
        let book = [(2, true), (3, false), (4, true)];
        assert_eq!(printed(&book, (1, 9)), Some((1, 6)));
        assert_eq!(printed(&book, (2, 6)), Some((2, 3)));
        assert_eq!(printed(&book, (3, 5)), None);
        assert_eq!(printed(&book, (4, 40)), Some((3, 6)));
        assert_eq!(printed(&book, (10, 12)), None);
    }
}
