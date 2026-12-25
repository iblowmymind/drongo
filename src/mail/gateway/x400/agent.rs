//! The message transfer agent: sending what waits for each partner, and
//! taking what partners send (Services 11.2 `MGWX400QueueReaderImpl`,
//! `MGWX400ReceiverImpl`).

use super::p1::{DeliveryReport, Domain, Envelope, Failure, MessageId, Mpdu, Origin, Outcome, Passed, Reported};
use super::rts::{Asked, Refusal, Session, Trouble};
use super::{convert, names, p1, p2, Own, Partner, Sent};
use crate::chs::Name;
use crate::mail::gateway::{Waiting, RETRY};
use crate::mail::rname::{Gateway, RName};
use crate::mail::routing::{optional_item, Priority, Recipient, Report as Wanted};
use crate::mail::{heading, Message, Store};
use crate::prefix::Error;
use crate::server::Server;
use crate::store::now_unix;
use crate::xns::courier::Writer;
use crate::xns::mail::report::{self, About, Delivered, NonDelivered, Reason};
use crate::xns::mail::routing::{Mail, Router, Routes};
use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

const SOURCE: &str = "Mail Service";
const DAY: i64 = 24 * 60 * 60;
/// How long a report of a message that went out is waited for, and the
/// messages that came are known.
const REPORT_WAIT: i64 = 7 * DAY;
pub(super) const REMEMBERED: i64 = 30 * DAY;
/// The largest message sent.
const MAX_SENT: u64 = 32 * 1024 * 1024;

/// The envelope item a message from X.400 keeps its `Origin` in, which a
/// report about it needs (a number of Drongo's own), and the one with the
/// priority.
const ORIGIN: u32 = 0x4452_0400;
const PRIORITY: u32 = 14;

/// X.411's reasons for a message not delivered, and Xerox's
/// (`MGWMessageConversionImplD` entries 27 and 28).
fn failure(reason: u16) -> Failure {
    let (reason, diagnostic) = match reason {
        1 => (1, Some(4)),
        2 => (1, Some(11)),
        3 => (1, Some(5)),
        5 => (1, Some(7)),
        6 => (1, Some(1)),
        8 => (2, Some(6)),
        12 => (0, Some(16)),
        _ => (1, Some(0)),
    };
    Failure { reason, diagnostic }
}

fn reason(f: Failure) -> Reason {
    match f.diagnostic {
        Some(0) => Reason::NoSuchRecipient,
        Some(1) => Reason::Ambiguous,
        Some(2..=4) => Reason::Transient,
        Some(5) => Reason::Timeout,
        Some(7) => Reason::TooLong,
        Some(11) => Reason::IllegalName,
        Some(16) => Reason::TooManyRecipients,
        _ if f.reason == 0 => Reason::Transient,
        _ => Reason::TooComplex,
    }
}

/// What went wrong, in the message texts.
fn words(t: &Trouble) -> &'static str {
    match t {
        Trouble::Line(e) => match e.kind() {
            ErrorKind::TimedOut | ErrorKind::WouldBlock => "Transport timeout.",
            ErrorKind::ConnectionRefused | ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable => "NSAP address currently unreachable.",
            ErrorKind::NotFound | ErrorKind::InvalidInput => "NSAP address unknown.",
            _ => "Transport problem.",
        },
        Trouble::Refused(Some(Refusal::Busy)) => "Too busy.",
        Trouble::Refused(Some(Refusal::Validation)) => "Authentication failure.",
        Trouble::Refused(Some(Refusal::Mode)) => "Unacceptable mode",
        Trouble::Refused(Some(Refusal::CannotRecover) | None) => "RTS error.",
        Trouble::Aborted => "RTS remote protocol error.",
        Trouble::NotTaken => "RTS temporary problem.",
        Trouble::Nonsense => "RTS protocol error.",
    }
}

fn here(server: &Server) -> Name {
    Name::parse(&server.name(), &Name::default())
}

