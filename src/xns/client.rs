//! The active end of XNS: Sequenced Packet Protocol connections this
//! server opens to another (XSIS 028112, section 7), and Courier calls
//! over them (XSIS 038112) — what Drongo uses to reach another server's
//! Clearinghouse, File or Mail Service.
//!
//! An [`Endpoint`] belongs to a server and outlives its time on the
//! network: each time the services go on the network it is attached to
//! that network, and packets for its sockets come to it.  Packets for
//! another network go through the Internetwork Routing Service's
//! circuits, or to the router on the Ethernet that last said it reaches
//! that network (routing information responses are listened to for that).

use super::courier::{FileSource, Reader, Writer, SST_BULK, SST_COURIER, VERSION};
use super::error;
use super::idp::{self, Addr, Here, Packet};
use super::outgoing::{Outgoing, Why, RESEND};
use super::rip;
use super::spool::Spool;
use super::spp::{SST_END, SST_END_REPLY};
use crate::chs::Name;
use crate::{PupNet, ET_XNS};
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

const SYSTEM: u8 = 0x80;
const SEND_ACK: u8 = 0x40;
const ATTENTION: u8 = 0x20;
const EOM: u8 = 0x10;
const HEADER: usize = 12;
/// Packets the other end may send beyond the next one expected.
const WINDOW: u16 = 7;
/// How long a connection waits for the other end to answer it at all.
const CONNECT: Duration = Duration::from_secs(10);
/// How long the other end may say nothing in an open connection.
const SILENCE: Duration = Duration::from_secs(30);
/// How often a quiet session asks whether the other end is still there.
const PROBE: Duration = Duration::from_secs(10);
/// Sockets for connections this server opens: above the well-known ones.
const FIRST_SOCKET: u16 = 0x4000;
/// How long after a request without a connection it is sent again.
const ASK_AGAIN: Duration = Duration::from_millis(250);
/// How long the Ethernet's routers have to say how to reach a network.
const ROUTE_WAIT: Duration = Duration::from_millis(250);
/// The most answers one such request takes.
const MAX_ANSWERS: usize = 64;
/// The most connections open at once.
const MAX_SOCKETS: usize = 64;
/// The most bytes of one Courier message, or of a bulk transfer taken into
/// memory; one into a file has no limit but the disk's.
const MAX_MESSAGE: usize = super::courier::MAX_BULK;
/// Bytes of a file read for the connection at a time.
const SEND_PIECE: usize = 64 * super::spp::MAX_DATA;

/// Why a connection or a call failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The services are not on a network.
    Detached,
    /// Too many connections are open.
    Busy,
    /// Nothing answered.
    NoAnswer,
    /// The other end stopped answering, or closed the connection.
    Lost,
    /// What came back was not the protocol.
    Protocol(&'static str),
    /// Too much data came back.
    TooLong,
    /// The file being sent could not be read to its end.
    Unreadable,
    /// The file being received could not be written.
    Unwritable(std::io::ErrorKind),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Error::Detached => "the services are not on a network",
            Error::Busy => "too many connections are open",
            Error::NoAnswer => "no answer",
            Error::Lost => "the connection was lost",
            Error::Protocol(p) => p,
            Error::TooLong => "too much data came back",
            Error::Unreadable => "the file being sent could not be read",
            Error::Unwritable(_) => "the file being received could not be written",
        })
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// A packet that came for one of the endpoint's sockets.
type Inbox = Sender<Vec<u8>>;

/// Where this server's own connections start from.
#[derive(Default)]
pub struct Endpoint {
    net: Mutex<Option<Weak<PupNet>>>,
    sockets: Mutex<HashMap<u16, Inbox>>,
    next_socket: Mutex<u16>,
    /// Routers on the Ethernet: for each network, the router's Ethernet
    /// address and its delay.
    routers: Mutex<rip::Table<[u8; 6]>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ask the Ethernet's routers how to reach a network.
fn ask_routers(net: &PupNet, to: rip::Net) {
    net.frame([0xff; 6], ET_XNS, &rip::request(net.here, to));
}

impl Endpoint {
    pub fn new() -> Arc<Endpoint> {
        Arc::new(Endpoint::default())
    }

