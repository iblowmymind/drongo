//! MailTransport versions 1 to 4 and Inbasket version 1: the mail protocols
//! of clients before Services 10 (Interlisp's Lafite, ViewPoint 1).  SDS 14
//! GVDS serves 4 and 1 beside 5 and 2 (`MTBCImpl`, `InbasketOldCourierImpl`,
//! `InbasketOldServerImpl`), and Services 11.0 MailTransport 1 to 4; so does
//! Drongo, converting messages with
//! `crate::mail::old`.  Layouts: Lafite's COURIERPROGRAM definitions and
//! the SDS describers.

use super::*;
use crate::mail::old;
use crate::mail::routing::optional_item;
use crate::mail::sessions::{NoSuchPosition, Seen, INBASKET_IDLE};

/// Inbasket 1's remote errors.
mod inbasket1 {
    pub const ACCESS: u16 = 0;
    pub const AUTHENTICATION: u16 = 1;
    pub const CONTENTS_TYPE_MISMATCH: u16 = 3;
    pub const INVALID_INDEX: u16 = 4;
    pub const SESSION: u16 = 5;
    pub const SERVICE: u16 = 6;
    pub const TRANSFER: u16 = 7;
}

/// The most recipients, and the most envelope items, a post may have
/// (`MTBCImpl`).
const MAX_SEQUENCE: u16 = 500;

/// The disposition of MailTransport 4's procedure 3 that leaves the message
/// in the mailbox.
const KEEP: u16 = 2;

/// What Inbasket 1's Retrieve asks for when any contents type will do.
const ANY_CONTENTS: u32 = u32::MAX;

/// Inbasket 1's AccessProblem.
mod access {
    pub const INSUFFICIENT: u16 = 0;
    pub const IN_USE: u16 = 2;
    pub const NO_SUCH_RECIPIENT: u16 = 3;
}

/// Old InvalidNameReason for a new one (`MapNewToOldReason`): no mailbox
/// is "no such recipient", lists not allowed is 6.
fn old_reason(why: Invalid) -> u16 {
    match why {
        Invalid::NoSuchRecipient | Invalid::NoMailbox => 0,
        Invalid::IllegalName => 2,
        Invalid::NoDLsAllowed => 6,
        Invalid::ReportNotAllowed => 4,
    }
}

/// A message's status as Inbasket 1 says it (`ConvertToOldStatus`): the
/// received mark (user status bit 0x4000) first, then known, else new.
const RECEIVED_BIT: u16 = 0x4000;
/// The user status bit of a message an old client deleted without having
/// been given all of it: it stays for newer clients, and version 1
/// sessions no longer see it (`DeleteIt`, `SetInvisibleStatus`).
const INVISIBLE_BIT: u16 = 0x8000;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OldStatus {
    New = 0,
    Known = 1,
    Received = 2,
}

impl OldStatus {
    fn of(d: &Delivery) -> OldStatus {
        if d.user_status & RECEIVED_BIT != 0 {
            OldStatus::Received
        } else if d.known {
            OldStatus::Known
        } else {
            OldStatus::New
        }
    }

    fn read(r: &mut Reader) -> Result<OldStatus, Malformed> {
        Ok(match r.word()? {
            0 => OldStatus::New,
            1 => OldStatus::Known,
            2 => OldStatus::Received,
            _ => return Err(Malformed),
        })
    }
}

/// An old envelope item.
fn old_item(w: &mut Writer, kind: u32, value: &[u8]) {
    item(w, kind, value);
}

/// The contents type an old client is told (`NewToOldTransportEnvelope`): a
/// report's is that of the message it is about, as its contents are.
pub(super) fn contents_type(m: &crate::mail::Message) -> u32 {
    if m.contents_type != crate::mail::heading::REPORT {
        return m.contents_type;
    }
    let report = optional_item(&m.optional, report::ITEM).unwrap_or_default();
    report::Report::read(&report).and_then(|r| Reader::new(&optional_item(r.original, 2)?).long().ok()).unwrap_or(crate::mail::heading::STANDARD_MESSAGE)
}

