//! Mail interserver (Courier program 126, versions 1 to 3): how Mail
//! Services in one network ask whether another is up, flush a cached
//! site, have another check a mailbox, and forward messages.  As SDS 14
//! GVDS's `MSInterserverImpl` (version 3, arguments by
//! `MSInterserverCourierImpl`) and `MSInterserverBCImpl` (version 2) serve
//! it, and as Services 5.0 and 11.0 serve version 1 (`ReceiveInput`,
//! `MSInterserverImpl`); see docs/audit/mail-interserver.md.
//!
//! Drongo serves QueryUp, SendCacheFlush, RemoteCreateMailbox and
//! ForwardMessage, delivering what another Mail Service forwards to
//! mailboxes here.

use super::super::courier::{Bulk, Incomplete, Malformed, Outcome, Reader, Reject, SpoolFinish, Writer};
use std::sync::Arc;
use super::{gateway, log};
use super::report::{self, Delivered, NonDelivered, Reason};
use super::routing::{Router, Routes};
use super::{Mail, Service};
use crate::chs::{property, Name};
use crate::mail::{old, Body};
use crate::mail::registration;
use crate::mail::rname::RName;
use crate::mail::policy::{Op, Refusal, Running};
use crate::mail::routing::{Destination, Priority, Recipient, Report};
use crate::store::now_unix;
use crate::xns::authentication;

pub const PROGRAM: u32 = 126;
pub const VERSIONS: (u16, u16) = (1, 3);

/// `DoForwardMessage`'s answers: a first name that is not this server, and
/// the policy's refusals, closed and too busy.
pub const NOT_THIS_SERVER: u16 = 10;
pub const REFUSED: u16 = 2;
pub const TOO_BUSY: u16 = 3;
/// Taken; no room now for a message that long; and one longer than is ever
/// taken (`MSPolicy.CheckLengthHint`'s 1 and 2).
pub const ACCEPTED: u16 = 0;
/// What a remote server short of heap answers; Drongo's never is.
pub const HEAP_SHORT: u16 = 21;
/// What went wrong with a message on its way in (the ENABLE clauses of
/// `MSInterserverImpl.DoForwardMessage`): the sender stopped, bad
/// credentials, an expired verifier, a stream that can't be read, and
/// anything else.
pub const STOPPED: u16 = 1;
pub const BAD_CREDENTIALS: u16 = 11;
pub const VERIFIER_EXPIRED: u16 = 12;
pub const DAMAGED: u16 = 20;
pub const TROUBLE: u16 = 30;
pub const NO_ROOM: u16 = 22;
pub const TOO_LONG: u16 = 23;
/// `DoRemoteCreateMailbox`'s answers, `Mailbox.RemoteCreateMailbox`'s
/// (MailboxMgrImpl, Mailbox item 14): the mailbox is made here; refused
/// (the policy, the caller's credentials or session, or an individual
/// whose first two mailbox servers are both other servers); the name is
/// not an individual with mailboxes.  The client (`MSInterserver.
/// RemoteCreateMailbox`) keeps 0 and 1 and takes anything else as 2.
pub const CREATED: u16 = 0;
pub const NOT_CREATED: u16 = 1;
pub const NOT_INDIVIDUAL: u16 = 2;
/// How many of an individual's mailbox servers `MSLookups.Expand` gives
/// `RemoteCreateMailbox` to check.
const MAILBOX_SITES: u16 = 2;

/// A MessageID's length in words (`DescribeMessageID`: ten bytes).
const MESSAGE_ID_WORDS: usize = 5;
/// The most items of version 2's old encoded list (`DescribeOldEncodedList`).
pub(super) const OLD_ENVELOPE_ITEMS: u16 = 500;
/// The old envelope's items used here (`DecodeVariantEnvelope` variant 0).
const OLD_CONTENTS_TYPE: u32 = 2;
const OLD_CONTENTS_SIZE: u32 = 3;
const OLD_ORIGINATOR: u32 = 4;

/// An old encoded list (`DescribeOldEncodedList`): items of a LONG type and
/// a value.
pub(super) fn read_old_envelope(r: &mut Reader) -> Result<Vec<(u32, Vec<u8>)>, Malformed> {
    (0..r.count(OLD_ENVELOPE_ITEMS)?).map(|_| old_item(r)).collect()
}