    /// The network the services are on now.
    pub(crate) fn attach(&self, net: &Arc<PupNet>) {
        *lock(&self.net) = Some(Arc::downgrade(net));
        // Where every other network is, rather than wait for the routers'
        // next announcement (Services 11.2 Pilot RoutingTableImpl.6).
        ask_routers(net, rip::ALL_NETS);
    }

    fn network(&self) -> Option<Arc<PupNet>> {
        lock(&self.net).as_ref().and_then(Weak::upgrade).filter(|n| !n.gone())
    }

    /// Where this server is, while it is on a network.
    pub fn here(&self) -> Option<Here> {
        self.network().map(|n| n.here)
    }

    /// An Ethernet frame: take it if it is for one of the endpoint's
    /// sockets, and learn the routes a router's response names.
    pub(crate) fn receive(&self, here: Here, f: &[u8]) -> bool {
        let Some(p) = f.get(14..).and_then(Packet::parse) else { return false };
        let Ok(mac) = <[u8; 6]>::try_from(&f[6..12]) else { return false };
        if p.ptype == idp::ROUTING && p.src.socket == rip::SOCKET {
            // Not this server's own router's, nor one's beyond a router,
            // whose delays count from there (Services 11.2 INRImpl.32).
            if mac == here.host || p.hops > 0 {
                return false;
            }
            let mut routers = lock(&self.routers);
            let now = Instant::now();
            routers.expire(now);
            routers.hear(here.net, mac, p.data, now);
            return false;
        }
        if p.dst.host != here.host || p.dst.socket < FIRST_SOCKET {
            return false;
        }
        let inbox = lock(&self.sockets).get(&p.dst.socket).cloned();
        match inbox {
            Some(tx) => {
                let _ = tx.send(f[14..].to_vec());
                true
            }
            None => false,
        }
    }

    /// Whether one of the endpoint's sockets is open.
    pub(crate) fn owns(&self, socket: u16) -> bool {
        lock(&self.sockets).contains_key(&socket)
    }

