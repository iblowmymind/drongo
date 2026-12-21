//! Drongo: Xerox network services, the servers a Xerox workstation found
//! on its Ethernet.  A server runs on a prefix folder ([`prefix`]) that
//! holds its configuration and data, attaches to a NetHub or a host
//! Ethernet adapter, and is managed at its Services Executive ([`exec`])
//! or through the management API ([`api`]).  Emulators use the same
//! services as an Ethernet attachment of their own, handing frames in and
//! taking frames out through [`LocalLink`] (10 Mb Ethernet) or [`Pup3`]
//! (3 Mb Ethernet), with the [`services::Services`] they want on:
//!
//! - **XNS boot** (Boot protocol SimpleRequest/SimpleData, packet type 9,
//!   socket 10): the Ethernet ("6") boot, sending a boot file by its 48-bit
//!   number in 512-byte pages, germs with their checksum word set as
//!   BootSmash -c does; and its SPP variant (sppRequest), the file in SPP
//!   data packets each pulled by the requester's acknowledgement, as the
//!   XGV-PC (ViewBoard) germ asks for its boot file.  The Boot Service
//!   ([`boot_service`]) finds files through BootService.profile;
//! - **Pup on the 10 Mb Ethernet**: Pup host numbers for the workstation
//!   (XNS socket 9, as MiniEthernetDriverDLion asks, and 10 Mb Pup address
//!   translation, Ethernet type 1001b); the Pup misc services (socket 4:
//!   time, name lookup, address lookup), gateway information (socket 2) and
//!   the EFTP boot server (bootFileSend, 244b);
//! - **Pup FTP** (socket 3), **Leaf** random-access file service (socket 43b,
//!   packet type 260b, sequenced by Sequin) and **LookupFile** (socket 61b)
//!   over the shared folders, each published as a volume of a named server
//!   (Cyan, Ivy, ...), every server a Pup host of its own;
//! - **Grapevine** (RSPoll 52b, RSEnquiry 50b), authenticating configured
//!   users on both 3 Mb and 10 Mb Ethernet;
//! - **XNS services** ([`xns`]): Courier over SPP on socket 5 and the
//!   expanding ring broadcast; the Clearinghouse and Authentication, Filing
//!   4 to 6, Printing 3 (Interpress printed as a 4045 would, kept as PDF),
//!   MailTransport 5 and Inbasket 2, and GAP 2 and 3 for Remote System
//!   Administration and the External Communication Service's RS-232-C
//!   ports ([`ecs`]), each line reaching a host over TCP;
//! - **Internetwork routing** ([`irs`]): packets for other networks go
//!   over circuits (TCP connections to other routers), with routes learned
//!   by the Routing Information Protocol.
//!
//! The protocol behaviour follows the Cedar 6.1 sources these were written
//! against (PupStreamImpl, STPImpl, GVLocateImpl, GVNamesImpl,
//! MiniEthernetDriverDLion) and the IFS and Grapevine servers they talked to.
//!
//! Alongside them are the host pieces they stand on, which the emulator
//! uses too: [`clock::RunClock`] (host time that stops while the client is
//! paused), [`time`] (calendar dates and clock offsets) and
//! [`fs::write_atomic`].

pub mod api;
mod boot;
pub mod boot3;
pub mod boot_service;
pub mod bsp;
pub mod catalog;
pub mod chs;
pub mod clock;
pub mod cms;
pub mod ecs;
pub mod esr;
pub mod exec;
pub mod genesis;
pub mod fs;
pub mod time;
pub mod trace;
pub mod volumes;
pub mod ftp;
pub mod gv;
pub mod greeter;
pub mod gws;
pub mod irs;
pub mod leaf;
pub mod librarian;
pub mod adobe;
pub mod mail;
pub mod net;
pub mod prefix;
pub mod pcfa;
pub mod print;
mod pup_telnet;
pub mod server;
pub mod services;
pub mod sms;
pub mod its;
pub mod rbs;
pub mod store;
pub mod xns;

use boot::Boot;
use clock::RunClock;
use time::{ClockOffset, DateTime};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// This server's 48-bit Ethernet address.
pub const SERVER_MAC: [u8; 6] = [0x00, 0x00, 0xaa, 0x00, 0x00, 0x86];
/// The Pup network number of the emulated Ethernet (5, as parcnet's).
pub const PUP_NET: u8 = 0o5;
/// First Pup host number given to workstations.
const CLIENT_BASE: u8 = 0o100;

const ET_PUP: [u8; 2] = [0x02, 0x00];
const ET_PUP_TRANS: [u8; 2] = [0x02, 0x01];
const ET_XNS: [u8; 2] = [0x06, 0x00];
/// 3 Mb Experimental Ethernet encapsulated in 10 Mb Ethernet (ContrAlto / Dunnock / IFS).
const ET_ETHER3: [u8; 2] = [0xbe, 0xef];
const ETHER3_MAC_PREFIX: [u8; 5] = [0x00, 0x00, 0xaa, 0x01, 0x02];

/// Wrap a 3 Mb packet in a 10 Mb `0xBEEF` broadcast frame from `00:00:aa:01:02:<src_host>`.
pub fn encapsulate_ether3(src_host: u8, packet: &[u16]) -> Vec<u8> {
    let mut f = Vec::with_capacity((16 + packet.len() * 2).max(60));
    f.extend_from_slice(&[0xff; 6]);
    f.extend_from_slice(&ETHER3_MAC_PREFIX);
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
fn ether3_host(frame: &[u8]) -> Option<u8> {
    let sent = frame.get(6..14)?.split_at_checked(6)?;
    (sent.1 == ET_ETHER3 && sent.0.starts_with(&ETHER3_MAC_PREFIX)).then(|| frame.get(11).copied())?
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PupAddr {
    pub net: u8,
    pub host: u8,
    pub socket: u32,
}

#[derive(Clone, Debug)]
pub struct Pup {
    pub ptype: u8,
    pub id: u32,
    pub dst: PupAddr,
    pub src: PupAddr,
    pub data: Vec<u8>,
}

pub type Handler = Arc<dyn Fn(&Pup) + Send + Sync>;

fn ones_add(a: u16, b: u16) -> u16 {
    let c = a as u32 + b as u32;
    let c = if c > 0xffff { (c & 0xffff) + 1 } else { c };
    if c == 0xffff { 0 } else { c as u16 }
}

/// The Pup checksum (ones-complement add and left cycle) of words.
pub fn pup_checksum(words: impl Iterator<Item = u16>, mut cs: u16) -> u16 {
    for w in words {
        cs = ones_add(cs, w).rotate_left(1);
    }
    cs
}

fn words(b: &[u8]) -> impl Iterator<Item = u16> + '_ {
    b.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)]))
}

/// The XNS checksum: ones-complement add and left cycle, 177777 for none.
pub fn xns_checksum(b: &[u8]) -> u16 {
    let mut s: u32 = 0;
    for w in words(b) {
        s += w as u32;
        s = (s & 0xffff) + (s >> 16);
        s = ((s << 1) & 0xffff) | (s >> 15);
    }
    if s == 0xffff { 0 } else { s as u16 }
}