/// Send what waits for each partner, but not to one that couldn't be
/// reached in the last 15 minutes, and stop waiting for old reports.
pub fn send_due(server: &Arc<Server>, now: i64) {
    let m = &server.mail;
    let Some(own) = m.x400_own() else { return };
    for p in m.x400_partners().unwrap_or_default() {
        let recent = p.transfers.failure.is_some() && p.transfers.last_attempt.is_some_and(|t| now - t < RETRY && now >= t);
        let phone = p.line();
        if recent || m.calling(&phone) || !m.waits_for(&phone) {
            continue;
        }
        let (s, own) = (server.clone(), own.clone());
        std::thread::spawn(move || send(&s, &own, &p));
    }
    if let Ok(n @ 1..) = m.forget_x400_sent(now - REPORT_WAIT) {
        server.log(SOURCE, &format!("A report for {n} X.400 recipients has timed out.  Report suppressed."));
    }
}

/// Send a partner what waits for it now, and give up what waited too long.
pub(super) fn send(server: &Server, own: &Own, p: &Partner) {
    let m = &server.mail;
    let phone = p.line();
    let Ok(r) = m.gateway.alone(&phone, || transfer(server, own, p)) else { return };
    let now = now_unix();
    let noted = m.note_x400_attempt(&p.code, now, r.as_ref().err().map(words)).and_then(|()| if r.is_err() { give_up_old(server, &phone, now) } else { Ok(()) });
    if let Err(t) = &r {
        m.gateway.link_failures.fetch_add(1, Ordering::Relaxed);
        let what = if matches!(t, Trouble::Refused(_)) { "RTS connection to {} was refused" } else { "OSI transfer to {} failed" };
        server.log_failure(SOURCE, &format!("{}: {}", what.replace("{}", &p.code), words(t)));
    }
    if let Err(e) = noted {
        server.log_failure(SOURCE, &format!("Mail Gateway: {e}"));
    }
}

fn give_up_old(server: &Server, phone: &str, now: i64) -> Result<(), Error> {
    let m = &server.mail;
    for w in m.waiting(phone)? {
        if m.timed_out(&w.message, w.since, now) {
            give_up(server, phone, &w, Reason::Timeout)?;
        }
    }
    Ok(())
}

fn give_up(server: &Server, phone: &str, w: &Waiting, why: Reason) -> Result<(), Error> {
    let m = &server.mail;
    let here = here(server);
    Router { store: m, db: &server.chs, here: &here, network: None }.give_up(&w.message, &w.to, why)?;
    m.sent(phone, w.message.id)
}

fn transfer(server: &Server, own: &Own, p: &Partner) -> Result<(), Trouble> {
    let m = &server.mail;
    let phone = p.line();
    let database = |e: Error| Trouble::Line(std::io::Error::other(e));
    let address = std::net::ToSocketAddrs::to_socket_addrs(p.address.as_str())?.next().ok_or(ErrorKind::NotFound).map_err(std::io::Error::from)?;
    let tcp = TcpStream::connect_timeout(&address, Duration::from_secs(30))?;
    let (mut session, who) = Session::open(tcp, (own.selector.as_bytes(), p.selector.as_bytes()), &own.agent, now_unix())?;
    if !p.agent.name.is_empty() && !is(&who, p) {
        session.close();
        return Err(Trouble::Refused(Some(Refusal::Validation)));
    }
    let domain = m.x400_domain(own);
    let mut all_taken = true;
    for w in m.waiting(&phone).map_err(database)? {
        let made = if w.message.contents_type == heading::REPORT { Ok(make_report(m, &w.message, &domain)) } else { make_message(m, &w, &domain, p) };
        let mpdu = match made {
            Ok(Some(b)) => b,
            // Nobody waits for this report.
            Ok(None) => {
                m.sent(&phone, w.message.id).map_err(database)?;
                continue;
            }
            Err(e) => {
                server.log_failure(SOURCE, &format!("Unable to convert XNS message: {e}"));
                give_up(server, &phone, &w, Reason::TooComplex).map_err(database)?;
                continue;
            }
        };
        match session.send(&mpdu) {
            Ok(()) => {}
            Err(Trouble::NotTaken) => {
                all_taken = false;
                continue;
            }
            Err(t) => return Err(t),
        }
        m.gateway.count_sent(mpdu.len() as u64);
        m.sent(&phone, w.message.id).map_err(database)?;
        server.log(SOURCE, &format!("X.400 message sent to {}", p.code));
    }
    session.close();
    if all_taken { Ok(()) } else { Err(Trouble::NotTaken) }
}

