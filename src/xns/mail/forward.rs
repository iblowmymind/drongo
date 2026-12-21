//! Sending mail to other Mail Services: ForwardMessage (procedure 2) of
//! Courier program 126, as SDS 14's `MSQueueReaderImpl.ForwardMessage`
//! and `MSInterserverImpl.ForwardMsg` do.  Version 3 first; a server that
//! has only version 2 gets that (`MSInterserverBC.ForwardMsgToOldServer`).
//! The calls carry this server's own strong credentials.  What the other
//! server does not take stays on the forward queue
//! (`crate::mail::forward`) and is tried again.

use super::super::client::{clearinghouse, Courier, Reply};
use super::super::courier::{Reader, Writer};
use super::super::idp::Addr;
use super::interserver::{ACCEPTED, PROGRAM};
use crate::chs::Name;
use crate::mail::forward::{Contact, Waiting};
use crate::mail::policy::Op;
use crate::mail::routing::{Destination, Recipient, Report};
use super::routing::Router;
use crate::server::Server;
use std::sync::atomic::Ordering;
use std::sync::Arc;

const FORWARD_MESSAGE: u16 = 2;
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
            let _ = keep(server, w, now);
            continue;
        }
        let words = match send_one(server, w) {
            Ok(()) => {
                let _ = server.mail.forwarded(w);
                format!("Mail from {} forwarded to {}.", w.message.originator, w.server)
            }
            Err(f) => {
                let why = match f {
                    Failure::Unreachable(why) => {
                        unreachable = Some(&w.server);
                        server.mail.heard_from(&w.server, Contact::Down);
                        why
                    }
                    Failure::Refused(why) => why,
                };
                let next = match keep(server, w, now) {
                    Ok(Next::Again) | Err(_) => "will be tried again",
                    Ok(Next::AnotherWay) => "goes another way",
                    Ok(Next::GivenUp) => "is given up",
                };
                format!("Mail from {} could not be forwarded to {} and {next}: {why}.", w.message.originator, w.server)
            }
        };
        server.log("Mail Service", &words);
    }
}

/// What becomes of a message its server did not take.
enum Next {
    Again,
    /// The mailboxes property names another server that is not down.
    AnotherWay,
    GivenUp,
}

/// Keep a message that could not be forwarded: for another of its
/// recipients' mail servers when this one is down, else to try again,
/// until its time runs out and the sender is told.
fn keep(server: &Server, w: &Waiting, now: i64) -> Result<Next, crate::prefix::Error> {
    let here = Name::parse(&server.name(), &Name::default());
    let router = Router { store: &server.mail, db: &server.chs, here: &here, network: Some(&server.client) };
    if server.mail.timed_out(&w.message, w.since, now) {
        router.give_up(&w.message, &w.recipients)?;
        server.mail.off_forward_queue(w)?;
        server.mail.collect(w.message.id)?;
        return Ok(Next::GivenUp);
    }
    if server.mail.is_down(&w.server) {
        let other = |d: &Destination| !matches!(d, Destination::Elsewhere { server, .. } if server.eq_ignore_ascii_case(&w.server));
        let to = router.routes(None, &w.recipients).to;
        if !to.is_empty() && to.iter().all(other) {
            server.mail.off_forward_queue(w)?;
            server.mail.place(&w.message, &to)?;
            return Ok(Next::AnotherWay);
        }
    }
    server.mail.forward_later(w, now)?;
    Ok(Next::Again)
}

/// Where another Mail Service is, by its distinguished name, and this
/// server's strong credentials for it.
pub(super) struct Peer {
    pub name: Name,
    pub at: Addr,
    pub credentials: Vec<u8>,
}

/// What it takes to call the Mail Service `them`, or why it can't be done.
pub(super) fn peer(server: &Server, me: &Name, them: &Name) -> Result<Peer, String> {
    let Some((name, at)) = clearinghouse::locate(&server.client, &server.chs, them, None) else {
        return Err("no Clearinghouse gives its address".into());
    };
    let Some(credentials) = crate::xns::authentication::own_credentials(&server.chs, me, &name, at.host, server.clock_offset()) else {
        return Err("this server's Clearinghouse has no strong key for it".into());
    };
    Ok(Peer { name, at, credentials })
}

