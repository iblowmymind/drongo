//! The Mail Service: MailTransport version 5 (program 17: posting, and
//! the older one-message-at-a-time retrieval) and Inbasket version 2
//! (program 18: a mailbox read by index), over the store in `crate::mail`;
//! versions 4 and 1 for older clients are in `old`.
//! Recipients are resolved in the Clearinghouse: a user with a mailbox
//! here gets the message, a group (when the poster allows lists) is
//! expanded to its members.

use super::authentication::{self, Credentials};
use super::courier::{Aborted, Bulk, Finish, Malformed, Outcome, Reader, Reject, Writer};
use super::Directory;
use crate::chs::{property, Name};
use crate::mail::stats::Op;
use crate::mail::{Delivery, Store};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

pub const TRANSPORT: u32 = 17;
pub const INBASKET: u32 = 18;

/// How willing the service says it is to take a message of each size
/// class (ServerPoll; MSPolicy gives 10 less the load).
const WILLINGNESS: u16 = 10;

/// The most sessions kept, and members a list expands to.
const MAX_SESSIONS: usize = 256;
/// How long an idle Inbasket session keeps its mailbox: the continuance
/// Drongo gives Inbasket clients (SDS takes its figure from its session
/// timer, which was not read).
const INBASKET_IDLE: std::time::Duration = std::time::Duration::from_secs(3000);
const MAX_EXPANSION: usize = 5000;

/// MailTransport's remote errors.
mod transport {
    pub const ACCESS: u16 = 0;
    pub const AUTHENTICATION: u16 = 1;
    pub const INVALID_RECIPIENTS: u16 = 3;
    pub const SERVICE: u16 = 4;
    pub const TRANSFER: u16 = 5;
    pub const OTHER: u16 = 6;
    pub const SESSION: u16 = 7;
}

/// Inbasket's remote errors.
mod inbasket {
    pub const ACCESS: u16 = 0;
    pub const AUTHENTICATION: u16 = 1;
    pub const SESSION: u16 = 5;
    pub const SERVICE: u16 = 6;
    pub const TRANSFER: u16 = 7;
    pub const INDEX: u16 = 9;
    pub const IN_USE: u16 = 10;
}

/// Why a recipient can't be given the message (InvalidReason).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Invalid {
    NoSuchRecipient = 0,
    NoMailbox = 1,
    IllegalName = 2,
    NoDLsAllowed = 3,
}

struct Posting {
    originator: Name,
    mailboxes: Vec<String>,
    contents_type: u32,
    optional: Vec<u8>,
    parts: Vec<(u32, Vec<u8>)>,
}

enum Session {
    Post(Posting),
    /// MailTransport retrieval: the mailbox, and the messages handed out;
    /// who began it and when it was last used (it holds the mailbox as an
    /// Inbasket session does).
    Retrieve { mailbox: String, taken: Vec<u32>, user: Name, used: std::time::Instant },
    /// An Inbasket session: the mailbox, and the messages deleted in it
    /// and not yet made permanent (Delete and ChangeBodyPartsStatus take
    /// effect at MakePermanent or Logoff; a session that is dropped keeps none of them);
    /// who logged on, and when the session was last used.  It holds the
    /// mailbox (InbasketInUse) until Logoff or until it has been idle
    /// for `INBASKET_IDLE`.
    Inbasket { mailbox: String, deleted: BTreeSet<u32>, user: Name, used: std::time::Instant },
}

pub struct Service {
    pub store: Arc<Store>,
    pub dir: Arc<Directory>,
    sessions: Mutex<(u32, HashMap<u32, Session>)>,
}

fn abort(error: u16, args: &[u16]) -> Outcome {
    let mut w = Writer::default();
    for a in args {
        w.word(*a);
    }
    Outcome::Abort { error, args: w.done() }
}

/// An RName: an XNS name, or a gateway (X.400) record, read past.
fn read_rname(r: &mut Reader) -> Result<Option<Name>, Malformed> {
    match r.word()? {
        0 => Ok(Some(Name::read(r)?)),
        1 => {
            for _ in 0..4 {
                r.string()?;
            }
            let units = r.word()?;
            for _ in 0..units.min(20) {
                r.string()?;
            }
            match r.word()? {
                0 => {
                    r.string()?;
                }
                1 => {
                    for _ in 0..4 {
                        r.string()?;
                    }
                }
                _ => return Err(Malformed),
            }
            let n = r.word()?;
            for _ in 0..n.min(10) {
                r.string()?;
                r.string()?;
            }
            Ok(None)
        }
        _ => Err(Malformed),
    }
}

