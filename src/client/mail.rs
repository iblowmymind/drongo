//! The Mail Manager's work: the person's mailbox, and what they send.
//!
//! Rule: reading changes nothing.  A message stays new until the
//! workstation takes it, whatever was read in the browser.  Only
//! [`Client::discard`], which the person is asked about, takes one out.

use super::{letters, Client};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::mail::format::{self, Heading};
use crate::mail::policy::Op;
use crate::mail::routing::{Recipient, Report};
use crate::mail::sessions::Session;
use crate::mail::{heading, Body, Delivery};
use crate::pcfa::Item;
use crate::server::Run;
use crate::xns::filing::serial;
use crate::xns::mail::routing::{Mail, Router};
use std::collections::BTreeSet;

/// The most names a message is sent to, before lists are expanded.
const MAX_NAMES: usize = 200;
/// The most of a note or a subject, in the bytes of its string.
const MAX_NOTE: usize = 60_000;
const MAX_SUBJECT: usize = 200;
/// How many names are suggested.
const SUGGESTED: usize = 8;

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
    /// Who an answer goes to, if not the sender.
    pub reply_to: Vec<String>,
    pub note: String,
    pub size: u64,
    /// The body parts that are files.
    pub attachments: Vec<usize>,
}

/// A message to send.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub to: Vec<String>,
    pub copies: Vec<String>,
    pub subject: String,
    pub note: String,
    /// The files of a message in the mailbox that go with it: its index and
    /// their body parts.
    pub forwarded: Option<(u32, Vec<usize>)>,
}

