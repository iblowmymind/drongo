//! Internet mail: a user links their own account at a provider such as
//! Gmail.  What comes there comes in their mailbox here too, beside mail
//! from other Xerox users, and what they send to an internet address goes
//! out through that account.
//!
//! Nothing at the provider is ever lost through Drongo (`imap` has the
//! rule), nothing comes twice, and nothing goes twice in silence:
//!
//! - Every message found at the provider is listed in `internet_found`
//!   before it is fetched, and leaves the list in the transaction that puts
//!   it in the mailbox and in `internet_taken`.  A server that ends in
//!   between fetches it again, and one that does not come through does not
//!   hold up the others.
//! - `internet_taken` keeps what tells each message from others, so one that
//!   gets a new number at the provider is still known.
//! - A message going out is marked `Sending` before its last line goes.  One
//!   still marked so without an answer may have gone: it is not sent again,
//!   and its sender is told.
//!
//! Outside Drongo a user is an address; here an address is the Xerox name
//! `joe@example.com:Internet:Internet`, and a recipient typed with an @, or
//! as `joe%example.com`, is taken as that whatever domain the workstation
//! added.

pub mod imap;
mod incoming;
pub mod letters;
mod outgoing;
pub mod smtp;
pub mod sync;
#[cfg_attr(target_family = "wasm", path = "internet/no_tls.rs")]
mod tls;

use super::routing::{Recipient, Report};
use super::{Message, Result, Store};
use crate::api::methods::base64;
use crate::chs::Name;
use crate::prefix::Sealer;
use rusqlite::{params, OptionalExtension, Transaction};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::sync::Mutex;

/// The domain and organization internet addresses are given here.
pub const DOMAIN: &str = "Internet";
/// The largest message fetched, and sent.
pub const MAX_FETCH: u64 = 64 << 20;
pub const MAX_SEND: u64 = 35 << 20;
/// The most messages one account sends in an hour; more wait.
pub const MAX_AN_HOUR: usize = 100;
/// The most recipients one message is sent to at once.
const MAX_RECIPIENTS: usize = 100;
/// The longest object of a Xerox name.
const MAX_OBJECT: usize = 40;
const MAX_ACCOUNTS: usize = 1000;
/// The most days back that mail is brought in on linking.
pub const MAX_DAYS: u32 = 3650;
const DAY: i64 = 86_400;

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS internet (allowed INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS internet_accounts (
    mailbox TEXT PRIMARY KEY COLLATE NOCASE REFERENCES mailboxes(name) ON DELETE CASCADE,
    address TEXT NOT NULL,
    login TEXT NOT NULL,
    password BLOB NOT NULL,
    read_host TEXT NOT NULL, read_port INTEGER NOT NULL,
    send_host TEXT NOT NULL, send_port INTEGER NOT NULL,
    -- From when on mail is brought in.
    start INTEGER NOT NULL,
    -- The Inbox as it was last seen, and the next message's number.
    validity INTEGER NOT NULL, next INTEGER NOT NULL,
    -- When all was last well, when it is next looked at, and why that failed.
    checked INTEGER, due INTEGER NOT NULL DEFAULT 0, failure TEXT
);
-- Messages at the provider that are still to be fetched.
CREATE TABLE IF NOT EXISTS internet_found (
    mailbox TEXT NOT NULL COLLATE NOCASE REFERENCES internet_accounts(mailbox) ON DELETE CASCADE,
    uid INTEGER NOT NULL,
    tries INTEGER NOT NULL DEFAULT 0,
    -- One that came before this is not wanted.
    not_before INTEGER NOT NULL,
    PRIMARY KEY (mailbox, uid)
);
-- Every message that was brought in, and where it is.  It outlives the
-- account and the message, so that neither linking again nor deleting it
-- here brings it a second time.
CREATE TABLE IF NOT EXISTS internet_taken (
    mailbox TEXT NOT NULL COLLATE NOCASE REFERENCES mailboxes(name) ON DELETE CASCADE,
    address TEXT NOT NULL,
    telling BLOB NOT NULL,
    validity INTEGER NOT NULL, uid INTEGER NOT NULL,
    idx INTEGER NOT NULL,
    whole INTEGER NOT NULL,
    sender TEXT NOT NULL, subject TEXT NOT NULL,
    message_id TEXT, chain TEXT NOT NULL,
    -- Marks for the provider: 0 none, 1 wanted, 2 made.
    seen INTEGER NOT NULL DEFAULT 0, answered INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (mailbox, address, telling)
);
-- The messages posted here by a user, which alone may go out.
CREATE TABLE IF NOT EXISTS internet_posted (message INTEGER PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE, mailbox TEXT NOT NULL COLLATE NOCASE);
CREATE TABLE IF NOT EXISTS internet_queue (
    message INTEGER NOT NULL REFERENCES messages(id),
    recipient TEXT NOT NULL,
    name TEXT NOT NULL,
    id INTEGER NOT NULL,
    report INTEGER NOT NULL,
    since INTEGER NOT NULL,
    due INTEGER NOT NULL,
    sending INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (message, recipient)
);
CREATE TABLE IF NOT EXISTS internet_sent (mailbox TEXT NOT NULL COLLATE NOCASE, at INTEGER NOT NULL);
-- Addresses too long for a Xerox name, and the names they go by.
CREATE TABLE IF NOT EXISTS internet_names (name TEXT PRIMARY KEY COLLATE NOCASE, address TEXT NOT NULL UNIQUE);
";

/// Whether text is an address mail can be sent to: a name, one @, and a
/// domain of at least two parts, in plain characters.
pub fn is_address(s: &str) -> bool {
    let Some((name, domain)) = s.rsplit_once('@') else { return false };
    let label = |l: &str| !l.is_empty() && l.len() <= 63 && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !l.starts_with('-') && !l.ends_with('-');
    s.len() <= 254 && !name.is_empty() && name.len() <= 64 && !name.starts_with('.') && !name.ends_with('.') && !name.contains("..") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&b)) && domain.contains('.') && domain.split('.').all(label)
}