/// Whether an agent is the one the partner is known to have.
fn is(who: &super::rts::Agent, p: &Partner) -> bool {
    who.name.eq_ignore_ascii_case(&p.agent.name) && who.password == p.agent.password
}

/// The name in X.400 of anyone named here.
fn known_as(m: &Store, n: &Name, own: &Domain) -> Gateway {
    m.x400_route(n).map(|(g, _)| g).or_else(|| m.x400_named(n)).map_or_else(|| names::abroad(n, own), |g| printable(&g))
}

/// A name a user typed, in the characters X.400 has.
fn printable(g: &Gateway) -> Gateway {
    let p = |s: &String| if s.trim().is_empty() { s.clone() } else { names::printable(s) };
    Gateway {
        country: p(&g.country),
        administration: p(&g.administration),
        private: p(&g.private),
        organization: p(&g.organization),
        units: g.units.iter().map(p).collect(),
        person: crate::mail::rname::Person::Parts(g.person.parts().map(|s| p(&s))),
        specific: g.specific.iter().map(|(k, v)| (p(k), p(v))).collect(),
    }
}

/// The message as it goes to a partner, noting whom a report is wanted of.
fn make_message(m: &Store, w: &Waiting, own: &Domain, partner: &Partner) -> Result<Option<Vec<u8>>, Error> {
    let message = &w.message;
    if message.contents_type != heading::STANDARD_MESSAGE || message.parts.iter().map(|p| u64::from(p.1)).sum::<u64>() > MAX_SENT {
        return Err(std::io::Error::other("Invalid message.").into());
    }
    let abroad = |n: &Name| known_as(m, n, own);
    // The same each time it is tried.
    let local = format!("{:08X}.{:X}", message.posted, message.id);
    let p2 = convert::outgoing(message, &local, &abroad, &|n| m.part(message, n))?;
    let subject: String = p2.subject.chars().filter(|c| c.is_ascii_alphanumeric()).take(7).collect();
    let now = now_unix();
    let envelope = Envelope {
        id: MessageId { domain: own.clone(), local: local.clone() },
        originator: abroad(&Name::parse(&message.originator, &Name::default())),
        content_id: Some(format!("{:08X} {subject}", message.id as u32).trim_end().into()),
        priority: message.priority(),
        disclose: true,
        recipients: (1..).zip(&w.to).map(|(number, r)| p1::Recipient { name: abroad(&r.name), number, responsible: true, report: r.report }).collect(),
        trace: vec![Passed { domain: own.clone(), at: now }],
    };
    for (number, r) in (1..).zip(&w.to).filter(|(_, r)| r.report != Wanted::Never) {
        m.note_x400_sent(&local, &partner.code, number, &Sent { message: message.id, recipient: r.clone() }, now)?;
    }
    Ok(Some(p1::user(&envelope, p2::kinds(&p2), &p2::encode(&p2))))
}