fn write_rname(w: &mut Writer, n: &Name) {
    w.word(0);
    n.write(w);
}

fn message_id(id: i64) -> [u16; 5] {
    [0x4D53, 0, 0, (id >> 16) as u16, id as u16]
}

/// An envelope item: its type and its value as a sequence of words.
fn item(w: &mut Writer, kind: u32, value: &[u8]) {
    w.long(kind).word(value.len().div_ceil(2) as u16).bytes(value);
    if value.len() % 2 == 1 {
        w.bytes(&[0]);
    }
}

/// The envelope the service `server` gives a message.
fn envelope(server: &Name, m: &crate::mail::Message) -> Vec<u8> {
    let mut items: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut w = Writer::default();
    write_rname(&mut w, server);
    w.long((m.posted + super::filing::tree::XEROX_EPOCH) as u32);
    items.push((0, w.done()));
    let mut w = Writer::default();
    for x in message_id(m.id) {
        w.word(x);
    }
    items.push((1, w.done()));
    items.push((2, Writer::default().long(m.contents_type).done()));
    let mut w = Writer::default();
    w.word(m.parts.len() as u16);
    for (t, n) in &m.parts {
        w.long(*t).long(*n);
    }
    items.push((3, w.done()));
    items.push((4, Writer::default().long(m.parts.iter().map(|p| p.1).sum()).done()));
    let mut w = Writer::default();
    write_rname(&mut w, &Name::parse(&m.originator, server));
    items.push((5, w.done()));
    // The poster's optional items, as they were given.
    let mut r = Reader::new(&m.optional);
    let n = r.word().unwrap_or(0);
    for _ in 0..n.min(100) {
        let (Ok(t), Ok(v)) = (r.long(), r.words()) else { break };
        items.push((t, v.iter().flat_map(|x| x.to_be_bytes()).collect()));
    }
    let mut w = Writer::default();
    w.word(items.len() as u16);
    for (t, v) in &items {
        item(&mut w, *t, v);
    }
    w.done()
}

impl Service {
    pub fn new(store: Arc<Store>, dir: Arc<Directory>) -> Service {
        Service { store, dir, sessions: Mutex::new((1, HashMap::new())) }
    }

    fn open(&self, s: Session) -> u32 {
        let mut g = self.sessions.lock().unwrap_or_else(|p| p.into_inner());
        if g.1.len() >= MAX_SESSIONS {
            if let Some(&old) = g.1.keys().min() {
                g.1.remove(&old);
                self.store.stats.closed(old);
            }
        }
        let (kind, mailbox) = match &s {
            Session::Post(p) => ("Post", p.originator.to_string()),
            Session::Retrieve { mailbox, .. } => ("Retrieve", mailbox.clone()),
            Session::Inbasket { mailbox, .. } => ("Inbasket", mailbox.clone()),
        };
        g.0 = g.0.wrapping_add(1).max(1);
        let t = g.0;
        g.1.insert(t, s);
        self.store.stats.opened(t, kind, &mailbox);
        t
    }

    /// End a session (EndPost, Logoff): an Inbasket session's deletions
    /// become permanent.
    fn close(&self, t: u32) -> Option<Session> {
        self.store.stats.closed(t);
        let s = self.sessions.lock().unwrap_or_else(|p| p.into_inner()).1.remove(&t);
        if let Some(Session::Inbasket { mailbox, deleted, .. }) = &s {
            for &i in deleted {
                let _ = self.store.delete(mailbox, i, i);
            }
        }
        s
    }

    /// MakePermanent: carry out the session's deletions now.  False if
    /// there is no such Inbasket session.
    fn make_permanent(&self, t: u32) -> crate::mail::Result<bool> {
        let (mailbox, gone) = match self.sessions.lock().unwrap_or_else(|p| p.into_inner()).1.get_mut(&t) {
            Some(Session::Inbasket { mailbox, deleted, used, .. }) => {
                *used = std::time::Instant::now();
                (mailbox.clone(), std::mem::take(deleted))
            }
            _ => return Ok(false),
        };
        for i in gone {
            self.store.delete(&mailbox, i, i)?;
        }
        Ok(true)
    }