/// The name and password as SASL PLAIN has them.
fn plain(name: &str, password: &str) -> String {
    base64(format!("\0{name}\0{password}").as_bytes())
}

/// A mail server's address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Server {
    pub host: String,
    pub port: u16,
}

impl Server {
    pub fn new(host: &str, port: u16) -> Server {
        Server { host: host.to_string(), port }
    }

    /// `host` or `host:port`.
    pub fn parse(s: &str, port: u16) -> Option<Server> {
        let (host, port) = match s.trim().rsplit_once(':') {
            Some((h, p)) => (h, p.parse().ok()?),
            None => (s.trim(), port),
        };
        let good = !host.is_empty() && host.len() <= 253 && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
        (good && port != 0).then(|| Server::new(&host.to_ascii_lowercase(), port))
    }
}

impl std::fmt::Display for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}:{}", self.host, self.port)
    }
}

/// Where a provider's mail is read and sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provider {
    pub read: Server,
    pub send: Server,
}

pub const READ_PORT: u16 = 993;
pub const SEND_PORT: u16 = 465;

/// The servers of the providers most people have (December 2026); others are asked for.
pub fn provider(address: &str) -> Option<Provider> {
    let domain = address.rsplit_once('@')?.1.to_ascii_lowercase();
    let (read, send, port) = match domain.as_str() {
        "gmail.com" | "googlemail.com" => ("imap.gmail.com", "smtp.gmail.com", 465),
        "icloud.com" | "me.com" | "mac.com" => ("imap.mail.me.com", "smtp.mail.me.com", 587),
        "yahoo.com" => ("imap.mail.yahoo.com", "smtp.mail.yahoo.com", 465),
        "fastmail.com" => ("imap.fastmail.com", "smtp.fastmail.com", 465),
        _ => return None,
    };
    Some(Provider { read: Server::new(read, READ_PORT), send: Server::new(send, port) })
}

/// What a user gives to link an account.
#[derive(Clone, PartialEq, Eq)]
pub struct Link {
    pub address: String,
    /// The name to log on with, mostly the address.
    pub login: String,
    pub password: String,
    pub at: Provider,
    /// How many days back mail is brought in; 0 for only what comes now.
    pub days: u32,
}

