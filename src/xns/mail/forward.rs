//! Sending mail to other Mail Services: ForwardMessage (procedure 2) of
//! Courier program 126, as SDS 14's `MSQueueReaderImpl.ForwardMessage`
//! and `MSInterserverImpl.ForwardMsg` do.  Version 3 first; a server that
//! has only version 2 gets that (`MSInterserverBC.ForwardMsgToOldServer`).
//! The calls carry this server's own strong credentials.  What the other
//! server does not take stays on the forward queue
//! (`crate::mail::forward`) when it is too busy, and else is pending
//! until the server is up; every 45 minutes the servers spoken to are
//! asked if they are (`MSServerCacheImpl.ProdServers`).

use super::super::client::{clearinghouse, Courier, Reply};
use super::super::courier::{Reader, Writer};
use super::super::idp::Addr;
use super::interserver::{ACCEPTED, HEAP_SHORT, NO_ROOM, PROGRAM, TOO_BUSY, TOO_LONG};
use super::log::{self, Forwarding};
use super::report::Reason;
use super::routing::Router;
use crate::chs::Name;
use crate::mail::forward::{Contact, Waiting};
use crate::mail::policy::Op;
use crate::mail::routing::{Recipient, Report};
use crate::server::Server;
use std::sync::atomic::Ordering;
use std::sync::Arc;

const QUERY_UP: u16 = 0;
const SEND_CACHE_FLUSH: u16 = 1;
const FORWARD_MESSAGE: u16 = 2;
/// How often the other Mail Services are asked if they are up
/// (`MSPolicyImpl`'s `prodServersWait`).
const ASK_WAIT: i64 = 45 * 60;
/// The old inbasket envelope version 2's arguments carry
/// (`ConstructInbasketEnv`): one item, type 1000, one word 0.
const OLD_STATUS: u32 = 1000;
/// The most bytes of names in one of version 2's segments.
const SEGMENT: usize = 512;
/// Courier's noSuchVersion.
const NO_SUCH_VERSION: u16 = 1;

/// Why a message was not forwarded (`MSQueueReaderImpl.ForwardMessage`).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Failure {
    /// The server is down, or as good as: all its mail is pending.
    Down(String),
    /// It is up and takes no more now: the message stays on the queue.
    Busy,
    /// It has no heap to spare, which counts as down.
    Rejected,
    /// It has no room for a message that long, which is pending.
    Overshot,
    /// This message could not be sent, and is pending.
    Refused(String),
    /// It takes only old messages, and there is no old form of this one.
    TooComplex,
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
    let me = Name::parse(&server.name(), &Name::default());
    for w in due {
        // Closed or full (network management's SetPolicy): it stays due.
        let Ok(_running) = server.mail.policy.begin(Op::ReadForward) else { return };
        if server.mail.is_down(&w.server) {
            let _ = server.mail.forward_to_pending(w, now);
            continue;
        }
        let sent = send_one(server, w);
        let how = match &sent {
            Ok(()) => {
                let _ = server.mail.forwarded(w);
                Forwarding::Forwarded
            }
            Err(Failure::Busy) => {
                let _ = server.mail.forward_later(w, now);
                Forwarding::TryingAgain
            }
            Err(Failure::Overshot) => {
                let _ = server.mail.forward_to_pending(w, now);
                Forwarding::Overshot
            }
            Err(Failure::Refused(why)) => {
                let _ = server.mail.forward_to_pending(w, now);
                Forwarding::Failed(why)
            }
            Err(Failure::TooComplex) => {
                let _ = too_complex(server, &me, w).and_then(|()| server.mail.forwarded(w));
                Forwarding::TooComplex
            }
            Err(f @ (Failure::Rejected | Failure::Down(_))) => {
                server.mail.heard_from(&w.server, Contact::Down);
                let _ = server.mail.forward_to_pending(w, now);
                if let Failure::Down(why) = f { Forwarding::Failed(why) } else { Forwarding::Rejected }
            }
        };
        server.mail.log.write(|| log::forwarding(&me, &w.message, &w.server, how));
    }
}

/// Tell the sender of a message that an old Mail Service can't be given it
/// (`GenerateReportForTooComplex`).
fn too_complex(server: &Server, me: &Name, w: &Waiting) -> Result<(), crate::prefix::Error> {
    let router = Router { store: &server.mail, db: &server.chs, here: me, network: Some(&server.client) };
    router.give_up(&w.message, &w.recipients, Reason::TooComplex)
}

