//! The forward queue: messages for mailboxes on other Mail Services, each
//! recipient waiting with the server its mailboxes property names, as
//! SDS 14's `MSQueueReaderImpl.Deliver` puts them in a bucket by server,
//! and what is known of those servers (`MSServerCacheImpl`).
//! `crate::xns::mail::forward` sends them.

use super::routing::{Recipient, Report, PENDING_WAIT};
use super::{Message, Result, Store};
use crate::chs::Name;
use rusqlite::params;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64};
use std::sync::Mutex;

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS forward_queue (
    message INTEGER NOT NULL REFERENCES messages(id),
    server TEXT NOT NULL COLLATE NOCASE,
    recipient TEXT NOT NULL COLLATE NOCASE,
    due INTEGER NOT NULL DEFAULT 0,
    id INTEGER NOT NULL DEFAULT 0,
    report INTEGER NOT NULL DEFAULT 1,
    since INTEGER NOT NULL,
    PRIMARY KEY (message, server, recipient)
);
";

/// How long a message waits when its server is too busy
/// (`MSQueueReaderImpl`'s `delayForwarding`).
const BUSY_WAIT: i64 = 60;

/// How often one server sends on the same forwarded message for the same
/// recipient: servers that each name another would else pass it round for
/// ever.  More than once, as a server that did not hear that it was taken
/// sends it again.
const MAX_RELAYS: usize = 3;
/// How many of the last messages sent on are remembered for that.
const RELAYS_KEPT: usize = 1000;

/// What the sender keeps while the server runs.
#[derive(Default)]
pub struct Runtime {
    /// Whether a sender is at work: one at a time.
    pub sending: AtomicBool,
    /// The Mail Services spoken to since boot, and how it went last.
    contacted: Mutex<Vec<(String, Contact)>>,
    /// Whether they are being asked if they are up, and when they are to be
    /// asked next (Unix seconds; 0 is not yet set).
    pub asking: AtomicBool,
    pub ask_next: AtomicI64,
    /// The last forwarded messages sent on: recipient and message.
    relayed: Mutex<VecDeque<(String, Vec<u8>)>>,
    /// Servers to tell that they no longer know where a user's mailbox is:
    /// [server, user].
    stale: Mutex<Vec<(Name, Name)>>,
}

/// How another Mail Service last answered (`MSServerCache`'s status).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contact {
    Up = 0,
    Down = 1,
}

/// A message to forward to one server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub server: String,
    pub message: Message,
    pub recipients: Vec<Recipient>,
    /// From when its time to be delivered runs: when it was posted, or
    /// when it was sent on from a mailbox that moved.
    pub since: i64,
}

