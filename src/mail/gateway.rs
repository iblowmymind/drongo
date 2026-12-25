//! The External Mail Gateway: mail between this internetwork and foreign
//! ones (other Xerox Network Mail Systems) over dial-up lines.  A foreign
//! gateway is known by its phone number; foreign domains are attached to
//! one; mail for a recipient in a foreign domain waits on the gateway
//! queue until one of the foreign gateway's calling intervals, when the
//! gateway calls about every 15 minutes while mail waits.  Inbound mail
//! arrives on calls the foreign gateways make to this one's number.
//!
//! Services 11.2 (`MailGatewayImpl`, `MGWXNSPolicyImpl`,
//! `MGWXNSQueueReaderImpl`) and SDS 14 keep gateways, domains and intervals
//! this way; the commands are Services 11.0's.  A message the foreign
//! gateway refuses, or that waits when a calling interval ends without a
//! call that got through, goes to the pending queue, from where it comes
//! back until its delivery time is over.  A phone number that starts with
//! `!` names a gateway reached over the internetwork
//! (`xns::mail::gateway`).  Any other is a `host:port`, as Drongo's lines
//! are TCP like an emulated server's RS-232-C port.  What crosses them is
//! the Services protocol: `link` carries the packets, `call` the messages
//! and `xns::mail::foreign` has their form.  `x400` is the other half of
//! the Services 11.2 gateway.

pub mod call;
mod link;
pub mod registration;
pub mod x400;

use super::routing::{Recipient, Report, PENDING_WAIT};
use super::{Message, Result, Store};
use crate::chs::Name;
use crate::server::Server;
use crate::xns::mail::foreign;
use crate::xns::mail::gateway::unserved;
use crate::xns::mail::interserver::Forwarded;
use crate::xns::mail::report::Reason;
use crate::xns::mail::routing::{Mail, Router};
use rusqlite::{params, OptionalExtension};
use call::{Call, Form, Verdict};
use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS gateway (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS foreign_gateways (
    phone TEXT PRIMARY KEY COLLATE NOCASE,
    last_attempt INTEGER, last_success INTEGER, failure TEXT
);
CREATE TABLE IF NOT EXISTS calling_intervals (
    phone TEXT NOT NULL COLLATE NOCASE, start INTEGER NOT NULL, stop INTEGER NOT NULL,
    PRIMARY KEY (phone, start)
);
CREATE TABLE IF NOT EXISTS foreign_domains (domain TEXT PRIMARY KEY COLLATE XEROX, phone TEXT NOT NULL COLLATE NOCASE);
CREATE TABLE IF NOT EXISTS gateway_queue (
    message INTEGER NOT NULL REFERENCES messages(id),
    recipient TEXT NOT NULL COLLATE NOCASE,
    id INTEGER NOT NULL,
    report INTEGER NOT NULL,
    since INTEGER NOT NULL,
    phone TEXT NOT NULL COLLATE NOCASE,
    PRIMARY KEY (message, recipient)
);
";

/// What a "phone number" starts with that names a gateway reached over the
/// internetwork instead.
pub const NETWORK_MARK: char = '!';

/// The tables of both halves.
pub(super) fn schema() -> String {
    format!("{SCHEMA}{}", x400::SCHEMA)
}

/// The most messages one call carries.
const MAX_PER_CALL: usize = 500;
/// The most lines open to this gateway at once.
const MAX_LINES: usize = 16;
/// How often the gateway calls while mail waits in a calling interval.
pub const RETRY: i64 = 15 * 60;
const MINUTES_A_DAY: u32 = 24 * 60;

/// A calling interval, in minutes after midnight (local time); stop after
/// start, at most midnight (1440).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub start: u32,
    pub stop: u32,
}

impl Interval {
    pub fn contains(&self, minute: u32) -> bool {
        (self.start..self.stop).contains(&minute)
    }
}

/// Whether the calling interval `minute` is in ends before another call
/// could be made, one past midnight counting as one interval
/// (`MGWXNSPolicyImpl` entries 3 and 8).
fn last_call(intervals: &[Interval], minute: u32) -> bool {
    let Some(now) = intervals.iter().find(|i| i.contains(minute)) else { return true };
    let after_midnight = intervals.iter().find(|i| now.stop == MINUTES_A_DAY && i.start == 0 && *i != now).map_or(0, |i| i.stop);
    i64::from(minute) + RETRY / 60 >= i64::from(now.stop + after_midnight)
}

