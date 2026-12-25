//! The Mail Manager's work: showing the person's mailbox.
//!
//! Rule: nothing here changes a message.  It stays new until the
//! workstation takes it, whatever was read in the browser, and no Inbasket
//! session is opened that would keep the workstation out.

use super::Client;
use crate::mail::format::{self, Heading};
use crate::mail::{heading, Delivery};
use crate::pcfa::Item;
use crate::xns::filing::serial;

/// A message as the list has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// Its index in the mailbox, which no other message ever gets.
    pub index: u32,
    pub from: String,
    pub subject: String,
    /// When it was posted, in seconds since 1970.
    pub posted: i64,
    /// Whether the workstation has not taken it yet.
    pub new: bool,
    pub attached: bool,
}

/// A message opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Letter {
    pub summary: Summary,
    pub to: Vec<String>,
    pub copies: Vec<String>,
    pub note: String,
    pub size: u64,
    /// The body parts that are files.
    pub attachments: Vec<usize>,
}

/// Why a message or a file of it is not shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The person has no mailbox here.
    NoMailbox,
    /// It is no longer there.
    NotFound,
    /// The attached file cannot be read.
    Damaged,
    Failed,
}

pub type Result<T> = std::result::Result<T, Problem>;

fn is_note(kind: u32) -> bool {
    matches!(kind, heading::MULTINATIONAL_NOTE | heading::IA5_NOTE)
}

/// The body parts still there that are neither the heading nor a note.
fn files(d: &Delivery) -> impl Iterator<Item = usize> + '_ {
    d.message.parts.iter().enumerate().filter(|(n, (kind, _))| !is_note(*kind) && !(*n == 0 && *kind == heading::HEADING_PART) && !gone(d, *n)).map(|(n, _)| n)
}

fn gone(d: &Delivery, part: usize) -> bool {
    u16::try_from(part).is_ok_and(|p| d.deleted_parts.contains(&p))
}

impl Client {
    fn deliveries(&self) -> Result<Vec<Delivery>> {
        let name = self.user.to_string();
        if !self.server.mail.has_mailbox(&name) {
            return Err(Problem::NoMailbox);
        }
        self.server.mail.deliveries(&name).map_err(|_| Problem::Failed)
    }

    fn delivery(&self, index: u32) -> Result<Delivery> {
        self.deliveries()?.into_iter().find(|d| d.index == index).ok_or(Problem::NotFound)
    }

    fn heading(&self, d: &Delivery) -> Heading {
        match d.message.parts.first() {
            Some((heading::HEADING_PART, _)) => self.server.mail.part(&d.message, 0).map(|b| Heading::decode(&b)).unwrap_or_default(),
            Some(_) | None => Heading::default(),
        }
    }

    fn summary(&self, d: &Delivery, h: &Heading) -> Summary {
        Summary {
            index: d.index,
            from: h.originator.clone().unwrap_or_else(|| d.message.originator.clone()),
            subject: h.subject.clone(),
            posted: d.message.posted,
            new: !d.known,
            attached: files(d).next().is_some(),
        }
    }

    /// The person's messages, the newest first.
    pub fn inbox(&self) -> Result<Vec<Summary>> {
        Ok(self.deliveries()?.iter().rev().map(|d| self.summary(d, &self.heading(d))).collect())
    }

    pub fn letter(&self, index: u32) -> Result<Letter> {
        let d = self.delivery(index)?;
        let h = self.heading(&d);
        let mut note = String::new();
        for (n, _) in d.message.parts.iter().enumerate().filter(|(n, (kind, _))| is_note(*kind) && !gone(&d, *n)) {
            note.push_str(&format::note_text(&self.server.mail.part(&d.message, n).map_err(|_| Problem::Failed)?).replace('\r', "\n"));
        }
        Ok(Letter { summary: self.summary(&d, &h), to: h.to, copies: h.copies, note, size: d.message.parts.iter().map(|(_, n)| u64::from(*n)).sum(), attachments: files(&d).collect() })
    }

    /// An attached file, with what is in it if it is a folder.
    pub fn attachment(&self, index: u32, part: usize) -> Result<Item> {
        let d = self.delivery(index)?;
        if !files(&d).any(|n| n == part) {
            return Err(Problem::NotFound);
        }
        serial::read(&self.server.mail.part(&d.message, part).map_err(|_| Problem::Failed)?).ok_or(Problem::Damaged)
    }
}
