//! Where a message goes for each recipient, and the pending queue:
//! recipients that can't be settled yet, tried again until the message's
//! delivery time limit (SDS 14 `MSQueueReaderImpl.HasTimedOut`).
//! `crate::xns::mail::routing` works out the destinations.

use super::{Message, Result, Store};
use crate::chs::Name;
use crate::xns::courier::Reader;
use rusqlite::params;

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS pending_queue (
    message INTEGER NOT NULL REFERENCES messages(id),
    recipient TEXT NOT NULL COLLATE NOCASE,
    id INTEGER NOT NULL,
    report INTEGER NOT NULL,
    due INTEGER NOT NULL,
    since INTEGER NOT NULL,
    PRIMARY KEY (message, recipient)
);
";

/// What the sender wants to hear about a recipient (MailTransport's
/// Recipient).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Report {
    Never = 0,
    NonDelivery = 1,
    All = 2,
}

impl Report {
    pub fn from_word(w: u16) -> Report {
        match w {
            1 => Report::NonDelivery,
            2 => Report::All,
            _ => Report::Never,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipient {
    pub name: Name,
    /// The sender's own number for the recipient, given back in reports.
    pub id: u16,
    pub report: Report,
}

#[cfg(test)]
impl From<&str> for Recipient {
    fn from(name: &str) -> Recipient {
        Recipient { name: Name::parse(name, &Name::default()), id: 0, report: Report::NonDelivery }
    }
}

/// One place a message goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    /// A mailbox here, by its owner's distinguished name.
    Mailbox(String),
    /// A recipient in a foreign domain: the gateway queue.
    Gateway(Recipient),
    /// An internet address: the queue of the sender's own account.
    Internet(Recipient),
    /// A mailbox on another Mail Service: the forward queue.
    Elsewhere { server: String, to: Recipient },
    /// Not known yet, for want of a Clearinghouse: the pending queue.
    Pending(Recipient),
}

impl From<&str> for Destination {
    fn from(mailbox: &str) -> Destination {
        Destination::Mailbox(mailbox.to_string())
    }
}

/// How urgent the sender says a message is (envelope item 14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Priority {
    NonUrgent = 0,
    Normal = 1,
    Urgent = 2,
    Unspecified = 0xffff,
}

impl Priority {
    pub fn from_word(w: u16) -> Priority {
        match w {
            0 => Priority::NonUrgent,
            1 => Priority::Normal,
            2 => Priority::Urgent,
            _ => Priority::Unspecified,
        }
    }
}

const PRIORITY: u32 = 14;
const HOUR: i64 = 60 * 60;
const DAY: i64 = 24 * HOUR;
/// How often the pending queue is read (`MSPolicyImpl`'s `readPendingWait`).
pub(super) const PENDING_WAIT: i64 = 150 * 60;
/// No message but an urgent one is given up before the server has been up
/// this long.
const SETTLING: i64 = 6 * HOUR;

/// The envelope items of a sequence of them, up to the first that can't be
/// read.
pub fn items(optional: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let mut r = Reader::new(optional);
    let n = r.word().unwrap_or(0);
    (0..n).map_while(|_| Some((r.long().ok()?, r.words().ok()?.iter().flat_map(|w| w.to_be_bytes()).collect()))).collect()
}

/// The value of an optional envelope item.
pub fn optional_item(optional: &[u8], kind: u32) -> Option<Vec<u8>> {
    items(optional).into_iter().find(|(t, _)| *t == kind).map(|(_, v)| v)
}

/// Envelope item: the ID the first Mail Service gave a message.
pub const MESSAGE_ID: u32 = 1;

impl Message {
    /// What tells this message from any other: the ID it came with from
    /// another Mail Service, or its own here.
    pub fn identity(&self) -> Vec<u8> {
        optional_item(&self.optional, MESSAGE_ID).unwrap_or_else(|| self.id.to_be_bytes().to_vec())
    }

