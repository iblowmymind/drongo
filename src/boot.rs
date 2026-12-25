//! The boot servers: a boot file sent to a workstation that asks for it by
//! number.  XNS Boot in its simple form (pages sent one after another)
//! and over SPP (each page pulled by an acknowledgement), and Pup EFTP.

use super::xns::idp;
use crate::boot_service::requests::{Asker, Outcome};
use super::{hex, smash_checksum, store, BootFile, Pup, PupNet, ET_XNS};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(super) struct Boot {
    pub(super) files: Vec<BootFile>,
    pub(super) store: Arc<store::FileStore>,
    pub(super) stats: Arc<crate::boot_service::Stats>,
    /// Whether XNS and Pup requests are answered.
    pub(super) xns_on: bool,
    pub(super) pup_on: bool,
    pub(super) busy: Mutex<Vec<([u8; 6], u64)>>,
    /// SPP boot transfers in progress, by requester and its connection ID.
    pub(super) spp: Mutex<HashMap<([u8; 6], u16), SppBoot>>,
    /// Monotonic local connection ID generator for SPP boot transfers.
    pub(super) next_id: AtomicU16,
    /// Monotonic attempt counter so stale timers from a repeated request never collide.
    pub(super) next_attempt: AtomicU64,
}

/// An SPP-variant boot transfer (BootServerPacket sppRequest, type 3): the
/// file in 512-byte data packets numbered from 0 (the last one padded), each sent when the
/// requester's acknowledgement asks for it, then a close request.
pub(super) struct SppBoot {
    pub(super) number: u64,
    pub(super) name: String,
    pub(super) data: Vec<u8>,
    /// Our connection ID.
    pub(super) mine: u16,
    /// Unique attempt token for this transfer's watchdog thread.
    pub(super) attempt: u64,
    /// Highest pages count sent so far: the next new one to send.
    pub(super) sent: usize,
    /// Last incoming IDP header (used to address retransmissions).
    pub(super) last_req: Vec<u8>,
    /// Timestamp of the last packet transmitted on this transfer.
    pub(super) last_tx: Instant,
    /// Most recently sent data page index, if any.
    pub(super) last_page: Option<usize>,
    /// True once SST_CLOSE_REQUEST has been sent after the final page.
    pub(super) closing: bool,
    /// Pages the requester has acknowledged.
    pub(super) acked: usize,
    /// Consecutive unacknowledged retransmissions sent by the watchdog.
    pub(super) retries: u8,
}

/// How long an SPP boot waits for the system packet's acknowledgement
/// before sending page 0 unasked.
const UNASKED_FIRST_PAGE: Duration = Duration::from_millis(150);
/// How long an SPP boot waits without an acknowledgement before retransmitting
/// the last sent page or close request (uses network clock so paused VMs do not fire).
const SPP_RETRANSMIT: Duration = Duration::from_millis(500);
/// Maximum watchdog retransmissions before abandoning a stalled SPP boot.
const SPP_MAX_RETRIES: u8 = 20;
/// An acknowledgement that asks for a page sent less than this ago answers a
/// page the requester had twice. Sending the page again would double every
/// page after it.
const SPP_REPEATED_ACK: Duration = Duration::from_millis(100);
/// Pacing gap before transmitting a data page so 8010/6085 RX buffers re-arm.
const SPP_PAGE_GAP: Duration = Duration::from_millis(3);
/// Gap between the final data page and SST_CLOSE_REQUEST so 8010/6085 do not drop close.
const SPP_CLOSE_GAP: Duration = Duration::from_millis(8);

/// The boot protocol's IDP packet type.
const BOOT_PACKET: u8 = 9;
pub(super) const SPP_SYSTEM: u8 = 0x80;
pub(super) const SPP_SEND_ACK: u8 = 0x40;
pub(super) const SST_CLOSE_REQUEST: u8 = 254;
pub(super) const SST_CLOSE_CONFIRM: u8 = 255;

/// An SPP packet in reply to `req` (an IDP packet): to its source, from
/// this server on the network and socket it was sent to.
fn spp_reply(here: idp::Here, req: &[u8], cc: u8, sst: u8, ids: (u16, u16), seq: u16, ack: u16, data: &[u8]) -> Vec<u8> {
    let mut body = vec![cc, sst];
    for w in [ids.0, ids.1, seq, ack, 0] {
        body.extend_from_slice(&w.to_be_bytes());
    }
    body.extend_from_slice(data);
    match idp::Packet::parse(req) {
        Some(p) => idp::reply(&p, here, idp::SPP, false, &body),
        None => Vec::new(),
    }
}

