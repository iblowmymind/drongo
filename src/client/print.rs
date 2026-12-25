//! The Print Manager's work: the person's documents on the server's
//! printers, waiting and finished, and their pictures.
//!
//! Rule: every document is looked up through [`Client::document`], so that
//! someone else's is no more there than one that does not exist; who
//! administers the server sees them all.

use super::Client;
use crate::chs::Name;
use crate::print::spooler::{Document, NoPreview, Preview, Release};

/// Why something was not done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    NotFound,
    WrongPassword,
    /// It no longer waits, or is not held.
    TooLate,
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

impl Client {
    pub fn printers(&self) -> Result<Vec<String>> {
        Ok(self.server.spool.printers().map_err(|_| Problem::Failed)?.into_iter().map(|p| p.name).collect())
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
            let of = |done| self.server.spool.documents(&p, done).map_err(|_| Problem::Failed);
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
    pub fn preview(&self, id: i64, page: usize) -> std::result::Result<Preview, NoPreview> {
        self.server.spool.preview_document(&self.document(id).map_err(|_| NoPreview::Missing)?, page)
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