/// BootSmash -c: replace a germ's last word so that its Pup checksum is 0.
pub fn smash_checksum(data: &[u8]) -> Vec<u8> {
    let n = data.len() / 2;
    if n < 2 {
        return data.to_vec();
    }
    let mut w: Vec<u16> = words(&data[..2 * n]).collect();
    let cs = pup_checksum(w.iter().copied(), 0);
    let old = w[n - 1];
    // NewValueToMakeChecksumZero[cs, old, n-1, n]: cycle right by one.
    let new = ones_add(ones_add(0, !cs).rotate_right(1), old);
    w[n - 1] = new;
    debug_assert_eq!(pup_checksum(w.iter().copied(), 0), 0);
    let mut out: Vec<u8> = w.iter().flat_map(|x| x.to_be_bytes()).collect();
    out.extend_from_slice(&data[2 * n..]);
    out
}

pub fn make_pup(p: &Pup) -> Vec<u8> {
    let len = 22 + p.data.len();
    let mut b = Vec::with_capacity(len + 1);
    b.extend_from_slice(&(len as u16).to_be_bytes());
    b.push(0);
    b.push(p.ptype);
    b.extend_from_slice(&p.id.to_be_bytes());
    b.extend_from_slice(&[p.dst.net, p.dst.host]);
    b.extend_from_slice(&p.dst.socket.to_be_bytes());
    b.extend_from_slice(&[p.src.net, p.src.host]);
    b.extend_from_slice(&p.src.socket.to_be_bytes());
    b.extend_from_slice(&p.data);
    if b.len() & 1 == 1 {
        b.push(0);
    }
    let cs = pup_checksum(words(&b), 0);
    b.extend_from_slice(&(if cs == 0xffff { 0 } else { cs }).to_be_bytes());
    b
}

pub fn parse_pup(b: &[u8]) -> Option<Pup> {
    if b.len() < 22 {
        return None;
    }
    let len = u16::from_be_bytes([b[0], b[1]]) as usize;
    if len < 22 || b.len() < len {
        return None;
    }
    let nw = (len - 1) / 2;
    if b.len() < 2 * nw + 2 {
        return None;
    }
    let cs = u16::from_be_bytes([b[2 * nw], b[2 * nw + 1]]);
    if cs != 0xffff && cs != pup_checksum(words(&b[..2 * nw]), 0) {
        return None;
    }
    Some(Pup {
        ptype: b[3],
        id: u32::from_be_bytes([b[4], b[5], b[6], b[7]]),
        dst: PupAddr { net: b[8], host: b[9], socket: u32::from_be_bytes([b[10], b[11], b[12], b[13]]) },
        src: PupAddr { net: b[14], host: b[15], socket: u32::from_be_bytes([b[16], b[17], b[18], b[19]]) },
        data: b[20..len - 2].to_vec(),
    })
}

#[derive(Default)]
struct NetState {
    hosts: HashMap<[u8; 6], u8>,
    macs: HashMap<u8, [u8; 6]>,
    handlers: HashMap<(u8, u32), Handler>,
}

enum Output {
    Ethernet10(Sender<Vec<u8>>),
    Ethernet3(Sender<Vec<u16>>),
}

/// Local Pup sockets shared by both Ethernet transports.
pub struct PupNet {
    /// The time the servers' timers run on: it stops while the machine is
    /// paused, as the guest's own time does.
    pub clock: RunClock,
    /// The machine's end of the network is gone (it was reset or powered
    /// off): every server thread ends at its next look.
    gone: AtomicBool,
    out: Output,
    pub pup_net: u8,
    /// The XNS network and the processor number frames go out from.
    pub here: xns::idp::Here,
    /// Host numbers answered here; the first answers broadcasts.
    pub ours: Vec<u8>,
    st: Mutex<NetState>,
    /// Where network service events are logged: `(source, message)`.
    logger: Option<Arc<dyn Fn(&str, &str) + Send + Sync>>,
    /// Where XNS packets for other networks go.
    router: Option<Arc<dyn services::Router>>,
    /// The zone time answers give.
    zone: Option<time::Zone>,
    /// Where frames in and out are counted.
    stats: Option<Arc<net::EtherStats>>,
}

impl PupNet {
    pub fn gone(&self) -> bool {
        self.gone.load(Ordering::Relaxed)
    }

    /// The machine let go of its network: stop the servers.  (The
    /// listeners hold references back to the network, hence the clear.)
    fn hang_up(&self) {
        self.gone.store(true, Ordering::Relaxed);
        self.st.lock().unwrap().handlers.clear();
    }