impl Boot {
    /// A boot file's bytes: a shared folder's file by its server name, or a
    /// host file.  Archive folders serve here whether or not the file
    /// server is on.
    pub(super) fn read(&self, net: &PupNet, from: Asker, xns: bool, number: u64) -> Option<(String, Vec<u8>)> {
        if !(if xns { self.xns_on } else { self.pup_on }) {
            self.refuse(net, from, xns, number, None, Outcome::ServiceOff);
            return None;
        }
        let bf = self.files.iter().find(|b| b.xns == xns && b.number == number);
        let data = bf.and_then(|b| std::fs::read(b.path(&self.store)?).ok());
        self.stats.count(xns, number, data.as_ref().is_some_and(|d| !d.is_empty()));
        let Some(bf) = bf else {
            self.refuse(net, from, xns, number, None, Outcome::NoMapping);
            return None;
        };
        let Some(data) = data else {
            self.refuse(net, from, xns, number, Some(&bf.file), Outcome::FileMissing);
            return None;
        };
        if data.is_empty() {
            self.refuse(net, from, xns, number, Some(&bf.file), Outcome::FileEmpty);
            return None;
        }
        let germ = bf.file.to_ascii_lowercase().split('!').next().is_some_and(|n| n.ends_with(".germ"));
        Some((bf.file.clone(), if germ && xns { smash_checksum(&data) } else { data }))
    }

    /// Record and log a request that gets no file.
    fn refuse(&self, net: &PupNet, from: Asker, xns: bool, number: u64, file: Option<&str>, why: Outcome) {
        if let Some(line) = self.stats.requests.refuse(from, xns, number, file, why) {
            net.log(line);
        }
    }

    fn sent(&self, from: Asker, xns: bool, number: u64, file: &str) {
        self.stats.requests.note(from, xns, number, Some(file), Outcome::Sent);
    }

    /// XNS Boot SimpleRequest (packet type 9): send the file in SimpleData
    /// packets of 512 bytes, numbered from 1, the last one short (possibly
    /// empty), from the socket the request went to.
    pub(super) fn xns(self: &Arc<Self>, net: &Arc<PupNet>, f: &[u8]) {
        let idp = &f[14..];
        if idp.len() >= 42 && idp[5] == 5 {
            self.spp_packet(net, f);
            return;
        }
        if idp.len() < 38 || idp[5] != 9 {
            return;
        }
        let ln = (u16::from_be_bytes([idp[2], idp[3]]) as usize).min(idp.len());
        // (The length a packet states may be less than its own header.)
        let Some(payload) = idp.get(30..ln).filter(|payload| payload.len() >= 8) else { return };
        let bfn = payload[2..8].iter().fold(0u64, |a, &b| a << 8 | b as u64);
        let src_mac: [u8; 6] = f[6..12].try_into().unwrap();
        match u16::from_be_bytes([payload[0], payload[1]]) {
            1 => {}
            3 if payload.len() >= 10 => {
                let theirs = u16::from_be_bytes([payload[8], payload[9]]);
                self.spp_request(net, f, bfn, theirs);
                return;
            }
            t => {
                net.log(format!("xns boot: request type {t} from {} not answered", hex(&src_mac)));
                return;
            }
        }
        let Some((name, data)) = self.read(net, Asker::Xns(src_mac), true, bfn) else { return };
        {
            let mut busy = self.busy.lock().unwrap();
            if busy.contains(&(src_mac, bfn)) {
                return;
            }
            busy.push((src_mac, bfn));
        }
        let (me, net, idp) = (self.clone(), net.clone(), idp.to_vec());
        std::thread::spawn(move || {
            net.log(format!("xns boot: sending {name} ({} bytes) to {}", data.len(), Asker::Xns(src_mac)));
            let mut offs: Vec<usize> = (0..data.len()).step_by(512).collect();
            offs.push(data.len());
            for (k, off) in offs.into_iter().enumerate() {
                let chunk = &data[off..(off + 512).min(data.len())];
                let mut body = 2u16.to_be_bytes().to_vec();
                body.extend_from_slice(&((bfn >> 32) as u16).to_be_bytes());
                body.extend_from_slice(&((bfn >> 16) as u16).to_be_bytes());
                body.extend_from_slice(&(bfn as u16).to_be_bytes());
                body.extend_from_slice(&((k + 1) as u16).to_be_bytes());
                body.extend_from_slice(chunk);
                let Some(req) = idp::Packet::parse(&idp) else { break };
                net.frame(src_mac, ET_XNS, &idp::reply(&req, net.here, BOOT_PACKET, false, &body));
                std::thread::sleep(Duration::from_millis(40));
            }
            net.log(format!("xns boot: sent {name}"));
            me.sent(Asker::Xns(src_mac), true, bfn, &name);
            std::thread::sleep(Duration::from_secs(2));
            me.busy.lock().unwrap().retain(|x| *x != (src_mac, bfn));
        });
    }