pub(super) fn old_item(r: &mut Reader) -> Result<(u32, Vec<u8>), Malformed> {
    Ok((r.long()?, r.words()?.iter().flat_map(|w| w.to_be_bytes()).collect()))
}

/// Whether a procedure goes over the Packet Exchange on the mail socket
/// (`MSInterserverImpl.ExpeditedCheck`: QueryUp and SendCacheFlush in
/// every version).
pub fn expedited(version: u16, procedure: u16) -> bool {
    matches!((version, procedure), (1..=3, 0 | 1))
}

/// How ForwardMessage answers in version 1, `ReceiveInput` entry 5's: with
/// nothing once the message is taken, else with an error that says why, as
/// MailTransport's do.
fn answer_in_version_1(code: u16) -> Outcome {
    const AUTHENTICATION: u16 = 0;
    const SERVICE: u16 = 1;
    const TRANSFER: u16 = 2;
    const OTHER: u16 = 3;
    let (error, problem) = match code {
        ACCEPTED => return Outcome::Return(Vec::new()),
        BAD_CREDENTIALS => (AUTHENTICATION, 0),
        VERIFIER_EXPIRED => (AUTHENTICATION, 3),
        TOO_BUSY => (SERVICE, 1),
        REFUSED => (SERVICE, 2),
        HEAP_SHORT | NO_ROOM | TOO_LONG => (SERVICE, 3),
        STOPPED => (TRANSFER, 0),
        _ => (OTHER, 0),
    };
    Outcome::Abort { error, args: Writer::default().word(problem).done() }
}

fn answer_in_a_word(code: u16) -> Outcome {
    Outcome::Return(Writer::default().word(code).done())
}

/// `DoForwardMessage`'s answer for credentials that are refused.
fn refused_credentials(p: authentication::Problem) -> u16 {
    use authentication::Problem::*;
    match p {
        CredentialsInvalid => BAD_CREDENTIALS,
        VerifierExpired => VERIFIER_EXPIRED,
        VerifierInvalid | VerifierReused | CredentialsExpired | InappropriateCredentials => TROUBLE,
    }
}

fn read_message_id(r: &mut Reader) -> Result<Vec<u8>, Malformed> {
    Ok((0..MESSAGE_ID_WORDS).map(|_| r.word()).collect::<Result<Vec<_>, _>>()?.into_iter().flat_map(u16::to_be_bytes).collect())
}

/// What a ForwardMessage call says of the message it brings.
pub(super) struct Arrival {
    pub from: Name,
    pub id: Vec<u8>,
    pub priority: Priority,
    /// Its sender hears of every recipient that can't have it, whatever
    /// each asks (`MSQueueReaderImpl.MakeBad`): so with mail from a Mail
    /// Gateway.
    pub report_all_bad: bool,
}

/// The most bytes of a forwarded message's recipients and envelope, which
/// come before its content.
const MAX_HEAD: u64 = 8 << 20;

/// A message as read from another Mail Service or its Mail Gateway.
#[derive(Debug)]
pub struct Forwarded {
    pub to: Vec<Recipient>,
    pub originator: Option<Name>,
    pub return_to: Option<Name>,
    pub contents_type: u32,
    pub optional: Vec<u8>,
    pub parts: Vec<(u32, Body)>,
}

impl Forwarded {
    /// Who sent it, for the log.
    pub fn sender(&self) -> String {
        self.originator.as_ref().map_or_else(|| "nobody".into(), Name::to_string)
    }
}

/// Read an `SLName`: a tag, a Recipient, then by the tag an RName, a LONG,
/// an enumeration or nothing (`MSQueueImpl` entry 14).  None for one whose
/// name is no Clearinghouse name.
pub(super) fn read_sl_name(r: &mut Reader) -> Result<Option<Recipient>, Malformed> {
    let tag = r.word()?;
    let who = RName::read(r)?.addressee();
    let (id, report) = (r.word()?, Report::from_word(r.word()?));
    match tag {
        0 => {
            super::read_rname(r)?;
        }
        1 => {
            r.long()?;
        }
        2 => {
            r.word()?;
        }
        3 => {}
        _ => return Err(Malformed),
    }
    Ok(who.map(|name| Recipient { name, id, report }))
}