/// The old transport envelope (`NewListToOldEnvelope`): postmark, message
/// ID, contents type, contents size, originator, for a report of failures
/// its TransportProblem, and the name it returns to.
pub(super) fn envelope(server: &Name, m: &crate::mail::Message, size: usize) -> Vec<u8> {
    let mut items = old_items(&envelope_items(server, m), contents_type(m));
    for (kind, v) in &mut items {
        if *kind == 3 {
            *v = Writer::default().long(size as u32).done();
        }
    }
    let report = optional_item(&m.optional, report::ITEM).filter(|_| m.contents_type == crate::mail::heading::REPORT);
    items.extend(report.as_deref().and_then(report::Report::read).and_then(|r| problem(&r)).map(|p| (6, p)));
    items.extend(routing::return_to(m).map(|n| {
        let mut w = Writer::default();
        n.write(&mut w);
        (routing::RETURN_TO, w.done())
    }));
    sequence(&items)
}

/// The items an old envelope has of a new one's, with its contents type as
/// given (`FillInCommonEnvelopeFields`): names in a postmark or of a sender
/// are Clearinghouse names, a gateway's made into one.
fn old_items(new: &[(u32, Vec<u8>)], contents_type: u32) -> Vec<(u32, Vec<u8>)> {
    let value = |kind: u32| new.iter().find(|(k, _)| *k == kind).map(|(_, v)| v.clone());
    let plain = |v: Vec<u8>| {
        let mut r = Reader::new(&v);
        let mut w = Writer::default();
        RName::read(&mut r).ok()?.to_name().write(&mut w);
        Some(w.bytes(r.rest()).done())
    };
    let items = [
        (0, value(0).and_then(plain)),
        (1, value(1)),
        (2, Some(Writer::default().long(old::old_contents_type(contents_type)).done())),
        (3, value(4)),
        (4, value(5).and_then(plain)),
    ];
    items.into_iter().filter_map(|(kind, v)| Some((kind, v?))).collect()
}

/// The TransportProblem of a report of failures (`ConvertReportToProblem`):
/// the recipients without the message, each after its reason, then the
/// message's own old envelope.
fn problem(report: &report::Report) -> Option<Vec<u8>> {
    let failed = report.failed();
    if failed.is_empty() {
        return None;
    }
    let mut w = Writer::default();
    w.word(failed.len() as u16);
    for f in &failed {
        w.word(report::old_reason(f.reason));
        f.who.to_name().write(&mut w);
    }
    let original = crate::mail::routing::items(report.original);
    let contents_type = optional_item(report.original, 2).and_then(|v| Reader::new(&v).long().ok()).unwrap_or(crate::mail::heading::STANDARD_MESSAGE);
    w.bytes(&sequence(&old_items(&original, contents_type)));
    Some(w.done())
}

/// The messages a version 1 session may see (`MakeMapEnumProc`).
fn visible(all: &[Delivery]) -> impl Iterator<Item = u32> + '_ {
    all.iter().filter(|d| d.user_status & INVISIBLE_BIT == 0).map(|d| d.index)
}

/// A message's body parts as an old client or Mail Service takes them; a
/// message that is not a standard one
/// goes as it is.
pub(super) fn content(db: &crate::chs::Database, m: &crate::mail::Message, parts: Vec<Vec<u8>>) -> old::OldForm {
    if contents_type(m) != crate::mail::heading::STANDARD_MESSAGE {
        return old::OldForm { file: parts.concat(), attributes: Vec::new(), whole: true };
    }
    let parts: Vec<(u32, Vec<u8>)> = m.parts.iter().map(|p| p.0).zip(parts).collect();
    let report = (m.contents_type == crate::mail::heading::REPORT).then(|| optional_item(&m.optional, report::ITEM)).flatten();
    old::to_old(&old::NewMessage { parts: &parts, originator: &m.originator, report: report.as_deref(), owners: &|list| routing::owners(db, list) })
}