fn send_one(server: &Server, w: &Waiting) -> Result<(), Failure> {
    let me = Name::parse(&server.name(), &Name::default());
    let Peer { name: them, at, credentials } = peer(server, &me, &Name::parse(&w.server, &me)).map_err(Failure::Unreachable)?;
    let m = &w.message;
    let parts: Vec<Vec<u8>> = (0..m.parts.len()).map(|n| server.mail.part(m, n)).collect::<Result<_, _>>().map_err(|e| Failure::Refused(e.to_string()))?;
    let mut line = Courier::open(&server.client, at).map_err(|e| Failure::Unreachable(e.to_string()))?;
    let content = parts.concat();
    let args = arguments(&me, &them, m, content.len(), &credentials);
    let mut reply = line.call(PROGRAM, 3, FORWARD_MESSAGE, &args, Some(&stream(&me, m, &w.recipients, &content)));
    if matches!(&reply, Ok(Reply::Reject { reason: NO_SUCH_VERSION, args }) if wants_old_version(args)) {
        let content = super::old::content(&server.chs, m, parts).0;
        let args = old_arguments(&me, &them, m, content.len(), &credentials);
        reply = line.call(PROGRAM, 2, FORWARD_MESSAGE, &args, Some(&old_stream(&me, m, &w.recipients, &content)));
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

/// A message's postmark and ID, as its envelope gives them.
fn origin(me: &Name, m: &crate::mail::Message) -> (Vec<u8>, Vec<u8>) {
    let mut items = super::envelope_items(me, m).into_iter().map(|(_, v)| v);
    (items.next().unwrap_or_default(), items.next().unwrap_or_default())
}

/// Version 3's arguments: [server, SLInfo [Name, length hint, Postmark
/// [RName, Time], MessageID, how many body
/// parts, priority, BOOLEAN], AuthPair,
/// immediate source].
fn arguments(me: &Name, them: &Name, m: &crate::mail::Message, size: usize, credentials: &[u8]) -> Vec<u8> {
    let mut w = Writer::default();
    them.write(&mut w);
    me.write(&mut w);
    w.long(size as u32);
    let (postmark, id) = origin(me, m);
    w.bytes(&postmark).bytes(&id);
    w.word(m.parts.len() as u16).word(m.priority() as u16).bool(false).bytes(credentials).word(1);
    w.done()
}

/// Version 3's stream: each recipient as an `SLName` (tag 0, Recipient
/// [RName, id, report], an empty RName), an empty one, the envelope, the
/// content as posted.
pub(super) fn stream(me: &Name, m: &crate::mail::Message, to: &[Recipient], content: &[u8]) -> Vec<u8> {
    let mut w = Writer::default();
    let nobody = Recipient { name: Name::default(), id: 0, report: Report::Never };
    for r in to.iter().chain([&nobody]) {
        w.word(0);
        super::write_rname(&mut w, &r.name);
        w.word(r.id).word(r.report as u16);
        super::write_rname(&mut w, &nobody.name);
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
    let (postmark, id) = origin(me, m);
    match postmark.strip_prefix(&[0, 0]) {
        Some(plain) => w.bytes(plain),
        // An old server knows no gateway names.
        None => {
            me.write(&mut w);
            w.long((m.posted + crate::xns::filing::tree::XEROX_EPOCH) as u32)
        }
    };
    w.bytes(&id);
    w.word(1).long(OLD_STATUS).word(1).word(0).word(1);
    w.done()
}

/// Version 2's stream: the recipients' names in segments, each after its
/// length, a length of 0, the old envelope, the content.
pub(super) fn old_stream(me: &Name, m: &crate::mail::Message, to: &[Recipient], content: &[u8]) -> Vec<u8> {
    let mut names = Writer::default();
    for r in to {
        r.name.write(&mut names);
    }
    let mut w = Writer::default();
    for segment in names.done().chunks(SEGMENT) {
        w.word(segment.len() as u16).bytes(segment);
    }
    w.word(0).bytes(&super::old::envelope(me, m, content.len())).bytes(content);
    w.done()
}

#[cfg(test)]
pub(super) mod tests;
