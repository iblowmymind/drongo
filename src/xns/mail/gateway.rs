//! The External Mail Gateway over the internetwork: how a Mail Service
//! hands mail for a foreign domain to the gateway of another network of
//! Mail Services that it reaches without a telephone (a foreign gateway
//! entered as `!name`), and takes such mail (Services 11.0
//! `MGWQueueReaderImpl` and `MGWStreamImpl`; Services 11.2 speaks the same
//! to any gateway it reaches this way).
//!
//! It is a Sequenced Packet Protocol connection to socket 22, without
//! Courier calls or credentials.  Each message is the names it is for, its
//! old envelope and its old contents, as long as the envelope says; the
//! last one ends with an end of message.  After each the other side answers
//! one byte, 1 for taken or 2 for refused, and closes when it refused.

use super::super::client::{self, clearinghouse, Spp};
use super::super::courier::{Malformed, Reader, Writer};
use super::super::idp::Addr;
use super::super::spp::{Client, Out};
use super::interserver;
use super::report::Reason;
use super::routing::Router;
use super::log::Gateway;
use super::{log, old, Service, MESSAGE_ID};
use crate::xns::spp::SST_END;
use crate::chs::Name;
use crate::mail::gateway::NETWORK_MARK;
use crate::mail::policy::Op;
use crate::mail::routing::{items, optional_item, Recipient, Report, PENDING_WAIT};
use crate::mail::{Message, Store};
use crate::server::Server;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const SOCKET: u16 = 22;
/// The answers to a message.
const TAKEN: u8 = 1;
const REFUSED: u8 = 2;
/// The envelope item of those a gateway has sent the message to already: a
/// list of recipients, in an old envelope of names.
pub(super) const SERVED: u32 = 8;
/// The most names a message is for (`MGWQueueMgmtImpl`), and the most bytes
/// of them and the envelope.
const MAX_NAMES: u16 = 10_000;
const MAX_HEAD: usize = 1 << 20;
/// How long the answer to a message may take.
const ANSWER: Duration = Duration::from_millis(54_464);

/// Where the gateway entered as `!text` is: a network address
/// (`network.host.`) or the name of a Mail Service; or what is wrong.
pub fn address(server: &Server, text: &str) -> Result<Addr, &'static str> {
    if let Some((net, host)) = crate::exec::format::parse_address(text) {
        return Ok(Addr { net: net.to_be_bytes(), host, socket: SOCKET });
    }
    let (domain, organization) = server.domain();
    let name = Name::parse(text.trim(), &Name::new("", &domain, &organization));
    if name.object.is_empty() {
        return Err("ERROR: Problem scanning name or address.");
    }
    let (_, at) = clearinghouse::locate(&server.client, &server.chs, &name, None).ok_or("ERROR: Problem finding address for that name.")?;
    Ok(Addr { socket: SOCKET, ..at })
}

/// The gateway entered as `!text` as it is kept, a name in full.
pub fn number(server: &Server, text: &str) -> String {
    let text = text.trim();
    let text = if crate::exec::format::parse_address(text).is_some() { text.to_string() } else { server.qualify(text) };
    format!("{NETWORK_MARK}{text}")
}

/// Those a gateway has sent a message to.
fn served(optional: &[u8]) -> Vec<Name> {
    let Some(v) = optional_item(optional, SERVED) else { return Vec::new() };
    let r = &mut Reader::new(&v);
    let mut names = Vec::new();
    for _ in 0..r.word().unwrap_or(0) {
        let Ok(n) = super::read_rname(r) else { break };
        if r.word().and_then(|_| r.word()).is_err() {
            break;
        }
        names.extend(n);
    }
    names
}

fn name_list(names: &[Name]) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(names.len() as u16);
    for n in names {
        n.write(&mut w);
    }
    w.done()
}

fn read_name_list(r: &mut Reader) -> Result<Vec<Name>, Malformed> {
    (0..r.count(MAX_NAMES)?).map(|_| Name::read(r)).collect()
}

/// Item [`SERVED`] of an old envelope as a message keeps it.
pub(super) fn served_from_old(value: &[u8]) -> Result<Vec<u8>, Malformed> {
    let names = read_name_list(&mut Reader::new(value))?;
    let mut w = Writer::default();
    w.word(names.len() as u16);
    for (id, n) in (0..).zip(&names) {
        super::write_rname(&mut w, n);
        w.word(id).word(Report::NonDelivery as u16);
    }
    Ok(w.done())
}

