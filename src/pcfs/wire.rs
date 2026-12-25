//! How PCs find the PC File Service and talk to it: IBM's NETBIOS as
//! carried by XNS (Services 11.0 `PCProtocolSessionServerImpl` and
//! `PCProtocolNameServerImpl`, and what the Xerox and Microsoft programs of
//! the PCs send).
//!
//! A PC broadcasts the name it calls to the call socket in a Packet
//! Exchange; the machine with that name answers with where to connect, and
//! the PC opens a Sequenced Packet connection there.  Each message, a
//! request or its answer, ends with an end of message.  Before a machine
//! takes a name it asks on the name socket whether another has it.

use super::service::{Call, Service};
use super::sharing::Program;
use super::smb;
use crate::xns::client::Endpoint;
use crate::xns::idp::{Addr, Here};
use crate::xns::spp::{self, Out};
use std::sync::Arc;
use std::time::Duration;

/// Where names are asked for.
pub const NAME_SOCKET: u16 = 83;
/// Where a machine is called by its name.
pub const CALL_SOCKET: u16 = 85;
/// Where the connections go.
pub const SOCKET: u16 = 80;

/// The client type of the service's own Packet Exchanges, and how long a
/// machine has to say that a name is its own.
const CLIENT_TYPE: u16 = 3000;
const NAME_WAIT: Duration = Duration::from_secs(1);
/// What a question for a name begins with, and its answer.
const WHO_HAS: u8 = 1;
const I_HAVE: u8 = 3;
const NAME: usize = 16;
/// The length of the messages about names and calls.
const LENGTH: usize = 40;
/// What a name is for, its sixteenth byte: a machine, or its files and
/// printers.
const KINDS: [u8; 2] = [0, 0x20];

/// A name as it goes on the network: fifteen characters and its kind.
fn field(name: &str, kind: u8) -> [u8; NAME] {
    let mut out = [b' '; NAME];
    for (to, b) in out.iter_mut().zip(name.bytes().take(NAME - 1)) {
        *to = b.to_ascii_uppercase();
    }
    out[NAME - 1] = kind;
    out
}

fn is_ours(asked: &[u8; NAME], name: &str) -> bool {
    KINDS.iter().any(|&k| asked.eq_ignore_ascii_case(&field(name, k)))
}

fn text(field: &[u8; NAME]) -> String {
    let shown: String = field[..NAME - 1].iter().map(|&b| char::from(b)).filter(|c| !c.is_control()).collect();
    shown.trim_end().to_string()
}

/// Whether another machine than `here` says that `name` is its own.  Later
/// PC programs say so on the name socket, where `service` listens, and not
/// to where the question came from.
pub fn is_taken(client: &Endpoint, here: [u8; 6], name: &str, service: Option<&Service>) -> bool {
    if let Some(s) = service {
        s.forget_claims();
    }
    let everyone = Addr { net: [0; 4], host: [0xFF; 6], socket: NAME_SOCKET };
    KINDS.iter().any(|&kind| {
        let asked = field(name, kind);
        let mut body = [0; LENGTH];
        body[0] = WHO_HAS;
        body[1..=NAME].copy_from_slice(&asked);
        client.exchange(&[everyone], CLIENT_TYPE, &body, NAME_WAIT).iter().any(|(at, a)| at.host != here && a.first() == Some(&I_HAVE) && a.get(1..=NAME) == Some(&asked[..]))
            || service.is_some_and(Service::is_claimed)
    })
}

/// A Packet Exchange's body: what goes before the message itself (the
/// exchange's ID and client type), and the message.
fn message(body: &[u8]) -> Option<(&[u8; 6], &[u8])> {
    body.split_first_chunk()
}

/// The answer to a question for a name, if it is the service's.  A machine
/// that says here that a name is its own means the one the service asked
/// for: later PC programs leave the name out.
pub fn name_asked(service: &Service, body: &[u8]) -> Option<Vec<u8>> {
    let (head, asked) = message(body)?;
    let (&what, rest) = asked.split_first()?;
    if what == I_HAVE {
        service.claim();
    }
    if what != WHO_HAS {
        return None;
    }
    is_ours(rest.first_chunk()?, &service.name).then(|| [&head[..], &[I_HAVE], rest].concat())
}

/// The answer to a call for the service, from the PC `host`.
pub fn called(service: &Service, here: Here, host: [u8; 6], body: &[u8]) -> Option<Vec<u8>> {
    let (head, call) = message(body)?;
    let (id, names) = call.split_first_chunk::<2>()?;
    let (ours, rest) = names.split_first_chunk::<NAME>()?;
    let caller = rest.first_chunk::<NAME>()?;
    if !is_ours(ours, &service.name) {
        return None;
    }
    service.called(host, Call { called: text(ours), caller: text(caller) });
    // Services sends the call back with the two bytes after the ID zero,
    // which say that it is taken; later PC programs read where to connect
    // in the bytes after them.
    let at = Addr { net: here.net, host: here.host, socket: SOCKET };
    let mut answer = [&id[..], &[0, 0], &at.bytes()].concat();
    answer.resize(LENGTH, 0);
    Some([&head[..], &answer].concat())
}

/// A PC's connection.
pub struct Connection {
    service: Arc<Service>,
    /// None if it may have no session: the connection ends at once.
    session: Option<u32>,
    /// What has come of the message now arriving.
    got: Vec<u8>,
}

impl Connection {
    pub fn new(service: Arc<Service>, from: Addr) -> Connection {
        Connection { session: service.begin(from.host), service, got: Vec::new() }
    }

    fn end(&mut self) -> Vec<Out> {
        if let Some(s) = self.session.take() {
            self.service.end(s);
        }
        self.got = Vec::new();
        vec![Out { sst: spp::SST_END, data: Vec::new(), eom: true, attention: false }]
    }
}

impl spp::Client for Connection {
    fn data(&mut self, _sst: u8, data: &[u8], eom: bool) -> Vec<Out> {
        let Some(session) = self.session else { return self.end() };
        if self.got.len() + data.len() > smb::MAX_MESSAGE {
            return self.end();
        }
        self.got.extend_from_slice(data);
        if !eom {
            return Vec::new();
        }
        let whole = std::mem::take(&mut self.got);
        // A PC that says what no PC program says is not listened to on.
        let Some(m) = smb::read(&whole) else { return self.end() };
        let done = self.service.answer(Program { session, process: m.process() }, m.tree(), &m.request);
        vec![Out { sst: 0, data: m.answer(done), eom: true, attention: false }]
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if let Some(s) = self.session {
            self.service.end(s);
        }
    }
}