    /// The router to a network none has told of: they are asked, and a
    /// little while goes by for one to answer (Services 11.2 Pilot
    /// RoutingTableImpl.2 and .25, which waits up to 2.5 seconds).
    fn find(&self, net: &PupNet, to: rip::Net) -> Option<rip::Route<[u8; 6]>> {
        ask_routers(net, to);
        let until = Instant::now() + ROUTE_WAIT;
        while Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
            let found = lock(&self.routers).get(to);
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// Send an IDP packet: on this network to its host, otherwise through
    /// the router that reaches its network.
    fn send(&self, idp: &[u8]) -> Result<()> {
        let net = self.network().ok_or(Error::Detached)?;
        let p = Packet::parse(idp).ok_or(Error::Protocol("bad packet"))?;
        let mac = if p.dst.net == net.here.net || p.dst.net == [0; 4] {
            p.dst.host
        } else {
            // The routing service takes it if it has a circuit there;
            // otherwise a router on the Ethernet.
            let circuit = || net.router.as_ref().is_some_and(|r| r.routes().iter().any(|r| r.0 == p.dst.net));
            let told = lock(&self.routers).get(p.dst.net);
            let near = if told.is_some() || circuit() { told } else { self.find(&net, p.dst.net) };
            near.map_or(p.dst.host, |r| r.via)
        };
        net.frame(mac, ET_XNS, idp);
        Ok(())
    }

    /// How many routers away a network is: by the Ethernet's routers, else
    /// by this server's own circuits.  0 for this one, and for one no
    /// router names.
    pub fn hops(&self, to: [u8; 4]) -> u16 {
        let Some(net) = self.network().filter(|n| n.here.net != to) else { return 0 };
        let near = lock(&self.routers).get(to).map(|r| r.hops);
        near.or_else(|| net.router.as_ref()?.routes().into_iter().find(|r| r.0 == to).map(|r| r.1)).unwrap_or(0)
    }

    /// The other networks at most `hops` routers away, nearest first: by
    /// this server's own circuits and by the Ethernet's routers.
    pub fn networks(&self, hops: u16) -> Vec<[u8; 4]> {
        let Some(net) = self.network() else { return Vec::new() };
        let mut far: Vec<([u8; 4], u16)> = lock(&self.routers).routes().iter().map(|r| (r.net, r.hops)).collect();
        far.extend(net.router.as_ref().map(|r| r.routes()).unwrap_or_default());
        far.retain(|&(n, away)| away <= hops && n != net.here.net);
        far.sort_by_key(|&(n, away)| (away, n));
        let mut nets: Vec<[u8; 4]> = Vec::new();
        for (n, _) in far {
            if !nets.contains(&n) {
                nets.push(n);
            }
        }
        nets
    }

    fn open_socket(&self) -> Result<(u16, Receiver<Vec<u8>>)> {
        let mut sockets = lock(&self.sockets);
        if sockets.len() >= MAX_SOCKETS {
            return Err(Error::Busy);
        }
        let mut next = lock(&self.next_socket);
        loop {
            *next = if *next < FIRST_SOCKET { FIRST_SOCKET } else { next.wrapping_add(1).max(FIRST_SOCKET) };
            if !sockets.contains_key(&*next) {
                break;
            }
        }
        let (tx, rx) = channel();
        sockets.insert(*next, tx);
        Ok((*next, rx))
    }

    fn close_socket(&self, socket: u16) {
        lock(&self.sockets).remove(&socket);
    }

    /// A Packet Exchange request to each of `to` (a broadcast host asks
    /// every station of its network): the first answer of each station
    /// that answers within `wait`, its address and the body after the
    /// exchange ID and client type. The request goes out twice, as the
    /// expanding ring sends it (SDS 14 `ExpeditedCourierImpl.SendIt`),
    /// since a packet can be lost.
    pub fn exchange(&self, to: &[Addr], client_type: u16, body: &[u8], wait: Duration) -> Vec<(Addr, Vec<u8>)> {
        let Some(here) = self.here() else { return Vec::new() };
        let Ok((socket, rx)) = self.open_socket() else { return Vec::new() };
        let id = (crate::store::now_unix() as u32).wrapping_mul(0x9e37_79b9) ^ u32::from(socket);
        let mut pex = Writer::default();
        pex.long(id).word(client_type).bytes(body);
        let from = Addr { net: here.net, host: here.host, socket };
        let pex = pex.done();
        let ask = || to.iter().filter(|&&a| self.send(&idp::build(idp::PEX, a, from, &pex)).is_ok()).count() > 0;
        let one = to.iter().all(|a| a.host[0] & 1 == 0) && to.len() == 1;
        let mut got: Vec<(Addr, Vec<u8>)> = Vec::new();
        if ask() {
            let end = Instant::now() + wait;
            let mut again = Some(Instant::now() + ASK_AGAIN);
            loop {
                let until = again.map_or(end, |a| a.min(end));
                let pkt = match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(pkt) => pkt,
                    Err(RecvTimeoutError::Timeout) if until < end => {
                        again = None;
                        ask();
                        continue;
                    }
                    Err(_) => break,
                };
                let Some(p) = Packet::parse(&pkt) else { continue };
                // An Error Protocol packet about this request ends the
                // exchange (Services 11.2 Pilot PacketExchangeImpl.8
                // turns each error into a failure of the request): only
                // a request to one station, as a broadcast may still be
                // answered by others.
                if p.ptype == error::ERROR && one && about(p.data, socket).is_some_and(|o| o.get(30..34) == Some(&id.to_be_bytes()[..])) {
                    break;
                }
                let mut r = Reader::new(p.data);
                if p.ptype == idp::PEX && r.long() == Ok(id) && r.word() == Ok(client_type) && got.len() < MAX_ANSWERS && got.iter().all(|(a, _)| *a != p.src) {
                    got.push((p.src, r.rest().to_vec()));
                }
            }
        }
        self.close_socket(socket);
        got
    }