/// Tell the servers that forwarded mail here for users whose mailboxes are
/// elsewhere to look those up again (`MSSiteCacheImpl.SendCacheFlush`).
pub fn flush_stale(server: &Arc<Server>) {
    let stale = server.mail.take_stale();
    if stale.is_empty() {
        return;
    }
    let s = server.clone();
    std::thread::spawn(move || {
        for (them, user) in stale {
            let to = them.to_string();
            let mut args = Writer::default();
            user.write(&mut args);
            let args = args.done();
            if !s.mail.is_down(&to) && ask(&s, &them, SEND_CACHE_FLUSH, |_| (args.clone(), args.clone())).is_none() {
                s.mail.heard_from(&to, Contact::Down);
            }
        }
    });
}

/// Ask the Mail Services spoken to since boot if they are up, when it is
/// time (`ProdServers`).
pub fn ask_due(server: &Arc<Server>, now: i64) {
    let f = &server.mail.forward;
    let next = f.ask_next.load(Ordering::Relaxed);
    if next == 0 {
        f.ask_next.store(now + ASK_WAIT, Ordering::Relaxed);
    }
    if next == 0 || now < next || f.asking.swap(true, Ordering::AcqRel) {
        return;
    }
    f.ask_next.store(now + ASK_WAIT, Ordering::Relaxed);
    let s = server.clone();
    std::thread::spawn(move || {
        for (name, _) in s.mail.contacted() {
            s.mail.heard_from(&name, if is_up(&s, &name) { Contact::Up } else { Contact::Down });
        }
        s.mail.forward.asking.store(false, Ordering::Release);
    });
}

/// Call another Mail Service with the arguments of versions 3 and 2 that
/// `args` gives for its distinguished name: its results, if it answers.
fn ask(server: &Server, them: &Name, procedure: u16, args: impl Fn(&Name) -> (Vec<u8>, Vec<u8>)) -> Option<Vec<u8>> {
    let (name, at) = clearinghouse::locate(&server.client, &server.chs, them, None)?;
    let (new, old) = args(&name);
    let mut line = Courier::open(&server.client, at).ok()?;
    let mut reply = line.call(PROGRAM, 3, procedure, &new, None);
    if matches!(&reply, Ok(Reply::Reject { reason: NO_SUCH_VERSION, args }) if wants_old_version(args)) {
        reply = line.call(PROGRAM, 2, procedure, &old, None);
    }
    line.close();
    match reply {
        Ok(Reply::Return { results, .. }) => Some(results),
        Ok(Reply::Abort { .. } | Reply::Reject { .. }) | Err(_) => None,
    }
}

/// Whether a Mail Service is up and takes forwarded mail
/// (`MSInterserverImpl.QueryUp`): version 3 [server, asker, whether the
/// asker takes mail], or version 2 `[server]`.
fn is_up(server: &Server, name: &str) -> bool {
    let me = Name::parse(&server.name(), &Name::default());
    let results = ask(server, &Name::parse(name, &me), QUERY_UP, |them| {
        let (mut new, mut old) = (Writer::default(), Writer::default());
        them.write(&mut old);
        them.write(&mut new);
        me.write(&mut new);
        new.bool(server.mail.policy.would_allow(Op::ServerInput).is_ok());
        (new.done(), old.done())
    });
    results.is_some_and(|r| Reader::new(&r).bool() == Ok(true))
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

/// Why another Mail Service did not take all the queued mail
/// (`OffloadTheMessages`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotOffloaded {
    Unavailable,
    Busy,
    NoRoom,
    Trouble,
}

impl From<Failure> for NotOffloaded {
    fn from(f: Failure) -> NotOffloaded {
        match f {
            Failure::Down(_) | Failure::Rejected => NotOffloaded::Unavailable,
            Failure::Busy => NotOffloaded::Busy,
            Failure::Overshot => NotOffloaded::NoRoom,
            Failure::Refused(_) | Failure::TooComplex => NotOffloaded::Trouble,
        }
    }
}

/// Send every message on the forward and pending queues to one Mail
/// Service, which routes them from there.  What it took is off the queues,
/// also when it does not take them all.
pub fn offload(server: &Server, to: &Name) -> Result<(), NotOffloaded> {
    let trouble = |_| NotOffloaded::Trouble;
    let me = Name::parse(&server.name(), &Name::default());
    let send = |w: &Waiting| match send_one(server, w) {
        Err(Failure::TooComplex) => too_complex(server, &me, w).map_err(trouble),
        sent => sent.map_err(NotOffloaded::from),
    };
    let to = to.to_string();
    if !is_up(server, &to) {
        return Err(NotOffloaded::Unavailable);
    }
    for w in server.mail.due_to_forward(i64::MAX).map_err(trouble)? {
        send(&Waiting { server: to.clone(), ..w.clone() })?;
        server.mail.off_forward_queue(&w).map_err(trouble)?;
        server.mail.collect(w.message.id).map_err(trouble)?;
    }
    for p in server.mail.due_pending(i64::MAX).map_err(trouble)? {
        send(&Waiting { server: to.clone(), message: p.message.clone(), recipients: p.recipients.clone(), since: p.since })?;
        for r in &p.recipients {
            server.mail.off_pending_queue(p.message.id, r).map_err(trouble)?;
        }
        server.mail.collect(p.message.id).map_err(trouble)?;
    }
    Ok(())
}

