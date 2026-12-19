//! XNS services over the built-in network: the Clearinghouse and
//! Authentication, reached by Courier calls on SPP connections to socket 5
//! and found by the expanding ring broadcast (expedited Courier over PEX
//! to sockets 20 and 21).
//!
//! Sources: the Xerox System Integration Standards on bitsavers (Internet
//! Transport Protocols XSIS 028112, Courier XSIS 038112, Authentication
//! XSIS 098404, Clearinghouse Entry Formats XSIS 168404) and Cedar's XNS
//! clients and Courier server in the PARC archive (CedarChest6.1:
//! Clearinghouse2.cr, CHOps3.cr, Authentication2.cr, CHEntries0.cr,
//! XNSServerLocationImpl, XNSAuthImpl, CrRPCSImpl).

pub mod authentication;
pub mod clearinghouse;
pub mod courier;
pub mod filing;
pub mod idp;
pub mod spp;

use super::{services::Services, PupNet, ET_XNS, SERVER_MAC};
use clearinghouse::Directory;
use courier::{Call, Dispatch, Outcome, Reject, Session};
use idp::{Addr, Packet};
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const COURIER_SOCKET: u16 = 5;
const CLEARINGHOUSE_SOCKET: u16 = 20;
const AUTHENTICATION_SOCKET: u16 = 21;
/// The network number the servers give (as the routing server does).
pub const NET: [u8; 4] = [0, 0, 0, 1];

/// The programs a Courier call can reach.
pub struct Programs {
    dir: Arc<Directory>,
    filing: Option<Arc<filing::Service>>,
}

impl Dispatch for Programs {
    fn call(&self, call: &Call) -> Outcome {
        match (call.program, &self.filing) {
            (clearinghouse::PROGRAM, _) => clearinghouse::call(&self.dir, call.version, call.procedure, &call.args),
            (authentication::PROGRAM, _) => authentication::call(&self.dir, call.version, call.procedure, &call.args),
            (filing::PROGRAM, Some(f)) => f.call(call.version, call.procedure, &call.args),
            _ => Outcome::Reject(Reject::NoSuchProgram),
        }
    }
}

/// A Courier session as an SPP connection's client.
struct Courier {
    session: Session,
    programs: Arc<Programs>,
}

impl spp::Client for Courier {
    fn data(&mut self, sst: u8, data: &[u8], eom: bool) -> Vec<spp::Out> {
        self.session.data(sst, data, eom, self.programs.as_ref())
    }

    fn attention(&mut self, _byte: u8) -> Vec<spp::Out> {
        self.session.attention()
    }
}

pub struct Xns {
    programs: Arc<Programs>,
    /// Open connections, by the workstation's address and connection ID.
    conns: Mutex<HashMap<(Addr, u16), spp::Connection<Courier>>>,
    next_id: Mutex<u16>,
}

impl Xns {
    /// The services `s` turns on, if any.
    pub fn for_services(s: &Services) -> Option<Xns> {
        // The Clearinghouse is how workstations find every other service,
        // so it is served with any of them.
        if !s.clearinghouse && !s.xns_filing {
            return None;
        }
        let users: Vec<(String, String)> =
            s.accounts.iter().filter(|a| a.on && !a.user.trim().is_empty()).map(|a| (Directory::user_object(a.user.trim()), a.password.clone())).collect();
        let address = Addr { net: NET, host: SERVER_MAC, socket: COURIER_SOCKET };
        let offered = clearinghouse::Offered { filing: s.xns_filing, ..clearinghouse::Offered::default() };
        let dir = Arc::new(Directory::new(&s.xns_organization, &s.xns_domain, "Dunnock", address, offered, &users));
        let filing = s.xns_filing.then(|| Arc::new(filing::Service::new(filing::tree::Tree::new(s.shares.clone()), dir.clone())));
        Some(Xns { programs: Arc::new(Programs { dir, filing }), conns: Mutex::new(HashMap::new()), next_id: Mutex::new((super::store::now_unix() as u16) | 1) })
    }

    /// An XNS frame for these services: answer it and say so.
    pub fn receive(&self, net: &PupNet, f: &[u8]) -> bool {
        let Some(p) = f.get(14..).and_then(Packet::parse) else { return false };
        let Ok(mac) = <[u8; 6]>::try_from(&f[6..12]) else { return false };
        match (p.ptype, p.dst.socket) {
            (idp::PEX, CLEARINGHOUSE_SOCKET | AUTHENTICATION_SOCKET) => {
                if let Some(body) = courier::expedited(p.data, self.programs.as_ref()) {
                    let src_net = (p.dst.net == [0; 4]).then_some(NET);
                    net.log(format!("xns: server location answered on socket {}", p.dst.socket));
                    net.frame(mac, ET_XNS, &idp::reply(&p, idp::PEX, src_net, &body));
                }
                true
            }
            (idp::SPP, COURIER_SOCKET) => {
                for pkt in self.spp(net, &p) {
                    net.frame(mac, ET_XNS, &pkt);
                }
                true
            }
            _ => false,
        }
    }

    fn spp(&self, net: &PupNet, p: &Packet) -> Vec<Vec<u8>> {
        let Some((theirs, mine)) = spp::ids(p) else { return Vec::new() };
        let now = net.clock.now();
        let mut conns = self.conns.lock().unwrap();
        let key = (p.src, theirs);
        let c = match conns.entry(key) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(_) if mine != 0 => return Vec::new(),
            Entry::Vacant(e) => {
                let id = {
                    let mut n = self.next_id.lock().unwrap();
                    *n = n.wrapping_add(0x9e37) | 1;
                    *n
                };
                let courier = Courier { session: Session::default(), programs: self.programs.clone() };
                let Some(c) = spp::Connection::open(p, id, courier, now) else { return Vec::new() };
                net.log(format!("xns: Courier connection from {:02x?} socket {}", p.src.host, p.src.socket));
                e.insert(c)
            }
        };
        let out = c.receive(p, now);
        if c.closed() {
            conns.remove(&key);
        }
        out
    }

    /// Resend what went unacknowledged, and forget quiet connections.
    pub fn tick(&self, net: &PupNet) {
        let now = net.clock.now();
        let mut conns = self.conns.lock().unwrap();
        conns.retain(|_, c| !c.idle(now) && !c.closed());
        for c in conns.values_mut() {
            for pkt in c.tick(now) {
                net.frame(c.remote.host, ET_XNS, &pkt);
            }
        }
    }

    /// Run `tick` until the network is gone.
    pub fn start_timer(self: &Arc<Self>, net: &Arc<PupNet>) {
        let (me, net) = (self.clone(), net.clone());
        std::thread::spawn(move || {
            while !net.gone() {
                std::thread::sleep(Duration::from_millis(200));
                me.tick(&net);
            }
        });
    }
}

#[cfg(test)]
mod tests;