/// What goes before a message's contents: the names it is for, without
/// those served already, and its old envelope, which says that these now
/// are; none if nobody is left.
fn head(me: &Name, m: &Message, to: &[Recipient], size: usize) -> Option<Vec<u8>> {
    let served = served(&m.optional);
    let new: Vec<Name> = to.iter().map(|r| r.name.clone()).filter(|n| !served.iter().any(|s| s.same(n))).take(MAX_NAMES.into()).collect();
    (!new.is_empty()).then(|| [name_list(&new), envelope(me, m, size, &new)].concat())
}

/// A message's old envelope as Mail Services see it: with those a gateway
/// has sent it to already, and those it is sent to `now`.
pub(super) fn envelope(me: &Name, m: &Message, size: usize, now: &[Name]) -> Vec<u8> {
    let mut all = served(&m.optional);
    all.extend_from_slice(now);
    all.truncate(MAX_NAMES.into());
    let mut envelope = items(&old::envelope(me, m, size));
    if !all.is_empty() {
        envelope.push((SERVED, name_list(&all)));
    }
    super::sequence(&envelope)
}

/// A call to a foreign gateway.
struct Call<'a> {
    line: Spp,
    store: &'a Store,
    phone: &'a str,
}

impl<'a> Call<'a> {
    fn open(server: &'a Server, phone: &'a str, at: Addr) -> Result<Call<'a>, String> {
        let line = Spp::connect(&server.client, at).map_err(|e| {
            match e {
                client::Error::NoAnswer => "Connection timed out",
                client::Error::Busy => "Too many connections",
                _ => "Connection rejected",
            }
            .to_string()
        })?;
        server.mail.log.write(|| log::gateway(Gateway::Opened, phone));
        Ok(Call { line, store: &server.mail, phone })
    }

    /// Send a message and hear whether it was taken.
    fn send(&mut self, bytes: &[u8], last: bool) -> Result<bool, String> {
        self.line.send(0, bytes, last).map_err(|_| "Link failed")?;
        let until = Instant::now() + ANSWER;
        while Instant::now() < until {
            let Some(d) = self.line.recv_within(Duration::from_millis(500)).map_err(|_| "Link failed")? else { continue };
            return match d.data[..] {
                [TAKEN] => Ok(true),
                [REFUSED] => Ok(false),
                _ => Err("Protocol error".into()),
            };
        }
        Err("Connection timed out".into())
    }

    fn close(self) {
        self.line.close();
        self.store.log.write(|| log::gateway(Gateway::Closed, self.phone));
    }
}

/// Send what waits for the foreign gateway `phone`, a call after another
/// when it refuses a message: how many it took, or the failure's words.
pub fn transfer(server: &Server, phone: &str, text: &str) -> Result<usize, String> {
    let full = |_| "Mail Service database full".to_string();
    let trouble = |_| "Unexpected problem.".to_string();
    let at = address(server, text).map_err(|_| "Invalid address")?;
    let m = &server.mail;
    let me = Name::parse(&server.name(), &Name::default());
    let router = Router { store: m, db: &server.chs, here: &me, network: Some(&server.client) };
    let waiting = m.waiting(phone).map_err(trouble)?;
    let mut call: Option<Call> = None;
    let mut sent = 0;
    for (n, w) in waiting.iter().enumerate() {
        let msg = &w.message;
        let id = log::message(&me, msg);
        if old::reports_deliveries(msg) {
            router.give_up(msg, &w.to, Reason::TooComplex).and_then(|()| m.sent(phone, msg.id)).map_err(full)?;
            continue;
        }
        let parts: Vec<Vec<u8>> = (0..msg.parts.len()).map(|n| m.part(msg, n)).collect::<Result<_, _>>().map_err(trouble)?;
        let content = old::content(&server.chs, msg, parts).file;
        let Some(mut bytes) = head(&me, msg, &w.to, content.len()) else {
            m.log.write(|| log::all_served(&id));
            m.sent(phone, msg.id).map_err(full)?;
            continue;
        };
        bytes.extend_from_slice(&content);
        let line = match &mut call {
            Some(c) => c,
            none => none.insert(Call::open(server, phone, at)?),
        };
        if line.send(&bytes, n + 1 == waiting.len())? {
            m.log.write(|| log::gateway(Gateway::Forwarded(&id), phone));
            m.sent(phone, msg.id).map_err(full)?;
            sent += 1;
        } else {
            m.log.write(|| log::gateway(Gateway::Refused(&id), phone));
            m.refused(phone, w, crate::store::now_unix() + PENDING_WAIT).map_err(full)?;
            call.take().into_iter().for_each(Call::close);
        }
    }
    call.into_iter().for_each(Call::close);
    Ok(sent)
}