/// A report of deliveries, which an old Mail Service has no form for: it
/// is not sent to one (`MSInterserverBCImpl.CheckForDeliveryReport`).
pub(super) fn reports_deliveries(m: &crate::mail::Message) -> bool {
    let report = optional_item(&m.optional, report::ITEM).filter(|_| m.contents_type == crate::mail::heading::REPORT);
    report.as_deref().and_then(report::Report::read).is_some_and(|r| matches!(r.about(), Ok(report::About::Recipients { delivered: 1.., .. })))
}

impl Service {
    /// The message as an old client sees it.
    fn old_content(&self, d: &Delivery) -> old::OldForm {
        let parts = (0..d.message.parts.len()).map(|n| self.store.part(&d.message, n).unwrap_or_default()).collect();
        content(&self.dir.db, &d.message, parts)
    }

    /// The Inbasket 1 envelope: the message's status (item 1000).
    fn inbasket_envelope(d: &Delivery) -> Vec<u8> {
        let mut w = Writer::default();
        w.word(1);
        old_item(&mut w, 1000, &Writer::default().word(OldStatus::of(d) as u16).done());
        w.done()
    }

    /// Take a retrieval session from one of `from` to `to`, or
    /// SessionError's problem: no such session (0), wrongState (1).
    fn step(&self, t: u32, from: &[Step], to: Step) -> Result<(), u16> {
        let stepped = self.store.sessions.with(t, |s| match s {
            Session::Retrieve { step, .. } if from.contains(step) => {
                *step = to;
                Some(true)
            }
            Session::Retrieve { .. } => Some(false),
            Session::Post(_) | Session::Inbasket { .. } | Session::OldInbasket { .. } => None,
        });
        match stepped {
            Some(true) => Ok(()),
            Some(false) => Err(1),
            None => Err(0),
        }
    }