/// `hh:mm`, as the gateway's prompts take and show times.
pub fn time_text(minute: u32) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// The intervals a typed start and length make, in minutes: one, or two
/// when it runs past midnight; none for no length, or more than a day.
/// No length from midnight is the whole day, since an end of 0 is midnight
/// (`MailGatewayImpl` entry 53).
pub fn intervals(start: u32, length: u32) -> Option<Vec<Interval>> {
    let length = if (start, length) == (0, 0) { MINUTES_A_DAY } else { length };
    if start >= MINUTES_A_DAY || !(1..=MINUTES_A_DAY).contains(&length) {
        return None;
    }
    match start + length {
        stop @ ..=MINUTES_A_DAY => Some(vec![Interval { start, stop }]),
        stop => Some(vec![Interval { start, stop: MINUTES_A_DAY }, Interval { start: 0, stop: stop - MINUTES_A_DAY }]),
    }
}

/// How the calls to another gateway went.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Transfers {
    pub last_attempt: Option<i64>,
    pub last_success: Option<i64>,
    pub failure: Option<String>,
}

/// A foreign gateway as Show Foreign Gateway shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Foreign {
    pub phone: String,
    pub intervals: Vec<Interval>,
    pub domains: Vec<String>,
    pub transfers: Transfers,
}

/// Why a change to the gateway was refused, in the message texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Overlaps,
    NoSuchInterval,
    UnknownGateway,
    Known,
    DomainServed,
    Clearinghouse,
}

impl Refused {
    pub fn text(self) -> &'static str {
        match self {
            Refused::Overlaps => "Calling interval overlaps another interval.",
            Refused::NoSuchInterval => "No such calling interval exists.",
            Refused::UnknownGateway => "No such Foreign Gateway is known to this Mail Service.",
            Refused::Known => "Foreign Gateway already known to this Mail Service.",
            Refused::DomainServed => "Foreign domain already served by this mail service",
            Refused::Clearinghouse => "Unexpected problem with Clearinghouse.",
        }
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.text())
    }
}

/// While the Mail Service runs: the inbound line and the counts Show
/// RS232C Port Statistics gives.
#[derive(Default)]
pub struct Runtime {
    listening: Mutex<Vec<Arc<AtomicBool>>>,
    /// Calls in progress, by phone number, or X.400 partner.
    calling: Mutex<Vec<String>>,
    pub messages_sent: AtomicU64,
    pub messages_received: AtomicU64,
    pub bytes_sent: AtomicU64,
    pub bytes_received: AtomicU64,
    pub link_failures: AtomicU64,
}

impl Runtime {
    pub fn count_sent(&self, bytes: u64) {
        self.bytes_sent.fetch_add(bytes, Ordering::Relaxed);
        self.messages_sent.fetch_add(1, Ordering::Relaxed);
    }

    pub fn count_received(&self, bytes: u64) {
        self.bytes_received.fetch_add(bytes, Ordering::Relaxed);
        self.messages_received.fetch_add(1, Ordering::Relaxed);
    }