    pub fn priority(&self) -> Priority {
        optional_item(&self.optional, PRIORITY).and_then(|v| Reader::new(&v).word().ok()).map_or(Priority::Unspecified, Priority::from_word)
    }

    /// When the Mail Service gives up delivering a message it has had to
    /// deliver `since` then, as a rule when it was posted: 36, 24 or 4
    /// hours after that for nonUrgent, normal and urgent; 48
    /// hours for no priority, and longer when that begins or ends in a
    /// weekend, in the zone `offset` seconds east of UTC.
    fn deadline(&self, since: i64, offset: i64) -> i64 {
        // 0 is Monday, as Mesa's DayOfWeek.
        let weekday = |unix: i64| ((unix + offset).div_euclid(DAY) + 3).rem_euclid(7);
        match self.priority() {
            Priority::NonUrgent => since + 36 * HOUR,
            Priority::Normal => since + DAY,
            Priority::Urgent => since + 4 * HOUR,
            Priority::Unspecified => {
                let end = since + 2 * DAY;
                let days = [weekday(since), weekday(end)];
                let (saturday, sunday) = (5, 6);
                if days.contains(&saturday) {
                    end + 2 * DAY
                } else if days.contains(&sunday) {
                    end + DAY
                } else {
                    end
                }
            }
        }
    }
}

/// A message with recipients on the pending queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub message: Message,
    pub recipients: Vec<Recipient>,
    /// From when its time to be delivered runs, as `forward::Waiting`'s.
    pub since: i64,
}

/// The queues a message for someone elsewhere can wait on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Queue {
    Pending,
    Forward,
}

impl Store {
    /// Whether to give a message up (`HasTimedOut`).
    pub fn timed_out(&self, m: &Message, since: i64, now: i64) -> bool {
        now >= m.deadline(since, crate::time::host_utc_offset()) && (now - self.opened >= SETTLING || m.priority() == Priority::Urgent)
    }

