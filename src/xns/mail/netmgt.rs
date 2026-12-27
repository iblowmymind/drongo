//! Mail Service network management (Courier program 135, versions 1 and 2): what
//! a network manager's tool asks of a Mail Service, as SDS 14 GVDS's
//! `MSNetMgtServerImpl` serves it (arguments and results by
//! `MSNetMgtCourierImpl`).  Mailboxes, the operations' limits and counts,
//! the delays and message lengths, and the processes that can be woken.
//!
//! Callers need strong credentials.  SDS then lets anyone in; Drongo asks
//! that the caller administer the server's domain (or the user's, for
//! CreateMailbox and DeleteMailbox), since the calls list everyone's
//! mailboxes, delete them and can close the service.
//!
//! Version 1 is that of Services 5.0 (its `MSNetMgtCourierImpl`), which
//! Services 11.0 and SDS still ask a server for that has no version 2: the
//! first ten procedures, GetMailboxes with no sizes and GetStatistics with
//! no release.  Services 5.0 looks at nobody's credentials, and its own
//! client sends none; Drongo wants the same of a caller in either version.

use super::super::courier::{Malformed, Outcome, Reader, Reject, Writer};
use super::Service;
use crate::chs::{property, Name};
use crate::mail::policy::Op;
use crate::mail::registration::{self, Trouble};
use crate::mail::routing::Queue;
use crate::mail::stats::{Level, DELAYS, FATES, LENGTHS};
use crate::xns::authentication::{self, Credentials, Problem};
use std::sync::atomic::Ordering;

pub const PROGRAM: u32 = 135;
/// The versions exported.
pub const VERSIONS: (u16, u16) = (1, 2);

/// The program's errors, none with arguments.
mod error {
    /// The Mail Service's policy refuses network management now.
    pub const REFUSED: u16 = 0;
    pub const OTHER: u16 = 8;
    pub const STRONG_CREDENTIALS_NEEDED: u16 = 9;
    pub const CREDENTIALS_REFUSED: u16 = 10;
    pub const VERIFIER_REFUSED: u16 = 11;
}

/// CreateMailbox's answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Created {
    Done = 0,
    /// The user's mailbox is on another server and was not to be moved.
    Elsewhere = 1,
    ClearinghouseTrouble = 2,
    NoRights = 3,
    NoSuchUser = 4,
    Other = 0xffff,
}

/// DeleteMailbox's answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Deleted {
    Done = 0,
    ClearinghouseTrouble = 1,
    NoRights = 2,
    NotEmpty = 3,
    NoSuchMailbox = 4,
    Other = 0xffff,
}

/// The most mailboxes one GetMailboxes answers.
const MAILBOXES_A_CALL: usize = 100;
/// A mailbox's size when it was not asked for, or a session has the mailbox.
const SIZE_UNKNOWN: u32 = u32::MAX;
/// The highest limit SetPolicy takes.
const HIGHEST_LIMIT: u16 = 127;
/// GetDelays' key for each of Show Delays' rows (their captions' message
/// numbers), and GetMessageLengths' first.
const DELAY_KEYS: [u16; DELAYS.len()] = [450, 454, 451, 453, 456, 457, 452, 455, 458];
const FIRST_LENGTH_KEY: u16 = 550;
/// The release string GetStatistics ends with, SDS 14's.
const RELEASE: &str = "12.2";
/// ForceActivation's keys: reading the pending queue, reading mail, the
/// anti-entropy pass, a backup, and asking other Mail Services if they
/// are up.
const WAKE_PENDING: u16 = 419;
const WAKE_READ_MAIL: u16 = 423;
const WAKE_ANTI_ENTROPY: u16 = 424;
const WAKE_BACKUP: u16 = 425;
const WAKE_SERVERS: u16 = 505;
/// Whom Clearinghouse servers mail their updates to, one name each.
const CLEARINGHOUSE_SERVERS: &str = "*:CHServers:CHServers";

/// An operation's key in GetPolicyControls and SetPolicy (its caption's
/// message number).
fn key(op: Op) -> u16 {
    let n = op as u16;
    match op {
        Op::Work | Op::BulkData | Op::ClientInput | Op::ServerInput | Op::Delivery | Op::Retrieval | Op::Listing => 400 + n,
        Op::BackDoorPost => 426,
        Op::BackDoorRead => 427,
        Op::ProtocolOps
        | Op::Logon
        | Op::Misc
        | Op::InbasketPoll
        | Op::SlotPoll
        | Op::NetworkManagement
        | Op::LogWatch
        | Op::RemoteMailbox
        | Op::Statistics
        | Op::MainLine
        | Op::ReadExpress
        | Op::ReadInput
        | Op::ReadPending
        | Op::ReadForward => 398 + n,
        Op::ReadPostXns => 428,
        Op::ReadPostX400 => 429,
        Op::ReadPreGateway => 430,
        Op::Background => 422,
        Op::ReadMail => 423,
        Op::AntiEntropy => 424,
        Op::Backup => 425,
    }
}