    fn log_source(msg: &str) -> &'static str {
        if msg.starts_with("xns boot:")
            || msg.starts_with("eftp boot:")
            || msg.starts_with("boot ")
            || msg.starts_with("microcode ")
        {
            "Boot Service"
        } else if msg.starts_with("xns: time ")
            || msg.starts_with("string time ")
            || msg.starts_with("old alto time ")
            || msg.starts_with("time to ")
        {
            "Time Service"
        } else if msg.starts_with("xns: routing ") {
            "Internetwork Routing Service"
        } else if msg.starts_with("ftp:") || msg.starts_with("leaf:") {
            "File Service"
        } else if msg.starts_with("pup:")
            || msg.starts_with("misc:")
            || msg.starts_with("name lookup ")
            || msg.starts_with("gv:")
        {
            "Pup Service"
        } else {
            "Network"
        }
    }

    pub fn log(&self, s: String) {
        if let Some(logger) = &self.logger {
            logger(Self::log_source(&s), &s);
        }
    }

    pub fn listen(&self, host: u8, socket: u32, h: Handler) {
        self.st.lock().unwrap().handlers.insert((host, socket), h);
    }

    pub fn unlisten(&self, host: u8, socket: u32) {
        self.st.lock().unwrap().handlers.remove(&(host, socket));
    }

    fn frame(&self, dst: [u8; 6], ether_type: [u8; 2], body: &[u8]) {
        if ether_type == ET_XNS && self.routed(body) {
            return;
        }
        let mut f = Vec::with_capacity(14 + body.len());
        f.extend_from_slice(&dst);
        f.extend_from_slice(&self.here.host);
        f.extend_from_slice(&ether_type);
        f.extend_from_slice(body);
        if f.len() < 60 {
            f.resize(60, 0);
        }
        if let Some(st) = &self.stats {
            st.frame_out(f.len());
        }
        if let Output::Ethernet10(tx) = &self.out {
            let _ = tx.send(f);
        }
    }

    /// An XNS packet for another network that the router took.
    fn routed(&self, idp: &[u8]) -> bool {
        let Some(r) = &self.router else { return false };
        let Some(p) = xns::idp::Packet::parse(idp) else { return false };
        p.dst.net != [0; 4] && p.dst.net != self.here.net && r.forward(idp)
    }

    pub fn send(&self, ptype: u8, id: u32, dst: PupAddr, src_host: u8, src_socket: u32, data: &[u8]) {
        let p = Pup { ptype, id, dst, src: PupAddr { net: self.pup_net, host: src_host, socket: src_socket }, data: data.to_vec() };
        if let Output::Ethernet3(tx) = &self.out {
            let mut frame = vec![u16::from_be_bytes([dst.host, src_host]), u16::from_be_bytes(ET_PUP)];
            frame.extend(words(&make_pup(&p)));
            let _ = tx.send(frame);
            return;
        }
        let mac = if dst.host == 0 { Some([0xff; 6]) } else { self.st.lock().unwrap().macs.get(&dst.host).copied() };
        let Some(mac) = mac else {
            self.log(format!("pup: no route to {:o}#{:o}#", dst.net, dst.host));
            return;
        };
        self.frame(mac, ET_PUP, &make_pup(&p));
    }

    fn host_for(&self, mac: [u8; 6]) -> u8 {
        let mut st = self.st.lock().unwrap();
        if let Some(&h) = st.hosts.get(&mac) {
            return h;
        }
        let h = CLIENT_BASE.wrapping_add(st.hosts.len() as u8);
        st.hosts.insert(mac, h);
        st.macs.insert(h, mac);
        drop(st);
        self.log(format!("pup: {:o}#{h:o}# is {}", self.pup_net, hex(&mac)));
        h
    }

    fn receive(&self, f: &[u8], xns: &dyn Fn(&[u8])) {
        if f.len() < 14 {
            return;
        }
        if let Some(st) = &self.stats {
            st.frame_in(f.len());
        }
        let src_mac: [u8; 6] = f[6..12].try_into().unwrap();
        match [f[12], f[13]] {
            ET_XNS => {
                if !self.xns_translation(f) {
                    xns(f);
                }
            }
            ET_PUP_TRANS => {
                // [10101b, big(3 words), small host, filler]
                if f.len() >= 24 && u16::from_be_bytes([f[14], f[15]]) == 0o10101 {
                    let small = f[22];
                    if self.ours.contains(&small) {
                        let mut b = 0o7070u16.to_be_bytes().to_vec();
                        b.extend_from_slice(&self.here.host);
                        b.extend_from_slice(&[small, 0]);
                        self.frame(src_mac, ET_PUP_TRANS, &b);
                    }
                }
            }
            ET_PUP => {
                let Some(p) = parse_pup(&f[14..]) else {
                    self.log("pup: bad checksum".into());
                    return;
                };
                if p.src.host != 0 {
                    let mut st = self.st.lock().unwrap();
                    st.macs.insert(p.src.host, src_mac);
                }
                let host = if p.dst.host == 0 { self.ours[0] } else { p.dst.host };
                if !self.ours.contains(&host) {
                    return;
                }
                let h = self.st.lock().unwrap().handlers.get(&(host, p.dst.socket)).cloned();
                match h {
                    Some(h) => h(&p),
                    None => self.log(format!(
                        "pup: type {:o} to {:o}#{:o}#{:o} from {:o}#{:o}#{:o}: no listener",
                        p.ptype, p.dst.net, p.dst.host, p.dst.socket, p.src.net, p.src.host, p.src.socket
                    )),
                }
            }
            _ => {}
        }
    }

    /// Pup address translation over XNS (socket 9), as the germ's
    /// MiniEthernetDriverDLion.GetEthernet1Address asks for its Pup host.
    fn xns_translation(&self, f: &[u8]) -> bool {
        let idp = &f[14..];
        if idp.len() < 42 || u16::from_be_bytes([idp[16], idp[17]]) != 9 {
            return false;
        }
        let ln = (u16::from_be_bytes([idp[2], idp[3]]) as usize).min(idp.len());
        let payload = &idp[30..ln];
        if payload.len() < 12 || u16::from_be_bytes([payload[4], payload[5]]) != 1 {
            return true;
        }
        let who: [u8; 6] = payload[6..12].try_into().unwrap();
        let host = self.host_for(who);
        let mut body = payload[0..4].to_vec();
        body.extend_from_slice(&2u16.to_be_bytes());
        body.extend_from_slice(&[self.pup_net, host, 0, 0, 0, 0]);
        let Some(req) = xns::idp::Packet::parse(idp) else { return true };
        let src = xns::idp::Addr { net: [0; 4], host: self.here.host, socket: 9 };
        self.frame(f[6..12].try_into().unwrap(), ET_XNS, &xns::idp::build(req.ptype, req.src, src, &body));
        true
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Where a boot file comes from: a file of a shared folder
/// (`[Cyan]<Cedar6.1>Top>DLion.germ`, highest version unless one is given)
/// or a host path.
#[derive(Clone, Debug, PartialEq)]
pub struct BootFile {
    /// XNS (48-bit boot file number) or Pup (16-bit, EFTP).
    pub xns: bool,
    pub number: u64,
    pub file: String,
}

impl BootFile {
    /// Resolve both direct host paths and versioned IFS names, even when
    /// the volume is available only to the boot server.
    pub fn path(&self, store: &store::FileStore) -> Option<PathBuf> {
        Self::resolve(&self.file, store)
    }

    pub fn resolve(file: &str, store: &store::FileStore) -> Option<PathBuf> {
        if !file.starts_with(['[', '<']) {
            return Some(PathBuf::from(file));
        }
        let server = file.strip_prefix('[').and_then(|r| r.split_once(']')).map(|x| x.0);
        let req = store::Request::parse(None, file, None, None)?;
        Some(store.lookup(server, &req).pop()?.path)
    }

    /// `xns AA000001 FILE` (hexadecimal number) or `pup 5060 FILE` (octal).
    pub fn parse(s: &str) -> Option<BootFile> {
        let mut it = s.split_whitespace();
        let kind = it.next()?.to_ascii_lowercase();
        let num = it.next()?;
        let file = it.collect::<Vec<_>>().join(" ");
        if file.is_empty() {
            return None;
        }
        match kind.as_str() {
            "xns" => Some(BootFile { xns: true, number: u64::from_str_radix(num.trim_end_matches(['h', 'H']), 16).ok()?, file }),
            "pup" => Some(BootFile { xns: false, number: u64::from_str_radix(num.trim_end_matches(['b', 'B']), 8).ok()?, file }),
            _ => None,
        }
    }

    pub fn spec(&self) -> String {
        if self.xns {
            format!("xns {:X} {}", self.number, self.file)
        } else {
            format!("pup {:o} {}", self.number, self.file)
        }
    }
}

pub const PREFIX: &str = "localnet";

/// The emulated network with the local services on it.
pub struct LocalLink {
    net: Arc<PupNet>,
    tx: Sender<Vec<u8>>,
    rx: Receiver<Vec<u8>>,
    /// The machine's address: frames for others are not its (None: a
    /// station on a shared network, which takes every frame).
    local: Option<[u8; 6]>,
}

impl Drop for LocalLink {
    fn drop(&mut self) {
        self.net.hang_up();
    }
}

/// The machine's end of the network: one Ethernet frame each way
/// (destination address first, no preamble or FCS).
impl LocalLink {
    /// The processor number the services answer at.
    pub fn host(&self) -> [u8; 6] {
        self.net.here.host
    }

    pub fn send(&mut self, frame: &[u8]) {
        self.net.clock.tick();
        let _ = self.tx.send(frame.to_vec());
    }

    pub fn poll(&mut self) -> Option<Vec<u8>> {
        self.net.clock.tick();
        while let Ok(f) = self.rx.try_recv() {
            if self.for_machine(&f) {
                return Some(f);
            }
        }
        None
    }

    /// The next frame for the machine, waiting up to `limit` for one.
    pub fn wait(&mut self, limit: std::time::Duration) -> Option<Vec<u8>> {
        let end = std::time::Instant::now() + limit;
        loop {
            self.net.clock.tick();
            let f = self.rx.recv_timeout(end.saturating_duration_since(std::time::Instant::now())).ok()?;
            if self.for_machine(&f) {
                return Some(f);
            }
        }
    }

    fn for_machine(&self, f: &[u8]) -> bool {
        let dst = &f[0..6];
        self.local.is_none_or(|l| dst == l) || dst[0] & 1 != 0
    }

    /// The way in, for a thread of its own: frames given to it reach the
    /// services as `send` gives them.
    pub fn input(&self) -> LinkInput {
        LinkInput { net: self.net.clone(), tx: self.tx.clone() }
    }
}

/// Frames into the services, apart from the link that takes their output.
pub struct LinkInput {
    net: Arc<PupNet>,
    tx: Sender<Vec<u8>>,
}

impl LinkInput {
    pub fn send(&self, frame: &[u8]) {
        self.net.clock.tick();
        let _ = self.tx.send(frame.to_vec());
    }
}

/// Seconds since 1901 (the Alto and Pup time base).
const SECONDS_1901_TO_1970: i64 = 2_177_452_800;

/// The Time server's clock as a fixed offset from Unix time: host local
/// time moved by its own configured offset.  This is independent
/// of the emulated machine's time-of-day clock.
pub fn server_clock_offset(offset: ClockOffset) -> i64 {
    offset.apply(DateTime::now().unix_seconds()) - store::now_unix()
}

fn start_pup_services(
    out: Output,
    pup_net: u8,
    s: services::Services,
    clock_offset: i64,
    time_clock_offset: i64,
    handle_boot: bool,
    log_store: bool,
) -> (Arc<PupNet>, Arc<Boot>) {
    let logger = s.logger.clone();
    let files: Vec<_> = if handle_boot {
        s.boot_files.into_iter().filter(|b| if b.xns { s.xns_boot } else { s.pup_boot }).collect()
    } else {
        Vec::new()
    };
    let named_dunnock = s.shares.iter().any(|sh| sh.server.split(':').next().unwrap_or(&sh.server).trim().eq_ignore_ascii_case("Dunnock"));
    let store = Arc::new(store::FileStore::new(if s.file_server || !files.is_empty() { s.shares } else { Vec::new() }));
    if log_store {
        if let Some(log) = &logger {
            for l in &store.log {
                log("File Service", l);
            }
        }
    }
    // One Pup host per server name; host 1 is the first (or "Dunnock").
    // Also expose "Dunnock" when file_server is on so callers addressing
    // {DUNNOCK} continue to work alongside named servers (eris, phylum, ...).
    let mut servers = if s.file_server { store.servers() } else { Vec::new() };
    if s.file_server && !servers.iter().any(|x| x.eq_ignore_ascii_case("Dunnock")) {
        servers.push("Dunnock".into());
    }
    if servers.is_empty() {
        servers.push("Dunnock".into());
    }
    let ours: Vec<u8> = (1..=servers.len() as u8).collect();
    let net = Arc::new(PupNet {
        clock: RunClock::default(),
        gone: AtomicBool::new(false),
        out,
        pup_net,
        here: s.here,
        ours: ours.clone(),
        st: Mutex::new(NetState::default()),
        logger,
        router: s.router.clone(),
        zone: s.zone,
        stats: s.ethernet.clone(),
    });
    let primary = ours[0];
    let mut names: Vec<(String, u8, u32)> = servers.iter().zip(&ours).map(|(n, &h)| (n.clone(), h, 0)).collect();
    let srv_short = s.server_object.split(':').next().unwrap_or("").trim();
    if !srv_short.is_empty() && !names.iter().any(|(n, _, _)| n.eq_ignore_ascii_case(srv_short)) {
        names.push((srv_short.to_string(), primary, 0));
    }
    if s.grapevine {
        names.push(("GrapevineRServer".into(), primary, 0o50));
    }
    let client_name = s.client_name.clone();

    // FTP, Leaf and LookupFile on every server host.  FTP and Leaf are
    // alternative clients of the same volumes: FTP transfers whole files
    // sequentially, while Leaf gives Interlisp-D random access to them.
    if s.file_server {
        for (name, &h) in servers.iter().zip(&ours) {
            let server = if name == "Dunnock" && !named_dunnock {
                None
            } else {
                Some(name.clone())
            };
            let ftp = Arc::new(ftp::Ftp {
                store: store.clone(),
                server: server.clone(),
                herald: format!("{name} Pup FTP Server (Drongo)"),
                clock_offset,
            });
            let net2 = net.clone();
            bsp::listen(&net, h, 3, Arc::new(move |c| ftp.serve(c, &|l| net2.log(l))));
            leaf::listen(&net, h, Arc::new(leaf::Leaf::new(store.clone(), server.clone())));
            ftp::lookup_file(&net, h, store.clone(), server);
        }
    }

    // Grapevine.
    if s.grapevine {
        gv::listen(&net, &s.accounts, s.directory.clone(), servers.iter().zip(&ours).map(|(name, &host)| (name.as_str(), host)));
    }

    // A terminal on the server's Executive.
    if let Some(g) = &s.gateway {
        pup_telnet::listen(&net, ours[0], g.clone());
    }

    // Boot files.
    let boot = Arc::new(Boot {
        files,
        store,
        stats: s.boot_stats.clone(),
        busy: Mutex::new(Vec::new()),
        spp: Mutex::new(HashMap::new()),
        next_id: std::sync::atomic::AtomicU16::new(1),
        next_attempt: std::sync::atomic::AtomicU64::new(0),
    });

    // Gateway information and misc services on every host.
    let time_clock = time_clock_offset;
    let pup_time = s.pup_time;
    let auth_accounts = Arc::new(s.accounts.clone());
    let auth_dir = s.directory.clone();
    let mail_store = s.mail.clone();
    for &h in &ours {
        let net2 = net.clone();
        net.listen(h, 2, Arc::new(move |p: &Pup| {
            if p.ptype == 0o200 {
                // Fill in dst.net when the requester doesn't know its net yet:
                // Alto BCPL Pup learns its local network from dPort.net, while
                // Cedar reads sPort.net.
                let mut dst = p.src;
                if dst.net == 0 {
                    dst.net = net2.pup_net;
                }
                net2.send(0o201, p.id, dst, h, 2, &[net2.pup_net, net2.pup_net, h, 0]);
            }
        }));
        let (net2, names, boot, client_name) = (net.clone(), names.clone(), boot.clone(), client_name.clone());
        let (auth_accounts, auth_dir, mail_store) = (auth_accounts.clone(), auth_dir.clone(), mail_store.clone());
        net.listen(h, 4, Arc::new(move |p: &Pup| {
            misc(&net2, h, p, &names, &client_name, time_clock, pup_time, &boot, &auth_accounts, auth_dir.as_ref(), mail_store.as_ref());
        }));
        // Echo (socket 5): echoMe (1) comes back as iAmEcho (2).
        let net2 = net.clone();
        net.listen(h, 5, Arc::new(move |p: &Pup| {
            if p.ptype == 1 {
                let dst = PupAddr { net: if p.src.net == 0 { net2.pup_net } else { p.src.net }, ..p.src };
                net2.send(2, p.id, dst, h, 5, &p.data);
            }
        }));
    }

    (net, boot)
}

const IDP_RIP: u8 = 1;
pub(crate) const IDP_ECHO: u8 = 2;
pub(crate) const XNS_ECHO_SOCKET: u16 = 2;
pub(crate) const ECHO_REQUEST: u16 = 1;
pub(crate) const ECHO_REPLY: u16 = 2;
const IDP_PEX: u8 = 4;
const IDP_OLD_PEX: u8 = 0o173;
const XNS_RIP_SOCKET: u16 = 1;
const XNS_TIME_SOCKET: u16 = 8;
const RIP_REQUEST: u16 = 1;
const RIP_RESPONSE: u16 = 2;
const PEX_CLIENT_TIME: u16 = 1;
/// 1968-01-01 in seconds since 1901: a time server's clock before this is not valid.
const WEDGED_BEFORE: u32 = 0x7e05_9280;

/// Answer an XNS Routing Information Protocol (socket 1) or XNS Time Protocol
/// v1/v2 (socket 8, PEX client type 1) IDP packet, shared by 10 Mb/s and 3 Mb/s
/// local networks.
pub(crate) fn xns_rip_or_time(idp: &[u8], here: xns::idp::Here, routes: &[([u8; 4], u16)], xns_time: bool, clock_offset: i64, zone: Option<time::Zone>, log: &dyn Fn(String)) -> Option<Vec<u8>> {
    if idp.len() < 32 {
        return None;
    }
    let ln = (u16::from_be_bytes([idp[2], idp[3]]) as usize).min(idp.len());
    if ln < 32 {
        return None;
    }
    let ptype = idp[5];
    let dst_socket = u16::from_be_bytes([idp[16], idp[17]]);
    let payload = &idp[30..ln];

    // Echo (socket 2, packet type 2): an echo request (1) comes back as a
    // reply (2) with the rest of the data as it came.
    if ptype == IDP_ECHO && dst_socket == XNS_ECHO_SOCKET && payload.len() >= 2 && u16::from_be_bytes([payload[0], payload[1]]) == ECHO_REQUEST {
        let req = xns::idp::Packet::parse(idp)?;
        let mut body = payload.to_vec();
        body[..2].copy_from_slice(&ECHO_REPLY.to_be_bytes());
        let src = xns::idp::Addr { net: here.net, host: here.host, socket: XNS_ECHO_SOCKET };
        return Some(xns::idp::build(IDP_ECHO, req.src, src, &body));
    }
    if ptype == IDP_RIP && dst_socket == XNS_RIP_SOCKET && payload.len() >= 2 && u16::from_be_bytes([payload[0], payload[1]]) == RIP_REQUEST {
        let mut body = Vec::with_capacity(8);
        body.extend_from_slice(&RIP_RESPONSE.to_be_bytes());
        // This network, and those the Internetwork Routing Service reaches.
        let table: Vec<([u8; 4], u16)> = std::iter::once((here.net, 1)).chain(routes.iter().copied()).collect();
        // A request names the networks it asks about; one tuple for all
        // networks (FFFFFFFF) asks for the whole table, and a network the
        // router does not know is answered with the infinite delay, 16
        // (Services 11.2 INRImpl entry 34).
        let asked: Vec<[u8; 4]> = payload[2..].as_chunks::<6>().0.iter().map(|t| [t[0], t[1], t[2], t[3]]).collect();
        if asked.contains(&[0xff; 4]) {
            for (net, delay) in &table {
                body.extend_from_slice(net);
                body.extend_from_slice(&delay.to_be_bytes());
            }
        } else {
            for net in asked {
                let delay = table.iter().find(|(n, _)| *n == net).map_or(16, |(_, d)| *d);
                body.extend_from_slice(&net);
                body.extend_from_slice(&delay.to_be_bytes());
            }
        }
        let req = xns::idp::Packet::parse(idp)?;
        let dst = xns::idp::Addr { net: here.net, ..req.src };
        let src = xns::idp::Addr { net: here.net, host: here.host, socket: XNS_RIP_SOCKET };
        log("xns: routing response".into());
        return Some(xns::idp::build(IDP_RIP, dst, src, &body));
    }

    if !xns_time || !matches!(ptype, IDP_PEX | IDP_OLD_PEX) || dst_socket != XNS_TIME_SOCKET || payload.len() < 6 {
        return None;
    }
    let client_type = u16::from_be_bytes([payload[4], payload[5]]);
    let old = ptype == IDP_OLD_PEX && client_type == PEX_CLIENT_TIME;
    if !old
        && (payload.len() < 10
            || client_type != PEX_CLIENT_TIME
            || u16::from_be_bytes([payload[6], payload[7]]) != 2
            || u16::from_be_bytes([payload[8], payload[9]]) != 1)
    {
        return None;
    }

    let t = (store::now_unix() + clock_offset + SECONDS_1901_TO_1970) as u32;
    // A time server whose clock reads before 1968 is wedged: it answers
    // only requests sent to it, not broadcasts (SDS 14 GVDS
    // TimeServerImpl.ReadValidTime and HandleTimeRequest).
    if t < WEDGED_BEFORE && idp[18..24] == [0xff; 6] {
        log("xns: time request broadcast while the clock is before 1968: no answer".into());
        return None;
    }
    let mut body = Vec::with_capacity(30);
    body.extend_from_slice(&payload[0..4]); // PEX ID
    body.extend_from_slice(&(if old { 2u16 } else { PEX_CLIENT_TIME }).to_be_bytes());
    if old {
        // TimeServerFormatOld (PupGateway, 1982): time, zone (west 0:00),
        // DST start/end (none), three spare words.
        body.extend_from_slice(&t.to_be_bytes());
        body.extend_from_slice(&[0u8; 12]);
    } else {
        // Time Protocol v2 response: version 2, type 2 (response), time,
        // the zone (west 0, east 1; hours, minutes), the daylight time
        // days, accuracy known (1), tolerance 10 ms.
        let z = zone.unwrap_or(time::Zone { east_minutes: 0, dst_start: 0, dst_end: 0 });
        let (east, hours, minutes) = z.parts();
        for w in [2u16, 2, (t >> 16) as u16, t as u16, u16::from(east), u16::from(hours), u16::from(minutes), z.dst_start, z.dst_end, 1, 0, 10] {
            body.extend_from_slice(&w.to_be_bytes());
        }
    }
    let req = xns::idp::Packet::parse(idp)?;
    log("xns: time response".into());
    Some(xns::idp::reply(&req, here, ptype, true, &body))
}

/// Periodic Gateway Information broadcast interval (30 s, per Pup Gateway
/// Information Protocol / jdersch IFS).
const GATEWAY_INFO_PERIOD_NS: u64 = 30_000_000_000;

/// Local Pup and XNS Time/RIP services (multi-host FTP, LookupFile, Grapevine,
/// name/time/gateway) bridged onto the 3 Mb/s Ethernet used by Alto, Dolphin
/// and Dorado.
pub struct Pup3 {
    net: Arc<PupNet>,
    pub(crate) replies: Receiver<Vec<u16>>,
    next_poll: u64,
    gw_next: u64,
    gw_id: u32,
    xns_time: bool,
    time_clock_offset: i64,
    /// The boot server, when Pup boot is on.
    pub boot: Option<boot3::Boot3>,
    /// When attached to a running `Server`, its weak handle and the last
    /// `services_gen` built from it, so service/volume/boot changes apply
    /// live without restarting the workstation.
    live: Option<(std::sync::Weak<server::Server>, u64)>,
}

impl Pup3 {
    pub fn new(pup_net: u8, s: services::Services, clock_offset: i64) -> Self {
        Self::with_time_clock(pup_net, s, clock_offset, clock_offset)
    }

    pub fn with_time_clock(pup_net: u8, s: services::Services, clock_offset: i64, time_clock_offset: i64) -> Self {
        Self::with_time_clock_logged(pup_net, s, clock_offset, time_clock_offset, true)
    }

    fn with_time_clock_logged(pup_net: u8, s: services::Services, clock_offset: i64, time_clock_offset: i64, log_store: bool) -> Self {
        let pup_net = if pup_net == 0 { PUP_NET } else { pup_net };
        let xns_time = s.xns_time;
        let boot_cfg = s.pup_boot.then(|| (s.boot_dir.clone(), s.boot_files.clone(), s.shares.clone(), s.boot_stats.clone()));
        let (tx, replies) = channel();
        let (net, _) = start_pup_services(Output::Ethernet3(tx), pup_net, s, clock_offset, time_clock_offset, false, log_store);
        let boot = boot_cfg.map(|(dir, files, shares, stats)| {
            boot3::Boot3::new(net.ours[0], dir, &files, store::FileStore::new(shares), time_clock_offset)
                .with_hosts(net.ours.clone())
                .with_net(pup_net)
                .with_stats(stats)
        });
        Self { net, replies, next_poll: 0, gw_next: GATEWAY_INFO_PERIOD_NS, gw_id: 1, xns_time, time_clock_offset, boot, live: None }
    }

    fn drain_boot_log(&mut self) {
        if let Some(boot) = &mut self.boot {
            for line in boot.log.drain(..) {
                self.net.log(line);
            }
        }
    }

    /// A 3 Mb Ethernet attachment that tracks a live `Server`, rebuilding its
    /// Pup/Boot services whenever the server's services, volumes or boot
    /// configuration change.
    pub(crate) fn live(server: std::sync::Weak<server::Server>) -> Self {
        if let Some(s) = server.upgrade() {
            let gen = s.services_gen();
            let (net, services, offset) = s.pup3_config();
            let mut p = Self::new(net, services, offset);
            p.live = Some((server, gen));
            p
        } else {
            Self::new(PUP_NET, services::Services::default(), 0)
        }
    }

    fn sync_live(&mut self) {
        let Some((weak, last_gen)) = &mut self.live else { return };
        let Some(server) = weak.upgrade() else { return };
        let cur = server.services_gen();
        if cur == *last_gen {
            return;
        }
        let weak = weak.clone();
        let (pup_net, services, offset) = server.pup3_config();
        let mut fresh = Self::new(pup_net, services, offset);
        fresh.live = Some((weak, cur));
        *self = fresh;
    }

    pub fn has_host(&self, host: u8) -> bool {
        self.net.ours.contains(&host)
    }

    pub fn receive_ns(&mut self, frame: &[u16], now: u64) -> bool {
        self.sync_live();
        self.net.clock.tick();
        let dst = (frame[0] >> 8) as u8;
        if dst != 0 && !self.has_host(dst) {
            return false;
        }
        let idp: Vec<u8> = frame[2..].iter().flat_map(|w| w.to_be_bytes()).collect();
        let Some(reply) = xns_rip_or_time(&idp, self.net.here, &[], self.xns_time, self.time_clock_offset, self.net.zone, &|l| self.net.log(l)) else {
            return false;
        };
        let from = frame[0] as u8;
        let mut out = vec![u16::from_be_bytes([from, self.net.ours[0]]), u16::from_be_bytes(ET_XNS)];
        out.extend(words(&reply));
        self.next_poll = self.next_poll.max(now + 2_000_000);
        if let Output::Ethernet3(tx) = &self.net.out {
            let _ = tx.send(out);
        }
        true
    }

    pub fn receive(&mut self, frame: &[u16], now: u64) -> bool {
        self.sync_live();
        self.net.clock.tick();
        if self.boot.as_mut().is_some_and(|b| b.receive(frame, now)) {
            self.drain_boot_log();
            return true;
        }
        self.drain_boot_log();
        let bytes: Vec<u8> = frame[2..].iter().flat_map(|w| w.to_be_bytes()).collect();
        let Some(mut p) = parse_pup(&bytes) else {
            self.net.log("pup: bad checksum".into());
            return false;
        };
        if p.src.host == 0 {
            p.src.host = (frame[0] & 0xff) as u8;
        }
        let eth_dst = (frame[0] >> 8) as u8;
        let host = if p.dst.host != 0 {
            p.dst.host
        } else if eth_dst != 0 {
            eth_dst
        } else {
            self.net.ours[0]
        };
        if !self.net.ours.contains(&host) {
            return false;
        }
        let handler = self.net.st.lock().unwrap().handlers.get(&(host, p.dst.socket)).cloned();
        if let Some(h) = handler {
            // Leave a 2 ms turnaround before delivering any reply so the
            // 3 Mb/s Ethernet receiver has re-armed after finishing TX.
            self.next_poll = self.next_poll.max(now + 2_000_000);
            h(&p);
            true
        } else {
            self.net.log(format!(
                "pup: type {:o} to {:o}#{:o}#{:o} from {:o}#{:o}#{:o}: no listener",
                p.ptype, p.dst.net, p.dst.host, p.dst.socket, p.src.net, p.src.host, p.src.socket
            ));
            false
        }
    }

    pub fn poll(&mut self, now: u64) -> Option<Vec<u16>> {
        self.sync_live();
        self.net.clock.tick();
        if let Some(f) = self.boot.as_mut().and_then(|b| b.poll(now)) {
            self.drain_boot_log();
            return Some(f);
        }
        self.drain_boot_log();
        if now >= self.gw_next {
            self.gw_next = now + GATEWAY_INFO_PERIOD_NS;
            let primary = self.net.ours[0];
            let p = Pup {
                ptype: 0o201,
                id: self.gw_id,
                dst: PupAddr { net: self.net.pup_net, host: 0, socket: 2 },
                src: PupAddr { net: self.net.pup_net, host: primary, socket: 2 },
                data: vec![self.net.pup_net, self.net.pup_net, primary, 0],
            };
            self.gw_id = self.gw_id.wrapping_add(1);
            let mut frame = vec![u16::from_be_bytes([0, primary]), u16::from_be_bytes(ET_PUP)];
            frame.extend(words(&make_pup(&p)));
            return Some(frame);
        }
        if now < self.next_poll {
            return None;
        }
        let frame = self.replies.try_recv().ok();
        self.next_poll = now + if frame.is_some() { 2_000_000 } else { 1_000_000 };
        frame
    }

    pub fn next_event(&self) -> u64 {
        self.next_poll.min(self.gw_next).min(self.boot.as_ref().map_or(u64::MAX, boot3::Boot3::next_event))
    }
}

impl Drop for Pup3 {
    fn drop(&mut self) {
        self.net.hang_up();
    }
}

impl LocalLink {
    /// The services as one station of a shared network: they take frames
    /// sent to them or to a group, from any machine.
    pub fn shared(s: services::Services, time_clock_offset: i64) -> LocalLink {
        let host = s.here.host;
        let mut l = Self::start_with_time_clock(s, 0, time_clock_offset, host);
        l.local = None;
        l
    }

    pub fn start(s: services::Services, clock_offset: i64, local: [u8; 6]) -> LocalLink {
        Self::start_with_time_clock(s, clock_offset, clock_offset, local)
    }

    pub fn start_with_time_clock(s: services::Services, clock_offset: i64, time_clock_offset: i64, local: [u8; 6]) -> LocalLink {
        let pup_net = if s.pup_net == 0 { PUP_NET } else { s.pup_net };
        let xns_time = s.xns_time;
        let xns = xns::Xns::for_services(&s).map(Arc::new);
        let (tx_in, rx_in) = channel::<Vec<u8>>();
        let (tx_out, rx_out) = channel::<Vec<u8>>();
        let router = s.router.clone();
        let client = s.client.clone();
        let wire = tx_out.clone();
        // Bridge 3 Mb encapsulated (`0xBEEF`) frames to Pup3 only when a Pup service is enabled.
        let pup3 = s.has_pup().then(|| {
            let p3 = Pup3::with_time_clock_logged(pup_net, s.clone(), clock_offset, time_clock_offset, false);
            (Arc::new(Mutex::new(p3)), std::time::Instant::now())
        });
        let (net, boot) = start_pup_services(Output::Ethernet10(tx_out.clone()), pup_net, s, clock_offset, time_clock_offset, true, true);
        if let Some(r) = &router {
            // Packets from other networks: onto the Ethernet, and to these
            // services when they are for this host.
            let (here, me) = (net.here, tx_in.clone());
            r.attach(Arc::new(move |idp: &[u8]| {
                let Some(p) = xns::idp::Packet::parse(idp) else { return };
                let mut f = p.dst.host.to_vec();
                f.extend_from_slice(&here.host);
                f.extend_from_slice(&ET_XNS);
                f.extend_from_slice(idp);
                if f.len() < 60 {
                    f.resize(60, 0);
                }
                let broadcast = p.dst.host == [0xff; 6];
                if broadcast || p.dst.host == here.host {
                    let _ = me.send(f.clone());
                }
                if p.dst.host != here.host {
                    let _ = wire.send(f);
                }
            }));
        }
        let link = LocalLink { net: net.clone(), tx: tx_in, rx: rx_out, local: Some(local) };
        if let Some(c) = &client {
            c.attach(&net);
        }
        if let Some(x) = &xns {
            x.start_timer(&net);
        }
        if let Some((pup3, epoch)) = &pup3 {
            let (pup3, epoch, net, tx_out) = (pup3.clone(), *epoch, net.clone(), tx_out.clone());
            std::thread::Builder::new().name("drongo pup3 tick".into()).spawn(move || {
                while !net.gone() {
                    let sleep = {
                        let mut p3 = pup3.lock().unwrap();
                        let now_ns = epoch.elapsed().as_nanos() as u64;
                        while let Some(frame) = p3.poll(now_ns) {
                            let src_host = (frame[0] & 0xff) as u8;
                            let enc = encapsulate_ether3(src_host, &frame);
                            if let Some(st) = &net.stats {
                                st.frame_out(enc.len());
                            }
                            if tx_out.send(enc).is_err() {
                                return;
                            }
                        }
                        let wait_ns = p3.next_event().saturating_sub(now_ns);
                        std::time::Duration::from_nanos(wait_ns).clamp(std::time::Duration::from_millis(1), std::time::Duration::from_millis(20))
                    };
                    std::thread::sleep(sleep);
                }
            }).ok();
        }

        std::thread::spawn(move || {
            while let Ok(f) = rx_in.recv() {
                if f.len() >= 14 && [f[12], f[13]] == ET_ETHER3 {
                    if let Some((pup3, epoch)) = &pup3 {
                        if let Some(st) = &net.stats {
                            st.frame_in(f.len());
                        }
                        let mut p3 = pup3.lock().unwrap();
                        if f[6..11] == ETHER3_MAC_PREFIX && p3.has_host(f[11]) {
                            continue;
                        }
                        if let Some(words) = decapsulate_ether3(&f) {
                            let now_ns = epoch.elapsed().as_nanos() as u64;
                            match words.get(1) {
                                Some(&0o3000) if words.len() >= 17 => {
                                    p3.receive_ns(&words, now_ns);
                                }
                                Some(&0o1000) if words.len() >= 13 => {
                                    p3.receive(&words, now_ns);
                                }
                                _ => {}
                            }
                            while let Some(reply) = p3.poll(now_ns) {
                                let src_host = (reply[0] & 0xff) as u8;
                                let enc = encapsulate_ether3(src_host, &reply);
                                if let Some(st) = &net.stats {
                                    st.frame_out(enc.len());
                                }
                                let _ = tx_out.send(enc);
                            }
                        }
                    }
                    continue;
                }
                net.receive(&f, &|f| {
                    if client.as_ref().is_some_and(|c| c.receive(net.here, f)) {
                        return;
                    }
                    let routes = router.as_ref().map(|r| r.routes()).unwrap_or_default();
                    if f[0..6] == net.here.host && net.routed(&f[14..]) {
                        // For another network, through the router.
                    } else if let Some(reply) = xns_rip_or_time(&f[14..], net.here, &routes, xns_time, time_clock_offset, net.zone, &|l| net.log(l)) {
                        if reply.get(5) == Some(&IDP_ECHO) {
                            if let Some(st) = &net.stats {
                                st.echo(reply.len());
                            }
                        }
                        net.frame(f[6..12].try_into().unwrap(), ET_XNS, &reply);
                    } else if !xns.as_ref().is_some_and(|x| x.receive(&net, f)) {
                        boot.xns(&net, f);
                    }
                });
            }
        });
        link
    }
}

/// Read a Mesa StringBody (len: u16, maxLen: u16, padded bytes) from `b` at `off`,
/// returning `(string, next_offset)`.
fn mesa_string(b: &[u8], off: usize) -> Option<(String, usize)> {
    if b.len() < off + 4 {
        return None;
    }
    let len = u16::from_be_bytes([b[off], b[off + 1]]) as usize;
    let max_len = u16::from_be_bytes([b[off + 2], b[off + 3]]) as usize;
    let end = off + 4 + len;
    if b.len() < end {
        return None;
    }
    let s = String::from_utf8_lossy(&b[off + 4..end]).into_owned();
    let step = max_len.max(len);
    let next = off + 4 + step + (step & 1);
    Some((s, next))
}

/// Check a Pup MiscServices AuthenticateRequest user/password against
/// configured accounts and the Clearinghouse directory.
fn pup_authenticate(user: &str, password: &str, accounts: &[services::Account], directory: Option<&Arc<chs::Database>>) -> bool {
    let user = user.trim();
    if user.is_empty() {
        return false;
    }
    if accounts.iter().any(|a| a.on && a.user.trim().eq_ignore_ascii_case(user) && a.password == password) {
        return true;
    }
    if let Some(db) = directory {
        let default = db.complete(&chs::Name::default());
        let (object, registry) = user.rsplit_once('.').unwrap_or((user, ""));
        let domain = if !registry.is_empty() && db.domain_exists(&default.organization, registry) {
            registry.to_string()
        } else {
            default.domain.clone()
        };
        let n = chs::Name::new(object, &domain, &default.organization);
        if let Some(d) = db.distinguished(&n) {
            return db.check_password(&d, password);
        }
    }
    false
}

fn misc(
    net: &Arc<PupNet>,
    h: u8,
    p: &Pup,
    names: &[(String, u8, u32)],
    client_name: &str,
    clock: i64,
    pup_time: bool,
    boot: &Arc<Boot>,
    accounts: &[services::Account],
    directory: Option<&Arc<chs::Database>>,
    mail: Option<&Arc<mail::Store>>,
) {
    // Fill in dst.net when the requester doesn't know its net yet (per Pup
    // MiscServices / jdersch IFS: clients learn their local network from
    // the reply's destination port).
    let dst = PupAddr { net: if p.src.net == 0 { net.pup_net } else { p.src.net }, ..p.src };
    match p.ptype {
        0o200 if pup_time => {
            // String time: raw ASCII "DD-MMM-YY HH:MM:SS" (no timezone suffix).
            let full = store::ftp_date(store::now_unix() + clock);
            let s = full.rsplit_once(' ').map_or(full.as_str(), |(dt, _)| dt);
            net.send(0o201, p.id, dst, h, 4, s.as_bytes());
            net.log(format!("string time to {:o}#{:o}#", p.src.net, p.src.host));
        }
        0o204 if pup_time => {
            // Old Alto time: 32-bit seconds since 1901 GMT (Alto OS / NetExec).
            let t = (store::now_unix() + clock + SECONDS_1901_TO_1970) as u32;
            net.send(0o205, p.id, dst, h, 4, &t.to_be_bytes());
            net.log(format!("old alto time to {:o}#{:o}#", p.src.net, p.src.host));
        }
        0o206 if pup_time => {
            // New Alto time: seconds since 1901 GMT, then the zone (a sign bit
            // set for east, the hours; the minutes) and the daylight-time
            // days (366, 366 when DST is not observed, per Pup MiscServices spec).
            let t = (store::now_unix() + clock + SECONDS_1901_TO_1970) as u32;
            let z = net.zone.unwrap_or(time::Zone::PACIFIC);
            let (east, hours, minutes) = z.parts();
            let (dst_start, dst_end) = if z.dst_start == 0 && z.dst_end == 0 { (366u16, 366u16) } else { (z.dst_start, z.dst_end) };
            let mut d = t.to_be_bytes().to_vec();
            d.extend_from_slice(&[if east { 0x80 | hours } else { hours }, minutes]);
            d.extend_from_slice(&dst_start.to_be_bytes());
            d.extend_from_slice(&dst_end.to_be_bytes());
            net.send(0o207, p.id, dst, h, 4, &d);
            net.log(format!("time to {:o}#{:o}#", p.src.net, p.src.host));
        }
        0o210 | 0o214 => {
            // Mail check (Msg 210b, Laurel 214b): check shared Mail Service if active.
            let who = String::from_utf8_lossy(&p.data);
            let user = who.trim().split(['.', ':']).next().unwrap_or("").trim();
            let mailbox = mail.and_then(|m| {
                m.mailboxes().unwrap_or_default().into_iter().find(|mb| {
                    let short = mb.split(':').next().unwrap_or("").trim();
                    short.eq_ignore_ascii_case(user)
                }).map(|mb| (m, mb))
            });
            match mailbox {
                Some((m, mb)) if m.deliveries(&mb).unwrap_or_default().iter().any(|d| !d.known) => {
                    net.send(0o211, p.id, dst, h, 4, b"You've got mail!");
                }
                Some(_) => {
                    net.send(0o212, p.id, dst, h, 4, &[]);
                }
                None => {
                    net.send(0o213, p.id, dst, h, 4, b"No such mailbox.");
                }
            }
        }
        0o220 => {
            let name = String::from_utf8_lossy(&p.data).into_owned();
            let (base, sock) = match name.split_once('+') {
                Some((b, s)) => (b.to_string(), u32::from_str_radix(s, 8).ok()),
                None => (name.clone(), None),
            };
            let hit = names.iter().find(|(n, _, _)| n.eq_ignore_ascii_case(&base)).map(|&(_, hh, s)| (hh, s));
            let hit = hit.or_else(|| {
                let st = net.st.lock().unwrap();
                client_name.eq_ignore_ascii_case(&base).then(|| st.macs.keys().copied().find(|&k| k >= CLIENT_BASE)).flatten().map(|hh| (hh, 0))
            });
            match hit {
                Some((hh, s)) => {
                    let s = sock.unwrap_or(s);
                    let mut d = vec![net.pup_net, hh];
                    d.extend_from_slice(&s.to_be_bytes());
                    net.send(0o221, p.id, dst, h, 4, &d);
                    net.log(format!("name lookup {name} -> {:o}#{hh:o}#{s:o}", net.pup_net));
                }
                None => {
                    net.send(0o222, p.id, dst, h, 4, b"Name not found");
                    net.log(format!("name lookup {name}: not found"));
                }
            }
        }
        0o223 if p.data.len() >= 2 => {
            let host = p.data[1];
            let name = if host >= CLIENT_BASE {
                Some(client_name.to_string())
            } else {
                names.iter().find(|(_, hh, s)| *hh == host && *s == 0).map(|(n, _, _)| n.clone())
            };
            match name {
                Some(n) => net.send(0o224, p.id, dst, h, 4, n.as_bytes()),
                None => net.send(0o222, p.id, dst, h, 4, b"Address not found"),
            }
        }
        0o244 => boot.eftp(net, h, p),
        0o250 => {
            // Pup User Authentication: two Mesa StringBodys (username, password).
            let ok = mesa_string(&p.data, 0)
                .and_then(|(user, next)| mesa_string(&p.data, next).map(|(pass, _)| (user, pass)))
                .is_some_and(|(user, pass)| pup_authenticate(&user, &pass, accounts, directory));
            if ok {
                net.send(0o251, p.id, dst, h, 4, &[]);
            } else {
                net.send(0o252, p.id, dst, h, 4, b"Invalid username or password.");
            }
        }
        t => net.log(format!("misc: type {t:o} not answered")),
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod robustness;
