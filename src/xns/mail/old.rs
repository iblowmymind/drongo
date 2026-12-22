//! MailTransport version 4 and Inbasket version 1: the mail protocols of
//! clients before Services 10 (Interlisp's Lafite, ViewPoint 1).  SDS 14
//! GVDS serves them beside 5 and 2 (`MTBCImpl`, `InbasketOldCourierImpl`,
//! `InbasketOldServerImpl`); so does Drongo, converting messages with
//! `crate::mail::old`.  Layouts: Lafite's COURIERPROGRAM definitions and
//! the SDS describers.

use super::*;
use crate::mail::old;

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

/// Inbasket 1's AccessProblem.
mod access {
    pub const INSUFFICIENT: u16 = 0;
    pub const NO_SUCH_RECIPIENT: u16 = 3;
}

/// Old InvalidNameReason for a new one (`MapNewToOldReason`): no mailbox
/// is "no such recipient", lists not allowed is 6.
fn old_reason(why: Invalid) -> u16 {
    match why {
        Invalid::NoSuchRecipient | Invalid::NoMailbox => 0,
        Invalid::IllegalName => 2,
        Invalid::NoDLsAllowed => 6,
    }
}

/// A message's status as Inbasket 1 says it (`ConvertToOldStatus`): the
/// received mark (user status bit 0x4000) first, then known, else new.
const RECEIVED_BIT: u16 = 0x4000;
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

/// Seconds an Inbasket 1 client may wait between MailChecks before its
/// session lapses (MailCheck's continuance; Lafite polls at 4/5 of it).
/// Drongo's sessions do not lapse; this is Drongo's figure.
const CONTINUANCE: u16 = 3000;

/// An old envelope item.
fn old_item(w: &mut Writer, kind: u32, value: &[u8]) {
    item(w, kind, value);
}

impl Service {
    /// The message as an old client sees it: the serialized file and its
    /// attributes; a message that is not a standard one goes as it is.
    fn old_content(&self, d: &Delivery) -> (Vec<u8>, Vec<old::Attribute>) {
        let m = &d.message;
        if m.contents_type != crate::mail::heading::STANDARD_MESSAGE {
            return (self.store.content(m, &[]).unwrap_or_default(), Vec::new());
        }
        let parts: Vec<(u32, Vec<u8>)> = m.parts.iter().enumerate().map(|(n, (t, _))| (*t, self.store.part(m, n).unwrap_or_default())).collect();
        old::to_old(&parts, &m.originator)
    }

    /// The old transport envelope (`NewListToOldEnvelope`): postmark,
    /// message ID, contents type, contents size, originator as a plain
    /// name.
    fn old_envelope(&self, d: &Delivery, size: usize) -> Vec<u8> {
        let m = &d.message;
        let server = self.dir.server.clone();
        let mut w = Writer::default();
        w.word(5);
        let mut v = Writer::default();
        server.write(&mut v);
        v.long(self.postmark(m));
        old_item(&mut w, 0, &v.done());
        let mut v = Writer::default();
        for x in message_id(m.id) {
            v.word(x);
        }
        old_item(&mut w, 1, &v.done());
        old_item(&mut w, 2, &Writer::default().long(old::old_contents_type(m.contents_type)).done());
        old_item(&mut w, 3, &Writer::default().long(size as u32).done());
        let mut v = Writer::default();
        Name::parse(&m.originator, &server).write(&mut v);
        old_item(&mut w, 4, &v.done());
        w.done()
    }

    /// The Inbasket 1 envelope: the message's status (item 1000).
    fn inbasket_envelope(d: &Delivery) -> Vec<u8> {
        let mut w = Writer::default();
        w.word(1);
        old_item(&mut w, 1000, &Writer::default().word(OldStatus::of(d) as u16).done());
        w.done()
    }

