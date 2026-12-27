//! LogWatch (Courier program 32, versions 0 and 1): another machine
//! watches a server log here and is called back with its new text.
//! Services 11.2's `CourierServerLogWatch` (DistSvcConfig, LogConfig)
//! exports it under the name "RemoteServerLogWatch" (entry 26: program
//! 32, versions [0, 1], dispatcher entry 18), and the procedure names are
//! SDS 14's `p32.v1`.  COVERAGE.md's LogWatch paragraph has the decode
//! and Drongo's choices; what follows is what Drongo does.
//!
//! Procedures (the dispatcher takes 1-6, anything else NoSuchProcedure;
//! it does not look at the version):
//!
//! - 1 CharsCallBack [id: LONG, evenBytes: BOOLEAN, caughtUp: BOOLEAN,
//!   text: SEQUENCE OF UNSPECIFIED] → [stop: BOOLEAN].  What a server
//!   calls a watcher with; it is answered only by a machine that watches
//!   another's log.  Drongo watches nobody's, so it answers remote error 0
//!   with no arguments, as Services does while it is not watching.
//! - 2 CheckMyAddr [] → [BOOLEAN, BOOLEAN]: whether the calling host has a
//!   character watcher here (kind 1), and whether it has one of another
//!   kind (text).
//! - 3 StartWatcher [credentials, verifier, log: CARDINAL, kind: CARDINAL,
//!   pages: CARDINAL] → [status, id: LONG].  `pages` is how many 512-byte
//!   pages of the log to send before the new text ("Number Of Previous
//!   Pages", as Services' own Observe Gateway Log asks).  The caller's
//!   address is kept; one watcher per host, log and kind (asking again
//!   answers the one there).  A text watcher writes "Obsv. started" in its
//!   log.  The credentials are read and not checked, as Services does.
//! - 4 StopWatcher [kind: CARDINAL, id: LONG] → []: the calling host's
//!   watcher of that kind and id goes; a text watcher writes "Obsv.
//!   stopped".  Nothing is said when there is none.
//! - 5 CheckLogging [credentials, verifier, log: CARDINAL, BOOLEAN] →
//!   [status, logging: BOOLEAN, CARDINAL].
//! - 6 SetLogging [credentials, verifier, log: CARDINAL, on: BOOLEAN] →
//!   [status, CARDINAL, CARDINAL]: the log's lines are kept, or not (lines
//!   that tell of a failure always are: nobody proves who they are here).
//!
//! Status: 0 done, 5 no such log here.  Services 11.2 describes the
//! arguments of 5 and 6 as eight words (one after the BOOLEAN), so a word
//! after the BOOLEAN is taken and ignored.  Its CheckLogging and
//! SetLogging leave their last result words unset; Drongo sends 0.
//!
//! The logs are Services 11.2's, by number: 0 "MS" (the Mail Service's),
//! 1 "Clearinghouse", 2 "AS" (Authentication), 3 "MGW" (Mail Gateway);
//! 0xFFFF, for a character watcher only, is every log.  Drongo keeps one
//! server log (Show Server Log); a log here is its lines from the service
//! of that name, and the Mail Gateway's lines are the Mail Service's, so
//! there is no log 3.  The Mail Service's log is there while the Mail
//! Service is.
//!
//! The callbacks (`CourierServerLogWatch` entry 13, from `ServerLogImpl`
//! entry 6): each is a Courier call to the watcher's machine (program 32,
//! version 1, then version 0 if it has no version 1; one connection per
//! call), with at most 512 bytes of the log's text: Services sends to the
//! end of the log file's page.  The text is the log as Services writes
//! it: a line "hh:mm:ss  text" ended by CR, padded with a space to an even
//! length, and before a line of a new day a date line, the byte 0xFF and
//! "dd-Mmm-yy " ended by CR.  caughtUp is TRUE when the text reaches the
//! end of the log.  The watcher answering TRUE, or a call failing, stops
//! the watcher.  The text is sent when the log is written, or looked for
//! every 30 seconds.  Character watchers are called back with the
//! characters services write into a log to show activity (in Services
//! the Mail Service's modules, and the object store's compactor, which
//! writes "(" and ")" around a compaction); Drongo's services write none,
//! so a character watcher is kept but never called.

use super::courier::{Malformed, Outcome, Reader, Reject, Writer};
use super::idp::Addr;
use crate::time::Shift;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

pub const PROGRAM: u32 = 32;
pub const VERSIONS: (u16, u16) = (0, 1);
/// The name Services exports the program under.
pub const NAME: &str = "RemoteServerLogWatch";