    /// Whether `to` answers an Echo request within `wait`.
    pub fn echo(&self, to: Addr, wait: Duration) -> bool {
        let Some(here) = self.here() else { return false };
        let Ok((socket, rx)) = self.open_socket() else { return false };
        let body = Writer::default().word(crate::ECHO_REQUEST).word(socket).done();
        let from = Addr { net: here.net, host: here.host, socket };
        let to = Addr { socket: crate::XNS_ECHO_SOCKET, ..to };
        let mut answered = false;
        if self.send(&idp::build(crate::IDP_ECHO, to, from, &body)).is_ok() {
            let end = Instant::now() + wait;
            while let Ok(pkt) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
                let Some(p) = Packet::parse(&pkt) else { continue };
                let mut r = Reader::new(p.data);
                if p.ptype == crate::IDP_ECHO && r.word() == Ok(crate::ECHO_REPLY) && r.word() == Ok(socket) {
                    answered = true;
                    break;
                }
            }
        }
        self.close_socket(socket);
        answered
    }
}

/// An Echo test's own socket (the Test context's Echo): numbered
/// requests out, their answers back.
pub struct Echoer {
    ep: Arc<Endpoint>,
    socket: u16,
    rx: Receiver<Vec<u8>>,
    from: Addr,
}

/// An answer to an Echo request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Echoed {
    pub seq: u16,
    pub data: Vec<u8>,
    pub from: Addr,
}

impl Echoer {
    pub fn open(ep: &Arc<Endpoint>) -> Result<Echoer> {
        let here = ep.here().ok_or(Error::Detached)?;
        let (socket, rx) = ep.open_socket()?;
        Ok(Echoer { ep: ep.clone(), socket, rx, from: Addr { net: here.net, host: here.host, socket } })
    }

    /// Send request `seq` carrying `data` to `to`'s echo socket.
    pub fn send(&self, to: Addr, seq: u16, data: &[u8]) -> Result<()> {
        let body = Writer::default().word(crate::ECHO_REQUEST).word(seq).bytes(data).done();
        self.ep.send(&idp::build(crate::IDP_ECHO, Addr { socket: crate::XNS_ECHO_SOCKET, ..to }, self.from, &body))
    }

    /// The next echo answer within `wait`.
    pub fn recv(&self, wait: Duration) -> Option<Echoed> {
        let end = Instant::now() + wait;
        while let Ok(pkt) = self.rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
            let Some(p) = Packet::parse(&pkt) else { continue };
            let mut r = Reader::new(p.data);
            if p.ptype == crate::IDP_ECHO && r.word() == Ok(crate::ECHO_REPLY) {
                if let Ok(seq) = r.word() {
                    return Some(Echoed { seq, data: r.rest().to_vec(), from: p.src });
                }
            }
        }
        None
    }
}

impl Drop for Echoer {
    fn drop(&mut self) {
        self.ep.close_socket(self.socket);
    }
}

/// The packet of ours an Error Protocol packet's data carries (after the
/// error number and parameter), if it was sent from `socket`.
fn about(data: &[u8], socket: u16) -> Option<&[u8]> {
    let orig = data.get(4..)?;
    (orig.get(28..30)? == socket.to_be_bytes()).then_some(orig)
}

