//! The 3 Mb Experimental Ethernet of the Alto, Dolphin and Dorado, carried
//! in 10 Mb `0xBEEF` frames (as ContrAlto, Dunnock and IFS carry it), and the
//! services' station on it.
//!
//! Hosts there have 8-bit numbers, taken from the low byte of a processor
//! number, so any number may turn out to be a workstation's.  The services
//! move out of the way when one does.
//!
//! XNS packets carry 48-bit hosts, which stations find each other's 8-bit
//! numbers for with translation packets (Cedar's XNSEthernetOneTranslation).
//! To the XNS services such a workstation is one on the 10 Mb Ethernet:
//! [`Ether3::receive`] gives them its packets as 10 Mb frames, and
//! `PupNet::frame` sends what they answer back here.

use crate::boot_service::requests::{Asker, Outcome};
use crate::catalog::Service;
use crate::services::LogLine;
use crate::{services, words, Pup3, PupNet, ET_XNS};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::time::{Duration, Instant};

pub(crate) const ET_ETHER3: [u8; 2] = [0xbe, 0xef];
const MAC_PREFIX: [u8; 5] = [0x00, 0x00, 0xaa, 0x01, 0x02];

const PUP: u16 = 0o1000;
const XNS: u16 = 0o3000;
const XNS_TRANSLATION: u16 = 0o3001;
const TRANSLATION_REQUEST: u16 = 0o10101;
const TRANSLATION_REPLY: u16 = 0o7070;
/// The words of a translation packet: its type, the replier's and the
/// requestor's (48-bit host, 8-bit host, filler).
const TRANSLATION_WORDS: usize = 9;
/// An XNS packet's source host within it.
const XNS_SOURCE: std::ops::Range<usize> = 22..28;
/// How many of our own packets are remembered, to know them when an
/// adapter hands them back.
const SENT: usize = 64;

/// Wrap a 3 Mb packet in a 10 Mb `0xBEEF` broadcast frame from `00:00:aa:01:02:<src_host>`.
pub fn encapsulate_ether3(src_host: u8, packet: &[u16]) -> Vec<u8> {
    let mut f = Vec::with_capacity((16 + packet.len() * 2).max(60));
    f.extend_from_slice(&[0xff; 6]);
    f.extend_from_slice(&MAC_PREFIX);
    f.push(src_host);
    f.extend_from_slice(&ET_ETHER3);
    f.extend_from_slice(&(packet.len() as u16).to_be_bytes());
    for w in packet {
        f.extend_from_slice(&w.to_be_bytes());
    }
    if f.len() < 60 {
        f.resize(60, 0);
    }
    f
}

/// The 3 Mb host that sent a 10 Mb `0xBEEF` frame.
pub(crate) fn host_of(frame: &[u8]) -> Option<u8> {
    let sent = frame.get(6..14)?.split_at_checked(6)?;
    (sent.1 == ET_ETHER3 && sent.0.starts_with(&MAC_PREFIX)).then(|| frame.get(11).copied())?
}

/// Extract a 3 Mb packet from a 10 Mb `0xBEEF` frame.
pub fn decapsulate_ether3(frame: &[u8]) -> Option<Vec<u16>> {
    if frame.len() < 16 || frame[12..14] != ET_ETHER3 {
        return None;
    }
    let n = u16::from_be_bytes([frame[14], frame[15]]) as usize;
    if n == 0 {
        return None;
    }
    let data = frame.get(16..16 + 2 * n)?;
    Some(data.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect())
}

/// Host numbers for `n` servers, none of them a workstation's: 1, which
/// workstations leave to a server, then from 376 down.
pub(crate) fn server_hosts(n: usize, workstations: &BTreeSet<u8>) -> Vec<u8> {
    std::iter::once(1).chain((2..=0o376).rev()).filter(|h| !workstations.contains(h)).take(n).collect()
}

/// What sending on the 3 Mb Ethernet needs to know.
#[derive(Default)]
pub(crate) struct Wire {
    /// The host number the XNS services answer from.
    host: u8,
    /// The 8-bit numbers of the 48-bit hosts heard there.
    stations: HashMap<[u8; 6], u8>,
    /// Our last packets.
    sent: VecDeque<Vec<u16>>,
}

impl Wire {
    fn packet(&self, dst: u8, body: &[u8]) -> Vec<u16> {
        let mut p = vec![u16::from_be_bytes([dst, self.host]), XNS];
        p.extend(words(body));
        p
    }

    /// The 3 Mb packets that carry an XNS packet to `mac`.
    pub(crate) fn xns(&self, mac: [u8; 6], body: &[u8]) -> Option<Vec<u16>> {
        if mac == [0xff; 6] {
            return (!self.stations.is_empty()).then(|| self.packet(0, body));
        }
        self.stations.get(&mac).map(|&h| self.packet(h, body))
    }

    /// `packet` in its frame, remembered as ours.
    pub(crate) fn frame(&mut self, packet: Vec<u16>) -> Vec<u8> {
        let f = encapsulate_ether3(packet[0] as u8, &packet);
        if self.sent.len() == SENT {
            self.sent.pop_front();
        }
        self.sent.push_back(packet);
        f
    }

    fn is_echo(&mut self, packet: &[u16]) -> bool {
        let at = self.sent.iter().position(|p| p == packet);
        at.is_some_and(|i| self.sent.remove(i).is_some())
    }
}

/// The services' station on the 3 Mb Ethernet of a [`crate::LocalLink`].
pub(crate) struct Ether3 {
    services: services::Services,
    clock_offset: i64,
    time_clock_offset: i64,
    /// The Pup services, when any is on.
    pup: Option<Pup3>,
    workstations: BTreeSet<u8>,
    epoch: Instant,
}