/// Why something was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The person has no mailbox here.
    NoMailbox,
    /// It is no longer there.
    NotFound,
    /// The attached file cannot be read.
    Damaged,
    /// The Mail Service is not started, or takes no messages now.
    NoService,
    /// A workstation has the mailbox open.
    InUse,
    NoRecipient,
    /// Nobody of these names can be sent mail.
    Unknown(Vec<String>),
    /// Characters no workstation has.
    Characters(String),
    TooLong,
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
            subject: letters::read(&h.subject),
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
            note.push_str(&letters::read(&format::note_text(&self.server.mail.part(&d.message, n).map_err(|_| Problem::Failed)?)));
        }
        self.server.mail.note_opened(&self.user.to_string(), index).map_err(|_| Problem::Failed)?;
        Ok(Letter { summary: self.summary(&d, &h), to: h.to, copies: h.copies, reply_to: h.reply_to, note, size: d.message.parts.iter().map(|(_, n)| u64::from(*n)).sum(), attachments: files(&d).collect() })
    }

    /// An attached file, with what is in it if it is a folder.
    pub fn attachment(&self, index: u32, part: usize) -> Result<Item> {
        let d = self.delivery(index)?;
        if !files(&d).any(|n| n == part) {
            return Err(Problem::NotFound);
        }
        serial::read(&self.server.mail.part(&d.message, part).map_err(|_| Problem::Failed)?).ok_or(Problem::Damaged)
    }

    /// Send a message as a workstation posts one: a heading, a note and the
    /// files forwarded.  Nothing is sent if any name is refused.
    pub fn send(&self, draft: &Draft) -> Result<()> {
        let server = &self.server;
        if server.state(Service::Mail) != Some(Run::Started) {
            return Err(Problem::NoService);
        }
        let _running = server.mail.policy.begin(Op::ClientInput).map_err(|_| Problem::NoService)?;
        let here = Name::parse(&server.name(), &Name::default());
        let router = Router { store: &server.mail, db: &server.chs, here: &here, network: Some(&server.client) };
        let mut unknown = Vec::new();
        let mut recipients: Vec<Recipient> = Vec::new();
        let mut names = |typed: &[String]| -> Vec<String> {
            let mut all: Vec<Name> = Vec::new();
            for t in typed.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
                let name = letters::typed(t).ok().map(|t| Name::parse(&t, &self.user)).map(|n| server.chs.distinguished(&n).unwrap_or(n));
                let r = name.map(|name| Recipient { name, id: 0, report: Report::NonDelivery }).filter(|r| router.refusal(&self.user, r, true).is_none());
                let Some(r) = r else {
                    unknown.push(t.to_string());
                    continue;
                };
                if !all.iter().any(|n| n.same(&r.name)) {
                    all.push(r.name.clone());
                }
                if !recipients.iter().any(|x| x.name.same(&r.name)) {
                    recipients.push(r);
                }
            }
            all.iter().map(Name::to_string).collect()
        };
        if draft.to.len() + draft.copies.len() > MAX_NAMES {
            return Err(Problem::TooLong);
        }
        let (to, copies) = (names(&draft.to), names(&draft.copies));
        if !unknown.is_empty() {
            return Err(Problem::Unknown(unknown));
        }
        if recipients.is_empty() {
            return Err(Problem::NoRecipient);
        }
        let subject = letters::typed(&draft.subject.replace(['\r', '\n'], " ")).map_err(Problem::Characters)?;
        let note = letters::typed(&draft.note).map_err(Problem::Characters)?;
        if subject.chars().count() > MAX_SUBJECT || note.chars().count() > MAX_NOTE {
            return Err(Problem::TooLong);
        }
        let h = Heading { originator: Some(self.user.to_string()), to, copies, reply_to: Vec::new(), subject };
        let mut parts: Vec<(u32, Body)> = vec![(heading::HEADING_PART, h.encode().into()), (heading::MULTINATIONAL_NOTE, format::note(&note).into())];
        if let Some((index, which)) = &draft.forwarded {
            let d = self.delivery(*index)?;
            for n in which.iter().copied().collect::<BTreeSet<_>>() {
                let (kind, _) = d.message.parts.get(n).filter(|_| files(&d).any(|f| f == n)).ok_or(Problem::NotFound)?;
                parts.push((*kind, server.mail.part(&d.message, n).map_err(|_| Problem::Failed)?.into()));
            }
        }
        let mail = Mail { originator: Some(&self.user), return_to: Some(&self.user), contents_type: heading::STANDARD_MESSAGE, optional: &[0, 0], parts: &parts };
        router.post(mail, &recipients).map(|_| ()).map_err(|_| Problem::Failed)
    }

    /// Take messages out of the mailbox for good, as a workstation's
    /// Inbasket session does at its end.
    pub fn discard(&self, which: &[u32]) -> Result<()> {
        let mail = &self.server.mail;
        let deleted: BTreeSet<u32> = self.deliveries()?.iter().map(|d| d.index).filter(|i| which.contains(i)).collect();
        if deleted.is_empty() {
            return Err(Problem::NotFound);
        }
        let mailbox = self.user.to_string();
        if mail.sessions.holder(&mailbox).is_some() {
            return Err(Problem::InUse);
        }
        // The mailbox is held meanwhile, so a workstation logging on does
        // not see messages that go.
        let running = mail.policy.begin(Op::Logon).map_err(|_| Problem::NoService)?;
        let held = mail.sessions.open(Session::Inbasket { mailbox: mailbox.clone(), deleted: BTreeSet::new() }, self.user.clone(), running).ok_or(Problem::NoService)?;
        let done = deleted.iter().try_for_each(|i| mail.delete(&mailbox, *i, *i));
        mail.sessions.end(held, |_| true);
        done.map_err(|_| Problem::Failed)
    }

    /// Users and lists whose names have `part` in them, in the domain it
    /// names or the person's own.
    pub fn suggest(&self, part: &str) -> Vec<String> {
        let Ok(part) = letters::typed(&part.replace('*', "")) else { return Vec::new() };
        let mut pattern = Name::parse(&part, &self.user);
        if pattern.object.is_empty() {
            return Vec::new();
        }
        let start = pattern.object.to_lowercase();
        pattern.object = format!("*{}*", pattern.object);
        let mut found: Vec<String> = [property::MAILBOXES, property::MEMBERS].iter().flat_map(|p| self.server.chs.list_objects(&pattern, *p).unwrap_or_default()).collect();
        found.sort_by_key(|n| (!n.to_lowercase().starts_with(&start), n.to_lowercase()));
        found.dedup();
        found.into_iter().take(SUGGESTED).map(|object| Name { object, ..pattern.clone() }.to_string()).collect()
    }
}