    /// Whether procedure 9's arguments are a MakePermanent's: a Session and
    /// nothing more.  SDS 14 and GlobalView use 9 for GetSize, whose name,
    /// credentials and verifier are tried first.
    fn is_make_permanent(args: &[u8]) -> bool {
        let r = &mut Reader::new(args);
        let get_size = Name::read(r).is_ok() && r.word().is_ok() && r.words().is_ok() && r.words().is_ok() && r.rest().is_empty();
        let r = &mut Reader::new(args);
        !get_size && Self::read_session(r).is_ok() && r.rest().is_empty()
    }

    /// Mark messages deleted in an Inbasket session, until MakePermanent or
    /// Logoff.
    fn mark_deleted(&self, t: u32, indices: impl IntoIterator<Item = u32>) {
        if let Some(Session::Inbasket { deleted, used, .. }) = self.sessions.lock().unwrap_or_else(|p| p.into_inner()).1.get_mut(&t) {
            deleted.extend(indices);
            *used = std::time::Instant::now();
        }
    }

    /// Who holds a mailbox in an Inbasket or MailTransport retrieval
    /// session that is not idle past `INBASKET_IDLE` (SDS 14's Logons
    /// check the mailbox out: InbasketServerImpl raises InbasketInUse
    /// with its holder, MailTransportServerImpl deliverySlotInUse).  Idle
    /// sessions are dropped, an Inbasket session's deletions with it.
    fn holder(&self, mailbox: &str) -> Option<Name> {
        let mut g = self.sessions.lock().unwrap_or_else(|p| p.into_inner());
        let idle: Vec<u32> = g
            .1
            .iter()
            .filter_map(|(&t, s)| matches!(s, Session::Inbasket { mailbox: m, used, .. } | Session::Retrieve { mailbox: m, used, .. } if m == mailbox && used.elapsed() >= INBASKET_IDLE).then_some(t))
            .collect();
        for t in idle {
            g.1.remove(&t);
            self.store.stats.closed(t);
        }
        g.1.values().find_map(|s| match s {
            Session::Inbasket { mailbox: m, user, .. } | Session::Retrieve { mailbox: m, user, .. } if m == mailbox => Some(user.clone()),
            _ => None,
        })
    }

    /// The messages an Inbasket session sees: its mailbox's, less those
    /// deleted in it.
    fn session_messages(&self, t: u32) -> Option<(String, Vec<Delivery>)> {
        let (mailbox, deleted) = match self.sessions.lock().unwrap_or_else(|p| p.into_inner()).1.get_mut(&t) {
            Some(Session::Inbasket { mailbox, deleted, used, .. }) => {
                *used = std::time::Instant::now();
                (mailbox.clone(), deleted.clone())
            }
            _ => return None,
        };
        let all = self.store.deliveries(&mailbox).unwrap_or_default();
        Some((mailbox, all.into_iter().filter(|d| !deleted.contains(&d.index)).collect()))
    }

    fn write_session(w: &mut Writer, token: u32) {
        w.long(token).word(0);
    }

    /// A Session record: two-word token and a verifier (not compared:
    /// a strong verifier differs on every call).
    fn read_session(r: &mut Reader) -> Result<u32, Malformed> {
        let t = r.long()?;
        r.words()?;
        Ok(t)
    }

    fn credentials(&self, r: &mut Reader) -> Result<Result<Name, authentication::Problem>, Malformed> {
        let (kind, value) = (r.word()?, r.words()?);
        let verifier = r.words()?;
        let c = Credentials::from_parts(kind, &value, &verifier)?;
        Ok(authentication::check(&self.dir, &c).map(|a| a.name.unwrap_or_default()))
    }

    /// The mailbox a delivery slot names, if there is one here
    /// (AccessProblem noSuchDeliverySlot 3 otherwise).
    fn slot(&self, slot: &Name) -> Result<(Name, String), u16> {
        let Some(n) = self.dir.db.lookup(&self.dir.db.complete(slot)).ok() else { return Err(3) };
        let full = n.to_string();
        if !self.store.has_mailbox(&full) {
            return Err(3);
        }
        Ok((n, full))
    }