/// What a message's head says, and where its contents start.
pub(crate) struct Head {
    to: Vec<Name>,
    envelope: Vec<(u32, Vec<u8>)>,
    size: usize,
    start: usize,
}

pub(crate) fn read_head(b: &[u8]) -> Result<Head, Malformed> {
    let r = &mut Reader::new(b);
    let to = read_name_list(r)?;
    let envelope = interserver::read_old_envelope(r)?;
    let size = envelope.iter().find(|(kind, _)| *kind == interserver::OLD_CONTENTS_SIZE).ok_or(Malformed)?;
    let size = Reader::new(&size.1).long()? as usize;
    Ok(Head { to, envelope, size, start: b.len() - r.rest().len() })
}

/// A call from another gateway.
pub struct Incoming {
    service: Arc<Service>,
    from: Addr,
    /// What has come of the message now arriving.
    got: Vec<u8>,
    head: Option<Head>,
}

impl Incoming {
    pub fn new(service: Arc<Service>, from: Addr) -> Incoming {
        let call = Incoming { service, from, got: Vec::new(), head: None };
        call.log(Gateway::Input);
        call
    }

    fn log(&self, what: Gateway) {
        self.service.store.log.write(|| log::gateway(what, &crate::exec::format::processor(self.from.host)));
    }

    /// Answer the message; after the last one, or one refused, the
    /// connection closes.
    fn answer(&mut self, taken: bool, last: bool) -> Vec<Out> {
        self.got = Vec::new();
        self.head = None;
        if last || !taken {
            self.log(Gateway::InputEnded);
        }
        let end = (last || !taken).then(|| Out { sst: SST_END, data: Vec::new(), eom: true, attention: false });
        [Out { sst: 0, data: vec![if taken { TAKEN } else { REFUSED }], eom: true, attention: false }].into_iter().chain(end).collect()
    }

    /// Put a whole message on its way.
    fn take(&self, head: &Head) -> Result<(), u16> {
        let store = &self.service.store;
        let _running = store.policy.begin(Op::ServerInput).map_err(|_| interserver::REFUSED)?;
        let to: Vec<Recipient> = (0..).zip(&head.to).map(|(id, name)| Recipient { name: name.clone(), id, report: Report::NonDelivery }).collect();
        let id = head.envelope.iter().find(|(kind, _)| *kind == MESSAGE_ID).map(|(_, v)| v.clone()).unwrap_or_default();
        self.service.take_from_gateway(to, &head.envelope, &self.got[head.start..])?;
        self.log(Gateway::Received(&log::id(&id)));
        Ok(())
    }
}

impl Client for Incoming {
    fn data(&mut self, _sst: u8, data: &[u8], eom: bool) -> Vec<Out> {
        self.got.extend_from_slice(data);
        if self.head.is_none() {
            self.head = read_head(&self.got).ok();
        }
        match self.head.take() {
            // The names or the envelope can't be read.
            None if eom || self.got.len() > MAX_HEAD => self.answer(false, true),
            None => Vec::new(),
            Some(h) if h.size > super::super::courier::MAX_BULK => self.answer(false, true),
            Some(h) if self.got.len() - h.start < h.size => {
                if eom {
                    return self.answer(false, true);
                }
                self.head = Some(h);
                Vec::new()
            }
            Some(h) => {
                let taken = self.got.len() - h.start == h.size && self.take(&h).is_ok();
                self.answer(taken, eom)
            }
        }
    }

    fn unfinished(&self) -> Option<String> {
        (!self.got.is_empty()).then(|| format!("{} bytes of a message came", self.got.len()))
    }
}

#[cfg(test)]
mod tests;