impl Store {
    pub(super) fn queue_to_forward(&self, id: i64, since: i64, server: &str, to: &Recipient) -> Result<()> {
        self.db.lock().execute("INSERT OR IGNORE INTO forward_queue (message, server, recipient, id, report, since) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![id, server, to.name.to_string(), to.id, to.report as u16, since])?;
        self.count_queues();
        Ok(())
    }

    /// Messages on the forward queue, one for each server it goes to.
    pub fn forward_queue_length(&self) -> u64 {
        self.db.lock().query_row("SELECT COUNT(*) FROM (SELECT DISTINCT message, server FROM forward_queue)", [], |r| r.get::<_, i64>(0)).map_or(0, |n| n.max(0) as u64)
    }

    /// The messages whose time has come, by server.
    pub fn due_to_forward(&self, now: i64) -> Result<Vec<Waiting>> {
        let rows: Vec<(String, i64, Recipient, i64)> = {
            let c = self.db.lock();
            let mut q = c.prepare("SELECT server, message, recipient, id, report, since FROM forward_queue WHERE due <= ?1 ORDER BY server, message, recipient")?;
            let v = q.query_map([now], |r| Ok((r.get(0)?, r.get(1)?, Recipient { name: Name::parse(&r.get::<_, String>(2)?, &Name::default()), id: r.get(3)?, report: Report::from_word(r.get(4)?) }, r.get(5)?)))?.collect::<std::result::Result<_, _>>()?;
            v
        };
        let mut out: Vec<Waiting> = Vec::new();
        for (server, id, recipient, since) in rows {
            if let Some(w) = out.last_mut().filter(|w| w.message.id == id && w.server.eq_ignore_ascii_case(&server)) {
                w.recipients.push(recipient);
                w.since = w.since.max(since);
            } else if let Some(message) = self.message(id)? {
                out.push(Waiting { server, message, recipients: vec![recipient], since });
            }
        }
        Ok(out)
    }

    /// Take a message off the queue: its server took it, or it goes
    /// another way.  The message itself stays until it is collected.
    pub fn off_forward_queue(&self, w: &Waiting) -> Result<()> {
        self.db.lock().execute("DELETE FROM forward_queue WHERE message = ?1 AND server = ?2", params![w.message.id, w.server])?;
        self.count_queues();
        Ok(())
    }

    /// The server took a message: it leaves the queue, and goes when
    /// nothing else here holds it.
    pub fn forwarded(&self, w: &Waiting) -> Result<()> {
        // Up first: who sees the queue empty also sees the server as up.
        self.heard_from(&w.server, Contact::Up);
        self.off_forward_queue(w)?;
        self.collect(w.message.id)
    }

    /// The server is too busy: the message stays on the queue a while.
    pub fn forward_later(&self, w: &Waiting, now: i64) -> Result<()> {
        self.db.lock().execute("UPDATE forward_queue SET due = ?3 WHERE message = ?1 AND server = ?2", params![w.message.id, w.server, now + BUSY_WAIT])?;
        Ok(())
    }

    /// The server is down or did not take the message: its recipients go on
    /// the pending queue, to be routed again when that is read next.
    pub fn forward_to_pending(&self, w: &Waiting, now: i64) -> Result<()> {
        for r in &w.recipients {
            self.queue_pending(w.message.id, w.since, now + PENDING_WAIT, r)?;
        }
        self.off_forward_queue(w)
    }

    /// Note how a call to another Mail Service went, logged when it changed
    /// (`LogChange`); one not called yet counts as up.  Mail may be pending
    /// for one that has come up, so the pending queue is read at once
    /// (`ProdServers`).
    pub fn heard_from(&self, server: &str, how: Contact) {
        let was = {
            let mut c = self.forward.contacted.lock().unwrap_or_else(|p| p.into_inner());
            match c.iter_mut().find(|(s, _)| s.eq_ignore_ascii_case(server)) {
                Some((_, known)) => Some(std::mem::replace(known, how)),
                None => {
                    c.push((server.to_string(), how));
                    None
                }
            }
        };
        if was.unwrap_or(Contact::Up) == how {
            return;
        }
        self.log.write(|| format!("{} server, Name: {server}", if how == Contact::Up { "Up" } else { "Down" }));
        if how == Contact::Up {
            let _ = self.pending_now();
        }
    }

    /// Whether another Mail Service was down when last called; it stays so
    /// until it is asked again and answers.
    pub fn is_down(&self, server: &str) -> bool {
        self.contacted().iter().any(|(s, how)| s.eq_ignore_ascii_case(server) && *how == Contact::Down)
    }

    /// Whether a message that `from` forwarded here for a recipient whose
    /// mailbox is on another server may go on there.  If so, `from` is to
    /// be told (`MSQueueReaderImpl.Deliver`'s SendCacheFlush).
    pub fn relay(&self, from: &Name, to: &Name, message: Vec<u8>) -> bool {
        let relay = (to.to_string(), message);
        let mut done = self.forward.relayed.lock().unwrap_or_else(|p| p.into_inner());
        if done.iter().filter(|r| **r == relay).count() >= MAX_RELAYS {
            return false;
        }
        if done.len() >= RELAYS_KEPT {
            done.pop_front();
        }
        done.push_back(relay);
        self.forward.stale.lock().unwrap_or_else(|p| p.into_inner()).push((from.clone(), to.clone()));
        true
    }

    /// The servers to tell of a user's mailbox, each once.
    pub fn take_stale(&self) -> Vec<(Name, Name)> {
        std::mem::take(&mut self.forward.stale.lock().unwrap_or_else(|p| p.into_inner()))
    }

    /// The other Mail Services this one has called since boot.
    pub fn contacted(&self) -> Vec<(String, Contact)> {
        self.forward.contacted.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::super::routing::Destination;
    use super::*;

    #[test]
    fn a_message_waits_a_minute_for_a_busy_server_and_goes_once_taken() {
        let d = std::env::temp_dir().join(format!("drongo-forwardq-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let s = Store::open(&d).unwrap();
        let to = ["John Smith", "Tom Sawyer"].map(|n| Destination::Elsewhere { server: "B:Dunnock:Xerox".into(), to: Recipient { name: Name::new(n, "Dunnock", "Xerox"), id: 7, report: Report::All } });
        let id = s.post("Huck Finn:Dunnock:Xerox", 4, &[], &[(0, vec![0, 0].into())], &to).unwrap();
        assert_eq!((s.forward_queue_length(), s.stats.snapshot().forward.current), (1, 1), "one message for one server");
        let due = s.due_to_forward(1000).unwrap();
        assert_eq!((due.len(), due[0].message.id, due[0].recipients.len()), (1, id, 2));
        assert_eq!((due[0].recipients[0].id, due[0].recipients[0].report), (7, Report::All), "what the sender asked for goes along");
        s.forward_later(&due[0], 1000).unwrap();
        assert!(s.due_to_forward(1059).unwrap().is_empty());
        let again = s.due_to_forward(1060).unwrap();
        s.forward_later(&again[0], 1060).unwrap();
        assert!(s.due_to_forward(1119).unwrap().is_empty(), "as long after the second");
        assert_eq!(s.due_to_forward(1120).unwrap().len(), 1);
        drop(s);
        let s = Store::open(&d).unwrap();
        assert_eq!(s.forward_queue_length(), 1, "the queue is kept across a restart");
        s.forwarded(&s.due_to_forward(1180).unwrap()[0]).unwrap();
        assert_eq!((s.forward_queue_length(), s.message(id).unwrap()), (0, None), "taken: nothing here holds it");
        assert_eq!(s.contacted(), [("B:Dunnock:Xerox".to_string(), Contact::Up)]);
    }

    /// `MSQueueReaderImpl.ForwardMessage`'s Cleanup, `ProdServers`.
    #[test]
    fn mail_for_a_server_that_is_down_is_pending_until_it_is_up() {
        let d = std::env::temp_dir().join(format!("drongo-forwarddown-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let s = Store::open(&d).unwrap();
        let r = Recipient { name: Name::new("John Smith", "Dunnock", "Xerox"), id: 7, report: Report::All };
        s.post("Huck Finn:Dunnock:Xerox", 4, &[], &[(0, vec![0, 0].into())], &[Destination::Elsewhere { server: "B:Dunnock:Xerox".into(), to: r.clone() }]).unwrap();
        let w = &s.due_to_forward(1000).unwrap()[0];
        s.heard_from(&w.server, Contact::Down);
        s.forward_to_pending(w, 1000).unwrap();
        assert_eq!((s.forward_queue_length(), s.pending_queue_length()), (0, 1));
        assert!(s.is_down("b:dunnock:xerox"));
        assert!(s.due_pending(1000 + 150 * 60 - 1).unwrap().is_empty(), "the pending queue is read every 150 minutes");
        let due = &s.due_pending(1000 + 150 * 60).unwrap()[0];
        assert_eq!((due.recipients.as_slice(), due.since), (std::slice::from_ref(&r), w.since));
        s.heard_from("B:Dunnock:Xerox", Contact::Up);
        assert_eq!(s.due_pending(1000).unwrap().len(), 1, "it came up: at once");
    }
}