/// How an error packet ends a connection, None if it goes on: noSocket ends
/// one whenever it comes, and protocolViolation an open one, since a
/// listener answers so for a connection it does not have (`Listener`): the
/// other server was started again or changed its services. While it opens so do a listener without room, one
/// that refuses, and a router that cannot bring the packet there (SDS 14
/// `xs_rcvdErrorPacket`, which also takes 1001H; Services 11.2 Pilot
/// NetworkStreamImpl.38 takes 10001 and waits the unreachable ones out).
fn end_by(number: u16, opening: bool) -> Option<Error> {
    match number {
        error::NO_SOCKET | error::PROTOCOL_VIOLATION if !opening => Some(Error::Lost),
        error::NO_SOCKET
        | error::RESOURCE_LIMITS
        | error::LISTENER_REJECT
        | error::DESTINATION_UNREACHABLE
        | error::HOP_COUNT_EXCEEDED
        | 0x1001
        | 10001
            if opening =>
        {
            Some(Error::NoAnswer)
        }
        _ => None,
    }
}

/// What came from the other end, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Data {
    pub sst: u8,
    pub data: Vec<u8>,
    pub eom: bool,
    pub attention: bool,
}

/// An SPP connection this server opened.
pub struct Spp {
    ep: Arc<Endpoint>,
    rx: Receiver<Vec<u8>>,
    local: Addr,
    pub remote: Addr,
    mine: u16,
    theirs: u16,
    next_in: u16,
    out: Outgoing,
    inbox: VecDeque<Data>,
    opened: Instant,
    /// When the other end was last heard, while [`Spp::recv_within`] waits.
    heard: Instant,
    /// When [`Spp::recv_within`] last asked whether it is still there.
    asked: Instant,
    closed: bool,
}

impl Drop for Spp {
    fn drop(&mut self) {
        self.ep.close_socket(self.local.socket);
    }
}

impl Spp {
    /// Open a connection to `remote`; the other end answers or it fails.
    pub fn connect(ep: &Arc<Endpoint>, remote: Addr) -> Result<Spp> {
        let here = ep.here().ok_or(Error::Detached)?;
        let (socket, rx) = ep.open_socket()?;
        let mine = ((crate::store::now_unix() as u16).wrapping_mul(0x9e37) ^ socket) | 1;
        let mut c = Spp {
            ep: ep.clone(),
            rx,
            local: Addr { net: here.net, host: here.host, socket },
            remote,
            mine,
            theirs: 0,
            next_in: 0,
            out: Outgoing::default(),
            inbox: VecDeque::new(),
            opened: Instant::now(),
            heard: Instant::now(),
            asked: Instant::now(),
            closed: false,
        };
        let start = Instant::now();
        while c.theirs == 0 {
            if start.elapsed() > CONNECT {
                return Err(Error::NoAnswer);
            }
            c.system(true)?;
            let until = Instant::now() + RESEND;
            while c.theirs == 0 {
                let left = until.saturating_duration_since(Instant::now());
                match c.rx.recv_timeout(left) {
                    Ok(pkt) => c.take(&pkt)?,
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return Err(Error::Detached),
                }
            }
        }
        Ok(c)
    }

    fn packet(&self, cc: u8, sst: u8, seq: u16, data: &[u8]) -> Vec<u8> {
        let mut body = Vec::with_capacity(HEADER + data.len());
        body.extend_from_slice(&[cc, sst]);
        for w in [self.mine, self.theirs, seq, self.next_in, self.next_in.wrapping_add(WINDOW)] {
            body.extend_from_slice(&w.to_be_bytes());
        }
        body.extend_from_slice(data);
        idp::build(idp::SPP, self.remote, self.local, &body)
    }

    /// A system packet: an acknowledgement, or with `ask` a probe.
    fn system(&mut self, ask: bool) -> Result<()> {
        let pkt = self.packet(SYSTEM | if ask { SEND_ACK } else { 0 }, 0, self.out.next(), &[]);
        self.ep.send(&pkt)
    }