/// Why an account can't be linked as given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    Address,
    Login,
    Days,
}

impl Wrong {
    pub fn text(self) -> &'static str {
        match self {
            Wrong::Address => "That is not an email address.",
            Wrong::Login => "The name or password is missing or too long.",
            Wrong::Days => "That is too many days.",
        }
    }
}

impl Link {
    /// Check and tidy what was typed.
    pub fn tidy(mut self) -> std::result::Result<Link, Wrong> {
        self.address = self.address.trim().to_string();
        self.login = self.login.trim().to_string();
        if !is_address(&self.address) {
            return Err(Wrong::Address);
        }
        if self.login.is_empty() {
            self.login.clone_from(&self.address);
        }
        // Google shows an app password in four groups, which are no part
        // of it.
        if self.at.read.host == "imap.gmail.com" {
            self.password.retain(|c| !c.is_whitespace());
        }
        let good = |s: &str| !s.is_empty() && s.len() <= 512 && !s.chars().any(char::is_control);
        if !good(&self.login) || !good(&self.password) {
            return Err(Wrong::Login);
        }
        if self.days > MAX_DAYS { Err(Wrong::Days) } else { Ok(self) }
    }
}

/// A linked account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    /// The mailbox of whose it is.
    pub mailbox: String,
    pub address: String,
    pub login: String,
    pub at: Provider,
    /// When all was last brought in, and what has been wrong since.
    pub checked: Option<i64>,
    pub failure: Option<String>,
    start: i64,
    seen: imap::Inbox,
    due: i64,
}

impl Account {
    /// Whether to look at it now; a due time far off is from a clock that
    /// was wrong.
    fn is_due(&self, now: i64) -> bool {
        self.due <= now || self.due > now + DAY
    }
}

/// A message at the provider that is still to be fetched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Found {
    uid: u32,
    tries: u32,
    not_before: i64,
}

/// How the Inbox was looked through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Looked {
    /// From where it was left on.
    On,
    /// Again, since every message has a new number.
    Anew,
}

/// While the Mail Service runs: the mailboxes whose accounts are at work.
#[derive(Default)]
pub struct Runtime {
    busy: Mutex<BTreeSet<String>>,
}

/// Holds an account while it is at work.
pub struct Busy<'a> {
    of: &'a Runtime,
    mailbox: String,
}

impl Runtime {
    fn hold(&self, mailbox: &str) -> Option<Busy<'_>> {
        let mailbox = mailbox.to_lowercase();
        let mut b = self.busy.lock().unwrap_or_else(|p| p.into_inner());
        b.insert(mailbox.clone()).then_some(Busy { of: self, mailbox })
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.of.busy.lock().unwrap_or_else(|p| p.into_inner()).remove(&self.mailbox);
    }
}

/// What tells a message from others: its ID, date, sender and subject.  The
/// ID alone won't do, since some programs give several the same.
fn telling(header: &[u8]) -> Vec<u8> {
    let mut fields: Vec<String> = Vec::new();
    for line in String::from_utf8_lossy(header).split("\r\n").filter(|l| !l.trim().is_empty()) {
        match fields.last_mut() {
            Some(f) if line.starts_with([' ', '\t']) => f.push_str(line.trim()),
            _ => fields.push(line.split_once(':').map_or_else(|| line.to_string(), |(n, v)| format!("{}:{}", n.to_ascii_lowercase(), v.trim()))),
        }
    }
    // A server may give them in any order.
    fields.sort();
    Sha256::digest(fields.join("\n")).to_vec()
}

/// A message brought in, ready for its mailbox.
struct Taken<'a> {
    account: &'a Account,
    validity: u32,
    uid: u32,
    telling: &'a [u8],
    /// When the provider had it, in seconds since 1970.
    came: i64,
    made: &'a incoming::Made,
}

/// What became of a message for a mailbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivered {
    InMailbox,
    /// The mailbox is full or gone: it stays at the provider for later.
    NoRoom,
}

/// The message a reply answers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Answers {
    message_id: String,
    /// The IDs of its conversation.
    chain: Vec<String>,
}

