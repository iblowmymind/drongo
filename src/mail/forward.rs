//! The forward queue: messages for mailboxes on other Mail Services, each
//! recipient waiting with the server its mailboxes property names, as
//! SDS 14's `MSQueueReaderImpl.Deliver` puts them in a bucket by server.
//! `crate::xns::mail::forward` sends them.

use super::{Message, Result, Store};
use rusqlite::params;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS forward_queue (
    message INTEGER NOT NULL REFERENCES messages(id),
    server TEXT NOT NULL COLLATE NOCASE,
    recipient TEXT NOT NULL COLLATE NOCASE,
    due INTEGER NOT NULL DEFAULT 0,
    wait INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (message, server, recipient)
);
";

/// What a recipient on the forward queue is written as among a posting's
/// mailboxes: this, the server, a line end, the recipient.
const QUEUED: &str = "forward!";
/// How long a message waits after a first try that failed, and the most it
/// waits after more, doubling (Drongo's figures: SDS's were not read).
const FIRST_WAIT: i64 = 60;
const LONGEST_WAIT: i64 = 60 * 60;

/// A recipient whose mailbox is on `server`, as a posting names it.
pub fn target(server: &str, recipient: &str) -> String {
    format!("{QUEUED}{server}\n{recipient}")
}

/// The server and recipient of a target; None for any other mailbox.
pub fn read_target(to: &str) -> Option<(&str, &str)> {
    to.strip_prefix(QUEUED)?.split_once('\n')
}

/// What the sender keeps while the server runs.
#[derive(Default)]
pub struct Runtime {
    /// Whether a sender is at work: one at a time.
    pub sending: AtomicBool,
    /// The Mail Services spoken to since boot, and how it went last.
    contacted: Mutex<Vec<(String, Contact)>>,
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
    pub recipients: Vec<String>,
}

impl Store {
    pub(super) fn queue_to_forward(&self, id: i64, server: &str, recipient: &str) -> Result<()> {
        self.db.lock().execute("INSERT OR IGNORE INTO forward_queue (message, server, recipient) VALUES (?1, ?2, ?3)", params![id, server, recipient])?;
        self.count_forward_queue();
        Ok(())
    }

    /// Messages on the forward queue, one for each server it goes to.
    pub fn forward_queue_length(&self) -> u64 {
        self.db.lock().query_row("SELECT COUNT(*) FROM (SELECT DISTINCT message, server FROM forward_queue)", [], |r| r.get::<_, i64>(0)).map_or(0, |n| n.max(0) as u64)
    }

    /// Say the queue's length to the counts Show Status and Show History
    /// give.
    pub(super) fn count_forward_queue(&self) {
        self.stats.queues(0, self.forward_queue_length(), 0);
    }

    /// The messages whose time has come, by server.
    pub fn due_to_forward(&self, now: i64) -> Result<Vec<Waiting>> {
        let rows: Vec<(String, i64, String)> = {
            let c = self.db.lock();
            let mut q = c.prepare("SELECT server, message, recipient FROM forward_queue WHERE due <= ?1 ORDER BY server, message, recipient")?;
            let v = q.query_map([now], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
            v
        };
        let mut out: Vec<Waiting> = Vec::new();
        for (server, id, recipient) in rows {
            if let Some(w) = out.last_mut().filter(|w| w.message.id == id && w.server.eq_ignore_ascii_case(&server)) {
                w.recipients.push(recipient);
            } else if let Some(message) = self.message(id)? {
                out.push(Waiting { server, message, recipients: vec![recipient] });
            }
        }
        Ok(out)
    }

    /// The server took a message: it leaves the queue, and goes when
    /// nothing else here holds it.
    pub fn forwarded(&self, w: &Waiting) -> Result<()> {
        self.db.lock().execute("DELETE FROM forward_queue WHERE message = ?1 AND server = ?2", params![w.message.id, w.server])?;
        self.heard_from(&w.server, Contact::Up);
        self.count_forward_queue();
        self.collect(w.message.id)
    }

    /// A try failed: the message waits, longer after each try.
    pub fn forward_later(&self, w: &Waiting, now: i64) -> Result<()> {
        self.db.lock().execute(
            "UPDATE forward_queue SET wait = MIN(MAX(wait * 2, ?3), ?4), due = ?5 + MIN(MAX(wait * 2, ?3), ?4) WHERE message = ?1 AND server = ?2",
            params![w.message.id, w.server, FIRST_WAIT, LONGEST_WAIT, now],
        )?;
        Ok(())
    }

    /// Send what waits on the queue at the next chance, not when its wait
    /// is over.
    pub fn forward_now(&self) -> Result<()> {
        self.db.lock().execute("UPDATE forward_queue SET due = 0", [])?;
        Ok(())
    }

    /// Note how a call to another Mail Service went.
    pub fn heard_from(&self, server: &str, how: Contact) {
        let mut c = self.forward.contacted.lock().unwrap_or_else(|p| p.into_inner());
        match c.iter_mut().find(|(s, _)| s.eq_ignore_ascii_case(server)) {
            Some((_, was)) => *was = how,
            None => c.push((server.to_string(), how)),
        }
    }

    /// The other Mail Services this one has called since boot.
    pub fn contacted(&self) -> Vec<(String, Contact)> {
        self.forward.contacted.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_waits_longer_after_each_failed_try_and_goes_once_taken() {
        let d = std::env::temp_dir().join(format!("drongo-forwardq-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let s = Store::open(&d).unwrap();
        let to = [target("B:Dunnock:Xerox", "John Smith:Dunnock:Xerox"), target("B:Dunnock:Xerox", "Tom Sawyer:Dunnock:Xerox")];
        let id = s.post("Huck Finn:Dunnock:Xerox", 4, &[], &[(0, vec![0, 0])], &to).unwrap();
        assert_eq!((s.forward_queue_length(), s.stats.snapshot().forward.current), (1, 1), "one message for one server");
        let due = s.due_to_forward(1000).unwrap();
        assert_eq!((due.len(), due[0].message.id, due[0].recipients.len()), (1, id, 2));
        s.forward_later(&due[0], 1000).unwrap();
        assert!(s.due_to_forward(1059).unwrap().is_empty());
        let again = s.due_to_forward(1060).unwrap();
        s.forward_later(&again[0], 1060).unwrap();
        assert!(s.due_to_forward(1179).unwrap().is_empty(), "twice as long after the second");
        assert_eq!(s.due_to_forward(1180).unwrap().len(), 1);
        drop(s);
        let s = Store::open(&d).unwrap();
        assert_eq!(s.forward_queue_length(), 1, "the queue is kept across a restart");
        s.forwarded(&s.due_to_forward(1180).unwrap()[0]).unwrap();
        assert_eq!((s.forward_queue_length(), s.message(id).unwrap()), (0, None), "taken: nothing here holds it");
        assert_eq!(s.contacted(), [("B:Dunnock:Xerox".to_string(), Contact::Up)]);
    }
}