    /// MailTransport before version 5.  1 to 3 are version 4 with less in
    /// ServerPoll and Post (Services 11.0's `MailCourierImpl`).
    pub(super) fn transport4(self: &Arc<Self>, version: u16, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
        use transport::*;
        Ok(match procedure {
            // ServerPoll [credentials, verifier] -> [willingness, addresses,
            // verifier, name]: version 4's one willingness is 11 less the
            // fourth of version 5's, 10 when there are fewer than three
            // (`ConvertToOldRes`).  Before version 3 there is no verifier,
            // neither way, and no name.
            0 => {
                if version >= 3 {
                    Self::claim(r)?;
                }
                if !self.takes_posts() {
                    return Ok(refused(SERVICE, Refusal::Busy));
                }
                let willingness = 11 - WILLINGNESS.min(10);
                let mut w = Writer::default();
                w.word(willingness).word(1).bytes(&self.dir.address.bytes());
                if version >= 3 {
                    w.word(0);
                    self.dir.server.write(&mut w);
                }
                Outcome::Return(w.done())
            }
            // Post [credentials, verifier, recipients, postIfInvalidNames,
            // allowDLRecipients, contentsType, envelope, content] ->
            // [invalidNames, messageID].  Before version 3 a name, which
            // Services 11.0 passes over, stands before postIfInvalidNames,
            // lists are always allowed and there is no envelope; before
            // version 4 no message ID comes back.
            1 => {
                let running = match self.store.policy.begin(Op::ClientInput) {
                    Ok(r) => r,
                    Err(why) => return Ok(refused(SERVICE, why)),
                };
                let who = self.credentials(r)?;
                let n = r.count(MAX_SEQUENCE)?;
                let recipients: Vec<Name> = (0..n).map(|_| Name::read(r)).collect::<Result<_, _>>()?;
                if version < 3 {
                    Name::read(r)?;
                }
                let post_anyway = r.bool()?;
                let lists = version < 3 || r.bool()?;
                let contents_type = old::new_contents_type(r.long()?);
                let mut optional = Writer::default();
                let k = if version < 3 { 0 } else { r.count(MAX_SEQUENCE)? };
                optional.word(k);
                for _ in 0..k {
                    optional.long(r.long()?).words(&r.words()?);
                }
                let optional = optional.done();
                let source = r.bulk()?;
                let who = match who {
                    Ok(n) => n,
                    Err(p) => return Ok(abort(AUTHENTICATION, &[p as u16])),
                };
                let mut to = Vec::new();
                let mut invalid = Writer::default();
                let mut count = 0u16;
                for (id, name) in (0..).zip(recipients) {
                    let r = Recipient { name, id, report: Report::NonDelivery };
                    if let Some(why) = self.router().refusal(&who, &r, lists) {
                        invalid.word(old_reason(why));
                        r.name.write(&mut invalid);
                        count += 1;
                    } else {
                        to.push(r);
                    }
                }
                let mut list = Writer::default();
                list.word(count).bytes(&invalid.done());
                let list = list.done();
                if count > 0 && !post_anyway {
                    return Ok(Outcome::Abort { error: INVALID_RECIPIENTS, args: list });
                }
                if to.is_empty() || !routing::options_allowed(&optional) {
                    return Ok(abort(OTHER, &[MALFORMED]));
                }
                let me = self.clone();
                let post = move |data: Vec<u8>| -> Outcome {
                    let _running = running;
                    let poster = who.to_string();
                    let parts: Vec<(u32, crate::mail::Body)> = if contents_type == crate::mail::heading::STANDARD_MESSAGE {
                        // The unique string is the date and time, as a workstation
                        // writes its own; it shows it in a reply.
                        let now = crate::time::DateTime::from_unix(crate::store::now_unix() + me.dir.clock_offset);
                        match old::to_new(&data, &poster, &crate::exec::format::date(now, crate::time::HostZone::GMT), "") {
                            Ok(p) => p.into_iter().map(|(t, b)| (t, b.into())).collect(),
                            Err(Malformed) => return abort(TRANSFER, &[0]),
                        }
                    } else {
                        vec![(old::WHOLE_CONTENTS, data.into())]
                    };
                    match me.router().post(Mail { originator: Some(&who), return_to: Some(&who), contents_type, optional: &optional, parts: &parts }, &to) {
                        Ok(id) => {
                            let mut w = Writer::default();
                            w.bytes(&list);
                            if version >= 4 {
                                for x in message_id(&me.dir.server, id) {
                                    w.word(x);
                                }
                            }
                            Outcome::Return(w.done())
                        }
                        Err(_) => abort(SERVICE, &[3]),
                    }
                };
                match source {
                    Bulk::Immediate => Finish::outcome(move |got| match got {
                        Ok(d) => post(d),
                        Err(_) => abort(TRANSFER, &[0]),
                    }),
                    Bulk::Null => post(Vec::new()),
                    Bulk::Elsewhere => abort(OTHER, &[0]),
                }
            }
            // BeginRetrieval / MailPoll [credentials, verifier, deliverySlot].
            2 | 7 => {
                let running = match self.store.policy.begin(if procedure == 7 { Op::SlotPoll } else { Op::Delivery }) {
                    Ok(r) => r,
                    Err(why) => return Ok(refused(SERVICE, why)),
                };
                let claim = Self::claim(r)?;
                let slot = Name::read(r)?;
                if procedure == 7 {
                    // [mailPresent, TRUE] (`ConvertToOldRes`); as version
                    // 5, only whether the slot is here.
                    let mailbox = match self.slot(&slot) {
                        Ok((_, m)) => m,
                        Err(p) => return Ok(abort(ACCESS, &[p])),
                    };
                    return Ok(Outcome::Return(Writer::default().bool(self.state(&mailbox).1 > 0).bool(true).done()));
                }
                let who = match self.caller(&claim) {
                    Ok(n) => n,
                    Err(p) => return Ok(abort(AUTHENTICATION, &[p as u16])),
                };
                self.begin_retrieval(&slot, who, running)
            }
            // RetrieveEnvelope [session] -> [empty, old envelope].
            5 => {
                let t = Self::read_session(r)?;
                if let Err(p) = self.step(t, &[Step::Ready], Step::Envelope) {
                    return Ok(abort(SESSION, &[p]));
                }
                let Some(next) = self.next_to_retrieve(t) else { return Ok(abort(SESSION, &[0])) };
                let mut w = Writer::default();
                match next {
                    None => {
                        w.bool(true).word(0);
                    }
                    Some(d) => {
                        let size = self.old_content(&d).file.len();
                        w.bool(false).bytes(&envelope(&self.dir.server, &d.message, size));
                    }
                }
                Outcome::Return(w.done())
            }
            // RetrieveContent [session, content]: the message as an old
            // client reads it.
            4 => {
                let t = Self::read_session(r)?;
                let sink = r.bulk()?;
                let d = match self.step(t, &[Step::Envelope], Step::Content).and_then(|()| self.being_retrieved(t)) {
                    Ok(d) => d,
                    Err(p) => return Ok(abort(SESSION, &[p])),
                };
                let data = d.map(|d| self.old_content(&d).file).unwrap_or_default();
                match sink {
                    Bulk::Immediate => Outcome::ReturnWithBulk { bulk: data, results: Vec::new() },
                    Bulk::Null => Outcome::Return(Vec::new()),
                    Bulk::Elsewhere => abort(OTHER, &[0]),
                }
            }
            // [session, disposition]: what is to become of the message
            // retrieved.  It stays for KEEP (version 5's AbortRetrieval),
            // and else leaves when the next is asked for or the session ends.
            3 => {
                let t = Self::read_session(r)?;
                let keep = r.word()? == KEEP;
                if let Err(p) = self.step(t, &[Step::Envelope, Step::Content], Step::Ready) {
                    return Ok(abort(SESSION, &[p]));
                }
                if keep {
                    self.abort_retrieval(t);
                }
                Outcome::Return(Vec::new())
            }
            // EndRetrieval [session].
            6 => {
                let t = Self::read_session(r)?;
                if !self.end_retrieval(t) {
                    return Ok(abort(SESSION, &[0]));
                }
                Outcome::Return(Vec::new())
            }
            _ => Outcome::Reject(Reject::NoSuchProcedure),
        })
    }