    pub(super) fn queue_pending(&self, id: i64, since: i64, due: i64, to: &Recipient) -> Result<()> {
        self.db.lock().execute("INSERT OR IGNORE INTO pending_queue (message, recipient, id, report, due, since) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![id, to.name.to_string(), to.id, to.report as u16, due, since])?;
        self.count_queues();
        Ok(())
    }

    /// Messages with recipients on the pending queue.
    pub fn pending_queue_length(&self) -> u64 {
        self.db.lock().query_row("SELECT COUNT(DISTINCT message) FROM pending_queue", [], |r| r.get::<_, i64>(0)).map_or(0, |n| n.max(0) as u64)
    }

    /// The messages whose pending recipients are to be tried again.
    pub fn due_pending(&self, now: i64) -> Result<Vec<Pending>> {
        let rows: Vec<(i64, Recipient, i64)> = {
            let c = self.db.lock();
            let mut q = c.prepare("SELECT message, recipient, id, report, since FROM pending_queue WHERE due <= ?1 ORDER BY message, recipient")?;
            let v = q.query_map([now], |r| Ok((r.get(0)?, Recipient { name: Name::parse(&r.get::<_, String>(1)?, &Name::default()), id: r.get(2)?, report: Report::from_word(r.get(3)?) }, r.get(4)?)))?.collect::<std::result::Result<_, _>>()?;
            v
        };
        let mut out: Vec<Pending> = Vec::new();
        for (id, r, since) in rows {
            if let Some(p) = out.last_mut().filter(|p| p.message.id == id) {
                p.recipients.push(r);
                p.since = p.since.max(since);
            } else if let Some(message) = self.message(id)? {
                out.push(Pending { message, recipients: vec![r], since });
            }
        }
        Ok(out)
    }

    /// A pending recipient was settled, one way or another.
    pub fn off_pending_queue(&self, id: i64, r: &Recipient) -> Result<()> {
        self.db.lock().execute("DELETE FROM pending_queue WHERE message = ?1 AND recipient = ?2", params![id, r.name.to_string()])?;
        self.count_queues();
        Ok(())
    }

    /// A recipient is still pending: it waits for the next reading.
    pub fn pend_longer(&self, id: i64, r: &Recipient, now: i64) -> Result<()> {
        self.db.lock().execute("UPDATE pending_queue SET due = ?3 WHERE message = ?1 AND recipient = ?2", params![id, r.name.to_string(), now + PENDING_WAIT])?;
        Ok(())
    }

    /// Take the recipients `pattern` covers off the pending or the forward
    /// queue, unsent and told to nobody (`MSQueueImpl.FlushMessagesFromQ`).
    pub fn discard_queued(&self, queue: Queue, pattern: &Name) -> Result<()> {
        let table = match queue {
            Queue::Pending => "pending_queue",
            Queue::Forward => "forward_queue",
        };
        let queued: Vec<(i64, String)> = {
            let c = self.db.lock();
            let mut q = c.prepare(&format!("SELECT DISTINCT message, recipient FROM {table}"))?;
            let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
            v
        };
        for (id, recipient) in queued {
            if crate::chs::covers(pattern, &Name::parse(&recipient, &Name::default())) {
                self.db.lock().execute(&format!("DELETE FROM {table} WHERE message = ?1 AND recipient = ?2"), params![id, recipient])?;
                self.collect(id)?;
            }
        }
        self.count_queues();
        Ok(())
    }

    /// Read the pending queue at the next chance, not when its wait is over
    /// (`MSPolicyImpl.Activate`).
    pub fn pending_now(&self) -> Result<()> {
        self.db.lock().execute("UPDATE pending_queue SET due = 0", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xns::courier::Writer;

    fn message(posted: i64, priority: Option<Priority>) -> Message {
        let mut w = Writer::default();
        w.word(u16::from(priority.is_some()));
        if let Some(p) = priority {
            w.long(PRIORITY).word(1).word(p as u16);
        }
        Message { clock_offset: 0, id: 1, posted, originator: "x".into(), contents_type: 4, optional: w.done(), parts: Vec::new() }
    }

    #[test]
    fn a_message_is_given_up_after_its_prioritys_time_and_later_over_a_weekend() {
        // Monday 1997-12-01, 12:00.
        let monday = 880_977_600;
        let hours = |p: Option<Priority>, from: i64| (message(from, p).deadline(from, 0) - from) / HOUR;
        assert_eq!(hours(None, monday), 48, "none given is unspecified");
        assert_eq!(hours(Some(Priority::Normal), monday), 24);
        assert_eq!(hours(Some(Priority::NonUrgent), monday), 36);
        assert_eq!(hours(Some(Priority::Urgent), monday), 4);
        assert_eq!(hours(Some(Priority::Unspecified), monday), 48);
        assert_eq!(hours(Some(Priority::Unspecified), monday + 3 * DAY), 96, "Thursday ends on Saturday");
        assert_eq!(hours(Some(Priority::Unspecified), monday + 4 * DAY), 72, "Friday ends on Sunday");
        assert_eq!(hours(Some(Priority::Unspecified), monday + 5 * DAY), 96, "Saturday itself");
        // Wednesday 20:00 is Thursday four hours east.
        let evening = monday + 2 * DAY + 8 * HOUR;
        let zone = |east: i64| (message(evening, None).deadline(evening, east * HOUR) - evening) / HOUR;
        assert_eq!((zone(0), zone(4)), (48, 96), "the days are the server's own");
    }

    #[test]
    fn only_urgent_mail_is_given_up_just_after_the_server_starts() {
        let d = std::env::temp_dir().join(format!("drongo-timeout-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let s = Store::open(&d).unwrap();
        let now = s.opened + HOUR;
        assert!(!s.timed_out(&message(now - 5 * DAY, None), now - 5 * DAY, now));
        assert!(s.timed_out(&message(now - 3 * DAY, Some(Priority::Urgent)), now - 3 * DAY, now));
        assert!(s.timed_out(&message(now - 5 * DAY, None), now - 5 * DAY, now + SETTLING));
    }
}