/// What an encoded envelope (MailTransport's [type, value] items,
/// `EncodeVariantEnvelope`) says of the message.
pub(super) struct Envelope {
    pub originator: Option<Name>,
    pub return_to: Option<Name>,
    pub contents_type: u32,
    /// Its table of contents: each body part's type and length.
    pub contents: Vec<(u32, u32)>,
    pub optional: Vec<(u32, Vec<u8>)>,
}

impl Default for Envelope {
    fn default() -> Envelope {
        Envelope { originator: None, return_to: None, contents_type: crate::mail::heading::STANDARD_MESSAGE, contents: Vec::new(), optional: Vec::new() }
    }
}

impl Envelope {
    /// Take an item of type `kind`.
    pub fn take(&mut self, kind: u32, value: &[u16]) -> Result<(), Malformed> {
        let v: Vec<u8> = value.iter().flat_map(|w| w.to_be_bytes()).collect();
        let mut vr = Reader::new(&v);
        match kind {
            4 => {}
            2 => self.contents_type = vr.long()?,
            3 => {
                for _ in 0..vr.count(super::MAX_PARTS)? {
                    self.contents.push((vr.long()?, vr.long()?));
                }
            }
            5 => self.originator = super::read_rname(&mut vr)?,
            super::routing::RETURN_TO => self.return_to = super::read_rname(&mut vr)?,
            _ => self.optional.push((kind, v)),
        }
        Ok(())
    }

    /// Cut the content into body parts as the table of contents says.
    pub fn parts(&self, content: &Body) -> Result<Vec<(u32, Body)>, Malformed> {
        let mut at = 0;
        let cut = |&(t, n): &(u32, u32)| {
            let part = content.slice(at, u64::from(n)).ok_or(Malformed)?;
            at += u64::from(n);
            Ok((t, part))
        };
        self.contents.iter().map(cut).collect()
    }
}

/// Read version 3's stream: `SLName`s up to one whose recipient's name is
/// empty, then the encoded envelope, then the content, which the
/// envelope's table of contents cuts into body parts.
fn read_forwarded(data: &Body) -> Result<Forwarded, Malformed> {
    let head = data.slice(0, data.len().min(MAX_HEAD)).and_then(|h| h.read().ok()).ok_or(Malformed)?;
    let r = &mut Reader::new(&head);
    let mut names = Vec::new();
    loop {
        match read_sl_name(r)? {
            Some(n) if n.name == Name::default() => break,
            Some(n) => names.push(n),
            None => {}
        }
        if names.len() > crate::mail::MAX_MAILBOXES {
            return Err(Malformed);
        }
    }
    let mut envelope = Envelope::default();
    for _ in 0..r.count(super::MAX_ITEMS)? {
        envelope.take(r.long()?, &r.words()?)?;
    }
    let start = (head.len() - r.rest().len()) as u64;
    let content = data.slice(start, data.len() - start).ok_or(Malformed)?;
    // What another Mail Service tells this one is no body parts.
    if envelope.contents_type == registration::MAILBOX_UPDATE && envelope.contents.is_empty() {
        envelope.contents.push((0, content.len().try_into().map_err(|_| Malformed)?));
    }
    let parts = envelope.parts(&content)?;
    Ok(Forwarded { to: names, originator: envelope.originator, return_to: envelope.return_to, contents_type: envelope.contents_type, optional: super::sequence(&envelope.optional), parts })
}