    /// The mailbox of a version 1 session, and what the session sees there.
    fn session1(&self, r: &mut Reader) -> Result<Option<(u32, String, Seen)>, Malformed> {
        let t = Self::read_session(r)?;
        Ok(self.in_old_inbasket(t, |mailbox, seen| (t, mailbox.clone(), seen.clone())))
    }

    fn in_old_inbasket<T>(&self, t: u32, f: impl FnOnce(&String, &mut Seen) -> T) -> Option<T> {
        self.store.sessions.with(t, |s| match s {
            Session::OldInbasket { mailbox, seen } => Some(f(mailbox, seen)),
            Session::Post(_) | Session::Retrieve { .. } | Session::Inbasket { .. } => None,
        })
    }

    /// The messages at `positions`, each with its position; one that has
    /// left the mailbox since is passed over.
    fn at(&self, mailbox: &str, positions: &[(u16, u32)]) -> Vec<(u16, Delivery)> {
        let all = self.store.deliveries(mailbox).unwrap_or_default();
        all.into_iter().filter_map(|d| positions.iter().find(|p| p.1 == d.index).map(|p| (p.0, d))).collect()
    }

    fn range(r: &mut Reader) -> Result<(u16, u16), Malformed> {
        Ok((r.word()?, r.word()?))
    }

    /// The old Inbasket state: last index, new count (SDS always says 0),
    /// is primary, primary is up.
    fn old_state(last: u16) -> Vec<u8> {
        Writer::default().word(last).word(0).bool(true).bool(true).done()
    }