    /// XNS Boot sppRequest (BootServerPacket type 3: file number, the
    /// requester's connection ID): open the connection with a system
    /// packet that asks for an acknowledgement; the requester's
    /// acknowledgements then pull every page, page 0 included.
    pub(super) fn spp_request(self: &Arc<Self>, net: &Arc<PupNet>, f: &[u8], bfn: u64, theirs: u16) {
        let idp = &f[14..];
        let src_mac: [u8; 6] = f[6..12].try_into().unwrap();
        let Some((name, mut data)) = self.read(net, Asker::Xns(src_mac), true, bfn) else { return };
        net.log(format!("xns boot: sending {name} ({} bytes) over SPP to {}", data.len(), Asker::Xns(src_mac)));
        // The germ takes only whole pages (BootChannelSPP: a data
        // packet of any other size is cGermFunnyPacket).
        data.resize(data.len().div_ceil(512).max(1) * 512, 0);
        // Generate a fresh non-zero local connection ID and attempt counter so
        // repeated requests never collide with an earlier attempt's timer.
        let mine = loop {
            let id = self.next_id.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9e37) ^ theirs ^ 0x1001;
            if id != 0 {
                break id;
            }
        };
        let attempt = self.next_attempt.fetch_add(1, Ordering::Relaxed) + 1;
        let now = Instant::now();
        {
            let mut spp = self.spp.lock().unwrap();
            // A requester boots one file at a time: any earlier transfer from
            // this station (or earlier attempt on the same connection) is replaced.
            spp.retain(|(mac, _), _| *mac != src_mac);
            spp.insert(
                (src_mac, theirs),
                SppBoot {
                    number: bfn,
                    name,
                    data,
                    mine,
                    attempt,
                    sent: 0,
                    last_req: idp.to_vec(),
                    last_tx: now,
                    last_page: None,
                    closing: false,
                    acked: 0,
                    retries: 0,
                },
            );
        }
        // Only the system packet, asking for an acknowledgement: that
        // acknowledgement pulls page 0. A page sent right behind the
        // system packet is lost on an 8010, whose germ is still turning
        // its receive buffer round, and the germ then repeats its request
        // for ever.
        let ids = (mine, theirs);
        net.frame(src_mac, ET_XNS, &spp_reply(net.here, idp, SPP_SYSTEM | SPP_SEND_ACK, 0, ids, 0, 0, &[]));
        // Per-attempt watchdog:
        // 1) The 6085's boot microcode (EtherInitialDove fetching its Mesa
        //    microcode) never acknowledges the system packet: it waits for
        //    page 0. When no acknowledgement has pulled page 0 after
        //    UNASKED_FIRST_PAGE, send page 0 unasked.
        // 2) If any data page or SST_CLOSE_REQUEST is dropped while the
        //    8010/6085 RX buffer is turning around, retransmit after
        //    SPP_RETRANSMIT: the germ (BootChannelSPP) never asks again, and
        //    stops with MP 922 after 30 s.
        let (me, net) = (Arc::clone(self), Arc::clone(net));
        std::thread::spawn(move || {
            let first_deadline = now + UNASKED_FIRST_PAGE;
            while Instant::now() < first_deadline {
                if net.gone() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            let unasked = {
                let mut spp = me.spp.lock().unwrap();
                match spp.get_mut(&(src_mac, theirs)).filter(|s| s.attempt == attempt) {
                    Some(s) if s.sent == 0 => {
                        net.log(format!("xns boot: no acknowledgement of the system packet; sending page 0 of {}", s.name));
                        s.sent = 1;
                        s.last_page = Some(0);
                        s.last_tx = Instant::now();
                        let page = s.data[..512.min(s.data.len())].to_vec();
                        Some((s.last_req.clone(), page))
                    }
                    Some(_) => None,
                    None => return,
                }
            };
            if let Some((req, page)) = unasked {
                net.frame(src_mac, ET_XNS, &spp_reply(net.here, &req, SPP_SEND_ACK, 0, ids, 0, 0, &page));
            }
            loop {
                if net.gone() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
                let packets = {
                    let mut spp = me.spp.lock().unwrap();
                    let Some(s) = spp.get_mut(&(src_mac, theirs)).filter(|s| s.attempt == attempt) else {
                        return;
                    };
                    let now = Instant::now();
                    if now.saturating_duration_since(s.last_tx) < SPP_RETRANSMIT {
                        continue;
                    }
                    if s.retries >= SPP_MAX_RETRIES {
                        me.refuse(&net, Asker::Xns(src_mac), true, s.number, Some(&s.name), Outcome::Failed);
                        spp.remove(&(src_mac, theirs));
                        return;
                    }
                    s.retries += 1;
                    s.last_tx = now;
                    let pages = s.data.len().div_ceil(512);
                    let page = |p: usize| spp_reply(net.here, &s.last_req, SPP_SEND_ACK, 0, ids, p as u16, 0, &s.data[p * 512..((p + 1) * 512).min(s.data.len())]);
                    let close = || spp_reply(net.here, &s.last_req, 0, SST_CLOSE_REQUEST, ids, pages as u16, 0, &[]);
                    match s.last_page {
                        None => vec![spp_reply(net.here, &s.last_req, SPP_SYSTEM | SPP_SEND_ACK, 0, ids, 0, 0, &[])],
                        // The germ passes over a close request while it
                        // still wants the last page.
                        Some(p) if s.closing && s.acked < pages => vec![page(p), close()],
                        Some(_) if s.closing => vec![close()],
                        Some(p) => vec![page(p)],
                    }
                };
                for (k, packet) in packets.iter().enumerate() {
                    if k > 0 {
                        std::thread::sleep(SPP_CLOSE_GAP);
                    }
                    net.frame(src_mac, ET_XNS, packet);
                }
            }
        });
    }