/// Read version 2's stream (`MSInterserverBC`'s `SendData` and `CopyData`):
/// the recipients' plain names in segments, each after its length in bytes
/// (`Stream`'s putWord, 16 bits) and a length of 0 after the last; the old
/// envelope; the content as MailTransport 4 posts it
/// (`OldEnvelopeAndContentsToNew`).
fn read_forwarded_old(data: &Body) -> Result<Forwarded, Malformed> {
    let data = data.read().map_err(|_| Malformed)?;
    let mut rest = data.as_slice();
    let mut serialized = Vec::new();
    loop {
        let (n, after) = rest.split_first_chunk::<2>().ok_or(Malformed)?;
        let n = usize::from(u16::from_be_bytes(*n));
        if n == 0 {
            rest = after;
            break;
        }
        let (segment, after) = after.split_at_checked(n).ok_or(Malformed)?;
        serialized.extend_from_slice(segment);
        rest = after;
    }
    let mut names = Vec::new();
    let nr = &mut Reader::new(&serialized);
    while !nr.rest().is_empty() {
        if names.len() >= crate::mail::MAX_MAILBOXES {
            return Err(Malformed);
        }
        names.push(old_recipient(nr, names.len())?);
    }
    let r = &mut Reader::new(rest);
    let envelope = read_old_envelope(r)?;
    from_old(names, &envelope, r.rest())
}

/// The recipient after `before` others, as the old form names one: by the
/// name alone.
pub(super) fn old_recipient(r: &mut Reader, before: usize) -> Result<Recipient, Malformed> {
    Ok(Recipient { name: Name::read(r)?, id: before as u16, report: Report::NonDelivery })
}

/// How long an old envelope says the content after it is.
pub(super) fn old_size(envelope: &[(u32, Vec<u8>)]) -> Result<u32, Malformed> {
    envelope.iter().find(|(kind, _)| *kind == OLD_CONTENTS_SIZE).map_or(Err(Malformed), |(_, v)| Reader::new(v).long())
}

/// A message in the old form as a new one (`OldEnvelopeAndContentsToNew`).
pub(super) fn from_old(to: Vec<Recipient>, envelope: &[(u32, Vec<u8>)], content: &[u8]) -> Result<Forwarded, Malformed> {
    let (mut originator, mut return_to, mut contents_type) = (Name::default(), None, old::OLD_STANDARD_MESSAGE);
    let mut optional = Vec::new();
    for (kind, v) in envelope {
        let mut vr = Reader::new(v);
        let kind = *kind;
        match kind {
            OLD_CONTENTS_TYPE => contents_type = vr.long()?,
            OLD_ORIGINATOR => originator = Name::read(&mut vr)?,
            super::routing::RETURN_TO => return_to = Some(Name::read(&mut vr)?),
            super::POSTMARK => optional.push((kind, super::as_rname(v))),
            super::MESSAGE_ID => optional.push((kind, v.clone())),
            gateway::SERVED => optional.push((kind, gateway::served_from_old(v)?)),
            report::ITEM => optional.push((kind, report::from_problem(&mut vr)?)),
            _ => {}
        }
    }
    // `FillInNewEnvelopeFields`: a problem makes the message a report;
    // any other lets its contents come back whole.
    let is_report = optional.iter().any(|(kind, _)| *kind == report::ITEM);
    if !is_report {
        optional.push((report::TRANSPORT_OPTIONS, Writer::default().bool(true).bool(true).done()));
    }
    let contents_type = old::new_contents_type(contents_type);
    let parts = if contents_type == crate::mail::heading::STANDARD_MESSAGE {
        old::to_new(content, &originator.to_string(), &format!("{:x}", crate::store::now_unix()), if is_report { "Undeliverable Mail" } else { "" })?.into_iter().map(|(t, b)| (t, b.into())).collect()
    } else {
        vec![(old::WHOLE_CONTENTS, content.to_vec().into())]
    };
    Ok(Forwarded { to, originator: Some(originator), return_to, contents_type: if is_report { crate::mail::heading::REPORT } else { contents_type }, optional: super::sequence(&optional), parts })
}

fn send(router: &Router, f: &Forwarded, routes: Routes) -> Result<(), u16> {
    let mail = Mail { originator: f.originator.as_ref(), return_to: f.return_to.as_ref(), contents_type: f.contents_type, optional: &f.optional, parts: &f.parts };
    router.send_routed(mail, routes).map(|_| ()).map_err(|e| if e.is_full() { NO_ROOM } else { TROUBLE })
}

impl Service {
    /// Whether `n` names this Mail Service (`XName.Equivalent` with the
    /// server's name, or its alias).
    pub(super) fn is_this_server(&self, n: &Name) -> bool {
        let db = &self.dir.db;
        let full = db.complete(n);
        full.same(&self.dir.server) || db.distinguished(&full).is_some_and(|d| d.same(&self.dir.server))
    }