    /// A packet from the other end.
    fn take(&mut self, pkt: &[u8]) -> Result<()> {
        let Some(p) = Packet::parse(pkt) else { return Ok(()) };
        if p.ptype == error::ERROR {
            return self.refused(p.data);
        }
        if p.ptype != idp::SPP || p.src.host != self.remote.host || p.src.net != self.remote.net && self.remote.net != [0; 4] {
            return Ok(());
        }
        let Some(h) = p.data.get(..HEADER) else { return Ok(()) };
        let rd = |i: usize| u16::from_be_bytes([h[i], h[i + 1]]);
        let (cc, sst, src_id, dst_id, seq, ack, alloc) = (h[0], h[1], rd(2), rd(4), rd(6), rd(8), rd(10));
        if dst_id != self.mine {
            return Ok(());
        }
        if self.theirs == 0 {
            // The answer to the first packet: the other end's ID and the
            // socket it serves the connection from.
            self.theirs = src_id;
            self.remote.socket = p.src.socket;
        } else if src_id != self.theirs {
            return Ok(());
        }
        self.out.heard(ack, alloc);
        if cc & SYSTEM != 0 {
            if cc & SEND_ACK != 0 {
                self.system(false)?;
            }
            return Ok(());
        }
        if seq == self.next_in {
            self.next_in = self.next_in.wrapping_add(1);
            let data = p.data[HEADER..].to_vec();
            match sst {
                SST_END => {
                    self.closed = true;
                    self.out.push(SST_END_REPLY, &[], false, false);
                    self.transmit()?;
                }
                SST_END_REPLY => self.closed = true,
                _ => self.inbox.push_back(Data { sst, data, eom: cc & EOM != 0, attention: cc & ATTENTION != 0 }),
            }
        }
        // In order or not, say what has come.
        self.system(false)
    }

    /// An Error Protocol packet about one of this connection's packets.
    fn refused(&mut self, data: &[u8]) -> Result<()> {
        let Some(orig) = about(data, self.local.socket) else { return Ok(()) };
        if orig.get(32..34) != Some(&self.mine.to_be_bytes()[..]) {
            return Ok(());
        }
        match end_by(u16::from_be_bytes([data[0], data[1]]), self.theirs == 0) {
            Some(e) => {
                self.closed = true;
                Err(e)
            }
            None => Ok(()),
        }
    }

    /// Send the packets that may go now.
    fn transmit(&mut self) -> Result<()> {
        for p in self.out.take(Why::Turn, self.opened.elapsed()) {
            let pkt = self.packet(p.cc, p.sst, p.seq, &p.data);
            self.ep.send(&pkt)?;
        }
        Ok(())
    }