fn send_one(server: &Server, w: &Waiting) -> Result<(), Failure> {
    let me = Name::parse(&server.name(), &Name::default());
    let Peer { name: them, at, credentials } = peer(server, &me, &Name::parse(&w.server, &me)).map_err(Failure::Down)?;
    let m = &w.message;
    let unread = |e: crate::prefix::Error| Failure::Refused(e.to_string());
    let content = server.mail.content(m, &[]).map_err(unread)?;
    let mut line = Courier::open(&server.client, at).map_err(|e| Failure::Down(e.to_string()))?;
    let args = arguments(&me, &them, m, content.len(), &credentials);
    let mut reply = line.call_with(PROGRAM, 3, FORWARD_MESSAGE, &args, Some(&mut content.after(stream_head(&me, m, &w.recipients))));
    if matches!(&reply, Ok(Reply::Reject { reason: NO_SUCH_VERSION, args }) if wants_old_version(args)) {
        if super::old::reports_deliveries(m) {
            line.close();
            return Err(Failure::TooComplex);
        }
        let parts: Vec<Vec<u8>> = (0..m.parts.len()).map(|n| server.mail.part(m, n)).collect::<Result<_, _>>().map_err(unread)?;
        let content = super::old::content(&server.chs, m, parts).file;
        let args = old_arguments(&me, &them, m, content.len(), &credentials);
        reply = line.call(PROGRAM, 2, FORWARD_MESSAGE, &args, Some(&old_stream(&me, m, &w.recipients, &content)));
    }
    line.close();
    match reply {
        Ok(Reply::Return { results, .. }) => match Reader::new(&results).word() {
            Ok(ACCEPTED) => Ok(()),
            Ok(TOO_BUSY) => Err(Failure::Busy),
            Ok(HEAP_SHORT) => Err(Failure::Rejected),
            Ok(NO_ROOM | TOO_LONG) => Err(Failure::Overshot),
            Ok(n) => Err(Failure::Down(format!("it answered {n}"))),
            Err(_) => Err(Failure::Down("its answer was cut short".into())),
        },
        Ok(Reply::Abort { error, .. }) => Err(Failure::Down(format!("error {error}"))),
        Ok(Reply::Reject { reason, .. }) => Err(Failure::Down(format!("it rejected the call ({reason})"))),
        Err(e) => Err(Failure::Down(e.to_string())),
    }
}

/// `DoesRemoteWantOldVersion`: 2 is among the versions a noSuchVersion
/// names.  Services 11.0 offers 1 to 2.
fn wants_old_version(range: &[u8]) -> bool {
    let r = &mut Reader::new(range);
    matches!((r.word(), r.word()), (Ok(low), Ok(high)) if (low..=high).contains(&2))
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
fn arguments(me: &Name, them: &Name, m: &crate::mail::Message, size: u64, credentials: &[u8]) -> Vec<u8> {
    let mut w = Writer::default();
    them.write(&mut w);
    me.write(&mut w);
    w.long(size as u32);
    let (postmark, id) = origin(me, m);
    w.bytes(&postmark).bytes(&id);
    w.word(m.parts.len() as u16).word(m.priority() as u16).bool(false).bytes(credentials).word(1);
    w.done()
}

/// The whole of version 3's stream, for a test to give a receiver.
#[cfg(test)]
pub(super) fn stream(me: &Name, m: &crate::mail::Message, to: &[Recipient], content: &[u8]) -> Vec<u8> {
    [&stream_head(me, m, to), content].concat()
}

/// Version 3's stream: each recipient as an `SLName` (tag 0, Recipient
/// [RName, id, report], an empty RName), an empty one, the envelope; the
/// content as posted follows it.
pub(super) fn stream_head(me: &Name, m: &crate::mail::Message, to: &[Recipient]) -> Vec<u8> {
    let mut w = Writer::default();
    let nobody = Recipient { name: Name::default(), id: 0, report: Report::Never };
    for r in to.iter().chain([&nobody]) {
        w.word(0);
        super::write_rname(&mut w, &r.name);
        w.word(r.id).word(r.report as u16);
        super::write_rname(&mut w, &nobody.name);
    }
    w.bytes(&super::envelope(me, m));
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
            w.long(m.xerox_time(m.posted))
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
    w.word(0).bytes(&super::gateway::envelope(me, m, content.len(), &[])).bytes(content);
    w.done()
}

#[cfg(test)]
pub(crate) mod tests;