    pub fn call_interserver(self: &Arc<Self>, version: u16, procedure: u16, args: &[u8]) -> Outcome {
        // ValidProcedureNumber: 0-3 in version 3, 0-2 before.
        let (low, high) = VERSIONS;
        if !(low..=high).contains(&version) {
            return Outcome::Reject(Reject::NoSuchVersion { low, high });
        }
        let r = &mut Reader::new(args);
        let result = match (version, procedure) {
            (_, 0) => self.query_up(r, version),
            (3, 1) => Name::read(r).map(|_| Outcome::Return(Writer::default().word(0).done())),
            (1 | 2, 1) => Name::read(r).map(|_| Outcome::Return(Vec::new())),
            (3, 2) => self.forward3(r),
            (1 | 2, 2) => self.forward2(r, version),
            (3, 3) => self.remote_create_mailbox(r),
            _ => return Outcome::Reject(Reject::NoSuchProcedure),
        };
        result.unwrap_or(Outcome::Reject(Reject::InvalidArguments))
    }

    /// Start taking a forwarded message, or `DoForwardMessage`'s answer
    /// when the policy refuses it.
    fn take_forwarded(&self) -> Result<Running, u16> {
        self.store.policy.begin(Op::ServerInput).map_err(|why| match why {
            Refusal::Busy => TOO_BUSY,
            Refusal::Closed => REFUSED,
        })
    }

    /// QueryUp: version 3 [server, asker, BOOLEAN], version 2 `[server]`, version
    /// 1 none;
    /// TRUE when the server named is this one and it could take forwarded
    /// mail now (`DoQueryUp`).
    fn query_up(&self, r: &mut Reader, version: u16) -> Result<Outcome, Malformed> {
        let server = if version == 1 { self.dir.server.clone() } else { Name::read(r)? };
        if version == 3 {
            Name::read(r)?;
            r.bool()?;
        }
        Ok(Outcome::Return(Writer::default().bool(self.is_this_server(&server) && self.store.policy.would_allow(Op::ServerInput).is_ok()).done()))
    }

    /// ForwardMessage, version 3: [server, SLInfo, AuthPair, source]
    /// (`DescribeForwardArgs`; SLInfo by `DescribeSLInfo`: [Name, LONG
    /// length hint, Postmark [RName, Time], MessageID (five words,
    /// MailTransportCourier item 5), CARDINAL, enumeration, BOOLEAN]).
    /// `DoForwardMessage`: a first name that is not this server is 10, a
    /// length hint past what the service takes 23, otherwise 0 once the
    /// stream is in: the forwarded recipients (`SLName`s up to an empty
    /// one), the message's encoded envelope and its content as posted
    /// (`ReceiveForwardedMsg`, `CopyStream`), delivered here.
    fn forward3(self: &Arc<Self>, r: &mut Reader) -> Result<Outcome, Malformed> {
        let running = self.take_forwarded();
        let server = Name::read(r)?;
        let from = Name::read(r)?;
        let hint = r.long()?;
        super::read_rname(r)?;
        r.long()?;
        let id = read_message_id(r)?;
        r.word()?;
        let priority = Priority::from_word(r.word()?);
        let report_all_bad = r.bool()?;
        let arrival = Arrival { from, id, priority, report_all_bad };
        let caller = self.credentials(r)?;
        let source = r.bulk()?;
        let answer = answer_in_a_word;
        let running = match running {
            Ok(r) => r,
            Err(c) => return Ok(answer(c)),
        };
        if !self.is_this_server(&server) {
            return Ok(answer(NOT_THIS_SERVER));
        }
        if u64::from(hint) > crate::mail::MAX_MESSAGE {
            return Ok(answer(TOO_LONG));
        }
        if let Err(p) = caller {
            return Ok(answer(refused_credentials(p)));
        }
        if source != Bulk::Immediate {
            return Ok(answer(TROUBLE));
        }
        Ok(self.finish_forwarded(running, arrival, Service::accept_forwarded, answer))
    }