    /// The mailbox a delivery slot or inbasket names, if the caller may
    /// open it (`Mailbox.ActOnACL`): its owner, an alias of the owner, or
    /// a member (closure) of the mailbox's name as a group.
    fn mailbox(&self, slot: &Name, who: &Name) -> Result<String, u16> {
        let (n, full) = self.slot(slot)?;
        let db = &self.dir.db;
        let real = db.distinguished(&db.complete(who));
        let member = || matches!(db.is_member(&n, property::MEMBERS, property::MEMBERS, who), Ok((true, _)));
        if n.same(who) || real.is_some_and(|r| n.same(&r)) || member() {
            Ok(full)
        } else {
            Err(0)
        }
    }

    /// The mailboxes a recipient's mail goes to, or why it can't.
    fn resolve(&self, n: &Name, lists: bool, out: &mut Vec<String>, depth: usize) -> Result<(), Invalid> {
        let db = &self.dir.db;
        // A recipient in a foreign domain waits on the gateway queue.
        let full = db.complete(n);
        if self.store.foreign_domain(&format!("{}:{}", full.domain, full.organization)).is_some() {
            let q = format!("{}{full}", crate::mail::gateway::QUEUED);
            if !out.contains(&q) {
                out.push(q);
            }
            return Ok(());
        }
        let Ok(found) = db.lookup(&full) else { return Err(Invalid::NoSuchRecipient) };
        let full = found.to_string();
        if self.store.has_mailbox(&full) {
            if !out.contains(&full) {
                out.push(full);
            }
            return Ok(());
        }
        // A mailbox on another Mail Service: the first server the user's
        // mailboxes property names (SDS 14 MSQueueReaderImpl.Deliver).
        if let Some(server) = self.mailbox_server(&found).filter(|s| !self.is_this_server(s)) {
            let t = crate::mail::forward::target(&db.complete(&server).to_string(), &full);
            if !out.contains(&t) {
                out.push(t);
            }
            return Ok(());
        }
        match db.retrieve_members(&found, property::MEMBERS) {
            Ok(_) if !lists => Err(Invalid::NoDLsAllowed),
            Ok((_, members)) if depth < 8 => {
                for m in members.iter().filter(|m| !m.object.contains('*')) {
                    if out.len() >= MAX_EXPANSION {
                        break;
                    }
                    let _ = self.resolve(m, lists, out, depth + 1);
                }
                Ok(())
            }
            Ok(_) => Ok(()),
            Err(_) => Err(Invalid::NoMailbox),
        }
    }

    /// The Mail Service a user's mailboxes property names first
    /// (MailboxesValue: a time and the servers).
    fn mailbox_server(&self, user: &Name) -> Option<Name> {
        let (_, item) = self.dir.db.retrieve_item(user, property::MAILBOXES).ok()?;
        let bytes: Vec<u8> = item.iter().flat_map(|w| w.to_be_bytes()).collect();
        let mut r = Reader::new(&bytes);
        r.long().ok()?;
        if r.word().ok()? == 0 {
            return None;
        }
        Name::read(&mut r).ok()
    }

    fn state(&self, mailbox: &str) -> (u16, u16) {
        let d = self.store.deliveries(mailbox).unwrap_or_default();
        (d.iter().filter(|d| !d.known).count() as u16, d.len() as u16)
    }

    pub fn call_transport(self: &Arc<Self>, version: u16, procedure: u16, args: &[u8]) -> Outcome {
        let r = &mut Reader::new(args);
        match version {
            4 => self.transport4(procedure, r),
            5 => self.transport(procedure, r),
            _ => return Outcome::Reject(Reject::NoSuchVersion { low: 4, high: 5 }),
        }
        .unwrap_or(Outcome::Reject(Reject::InvalidArguments))
    }

