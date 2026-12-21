//! Sending mail to other Mail Services: ForwardMessage (procedure 2) of
//! Courier program 126, as SDS 14's `MSQueueReaderImpl.ForwardMessage`
//! and `MSInterserverImpl.ForwardMsg` do.  Version 3 first; a server that
//! has only version 2 gets that (`MSInterserverBC.ForwardMsgToOldServer`).
//! The calls carry this server's own strong credentials.  What the other
//! server does not take stays on the forward queue
//! (`crate::mail::forward`) and is tried again.

use super::super::client::{clearinghouse, Courier, Reply};
use super::super::courier::{Reader, Writer};
use super::interserver::{ACCEPTED, PROGRAM};
use crate::chs::Name;
use crate::mail::forward::{Contact, Waiting};
use crate::mail::old;
use crate::mail::policy::Op;
use crate::server::Server;
use std::sync::atomic::Ordering;
use std::sync::Arc;

const FORWARD_MESSAGE: u16 = 2;
/// The last three fields of SLInfo and of version 2's queue header as
/// `MSInterserverBC.ReceiveForwardedMsg` writes them (a CARDINAL and an
/// enumeration; what they mean was not read).
const SL_CARDINAL: u16 = 0xffff;
const SL_ENUMERATION: u16 = 1;
/// The old inbasket envelope version 2's arguments carry
/// (`ConstructInbasketEnv`): one item, type 1000, one word 0.
const OLD_STATUS: u32 = 1000;
/// The most bytes of names in one of version 2's segments.
const SEGMENT: usize = 512;
/// Courier's noSuchVersion.
const NO_SUCH_VERSION: u16 = 1;

/// Why a message was not forwarded.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Failure {
    /// The server could not be reached: its other messages wait too.
    Unreachable(String),
    /// The server answered, and did not take this message.
    Refused(String),
}

/// Send what is due on the forward queue, one sender at a time.
pub fn send_due(server: &Arc<Server>, now: i64) {
    let due = server.mail.due_to_forward(now).unwrap_or_default();
    if due.is_empty() || server.mail.forward.sending.swap(true, Ordering::AcqRel) {
        return;
    }
    let s = server.clone();
    std::thread::spawn(move || {
        send(&s, &due, now);
        s.mail.forward.sending.store(false, Ordering::Release);
    });
}

fn send(server: &Server, due: &[Waiting], now: i64) {
    let mut unreachable: Option<&str> = None;
    for w in due {
        // Closed or full (network management's SetPolicy): it stays due.
        let Ok(_running) = server.mail.policy.begin(Op::ReadForward) else { return };
        if unreachable.is_some_and(|s| s.eq_ignore_ascii_case(&w.server)) {
            let _ = server.mail.forward_later(w, now);
            continue;
        }
        let words = match send_one(server, w) {
            Ok(()) => {
                let _ = server.mail.forwarded(w);
                format!("Mail from {} forwarded to {}.", w.message.originator, w.server)
            }
            Err(f) => {
                let _ = server.mail.forward_later(w, now);
                let why = match f {
                    Failure::Unreachable(why) => {
                        unreachable = Some(&w.server);
                        server.mail.heard_from(&w.server, Contact::Down);
                        why
                    }
                    Failure::Refused(why) => why,
                };
                format!("Mail from {} could not be forwarded to {} and will be tried again: {why}.", w.message.originator, w.server)
            }
        };
        server.log("Mail Service", &words);
    }
}

fn send_one(server: &Server, w: &Waiting) -> Result<(), Failure> {
    let me = Name::parse(&server.name(), &Name::default());
    let them = Name::parse(&w.server, &me);
    let Some((them, at)) = clearinghouse::locate(&server.client, &server.chs, &them, None) else {
        return Err(Failure::Unreachable("no Clearinghouse gives its address".into()));
    };
    let Some(credentials) = crate::xns::authentication::own_credentials(&server.chs, &me, &them, at.host, server.clock_offset()) else {
        return Err(Failure::Unreachable("this server's Clearinghouse has no strong key for it".into()));
    };
    let m = &w.message;
    let parts: Vec<Vec<u8>> = (0..m.parts.len()).map(|n| server.mail.part(m, n)).collect::<Result<_, _>>().map_err(|e| Failure::Refused(e.to_string()))?;
    let to: Vec<Name> = w.recipients.iter().map(|r| Name::parse(r, &me)).collect();
    let mut line = Courier::open(&server.client, at).map_err(|e| Failure::Unreachable(e.to_string()))?;
    let content = parts.concat();
    let args = arguments(&me, &them, m, content.len(), &credentials);
    let mut reply = line.call(PROGRAM, 3, FORWARD_MESSAGE, &args, Some(&stream(&me, m, &to, &content)));
    if matches!(&reply, Ok(Reply::Reject { reason: NO_SUCH_VERSION, args }) if wants_old_version(args)) {
        let content = old_content(m, parts);
        let args = old_arguments(&me, &them, m, content.len(), &credentials);
        reply = line.call(PROGRAM, 2, FORWARD_MESSAGE, &args, Some(&old_stream(&me, m, &to, &content)));
    }
    line.close();
    match reply {
        Ok(Reply::Return { results, .. }) => match Reader::new(&results).word() {
            Ok(ACCEPTED) => Ok(()),
            Ok(n) => Err(Failure::Refused(format!("it answered {n}"))),
            Err(_) => Err(Failure::Refused("its answer was cut short".into())),
        },
        Ok(Reply::Abort { error, .. }) => Err(Failure::Refused(format!("error {error}"))),
        Ok(Reply::Reject { reason, .. }) => Err(Failure::Refused(format!("it rejected the call ({reason})"))),
        Err(e) => Err(Failure::Unreachable(e.to_string())),
    }
}