    /// An SPP packet of a boot transfer: an acknowledgement asks for the
    /// page it names (the next one, or an earlier one again); the last page
    /// is followed after a brief RX turn-around gap by a close request, and
    /// a close request or confirmation from the requester is confirmed and
    /// ends the transfer.
    pub(super) fn spp_packet(self: &Arc<Self>, net: &Arc<PupNet>, f: &[u8]) {
        let idp = &f[14..];
        let src_mac: [u8; 6] = f[6..12].try_into().unwrap();
        let rd = |i: usize| u16::from_be_bytes([idp[i], idp[i + 1]]);
        let (sst, theirs, mine, ack) = (idp[31], rd(32), rd(34), rd(38));
        let ids = (mine, theirs);
        match sst {
            0 => {
                let action = {
                    let mut spp = self.spp.lock().unwrap();
                    let Some(s) = spp.get_mut(&(src_mac, theirs)).filter(|s| s.mine == mine) else {
                        return;
                    };
                    let pages = s.data.len().div_ceil(512);
                    // Honour the exact sequence number requested (clamped to
                    // what has been reached so far, never skipping unsent pages).
                    let want = (ack as usize).min(s.sent);
                    if want < s.sent && s.last_tx.elapsed() < SPP_REPEATED_ACK {
                        return;
                    }
                    s.last_req = idp.to_vec();
                    s.retries = 0;
                    s.acked = s.acked.max(want);
                    let page = if want < pages {
                        s.sent = s.sent.max(want + 1);
                        s.last_page = Some(want);
                        Some((want as u16, s.data[want * 512..((want + 1) * 512).min(s.data.len())].to_vec()))
                    } else {
                        None
                    };
                    let send_close = want + 1 >= pages;
                    if send_close {
                        s.closing = true;
                    }
                    s.last_tx = Instant::now();
                    (page, send_close, pages as u16)
                };
                // Pacing sleeps happen with `self.spp` unlocked so incoming
                // packets are never blocked behind a sleep.
                std::thread::sleep(SPP_PAGE_GAP);
                if let Some((seq, data)) = &action.0 {
                    net.frame(src_mac, ET_XNS, &spp_reply(net.here, idp, SPP_SEND_ACK, 0, ids, *seq, 0, data));
                    if let Some(s) = self.spp.lock().unwrap().get_mut(&(src_mac, theirs)).filter(|s| s.mine == mine) {
                        s.last_tx = Instant::now();
                    }
                }
                // A requester that has every page asks for nothing more:
                // wait briefly after the final page so the 8010/6085 RX buffer
                // can re-arm, then send SST_CLOSE_REQUEST.
                if action.1 {
                    if action.0.is_some() {
                        std::thread::sleep(SPP_CLOSE_GAP);
                    }
                    net.frame(src_mac, ET_XNS, &spp_reply(net.here, idp, 0, SST_CLOSE_REQUEST, ids, action.2, 0, &[]));
                    if let Some(s) = self.spp.lock().unwrap().get_mut(&(src_mac, theirs)).filter(|s| s.mine == mine) {
                        s.last_tx = Instant::now();
                    }
                }
            }
            SST_CLOSE_REQUEST | SST_CLOSE_CONFIRM => {
                let removed = {
                    let mut spp = self.spp.lock().unwrap();
                    match spp.get(&(src_mac, theirs)) {
                        Some(s) if s.mine == mine => spp.remove(&(src_mac, theirs)),
                        _ => return,
                    }
                };
                if let Some(s) = removed {
                    net.frame(src_mac, ET_XNS, &spp_reply(net.here, idp, 0, SST_CLOSE_CONFIRM, ids, ack, 0, &[]));
                    net.log(format!("xns boot: sent {} over SPP", s.name));
                    self.sent(Asker::Xns(src_mac), true, s.number, &s.name);
                }
            }
            _ => {}
        }
    }