/// The report of what became here of a message from X.400, as X.400 has
/// it; None for a report of any other.
fn make_report(m: &Store, message: &Message, own: &Domain) -> Option<Vec<u8>> {
    let item = optional_item(&message.optional, report::ITEM)?;
    let r = report::Report::read(&item)?;
    let origin = optional_item(r.original, ORIGIN).and_then(|v| Origin::read(&unpadded(v)).ok())?;
    let About::Recipients { delivered, failed } = r.about().ok()? else { return None };
    let who = |n: &RName| match n {
        RName::Xns(n) => known_as(m, n, own),
        RName::Gateway(g) => printable(g),
    };
    let recipient = |n: &RName, id: u16| p1::Recipient { name: who(n), number: id.into(), responsible: true, report: Wanted::NonDelivery };
    let recipients = delivered
        .iter()
        .map(|d| {
            let at = crate::xns::netmgt::unix_time(d.at) - message.clock_offset;
            Reported { recipient: recipient(&d.who, d.id), arrived: at, outcome: Outcome::Delivered(at) }
        })
        .chain(failed.iter().map(|f| Reported { recipient: recipient(&f.who, f.id), arrived: message.posted, outcome: Outcome::Failed(failure(f.reason)) }))
        .collect();
    Some(p1::report(&DeliveryReport {
        id: MessageId { domain: own.clone(), local: format!("{:08X}.{:X}", message.posted, message.id) },
        to: origin.originator,
        trace: vec![Passed { domain: own.clone(), at: now_unix() }],
        about: origin.id,
        content_id: origin.content_id,
        recipients,
    }))
}

/// An envelope item is whole words, so one of odd length says its own.
fn padded(b: &[u8]) -> Vec<u8> {
    let text: String = b.iter().map(|b| char::from(*b)).collect();
    Writer::default().string(&text).done()
}

fn unpadded(v: Vec<u8>) -> Vec<u8> {
    crate::xns::courier::Reader::new(&v).string().map(|s| s.chars().map(|c| c as u32 as u8).collect()).unwrap_or_default()
}

/// Take what a partner that connected sends.
pub fn answer(server: &Weak<Server>, tcp: TcpStream, stop: &AtomicBool) -> std::io::Result<()> {
    let from = tcp.peer_addr().map_or_else(|_| "?".into(), |a| a.to_string());
    let fail = |s: &Server, who: &str, t: &Trouble| s.log_failure(SOURCE, &format!("OSI reception from {who} failed: {}", words(t)));
    let asked = Asked::hear(tcp);
    let Some(s) = server.upgrade() else { return Ok(()) };
    let mut asked = match asked {
        Ok(a) => a,
        Err(t) => {
            fail(&s, &from, &t);
            return Ok(());
        }
    };
    let Some(own) = s.mail.x400_own() else { return Ok(()) };
    let known = s.mail.x400_partners().unwrap_or_default().into_iter().find(|p| is(&asked.agent, p));
    let selected = own.selector.is_empty() || own.selector.as_bytes() == asked.selector;
    let Some(partner) = known.filter(|_| selected) else {
        s.log_failure(SOURCE, &format!("RTS connection from {} rejected: Authentication failure.", if asked.agent.name.is_empty() { &from } else { &asked.agent.name }));
        let _ = asked.refuse(Refusal::Validation);
        return Ok(());
    };
    drop(s);
    let mut session = match asked.accept(&own.agent) {
        Ok(s) => s,
        Err(_) => return Ok(()),
    };
    while !stop.load(Ordering::SeqCst) {
        let received = session.receive();
        let Some(s) = server.upgrade() else { break };
        let r = match received {
            Ok(None) => break,
            Ok(Some(r)) => r,
            Err(t) => {
                fail(&s, &partner.code, &t);
                break;
            }
        };
        let size = r.message.len() as u64;
        let told = match take(&s, &own, &partner, &r.message) {
            Ok(()) => {
                s.mail.gateway.count_received(size);
                r.keep()
            }
            Err(why) => {
                s.log_failure(SOURCE, &format!("Unable to convert X.400 message: {why}"));
                r.refuse()
            }
        };
        if let Err(t) = told {
            fail(&s, &partner.code, &t);
            break;
        }
    }
    Ok(())
}

