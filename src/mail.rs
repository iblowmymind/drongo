//! The Mail Service's store (`mail/config.db`): mailboxes, the messages
//! posted to them and each mailbox's deliveries.  A message's body parts
//! are files `mail/msg/<id>/<n>`; its envelope is kept as posted, with
//! the items the service adds (postmark, message ID, originator, ...)
//! made when it is read.  A message goes when the last mailbox holding it
//! lets it go.

use crate::chs::Name;
use crate::prefix::{Db, Error};
use rusqlite::{params, OptionalExtension};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

pub(crate) mod arriving;
pub mod backup;
pub mod body;
pub mod format;
pub mod forward;
pub mod gateway;
pub mod internet;
pub mod log;
pub mod old;
pub mod policy;
pub mod rname;
pub mod registration;
pub mod routing;
pub mod sessions;
pub mod stats;

pub use body::Body;
use crate::xns::courier::FileSource;
use crate::xns::spool::{self, Spool};
use routing::{Destination, Recipient, Report};

pub type Result<T> = std::result::Result<T, Error>;

/// MailFormat 3 and the Mail Transport envelope (PARC archive
/// MailFormat3.cr, EnvelopeFormat1.cr).
pub mod heading {
    pub const STANDARD_MESSAGE: u32 = 4;
    /// A delivery or non-delivery report the Mail Service makes.
    pub const REPORT: u32 = 6;
    pub const HEADING_PART: u32 = 0;
    pub const MULTINATIONAL_NOTE: u32 = 5;
    pub const ORIGINATOR: u32 = 2;
    pub const PRIMARY_RECIPIENTS: u32 = 4;
    pub const SUBJECT: u32 = 10;
    pub const IA5_NOTE: u32 = 6;
    pub const MESSAGE_ID: u32 = 1;
    pub const COPY_RECIPIENTS: u32 = 5;
    pub const IN_REPLY_TO: u32 = 7;
    pub const REPLY_TO_USERS: u32 = 13;
    pub const FORWARDED_HEADINGS: u32 = 20;
}

/// How many messages each mailbox remembers having taken, so that one that
/// comes again is not put in twice (SDS 14's Duplicate Cache Size).
const DUPLICATE_CACHE: usize = 20;
/// The most mailboxes, messages in one, body parts of a message, and
/// bytes of one message.  SDS 14 (`MSPolicyImpl.SetDatabaseSizes`) lets one
/// message have a quarter of the mail database's pages and names no number;
/// this one keeps a message for an old client, which is made over in
/// memory, within reason.
pub const MAX_MAILBOXES: usize = 10_000;
pub const MAX_MESSAGES: usize = 5_000;
pub const MAX_PARTS: usize = 500;
pub const MAX_MESSAGE: u64 = 1 << 30;

/// A posted message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub id: i64,
    /// Unix seconds.
    pub posted: i64,
    /// "object:domain:organization".
    pub originator: String,
    pub contents_type: u32,
    /// The optional envelope items the poster gave, as Courier encodes
    /// them (a sequence of items).
    pub optional: Vec<u8>,
    /// Each body part's type and size.
    pub parts: Vec<(u32, u32)>,
    /// Seconds the server's clock is ahead of the host's.
    pub clock_offset: i64,
}

impl Message {
    /// A time by the clock workstations take from this server, as an
    /// envelope or a report gives it.
    pub fn xerox_time(&self, unix: i64) -> u32 {
        (unix + self.clock_offset + crate::xns::filing::tree::XEROX_EPOCH) as u32
    }
}

/// The user status bit of a message a client of Inbasket 1 has shown its
/// owner (`ConvertToOldStatus`'s received).
pub const RECEIVED: u16 = 0x4000;

