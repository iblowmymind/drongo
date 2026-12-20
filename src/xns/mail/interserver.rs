//! Mail interserver (Courier program 126, versions 2 and 3): how Mail
//! Services in one network ask whether another is up, flush a cached
//! site, have another check a mailbox, and forward messages.  As SDS 14
//! GVDS's `MSInterserverImpl` (version 3, arguments by
//! `MSInterserverCourierImpl`) and `MSInterserverBCImpl` (version 2) serve
//! it; see docs/audit/mail-interserver.md.
//!
//! Drongo serves QueryUp, SendCacheFlush and RemoteCreateMailbox in full.
//! ForwardMessage checks what SDS checks before the stream and refuses the
//! rest, since the forwarded stream's envelope encoding is not decoded yet.

use super::super::courier::{Malformed, Outcome, Reader, Reject, Writer};
use super::Service;
use crate::chs::{property, Name};

pub const PROGRAM: u32 = 126;

/// `DoForwardMessage`'s answers: a first name that is not this server,
/// and the policy's refusal for a server that takes no forwarded mail
/// (`MSPolicy.ReadOperationControl` answer 3).
pub const NOT_THIS_SERVER: u16 = 10;
pub const REFUSED: u16 = 2;
/// `DoRemoteCreateMailbox`'s answers: done; the policy refuses; the
/// caller's credentials or the check failed (the client takes any answer
/// other than 0 and 1 as a failure).
pub const CREATED: u16 = 0;
pub const POLICY_REFUSED: u16 = 1;
pub const FAILED: u16 = 2;

/// Whether a procedure goes over the Packet Exchange on the mail socket
/// (`MSInterserverImpl.ExpeditedCheck`: QueryUp and SendCacheFlush in both
/// versions).
pub fn expedited(version: u16, procedure: u16) -> bool {
    matches!((version, procedure), (2 | 3, 0 | 1))
}

impl Service {
    /// Whether `n` names this Mail Service (`XName.Equivalent` with the
    /// server's name, or its alias).
    fn is_this_server(&self, n: &Name) -> bool {
        let db = &self.dir.db;
        let full = db.complete(n);
        full.same(&self.dir.server) || db.distinguished(&full).is_some_and(|d| d.same(&self.dir.server))
    }

    pub fn call_interserver(&self, version: u16, procedure: u16, args: &[u8]) -> Outcome {
        // ValidProcedureNumber: 0-3 in version 3, 0-2 in version 2.
        match version {
            2 | 3 => {}
            _ => return Outcome::Reject(Reject::NoSuchVersion { low: 2, high: 3 }),
        }
        let r = &mut Reader::new(args);
        let result = match (version, procedure) {
            (3, 0) => self.query_up(r, true),
            (2, 0) => self.query_up(r, false),
            (3, 1) => Name::read(r).map(|_| Outcome::Return(Writer::default().word(0).done())),
            (2, 1) => Name::read(r).map(|_| Outcome::Return(Vec::new())),
            (3, 2) => self.forward3(r),
            (2, 2) => self.forward2(r),
            (3, 3) => self.remote_create_mailbox(r),
            _ => return Outcome::Reject(Reject::NoSuchProcedure),
        };
        result.unwrap_or(Outcome::Reject(Reject::InvalidArguments))
    }

    /// QueryUp: version 3 [server, asker, BOOLEAN], version 2 [server];
    /// TRUE when the server named is this one (`DoQueryUp`).  SDS also
    /// answers FALSE when its heap is short; Drongo has no such limit.
    fn query_up(&self, r: &mut Reader, v3: bool) -> Result<Outcome, Malformed> {
        let server = Name::read(r)?;
        if v3 {
            Name::read(r)?;
            r.bool()?;
        }
        Ok(Outcome::Return(Writer::default().bool(self.is_this_server(&server)).done()))
    }

    /// ForwardMessage, version 3: [server, SLInfo, AuthPair, source].  A
    /// first name that is not this server is answered 10 before anything
    /// else (`DoForwardMessage`).
    fn forward3(&self, r: &mut Reader) -> Result<Outcome, Malformed> {
        let server = Name::read(r)?;
        Ok(Outcome::Return(Writer::default().word(if self.is_this_server(&server) { REFUSED } else { NOT_THIS_SERVER }).done()))
    }

    /// ForwardMessage, version 2: [AuthPair, sender's server, server,
    /// length hint, ...]; the second name must be this server
    /// (`MSInterserverBCImpl.DoForwardMessage`).
    fn forward2(&self, r: &mut Reader) -> Result<Outcome, Malformed> {
        r.word()?;
        r.words()?;
        r.words()?;
        Name::read(r)?;
        let server = Name::read(r)?;
        Ok(Outcome::Return(Writer::default().word(if self.is_this_server(&server) { REFUSED } else { NOT_THIS_SERVER }).done()))
    }

    /// RemoteCreateMailbox [name, NetworkAddress, AuthPair]
    /// (`DoRemoteCreateMailbox` opens a mail session with the caller's
    /// AuthPair, then `Mailbox.ValidateMailbox`): the name's mailbox is
    /// made to agree with the Clearinghouse, so a user whose mailboxes
    /// property names this server gets the mailbox here.
    fn remote_create_mailbox(&self, r: &mut Reader) -> Result<Outcome, Malformed> {
        let name = Name::read(r)?;
        for _ in 0..6 {
            r.word()?;
        }
        let caller = self.credentials(r)?;
        let answer = |c: u16| Ok(Outcome::Return(Writer::default().word(c).done()));
        if caller.is_err() {
            return answer(FAILED);
        }
        let db = &self.dir.db;
        let Ok((user, item)) = db.retrieve_item(&db.complete(&name), property::MAILBOXES) else { return answer(FAILED) };
        let bytes: Vec<u8> = item.iter().flat_map(|w| w.to_be_bytes()).collect();
        let mut v = Reader::new(&bytes);
        let here = v.long().and_then(|_| v.word()).map(|n| (0..n.min(5)).filter_map(|_| Name::read(&mut v).ok()).any(|s| self.is_this_server(&s))).unwrap_or(false);
        if here && self.store.add_mailbox(&user.to_string()).is_err() {
            return answer(FAILED);
        }
        answer(CREATED)
    }
}