impl Ether3 {
    pub(crate) fn new(services: services::Services, clock_offset: i64, time_clock_offset: i64) -> Ether3 {
        let mut e = Ether3 { services, clock_offset, time_clock_offset, pup: None, workstations: BTreeSet::new(), epoch: Instant::now() };
        e.pup = e.pup_services();
        e
    }

    fn pup_services(&self) -> Option<Pup3> {
        self.services.has_pup().then(|| Pup3::beside(&self.workstations, self.services.clone(), self.clock_offset, self.time_clock_offset))
    }

    fn hosts(&self) -> Vec<u8> {
        self.pup.as_ref().map_or_else(|| server_hosts(1, &self.workstations), |p| p.hosts().to_vec())
    }

    pub(crate) fn has_pup(&self) -> bool {
        self.pup.is_some()
    }

    /// Tell `net` which host number the services answer from.
    pub(crate) fn place(&self, net: &PupNet) {
        net.wire3.lock().unwrap().host = self.hosts().first().copied().unwrap_or_default();
    }

    fn now(&self) -> u64 {
        self.epoch.elapsed().as_nanos() as u64
    }

    /// Send what is due; how long until there may be more.
    pub(crate) fn poll(&mut self, net: &PupNet) -> Duration {
        let now = self.now();
        let Some(pup) = &mut self.pup else { return Duration::MAX };
        while let Some(packet) = pup.poll(now) {
            net.send_ether3(packet);
        }
        Duration::from_nanos(pup.next_event().saturating_sub(now))
    }

    /// A `0xBEEF` frame from the network.  An XNS packet comes back as the
    /// 10 Mb frame it would have been.
    pub(crate) fn receive(&mut self, net: &PupNet, frame: &[u8]) -> Option<Vec<u8>> {
        let packet = decapsulate_ether3(frame)?;
        let from = packet[0] as u8;
        if from != 0 && self.hosts().contains(&from) {
            if net.wire3.lock().unwrap().is_echo(&packet) {
                return None;
            }
            self.make_way(net, from);
        }
        let xns = match *packet.get(1)? {
            PUP if packet.len() >= 13 => {
                let now = self.now();
                match &mut self.pup {
                    Some(pup) => drop(pup.receive(&packet, now)),
                    None => self.unanswered(net, from, &packet),
                }
                self.poll(net);
                None
            }
            XNS => self.xns(net, &packet),
            XNS_TRANSLATION => {
                translate(net, &packet);
                None
            }
            _ => None,
        };
        if xns.is_none() {
            net.count_in(frame.len());
        }
        xns
    }

    /// A Pup while no Pup service is on: a boot request is recorded.
    fn unanswered(&self, net: &PupNet, from: u8, packet: &[u16]) {
        let Some(number) = crate::boot3::requested(packet) else { return };
        let who = Asker::Pup { net: net.pup_net, host: from };
        if let Some(line) = self.services.boot_stats.requests.settle(who, false, number.into(), None, Outcome::ServiceOff) {
            net.log(Service::Boot.name(), line);
        }
    }

    /// A workstation has one of the servers' host numbers: they take others.
    fn make_way(&mut self, net: &PupNet, host: u8) {
        self.workstations.insert(host);
        self.pup = self.pup_services();
        self.place(net);
        let hosts: Vec<String> = self.hosts().iter().map(|h| format!("{h:o}")).collect();
        net.log(Service::Pup.name(), LogLine::Event(format!("Pup host {host:o} is a workstation.  This server now has Pup host numbers {}.", hosts.join(", "))));
    }

    fn xns(&self, net: &PupNet, packet: &[u16]) -> Option<Vec<u8>> {
        let [to, from] = packet[0].to_be_bytes();
        let body: Vec<u8> = packet[2..].iter().flat_map(|w| w.to_be_bytes()).collect();
        let mac: [u8; 6] = body.get(XNS_SOURCE)?.try_into().ok()?;
        let mut wire = net.wire3.lock().unwrap();
        if to != 0 && to != wire.host {
            return None;
        }
        wire.stations.insert(mac, from);
        if let Some(pup) = &self.pup {
            pup.know(from, mac);
        }
        let mut f = if to == 0 { [0xff; 6] } else { net.here.host }.to_vec();
        f.extend_from_slice(&mac);
        f.extend_from_slice(&ET_XNS);
        f.extend_from_slice(&body);
        Some(f)
    }
}

/// Answer a request for the 8-bit number of the services' 48-bit host.
fn translate(net: &PupNet, packet: &[u16]) {
    let Some(body) = packet.get(2..2 + TRANSLATION_WORDS) else { return };
    let me: Vec<u16> = words(&net.here.host).collect();
    if body[0] != TRANSLATION_REQUEST || body[1..4] != me {
        return;
    }
    let requestor = &body[5..9];
    let to = (requestor[3] >> 8) as u8;
    let host = {
        let mut wire = net.wire3.lock().unwrap();
        let mut mac = [0; 6];
        for (m, w) in mac.chunks_mut(2).zip(requestor) {
            m.copy_from_slice(&w.to_be_bytes());
        }
        wire.stations.insert(mac, to);
        wire.host
    };
    let mut reply = vec![u16::from_be_bytes([to, host]), XNS_TRANSLATION, TRANSLATION_REPLY];
    reply.extend(me);
    reply.push(u16::from_be_bytes([host, 0]));
    reply.extend_from_slice(requestor);
    net.send_ether3(reply);
}

#[cfg(test)]
mod tests;