    /// Wait for packets until `done`, resending what goes unacknowledged
    /// and giving up after the other end is silent too long.
    fn pump(&mut self, done: impl Fn(&Spp) -> bool) -> Result<()> {
        let mut heard = Instant::now();
        while !done(self) {
            if self.closed {
                return Err(Error::Lost);
            }
            self.transmit()?;
            match self.rx.recv_timeout(RESEND) {
                Ok(pkt) => {
                    // What an error packet tells of is not the other end.
                    if pkt.get(5) != Some(&error::ERROR) {
                        heard = Instant::now();
                    }
                    self.take(&pkt)?;
                }
                Err(RecvTimeoutError::Timeout) => {
                    if heard.elapsed() > SILENCE {
                        return Err(Error::Lost);
                    }
                    // What is in flight goes again as the loop turns.
                    if !self.out.in_flight() {
                        self.system(true)?;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return Err(Error::Detached),
            }
        }
        Ok(())
    }

    /// Send data and wait until the other end has it all.
    pub fn send(&mut self, sst: u8, data: &[u8], eom: bool) -> Result<()> {
        self.out.push(sst, data, eom, false);
        self.pump(|c| c.out.is_empty())
    }

    /// Data to go as [`Spp::recv_within`] turns, not waited for.
    pub fn queue(&mut self, sst: u8, data: &[u8], eom: bool, attention: bool) {
        self.out.push(sst, data, eom, attention);
    }

    /// The next data from the other end.
    pub fn recv(&mut self) -> Result<Data> {
        self.pump(|c| !c.inbox.is_empty())?;
        self.inbox.pop_front().ok_or(Error::Lost)
    }

    /// What came within `wait`, for a session that is also fed from
    /// somewhere else: nothing here waits for an acknowledgement.
    pub fn recv_within(&mut self, wait: Duration) -> Result<Option<Data>> {
        if let Some(d) = self.inbox.pop_front() {
            return Ok(Some(d));
        }
        if self.closed {
            return Err(Error::Lost);
        }
        self.transmit()?;
        match self.rx.recv_timeout(wait) {
            Ok(pkt) => {
                self.heard = Instant::now();
                self.take(&pkt)?;
            }
            Err(RecvTimeoutError::Timeout) if self.heard.elapsed() > SILENCE => return Err(Error::Lost),
            Err(RecvTimeoutError::Timeout) if self.heard.max(self.asked).elapsed() > PROBE => {
                self.asked = Instant::now();
                self.system(true)?;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(Error::Detached),
        }
        Ok(self.inbox.pop_front())
    }

    /// Close the connection as SPP closes: end, end reply.
    pub fn close(mut self) {
        if self.closed {
            return;
        }
        self.out.push(SST_END, &[], false, false);
        let _ = self.pump(|c| c.closed);
        let pkt = self.packet(0, SST_END_REPLY, self.out.next(), &[]);
        let _ = self.ep.send(&pkt);
    }
}

/// How a Courier call ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// The results, and the bulk data that came before them for the
    /// call's immediate sink, if any.
    Return { results: Vec<u8>, bulk: Option<Vec<u8>> },
    /// A remote error: its number and arguments.
    Abort { error: u16, args: Vec<u8> },
    /// The call was refused: the reason and what follows it.
    Reject { reason: u16, args: Vec<u8> },
}

/// A Courier session this server opened.
pub struct Courier {
    spp: Spp,
    tid: u16,
    /// Courier bytes taken from the connection and not yet read.
    input: Vec<u8>,
    versions: Versions,
}

/// Whether the other end's version pair has come.  GlobalView's and SDS
/// 14's Courier send it only with their first answer, so a call can't
/// wait for it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Versions {
    Awaited,
    Agreed,
}

impl Courier {
    /// The connection under the session, which a call has turned into a
    /// stream of its own (GAP's Create).
    pub fn into_spp(self) -> Spp {
        self.spp
    }

    /// Open a session with the Courier server at `remote` (socket 5).
    pub fn open(ep: &Arc<Endpoint>, remote: Addr) -> Result<Courier> {
        let mut spp = Spp::connect(ep, Addr { socket: super::COURIER_SOCKET, ..remote })?;
        spp.send(SST_COURIER, &Writer::default().word(VERSION).word(VERSION).done(), false)?;
        Ok(Courier { spp, tid: 0, input: Vec::new(), versions: Versions::Awaited })
    }

    /// Call a remote procedure.  `source` is the bulk data for the call's
    /// immediate source, sent after the call.
    pub fn call(&mut self, program: u32, version: u16, procedure: u16, args: &[u8], source: Option<&[u8]>) -> Result<Reply> {
        self.call_with(program, version, procedure, args, source.map(|b| FileSource::from(b.to_vec())).as_mut())
    }

    /// The same, with bulk data that is read as the connection takes it.
    pub fn call_with(&mut self, program: u32, version: u16, procedure: u16, args: &[u8], source: Option<&mut FileSource>) -> Result<Reply> {
        self.start(program, version, procedure, args, source)?;
        self.finish(None)
    }

    /// The same, with the bulk data of the call's immediate sink written to
    /// `sink` as it comes; the reply has none.
    pub fn call_into(&mut self, program: u32, version: u16, procedure: u16, args: &[u8], sink: &mut Spool) -> Result<Reply> {
        self.start(program, version, procedure, args, None)?;
        self.finish(Some(sink))
    }