pub const CHARS_CALL_BACK: u16 = 1;
pub const CHECK_MY_ADDR: u16 = 2;
pub const START_WATCHER: u16 = 3;
pub const STOP_WATCHER: u16 = 4;
pub const CHECK_LOGGING: u16 = 5;
pub const SET_LOGGING: u16 = 6;

/// The status that says it was done.
pub const DONE: u16 = 0;
/// The status for a log that is not here.
pub const NO_SUCH_LOG: u16 = 5;
/// The remote error CharsCallBack gets from a server that watches nothing.
pub const NOT_WATCHING: u16 = 0;

/// A watcher of the log's text.
pub const TEXT: u16 = 0;
/// A watcher of the characters written to show activity (any kind but
/// text is taken as this, as Services does).
pub const CHARACTERS: u16 = 1;
/// Every log, for a character watcher.
pub const EVERY_LOG: u16 = 0xFFFF;

/// The logs by number: Services' name, and the source of Drongo's server
/// log lines that make it (None: not kept here).
pub const LOGS: [(&str, Option<&str>); 4] = [("MS", Some("Mail Service")), ("Clearinghouse", Some("Clearinghouse Service")), ("AS", Some("Authentication")), ("MGW", None)];
/// The log that is the Mail Service's.
pub const MAIL_LOG: u16 = 0;

/// The most text in one callback: a page of Services' log file.
pub const PAGE: usize = 512;
/// The most pages sent from before the watcher started: Services' log
/// file is 120 pages.
pub const MAX_PAGES: usize = 120;
/// How long a text watcher waits for the log to be written before it
/// looks anyway (Services' log condition times out after 30 seconds).
pub const LOOK_EVERY: Duration = Duration::from_secs(30);
/// Lines of the server log read at a time.
const BATCH: usize = 200;

/// The line a text watcher writes in its log when it starts, and when it
/// stops.
pub const STARTED: &str = "Obsv. started";
pub const STOPPED: &str = "Obsv. stopped";

/// A line of the server log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub id: i64,
    /// Unix seconds.
    pub time: i64,
    pub source: String,
    pub message: String,
}

/// The server, as LogWatch reaches it.
pub trait Host: Send + Sync {
    /// Lines after `after`, oldest first, at most `limit`; None when the
    /// server is gone.
    fn lines_after(&self, after: i64, limit: usize) -> Option<Vec<Line>>;
    /// The newest line's id (0 when there are none).
    fn last_id(&self) -> i64;
    /// The newest `limit` lines from `source`, oldest first.
    fn newest(&self, source: &str, limit: usize) -> Vec<Line>;
    /// Write a line in the server log (kept only while its log's logging
    /// is on).
    fn log(&self, source: &str, message: &str);
    /// Seconds east of UTC, for the log's dates and times.
    fn utc_offset(&self) -> i64;
    /// Call the watcher at `to` with CharsCallBack's arguments: whether it
    /// answered to stop.
    fn call_back(&self, to: Addr, args: &[u8]) -> Result<bool, CallFailed>;
    /// Run a text watcher's sender (the server gives it a thread, as
    /// Services forks a process for each).
    fn start(&self, sender: Sender);
}

/// A callback that did not get CharsCallBack's result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallFailed;

/// A watcher: where it is, what it watches, and its number.
#[derive(Clone, Debug)]
struct Watcher {
    id: u32,
    at: Addr,
    log: u16,
    kind: u16,
    /// How far its clock is from the server's.
    clock: Shift,
}

#[derive(Default)]
struct Inner {
    list: Vec<Watcher>,
    last_id: u32,
    /// Logs whose logging is off.
    off: [bool; 4],
    /// How many times the log has been written (text watchers wait for it
    /// to change).
    writes: u64,
}

/// The server's watchers and its logs' logging.  They last while the
/// server runs, as Services keeps them in memory; logging is on when the
/// server starts.
#[derive(Default)]
pub struct Watchers {
    inner: Mutex<Inner>,
    written: Condvar,
}

/// What a call reaches: the watchers and the server.
#[derive(Clone)]
pub struct Served {
    pub watchers: Arc<Watchers>,
    pub host: Arc<dyn Host>,
}

impl Watchers {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Whether a line from `source` is kept: not when its log's logging
    /// is off.
    pub fn keeps(&self, source: &str) -> bool {
        let off = self.lock().off;
        log_of(source).is_none_or(|n| !off[usize::from(n)])
    }

    /// Keep a source's lines, or not.
    pub fn set_logging(&self, source: &str, on: bool) {
        if let Some(n) = log_of(source) {
            self.lock().off[usize::from(n)] = !on;
        }
    }