/// `DoesRemoteWantOldVersion`: the versions a noSuchVersion names end
/// below 3 and start above 1.
fn wants_old_version(range: &[u8]) -> bool {
    let r = &mut Reader::new(range);
    matches!((r.word(), r.word()), (Ok(low), Ok(high)) if low > 1 && high < 3)
}

fn posted(m: &crate::mail::Message) -> u32 {
    (m.posted + crate::xns::filing::tree::XEROX_EPOCH) as u32
}

/// Version 3's arguments: [server, SLInfo [Name, length hint, Postmark
/// [RName, Time], MessageID, CARDINAL, enumeration, BOOLEAN], AuthPair,
/// immediate source].
fn arguments(me: &Name, them: &Name, m: &crate::mail::Message, size: usize, credentials: &[u8]) -> Vec<u8> {
    let mut w = Writer::default();
    them.write(&mut w);
    me.write(&mut w);
    w.long(size as u32);
    super::write_rname(&mut w, me);
    w.long(posted(m));
    for x in super::message_id(m.id) {
        w.word(x);
    }
    w.word(SL_CARDINAL).word(SL_ENUMERATION).bool(false).bytes(credentials).word(1);
    w.done()
}

/// Version 3's stream: each recipient as an `SLName` (tag 0, Recipient
/// [RName, id, report], an empty RName), an empty one, the envelope, the
/// content as posted.
pub(super) fn stream(me: &Name, m: &crate::mail::Message, to: &[Name], content: &[u8]) -> Vec<u8> {
    let mut w = Writer::default();
    let nobody = Name::new("", "", "");
    for (i, n) in to.iter().chain([&nobody]).enumerate() {
        w.word(0);
        super::write_rname(&mut w, n);
        w.word(if n == &nobody { 0 } else { i as u16 }).word(0);
        super::write_rname(&mut w, &nobody);
    }
    w.bytes(&super::envelope(me, m)).bytes(content);
    w.done()
}

/// Version 2's arguments: [AuthPair, this server, their server, length
/// hint, postmark server, postmark time, MessageID, old inbasket envelope,
/// immediate source].
fn old_arguments(me: &Name, them: &Name, m: &crate::mail::Message, size: usize, credentials: &[u8]) -> Vec<u8> {
    let mut w = Writer::default();
    w.bytes(credentials);
    me.write(&mut w);
    them.write(&mut w);
    w.long(size as u32);
    me.write(&mut w);
    w.long(posted(m));
    for x in super::message_id(m.id) {
        w.word(x);
    }
    w.word(1).long(OLD_STATUS).word(1).word(0).word(1);
    w.done()
}

/// The content an older Mail Service takes: a standard message as the old
/// serialized file, any other as it is.
pub(super) fn old_content(m: &crate::mail::Message, parts: Vec<Vec<u8>>) -> Vec<u8> {
    if m.contents_type != crate::mail::heading::STANDARD_MESSAGE {
        return parts.concat();
    }
    let parts: Vec<(u32, Vec<u8>)> = m.parts.iter().map(|p| p.0).zip(parts).collect();
    old::to_old(&parts, &m.originator).0
}

/// Version 2's stream: the recipients' names in segments, each after its
/// length, a length of 0, the old envelope, the content.
pub(super) fn old_stream(me: &Name, m: &crate::mail::Message, to: &[Name], content: &[u8]) -> Vec<u8> {
    let mut names = Writer::default();
    for n in to {
        n.write(&mut names);
    }
    let mut w = Writer::default();
    for segment in names.done().chunks(SEGMENT) {
        w.word(segment.len() as u16).bytes(segment);
    }
    w.word(0).bytes(&super::old::envelope(me, m, content.len())).bytes(content);
    w.done()
}

#[cfg(test)]
mod tests;