    pub(super) fn inbasket1(self: &Arc<Self>, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
        use inbasket1::*;
        let op = match procedure {
            0 | 1 | 3 => Some(Op::Misc),
            2 => Some(Op::Listing),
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
            // Logon [credentials, verifier, name, cacheVerifier, ignored]
            // -> [session, cacheStatus]; MailPoll [credentials, verifier,
            // name] -> state.
            5 | 7 => {
                let claim = Self::claim(r)?;
                let slot = Name::read(r)?;
                if procedure == 7 {
                    // Only whether the mailbox is here; and no message at
                    // all is told when none is new (`Poll`).
                    let Ok((_, mailbox)) = self.slot(&slot) else { return Ok(abort(ACCESS, &[access::NO_SUCH_RECIPIENT])) };
                    let (new, total) = self.state(&mailbox);
                    return Ok(Outcome::Return(Self::old_state(if new == 0 { 0 } else { total })));
                }
                for _ in 0..4 {
                    r.word()?;
                }
                r.bool()?;
                let who = match self.caller(&claim) {
                    Ok(n) => n,
                    Err(p) => return Ok(abort(AUTHENTICATION, &[p as u16])),
                };
                let mailbox = match self.mailbox(&slot, &who.name) {
                    Ok(m) => m,
                    Err(3) => return Ok(abort(ACCESS, &[access::NO_SUCH_RECIPIENT])),
                    Err(_) => return Ok(abort(ACCESS, &[access::INSUFFICIENT])),
                };
                if self.store.sessions.holder(&mailbox).is_some() {
                    return Ok(abort(ACCESS, &[access::IN_USE]));
                }
                let mut seen = Seen::default();
                seen.update(visible(&self.store.deliveries(&mailbox).unwrap_or_default()));
                let session = Session::OldInbasket { mailbox: mailbox.clone(), seen };
                let Some(t) = running.take().and_then(|r| self.store.sessions.open(session, who.name, r)) else {
                    return Ok(refused(SERVICE, Refusal::Busy));
                };
                self.store.log.write(|| log::retrieving(&mailbox));
                let mut w = Writer::default();
                Self::write_session(&mut w, t, &who.verifier);
                // cacheStatus: SDS answers 2 whatever the cache verifier.
                w.word(2);
                Outcome::Return(w.done())
            }
            // Logoff [session] -> cacheVerifier.
            4 => {
                let t = Self::read_session(r)?;
                if self.store.sessions.end(t, |s| matches!(s, Session::OldInbasket { .. })).is_none() {
                    return Ok(abort(SESSION, &[0]));
                }
                Outcome::Return(vec![0; 8])
            }
            // MailCheck [session] -> [state, continuance].
            6 => {
                let Some((t, m, _)) = self.session1(r)? else { return Ok(abort(SESSION, &[0])) };
                let there = self.store.deliveries(&m).unwrap_or_default();
                let last = self.in_old_inbasket(t, |_, seen| {
                    seen.update(visible(&there));
                    seen.last()
                });
                let Some(last) = last else { return Ok(abort(SESSION, &[0])) };
                let mut w = Writer::default();
                w.bytes(&Self::old_state(last)).word(INBASKET_IDLE);
                Outcome::Return(w.done())
            }
            // ChangeStatus [session, range, status]; Delete [session, range],
            // which is done at once.  Unlike List's, their range names its
            // last message always: 0 there is before the first.
            0 | 1 => {
                let Some((t, m, seen)) = self.session1(r)? else { return Ok(abort(SESSION, &[0])) };
                let (first, last) = Self::range(r)?;
                let status = if procedure == 0 { Some(OldStatus::read(r)?) } else { None };
                if last < first {
                    return Ok(abort(INVALID_INDEX, &[last]));
                }
                let chosen = match seen.range(first, last) {
                    Ok(chosen) => chosen,
                    Err(NoSuchPosition(p)) => return Ok(abort(INVALID_INDEX, &[p])),
                };
                let done = match status {
                    None => {
                        self.in_old_inbasket(t, |_, seen| seen.delete(first, last));
                        self.at(&m, &chosen).iter().try_for_each(|(p, d)| {
                            if seen.partial(*p) {
                                self.store.set_status(&m, d.index, Some(d.user_status | INVISIBLE_BIT), true)
                            } else {
                                self.store.delete(&m, d.index, d.index)
                            }
                        })
                    }
                    // Any status makes the message known, and only
                    // "received" is kept beside that: nothing makes a
                    // message new again.
                    Some(s) => self.at(&m, &chosen).iter().try_for_each(|(_, d)| {
                        let user = (s == OldStatus::Received).then_some(d.user_status | RECEIVED_BIT);
                        self.store.set_status(&m, d.index, user, true)
                    }),
                };
                match done {
                    Ok(()) => Outcome::Return(Vec::new()),
                    Err(_) => abort(SERVICE, &[2]),
                }
            }
            // Locate [session, status] -> the first message with it, or 0.
            3 => {
                let Some((_, m, seen)) = self.session1(r)? else { return Ok(abort(SESSION, &[0])) };
                let s = OldStatus::read(r)?;
                let position = self.at(&m, &seen.all()).iter().find(|(_, d)| OldStatus::of(d) == s).map_or(0, |(p, _)| *p);
                Outcome::Return(Writer::default().word(position).done())
            }
            // List [session, range, selections, sink]: a stream of
            // [index, transport envelope, inbasket envelope, the mail
            // attributes asked for], one per segment (`SerializeListStream`).
            2 => {
                let Some((t, m, seen)) = self.session1(r)? else { return Ok(abort(SESSION, &[0])) };
                let (first, last) = Self::range(r)?;
                let (transport, inbasket) = (r.bool()?, r.bool()?);
                let n = r.count(MAX_SEQUENCE)?;
                let wanted: Vec<u32> = (0..n).map(|_| r.long()).collect::<Result<_, _>>()?;
                let sink = r.bulk()?;
                let chosen = match seen.range(first, last) {
                    Ok(chosen) => chosen,
                    Err(NoSuchPosition(p)) => return Ok(abort(INVALID_INDEX, &[p])),
                };
                let mut w = Writer::default();
                for (position, d) in self.at(&m, &chosen) {
                    let form = self.old_content(&d);
                    if !form.whole {
                        self.in_old_inbasket(t, |_, seen| seen.note_partial(position));
                    }
                    w.word(0).word(1).word(position);
                    if transport {
                        w.bytes(&envelope(&self.dir.server, &d.message, form.file.len()));
                    } else {
                        w.word(0);
                    }
                    if inbasket {
                        w.bytes(&Self::inbasket_envelope(&d));
                    } else {
                        w.word(0);
                    }
                    // One item for each attribute asked for, empty when
                    // the message lacks it, as other contents lack all.
                    w.word(n);
                    for t in &wanted {
                        old_item(&mut w, *t, form.attributes.iter().find(|a| a.0 == *t).map_or(&[], |a| a.1.as_slice()));
                    }
                }
                w.word(1).word(0);
                match sink {
                    Bulk::Immediate => Outcome::ReturnWithBulk { bulk: w.done(), results: Vec::new() },
                    Bulk::Null => Outcome::Return(Vec::new()),
                    Bulk::Elsewhere => abort(TRANSFER, &[0]),
                }
            }
            // Retrieve [session, index, contentsType, sink] -> [transport
            // envelope, inbasket envelope], the message as bulk data.
            8 => {
                let Some((t, m, seen)) = self.session1(r)? else { return Ok(abort(SESSION, &[0])) };
                let position = r.word()?;
                let asked = r.long()?;
                let sink = r.bulk()?;
                let found = seen.range(position, 0).ok().and_then(|chosen| self.at(&m, &chosen).pop());
                let Some((_, d)) = found else { return Ok(abort(INVALID_INDEX, &[position])) };
                let kind = old::old_contents_type(contents_type(&d.message));
                if asked != ANY_CONTENTS && asked != kind {
                    let mut w = Writer::default();
                    w.long(kind);
                    return Ok(Outcome::Abort { error: CONTENTS_TYPE_MISMATCH, args: w.done() });
                }
                let old::OldForm { file: content, whole, .. } = self.old_content(&d);
                if !whole {
                    self.in_old_inbasket(t, |_, seen| seen.note_partial(position));
                }
                let mut w = Writer::default();
                w.bytes(&envelope(&self.dir.server, &d.message, content.len())).bytes(&Self::inbasket_envelope(&d));
                match sink {
                    Bulk::Immediate => Outcome::ReturnWithBulk { bulk: content, results: w.done() },
                    Bulk::Null => Outcome::Return(w.done()),
                    Bulk::Elsewhere => abort(TRANSFER, &[0]),
                }
            }
            _ => Outcome::Reject(Reject::NoSuchProcedure),
        })
    }
}

#[cfg(test)]
mod tests;