    /// The log was written: text watchers look at it.
    pub fn written(&self) {
        self.lock().writes += 1;
        self.written.notify_all();
    }

    /// Whether a watcher is still listed.
    fn listed(&self, id: u32) -> bool {
        self.lock().list.iter().any(|w| w.id == id)
    }

    /// Take a watcher off the list; what it was.
    fn remove(&self, pick: impl Fn(&Watcher) -> bool) -> Option<Watcher> {
        let mut inner = self.lock();
        let i = inner.list.iter().position(pick)?;
        Some(inner.list.remove(i))
    }

    /// Wait until the log is written after `seen` writes, or `wait`
    /// passes; the writes then.
    fn wait(&self, seen: u64, wait: Duration) -> u64 {
        let inner = self.lock();
        let (inner, _) = self.written.wait_timeout_while(inner, wait, |i| i.writes == seen).unwrap_or_else(|p| p.into_inner());
        inner.writes
    }

    /// The watchers, as (id, host, log, kind), for tests and the Executive.
    pub fn list(&self) -> Vec<(u32, [u8; 6], u16, u16)> {
        self.lock().list.iter().map(|w| (w.id, w.at.host, w.log, w.kind)).collect()
    }
}

/// The log a source's lines are in.
fn log_of(source: &str) -> Option<u16> {
    LOGS.iter().position(|(_, s)| *s == Some(source)).map(|n| n as u16)
}

/// The source whose lines make log `n`, when it is here.
fn source(n: u16, mail: bool) -> Option<&'static str> {
    let (_, s) = LOGS.get(usize::from(n))?;
    if n == MAIL_LOG && !mail {
        return None;
    }
    *s
}

/// Skip credentials and a verifier (they are read, not checked).
fn skip_authentication(r: &mut Reader) -> Result<(), Malformed> {
    r.word()?;
    r.words()?;
    r.words()?;
    Ok(())
}

/// Answer a call from `from`, whose clock is `clock` from the server's; `mail` says whether the Mail Service (and
/// so its log) is here.
pub fn call(s: &Served, from: Option<Addr>, clock: Shift, mail: bool, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if !(VERSIONS.0..=VERSIONS.1).contains(&version) {
        return Outcome::Reject(Reject::NoSuchVersion { low: VERSIONS.0, high: VERSIONS.1 });
    }
    let from = from.unwrap_or(Addr { net: [0; 4], host: [0; 6], socket: 0 });
    let r = match procedure {
        CHARS_CALL_BACK => return Outcome::Abort { error: NOT_WATCHING, args: Vec::new() },
        CHECK_MY_ADDR => Ok(check_my_addr(&s.watchers, from)),
        START_WATCHER => start_watcher(s, from, clock, mail, args),
        STOP_WATCHER => stop_watcher(s, from, args),
        CHECK_LOGGING => check_logging(&s.watchers, mail, args),
        SET_LOGGING => set_logging(&s.watchers, mail, args),
        _ => return Outcome::Reject(Reject::NoSuchProcedure),
    };
    r.map_or(Outcome::Reject(Reject::InvalidArguments), Outcome::Return)
}

/// [a character watcher from the caller's host, a watcher of another kind].
fn check_my_addr(w: &Watchers, from: Addr) -> Vec<u8> {
    let inner = w.lock();
    let mine = || inner.list.iter().filter(|x| x.at.host == from.host);
    let chars = mine().any(|x| x.kind == CHARACTERS);
    let other = mine().any(|x| x.kind != CHARACTERS);
    Writer::default().bool(chars).bool(other).done()
}

fn start_watcher(s: &Served, from: Addr, clock: Shift, mail: bool, args: &[u8]) -> Result<Vec<u8>, Malformed> {
    let mut r = Reader::new(args);
    skip_authentication(&mut r)?;
    let (log, kind, pages) = (r.word()?, r.word()?, r.word()?);
    let answer = |status: u16, id: u32| Writer::default().word(status).long(id).done();
    let here = if log == EVERY_LOG { kind == CHARACTERS } else { source(log, mail).is_some() };
    if !here {
        return Ok(answer(NO_SUCH_LOG, 0));
    }
    let watcher = {
        let mut inner = s.watchers.lock();
        if let Some(w) = inner.list.iter().find(|w| w.at.host == from.host && w.log == log && w.kind == kind) {
            return Ok(answer(DONE, w.id));
        }
        inner.last_id = inner.last_id.wrapping_add(1).max(1);
        let w = Watcher { id: inner.last_id, at: from, log, kind, clock };
        inner.list.insert(0, w.clone());
        w
    };
    if kind == TEXT {
        let src = source(log, mail).unwrap_or_default();
        let sender = Sender::new(s.clone(), watcher.clone(), src, usize::from(pages));
        s.host.log(src, STARTED);
        s.host.start(sender);
    }
    Ok(answer(DONE, watcher.id))
}