    /// Take a message another Mail Service forwarded, from its stream as
    /// `read` reads it: `DoForwardMessage`'s answer when it can't be had.
    fn take(&self, arrival: &Arrival, data: &Body, read: fn(&Body) -> Result<Forwarded, Malformed>) -> Result<(), u16> {
        let mut f = read(data).map_err(|Malformed| {
            self.store.log.write(|| log::illegal(&arrival.from));
            DAMAGED
        })?;
        self.store.log.write(|| log::received(&arrival.id, &arrival.from, f.parts.iter().map(|p| p.1.len()).sum(), arrival.priority));
        if f.contents_type == registration::MAILBOX_UPDATE && !f.to.is_empty() && f.to.iter().all(|n| self.is_this_server(&n.name)) {
            let mut content = Vec::new();
            for (_, b) in f.parts {
                content.extend(b.read().map_err(|_| TROUBLE)?);
            }
            return self.mailbox_moved(&content).map_err(|Malformed| DAMAGED);
        }
        if arrival.report_all_bad {
            for r in f.to.iter_mut().filter(|r| r.report == Report::Never) {
                r.report = Report::NonDelivery;
            }
        }
        self.deliver_forwarded(arrival, &f)
    }

    /// Take version 3's stream.
    pub(super) fn accept_forwarded(&self, arrival: &Arrival, data: &Body) -> Result<(), u16> {
        self.take(arrival, data, read_forwarded)
    }

    /// Take version 2's stream.
    pub(super) fn accept_forwarded_old(&self, arrival: &Arrival, data: &Body) -> Result<(), u16> {
        self.take(arrival, data, read_forwarded_old)
    }

    /// Take a ForwardMessage's stream once it is all there.
    fn finish_forwarded(self: &Arc<Self>, running: Running, arrival: Arrival, accept: fn(&Service, &Arrival, &Body) -> Result<(), u16>, answer: fn(u16) -> Outcome) -> Outcome {
        let answer = move |taken: Result<(), u16>| answer(taken.err().unwrap_or(ACCEPTED));
        let Ok(spool) = self.store.receive() else { return answer(Err(NO_ROOM)) };
        let me = self.clone();
        SpoolFinish::outcome(spool, move |got| {
            let _running = running;
            answer(match got {
                Ok(data) if data.len() > crate::mail::MAX_MESSAGE + MAX_HEAD => Err(TOO_LONG),
                Ok(data) => accept(&me, &arrival, &data.into()),
                Err(Incomplete::Aborted) => Err(STOPPED),
                Err(Incomplete::DiskFull) => Err(NO_ROOM),
            })
        })
    }

    /// Deliver a forwarded message, its sender hearing of the recipients
    /// that can't have it.  One whose mailbox has moved to another server
    /// is sent on there, unless it has come round here before.
    fn deliver_forwarded(&self, arrival: &Arrival, f: &Forwarded) -> Result<(), u16> {
        let router = self.router();
        let mut routes = router.routes(f.return_to.as_ref(), &f.to);
        for d in std::mem::take(&mut routes.to) {
            let Destination::Elsewhere { to, .. } = &d else {
                routes.to.push(d);
                continue;
            };
            // The other server could not reach the first: the second
            // mailbox, here, takes it.
            let mailbox = to.name.to_string();
            if self.store.has_mailbox(&mailbox) {
                if to.report == Report::All {
                    routes.good.push(Delivered { recipient: to.clone(), at: now_unix() });
                }
                routes.to.push(Destination::Mailbox(mailbox));
            } else if self.store.relay(&arrival.from, &to.name, arrival.id.clone()) {
                routes.to.push(d);
            } else if to.report != Report::Never {
                routes.bad.push(NonDelivered { recipient: to.clone(), reason: Reason::NoMailbox });
            }
        }
        send(&router, f, routes)
    }

    /// Take a message another gateway sent this one, in its old form.  Its
    /// recipients are routed as those of mail posted here: one whose
    /// mailbox is on another Mail Service is sent on there.
    pub(super) fn take_from_gateway(&self, to: Vec<Recipient>, envelope: &[(u32, Vec<u8>)], content: &[u8]) -> Result<(), u16> {
        let f = from_old(to, envelope, content).map_err(|Malformed| DAMAGED)?;
        let router = self.router();
        let routes = router.routes(f.return_to.as_ref().or(f.originator.as_ref()), &f.to);
        send(&router, &f, routes)
    }