    /// Send a call and its bulk data.
    fn start(&mut self, program: u32, version: u16, procedure: u16, args: &[u8], source: Option<&mut FileSource>) -> Result<()> {
        self.tid = self.tid.wrapping_add(1);
        let tid = self.tid;
        let msg = Writer::default().word(0).word(tid).long(program).word(version).word(procedure).bytes(args).done();
        self.spp.send(SST_COURIER, &msg, true)?;
        if let Some(f) = source {
            loop {
                let (piece, last) = f.read_piece(SEND_PIECE).map_err(|_| Error::Unreadable)?;
                self.spp.send(SST_BULK, &piece, last)?;
                if last {
                    break;
                }
            }
        }
        Ok(())
    }

    /// Take the reply to the call just sent.
    fn finish(&mut self, mut sink: Option<&mut Spool>) -> Result<Reply> {
        let tid = self.tid;
        let mut bulk: Option<Vec<u8>> = None;
        loop {
            let d = self.spp.recv()?;
            let into = match (d.sst, &mut sink) {
                (SST_BULK, Some(f)) => {
                    f.write(&d.data).map_err(|e| Error::Unwritable(e.kind()))?;
                    continue;
                }
                (SST_BULK, None) => bulk.get_or_insert_with(Vec::new),
                (SST_COURIER, _) => &mut self.input,
                _ => continue,
            };
            if into.len() + d.data.len() > MAX_MESSAGE {
                return Err(Error::TooLong);
            }
            into.extend_from_slice(&d.data);
            if self.versions == Versions::Awaited && self.input.len() >= 4 {
                let mut r = Reader::new(&self.input);
                let (low, high) = (r.word().unwrap_or(0), r.word().unwrap_or(0));
                self.input.drain(..4);
                if !(low..=high).contains(&VERSION) {
                    return Err(Error::Protocol("no common Courier version"));
                }
                self.versions = Versions::Agreed;
                if self.input.is_empty() {
                    continue;
                }
            }
            if d.sst != SST_COURIER || !d.eom {
                continue;
            }
            let msg = std::mem::take(&mut self.input);
            let mut r = Reader::new(&msg);
            let (kind, got) = (r.word().map_err(|_| Error::Protocol("short reply"))?, r.word().map_err(|_| Error::Protocol("short reply"))?);
            if got != tid {
                continue;
            }
            return Ok(match kind {
                1 => {
                    let reason = r.word().unwrap_or(0);
                    Reply::Reject { reason, args: r.rest().to_vec() }
                }
                2 => Reply::Return { results: r.rest().to_vec(), bulk },
                3 => {
                    let error = r.word().map_err(|_| Error::Protocol("short abort"))?;
                    Reply::Abort { error, args: r.rest().to_vec() }
                }
                _ => return Err(Error::Protocol("not a Courier reply")),
            });
        }
    }

    pub fn close(self) {
        self.spp.close();
    }
}

/// Who a call is made for: a name and the simple key of its password
/// (what simple credentials carry; the password itself is not kept).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Who {
    pub name: Name,
    pub key: u16,
}

impl Who {
    pub fn new(name: Name, password: &str) -> Who {
        Who { name, key: super::authentication::hash(password) }
    }
}

/// Simple credentials and their verifier, as a call carries them, for
/// `who` (None: nobody).
pub fn simple_credentials(w: &mut Writer, who: Option<&Who>) {
    simple_claim(w, who);
    simple_verifier(w, who);
}

/// Simple credentials alone.
fn simple_claim(w: &mut Writer, who: Option<&Who>) {
    let mut name = Writer::default();
    if let Some(who) = who {
        who.name.write(&mut name);
    }
    let words: Vec<u16> = name.done().chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect();
    w.word(0).words(&words);
}

/// The verifier of simple credentials: the hashed password.
fn simple_verifier(w: &mut Writer, who: Option<&Who>) {
    match who {
        Some(who) => w.words(&[who.key]),
        None => w.words(&[]),
    };
}

pub mod clearinghouse;
pub mod filing;
pub mod gap;
pub mod printing;
pub mod time;

#[cfg(test)]
mod tests;