fn stop_watcher(s: &Served, from: Addr, args: &[u8]) -> Result<Vec<u8>, Malformed> {
    let mut r = Reader::new(args);
    let (kind, id) = (r.word()?, r.long()?);
    if let Some(w) = s.watchers.remove(|w| w.at.host == from.host && w.id == id && w.kind == kind) {
        stopped(s, &w);
    }
    Ok(Vec::new())
}

/// A text watcher that went says so in its log.
fn stopped(s: &Served, w: &Watcher) {
    if w.kind == TEXT {
        if let Some(src) = LOGS.get(usize::from(w.log)).and_then(|(_, s)| *s) {
            s.host.log(src, STOPPED);
        }
    }
}

/// The log a CheckLogging or SetLogging names, and its BOOLEAN.
fn logging_args(args: &[u8], needs_boolean: bool) -> Result<(u16, bool), Malformed> {
    let mut r = Reader::new(args);
    skip_authentication(&mut r)?;
    let log = r.word()?;
    let on = match r.bool() {
        Ok(b) => b,
        Err(e) if needs_boolean => return Err(e),
        Err(_) => false,
    };
    Ok((log, on))
}

fn check_logging(w: &Watchers, mail: bool, args: &[u8]) -> Result<Vec<u8>, Malformed> {
    let (log, _) = logging_args(args, false)?;
    let mut out = Writer::default();
    match source(log, mail) {
        Some(_) => out.word(DONE).bool(!w.lock().off[usize::from(log)]).word(0),
        None => out.word(NO_SUCH_LOG).bool(false).word(0),
    };
    Ok(out.done())
}

fn set_logging(w: &Watchers, mail: bool, args: &[u8]) -> Result<Vec<u8>, Malformed> {
    let (log, on) = logging_args(args, true)?;
    let status = match source(log, mail) {
        Some(_) => {
            w.lock().off[usize::from(log)] = !on;
            DONE
        }
        None => NO_SUCH_LOG,
    };
    Ok(Writer::default().word(status).word(0).word(0).done())
}

/// A log's text as Services writes its log file: the lines from
/// `source`, each "hh:mm:ss  text" ended by CR and padded with a space to
/// an even length, and before a line of another day than `date` (the
/// last day written) the date line, 0xFF and "dd-Mmm-yy " ended by CR.
/// Times are local, `offset` seconds east of UTC.
pub fn render(lines: &[Line], source: &str, date: &mut Option<String>, offset: i64) -> Vec<u8> {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut out = Vec::new();
    let end_line = |out: &mut Vec<u8>, start: usize| {
        if (out.len() - start).is_multiple_of(2) {
            out.push(b' ');
        }
        out.push(b'\r');
    };
    for l in lines.iter().filter(|l| l.source == source) {
        let t = crate::time::DateTime::from_unix(l.time + offset);
        let day = format!("{:02}-{}-{:02} ", t.day, MONTHS[t.month as usize - 1], t.year.rem_euclid(100));
        if date.as_deref() != Some(&day) {
            let start = out.len();
            out.push(0xFF);
            out.extend_from_slice(day.as_bytes());
            end_line(&mut out, start);
            *date = Some(day);
        }
        let start = out.len();
        out.extend_from_slice(format!("{:02}:{:02}:{:02}  ", t.hour, t.minute, t.second).as_bytes());
        out.extend(l.message.chars().map(|c| match c {
            '\n' | '\r' => b'\r',
            // Services' end-of-log mark; its log shows it as a space.
            '\u{AC}' => b' ',
            c => u8::try_from(c).unwrap_or(b'?'),
        }));
        end_line(&mut out, start);
    }
    out
}

/// CharsCallBack's arguments for a piece of text.
pub fn chars_args(id: u32, text: &[u8], caught_up: bool) -> Vec<u8> {
    let words: Vec<u16> = text.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect();
    Writer::default().long(id).bool(text.len().is_multiple_of(2)).bool(caught_up).words(&words).done()
}

/// The last `pages` pages of a log's text, from its first whole line,
/// after that line's date line.
fn back_log(text: &[u8], pages: usize) -> Vec<u8> {
    let keep = pages.min(MAX_PAGES) * PAGE;
    if text.len() <= keep {
        return text.to_vec();
    }
    let cut = text.len() - keep;
    let from = text[cut - 1..].iter().position(|&b| b == b'\r').map_or(text.len(), |i| cut + i);
    let line_start = |i: usize| i == 0 || text[i - 1] == b'\r';
    let mut out = Vec::new();
    if text.get(from) != Some(&0xFF) {
        if let Some(d) = (0..from).rev().find(|&i| text[i] == 0xFF && line_start(i)) {
            let end = text[d..].iter().position(|&b| b == b'\r').map_or(text.len(), |e| d + e + 1);
            out.extend_from_slice(&text[d..end]);
        }
    }
    out.extend_from_slice(&text[from..]);
    out
}