/// A message as one mailbox holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery {
    /// The message's index in the mailbox (from 1).
    pub index: u32,
    pub message: Message,
    pub user_status: u16,
    /// Whether the owner has seen it (Inbasket's known, against new).
    pub known: bool,
    /// The body parts deleted while others are kept.
    pub deleted_parts: BTreeSet<u16>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS mailboxes (
    name TEXT PRIMARY KEY COLLATE NOCASE,
    created INTEGER NOT NULL,
    next_index INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE IF NOT EXISTS messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    posted INTEGER NOT NULL,
    originator TEXT NOT NULL,
    contents_type INTEGER NOT NULL,
    optional BLOB NOT NULL,
    parts TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS deliveries (
    mailbox TEXT NOT NULL COLLATE NOCASE REFERENCES mailboxes(name) ON DELETE CASCADE,
    idx INTEGER NOT NULL,
    message INTEGER NOT NULL REFERENCES messages(id),
    user_status INTEGER NOT NULL DEFAULT 0,
    known INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (mailbox, idx)
);
CREATE TABLE IF NOT EXISTS deleted_parts (
    mailbox TEXT NOT NULL COLLATE NOCASE,
    idx INTEGER NOT NULL,
    part INTEGER NOT NULL,
    PRIMARY KEY (mailbox, idx, part),
    FOREIGN KEY (mailbox, idx) REFERENCES deliveries(mailbox, idx) ON DELETE CASCADE
);
-- Message numbers start at the time the store was made, so that a new
-- store does not give out the message IDs of the one it replaces.
INSERT INTO sqlite_sequence (name, seq) SELECT 'messages', CAST(strftime('%s', 'now') AS INTEGER)
    WHERE NOT EXISTS (SELECT 1 FROM sqlite_sequence WHERE name = 'messages');
";

pub struct Store {
    db: Db,
    root: PathBuf,
    /// What the service has done since boot.
    pub stats: stats::Stats,
    /// When the store was opened, which is when the server started.
    pub opened: i64,
    /// Its operations' limits and counts.
    pub policy: Arc<policy::Policy>,
    pub sessions: Arc<sessions::Sessions>,
    /// What network management asked for (program 135).
    pub asked: Asked,
    /// When the next backup is.
    pub backup: backup::Runtime,
    /// The External Mail Gateway's line and counts.
    pub gateway: gateway::Runtime,
    /// The linked internet accounts that are at work.
    pub internet: internet::Runtime,
    pub log: log::Log,
    /// Seconds the server's clock is ahead of the host's (Clock Offset).
    clock_offset: AtomicI64,
    /// The forward queue's sender.
    pub forward: forward::Runtime,
    /// The last messages each mailbox took since the server started, by
    /// `Message::identity`.
    taken: Mutex<HashMap<String, VecDeque<Vec<u8>>>>,
    /// When every mailbox is next checked against the Clearinghouse.
    pub check_due: AtomicI64,
    /// Whether the pending queue is being worked through: one at a time.
    pub retrying: AtomicBool,
}

/// What network management asked of the service while it runs.
#[derive(Default)]
pub struct Asked {
    /// A backup now, whatever the hour.
    pub backup: AtomicBool,
}

fn parts_text(p: &[(u32, u32)]) -> String {
    p.iter().map(|(t, n)| format!("{t}:{n}")).collect::<Vec<_>>().join(",")
}

fn parse_parts(s: &str) -> Vec<(u32, u32)> {
    s.split(',').filter_map(|p| p.split_once(':')).filter_map(|(t, n)| Some((t.parse().ok()?, n.parse().ok()?))).take(MAX_PARTS).collect()
}

/// Put message `id` in a mailbox: its index there, or None if it is full or
/// not here.
fn deliver(c: &rusqlite::Connection, mailbox: &str, id: i64) -> Result<Option<i64>> {
    let held: i64 = c.query_row("SELECT COUNT(*) FROM deliveries WHERE mailbox = ?1", [mailbox], |r| r.get(0))?;
    if held as usize >= MAX_MESSAGES {
        return Ok(None);
    }
    let Some(idx): Option<i64> = c.query_row("SELECT next_index FROM mailboxes WHERE name = ?1", [mailbox], |r| r.get(0)).optional()? else { return Ok(None) };
    c.execute("UPDATE mailboxes SET next_index = next_index + 1 WHERE name = ?1", [mailbox])?;
    c.execute("INSERT INTO deliveries (mailbox, idx, message) VALUES (?1, ?2, ?3)", params![mailbox, idx, id])?;
    Ok(Some(idx))
}

/// The tables whose rows keep a message.
const HOLDERS: [&str; 6] = ["deliveries", "gateway_queue", "forward_queue", "pending_queue", "internet_queue", "x400_sent"];

/// Whether a mailbox or queue holds the message `id`, as a condition.
fn held(id: &str) -> String {
    HOLDERS.map(|t| format!("EXISTS (SELECT 1 FROM {t} WHERE message = {id})")).join(" OR ")
}

impl Store {
    /// Open `mail/config.db` under the prefix folder `root` (`mail/`).
    pub fn open(root: &Path) -> Result<Store> {
        std::fs::create_dir_all(root.join("msg"))?;
        let db = Db::open(&root.join("config.db"), &format!("{SCHEMA}{}{}{}{}{}", backup::SCHEMA, gateway::schema(), forward::SCHEMA, routing::SCHEMA, internet::SCHEMA))?;
        let store = Store { db, root: root.to_path_buf(), stats: stats::Stats::default(), opened: crate::store::now_unix(), policy: Arc::default(), sessions: Arc::default(), asked: Asked::default(), log: log::Log::default(), clock_offset: AtomicI64::new(0), backup: backup::Runtime::default(), gateway: gateway::Runtime::default(), internet: internet::Runtime::default(), forward: forward::Runtime::default(), retrying: AtomicBool::new(false), taken: Mutex::default(), check_due: AtomicI64::new(0) };
        store.collect_unplaced()?;
        spool::sweep(&root.join("msg"));
        Ok(store)
    }

    /// Set the server's clock against the host's (Clock Offset).
    pub fn set_clock_offset(&self, seconds: i64) {
        self.clock_offset.store(seconds, Ordering::Release);
    }

    fn clock_offset(&self) -> i64 {
        self.clock_offset.load(Ordering::Acquire)
    }

    /// The time by the clock workstations take from this server.
    pub fn xerox_now(&self) -> u32 {
        crate::xns::filing::tree::now(self.clock_offset())
    }

    /// Drop the messages that nothing holds: the server ended between
    /// `create` and `place`, before the sender was told they were taken.
    /// SDS never commits such an object, and its restart frees the pages.
    fn collect_unplaced(&self) -> Result<()> {
        let ids: Vec<i64> = {
            let c = self.db.lock();
            let mut q = c.prepare(&format!("SELECT id FROM messages WHERE NOT ({})", held("messages.id")))?;
            let ids = q.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
            ids
        };
        ids.into_iter().try_for_each(|id| self.collect(id))
    }

    pub fn mailboxes(&self) -> Result<Vec<String>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT name FROM mailboxes ORDER BY name LIMIT ?1")?;
        let v = q.query_map([MAX_MAILBOXES as i64], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Every mailbox with how many messages it holds and how many of them
    /// are new.
    pub fn mailbox_sizes(&self) -> Result<Vec<(String, u64, u64)>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT name, COUNT(d.idx), COALESCE(SUM(NOT d.known), 0) FROM mailboxes LEFT JOIN deliveries d ON d.mailbox = name GROUP BY name ORDER BY name LIMIT ?1")?;
        let count = |r: &rusqlite::Row, i| r.get::<_, i64>(i).map(i64::unsigned_abs);
        let v = q.query_map([MAX_MAILBOXES as i64], |r| Ok((r.get(0)?, count(r, 1)?, count(r, 2)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub fn has_mailbox(&self, name: &str) -> bool {
        self.db.lock().query_row("SELECT 1 FROM mailboxes WHERE name = ?1", [name], |_| Ok(())).optional().ok().flatten().is_some()
    }

    /// Add a mailbox; false if there is one.
    pub fn add_mailbox(&self, name: &str) -> Result<bool> {
        if self.has_mailbox(name) || self.mailboxes()?.len() >= MAX_MAILBOXES {
            return Ok(false);
        }
        self.db.lock().execute("INSERT INTO mailboxes (name, created) VALUES (?1, ?2)", params![name, crate::store::now_unix()])?;
        self.log.write(|| log::Mailbox::Created.line(name));
        Ok(true)
    }

    /// Remove a mailbox and its deliveries.
    pub fn delete_mailbox(&self, name: &str) -> Result<()> {
        let ids: Vec<i64> = self.deliveries(name)?.into_iter().map(|d| d.message.id).collect();
        let c = self.db.lock();
        c.execute("DELETE FROM deliveries WHERE mailbox = ?1", [name])?;
        c.execute("DELETE FROM mailboxes WHERE name = ?1", [name])?;
        drop(c);
        self.taken.lock().unwrap_or_else(|p| p.into_inner()).remove(&name.to_lowercase());
        for id in ids {
            self.collect(id)?;
        }
        Ok(())
    }

    fn part_file(&self, id: i64, n: usize) -> PathBuf {
        self.root.join("msg").join(id.to_string()).join(n.to_string())
    }

    /// Post a message: its ID.
    pub fn post(&self, originator: &str, contents_type: u32, optional: &[u8], parts: &[(u32, Body)], to: &[Destination]) -> Result<i64> {
        let m = self.create(originator, contents_type, optional, parts)?;
        self.place(&m, to)?;
        self.collect(m.id)?;
        Ok(m.id)
    }

    /// Keep a new message, which nothing holds yet: `place` it, then
    /// `collect` it.
    pub fn create(&self, originator: &str, contents_type: u32, optional: &[u8], parts: &[(u32, Body)]) -> Result<Message> {
        let size: u64 = parts.iter().map(|(_, b)| b.len()).sum();
        if size > MAX_MESSAGE || parts.len() > MAX_PARTS {
            return Err(Error::Io(std::io::Error::other("message too large")));
        }
        let toc: Vec<(u32, u32)> = parts.iter().map(|(t, b)| (*t, b.len() as u32)).collect();
        let posted = crate::store::now_unix();
        let id = {
            let c = self.db.lock();
            c.execute("INSERT INTO messages (posted, originator, contents_type, optional, parts) VALUES (?1, ?2, ?3, ?4, ?5)", params![posted, originator, contents_type, optional, parts_text(&toc)])?;
            c.last_insert_rowid()
        };
        std::fs::create_dir_all(self.root.join("msg").join(id.to_string()))?;
        for (n, (_, b)) in parts.iter().enumerate() {
            b.save(&self.part_file(id, n))?;
        }
        self.stats.received(size);
        Ok(Message { id, posted, originator: originator.to_string(), contents_type, optional: optional.to_vec(), parts: toc, clock_offset: self.clock_offset() })
    }

    /// Put a message where its mail goes.  A mailbox that takes no more
    /// keeps the message on the pending queue (`Deliver` pushes it there
    /// when `Mailbox.AddMessage` fails).
    pub fn place(&self, m: &Message, to: &[Destination]) -> Result<()> {
        self.place_from(m, m.posted, to)
    }

    /// The same for a message whose time to be delivered runs from `since`.
    /// What goes on the pending queue is looked at soon, then at each of
    /// its readings.
    pub fn place_from(&self, m: &Message, since: i64, to: &[Destination]) -> Result<()> {
        for d in to {
            match d {
                Destination::Gateway(to) => self.queue_for_gateway(m.id, since, to)?,
                Destination::Internet(to) => self.queue_for_internet(m.id, since, to)?,
                Destination::Elsewhere { server, to } => self.queue_to_forward(m.id, since, server, to)?,
                Destination::Pending(to) => self.queue_pending(m.id, since, 0, to)?,
                Destination::Mailbox(mailbox) => {
                    if self.has_taken(mailbox, m) {
                        continue;
                    }
                    if self.add_delivery(mailbox, m.id)? {
                        self.note_taken(mailbox, m);
                        self.stats.delivered();
                        self.stats.waited(stats::Fate::Delivered, crate::store::now_unix() - m.posted);
                    } else {
                        self.queue_pending(m.id, since, 0, &Recipient { name: Name::parse(mailbox, &Name::default()), id: 0, report: Report::NonDelivery })?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Whether a mailbox lately took this message already: another Mail
    /// Service that did not hear that it arrived sends it again.
    fn has_taken(&self, mailbox: &str, m: &Message) -> bool {
        let t = self.taken.lock().unwrap_or_else(|p| p.into_inner());
        t.get(&mailbox.to_lowercase()).is_some_and(|v| v.contains(&m.identity()))
    }

    fn note_taken(&self, mailbox: &str, m: &Message) {
        let mut t = self.taken.lock().unwrap_or_else(|p| p.into_inner());
        let v = t.entry(mailbox.to_lowercase()).or_default();
        if v.len() >= DUPLICATE_CACHE {
            v.pop_front();
        }
        v.push_back(m.identity());
    }

    /// When a mailbox was made (Unix seconds).
    pub fn created(&self, name: &str) -> Option<i64> {
        self.db.lock().query_row("SELECT created FROM mailboxes WHERE name = ?1", [name], |r| r.get(0)).optional().ok().flatten()
    }

    /// Put message `id` in a mailbox; false if it is full or not here.
    fn add_delivery(&self, mailbox: &str, id: i64) -> Result<bool> {
        Ok(deliver(&self.db.lock(), mailbox, id)?.is_some())
    }

    /// Say the queues' lengths to the counts Show Status and Show History
    /// give.
    fn count_queues(&self) {
        self.stats.queues(0, self.forward_queue_length(), self.pending_queue_length(), self.gateway_queue_length());
    }

    /// Post a MailFormat 3 note with heading `h`, its text a note of
    /// body part type `kind` (multinational or IA5), to the mailboxes
    /// `to`.
    #[cfg(test)]
    pub fn post_note(&self, originator: &str, h: &format::Heading, kind: u32, text: &str, to: &[String]) -> Result<i64> {
        let parts = [(heading::HEADING_PART, h.encode().into()), (kind, format::note(text).into())];
        let to: Vec<Destination> = to.iter().map(|m| Destination::Mailbox(m.clone())).collect();
        self.post(originator, heading::STANDARD_MESSAGE, &[], &parts, &to)
    }

    /// Read part `n` of a message.
    pub fn part(&self, m: &Message, n: usize) -> Result<Vec<u8>> {
        if n >= m.parts.len() {
            return Ok(Vec::new());
        }
        Ok(std::fs::read(self.part_file(m.id, n))?)
    }

    pub fn message(&self, id: i64) -> Result<Option<Message>> {
        let c = self.db.lock();
        Ok(c.query_row("SELECT id, posted, originator, contents_type, optional, parts FROM messages WHERE id = ?1", [id], |r| {
            Ok(Message { id: r.get(0)?, posted: r.get(1)?, originator: r.get(2)?, contents_type: r.get(3)?, optional: r.get(4)?, parts: parse_parts(&r.get::<_, String>(5)?), clock_offset: self.clock_offset() })
        })
        .optional()?)
    }

    /// A mailbox's messages, in index order.
    pub fn deliveries(&self, mailbox: &str) -> Result<Vec<Delivery>> {
        let (rows, parts): (Vec<(u32, i64, u16, bool)>, Vec<(u32, u16)>) = {
            let c = self.db.lock();
            let mut q = c.prepare("SELECT idx, part FROM deleted_parts WHERE mailbox = ?1")?;
            let parts = q.query_map([mailbox], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
            let mut q = c.prepare("SELECT idx, message, user_status, known FROM deliveries WHERE mailbox = ?1 ORDER BY idx LIMIT ?2")?;
            let v = q.query_map(params![mailbox, MAX_MESSAGES as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
            (v, parts)
        };
        let mut deleted: BTreeMap<u32, BTreeSet<u16>> = BTreeMap::new();
        for (index, part) in parts {
            deleted.entry(index).or_default().insert(part);
        }
        let mut out = Vec::new();
        for (index, id, user_status, known) in rows {
            if let Some(message) = self.message(id)? {
                out.push(Delivery { index, message, user_status, known, deleted_parts: deleted.remove(&index).unwrap_or_default() });
            }
        }
        Ok(out)
    }

    /// The body parts `which` (all if empty) of a message, one after another.
    pub fn content(&self, m: &Message, which: &[usize]) -> Result<FileSource> {
        let all: Vec<usize> = (0..m.parts.len()).collect();
        let which = if which.is_empty() { &all } else { which };
        Ok(FileSource::chain(which.iter().filter(|&&n| n < m.parts.len()).map(|&n| self.part_file(m.id, n)).collect())?)
    }

    /// Where a body part is written as it comes.
    pub fn receive(&self) -> Result<Spool> {
        Ok(Spool::create(&self.root.join("msg"))?)
    }

    /// Change a message's status.  A new message made known counts as read
    /// in Show Delays (`InbasketServerImpl.ChangeMessageStatus`).
    pub fn set_status(&self, mailbox: &str, index: u32, user_status: Option<u16>, known: bool) -> Result<()> {
        let read: Option<i64> = {
            let c = self.db.lock();
            if let Some(s) = user_status {
                c.execute("UPDATE deliveries SET user_status = ?3 WHERE mailbox = ?1 AND idx = ?2", params![mailbox, index, s])?;
            }
            if known {
                internet::note_read(&c, mailbox, index, index)?;
                c.query_row("UPDATE deliveries SET known = 1 WHERE mailbox = ?1 AND idx = ?2 AND known = 0 RETURNING message", params![mailbox, index], |r| r.get(0)).optional()?
            } else {
                None
            }
        };
        if let Some(m) = read.map(|id| self.message(id)).transpose()?.flatten() {
            self.stats.waited(stats::Fate::Read, crate::store::now_unix() - m.posted);
        }
        Ok(())
    }

    /// Mark body parts of a message deleted, which also makes it known.
    /// There is no way back, and the parts can still be read.
    pub fn delete_parts(&self, mailbox: &str, index: u32, parts: &BTreeSet<u16>) -> Result<()> {
        let mut c = self.db.lock();
        let t = c.transaction()?;
        for p in parts {
            t.execute("INSERT OR IGNORE INTO deleted_parts (mailbox, idx, part) VALUES (?1, ?2, ?3)", params![mailbox, index, p])?;
        }
        t.execute("UPDATE deliveries SET known = 1 WHERE mailbox = ?1 AND idx = ?2", params![mailbox, index])?;
        internet::note_read(&t, mailbox, index, index)?;
        t.commit()?;
        Ok(())
    }

    /// Take messages `low..=high` out of a mailbox.  One that is still new
    /// counts as read too (`InbasketServerImpl.Delete`).
    pub fn delete(&self, mailbox: &str, low: u32, high: u32) -> Result<()> {
        let gone: Vec<Delivery> = self.deliveries(mailbox)?.into_iter().filter(|d| (low..=high).contains(&d.index)).collect();
        {
            let mut c = self.db.lock();
            let t = c.transaction()?;
            internet::note_read(&t, mailbox, low, high)?;
            t.execute("DELETE FROM deliveries WHERE mailbox = ?1 AND idx BETWEEN ?2 AND ?3", params![mailbox, low, high])?;
            t.commit()?;
        }
        let now = crate::store::now_unix();
        for d in &gone {
            if !d.known {
                self.stats.waited(stats::Fate::Read, now - d.message.posted);
            }
            self.stats.waited(stats::Fate::Deleted, now - d.message.posted);
        }
        for d in gone {
            self.collect(d.message.id)?;
        }
        Ok(())
    }

    /// The pages the database and the message files take.
    pub fn pages(&self) -> u64 {
        crate::volumes::pages_under(&self.root)
    }

    /// The number of messages held, in all mailboxes.
    pub fn messages(&self) -> u64 {
        self.db.lock().query_row("SELECT COUNT(*) FROM messages", [], |r| r.get::<_, i64>(0)).map_or(0, |n| n as u64)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn db(&self) -> &Db {
        &self.db
    }

    /// Remove the folders of messages that are not in the database: the
    /// server ended while one was being deleted.  How many went.
    pub fn remove_stray_messages(&self) -> Result<u64> {
        let mut gone = 0;
        for e in std::fs::read_dir(self.root.join("msg"))?.flatten() {
            let Some(id) = e.file_name().to_str().and_then(|n| n.parse::<i64>().ok()) else { continue };
            if self.message(id)?.is_none() {
                std::fs::remove_dir_all(e.path())?;
                gone += 1;
            }
        }
        Ok(gone)
    }

    /// Once the database was put back from a backup: drop the messages whose
    /// contents went with their deletion since.  How many there were.
    pub fn after_restore(&self) -> Result<u64> {
        if !self.db.restored()? {
            return Ok(0);
        }
        let messages: Vec<(i64, String)> = {
            let c = self.db.lock();
            let mut q = c.prepare("SELECT id, parts FROM messages")?;
            let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
            v
        };
        let mut lost = 0;
        for (id, parts) in messages {
            if (0..parse_parts(&parts).len()).all(|n| self.part_file(id, n).exists()) {
                continue;
            }
            {
                let mut c = self.db.lock();
                let t = c.transaction()?;
                for table in HOLDERS {
                    t.execute(&format!("DELETE FROM {table} WHERE message = ?1"), [id])?;
                }
                t.commit()?;
            }
            self.collect(id)?;
            lost += 1;
        }
        self.internet_restored()?;
        self.db.settled()?;
        Ok(lost)
    }

    /// Remove a message no mailbox or queue holds.
    pub fn collect(&self, id: i64) -> Result<()> {
        let c = self.db.lock();
        let held: bool = c.query_row(&format!("SELECT {}", held("?1")), [id], |r| r.get(0))?;
        if !held {
            c.execute("DELETE FROM messages WHERE id = ?1", [id])?;
            let _ = std::fs::remove_dir_all(self.root.join("msg").join(id.to_string()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
