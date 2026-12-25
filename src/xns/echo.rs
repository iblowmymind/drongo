//! The echo server's connections (Services 11.2 Pilot `EchoServerImpl.2`):
//! a Sequenced Packet Protocol connection to the echo socket gets each of
//! its packets back.  Echo packets (type 2) are answered in
//! `xns_echo_or_time`.

use super::idp::{self, Packet};
use super::listener::Listener;
use super::spp::{self, Out};
use crate::{net::EtherStats, PupNet, ECHO_REPLY, ECHO_REQUEST, ET_XNS, XNS_ECHO_SOCKET};
use std::sync::Arc;

/// One connection.
struct Echoed {
    stats: Option<Arc<EtherStats>>,
}

impl Echoed {
    /// A packet's data goes back as it came, but for an echo request's
    /// operation, which becomes a reply's.  Every subsequence type goes
    /// back as 0.
    fn back(&self, data: &[u8], eom: bool, attention: bool) -> Vec<Out> {
        if let Some(st) = &self.stats {
            st.echo(idp::HEADER + spp::HEADER + data.len());
        }
        let mut data = data.to_vec();
        if data.first_chunk() == Some(&ECHO_REQUEST.to_be_bytes()) {
            data[..2].copy_from_slice(&ECHO_REPLY.to_be_bytes());
        }
        vec![Out { sst: 0, data, eom, attention }]
    }
}

impl spp::Client for Echoed {
    fn data(&mut self, _sst: u8, data: &[u8], eom: bool) -> Vec<Out> {
        self.back(data, eom, false)
    }

    fn attention(&mut self, byte: u8) -> Vec<Out> {
        self.back(&[byte], false, true)
    }
}

/// The echo socket's listener.
pub struct Server(Listener<Echoed>);

impl Default for Server {
    fn default() -> Self {
        Server(Listener::new("Network"))
    }
}

impl Server {
    /// An XNS frame, taken when it belongs to a connection to the echo
    /// socket.
    pub fn receive(&self, net: &PupNet, here: idp::Here, f: &[u8]) -> bool {
        let Some(p) = f.get(14..).and_then(Packet::parse).filter(|p| p.dst.socket == XNS_ECHO_SOCKET) else { return false };
        let Ok(mac) = <[u8; 6]>::try_from(&f[6..12]) else { return false };
        match p.ptype {
            idp::SPP => {
                for pkt in self.0.receive(net, here, &p, &f[14..], |_| Echoed { stats: net.stats.clone() }) {
                    net.frame(mac, ET_XNS, &pkt);
                }
            }
            idp::ERROR => self.0.refused(net, &p),
            _ => return false,
        }
        true
    }

    /// Resend what went unacknowledged, and forget quiet connections.
    pub fn tick(&self, net: &PupNet) {
        self.0.tick(net);
    }

    #[cfg(test)]
    pub fn open(&self) -> usize {
        self.0.open()
    }
}