/// Entries GetPolicyControls answers: SDS's table has two spare ones after
/// the operations, with the backup's key.
const POLICY_ENTRIES: usize = 32;

/// How a statistic is written: a value with its smallest and largest, or
/// a count, which has neither.
enum Figure {
    Count(u64),
    Gauge(Level),
    Plain(u64),
}

fn long(n: u64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn fail(error: u16) -> Outcome {
    Outcome::Abort { error, args: Vec::new() }
}

impl Service {
    pub fn call_netmgt(&self, version: u16, procedure: u16, args: &[u8]) -> Outcome {
        let (low, high) = VERSIONS;
        let last = match version {
            1 => 9,
            2 => 12,
            _ => return Outcome::Reject(Reject::NoSuchVersion { low, high }),
        };
        if procedure > last {
            return Outcome::Reject(Reject::NoSuchProcedure);
        }
        self.manage(version, procedure, &mut Reader::new(args)).unwrap_or(Outcome::Reject(Reject::InvalidArguments))
    }

    /// Who calls, by strong credentials.
    fn manager(&self, r: &mut Reader) -> Result<Result<Name, u16>, Malformed> {
        let (kind, value) = (r.word()?, r.words()?);
        let verifier = r.words()?;
        let c = Credentials::from_parts(kind, &value, &verifier)?;
        if !matches!(c, Credentials::Strong { .. }) {
            return Ok(Err(error::STRONG_CREDENTIALS_NEEDED));
        }
        Ok(match authentication::check(&self.dir, &c) {
            Ok(a) => a.name.ok_or(error::CREDENTIALS_REFUSED),
            Err(Problem::CredentialsInvalid | Problem::CredentialsExpired | Problem::InappropriateCredentials) => Err(error::CREDENTIALS_REFUSED),
            Err(Problem::VerifierInvalid | Problem::VerifierExpired | Problem::VerifierReused) => Err(error::VERIFIER_REFUSED),
        })
    }

    fn manage(&self, version: u16, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
        let who = match self.manager(r)? {
            Ok(n) => n,
            Err(e) => return Ok(fail(e)),
        };
        // GetPolicyControls and SetPolicy are never refused: they are how a
        // closed service is opened again.
        let op = match procedure {
            2 | 11 => None,
            6 | 7 => Some(Op::RemoteMailbox),
            _ => Some(Op::Statistics),
        };
        let Ok(_running) = op.map(|op| self.store.policy.begin(op)).transpose() else { return Ok(fail(error::REFUSED)) };
        // Creating and deleting answer noRights themselves.
        if !matches!(procedure, 6 | 7) && !self.administers(&who, &self.dir.server) {
            return Ok(fail(error::CREDENTIALS_REFUSED));
        }
        let mut w = Writer::default();
        match procedure {
            // GetMailboxes [pattern, after, sizes] -> [mailboxes, more].
            0 => {
                let (pattern, after) = (Name::read(r)?, Name::read(r)?);
                let sizes = if version == 1 { None } else { Some(r.bool()?) };
                if self.mailboxes(&mut w, &pattern, &after, sizes).is_err() {
                    return Ok(fail(error::OTHER));
                }
            }
            // GetDelays -> [key, delivered, read, deleted], in percent.
            1 => {
                w.word(DELAYS.len() as u16);
                for (key, row) in DELAY_KEYS.into_iter().zip(self.store.stats.snapshot().delay_percents()) {
                    w.word(key);
                    for n in row {
                        w.long(long(n));
                    }
                }
            }
            2 => self.policy_controls(&mut w),
            // GetServers -> [name, up 0 or down 1].
            3 => {
                let servers = self.store.contacted();
                w.word(servers.len() as u16);
                for (name, how) in servers {
                    Name::parse(&name, &self.dir.server).write(&mut w);
                    w.word(how as u16);
                }
            }
            4 => {
                self.statistics(&mut w);
                if version != 1 {
                    w.string(RELEASE);
                }
            }
            // GetMessageLengths -> [key, percent].
            5 => {
                w.word(LENGTHS.len() as u16);
                for (key, n) in (FIRST_LENGTH_KEY..).zip(self.store.stats.snapshot().length_percents()) {
                    w.word(key).long(long(n));
                }
            }
            // CreateMailbox [user, move it if elsewhere]; DeleteMailbox
            // [user, only if empty].
            6 => {
                let (user, move_it) = (Name::read(r)?, r.bool()?);
                w.word(self.create_mailbox(&who, &user, move_it) as u16);
            }
            7 => {
                let (user, only_if_empty) = (Name::read(r)?, r.bool()?);
                w.word(self.delete_mailbox(&who, &user, only_if_empty) as u16);
            }
            // ForceActivation [process] -> whether there is such a process.
            8 => {
                let woken = match r.word()? {
                    WAKE_PENDING => self.store.pending_now().is_ok(),
                    WAKE_SERVERS => {
                        self.store.forward.ask_next.store(crate::store::now_unix(), Ordering::Relaxed);
                        true
                    }
                    WAKE_BACKUP => {
                        self.store.asked.backup.store(true, Ordering::Release);
                        true
                    }
                    // Drongo does this work as it comes: nothing waits.
                    WAKE_READ_MAIL | WAKE_ANTI_ENTROPY => true,
                    _ => false,
                };
                w.bool(woken);
            }
            9 => self.store.log.set_logging(r.bool()?),
            10 => {
                w.bool(self.store.log.logging());
            }
            // SetPolicy [key, allowed, limit, and GetPolicyControls' four
            // counts, not used].  SDS finds the operation by moving 407-425
            // up two, which misses some of the keys GetPolicyControls
            // gives; Drongo takes exactly those keys.
            11 => {
                let (wanted, allowed, limit) = (r.word()?, r.bool()?, r.word()?);
                for _ in 0..6 {
                    r.word()?;
                }
                let Some(op) = Op::ALL.into_iter().find(|&op| key(op) == wanted).filter(|_| limit <= HIGHEST_LIMIT) else { return Err(Malformed) };
                self.store.policy.set(op, allowed, limit);
            }
            // NetMgtFlushCHUpdates [queue]: the updates that Clearinghouse
            // servers mailed each other are taken off the forward queue (0),
            // the input queue (1, which is always empty here), the pending
            // queue (2), or all (3).  Services 11.2 empties the queue, SDS
            // takes only those.
            _ => {
                let queues: &[Queue] = match r.word()? {
                    0 => &[Queue::Forward],
                    1 => &[],
                    2 => &[Queue::Pending],
                    3 => &[Queue::Forward, Queue::Pending],
                    _ => return Err(Malformed),
                };
                let updates = Name::parse(CLEARINGHOUSE_SERVERS, &Name::default());
                if queues.iter().try_for_each(|&q| self.store.discard_queued(q, &updates)).is_err() {
                    return Ok(fail(error::OTHER));
                }
            }
        }
        Ok(Outcome::Return(w.done()))
    }

    fn administers(&self, who: &Name, of: &Name) -> bool {
        self.dir.db.administers(who, &of.organization, &of.domain)
    }

    /// The mailboxes `pattern` covers whose names come after `after`: each
    /// name, how many messages it holds, and where `sizes` has a place
    /// for it, its size in pages.
    fn mailboxes(&self, w: &mut Writer, pattern: &Name, after: &Name, sizes: Option<bool>) -> crate::mail::Result<()> {
        let pattern = self.dir.db.complete(pattern);
        let after = if after.object.is_empty() { String::new() } else { self.dir.db.complete(after).to_string().to_lowercase() };
        let mut found: Vec<(Name, String)> = Vec::new();
        for full in self.store.mailboxes()? {
            let name = Name::parse(&full, &self.dir.server);
            if full.to_lowercase() > after && crate::chs::covers(&pattern, &name) {
                found.push((name, full));
            }
        }
        found.sort_by_cached_key(|(_, full)| full.to_lowercase());
        let more = found.len() > MAILBOXES_A_CALL;
        found.truncate(MAILBOXES_A_CALL);
        w.word(found.len() as u16);
        for (name, full) in found {
            let messages = self.store.deliveries(&full)?;
            name.write(w);
            w.word(messages.len() as u16);
            let Some(sizes) = sizes else { continue };
            let size = if sizes && self.store.sessions.holder(&full).is_none() {
                long(messages.iter().flat_map(|d| &d.message.parts).map(|p| u64::from(p.1)).sum::<u64>() / 512)
            } else {
                SIZE_UNKNOWN
            };
            w.long(size);
        }
        w.bool(more);
        Ok(())
    }

    /// GetPolicyControls: each operation's key, whether it is allowed, its
    /// limit, how many run now and have at most, how many were refused, and
    /// how many there were.
    fn policy_controls(&self, w: &mut Writer) {
        w.word(POLICY_ENTRIES as u16);
        for op in Op::ALL {
            let c = self.store.policy.read(op);
            w.word(key(op)).bool(c.allowed).word(c.limit).word(c.current).word(c.max).long(c.refused).long(c.total);
        }
        for _ in Op::ALL.len()..POLICY_ENTRIES {
            w.word(key(Op::Backup)).bool(false).word(0).word(0).word(0).long(0).long(0);
        }
    }

    /// GetStatistics: [key, whether a percent, whether a count, smallest,
    /// largest, now].  The figures of SDS's own memory
    /// and caches (heap, lookups) have nothing behind them here and are
    /// left out.
    fn statistics(&self, w: &mut Writer) {
        let c = self.store.stats.snapshot();
        let mailboxes = self.store.mailboxes().map_or(0, |m| m.len()) as u64;
        let mut all = vec![
            (105, Figure::Count(c.local_deliveries)),
            (106, Figure::Plain(mailboxes)),
            (107, Figure::Count(c.received)),
            (203, Figure::Count(c.remote)),
            (204, Figure::Count(c.bad)),
            // The queues with what is being read of them, then without:
            // the same here (`MSQueueImpl.RestartQueues`).
            (110, Figure::Gauge(c.forward)),
            (111, Figure::Gauge(c.input)),
            (112, Figure::Gauge(c.pending)),
            (101, Figure::Gauge(c.forward)),
            (103, Figure::Gauge(c.input)),
            (104, Figure::Gauge(c.pending)),
        ];
        for (f, counts) in c.delays.iter().enumerate().take(FATES.len()) {
            let first = 60_000 + 100 * f as u16;
            all.push((first, Figure::Count(counts.iter().sum())));
            all.extend((first + 1..).zip(counts.iter().map(|&n| Figure::Count(n))));
        }
        all.push((61_000, Figure::Count(c.lengths.iter().sum())));
        all.extend((61_001..).zip(c.lengths.iter().map(|&n| Figure::Plain(n))));
        all.push((500, Figure::Count(512)));
        all.push((503, Figure::Count((self.dir.shift.unix_out(self.store.opened + self.dir.clock_offset) + crate::xns::filing::tree::XEROX_EPOCH).max(0) as u64)));
        w.word(all.len() as u16);
        for (key, figure) in all {
            let (count, min, max, now) = match figure {
                Figure::Count(n) => (true, 0, 0, n),
                Figure::Gauge(q) => (false, q.min, q.max, q.current),
                Figure::Plain(n) => (false, n, n, n),
            };
            w.word(key).bool(false).bool(count).long(long(min)).long(long(max)).long(long(now));
        }
    }

    fn create_mailbox(&self, who: &Name, user: &Name, move_it: bool) -> Created {
        let db = &self.dir.db;
        let Ok(user) = db.lookup(&db.complete(user)) else { return Created::NoSuchUser };
        if !self.administers(who, &user) {
            return Created::NoRights;
        }
        if self.store.has_mailbox(&user.to_string()) {
            return Created::Done;
        }
        if db.retrieve_item(&user, property::USER).is_err() {
            return Created::NoSuchUser;
        }
        if !move_it && self.router().first_server(&user).is_some_and(|s| !self.is_this_server(&s)) {
            return Created::Elsewhere;
        }
        match registration::give(&self.store, db, &self.dir.server, &user) {
            Ok(()) => Created::Done,
            Err(Trouble::Clearinghouse(_)) => Created::ClearinghouseTrouble,
            Err(Trouble::Store(_)) => Created::Other,
        }
    }

    fn delete_mailbox(&self, who: &Name, user: &Name, only_if_empty: bool) -> Deleted {
        let db = &self.dir.db;
        // A mailbox may outlive its user's Clearinghouse entry.
        let full = db.complete(user);
        let user = db.lookup(&full).unwrap_or(full);
        if !self.administers(who, &user) {
            return Deleted::NoRights;
        }
        let name = user.to_string();
        if !self.store.has_mailbox(&name) {
            return Deleted::NoSuchMailbox;
        }
        if only_if_empty && self.state(&name).1 > 0 {
            return Deleted::NotEmpty;
        }
        match registration::take(&self.store, db, &self.dir.server, &user) {
            Ok(_) => Deleted::Done,
            Err(Trouble::Clearinghouse(_)) => Deleted::ClearinghouseTrouble,
            Err(Trouble::Store(_)) => Deleted::Other,
        }
    }
}

#[cfg(test)]
mod tests;