/// Take one message, report or probe; why it can't be, in the message
/// texts.
fn take(server: &Server, own: &Own, partner: &Partner, mpdu: &[u8]) -> Result<(), String> {
    let database = |e: Error| e.to_string();
    match p1::decode(mpdu).map_err(|_| "Cannot deserialize X.400 message.")? {
        Mpdu::User(e, content) => {
            let id = format!("{}/{}/{}/{}/{}", e.id.domain.country, e.id.domain.administration.trim(), e.id.domain.private, e.id.local, e.recipients.iter().filter(|r| r.responsible).map(|r| r.number.to_string()).collect::<Vec<_>>().join(","));
            if server.mail.x400_taken(&id).map_err(database)? {
                return Ok(());
            }
            deliver(server, own, &e, content).map_err(database)?;
            server.mail.note_x400_taken(&id, now_unix()).map_err(database)?;
            server.log(SOURCE, &format!("X.400 message received from {}", partner.code));
            Ok(())
        }
        Mpdu::Report(r) => {
            heard(server, partner, &r).map_err(database)?;
            server.log(SOURCE, &format!("X.400 report received from {}", partner.code));
            Ok(())
        }
        Mpdu::Probe(who) => {
            server.log(SOURCE, &format!("Probe received for {who}. Probe suppressed."));
            Ok(())
        }
    }
}

/// Deliver a message to those of its recipients who are here; its sender
/// hears of the others, as of one from any other gateway.
fn deliver(server: &Server, own: &Own, e: &Envelope, content: Vec<u8>) -> Result<(), Error> {
    let m = &server.mail;
    let domain = m.x400_domain(own);
    let name = |g: &Gateway| names::here(g, &domain).unwrap_or_else(|| m.x400_name(g));
    let sender = m.x400_name(&e.originator);
    let to: Vec<Recipient> = e.recipients.iter().filter(|r| r.responsible).map(|r| Recipient { name: name(&r.name), id: r.number as u16, report: r.report }).collect();
    let me = to.first().map(|r| r.name.to_string()).unwrap_or_default();
    let parts = match p2::decode(&content) {
        Ok(p2::Content::Message(p2)) => convert::incoming(&p2, &sender.to_string(), &me, &|g| name(g).to_string()),
        Ok(p2::Content::Status) => {
            server.log(SOURCE, &format!("Status Report report received from {}. Status Report Suppressed.", e.originator));
            return Ok(());
        }
        Err(_) => convert::unreadable(content, &sender.to_string(), &me),
    };
    let origin = Origin { id: e.id.clone(), content_id: e.content_id.clone(), originator: e.originator.clone() }.encode();
    let mut optional = Writer::default();
    optional.word(2);
    let priority = if e.priority == Priority::Unspecified { Priority::Normal } else { e.priority };
    for (kind, value) in [(PRIORITY, Writer::default().word(priority as u16).done()), (ORIGIN, padded(&origin))] {
        optional.long(kind).word((value.len() / 2) as u16).bytes(&value);
    }
    let here = here(server);
    let router = Router { store: m, db: &server.chs, here: &here, network: None };
    let mut routes = router.routes(Some(&sender), &to);
    routes.refuse_gateways();
    router.send_routed(Mail { originator: Some(&sender), return_to: Some(&sender), contents_type: heading::STANDARD_MESSAGE, optional: &optional.done(), parts: &parts }, routes).map(|_| ())
}

/// Tell the senders here what a report says of their message.
fn heard(server: &Server, partner: &Partner, r: &DeliveryReport) -> Result<(), Error> {
    let m = &server.mail;
    let mut about: Vec<(i64, Routes)> = Vec::new();
    for told in &r.recipients {
        let Some(sent) = m.settle_x400_sent(&r.about.local, &partner.code, told.recipient.number)? else { continue };
        let at = about.iter().position(|(id, _)| *id == sent.message).unwrap_or_else(|| {
            about.push((sent.message, Routes::default()));
            about.len() - 1
        });
        let routes = &mut about[at].1;
        match told.outcome {
            Outcome::Delivered(at) if sent.recipient.report == Wanted::All => routes.good.push(Delivered { recipient: sent.recipient, at }),
            Outcome::Delivered(_) => {}
            Outcome::Failed(f) => routes.bad.push(NonDelivered { recipient: sent.recipient, reason: reason(f) }),
        }
    }
    let here = here(server);
    let router = Router { store: m, db: &server.chs, here: &here, network: None };
    for (id, routes) in about {
        if let Some(message) = m.message(id)? {
            router.report(&message, &routes)?;
        }
        m.collect(id)?;
    }
    Ok(())
}