    /// ForwardMessage, version 2 (`MSInterserverBC.DescribeArguments`
    /// 0x22): [AuthPair, sender's server, server, LONG length hint,
    /// postmark server, LONG postmark time, MessageID (five words), an
    /// old encoded list (SEQUENCE of [LONG type, SEQUENCE OF UNSPECIFIED],
    /// at most 500, `DescribeOldEncodedList`), source].  `DoForwardMessage`
    /// answers 10 when the second name is not this server and 23 for a
    /// length hint past the limit, as version 3 does, and otherwise takes
    /// the stream (`accept_forwarded_old`).  Version 1 (`MailCourierImpl`
    /// entry 17) has no server's name and no length hint among them, and
    /// answers as `answer_in_version_1` does.
    fn forward2(self: &Arc<Self>, r: &mut Reader, version: u16) -> Result<Outcome, Malformed> {
        let running = self.take_forwarded();
        let caller = self.credentials(r)?;
        let from = Name::read(r)?;
        let (server, hint) = if version == 1 { (self.dir.server.clone(), 0) } else { (Name::read(r)?, r.long()?) };
        Name::read(r)?;
        r.long()?;
        let id = read_message_id(r)?;
        read_old_envelope(r)?;
        // Version 2 has no priority to say.
        let arrival = Arrival { from, id, priority: Priority::Unspecified, report_all_bad: false };
        let source = r.bulk()?;
        let answer = if version == 1 { answer_in_version_1 } else { answer_in_a_word };
        let running = match running {
            Ok(r) => r,
            Err(c) => return Ok(answer(c)),
        };
        if !self.is_this_server(&server) {
            return Ok(answer(NOT_THIS_SERVER));
        }
        if u64::from(hint) > crate::mail::MAX_MESSAGE {
            return Ok(answer(TOO_LONG));
        }
        if let Err(p) = caller {
            return Ok(answer(refused_credentials(p)));
        }
        if source != Bulk::Immediate {
            return Ok(answer(TROUBLE));
        }
        Ok(self.finish_forwarded(running, arrival, Service::accept_forwarded_old, answer))
    }

    /// RemoteCreateMailbox [name, NetworkAddress, AuthPair]
    /// (`DoRemoteCreateMailbox` opens a mail session with the caller's
    /// AuthPair, then calls `Mailbox.RemoteCreateMailbox`): an individual
    /// whose first or second mailbox server is this one gets its mailbox
    /// here (0); one whose mailboxes are elsewhere is 1, as is a caller
    /// whose credentials fail; a name that is not an individual with
    /// mailboxes (a group, an unknown name) is 2.
    fn remote_create_mailbox(&self, r: &mut Reader) -> Result<Outcome, Malformed> {
        let name = Name::read(r)?;
        // The Clearinghouse the caller recorded the mailbox with, which SDS
        // asks; this server asks its own.
        for _ in 0..6 {
            r.word()?;
        }
        let caller = self.credentials(r)?;
        let answer = |c: u16| Ok(Outcome::Return(Writer::default().word(c).done()));
        let Ok(_running) = self.store.policy.begin(Op::ServerInput) else { return answer(NOT_CREATED) };
        if caller.is_err() {
            return answer(NOT_CREATED);
        }
        let db = &self.dir.db;
        let Ok((user, item)) = db.retrieve_item(&db.complete(&name), property::MAILBOXES) else { return answer(NOT_INDIVIDUAL) };
        let bytes: Vec<u8> = item.iter().flat_map(|w| w.to_be_bytes()).collect();
        let mut v = Reader::new(&bytes);
        let here = v.long().and_then(|_| v.word()).map(|n| (0..n.min(MAILBOX_SITES)).filter_map(|_| Name::read(&mut v).ok()).any(|s| self.is_this_server(&s))).unwrap_or(false);
        if !here {
            return answer(NOT_CREATED);
        }
        let user = user.to_string();
        if !self.store.has_mailbox(&user) && self.store.add_mailbox(&user).is_err() {
            return answer(NOT_CREATED);
        }
        answer(CREATED)
    }
}
