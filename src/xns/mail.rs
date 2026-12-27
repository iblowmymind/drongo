//! The Mail Service: MailTransport version 5 (program 17: posting, and
//! the older one-message-at-a-time retrieval) and Inbasket version 2
//! (program 18: a mailbox read by index), over the store in `crate::mail`;
//! versions 4 and 1 for older clients are in `old`.
//! Recipients are resolved in the Clearinghouse by `routing`, and reports
//! of those not reached are made by `report`.

use super::authentication::{self, Credentials};
use super::courier::{Bulk, FileSource, Finish, Incomplete, Malformed, Outcome, Reader, Reject, SpoolFinish, Writer};
use super::Directory;
use crate::chs::{property, Name};
use crate::mail::policy::{Op, Refusal, Running};
use crate::mail::rname::RName;
use crate::mail::routing::{Recipient, Report, MESSAGE_ID};
use crate::mail::sessions::{Ended, Posting, Session, Sessions, Step};
use crate::mail::{Body, Delivery, Store};
use routing::Mail;
use std::collections::BTreeSet;
use std::sync::Arc;

pub const TRANSPORT: u32 = 17;
pub const INBASKET: u32 = 18;

/// How willing the service says it is to take a message of each size
/// class (ServerPoll; MSPolicy gives 10 less the load).
const WILLINGNESS: u16 = 10;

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

/// The most body parts and envelope items a call may name
/// (`MailTransportCourierImpl`, `InbasketCourierImpl`).
const MAX_PARTS: u16 = crate::mail::MAX_PARTS as u16;
const MAX_ITEMS: u16 = 100;

/// ServiceError's mediumFull.
const MEDIUM_FULL: u16 = 3;

/// OtherError's malformedMessage and incorrectContentsSize.
const MALFORMED: u16 = 1;
const INCORRECT_SIZE: u16 = 2;

/// Envelope items: where and when a message was posted, and its ID.
const POSTMARK: u32 = 0;

/// How much more than its declared size a message may hold (`EndPost`).
const SIZE_ERROR: u64 = 5000;

/// Inbasket's remote errors.
mod inbasket {
    pub const ACCESS: u16 = 0;
    pub const AUTHENTICATION: u16 = 1;
    pub const SESSION: u16 = 5;
    pub const SERVICE: u16 = 6;
    pub const TRANSFER: u16 = 7;
    pub const OTHER: u16 = 8;
    pub const INDEX: u16 = 9;
    pub const IN_USE: u16 = 10;
}

/// Why a recipient can't be given the message (InvalidReason).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Invalid {
    NoSuchRecipient = 0,
    NoMailbox = 1,
    IllegalName = 2,
    NoDLsAllowed = 3,
    /// A list, with a report wanted of every delivery.
    ReportNotAllowed = 4,
}

/// Who opens a session.
struct Caller {
    name: Name,
    /// The verifier to answer theirs with: their own back for simple
    /// credentials (as Filing), theirs plus one for strong.
    verifier: Vec<u16>,
}

#[derive(Clone)]
pub struct Service {
    pub store: Arc<Store>,
    pub dir: Arc<Directory>,
}

/// A message's contents as a call's bulk data, read as the connection
/// takes them; `transfer` is the protocol's TransferError, for one that
/// cannot be read to its end.
fn sent_whole(contents: FileSource, transfer: u16) -> Outcome {
    Outcome::ReturnWithFile { source: Box::new(contents), results: Vec::new(), failed: (transfer, vec![0, 0]) }
}

fn abort(error: u16, args: &[u16]) -> Outcome {
    let mut w = Writer::default();
    for a in args {
        w.word(*a);
    }
    Outcome::Abort { error, args: w.done() }
}

/// What an expedited MailTransport call to a procedure that needs a
/// connection gets (SDS 14 `MailTransportServerImpl.ExpeditedCheck`).
pub(super) fn transport_needs_courier() -> Outcome {
    abort(transport::OTHER, &[0])
}

/// The same of Inbasket (`InbasketServerImpl.ExpeditedCheck`).
pub(super) fn inbasket_needs_courier() -> Outcome {
    abort(inbasket::OTHER, &[0])
}