    fn transport(self: &Arc<Self>, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
        use transport::*;
        Ok(match procedure {
            // ServerPoll -> [willingness, address, serverName].
            0 => {
                let mut w = Writer::default();
                w.word(12);
                for _ in 0..12 {
                    w.word(WILLINGNESS);
                }
                let a = self.dir.address;
                w.word(1).bytes(&a.bytes());
                self.dir.server.write(&mut w);
                Outcome::Return(w.done())
            }
            // BeginPost [envelopeData, postIfInvalidNames, allowDLRecipients,
            // optionalEnvelopeData, credentials, verifier] -> [session, invalidNames].
            1 => {
                let n = r.word()?;
                let mut recipients = Vec::new();
                for _ in 0..n.min(2000) {
                    let name = read_rname(r)?;
                    let id = r.word()?;
                    r.word()?;
                    recipients.push((name, id));
                }
                let contents_type = r.long()?;
                r.long()?;
                let bp = r.word()?;
                for _ in 0..bp.min(500) {
                    r.long()?;
                }
                let (post_anyway, lists) = (r.bool()?, r.bool()?);
                let start = r.rest();
                let k = r.word()?;
                for _ in 0..k.min(100) {
                    r.long()?;
                    r.words()?;
                }
                let optional = start[..start.len() - r.rest().len()].to_vec();
                let who = match self.credentials(r)? {
                    Ok(n) => n,
                    Err(p) => return Ok(abort(AUTHENTICATION, &[p as u16])),
                };
                let mut mailboxes = Vec::new();
                let mut invalid = Vec::new();
                for (name, id) in recipients {
                    let why = match name {
                        None => Err(Invalid::IllegalName),
                        Some(n) => self.resolve(&n, lists, &mut mailboxes, 0),
                    };
                    if let Err(why) = why {
                        invalid.push((id, why as u16));
                    }
                }
                let mut list = Writer::default();
                list.word(invalid.len() as u16);
                for (id, why) in &invalid {
                    list.word(*id).word(*why);
                }
                if !invalid.is_empty() && !post_anyway {
                    return Ok(Outcome::Abort { error: INVALID_RECIPIENTS, args: list.done() });
                }
                let t = self.open(Session::Post(Posting { originator: who, mailboxes, contents_type, optional, parts: Vec::new() }));
                let mut w = Writer::default();
                Self::write_session(&mut w, t);
                w.bytes(&list.done());
                Outcome::Return(w.done())
            }
            // PostOneBodyPart [session, bodyPartType, contents].
            8 => {
                let t = Self::read_session(r)?;
                let kind = r.long()?;
                let source = r.bulk()?;
                if !matches!(self.sessions.lock().unwrap_or_else(|p| p.into_inner()).1.get(&t), Some(Session::Post(_))) {
                    return Ok(abort(SESSION, &[0]));
                }
                let me = self.clone();
                let add = move |data: Vec<u8>| -> Outcome {
                    let mut g = me.sessions.lock().unwrap_or_else(|p| p.into_inner());
                    match g.1.get_mut(&t) {
                        Some(Session::Post(p)) if p.parts.len() < crate::mail::MAX_PARTS && p.parts.iter().map(|x| x.1.len()).sum::<usize>() + data.len() <= crate::mail::MAX_MESSAGE => {
                            p.parts.push((kind, data));
                            Outcome::Return(Vec::new())
                        }
                        Some(Session::Post(_)) => abort(SERVICE, &[3]),
                        _ => abort(SESSION, &[0]),
                    }
                };
                match source {
                    Bulk::Immediate => Finish::outcome(move |got| match got {
                        Ok(d) => add(d),
                        Err(Aborted) => abort(TRANSFER, &[0]),
                    }),
                    Bulk::Null => add(Vec::new()),
                    Bulk::Elsewhere => abort(OTHER, &[0]),
                }
            }
            // EndPost [session, abortPost] -> messageID.
            9 => {
                let t = Self::read_session(r)?;
                let abort_post = r.bool()?;
                let s = self.close(t);
                let Some(Session::Post(p)) = s else { return Ok(abort(SESSION, &[0])) };
                let id = if abort_post {
                    0
                } else {
                    match self.store.post(&p.originator.to_string(), p.contents_type, &p.optional, &p.parts, &p.mailboxes) {
                        Ok(id) => {
                            self.store.stats.count(Op::Post);
                            for _ in &p.mailboxes {
                                self.store.stats.count(Op::Deliver);
                            }
                            id
                        }
                        Err(_) => return Ok(abort(SERVICE, &[3])),
                    }
                };
                let mut w = Writer::default();
                for x in message_id(id) {
                    w.word(x);
                }
                Outcome::Return(w.done())
            }
            // BeginRetrieval [deliverySlot, credentials, verifier] -> session;
            // MailPoll [same] -> mailPresent.
            2 | 7 => {
                let slot = Name::read(r)?;
                let who = match self.credentials(r)? {
                    Ok(n) => n,
                    Err(p) => return Ok(abort(AUTHENTICATION, &[p as u16])),
                };
                // MailPoll asks only whether the slot is here, not whether
                // the caller may open it (`MailTransportServerImpl`).
                if procedure == 7 {
                    let mailbox = match self.slot(&slot) {
                        Ok((_, m)) => m,
                        Err(p) => return Ok(abort(ACCESS, &[p])),
                    };
                    self.store.stats.count(Op::SlotPoll);
                    return Ok(Outcome::Return(Writer::default().bool(self.state(&mailbox).1 > 0).done()));
                }
                let mailbox = match self.mailbox(&slot, &who) {
                    Ok(m) => m,
                    Err(p) => return Ok(abort(ACCESS, &[p])),
                };
                // The mailbox is checked out: deliverySlotInUse (2) while
                // another retrieval or Inbasket session holds it (SDS 14
                // MailTransportServerImpl.Logon).
                if self.holder(&mailbox).is_some() {
                    return Ok(abort(ACCESS, &[2]));
                }
                self.store.stats.count(Op::Logon);
                let t = self.open(Session::Retrieve { mailbox, taken: Vec::new(), user: who, used: std::time::Instant::now() });
                let mut w = Writer::default();
                Self::write_session(&mut w, t);
                Outcome::Return(w.done())
            }
            // RetrieveEnvelope [session] -> [empty, envelope].
            5 => {
                let t = Self::read_session(r)?;
                let mut g = self.sessions.lock().unwrap_or_else(|p| p.into_inner());
                let Some(Session::Retrieve { mailbox, taken, used, .. }) = g.1.get_mut(&t) else { return Ok(abort(SESSION, &[0])) };
                *used = std::time::Instant::now();
                let next = self.store.deliveries(mailbox).unwrap_or_default().into_iter().find(|d| !taken.contains(&d.index));
                let mut w = Writer::default();
                match next {
                    None => {
                        w.bool(true).word(0);
                    }
                    Some(d) => {
                        taken.push(d.index);
                        w.bool(false).bytes(&envelope(&self.dir.server, &d.message));
                    }
                }
                Outcome::Return(w.done())
            }
            // RetrieveContent [content, session].
            4 => {
                let sink = r.bulk()?;
                let t = Self::read_session(r)?;
                let g = self.sessions.lock().unwrap_or_else(|p| p.into_inner());
                let Some(Session::Retrieve { mailbox, taken, .. }) = g.1.get(&t) else { return Ok(abort(SESSION, &[0])) };
                let Some(&last) = taken.last() else { return Ok(abort(SESSION, &[1])) };
                let d = self.store.deliveries(mailbox).unwrap_or_default().into_iter().find(|d| d.index == last);
                let data = d.and_then(|d| self.store.content(&d.message, &[]).ok()).unwrap_or_default();
                self.store.stats.count(Op::Retrieve);
                match sink {
                    Bulk::Immediate => Outcome::ReturnWithBulk { bulk: data, results: Vec::new() },
                    Bulk::Null => Outcome::Return(Vec::new()),
                    Bulk::Elsewhere => abort(OTHER, &[0]),
                }
            }
            // AbortRetrieval [session]: the messages stay; EndRetrieval: they go.
            3 | 6 => {
                let t = Self::read_session(r)?;
                let s = self.close(t);
                let Some(Session::Retrieve { mailbox, taken, .. }) = s else { return Ok(abort(SESSION, &[0])) };
                if procedure == 6 {
                    for i in taken {
                        let _ = self.store.delete(&mailbox, i, i);
                    }
                }
                Outcome::Return(Vec::new())
            }
            _ => Outcome::Reject(Reject::NoSuchProcedure),
        })
    }