    pub(super) fn transport4(self: &Arc<Self>, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
        use transport::*;
        Ok(match procedure {
            // ServerPoll [credentials, verifier] -> [willingness, addresses,
            // verifier, name]: version 4's one willingness is 11 less the
            // fourth of version 5's, 10 when there are fewer than three
            // (`ConvertToOldRes`).
            0 => {
                let _ = self.credentials(r)?;
                let willingness = 11 - WILLINGNESS.min(10);
                let mut w = Writer::default();
                w.word(willingness).word(1).bytes(&self.dir.address.bytes()).word(0);
                self.dir.server.write(&mut w);
                Outcome::Return(w.done())
            }
            // Post [credentials, verifier, recipients, postIfInvalidNames,
            // allowDLRecipients, contentsType, envelope, content] ->
            // [invalidNames, messageID].
            1 => {
                let who = self.credentials(r)?;
                let n = r.word()?;
                let recipients: Vec<Name> = (0..n.min(500)).map(|_| Name::read(r)).collect::<Result<_, _>>()?;
                let (post_anyway, lists) = (r.bool()?, r.bool()?);
                let contents_type = old::new_contents_type(r.long()?);
                let k = r.word()?;
                for _ in 0..k.min(100) {
                    r.long()?;
                    r.words()?;
                }
                let source = r.bulk()?;
                let who = match who {
                    Ok(n) => n,
                    Err(p) => return Ok(abort(AUTHENTICATION, &[p as u16])),
                };
                let mut mailboxes = Vec::new();
                let mut invalid = Writer::default();
                let mut count = 0u16;
                for n in &recipients {
                    if let Err(why) = self.resolve(n, lists, &mut mailboxes, 0) {
                        invalid.word(old_reason(why));
                        n.write(&mut invalid);
                        count += 1;
                    }
                }
                let mut list = Writer::default();
                list.word(count).bytes(&invalid.done());
                let list = list.done();
                if count > 0 && !post_anyway {
                    return Ok(Outcome::Abort { error: INVALID_RECIPIENTS, args: list });
                }
                let me = self.clone();
                let post = move |data: Vec<u8>| -> Outcome {
                    let poster = who.to_string();
                    let parts = if contents_type == crate::mail::heading::STANDARD_MESSAGE {
                        // The unique string is the date and time, as a workstation
                        // writes its own; it shows it in a reply.
                        let now = crate::time::DateTime::from_unix(crate::store::now_unix() + me.dir.clock_offset);
                        match old::to_new(&data, &poster, &format!("{} GMT", crate::exec::format::date(now))) {
                            Ok(p) => p,
                            Err(Malformed) => return abort(TRANSFER, &[0]),
                        }
                    } else {
                        vec![(0, data)]
                    };
                    match me.store.post(&poster, contents_type, &[], &parts, &mailboxes) {
                        Ok(id) => {
                            me.store.stats.count(Op::Post);
                            for _ in &mailboxes {
                                me.store.stats.count(Op::Deliver);
                            }
                            let mut w = Writer::default();
                            w.bytes(&list);
                            for x in message_id(id) {
                                w.word(x);
                            }
                            Outcome::Return(w.done())
                        }
                        Err(_) => abort(SERVICE, &[3]),
                    }
                };
                match source {
                    Bulk::Immediate => Finish::outcome(move |got| match got {
                        Ok(d) => post(d),
                        Err(Aborted) => abort(TRANSFER, &[0]),
                    }),
                    Bulk::Null => post(Vec::new()),
                    Bulk::Elsewhere => abort(OTHER, &[0]),
                }
            }
            // BeginRetrieval / MailPoll [credentials, verifier, deliverySlot].
            2 | 7 => {
                let who = self.credentials(r)?;
                let slot = Name::read(r)?;
                let who = match who {
                    Ok(n) => n,
                    Err(p) => return Ok(abort(AUTHENTICATION, &[p as u16])),
                };
                if procedure == 7 {
                    // [mailPresent, TRUE] (`ConvertToOldRes`); as version
                    // 5, only whether the slot is here.
                    let mailbox = match self.slot(&slot) {
                        Ok((_, m)) => m,
                        Err(p) => return Ok(abort(ACCESS, &[p])),
                    };
                    self.store.stats.count(Op::SlotPoll);
                    return Ok(Outcome::Return(Writer::default().bool(self.state(&mailbox).1 > 0).bool(true).done()));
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
            // RetrieveEnvelope [session] -> [empty, old envelope].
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
                        drop(g);
                        let size = self.old_content(&d).0.len();
                        w.bool(false).bytes(&self.old_envelope(&d, size));
                    }
                }
                Outcome::Return(w.done())
            }
            // RetrieveContent [session, content]: the message as an old
            // client reads it.
            4 => {
                let t = Self::read_session(r)?;
                let sink = r.bulk()?;
                let d = {
                    let g = self.sessions.lock().unwrap_or_else(|p| p.into_inner());
                    let Some(Session::Retrieve { mailbox, taken, .. }) = g.1.get(&t) else { return Ok(abort(SESSION, &[0])) };
                    let Some(&last) = taken.last() else { return Ok(abort(SESSION, &[1])) };
                    self.store.deliveries(mailbox).unwrap_or_default().into_iter().find(|d| d.index == last)
                };
                let data = d.map(|d| self.old_content(&d).0).unwrap_or_default();
                self.store.stats.count(Op::Retrieve);
                match sink {
                    Bulk::Immediate => Outcome::ReturnWithBulk { bulk: data, results: Vec::new() },
                    Bulk::Null => Outcome::Return(Vec::new()),
                    Bulk::Elsewhere => abort(OTHER, &[0]),
                }
            }
            // AbortRetrieval [session, a word SDS drops]; EndRetrieval [session].
            3 | 6 => {
                let t = Self::read_session(r)?;
                if procedure == 3 {
                    r.word()?;
                }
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

    /// The Inbasket 1 mailbox a session holds, its messages, and the
    /// range read before it (which must not run backwards).
    fn session1(&self, r: &mut Reader) -> Result<Option<String>, Malformed> {
        let t = Self::read_session(r)?;
        Ok(self.session_mailbox(t))
    }

    fn range(r: &mut Reader) -> Result<(u32, u32), Malformed> {
        Ok((u32::from(r.word()?), u32::from(r.word()?)))
    }

    /// The old Inbasket state: last index, new count (SDS always says 0),
    /// is primary, primary is up.
    fn old_state(&self, mailbox: &str) -> Vec<u8> {
        let last = self.store.deliveries(mailbox).unwrap_or_default().last().map_or(0, |d| d.index);
        Writer::default().word(last.min(u32::from(u16::MAX)) as u16).word(0).bool(true).bool(true).done()
    }

    pub(super) fn inbasket1(self: &Arc<Self>, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
        use inbasket1::*;
        Ok(match procedure {
            // Logon [credentials, verifier, name, cacheVerifier, ignored]
            // -> [session, cacheStatus]; MailPoll [credentials, verifier,
            // name] -> state.
            5 | 7 => {
                let who = self.credentials(r)?;
                let slot = Name::read(r)?;
                if procedure == 5 {
                    for _ in 0..4 {
                        r.word()?;
                    }
                    r.bool()?;
                }
                let who = match who {
                    Ok(n) => n,
                    Err(p) => return Ok(abort(AUTHENTICATION, &[p as u16])),
                };
                let mailbox = match self.mailbox(&slot, &who) {
                    Ok(m) => m,
                    Err(3) => return Ok(abort(ACCESS, &[access::NO_SUCH_RECIPIENT])),
                    Err(_) => return Ok(abort(ACCESS, &[access::INSUFFICIENT])),
                };
                if procedure == 7 {
                    self.store.stats.count(Op::InbasketPoll);
                    return Ok(Outcome::Return(self.old_state(&mailbox)));
                }
                self.store.stats.count(Op::Logon);
                let t = self.open(Session::Inbasket { mailbox, deleted: std::collections::BTreeSet::new(), user: who, used: std::time::Instant::now() });
                let mut w = Writer::default();
                Self::write_session(&mut w, t);
                // cacheStatus: SDS answers 2 whatever the cache verifier.
                w.word(2);
                Outcome::Return(w.done())
            }
            // Logoff [session] -> cacheVerifier.
            4 => {
                let t = Self::read_session(r)?;
                if self.close(t).is_none() {
                    return Ok(abort(SESSION, &[0]));
                }
                Outcome::Return(vec![0; 8])
            }
            // MailCheck [session] -> [state, continuance].
            6 => {
                let Some(m) = self.session1(r)? else { return Ok(abort(SESSION, &[0])) };
                let mut w = Writer::default();
                w.bytes(&self.old_state(&m)).word(CONTINUANCE);
                Outcome::Return(w.done())
            }
            // ChangeStatus [session, range, status]; Delete [session, range].
            0 | 1 => {
                let Some(m) = self.session1(r)? else { return Ok(abort(SESSION, &[0])) };
                let (first, last) = Self::range(r)?;
                let status = if procedure == 0 { Some(OldStatus::read(r)?) } else { None };
                if last < first {
                    return Ok(abort(INVALID_INDEX, &[last as u16]));
                }
                match status {
                    None => {
                        if self.store.delete(&m, first, last).is_err() {
                            return Ok(abort(SERVICE, &[2]));
                        }
                    }
                    Some(s) => {
                        for d in self.store.deliveries(&m).unwrap_or_default().into_iter().filter(|d| (first..=last).contains(&d.index)) {
                            let (user, known) = match s {
                                OldStatus::New => (d.user_status & !RECEIVED_BIT, false),
                                OldStatus::Known => (d.user_status, true),
                                OldStatus::Received => (d.user_status | RECEIVED_BIT, true),
                            };
                            let _ = self.store.set_status(&m, d.index, Some(user), known);
                        }
                    }
                }
                Outcome::Return(Vec::new())
            }
            // Locate [session, status] -> the first message with it, or 0.
            3 => {
                let Some(m) = self.session1(r)? else { return Ok(abort(SESSION, &[0])) };
                let s = OldStatus::read(r)?;
                let i = self.store.deliveries(&m).unwrap_or_default().into_iter().find(|d| OldStatus::of(d) == s).map_or(0, |d| d.index);
                Outcome::Return(Writer::default().word(i.min(u32::from(u16::MAX)) as u16).done())
            }
            // List [session, range, selections, sink]: a stream of
            // [index, transport envelope, inbasket envelope, the mail
            // attributes asked for], one per segment (`SerializeListStream`).
            2 => {
                let Some(m) = self.session1(r)? else { return Ok(abort(SESSION, &[0])) };
                let (first, last) = Self::range(r)?;
                let (transport, inbasket) = (r.bool()?, r.bool()?);
                let n = r.word()?;
                let wanted: Vec<u32> = (0..n.min(500)).map(|_| r.long()).collect::<Result<_, _>>()?;
                let sink = r.bulk()?;
                if last < first {
                    return Ok(abort(INVALID_INDEX, &[last as u16]));
                }
                let mut w = Writer::default();
                for d in self.store.deliveries(&m).unwrap_or_default().into_iter().filter(|d| (first..=last).contains(&d.index)) {
                    let (content, attributes) = self.old_content(&d);
                    w.word(0).word(1).word(d.index as u16);
                    if transport {
                        w.bytes(&self.old_envelope(&d, content.len()));
                    } else {
                        w.word(0);
                    }
                    if inbasket {
                        w.bytes(&Self::inbasket_envelope(&d));
                    } else {
                        w.word(0);
                    }
                    let chosen: Vec<&old::Attribute> = wanted.iter().filter_map(|t| attributes.iter().find(|a| a.0 == *t)).collect();
                    w.word(chosen.len() as u16);
                    for (t, v) in chosen {
                        old_item(&mut w, *t, v);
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
                let Some(m) = self.session1(r)? else { return Ok(abort(SESSION, &[0])) };
                let index = u32::from(r.word()?);
                let asked = r.long()?;
                let sink = r.bulk()?;
                let Some(d) = self.store.deliveries(&m).unwrap_or_default().into_iter().find(|d| d.index == index) else { return Ok(abort(INVALID_INDEX, &[index as u16])) };
                let kind = old::old_contents_type(d.message.contents_type);
                if asked != kind {
                    let mut w = Writer::default();
                    w.long(kind);
                    return Ok(Outcome::Abort { error: CONTENTS_TYPE_MISMATCH, args: w.done() });
                }
                let (content, _) = self.old_content(&d);
                self.store.stats.count(Op::Retrieve);
                let mut w = Writer::default();
                w.bytes(&self.old_envelope(&d, content.len())).bytes(&Self::inbasket_envelope(&d));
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