/// A message on its way out.
#[derive(Debug)]
struct Leaving {
    message: Message,
    /// Each recipient with its address.
    to: Vec<(Recipient, String)>,
    since: i64,
}

/// `Re:` and the like taken off, to tell a conversation by.
fn bare(subject: &str) -> &str {
    let mut s = subject.trim();
    while let Some(rest) = ["re:", "fw:", "fwd:"].iter().find_map(|p| s.get(..p.len()).filter(|h| h.eq_ignore_ascii_case(p)).map(|_| &s[p.len()..])) {
        s = rest.trim_start();
    }
    s
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Account> {
    Ok(Account {
        mailbox: r.get(0)?,
        address: r.get(1)?,
        login: r.get(2)?,
        at: Provider { read: Server { host: r.get(3)?, port: r.get(4)? }, send: Server { host: r.get(5)?, port: r.get(6)? } },
        start: r.get(7)?,
        seen: imap::Inbox { validity: r.get(8)?, next: r.get(9)? },
        checked: r.get(10)?,
        failure: r.get(11)?,
        due: r.get(12)?,
    })
}

const ACCOUNT: &str = "SELECT mailbox, address, login, read_host, read_port, send_host, send_port, start, validity, next, checked, failure, due FROM internet_accounts";

/// What the provider is to be told of a message: the owner has read it, or
/// answered it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Mark {
    telling: Vec<u8>,
    validity: u32,
    uid: u32,
    flag: imap::Flag,
}

impl Store {
    /// Whether users may link accounts, and mail goes to and from them.
    pub fn internet_allowed(&self) -> bool {
        self.db.lock().query_row("SELECT allowed FROM internet", [], |r| r.get(0)).optional().ok().flatten().unwrap_or(false)
    }