/// ServiceError for an operation that may not start: serviceFull or
/// serviceUnavailable, the same numbers in both programs.
fn refused(error: u16, why: Refusal) -> Outcome {
    abort(error, &[match why {
        Refusal::Busy => 1,
        Refusal::Closed => 2,
    }])
}

/// An RName that is an XNS name; a gateway's is read past.
fn read_rname(r: &mut Reader) -> Result<Option<Name>, Malformed> {
    Ok(RName::read(r)?.xns())
}

fn write_rname(w: &mut Writer, n: &Name) {
    w.word(0);
    n.write(w);
}

/// A value that starts with a plain name, with the name as an RName.
fn as_rname(value: &[u8]) -> Vec<u8> {
    [&[0, 0], value].concat()
}

/// The messages `low..=high` of a mailbox, if every one of them is there
/// (SDS 14 `InbasketServerImpl` checks the range before it changes any).
fn whole_range(all: &[Delivery], low: u32, high: u32) -> Option<std::ops::RangeInclusive<u32>> {
    let there = all.iter().filter(|d| (low..=high).contains(&d.index)).count();
    let last = high.checked_sub(low)?;
    (there == last as usize + 1).then_some(low..=high)
}

/// The ID this Mail Service gives a message, which no other Mail Service
/// gives one of its own: they tell a message that comes twice by it.
fn message_id(server: &Name, id: i64) -> [u16; 5] {
    let named = server.to_string().to_lowercase().bytes().fold(0x811C_9DC5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    [0x4D53, (named >> 16) as u16, named as u16, (id >> 16) as u16, id as u16]
}

/// An envelope item: its type and its value as a sequence of words.
fn item(w: &mut Writer, kind: u32, value: &[u8]) {
    w.long(kind).word(value.len().div_ceil(2) as u16).bytes(value);
    if value.len() % 2 == 1 {
        w.bytes(&[0]);
    }
}

/// A sequence of envelope items.
fn sequence(items: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(items.len() as u16);
    for (t, v) in items {
        item(&mut w, *t, v);
    }
    w.done()
}

/// The envelope the service `server` gives a message, as its readers and
/// other Mail Services get it.
fn envelope(server: &Name, m: &crate::mail::Message) -> Vec<u8> {
    sequence(&envelope_items(server, m))
}

/// The envelope a report quotes: without the Mail Services' own items, as
/// `EncodeReport` leaves them out.
fn quoted_envelope(server: &Name, m: &crate::mail::Message) -> Vec<u8> {
    let mut items = envelope_items(server, m);
    items.retain(|(kind, _)| !routing::INTERNAL.contains(kind));
    sequence(&items)
}

fn envelope_items(server: &Name, m: &crate::mail::Message) -> Vec<(u32, Vec<u8>)> {
    let optional = crate::mail::routing::items(&m.optional);
    // Mail another Mail Service forwarded keeps the postmark and the
    // message ID it came with.
    let given = |kind: u32| optional.iter().find(|(k, _)| *k == kind).map(|(_, v)| v.clone());
    let mut items: Vec<(u32, Vec<u8>)> = Vec::new();
    items.push((POSTMARK, given(POSTMARK).unwrap_or_else(|| {
        let mut w = Writer::default();
        write_rname(&mut w, server);
        w.long(m.xerox_time(m.posted)).done()
    })));
    items.push((MESSAGE_ID, given(MESSAGE_ID).unwrap_or_else(|| message_id(server, m.id).iter().flat_map(|w| w.to_be_bytes()).collect())));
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
    items.extend(optional.into_iter().filter(|(k, _)| !matches!(*k, POSTMARK | MESSAGE_ID)).take(100));
    items
}

impl Service {
    pub fn new(store: Arc<Store>, dir: Arc<Directory>) -> Service {
        // The clients of a service that ran before are gone.
        store.sessions.clear();
        store.set_clock_offset(dir.clock_offset);
        Service { store, dir }
    }

    /// This, for the caller `dir` is for.
    pub fn for_caller(self: &Arc<Self>, dir: &Arc<Directory>) -> Arc<Service> {
        if dir.shift == self.dir.shift { self.clone() } else { Arc::new(Service { store: self.store.clone(), dir: dir.clone() }) }
    }

    /// End an Inbasket session (Logoff): its deletions become permanent.
    /// False if there is no such session.
    fn log_off(&self, t: u32) -> bool {
        let ended = self.store.sessions.end(t, |s| matches!(s, Session::Inbasket { .. }));
        let Some(Ended { session: Session::Inbasket { mailbox, deleted }, .. }) = &ended else { return false };
        for &i in deleted {
            let _ = self.store.delete(mailbox, i, i);
        }
        true
    }

    /// EndRetrieval: the message being retrieved leaves the mailbox, and
    /// the session ends (`Logoff`).  False if there is no such session.
    fn end_retrieval(&self, t: u32) -> bool {
        let ended = self.store.sessions.end(t, |s| matches!(s, Session::Retrieve { .. }));
        let Some(Ended { session: Session::Retrieve { mailbox, held, .. }, .. }) = &ended else { return false };
        if let Some(i) = *held {
            let _ = self.store.delete(mailbox, i, i);
        }
        true
    }

    /// AbortRetrieval: the message being retrieved stays, to be the next
    /// one again.  False if there is no such session.
    fn abort_retrieval(&self, t: u32) -> bool {
        self.in_retrieval(t, |_, held| *held = None).is_some()
    }

    /// Use an Inbasket session: its mailbox and deletions.
    fn in_inbasket<T>(&self, t: u32, f: impl FnOnce(&String, &mut BTreeSet<u32>) -> T) -> Option<T> {
        self.store.sessions.with(t, |s| match s {
            Session::Inbasket { mailbox, deleted } => Some(f(mailbox, deleted)),
            Session::Post(_) | Session::Retrieve { .. } | Session::OldInbasket { .. } => None,
        })
    }

    /// Use a MailTransport retrieval session: its mailbox and the message
    /// being retrieved.
    fn in_retrieval<T>(&self, t: u32, f: impl FnOnce(&String, &mut Option<u32>) -> T) -> Option<T> {
        self.store.sessions.with(t, |s| match s {
            Session::Retrieve { mailbox, held, .. } => Some(f(mailbox, held)),
            Session::Post(_) | Session::Inbasket { .. } | Session::OldInbasket { .. } => None,
        })
    }

    /// RetrieveEnvelope: the message at the head of the mailbox, once the
    /// one retrieved before it has left; the outer None when there is no
    /// such session.
    fn next_to_retrieve(&self, t: u32) -> Option<Option<Delivery>> {
        let (mailbox, held) = self.in_retrieval(t, |m, held| (m.clone(), held.take()))?;
        if let Some(i) = held {
            let _ = self.store.delete(&mailbox, i, i);
        }
        let next = self.deliveries(&mailbox).into_iter().next();
        self.in_retrieval(t, |_, held| *held = next.as_ref().map(|d| d.index))?;
        Some(next)
    }

    /// The message being retrieved, or SessionError's problem: wrongState
    /// (1) without one.
    fn being_retrieved(&self, t: u32) -> Result<Option<Delivery>, u16> {
        let (mailbox, held) = self.in_retrieval(t, |m, held| (m.clone(), *held)).ok_or(0u16)?;
        let held = held.ok_or(1u16)?;
        Ok(self.deliveries(&mailbox).into_iter().find(|d| d.index == held))
    }

    /// BeginRetrieval, in both versions: the mailbox is checked out, so
    /// deliverySlotInUse (2) while another retrieval or Inbasket session
    /// holds it (SDS 14 MailTransportServerImpl.Logon).
    fn begin_retrieval(&self, slot: &Name, who: Caller, running: Running) -> Outcome {
        use transport::*;
        let mailbox = match self.mailbox(slot, &who.name) {
            Ok(m) => m,
            Err(p) => return abort(ACCESS, &[p]),
        };
        if self.store.sessions.holder(&mailbox).is_some() {
            return abort(ACCESS, &[2]);
        }
        let Some(t) = self.store.sessions.open(Session::Retrieve { mailbox, held: None, step: Step::Ready }, who.name, running) else {
            return refused(SERVICE, Refusal::Busy);
        };
        let mut w = Writer::default();
        Self::write_session(&mut w, t, &who.verifier);
        Outcome::Return(w.done())
    }

    /// Mark messages deleted in an Inbasket session, until Logoff.
    fn mark_deleted(&self, t: u32, indices: impl IntoIterator<Item = u32>) {
        self.in_inbasket(t, |_, deleted| deleted.extend(indices));
    }

    /// The messages an Inbasket session sees: its mailbox's, less those
    /// deleted in it.
    fn session_messages(&self, t: u32) -> Option<(String, Vec<Delivery>)> {
        let (mailbox, deleted) = self.in_inbasket(t, |m, deleted| (m.clone(), deleted.clone()))?;
        let all = self.deliveries(&mailbox);
        Some((mailbox, all.into_iter().filter(|d| !deleted.contains(&d.index)).collect()))
    }

    /// A Session record: the token, then the verifier the caller is
    /// answered with (SDS `NewSession`).  The Xerox 860 counts on one: it
    /// keeps four words whatever the length says, and sends them back.
    fn write_session(w: &mut Writer, token: u32, verifier: &[u16]) {
        w.long(token).words(verifier);
    }

    /// A Session record: two-word token and a verifier (not compared:
    /// a strong verifier differs on every call).
    fn read_session(r: &mut Reader) -> Result<u32, Malformed> {
        let t = r.long()?;
        r.words()?;
        Ok(t)
    }

    /// A call's credentials and verifier.  Polls don't look at them: a
    /// broadcast one's verifier is for no server in particular.
    fn claim(r: &mut Reader) -> Result<Credentials, Malformed> {
        let (kind, value) = (r.word()?, r.words()?);
        let verifier = r.words()?;
        Credentials::from_parts(kind, &value, &verifier)
    }

    /// Who makes a claim, if it is a good one.
    fn who(&self, claim: &Credentials) -> Result<Name, authentication::Problem> {
        self.caller(claim).map(|c| c.name)
    }

    /// Who opens a session, for the calls that return one.
    fn caller(&self, claim: &Credentials) -> Result<Caller, authentication::Problem> {
        let agent = authentication::check(&self.dir, claim)?;
        let own = match claim {
            Credentials::Simple { verifier, .. } => verifier.iter().copied().collect(),
            Credentials::Strong { .. } => Vec::new(),
        };
        Ok(Caller { verifier: agent.reply_verifier(&self.dir).unwrap_or(own), name: agent.name.unwrap_or_default() })
    }

    fn credentials(&self, r: &mut Reader) -> Result<Result<Name, authentication::Problem>, Malformed> {
        Ok(self.who(&Self::claim(r)?))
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

    /// An Inbasket's anchor: five words made with the mailbox, which tell
    /// a workstation that keeps message indices whether it is still the
    /// same one (`Mailbox.GetAnchor`: the server's processor ID and a
    /// time).
    fn anchor(&self, mailbox: &str) -> Vec<u8> {
        let made = self.store.created(mailbox).unwrap_or(0) + super::filing::tree::XEROX_EPOCH;
        Writer::default().bytes(&self.dir.address.host).long(made as u32).done()
    }

    fn state(&self, mailbox: &str) -> (u16, u16) {
        let d = self.store.deliveries(mailbox).unwrap_or_default();
        (d.iter().filter(|d| !d.known).count() as u16, d.len() as u16)
    }

    pub fn call_transport(self: &Arc<Self>, version: u16, procedure: u16, args: &[u8]) -> Outcome {
        let r = &mut Reader::new(args);
        match version {
            1..=4 => self.transport4(version, procedure, r),
            5 => self.transport(procedure, r),
            _ => return Outcome::Reject(Reject::NoSuchVersion { low: 1, high: 5 }),
        }
        .unwrap_or(Outcome::Reject(Reject::InvalidArguments))
    }

    /// Whether a post could begin now; nothing is counted.
    pub(super) fn takes_posts(&self) -> bool {
        self.store.policy.would_allow(Op::ClientInput).is_ok()
    }

    fn transport(self: &Arc<Self>, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
        use transport::*;
        Ok(match procedure {
            // ServerPoll -> [willingness, address, serverName]; serviceFull
            // when no one may post now, whatever keeps them from it.
            0 => {
                if !self.takes_posts() {
                    return Ok(refused(SERVICE, Refusal::Busy));
                }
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
                for _ in 0..n {
                    let name = RName::read(r)?.addressee();
                    let id = r.word()?;
                    let report = Report::from_word(r.word()?);
                    recipients.push((name, id, report));
                }
                let contents_type = r.long()?;
                let size = Some(r.long()?).filter(|n| *n != u32::MAX);
                let kinds = (0..r.count(MAX_PARTS)?).map(|_| r.long()).collect::<Result<Vec<_>, _>>()?;
                let (post_anyway, lists) = (r.bool()?, r.bool()?);
                let start = r.rest();
                for _ in 0..r.count(MAX_ITEMS)? {
                    r.long()?;
                    r.words()?;
                }
                let optional = clock::envelope_back(self.dir.shift, start[..start.len() - r.rest().len()].to_vec());
                let who = self.caller(&Self::claim(r)?);
                if n == 0 {
                    return Ok(abort(OTHER, &[MALFORMED]));
                }
                let running = match self.store.policy.begin(Op::ClientInput) {
                    Ok(r) => r,
                    Err(why) => return Ok(refused(SERVICE, why)),
                };
                let who = match who {
                    Ok(n) => n,
                    Err(p) => return Ok(abort(AUTHENTICATION, &[p as u16])),
                };
                if size.is_some_and(|n| u64::from(n) > crate::mail::MAX_MESSAGE) {
                    return Ok(abort(SERVICE, &[MEDIUM_FULL]));
                }
                let mut to = Vec::new();
                let mut invalid = Vec::new();
                for (name, id, report) in recipients {
                    let Some(r) = name.map(|name| Recipient { name, id, report }) else {
                        invalid.push((id, Invalid::NoSuchRecipient as u16));
                        continue;
                    };
                    match self.router().refusal(&who.name, &r, lists) {
                        Some(why) => invalid.push((id, why as u16)),
                        None => to.push(r),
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
                // OtherError malformedMessage when nobody is left to have it,
                // or for optional items that are not the poster's to give.
                if to.is_empty() || !routing::options_allowed(&optional) {
                    return Ok(abort(OTHER, &[MALFORMED]));
                }
                let posting = Posting { to, contents_type, size, kinds, optional, parts: Vec::new() };
                let Some(t) = self.store.sessions.open(Session::Post(posting), who.name, running) else {
                    return Ok(refused(SERVICE, Refusal::Busy));
                };
                let mut w = Writer::default();
                Self::write_session(&mut w, t, &who.verifier);
                w.bytes(&list.done());
                Outcome::Return(w.done())
            }
            // PostOneBodyPart [session, bodyPartType, contents].
            8 => {
                let t = Self::read_session(r)?;
                let kind = r.long()?;
                let source = r.bulk()?;
                // The parts come in the order BeginPost gave their types.
                let expected = |s: &mut Session| match s {
                    Session::Post(p) => Some(p.kinds.get(p.parts.len()) == Some(&kind)),
                    Session::Retrieve { .. } | Session::Inbasket { .. } | Session::OldInbasket { .. } => None,
                };
                match self.store.sessions.with(t, expected) {
                    Some(true) => {}
                    Some(false) => return Ok(abort(OTHER, &[MALFORMED])),
                    None => return Ok(abort(SESSION, &[0])),
                }
                // The session is not idle while the contents come.
                let in_call = self.store.sessions.in_call(t);
                let add = move |sessions: &Sessions, data: Body| -> Outcome {
                    if data.is_empty() {
                        return abort(OTHER, &[MALFORMED]);
                    }
                    let added = sessions.with(t, |s| match s {
                        Session::Post(p) => {
                            let fits = p.parts.len() < crate::mail::MAX_PARTS && p.parts.iter().map(|x| x.1.len()).sum::<u64>() + data.len() <= crate::mail::MAX_MESSAGE;
                            if fits {
                                p.parts.push((kind, data));
                            }
                            Some(fits)
                        }
                        Session::Retrieve { .. } | Session::Inbasket { .. } | Session::OldInbasket { .. } => None,
                    });
                    match added {
                        Some(true) => Outcome::Return(Vec::new()),
                        Some(false) => abort(SERVICE, &[MEDIUM_FULL]),
                        None => abort(SESSION, &[0]),
                    }
                };
                let sessions = self.store.sessions.clone();
                let clock = self.dir.shift;
                match source {
                    Bulk::Immediate => {
                        let Ok(spool) = self.store.receive() else { return Ok(abort(SERVICE, &[MEDIUM_FULL])) };
                        SpoolFinish::outcome(spool, move |got| {
                            let _in_call = in_call;
                            match got {
                                Ok(d) => clock::spool_back(clock, kind, d).map_or_else(|_| abort(SERVICE, &[MEDIUM_FULL]), |d| add(&sessions, d)),
                                Err(Incomplete::Aborted) => abort(TRANSFER, &[0]),
                                Err(Incomplete::DiskFull) => abort(SERVICE, &[MEDIUM_FULL]),
                            }
                        })
                    }
                    Bulk::Null => add(&sessions, Body::default()),
                    Bulk::Elsewhere => abort(OTHER, &[0]),
                }
            }
            // EndPost [session, abortPost] -> messageID.
            9 => {
                let t = Self::read_session(r)?;
                let abort_post = r.bool()?;
                let ended = self.store.sessions.end(t, |s| matches!(s, Session::Post(_)));
                let Some(Ended { session: Session::Post(p), user, .. }) = &ended else { return Ok(abort(SESSION, &[0])) };
                // An aborted post has the null message ID.
                let id = if abort_post {
                    [0; 5]
                } else {
                    let sent: u64 = p.parts.iter().map(|(_, b)| b.len()).sum();
                    if p.size.is_some_and(|n| !(u64::from(n)..=u64::from(n) + SIZE_ERROR).contains(&sent)) {
                        return Ok(abort(OTHER, &[INCORRECT_SIZE]));
                    }
                    match self.router().post(Mail { originator: Some(user), return_to: Some(user), contents_type: p.contents_type, optional: &p.optional, parts: &p.parts }, &p.to) {
                        Ok(id) => message_id(&self.dir.server, id),
                        Err(_) => return Ok(abort(SERVICE, &[MEDIUM_FULL])),
                    }
                };
                let mut w = Writer::default();
                for x in id {
                    w.word(x);
                }
                Outcome::Return(w.done())
            }
            // BeginRetrieval [deliverySlot, credentials, verifier] -> session;
            // MailPoll [same] -> mailPresent.
            2 | 7 => {
                let running = match self.store.policy.begin(if procedure == 7 { Op::SlotPoll } else { Op::Delivery }) {
                    Ok(r) => r,
                    Err(why) => return Ok(refused(SERVICE, why)),
                };
                let slot = Name::read(r)?;
                let claim = Self::claim(r)?;
                // MailPoll asks only whether the slot is here, not who the
                // caller is (`MailTransportServerImpl`).
                if procedure == 7 {
                    let mailbox = match self.slot(&slot) {
                        Ok((_, m)) => m,
                        Err(p) => return Ok(abort(ACCESS, &[p])),
                    };
                    return Ok(Outcome::Return(Writer::default().bool(self.state(&mailbox).1 > 0).done()));
                }
                let who = match self.caller(&claim) {
                    Ok(n) => n,
                    Err(p) => return Ok(abort(AUTHENTICATION, &[p as u16])),
                };
                self.begin_retrieval(&slot, who, running)
            }
            // RetrieveEnvelope [session] -> [empty, envelope].
            5 => {
                let t = Self::read_session(r)?;
                let Some(next) = self.next_to_retrieve(t) else { return Ok(abort(SESSION, &[0])) };
                let mut w = Writer::default();
                match next {
                    None => {
                        w.bool(true).word(0);
                    }
                    Some(d) => {
                        w.bool(false).bytes(&envelope(&self.dir.server, &d.message));
                    }
                }
                Outcome::Return(w.done())
            }
            // RetrieveContent [content, session].
            4 => {
                let sink = r.bulk()?;
                let t = Self::read_session(r)?;
                let d = match self.being_retrieved(t) {
                    Ok(d) => d,
                    Err(p) => return Ok(abort(SESSION, &[p])),
                };
                let data = d.and_then(|d| self.content(&d.message, &[]).ok()).unwrap_or_else(|| Vec::new().into());
                match sink {
                    Bulk::Immediate => sent_whole(data, TRANSFER),
                    Bulk::Null => Outcome::Return(Vec::new()),
                    Bulk::Elsewhere => abort(OTHER, &[0]),
                }
            }
            // AbortRetrieval, EndRetrieval [session].
            3 | 6 => {
                let t = Self::read_session(r)?;
                if !(if procedure == 6 { self.end_retrieval(t) } else { self.abort_retrieval(t) }) {
                    return Ok(abort(SESSION, &[0]));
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

    fn inbasket(self: &Arc<Self>, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
        use inbasket::*;
        let state = |w: &mut Writer, s: (u16, u16)| {
            w.word(s.0).word(s.1);
        };
        // What SDS counts each procedure as; a Logon's lasts as long as its
        // session.
        let op = match procedure {
            0..=3 => Some(Op::Misc),
            5 => Some(Op::Logon),
            6 | 7 => Some(Op::InbasketPoll),
            8 => Some(Op::Retrieval),
            _ => None,
        };
        let mut running = match op.map(|op| self.store.policy.begin(op)).transpose() {
            Ok(r) => r,
            Err(why) => return Ok(refused(SERVICE, why)),
        };
        Ok(match procedure {
            // Logon / MailPoll / GetSize [inbasket, credentials, verifier].
            // GetSize is procedure 9 in Services 11.2 and SDS 14
            // (InbasketServerImpl's dispatcher answers 0-9, and 9 takes
            // MailPoll's arguments) and in GlobalView's client
            // (InbasketImpl.GetSize).  Inbasket2.cr numbers it 10, as do
            // the stubs PARC's Cedar made from it; both are answered.  Its
            // "MakePermanent: PROCEDURE [session: Session] = 9" is only in
            // a comment, and no server or client read has it, so Drongo
            // does not either: 9 with a session is not a GetSize and is
            // refused.
            // Only a Logon asks who the caller is: MailPoll and GetSize look
            // at the name alone.
            5 | 7 | 9 | 10 => {
                let slot = Name::read(r)?;
                let claim = Self::claim(r)?;
                // AccessProblem: noSuchInbasket is 2 here.
                let missing = || abort(ACCESS, &[2]);
                let in_use = |holder: &Name| {
                    let mut e = Writer::default();
                    holder.write(&mut e);
                    Outcome::Abort { error: IN_USE, args: e.done() }
                };
                let mut w = Writer::default();
                match procedure {
                    5 => {
                        let who = match self.caller(&claim) {
                            Ok(n) => n,
                            Err(p) => return Ok(abort(AUTHENTICATION, &[p as u16])),
                        };
                        let mailbox = match self.mailbox(&slot, &who.name) {
                            Ok(m) => m,
                            Err(3) => return Ok(missing()),
                            Err(p) => return Ok(abort(ACCESS, &[p])),
                        };
                        // InbasketInUse [user] while another session holds the mailbox.
                        if let Some(holder) = self.store.sessions.holder(&mailbox) {
                            return Ok(in_use(&holder));
                        }
                        let session = Session::Inbasket { mailbox: mailbox.clone(), deleted: BTreeSet::new() };
                        let Some(t) = running.take().and_then(|r| self.store.sessions.open(session, who.name, r)) else {
                            return Ok(refused(SERVICE, Refusal::Busy));
                        };
                        self.store.log.write(|| log::retrieving(&mailbox));
                        Self::write_session(&mut w, t, &who.verifier);
                        state(&mut w, self.state(&mailbox));
                        w.bytes(&self.anchor(&mailbox));
                    }
                    7 => {
                        let Ok((_, mailbox)) = self.slot(&slot) else { return Ok(missing()) };
                        state(&mut w, self.state(&mailbox));
                    }
                    _ => {
                        let Ok((_, mailbox)) = self.slot(&slot) else { return Ok(missing()) };
                        // GetSize must have the mailbox to itself, and names
                        // the inbasket, not who holds it.
                        if self.store.sessions.holder(&mailbox).is_some() {
                            return Ok(in_use(&slot));
                        }
                        let size: u32 = self.store.deliveries(&mailbox).unwrap_or_default().iter().map(|d| d.message.parts.iter().map(|p| p.1).sum::<u32>()).sum();
                        w.long(size);
                    }
                }
                Outcome::Return(w.done())
            }
            // Logoff [session].
            4 => {
                let t = Self::read_session(r)?;
                if !self.log_off(t) {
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
            // No next message is not an error: SDS's RetrieveEnvelope
            // returns an empty envelope with index 0, which is how a
            // workstation knows it has taken every message (it then logs
            // off; an IndexError stops it with "Nonvalid message index").
            // Asking for one message (whichMsg this) that is not there is.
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
                    if which == 0 {
                        return Ok(abort(INDEX, &[0]));
                    }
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
            // The message stays new: only ChangeMessageStatus and
            // ChangeBodyPartsStatus make it known, as on SDS, so that a
            // workstation that stops half way finds it new again.
            8 => {
                let index = r.long()?;
                let n = r.count(MAX_PARTS)?;
                let parts: Vec<usize> = (0..n).map(|_| r.word().map(usize::from)).collect::<Result<_, _>>()?;
                let sink = r.bulk()?;
                let t = Self::read_session(r)?;
                let Some((_, all)) = self.session_messages(t) else { return Ok(abort(SESSION, &[0])) };
                let Some(d) = all.into_iter().find(|d| d.index == index) else { return Ok(abort(INDEX, &[0])) };
                if parts.iter().any(|&p| p >= d.message.parts.len()) {
                    return Ok(abort(INDEX, &[1]));
                }
                let Ok(data) = self.content(&d.message, &parts) else { return Ok(abort(SERVICE, &[2])) };
                match sink {
                    Bulk::Immediate => sent_whole(data, TRANSFER),
                    Bulk::Null => Outcome::Return(Vec::new()),
                    Bulk::Elsewhere => abort(TRANSFER, &[0]),
                }
            }
            // ChangeMessageStatus [range, changeUserDefinedStatus, newUserDefinedStatus, session].
            // As Delete, it takes a range only when every message of it is
            // there, and otherwise changes none.
            0 => {
                let (low, high) = (r.long()?, r.long()?);
                let (change, status) = (r.bool()?, r.word()?);
                let t = Self::read_session(r)?;
                let Some((m, all)) = self.session_messages(t) else { return Ok(abort(SESSION, &[0])) };
                let Some(range) = whole_range(&all, low, high) else { return Ok(abort(INDEX, &[0])) };
                for i in range {
                    let _ = self.store.set_status(&m, i, change.then_some(status), true);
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
                let n = r.count(MAX_PARTS)?;
                let changes: Vec<(u16, bool)> = (0..n).map(|_| Ok((r.word()?, r.bool()?))).collect::<Result<_, Malformed>>()?;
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
                let Some(range) = whole_range(&all, low, high) else { return Ok(abort(INDEX, &[0])) };
                self.mark_deleted(t, range);
                Outcome::Return(Vec::new())
            }
            _ => Outcome::Reject(Reject::NoSuchProcedure),
        })
    }
}

pub mod backup;
mod clock;
pub mod foreign;
pub mod forward;
pub mod gateway;
pub mod interserver;
pub(crate) mod log;
pub mod moving;
pub mod netmgt;
pub(crate) mod old;
pub(crate) mod report;
pub mod routing;

#[cfg(test)]
mod tests;