    /// Make a call, unless one to the same place is in progress.
    fn alone<T>(&self, phone: &str, call: impl FnOnce() -> T) -> std::result::Result<T, String> {
        {
            let mut c = lock(&self.calling);
            if c.iter().any(|p| p.eq_ignore_ascii_case(phone)) {
                return Err("Transfer in progress.".into());
            }
            c.push(phone.to_string());
        }
        let r = call();
        lock(&self.calling).retain(|p| !p.eq_ignore_ascii_case(phone));
        Ok(r)
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Store {
    fn gateway_setting(&self, k: &str) -> Option<String> {
        self.db.lock().query_row("SELECT value FROM gateway WHERE key = ?1", [k], |r| r.get(0)).optional().ok().flatten()
    }

    fn set_gateway_setting(&self, k: &str, v: &str) -> Result<()> {
        self.db.lock().execute("INSERT OR REPLACE INTO gateway (key, value) VALUES (?1, ?2)", params![k, v])?;
        Ok(())
    }

    /// This gateway's own number (the address it answers at) and dialer
    /// type, once Change RS232C Port has set them.
    pub fn local_gateway(&self) -> Option<(String, String)> {
        Some((self.gateway_setting("phone")?, self.gateway_setting("dialer").unwrap_or_default()))
    }

    pub fn set_local_gateway(&self, phone: &str, dialer: &str) -> Result<()> {
        self.set_gateway_setting("phone", phone)?;
        self.set_gateway_setting("dialer", dialer)
    }

    /// Whether this Mail Service is an External Mail Gateway.
    pub fn is_gateway(&self) -> bool {
        self.local_gateway().is_some() || !self.foreign_gateways().unwrap_or_default().is_empty() || self.x400_own().is_some()
    }

    pub fn foreign_gateways(&self) -> Result<Vec<String>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT phone FROM foreign_gateways ORDER BY phone LIMIT 1000")?;
        let v = q.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// One foreign gateway, if known.
    pub fn foreign_gateway(&self, phone: &str) -> Result<Option<Foreign>> {
        let c = self.db.lock();
        let Some((phone, last_attempt, last_success, failure)) = c
            .query_row("SELECT phone, last_attempt, last_success, failure FROM foreign_gateways WHERE phone = ?1", [phone], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .optional()?
        else {
            return Ok(None);
        };
        let mut q = c.prepare("SELECT start, stop FROM calling_intervals WHERE phone = ?1 ORDER BY start")?;
        let intervals = q.query_map([&phone], |r| Ok(Interval { start: r.get(0)?, stop: r.get(1)? }))?.collect::<std::result::Result<_, _>>()?;
        let mut q = c.prepare("SELECT domain FROM foreign_domains WHERE phone = ?1 ORDER BY domain")?;
        let domains = q.query_map([&phone], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(Some(Foreign { phone, intervals, domains, transfers: Transfers { last_attempt, last_success, failure } }))
    }

    /// Add a foreign gateway with its first calling interval(s).
    pub fn add_foreign_gateway(&self, phone: &str, first: &[Interval]) -> Result<std::result::Result<(), Refused>> {
        if self.foreign_gateway(phone)?.is_some() {
            return Ok(Err(Refused::Known));
        }
        let c = self.db.lock();
        c.execute("INSERT INTO foreign_gateways (phone) VALUES (?1)", [phone])?;
        for i in first {
            c.execute("INSERT INTO calling_intervals (phone, start, stop) VALUES (?1, ?2, ?3)", params![phone, i.start, i.stop])?;
        }
        Ok(Ok(()))
    }

    /// Add intervals to a foreign gateway; none if one overlaps.
    pub fn add_intervals(&self, phone: &str, new: &[Interval]) -> Result<std::result::Result<(), Refused>> {
        let Some(f) = self.foreign_gateway(phone)? else { return Ok(Err(Refused::UnknownGateway)) };
        if new.iter().any(|n| f.intervals.iter().any(|i| n.start < i.stop && i.start < n.stop)) {
            return Ok(Err(Refused::Overlaps));
        }
        let c = self.db.lock();
        for i in new {
            c.execute("INSERT INTO calling_intervals (phone, start, stop) VALUES (?1, ?2, ?3)", params![f.phone, i.start, i.stop])?;
        }
        Ok(Ok(()))
    }

    /// Remove the interval starting at `start`.
    pub fn delete_interval(&self, phone: &str, start: u32) -> Result<std::result::Result<(), Refused>> {
        let n = self.db.lock().execute("DELETE FROM calling_intervals WHERE phone = ?1 AND start = ?2", params![phone, start])?;
        Ok(if n == 0 { Err(Refused::NoSuchInterval) } else { Ok(()) })
    }

    /// Give a foreign gateway a new number; its domains and queued mail
    /// follow it.
    pub fn renumber_foreign_gateway(&self, phone: &str, new: &str) -> Result<std::result::Result<(), Refused>> {
        if self.foreign_gateway(new)?.is_some() {
            return Ok(Err(Refused::Known));
        }
        let c = self.db.lock();
        for t in ["foreign_gateways", "calling_intervals", "foreign_domains", "gateway_queue"] {
            c.execute(&format!("UPDATE {t} SET phone = ?1 WHERE phone = ?2"), params![new, phone])?;
        }
        Ok(Ok(()))
    }

    /// Delete a foreign gateway with its intervals and domains.  Mail
    /// waiting for it is routed anew, so its senders hear that it can't be
    /// delivered (`MGWXNSQueueReaderImpl` entry 17).
    pub fn delete_foreign_gateway(&self, phone: &str) -> Result<()> {
        self.gateway_to_pending(phone, 0)?;
        let c = self.db.lock();
        for t in ["foreign_gateways", "calling_intervals", "foreign_domains"] {
            c.execute(&format!("DELETE FROM {t} WHERE phone = ?1"), [phone])?;
        }
        Ok(())
    }

    /// Foreign domains (`domain:organization`) and their gateways.
    pub fn foreign_domains(&self) -> Result<Vec<(String, String)>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT domain, phone FROM foreign_domains ORDER BY domain LIMIT 10000")?;
        let v = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// The foreign gateway serving `domain:organization`, if it is foreign.
    pub fn foreign_domain(&self, domain: &str) -> Option<String> {
        self.db.lock().query_row("SELECT phone FROM foreign_domains WHERE domain = ?1", [domain], |r| r.get(0)).optional().ok().flatten()
    }

    /// Where mail for `name` waits on the gateway queue, if it is in a
    /// foreign or a message domain.
    pub fn gateway_for(&self, name: &Name) -> Option<String> {
        self.foreign_domain(&format!("{}:{}", name.domain, name.organization)).or_else(|| self.x400_route(name).map(|(_, partner)| x400::line(&partner)))
    }

    pub fn add_foreign_domain(&self, domain: &str, phone: &str) -> Result<std::result::Result<(), Refused>> {
        let Some(f) = self.foreign_gateway(phone)? else { return Ok(Err(Refused::UnknownGateway)) };
        if self.foreign_domain(domain).is_some() {
            return Ok(Err(Refused::DomainServed));
        }
        self.db.lock().execute("INSERT INTO foreign_domains (domain, phone) VALUES (?1, ?2)", params![domain, f.phone])?;
        Ok(Ok(()))
    }

    pub fn delete_foreign_domain(&self, domain: &str) -> Result<bool> {
        Ok(self.db.lock().execute("DELETE FROM foreign_domains WHERE domain = ?1", [domain])? > 0)
    }

    /// Remove every foreign gateway and domain and the local gateway's
    /// number (Expunge Mail Gateway).
    pub fn expunge_gateway(&self) -> Result<()> {
        for p in self.foreign_gateways()? {
            self.delete_foreign_gateway(&p)?;
        }
        self.expunge_x400()?;
        self.db.lock().execute("DELETE FROM gateway", [])?;
        Ok(())
    }

    /// Recipients on the gateway queue.
    pub fn gateway_queue_length(&self) -> u64 {
        self.db.lock().query_row("SELECT COUNT(*) FROM gateway_queue", [], |r| r.get::<_, i64>(0)).map_or(0, |n| n.max(0) as u64)
    }

    /// Put a recipient of message `id` on the gateway queue, or on the
    /// pending queue to be routed anew if the domain is no longer foreign.
    pub(super) fn queue_for_gateway(&self, id: i64, since: i64, to: &Recipient) -> Result<()> {
        let Some(phone) = self.gateway_for(&to.name) else {
            return self.queue_pending(id, since, 0, to);
        };
        self.db
            .lock()
            .execute("INSERT OR IGNORE INTO gateway_queue (message, recipient, id, report, since, phone) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![id, to.name.to_string(), to.id, to.report as u16, since, phone])?;
        self.count_queues();
        Ok(())
    }

    /// The messages waiting for `phone`, with their recipients.
    pub(crate) fn waiting(&self, phone: &str) -> Result<Vec<Waiting>> {
        let rows: Vec<(i64, Recipient, i64)> = {
            let c = self.db.lock();
            let mut q = c.prepare("SELECT message, recipient, id, report, since FROM gateway_queue WHERE phone = ?1 ORDER BY message, recipient")?;
            let v = q
                .query_map([phone], |r| Ok((r.get(0)?, Recipient { name: Name::parse(&r.get::<_, String>(1)?, &Name::default()), id: r.get(2)?, report: Report::from_word(r.get(3)?) }, r.get(4)?)))?
                .collect::<std::result::Result<_, _>>()?;
            v
        };
        let mut out: Vec<Waiting> = Vec::new();
        for (id, r, since) in rows {
            if let Some(w) = out.last_mut().filter(|w| w.message.id == id) {
                w.to.push(r);
                continue;
            }
            if out.len() >= MAX_PER_CALL {
                break;
            }
            if let Some(message) = self.message(id)? {
                out.push(Waiting { message, to: vec![r], since });
            }
        }
        Ok(out)
    }

    /// Whether mail waits for `phone`.
    pub fn waits_for(&self, phone: &str) -> bool {
        self.db.lock().query_row("SELECT EXISTS (SELECT 1 FROM gateway_queue WHERE phone = ?1)", [phone], |r| r.get(0)).unwrap_or(false)
    }

    pub(crate) fn sent(&self, phone: &str, id: i64) -> Result<()> {
        self.db.lock().execute("DELETE FROM gateway_queue WHERE phone = ?1 AND message = ?2", params![phone, id])?;
        self.count_queues();
        self.collect(id)
    }

    /// The foreign gateway did not take a message: its recipients go on the
    /// pending queue, to be routed again at `due` or given up when the
    /// message's time is over (`MGWXNSPolicyImpl` entry 13).
    pub(crate) fn refused(&self, phone: &str, w: &Waiting, due: i64) -> Result<()> {
        for r in &w.to {
            self.queue_pending(w.message.id, w.since, due, r)?;
        }
        self.sent(phone, w.message.id)
    }

    /// The same for all that waits for a foreign gateway.
    fn gateway_to_pending(&self, phone: &str, due: i64) -> Result<()> {
        loop {
            let waiting = self.waiting(phone)?;
            if waiting.is_empty() {
                return Ok(());
            }
            waiting.iter().try_for_each(|w| self.refused(phone, w, due))?;
        }
    }

    fn record_call(&self, phone: &str, now: i64, failure: Option<&str>) -> Result<()> {
        let c = self.db.lock();
        match failure {
            None => c.execute("UPDATE foreign_gateways SET last_attempt = ?2, last_success = ?2, failure = NULL WHERE phone = ?1", params![phone, now])?,
            Some(f) => c.execute("UPDATE foreign_gateways SET last_attempt = ?2, failure = ?3 WHERE phone = ?1", params![phone, now, f])?,
        };
        Ok(())
    }

    /// Whether a call to `phone` is in progress.
    pub fn calling(&self, phone: &str) -> bool {
        lock(&self.gateway.calling).iter().any(|p| p.eq_ignore_ascii_case(phone))
    }
}

/// A message on the gateway queue, with its recipients behind one gateway
/// and from when its time to be delivered runs.
#[derive(Debug)]
pub(crate) struct Waiting {
    pub message: Message,
    pub to: Vec<Recipient>,
    since: i64,
}

/// The minute of the day now, in local time.
pub fn minute_now(now: i64) -> u32 {
    ((now + crate::time::host_utc_offset()).rem_euclid(86_400) / 60) as u32
}

/// Call each foreign gateway that has mail waiting, is in a calling
/// interval and was not called in the last 15 minutes.
pub fn call_due(server: &Arc<Server>, now: i64) {
    let m = &server.mail;
    let minute = minute_now(now);
    for phone in m.foreign_gateways().unwrap_or_default() {
        let Ok(Some(f)) = m.foreign_gateway(&phone) else { continue };
        let recent = f.transfers.last_attempt.is_some_and(|t| now - t < RETRY && now >= t);
        if m.waits_for(&phone) && !recent && f.intervals.iter().any(|i| i.contains(minute)) && !m.calling(&phone) {
            let s = server.clone();
            std::thread::spawn(move || {
                let _ = call(&s, &phone);
            });
        }
    }
}

/// Call a foreign gateway now and send what waits for it; the failure's
/// words (the MailGateway message texts) if the transfer failed.
pub fn call(server: &Server, phone: &str) -> std::result::Result<usize, String> {
    let m = &server.mail;
    let r = m.gateway.alone(phone, || transfer(server, phone))?;
    let now = crate::store::now_unix();
    let _ = m.record_call(phone, now, r.as_ref().err().map(String::as_str));
    if r.is_err() {
        m.gateway.link_failures.fetch_add(1, Ordering::Relaxed);
        let intervals = m.foreign_gateway(phone).ok().flatten().map(|f| f.intervals).unwrap_or_default();
        if last_call(&intervals, minute_now(now)) {
            if let Err(e) = m.gateway_to_pending(phone, now + PENDING_WAIT) {
                server.log_failure("Mail Service", &format!("Mail Gateway: {e}"));
            }
        }
    }
    if let Err(why) = &r {
        server.log_failure("Mail Service", &format!("XNS Mail Gateway connection failure: {why} ({phone})"));
    }
    r
}

/// A failure in the words of Show Foreign Gateway.
fn words(e: &std::io::Error) -> String {
    match e.kind() {
        ErrorKind::TimedOut => "Connection timed out".into(),
        ErrorKind::ConnectionRefused => "Connection rejected".into(),
        ErrorKind::InvalidData => "Protocol error".into(),
        _ => "Link failed".into(),
    }
}

fn transfer(server: &Server, phone: &str) -> std::result::Result<usize, String> {
    let m = &server.mail;
    if let Some(name) = phone.strip_prefix(NETWORK_MARK) {
        return crate::xns::mail::gateway::transfer(server, phone, name);
    }
    let dial = crate::rbs::run::dial_address(phone).ok_or("Invalid address")?;
    let addr = std::net::ToSocketAddrs::to_socket_addrs(dial.as_str()).ok().and_then(|mut a| a.next()).ok_or("Invalid address")?;
    let line = TcpStream::connect_timeout(&addr, Duration::from_secs(30)).map_err(|_| "Connection rejected")?;
    let own = m.local_gateway().map(|(number, _)| number).unwrap_or_default();
    let mut call = Call::place(line, &own).map_err(|e| words(&e))?;
    let trouble = |_| "Unexpected problem.";
    let (waiting, too_complex): (Vec<_>, Vec<_>) = m.waiting(phone).map_err(trouble)?.into_iter().partition(|w| call.form() == Form::New || foreign::has_old_form(&w.message));
    let here = Name::parse(&server.name(), &Name::default());
    let router = Router { store: m, db: &server.chs, here: &here, network: None };
    for w in too_complex {
        router.give_up(&w.message, &w.to, Reason::TooComplex).map_err(trouble)?;
        m.sent(phone, w.message.id).map_err(trouble)?;
    }
    let (waiting, served): (Vec<_>, Vec<_>) = waiting.into_iter().partition(|w| call.form() == Form::New || !unserved(&w.message, &w.to).is_empty());
    for w in served {
        m.sent(phone, w.message.id).map_err(trouble)?;
    }
    let mut sent = 0;
    for (n, w) in waiting.iter().enumerate() {
        let id = w.message.id;
        let (verdict, size) = send(server, &mut call, w, n + 1 == waiting.len()).map_err(|e| words(&e))?;
        if verdict == Verdict::Refused {
            m.refused(phone, w, crate::store::now_unix() + PENDING_WAIT).map_err(|_| "Mail Service database full")?;
            server.log_failure("Mail Service", &format!("XNS message refused by {phone}"));
            continue;
        }
        m.gateway.count_sent(size);
        m.sent(phone, id).map_err(|_| "Mail Service database full")?;
        server.log("Mail Service", &format!("XNS message sent to {phone}"));
        sent += 1;
    }
    call.close();
    Ok(sent)
}

/// Send a message on a call: what became of it, and its bytes.
fn send(server: &Server, call: &mut Call, w: &Waiting, last: bool) -> std::io::Result<(Verdict, u64)> {
    let m = &server.mail;
    let me = Name::parse(&server.name(), &Name::default());
    let unread = std::io::Error::other;
    let form = call.form();
    let mut line = call.message(last);
    if form == Form::Old {
        let parts = (0..w.message.parts.len()).map(|n| m.part(&w.message, n)).collect::<Result<_>>().map_err(unread)?;
        let whole = foreign::old(&server.chs, &me, &w.message, &w.to, parts);
        line.write(&whole)?;
        return Ok((line.finish()?, whole.len() as u64));
    }
    let head = foreign::head(&me, &w.message, &w.to);
    let mut content = m.content(&w.message, &[]).map_err(unread)?;
    let size = head.len() as u64 + content.len();
    line.write(&head)?;
    loop {
        let (piece, end) = content.read_piece(64 * 1024)?;
        line.write(&piece)?;
        if end {
            return Ok((line.finish()?, size));
        }
    }
}

/// Answer foreign gateways at the local gateway number, and X.400 partners
/// at the local NSAP, while the Mail Service runs.
pub fn listen(server: &Arc<Server>) {
    let m = &server.mail;
    stop_listening(m);
    if let Some((phone, _)) = m.local_gateway() {
        listen_at(server, &phone, answer);
    }
    if let Some(own) = m.x400_own() {
        listen_at(server, &own.address, x400::answer);
    }
}

type Answer = fn(&Weak<Server>, TcpStream, &AtomicBool) -> std::io::Result<()>;

fn listen_at(server: &Arc<Server>, address: &str, answer: Answer) {
    let Ok(l) = TcpListener::bind(address) else {
        server.log_failure("Mail Service", &format!("Mail Gateway: cannot answer at {address}."));
        return;
    };
    let _ = l.set_nonblocking(true);
    let stop = Arc::new(AtomicBool::new(false));
    lock(&server.mail.gateway.listening).push(stop.clone());
    let me = Arc::downgrade(server);
    std::thread::spawn(move || {
        let open = Arc::new(());
        while !stop.load(Ordering::SeqCst) {
            match l.accept() {
                Ok((c, _)) if Arc::strong_count(&open) <= MAX_LINES => {
                    let (me, stop, open) = (me.clone(), stop.clone(), open.clone());
                    std::thread::spawn(move || {
                        let _open = open;
                        let _ = c.set_nonblocking(false);
                        let _ = answer(&me, c, &stop);
                    });
                }
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(200)),
            }
        }
    });
}

pub fn stop_listening(m: &Store) {
    for f in lock(&m.gateway.listening).drain(..) {
        f.store(true, Ordering::SeqCst);
    }
}

/// Answer the calls that come on a line, which an emulated server's port
/// keeps open between them.
fn answer(server: &Weak<Server>, line: TcpStream, stop: &AtomicBool) -> std::io::Result<()> {
    let mut call = Call::answering(line)?;
    while !stop.load(Ordering::SeqCst) {
        if !call.answer(Instant::now() + Duration::from_secs(1))? {
            continue;
        }
        let Some(server) = server.upgrade() else { break };
        if let Err(e) = take_messages(&server, &mut call) {
            server.log_failure("Mail Service", &format!("XNS Mail Gateway connection failure: {}", words(&e)));
        }
        call.hang_up()?;
    }
    Ok(())
}

/// Deliver each message of a call to the mailboxes here its recipients
/// have, and tell the caller so.
fn take_messages(server: &Server, call: &mut Call) -> std::io::Result<()> {
    let m = &server.mail;
    for _ in 0..MAX_PER_CALL {
        let read = foreign::read(call.form(), &mut || call.piece(), || m.receive().map_err(std::io::Error::other));
        let failure = match read {
            Ok(None) => return Ok(()),
            Ok(Some(msg)) => match deliver(server, &msg) {
                Ok(()) => {
                    server.log("Mail Service", &format!("XNS message received from {}", msg.sender()));
                    m.gateway.count_received(msg.parts.iter().map(|p| p.1.len()).sum());
                    call.tell(Verdict::Taken)?;
                    continue;
                }
                Err(e) => format!("XNS message from {} refused: {e}", msg.sender()),
            },
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset | ErrorKind::UnexpectedEof | ErrorKind::BrokenPipe) => return Err(e),
            Err(e) => format!("XNS message refused: {}", words(&e)),
        };
        server.log_failure("Mail Service", &failure);
        call.tell(Verdict::Refused)?;
    }
    Ok(())
}

/// Deliver a message from a foreign gateway as any other, its sender
/// hearing of recipients it can't have, which those reached only through a
/// gateway are.
fn deliver(server: &Server, msg: &Forwarded) -> Result<()> {
    let here = Name::parse(&server.name(), &Name::default());
    let return_to = msg.return_to.as_ref().or(msg.originator.as_ref());
    let router = Router { store: &server.mail, db: &server.chs, here: &here, network: None };
    let mut routes = router.routes(return_to, &msg.to);
    routes.refuse_gateways();
    if routes.to.is_empty() {
        server.log_failure("Mail Service", &format!("There are no new recipients in this XNS message ({})", msg.sender()));
    }
    router.send_routed(Mail { originator: msg.originator.as_ref(), return_to, contents_type: msg.contents_type, optional: &msg.optional, parts: &msg.parts }, routes).map(|_| ())
}

#[cfg(test)]
mod tests;