    pub fn allow_internet(&self, allowed: bool) -> Result<()> {
        let c = self.db.lock();
        c.execute("DELETE FROM internet", [])?;
        c.execute("INSERT INTO internet (allowed) VALUES (?1)", [allowed])?;
        Ok(())
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        let c = self.db.lock();
        let mut q = c.prepare(&format!("{ACCOUNT} ORDER BY mailbox LIMIT {MAX_ACCOUNTS}"))?;
        let v = q.query_map([], row)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub fn account(&self, mailbox: &str) -> Result<Option<Account>> {
        Ok(self.db.lock().query_row(&format!("{ACCOUNT} WHERE mailbox = ?1"), [mailbox], row).optional()?)
    }

    fn password(&self, sealer: &Sealer, a: &Account) -> Option<String> {
        let sealed: Vec<u8> = self.db.lock().query_row("SELECT password FROM internet_accounts WHERE mailbox = ?1", [&a.mailbox], |r| r.get(0)).optional().ok().flatten()?;
        String::from_utf8(sealer.open(&sealed)?).ok()
    }

    /// Keep an account that was tried: its Inbox was `inbox`, and `found`
    /// is there to be brought in from days before.  Linking the same address
    /// again, for a new password, goes on where it was.
    fn keep_account(&self, sealer: &Sealer, mailbox: &str, l: &Link, inbox: imap::Inbox, start: i64, found: &[u32]) -> Result<()> {
        let mut c = self.db.lock();
        let t = c.transaction()?;
        let sealed = sealer.seal(l.password.as_bytes());
        let same: bool = t.query_row("SELECT address = ?2 AND read_host = ?3 FROM internet_accounts WHERE mailbox = ?1", params![mailbox, l.address, l.at.read.host], |r| r.get(0)).optional()?.unwrap_or(false);
        if same {
            t.execute(
                "UPDATE internet_accounts SET login = ?2, password = ?3, read_port = ?4, send_host = ?5, send_port = ?6, due = 0, failure = NULL WHERE mailbox = ?1",
                params![mailbox, l.login, sealed, l.at.read.port, l.at.send.host, l.at.send.port],
            )?;
        } else {
            t.execute("DELETE FROM internet_accounts WHERE mailbox = ?1", [mailbox])?;
            t.execute(
                "INSERT INTO internet_accounts (mailbox, address, login, password, read_host, read_port, send_host, send_port, start, validity, next) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![mailbox, l.address, l.login, sealed, l.at.read.host, l.at.read.port, l.at.send.host, l.at.send.port, start, inbox.validity, inbox.next],
            )?;
            list_found(&t, mailbox, found, start)?;
        }
        t.commit()?;
        Ok(())
    }

    /// Unlink an account: its password and what was to be fetched go, and
    /// what was sent and is waiting is told of as undeliverable when its turn
    /// comes.  The provider hears nothing.
    pub fn unlink(&self, mailbox: &str) -> Result<bool> {
        Ok(self.db.lock().execute("DELETE FROM internet_accounts WHERE mailbox = ?1", [mailbox])? > 0)
    }

    fn note_check(&self, a: &Account, now: i64, due: i64, failure: Option<&str>) -> Result<()> {
        let c = self.db.lock();
        // `checked` says up to when nothing can have been missed.
        c.execute("UPDATE internet_accounts SET due = ?2, failure = ?3 WHERE mailbox = ?1", params![a.mailbox, due, failure])?;
        if failure.is_none() {
            c.execute("UPDATE internet_accounts SET checked = ?2 WHERE mailbox = ?1", params![a.mailbox, now])?;
        }
        Ok(())
    }

    /// Note what was found in the Inbox and up to where was looked, both or
    /// neither.  Numbers that are new make the old ones to be fetched
    /// worthless.
    fn note_found(&self, a: &Account, inbox: imap::Inbox, found: &[u32], looked: Looked) -> Result<()> {
        let mut c = self.db.lock();
        let t = c.transaction()?;
        let not_before = match looked {
            Looked::On => 0,
            Looked::Anew => {
                t.execute("DELETE FROM internet_found WHERE mailbox = ?1", [&a.mailbox])?;
                a.start
            }
        };
        list_found(&t, &a.mailbox, found, not_before)?;
        t.execute("UPDATE internet_accounts SET validity = ?2, next = ?3 WHERE mailbox = ?1", params![a.mailbox, inbox.validity, inbox.next])?;
        t.commit()?;
        Ok(())
    }

    /// The messages still to be fetched, those tried least first.
    fn to_fetch(&self, mailbox: &str) -> Result<Vec<Found>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT uid, tries, not_before FROM internet_found WHERE mailbox = ?1 ORDER BY tries, uid LIMIT 10000")?;
        let v = q.query_map([mailbox], |r| Ok(Found { uid: r.get(0)?, tries: r.get(1)?, not_before: r.get(2)? }))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Note how often a message was asked for.
    fn tried(&self, mailbox: &str, uid: u32, tries: u32) -> Result<()> {
        self.db.lock().execute("UPDATE internet_found SET tries = ?3 WHERE mailbox = ?1 AND uid = ?2", params![mailbox, uid, tries])?;
        Ok(())
    }

    fn not_to_fetch(&self, mailbox: &str, uid: u32) -> Result<()> {
        self.db.lock().execute("DELETE FROM internet_found WHERE mailbox = ?1 AND uid = ?2", params![mailbox, uid])?;
        Ok(())
    }

    /// Whether a message was brought in before.  If so, where it is now is
    /// noted, so that a mark still finds it.
    fn came_before(&self, a: &Account, telling: &[u8], validity: u32, uid: u32) -> Result<bool> {
        let mut c = self.db.lock();
        let t = c.transaction()?;
        let known = t.execute("UPDATE internet_taken SET validity = ?4, uid = ?5 WHERE mailbox = ?1 AND address = ?2 AND telling = ?3", params![a.mailbox, a.address, telling, validity, uid])? > 0;
        if known {
            t.execute("DELETE FROM internet_found WHERE mailbox = ?1 AND uid = ?2", params![a.mailbox, uid])?;
        }
        t.commit()?;
        Ok(known)
    }

    /// Put a message in its mailbox, note that it came and take it off the
    /// list to fetch, all or nothing.
    fn bring_in(&self, taken: &Taken) -> Result<Delivered> {
        let Taken { account: a, made, .. } = taken;
        let m = self.create(&self.internet_name(&made.from)?, super::heading::STANDARD_MESSAGE, &[0, 0], &made.parts)?;
        let done = self.db.lock().transaction().map_err(Into::into).and_then(|t| {
            let Some(idx) = super::deliver(&t, &a.mailbox, m.id)? else { return Ok(Delivered::NoRoom) };
            t.execute("UPDATE messages SET posted = ?2 WHERE id = ?1", params![m.id, taken.came.clamp(0, m.posted)])?;
            t.execute(
                "INSERT INTO internet_taken (mailbox, address, telling, validity, uid, idx, whole, sender, subject, message_id, chain) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![a.mailbox, a.address, taken.telling, taken.validity, taken.uid, idx, made.whole, made.from, bare(&made.subject), made.message_id, made.references.join(" ")],
            )?;
            t.execute("DELETE FROM internet_found WHERE mailbox = ?1 AND uid = ?2", params![a.mailbox, taken.uid])?;
            t.commit()?;
            Ok(Delivered::InMailbox)
        });
        self.collect(m.id)?;
        if matches!(done, Ok(Delivered::InMailbox)) {
            self.stats.delivered();
            self.stats.waited(super::stats::Fate::Delivered, 0);
        }
        done
    }

    /// The marks the provider has not been told of yet.
    fn marks(&self, a: &Account) -> Result<Vec<Mark>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT telling, validity, uid, seen, answered FROM internet_taken WHERE mailbox = ?1 AND address = ?2 AND (seen = 1 OR answered = 1) LIMIT 1000")?;
        let rows: Vec<(Vec<u8>, u32, u32, u8, u8)> = q.query_map(params![a.mailbox, a.address], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(rows
            .into_iter()
            .flat_map(|(telling, validity, uid, seen, answered)| {
                [(seen, imap::Flag::Seen), (answered, imap::Flag::Answered)].into_iter().filter(|(s, _)| *s == 1).map(move |(_, flag)| Mark { telling: telling.clone(), validity, uid, flag })
            })
            .collect())
    }

    /// A mark was made, or can't be since the message is gone from the
    /// Inbox.
    fn marked(&self, a: &Account, m: &Mark) -> Result<()> {
        let column = match m.flag {
            imap::Flag::Seen => "seen",
            imap::Flag::Answered => "answered",
        };
        self.db.lock().execute(&format!("UPDATE internet_taken SET {column} = 2 WHERE mailbox = ?1 AND address = ?2 AND telling = ?3"), params![a.mailbox, a.address, m.telling])?;
        Ok(())
    }

    /// The Xerox name of an address: itself, or for one that is too long a
    /// short form that is kept.
    fn internet_name(&self, address: &str) -> Result<String> {
        if address.len() <= MAX_OBJECT {
            return Ok(format!("{address}:{DOMAIN}:{DOMAIN}"));
        }
        let c = self.db.lock();
        if let Some(n) = c.query_row("SELECT name FROM internet_names WHERE address = ?1", [address], |r| r.get::<_, String>(0)).optional()? {
            return Ok(format!("{n}:{DOMAIN}:{DOMAIN}"));
        }
        let (name, domain) = address.split_once('@').unwrap_or((address, ""));
        let domain: String = domain.chars().skip(domain.len().saturating_sub(18)).collect();
        for n in 1.. {
            let number = format!("~{n}@");
            let room = MAX_OBJECT - domain.len() - number.len();
            let short = format!("{}{number}{domain}", name.chars().take(room).collect::<String>());
            if c.execute("INSERT OR IGNORE INTO internet_names (name, address) VALUES (?1, ?2)", params![short, address])? > 0 {
                return Ok(format!("{short}:{DOMAIN}:{DOMAIN}"));
            }
        }
        Ok(String::new())
    }

    /// The internet address a name stands for, if it does.  Star takes no
    /// name with an @, so there it is typed with a %.
    pub fn internet_address(&self, name: &Name) -> Option<String> {
        let name = match name.object.rsplit_once('%') {
            _ if name.object.contains('@') => name.object.clone(),
            Some((who, domain)) if domain.contains('.') => format!("{who}@{domain}"),
            _ => return None,
        };
        let kept: Option<String> = self.db.lock().query_row("SELECT address FROM internet_names WHERE name = ?1", [&name], |r| r.get(0)).optional().ok().flatten();
        Some(kept.unwrap_or(name)).filter(|a| is_address(a))
    }

    /// Its owner opened a message outside a workstation: one from the
    /// internet is marked as read at the provider too.
    pub fn note_opened(&self, mailbox: &str, index: u32) -> Result<()> {
        note_read(&self.db.lock(), mailbox, index, index)
    }

    /// Whether a user can send to the internet.
    pub fn may_send_out(&self, user: &str) -> bool {
        self.internet_allowed() && matches!(self.account(user), Ok(Some(_)))
    }

    /// Note that a user posted a message here, which lets it go out.
    pub(crate) fn note_posted(&self, id: i64, user: &str) -> Result<()> {
        self.db.lock().execute("INSERT OR REPLACE INTO internet_posted (message, mailbox) VALUES (?1, ?2)", params![id, user])?;
        Ok(())
    }

    /// Whose account a message may go out through.
    pub(crate) fn sent_by(&self, id: i64) -> Option<String> {
        let user: String = self.db.lock().query_row("SELECT mailbox FROM internet_posted WHERE message = ?1", [id], |r| r.get(0)).optional().ok().flatten()?;
        self.may_send_out(&user).then_some(user)
    }

    pub(super) fn queue_for_internet(&self, id: i64, since: i64, to: &Recipient) -> Result<()> {
        let Some(address) = self.internet_address(&to.name) else { return Ok(()) };
        self.db.lock().execute(
            "INSERT OR IGNORE INTO internet_queue (message, recipient, name, id, report, since, due) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
            params![id, address, to.name.to_string(), to.id, to.report as u16, since],
        )?;
        Ok(())
    }

    /// Recipients on the internet that mail waits for.
    pub fn internet_queue_length(&self) -> u64 {
        self.db.lock().query_row("SELECT COUNT(*) FROM internet_queue", [], |r| r.get::<_, i64>(0)).map_or(0, |n| n.max(0) as u64)
    }

    /// The users whose mail for the internet can go now, or may have gone.
    fn senders(&self, now: i64) -> Result<Vec<String>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT DISTINCT p.mailbox FROM internet_queue q JOIN internet_posted p ON p.message = q.message WHERE q.due <= ?1 OR q.sending LIMIT 1000")?;
        let v = q.query_map([now], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// A user's messages with recipients on the internet, by whether their
    /// last line may have gone.
    fn leaving(&self, user: &str, sending: bool, now: i64) -> Result<Vec<Leaving>> {
        let rows: Vec<(i64, String, Recipient, i64)> = {
            let c = self.db.lock();
            let mut q = c.prepare("SELECT q.message, recipient, name, id, report, since FROM internet_queue q JOIN internet_posted p ON p.message = q.message WHERE p.mailbox = ?1 AND sending = ?2 AND due <= ?3 ORDER BY q.message, recipient LIMIT 5000")?;
            let v = q
                .query_map(params![user, sending, now], |r| Ok((r.get(0)?, r.get(1)?, Recipient { name: Name::parse(&r.get::<_, String>(2)?, &Name::default()), id: r.get(3)?, report: Report::from_word(r.get(4)?) }, r.get(5)?)))?
                .collect::<std::result::Result<_, _>>()?;
            v
        };
        let mut out: Vec<Leaving> = Vec::new();
        for (id, address, r, since) in rows {
            if let Some(l) = out.last_mut().filter(|l| l.message.id == id && l.to.len() < MAX_RECIPIENTS) {
                l.to.push((r, address));
            } else if let Some(message) = self.message(id)? {
                out.push(Leaving { message, to: vec![(r, address)], since });
            }
        }
        Ok(out)
    }

    /// Set each of these recipients in one transaction.
    fn each_leaving(&self, l: &Leaving, to: &[&str], sql: &str, value: Option<i64>) -> Result<()> {
        let mut c = self.db.lock();
        let t = c.transaction()?;
        for a in to {
            match value {
                Some(v) => t.execute(sql, params![l.message.id, a, v])?,
                None => t.execute(sql, params![l.message.id, a])?,
            };
        }
        t.commit()?;
        Ok(())
    }

    /// The last line is about to go to these.
    fn sending(&self, l: &Leaving, to: &[&str], yes: bool) -> Result<()> {
        self.each_leaving(l, to, "UPDATE internet_queue SET sending = ?3 WHERE message = ?1 AND recipient = ?2", Some(yes.into()))
    }

    fn send_later(&self, l: &Leaving, to: &[&str], due: i64) -> Result<()> {
        self.each_leaving(l, to, "UPDATE internet_queue SET due = ?3 WHERE message = ?1 AND recipient = ?2", Some(due))
    }

    /// These need nothing more: it went, or its sender was told.
    fn left(&self, l: &Leaving, to: &[&str]) -> Result<()> {
        self.each_leaving(l, to, "DELETE FROM internet_queue WHERE message = ?1 AND recipient = ?2", None)?;
        self.collect(l.message.id)
    }

    /// Whether an account has sent all it may for now; if not, count one.
    fn sent_enough(&self, mailbox: &str, now: i64) -> Result<bool> {
        let c = self.db.lock();
        c.execute("DELETE FROM internet_sent WHERE at < ?1 OR at > ?2", params![now - 3600, now + 60])?;
        let n: i64 = c.query_row("SELECT COUNT(*) FROM internet_sent WHERE mailbox = ?1", [mailbox], |r| r.get(0))?;
        if n >= MAX_AN_HOUR as i64 {
            return Ok(true);
        }
        c.execute("INSERT INTO internet_sent (mailbox, at) VALUES (?1, ?2)", params![mailbox, now])?;
        Ok(false)
    }

    /// The message a user's message answers: the last that came from one of
    /// those it goes to with the same subject.
    fn answers(&self, a: &Account, to: &[&str], subject: &str) -> Result<Option<Answers>> {
        let told = subject.trim();
        if bare(told).len() == told.len() {
            return Ok(None);
        }
        let c = self.db.lock();
        let mut q = c.prepare("SELECT message_id, chain FROM internet_taken WHERE mailbox = ?1 AND address = ?2 AND sender = ?3 COLLATE NOCASE AND subject = ?4 COLLATE NOCASE AND message_id IS NOT NULL ORDER BY idx DESC LIMIT 1")?;
        for sender in to {
            let found = q.query_row(params![a.mailbox, a.address, sender, bare(told)], |r| Ok(Answers { message_id: r.get(0)?, chain: r.get::<_, String>(1)?.split_whitespace().map(str::to_string).collect() })).optional()?;
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    fn note_answered(&self, a: &Account, answered: &Answers) -> Result<()> {
        self.db.lock().execute("UPDATE internet_taken SET answered = 1 WHERE mailbox = ?1 AND address = ?2 AND message_id = ?3 AND answered = 0", params![a.mailbox, a.address, answered.message_id])?;
        Ok(())
    }

    /// After a database was put back from a backup: what was waiting then
    /// may have gone since.
    pub(super) fn internet_restored(&self) -> Result<()> {
        self.db.lock().execute("UPDATE internet_queue SET sending = 1", [])?;
        Ok(())
    }
}

/// List messages to be fetched.
fn list_found(t: &Transaction, mailbox: &str, found: &[u32], not_before: i64) -> Result<()> {
    for uid in found {
        t.execute("INSERT OR IGNORE INTO internet_found (mailbox, uid, not_before) VALUES (?1, ?2, ?3)", params![mailbox, uid, not_before])?;
    }
    Ok(())
}

/// The owner has read these messages, or deleted them after reading: those
/// that came whole from the internet are to be marked so at the provider.
pub(super) fn note_read(c: &rusqlite::Connection, mailbox: &str, low: u32, high: u32) -> Result<()> {
    c.execute("UPDATE internet_taken SET seen = 1 WHERE mailbox = ?1 AND idx BETWEEN ?2 AND ?3 AND seen = 0 AND whole", params![mailbox, low, high])?;
    Ok(())
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::{made_of, Heard};