    pub fn call_inbasket(self: &Arc<Self>, version: u16, procedure: u16, args: &[u8]) -> Outcome {
        let r = &mut Reader::new(args);
        match version {
            1 => self.inbasket1(procedure, r),
            2 => self.inbasket(procedure, r),
            _ => return Outcome::Reject(Reject::NoSuchVersion { low: 1, high: 2 }),
        }
        .unwrap_or(Outcome::Reject(Reject::InvalidArguments))
    }

    fn session_mailbox(&self, t: u32) -> Option<String> {
        match self.sessions.lock().unwrap_or_else(|p| p.into_inner()).1.get_mut(&t) {
            Some(Session::Inbasket { mailbox, used, .. }) => {
                *used = std::time::Instant::now();
                Some(mailbox.clone())
            }
            _ => None,
        }
    }

    fn inbasket(self: &Arc<Self>, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
        use inbasket::*;
        let state = |w: &mut Writer, s: (u16, u16)| {
            w.word(s.0).word(s.1);
        };
        Ok(match procedure {
            // MakePermanent [session], as Inbasket2.cr numbers it: the
            // session's deletions are carried out and the session goes on
            // (status changes are kept as they are made).
            9 if Self::is_make_permanent(r.rest()) => {
                let t = Self::read_session(r)?;
                match self.make_permanent(t) {
                    Ok(true) => Outcome::Return(Vec::new()),
                    Ok(false) => abort(SESSION, &[0]),
                    Err(_) => abort(SERVICE, &[2]),
                }
            }
            // Logon / MailPoll / GetSize [inbasket, credentials, verifier].
            // GetSize is procedure 9 in SDS 14 (InbasketServerImpl.Dispatch,
            // InbasketCourierImpl.DescribeArguments) and in GlobalView's
            // client (InbasketImpl.GetSize calls 9); Inbasket2.cr numbers it
            // 10, after MakePermanent = 9.  All three are answered: the
            // arguments tell the two uses of 9 apart.
            5 | 7 | 9 | 10 => {
                let slot = Name::read(r)?;
                let who = match self.credentials(r)? {
                    Ok(n) => n,
                    Err(p) => return Ok(abort(AUTHENTICATION, &[p as u16])),
                };
                let mailbox = match self.mailbox(&slot, &who) {
                    // AccessProblem: deliverySlot numbers differ here (noSuchInbasket 2).
                    Ok(m) => m,
                    Err(3) => return Ok(abort(ACCESS, &[2])),
                    Err(p) => return Ok(abort(ACCESS, &[p])),
                };
                let mut w = Writer::default();
                match procedure {
                    5 => {
                        // InbasketInUse [user] while another session holds the mailbox.
                        if let Some(holder) = self.holder(&mailbox) {
                            let mut e = Writer::default();
                            holder.write(&mut e);
                            return Ok(Outcome::Abort { error: IN_USE, args: e.done() });
                        }
                        self.store.stats.count(Op::Logon);
                        let t = self.open(Session::Inbasket { mailbox: mailbox.clone(), deleted: BTreeSet::new(), user: who, used: std::time::Instant::now() });
                        Self::write_session(&mut w, t);
                        state(&mut w, self.state(&mailbox));
                        for x in [0x4942, 0, 0, 0, 1] {
                            w.word(x);
                        }
                    }
                    7 => {
                        self.store.stats.count(Op::InbasketPoll);
                        state(&mut w, self.state(&mailbox));
                    }
                    _ => {
                        let size: u32 = self.store.deliveries(&mailbox).unwrap_or_default().iter().map(|d| d.message.parts.iter().map(|p| p.1).sum::<u32>()).sum();
                        w.long(size);
                    }
                }
                Outcome::Return(w.done())
            }
            // Logoff [session].
            4 => {
                let t = Self::read_session(r)?;
                if self.close(t).is_none() {
                    return Ok(abort(SESSION, &[0]));
                }
                Outcome::Return(Vec::new())
            }
            // MailCheck [session] -> state.
            6 => {
                let t = Self::read_session(r)?;
                let Some((_, all)) = self.session_messages(t) else { return Ok(abort(SESSION, &[0])) };
                let mut w = Writer::default();
                state(&mut w, (all.iter().filter(|d| !d.known).count() as u16, all.len() as u16));
                Outcome::Return(w.done())
            }
            // RetrieveEnvelopes [last, whichMsg, session] -> [envelope, status, next].
            // No such message is not an error: SDS's RetrieveEnvelope
            // returns an empty envelope with index 0, which is how a
            // workstation knows it has taken every message (it then logs
            // off; an IndexError stops it with "Nonvalid message index").
            2 => {
                let last = r.long()?;
                let which = r.word()?;
                let t = Self::read_session(r)?;
                let Some((_, all)) = self.session_messages(t) else { return Ok(abort(SESSION, &[0])) };
                let d = match which {
                    0 => all.into_iter().find(|d| d.index == last),
                    _ => all.into_iter().find(|d| d.index > last),
                };
                let Some(d) = d else {
                    return Ok(Outcome::Return(Writer::default().word(0).word(0).word(0).word(0).long(0).done()));
                };
                let mut w = Writer::default();
                w.bytes(&envelope(&self.dir.server, &d.message));
                w.word(d.user_status).word(u16::from(d.known)).word(d.message.parts.len() as u16);
                for p in (0u16..).take(d.message.parts.len()) {
                    w.bool(d.deleted_parts.contains(&p));
                }
                w.long(d.index);
                Outcome::Return(w.done())
            }
            // RetrieveBodyParts [message, bodyParts, contents, session].
            8 => {
                let index = r.long()?;
                let n = r.word()?;
                let parts: Vec<usize> = (0..n.min(500)).map(|_| r.word().map(usize::from)).collect::<Result<_, _>>()?;
                let sink = r.bulk()?;
                let t = Self::read_session(r)?;
                let Some((m, all)) = self.session_messages(t) else { return Ok(abort(SESSION, &[0])) };
                let Some(d) = all.into_iter().find(|d| d.index == index) else { return Ok(abort(INDEX, &[0])) };
                if parts.iter().any(|&p| p >= d.message.parts.len()) {
                    return Ok(abort(INDEX, &[1]));
                }
                let Ok(data) = self.store.content(&d.message, &parts) else { return Ok(abort(SERVICE, &[2])) };
                self.store.stats.count(Op::Retrieve);
                let _ = self.store.set_status(&m, index, None, true);
                match sink {
                    Bulk::Immediate => Outcome::ReturnWithBulk { bulk: data, results: Vec::new() },
                    Bulk::Null => Outcome::Return(Vec::new()),
                    Bulk::Elsewhere => abort(TRANSFER, &[0]),
                }
            }
            // ChangeMessageStatus [range, changeUserDefinedStatus, newUserDefinedStatus, session].
            0 => {
                let (low, high) = (r.long()?, r.long()?);
                let (change, status) = (r.bool()?, r.word()?);
                let t = Self::read_session(r)?;
                let Some((m, all)) = self.session_messages(t) else { return Ok(abort(SESSION, &[0])) };
                for d in all.into_iter().filter(|d| (low..=high).contains(&d.index)) {
                    let _ = self.store.set_status(&m, d.index, change.then_some(status), true);
                }
                Outcome::Return(Vec::new())
            }
            // ChangeBodyPartsStatus [index, changes: [bodyPart, keep], session]
            // -> messageDeleted.  As SDS's ChangeBodyPartsStatus: a change
            // with keep FALSE deletes that body part, a body part past the
            // message's last is IndexError invalidBodyPartIndex, and when
            // every body part is deleted, now or by an earlier change, the
            // message leaves the mailbox and the answer is TRUE.  Otherwise
            // the deleted parts are remembered with the message, which
            // becomes known; keep TRUE does not bring a part back.  This is how a workstation takes mail it
            // has retrieved off the server; the deletion is made permanent
            // at Logoff, as Delete's is.
            3 => {
                let index = r.long()?;
                let n = r.word()?;
                let changes: Vec<(u16, bool)> = (0..n.min(500)).map(|_| Ok((r.word()?, r.bool()?))).collect::<Result<_, Malformed>>()?;
                let t = Self::read_session(r)?;
                let Some((m, all)) = self.session_messages(t) else { return Ok(abort(SESSION, &[0])) };
                let Some(d) = all.into_iter().find(|d| d.index == index) else {
                    return Ok(abort(INDEX, &[0]));
                };
                let parts = d.message.parts.len();
                if changes.iter().any(|&(p, _)| usize::from(p) >= parts) {
                    return Ok(abort(INDEX, &[1]));
                }
                let mut deleted = d.deleted_parts;
                deleted.extend(changes.iter().filter(|&&(_, keep)| !keep).map(|&(p, _)| p));
                let all_deleted = deleted.len() >= parts;
                if all_deleted {
                    self.mark_deleted(t, [index]);
                } else if self.store.delete_parts(&m, index, &deleted).is_err() {
                    return Ok(abort(SERVICE, &[2]));
                }
                Outcome::Return(Writer::default().bool(all_deleted).done())
            }
            // Delete [range, session]: the messages leave the session's
            // view now and the mailbox at Logoff.
            1 => {
                let (low, high) = (r.long()?, r.long()?);
                let t = Self::read_session(r)?;
                let Some((_, all)) = self.session_messages(t) else { return Ok(abort(SESSION, &[0])) };
                self.mark_deleted(t, all.iter().map(|d| d.index).filter(|i| (low..=high).contains(i)));
                Outcome::Return(Vec::new())
            }
            _ => Outcome::Reject(Reject::NoSuchProcedure),
        })
    }
}

pub mod forward;
pub mod interserver;
mod old;

#[cfg(test)]
mod tests;
