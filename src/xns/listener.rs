//! A server socket that takes Sequenced Packet Protocol connections (the
//! Courier listener, the echo server): who opens one, whose packet is
//! whose, what is refused, and how each one ends in the server log
//! (Services 11.2 Pilot `NetworkStreamMgr`).

use super::error;
use super::idp::{self, Addr, Packet};
use super::spp::{self, Connection};
use crate::{PupNet, ET_XNS};
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

/// The most connections open at once.
const MAX_CONNECTIONS: usize = 1024;

pub struct Listener<C: spp::Client> {
    /// What its connections are, for the server log.
    name: &'static str,
    /// Open connections, by the other end's address and connection ID.
    conns: Mutex<HashMap<(Addr, u16), Connection<C>>>,
    next_id: Mutex<u16>,
}

impl<C: spp::Client> Listener<C> {
    pub fn new(name: &'static str) -> Listener<C> {
        Listener { name, conns: Mutex::default(), next_id: Mutex::new((crate::store::now_unix() as u16) | 1) }
    }

    /// The server log's line for a connection that ended: how, after how
    /// long, its packet counts, and what it left unfinished.
    fn ended(&self, c: &Connection<C>, how: &str, now: Duration) -> String {
        let unfinished = c.client.unfinished().map_or(String::new(), |u| format!("; {u}"));
        format!("xns: {} connection from {:02x?} socket {} {how} after {}{unfinished}", self.name, c.remote.host, c.remote.socket, c.summary(now))
    }

    /// A packet to the socket at `here` (`raw` is the whole of it): the packets to
    /// send back.  `client` serves a new connection from that address.
    pub fn receive(&self, net: &PupNet, here: idp::Here, p: &Packet, raw: &[u8], client: impl FnOnce(Addr) -> C) -> Vec<Vec<u8>> {
        let Some((theirs, _)) = spp::ids(p) else { return Vec::new() };
        // A connection is between two hosts, not with a broadcast
        // (NetworkStreamMgr.12).
        if (p.dst.host[0] | p.src.host[0]) & 1 == 1 {
            return Vec::new();
        }
        let now = net.clock.now();
        let mut conns = self.conns.lock().unwrap();
        let from = Addr { net: if p.src.net == [0; 4] { here.net } else { p.src.net }, ..p.src };
        let key = (from, theirs);
        // A workstation started again may choose the same socket and
        // connection ID: its old connection would swallow the open.
        if spp::opens(p) && conns.get(&key).is_some_and(Connection::established) {
            if let Some(c) = conns.remove(&key) {
                net.log(self.ended(&c, "opened again by the workstation", now));
            }
        }
        let full = conns.len() >= MAX_CONNECTIONS;
        let c = match conns.entry(key) {
            Entry::Occupied(e) => e.into_mut(),
            // A packet of no connection that cannot open one: the
            // listener's protocolViolation (NetworkStreamMgr.12).
            Entry::Vacant(_) if !spp::opens(p) => return error::report(raw, here, error::PROTOCOL_VIOLATION, 0).into_iter().collect(),
            Entry::Vacant(_) if full => return error::report(raw, here, error::RESOURCE_LIMITS, 0).into_iter().collect(),
            Entry::Vacant(e) => {
                let id = {
                    let mut n = self.next_id.lock().unwrap();
                    *n = n.wrapping_add(0x9e37) | 1;
                    *n
                };
                let Some(c) = Connection::open(p, here, id, client(from), now) else { return Vec::new() };
                net.log(format!("xns: {} connection from {:02x?} socket {}", self.name, p.src.host, p.src.socket));
                e.insert(c)
            }
        };
        let out = c.receive(p, now);
        if c.closed() {
            if let Some(c) = conns.remove(&key) {
                net.log(self.ended(&c, "closed", now));
            }
        }
        out
    }

    /// An Error packet: a workstation without the socket a connection of
    /// ours goes to has no such connection any more.
    pub fn refused(&self, net: &PupNet, p: &Packet) {
        let Some((idp::NO_SOCKET, about)) = idp::error(p) else { return };
        let Some((mine, theirs)) = (about.ptype == idp::SPP).then(|| spp::ids(&about)).flatten() else { return };
        let mut conns = self.conns.lock().unwrap();
        let key = (about.dst, theirs);
        if conns.get(&key).is_some_and(|c| c.mine() == mine) {
            if let Some(c) = conns.remove(&key) {
                net.log(self.ended(&c, "gone at the workstation", net.clock.now()));
            }
        }
    }

    /// Resend what went unacknowledged, and forget quiet connections.
    pub fn tick(&self, net: &PupNet) {
        let now = net.clock.now();
        let mut conns = self.conns.lock().unwrap();
        conns.retain(|_, c| {
            let gone = if c.closed() { Some("closed") } else { c.silent().then_some("gone quiet") };
            if let Some(how) = gone {
                net.log(self.ended(c, how, now));
            }
            gone.is_none()
        });
        for c in conns.values_mut() {
            for pkt in c.tick(now) {
                net.frame(c.remote.host, ET_XNS, &pkt);
            }
        }
    }

    /// How many connections are open.
    #[cfg(test)]
    pub fn open(&self) -> usize {
        self.conns.lock().unwrap().len()
    }
}