    /// Pup bootFileSend (244b, boot file number in the low half of the
    /// ID): EFTP the file to the requester in 512-byte EFTPData packets
    /// (30b), each acknowledged (31b), then EFTPEnd (32b).
    pub(super) fn eftp(self: &Arc<Self>, net: &Arc<PupNet>, h: u8, p: &Pup) {
        let bfn = (p.id & 0xffff) as u64;
        let from = Asker::Pup { net: if p.src.net == 0 { net.pup_net } else { p.src.net }, host: p.src.host };
        let Some((name, data)) = self.read(net, from, false, bfn) else { return };
        let key = ([0, 0, 0, 0, p.src.host, 0], bfn | (p.src.socket as u64) << 16);
        {
            let mut busy = self.busy.lock().unwrap();
            if busy.contains(&key) {
                return;
            }
            busy.push(key);
        }
        let (me, net, him) = (self.clone(), net.clone(), p.src);
        std::thread::spawn(move || {
            let mysock = 0o40000 + (him.socket & 0o7777);
            let (tx, rx) = channel::<(u8, u32)>();
            let tx = Mutex::new(tx);
            let net3 = net.clone();
            net.listen(h, mysock, Arc::new(move |p: &Pup| {
                if p.ptype != 0o31 {
                    net3.log(format!("eftp boot: type {:o} id {} from {:o}#{:o}#{:o}", p.ptype, p.id, p.src.net, p.src.host, p.src.socket));
                }
                if p.src.host == him.host && p.src.socket == him.socket {
                    let _ = tx.lock().unwrap().send((p.ptype, p.id));
                }
            }));
            // The next page goes a few milliseconds after the last one's
            // acknowledgement, as across a real wire and gateway: the
            // requester's Ethernet takes that long to be listening again,
            // and a page sent sooner is lost and waits for its retry.
            let xfer = |ptype: u8, seq: u32, chunk: &[u8]| -> bool {
                std::thread::sleep(Duration::from_millis(3));
                for _ in 0..80 {
                    net.send(ptype, seq, him, h, mysock, chunk);
                    // A quarter second of the network's time, which stands
                    // still while the machine is paused.
                    let deadline = net.clock.now() + Duration::from_millis(250);
                    while net.clock.now() < deadline {
                        match rx.recv_timeout(Duration::from_millis(10)) {
                            Ok((0o31, id)) if id == seq => return true,
                            Ok((0o33, _)) | Err(RecvTimeoutError::Disconnected) => return false,
                            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                        }
                        if net.gone() {
                            return false;
                        }
                    }
                }
                net.log(format!("eftp boot: no acknowledgement for {seq}"));
                false
            };
            net.log(format!("eftp boot: sending {name} ({} bytes) to {from}", data.len()));
            let pages: Vec<&[u8]> = data.chunks(512).collect();
            let mut ok = true;
            for (seq, chunk) in pages.iter().enumerate() {
                if !xfer(0o30, seq as u32, chunk) {
                    ok = false;
                    break;
                }
            }
            if ok {
                xfer(0o32, pages.len() as u32, &[]);
                net.send(0o32, pages.len() as u32, him, h, mysock, &[]);
                net.log(format!("eftp boot: sent {name}"));
                me.sent(from, false, bfn, &name);
            } else {
                me.refuse(&net, from, false, bfn, Some(&name), Outcome::Failed);
            }
            net.unlisten(h, mysock);
            std::thread::sleep(Duration::from_secs(2));
            me.busy.lock().unwrap().retain(|x| *x != key);
        });
    }
}