/// Sends a text watcher its log.
pub struct Sender {
    s: Served,
    w: Watcher,
    source: &'static str,
    /// The last line looked at.
    after: i64,
    /// The day of the last line rendered.
    date: Option<String>,
    /// Text not sent yet.
    pending: Vec<u8>,
}

/// How a round of sending ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Round {
    /// Everything there was is sent.
    Sent,
    /// The watcher is gone: stopped, it said to stop, or a call failed.
    Gone,
}

impl Sender {
    /// A sender for `w` starting at the log's end, with `pages` pages of
    /// text from before it.
    fn new(s: Served, w: Watcher, source: &'static str, pages: usize) -> Sender {
        let offset = w.clock.unix_out(s.host.utc_offset());
        let after = s.host.last_id();
        // A rendered line is 12 bytes or more.
        let before = s.host.newest(source, pages.min(MAX_PAGES) * PAGE / 12 + 1);
        let mut date = None;
        let text = render(&before, source, &mut date, offset);
        let pending = if pages > 0 { back_log(&text, pages) } else { Vec::new() };
        Sender { s, w, source, after, date, pending }
    }

    /// Send what is new; Gone when the watcher is.
    pub(crate) fn round(&mut self) -> Round {
        loop {
            if !self.s.watchers.listed(self.w.id) {
                return Round::Gone;
            }
            let Some(lines) = self.s.host.lines_after(self.after, BATCH) else { return self.gone() };
            let more = lines.len() == BATCH;
            if let Some(l) = lines.last() {
                self.after = l.id;
            }
            let text = render(&lines, self.source, &mut self.date, self.w.clock.unix_out(self.s.host.utc_offset()));
            self.pending.extend_from_slice(&text);
            while !self.pending.is_empty() {
                let n = self.pending.len().min(PAGE);
                let caught_up = n == self.pending.len() && !more;
                match self.s.host.call_back(self.w.at, &chars_args(self.w.id, &self.pending[..n], caught_up)) {
                    Ok(false) => drop(self.pending.drain(..n)),
                    Ok(true) | Err(CallFailed) => return self.gone(),
                }
            }
            if !more {
                return Round::Sent;
            }
        }
    }

    /// The watcher goes, and says so.
    fn gone(&self) -> Round {
        if self.s.watchers.remove(|w| w.id == self.w.id).is_some() {
            stopped(&self.s, &self.w);
        }
        Round::Gone
    }

    /// Send the log as it is written, until the watcher goes.
    pub fn run(mut self) {
        let mut seen = self.s.watchers.lock().writes;
        while self.round() == Round::Sent {
            seen = self.s.watchers.wait(seen, LOOK_EVERY);
        }
    }
}

/// Call a watcher back over the network: program 32 at `to`'s Courier
/// socket (the address a call came from names the caller's own
/// connection).  Services' callback (entry 1) creates a Courier handle
/// for each call and deletes it after.
pub fn call_watcher(ep: &Arc<super::client::Endpoint>, to: Addr, args: &[u8]) -> Result<bool, CallFailed> {
    let to = Addr { socket: super::COURIER_SOCKET, ..to };
    by_version(|version| {
        let mut c = super::client::Courier::open(ep, to)?;
        let reply = c.call(PROGRAM, version, CHARS_CALL_BACK, args, None);
        c.close();
        reply
    })
}

/// CharsCallBack's result from `call`, made with version 1 and, when the
/// watcher has no version 1, version 0 (Services tries the version below
/// on a version mismatch).
fn by_version(mut call: impl FnMut(u16) -> super::client::Result<super::client::Reply>) -> Result<bool, CallFailed> {
    for version in [VERSIONS.1, VERSIONS.0] {
        match call(version).map_err(|_| CallFailed)? {
            super::client::Reply::Return { results, .. } => return Reader::new(&results).bool().map_err(|_| CallFailed),
            super::client::Reply::Reject { reason: NO_SUCH_VERSION, .. } => continue,
            _ => return Err(CallFailed),
        }
    }
    Err(CallFailed)
}

/// Courier's reject reason for a version the program does not have.
const NO_SUCH_VERSION: u16 = 1;

#[cfg(test)]
mod tests;
