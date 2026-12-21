//! Booting on the 3 Mb Ethernet: the Pup boot server a Dolphin, Dorado or
//! Alto finds at power-on, run on the emulated machine's own time so its
//! pacing matches what the machine's microcode and germ expect.
//!
//! - **D0 microcode** (MiscServices, Pup type 264b): the file for boot
//!   number BFI + 3000b, its first 256 words skipped, in answers of type
//!   265b of 3 x 84 words (PupID = 1,,packet number), then an empty one;
//! - **EFTP boot** (bootFileSend, 244b): the boot file in EFTPData (30b)
//!   packets of 512 bytes, each acknowledged (31b), then EFTPEnd (32b);
//! - **BootDirectory** (257b on socket 4): 260b answers listing each boot
//!   file's number, creation date (seconds since 1901) and BCPL name;
//! - **Breath of Life**: the Alto EtherBoot loader (Ethernet type 602b)
//!   broadcast every five seconds.
//!
//! Boot files come from the Pup entries of the boot file list and from
//! the boot folder: `<octal>.eb` (microcode and Pilot boot files in
//! Ethernet format) or `<octal>.boot` (Alto boot files), named by a
//! `BootDirectory` file in the format of [Indigo]<Portola>BootDirectory.txt.
//! The loader is the folder's `BreathOfLife` file, or the words of
//! [Indigo]<PupGateway>Calaveras>Private>EtherBoot.mesa.

use crate::boot_service::requests::{Asker, Outcome};
use crate::store::FileStore;
use crate::BootFile;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;

/// A 3 Mb Ethernet frame in words: [dst,,src host], type, then the packet.
pub type Frame = Vec<u16>;

const PUP: u16 = 0o1000;
const MICROCODE_REQUEST: u16 = 0o264;
const MICROCODE_ANSWER: u16 = 0o265;
const BOOT_FILE_REQUEST: u16 = 0o244;
const BOOT_DIRECTORY_REQUEST: u16 = 0o257;
const BOOT_DIRECTORY_REPLY: u16 = 0o260;
const EFTP_DATA: u16 = 0o30;
const EFTP_ACK: u16 = 0o31;
const EFTP_END: u16 = 0o32;
/// The server's socket for EFTP boot transfers.
const EFTP_SOCKET: u16 = 0o1234;
/// Words of file data per EFTP packet (512 bytes).
const EFTP_CHUNK: usize = 256;
/// How long the server takes to answer an acknowledgement.  A real server
/// (an Alto or IFS) took milliseconds, and the germ arms its receiver only
/// after its own packet has gone, so an instant answer would be missed.
const EFTP_TURNAROUND_NS: u64 = 10_000_000;
/// Resending an unacknowledged EFTP packet, up to EFTP_TRIES times.
const EFTP_RETRY_NS: u64 = 1_000_000_000;
const EFTP_TRIES: u32 = 20;
const MISC_SOCKET: u16 = 4;
const BREATH_OF_LIFE: u16 = 0o602;
const BOL_INITIAL_NS: u64 = 1_000_000_000;
const BOL_PERIOD_NS: u64 = 5_000_000_000;
const EPOCH_1901_TO_1970: i64 = 2_177_452_800;
const BFI_OFFSET: u16 = 0o3000;
/// Words of file data per microcode answer (3N for the EPROM loader).
const CHUNK: usize = 3 * 84;
/// A word's time on the 3 Mb Ethernet (2.94 Mb/s, 16 bits).
const WORD_NS: u64 = 5440;
/// The most data one BootDirectory reply carries.
const DIRECTORY_BYTES: usize = 532;

/// An EFTP transfer under way.
struct Eftp {
    bfn: u16,
    dst: u8,
    dst_net: u8,
    src_host: u8,
    socket: [u16; 2],
    data: Vec<u16>,
    seq: u16,
    /// The end packet has been sent (and is what awaits an ack).
    ending: bool,
    tries: u32,
}

pub struct Boot3 {
    pub host: u8,
    hosts: Vec<u8>,
    pup_net: u8,
    dir: Option<PathBuf>,
    files: BTreeMap<u16, BootFile>,
    store: FileStore,
    stats: std::sync::Arc<crate::boot_service::Stats>,
    /// Whether requests are answered; they are recorded in any case.
    on: bool,
    /// Seconds the network's clock runs from the host's: boot file dates
    /// in the host's era are moved by it.
    clock_offset: i64,
    /// Frames to send: when, the frame, and whether it is an EFTP packet
    /// to resend until acknowledged.
    pending: VecDeque<(u64, Frame, bool)>,
    eftp: Option<Eftp>,
    bol: Option<Vec<u16>>,
    bol_next: u64,
    pub log: Vec<String>,
}

/// The Alto Ethernet boot loader (`bootLoaderProgram` from
/// `[Indigo]<PupGateway>Calaveras>Private>EtherBoot.mesa`), broadcast as a
/// Breath of Life packet (Ethernet type 602b) so Alto, Dolphin, and Dorado
/// EtherBoot work without having to mirror Indigo's PupGateway volume.
const DEFAULT_BREATH_OF_LIFE: [u16; 254] = [
    0o000000, 0o000602, 0o022574, 0o100000, 0o040437, 0o102000, 0o034431, 0o164000,
    0o061005, 0o102460, 0o024567, 0o034572, 0o061006, 0o024565, 0o034570, 0o061006,
    0o024564, 0o034566, 0o061006, 0o020565, 0o034565, 0o061005, 0o125220, 0o046573,
    0o020576, 0o061004, 0o123400, 0o030551, 0o041211, 0o004416, 0o000000, 0o001000,
    0o000026, 0o000244, 0o000000, 0o000000, 0o000000, 0o000000, 0o000004, 0o000000,
    0o000000, 0o000020, 0o177777, 0o055210, 0o025400, 0o107000, 0o045400, 0o041411,
    0o020547, 0o041207, 0o020544, 0o061004, 0o006531, 0o034517, 0o030544, 0o051606,
    0o020510, 0o041605, 0o042526, 0o102460, 0o041601, 0o020530, 0o061004, 0o021601,
    0o101014, 0o000414, 0o061020, 0o014737, 0o000773, 0o014517, 0o000754, 0o020517,
    0o061004, 0o030402, 0o002402, 0o000000, 0o000732, 0o034514, 0o162414, 0o000746,
    0o021001, 0o024511, 0o106414, 0o000742, 0o021003, 0o163400, 0o035005, 0o024501,
    0o106415, 0o175014, 0o000733, 0o021000, 0o042465, 0o034457, 0o056445, 0o055775,
    0o055776, 0o101300, 0o041400, 0o020467, 0o041401, 0o020432, 0o041402, 0o121400,
    0o041403, 0o021006, 0o041411, 0o021007, 0o041412, 0o021010, 0o041413, 0o021011,
    0o041406, 0o021012, 0o041407, 0o021013, 0o041410, 0o015414, 0o006427, 0o012434,
    0o006426, 0o020421, 0o024437, 0o134000, 0o030417, 0o002422, 0o177035, 0o000026,
    0o000415, 0o000427, 0o000567, 0o000607, 0o000777, 0o177751, 0o177641, 0o177600,
    0o000225, 0o177624, 0o001013, 0o000764, 0o000431, 0o000712, 0o000634, 0o000735,
    0o000611, 0o000567, 0o000564, 0o000566, 0o000036, 0o000002, 0o000003, 0o000015,
    0o000030, 0o000377, 0o001000, 0o177764, 0o000436, 0o054731, 0o050750, 0o020753,
    0o040745, 0o102460, 0o040737, 0o020762, 0o061004, 0o020734, 0o105304, 0o000406,
    0o020743, 0o101014, 0o014741, 0o000772, 0o002712, 0o034754, 0o167700, 0o116415,
    0o024752, 0o021001, 0o106414, 0o000754, 0o021000, 0o024703, 0o106414, 0o000750,
    0o021003, 0o163400, 0o024736, 0o106405, 0o000404, 0o121400, 0o101404, 0o000740,
    0o044714, 0o021005, 0o042732, 0o024664, 0o122405, 0o000404, 0o101405, 0o004404,
    0o000727, 0o010656, 0o034654, 0o024403, 0o120500, 0o101404, 0o000777, 0o040662,
    0o040664, 0o040664, 0o102520, 0o061004, 0o020655, 0o101015, 0o000776, 0o106415,
    0o001400, 0o014634, 0o000761, 0o020673, 0o061004, 0o000400, 0o061005, 0o102000,
    0o143000, 0o034672, 0o024667, 0o166400, 0o061005, 0o004670, 0o020663, 0o034664,
    0o164000, 0o147000, 0o061005, 0o024762, 0o132414, 0o133000, 0o020636, 0o034416,
    0o101015, 0o156415, 0o131001, 0o000754, 0o024643, 0o044625, 0o101015, 0o000750,
    0o014623, 0o004644, 0o020634, 0o061004, 0o002000, 0o176764,
];

/// The boot file number a Pup asks for.
pub(crate) fn requested(frame: &[u16]) -> Option<u16> {
    let number = *frame.get(5)?;
    match frame[3] & 0xff {
        MICROCODE_REQUEST => Some(number.wrapping_add(BFI_OFFSET)),
        BOOT_FILE_REQUEST => Some(number),
        _ => None,
    }
}

impl Boot3 {
    /// The boot server for host `host`: the Pup boot files (`xns` false)
    /// of `files`, found through `store`, and those in `dir`.
    pub fn new(host: u8, dir: Option<PathBuf>, files: &[BootFile], store: FileStore, clock_offset: i64) -> Boot3 {
        let mut by_number = BTreeMap::new();
        for f in files.iter().filter(|f| !f.xns) {
            if let Ok(n) = u16::try_from(f.number) {
                by_number.entry(n).or_insert_with(|| f.clone());
            }
        }
        let bol = dir
            .as_ref()
            .and_then(|d| std::fs::read(d.join("BreathOfLife")).ok())
            .filter(|b| b.len() <= 4096)
            .map(|b| b.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect())
            .or_else(|| {
                let path = BootFile::resolve("[Indigo]<PupGateway>Calaveras>Private>EtherBoot.mesa", &store)?;
                ether_boot(&std::fs::read(path).ok()?)
            })
            .or_else(|| Some(DEFAULT_BREATH_OF_LIFE.to_vec()));
        Boot3 {
            host,
            hosts: vec![host],
            pup_net: crate::PUP_NET,
            dir,
            files: by_number,
            store,
            stats: Default::default(),
            on: true,
            clock_offset,
            pending: VecDeque::new(),
            eftp: None,
            bol,
            bol_next: BOL_INITIAL_NS,
            log: Vec::new(),
        }
    }

    pub fn with_hosts(mut self, hosts: Vec<u8>) -> Self {
        if !hosts.is_empty() {
            self.hosts = hosts;
        }
        self
    }

    pub fn with_net(mut self, pup_net: u8) -> Self {
        self.pup_net = pup_net;
        self
    }

    pub fn with_stats(mut self, stats: std::sync::Arc<crate::boot_service::Stats>) -> Self {
        self.stats = stats;
        self
    }

    /// Whether the boot server is on.
    pub fn started(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Whether there is anything to boot from.
    pub fn any(&self) -> bool {
        !self.files.is_empty() || self.dir.as_ref().is_some_and(|d| d.is_dir())
    }

    /// Boot file `bfn`: the boot file list's, or the folder's `<bfn>.eb`
    /// or `<bfn>.boot`.
    pub fn path(&self, bfn: u16) -> Option<PathBuf> {
        if let Some(f) = self.files.get(&bfn) {
            return f.path(&self.store);
        }
        let d = self.dir.as_ref()?;
        ["eb", "boot"].iter().map(|x| d.join(format!("{bfn:o}.{x}"))).find(|p| p.is_file())
    }

    pub fn file(&self, bfn: u16) -> Option<Vec<u16>> {
        let p = self.path(bfn)?;
        // Boot files are at most a few hundred kilobytes.
        if std::fs::metadata(&p).ok()?.len() > 8 << 20 {
            return None;
        }
        let b = std::fs::read(p).ok()?;
        Some(b.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect())
    }

    /// The workstation `host`, on this network unless it says another.
    fn asker(&self, net: u8, host: u8) -> Asker {
        Asker::Pup { net: if net == 0 { self.pup_net } else { net }, host }
    }

    /// The words of the file `who` asks for; if there is none, that is
    /// recorded.
    fn find(&mut self, who: Asker, bfn: u16) -> Option<Vec<u16>> {
        if !self.on {
            self.settle(who, bfn, Outcome::ServiceOff);
            return None;
        }
        let words = self.file(bfn);
        self.stats.count(false, u64::from(bfn), words.is_some());
        if words.is_none() {
            let mapped = self.files.contains_key(&bfn);
            self.settle(who, bfn, if mapped { Outcome::FileMissing } else { Outcome::NoMapping });
        }
        words
    }

    /// Record what became of a request.
    fn settle(&mut self, who: Asker, bfn: u16, outcome: Outcome) {
        let file = self.files.get(&bfn).map(|f| f.file.as_str());
        let requests = &self.stats.requests;
        if outcome == Outcome::Sent {
            requests.note(who, false, u64::from(bfn), file, outcome);
        } else if let Some(line) = requests.refuse(who, false, u64::from(bfn), file, outcome) {
            self.log.push(line);
        }
    }

    /// The boot directory, as the replies' data: for each boot file, its
    /// number, creation date and BCPL name, at most 532 bytes a reply.
    pub fn directory(&self) -> Vec<Vec<u16>> {
        let text = self.dir.as_ref().and_then(|d| std::fs::read_to_string(d.join("BootDirectory")).ok()).unwrap_or_default();
        let mut entries: Vec<(u16, String)> = Vec::new();
        for line in text.lines() {
            let line = line.split(';').next().unwrap_or("").split("--").next().unwrap_or("");
            let mut it = line.split_whitespace();
            let (Some(n), Some(name)) = (it.next(), it.next()) else { continue };
            let Ok(bfn) = u16::from_str_radix(n, 8) else { continue };
            if !self.files.contains_key(&bfn) {
                entries.push((bfn, name.to_string()));
            }
        }
        for (&bfn, file) in &self.files {
            let leaf = file.file.rsplit(['>', '/', '\\']).next().unwrap_or_default();
            let name = leaf.split('!').next().unwrap_or_default();
            // CedarNetExec's name would also match its "Cedar" command.
            let name = if bfn == 0o200 && name.eq_ignore_ascii_case("CedarNetExec.boot") { "NetCedar.boot" } else { name };
            entries.push((bfn, name.to_string()));
        }
        let mut packets = Vec::new();
        let mut out = Vec::new();
        for (bfn, name) in entries {
            let Some(meta) = self.path(bfn).and_then(|p| std::fs::metadata(p).ok()) else { continue };
            let name = name.as_bytes();
            if name.len() > 255 {
                continue;
            }
            let record = 3 + 1 + name.len() / 2;
            if (out.len() + record) * 2 > DIRECTORY_BYTES {
                packets.push(std::mem::take(&mut out));
            }
            let unix = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
            // Dates already in the network's era (mirrored archives) stand.
            let shifted = unix + self.clock_offset;
            let t = (if self.clock_offset < 0 && unix < -self.clock_offset { unix } else { shifted.max(0) } + EPOCH_1901_TO_1970) as u32;
            out.extend_from_slice(&[bfn, (t >> 16) as u16, t as u16]);
            let mut b = vec![name.len() as u8];
            b.extend_from_slice(name);
            if b.len() % 2 == 1 {
                b.push(0);
            }
            out.extend(b.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])));
        }
        packets.push(out);
        packets
    }

    /// A Pup from `src_host`'s `src_socket` to `dst`'s `socket`.
    fn pup(&self, src_host: u8, dst_net: u8, dst: u8, socket: [u16; 2], src_socket: u16, ptype: u16, id: [u16; 2], data: &[u16]) -> Frame {
        let src_net = if dst_net != 0 { self.pup_net } else { 0 };
        let mut f = vec![u16::from(dst) << 8 | u16::from(src_host), PUP];
        f.push((data.len() * 2) as u16 + 0o26);
        f.push(ptype);
        f.extend_from_slice(&id);
        f.push(u16::from(dst_net) << 8 | u16::from(dst));
        f.extend_from_slice(&socket);
        f.push(u16::from(src_net) << 8 | u16::from(src_host));
        f.push(0);
        f.push(src_socket);
        f.extend_from_slice(data);
        // No checksum.
        f.push(0xffff);
        f
    }

    /// Take a frame meant for the boot server: whether it was one.
    pub fn receive(&mut self, frame: &[u16], now: u64) -> bool {
        if frame.len() < 13 || frame[1] != PUP {
            return false;
        }
        let dst = (frame[0] >> 8) as u8;
        if dst != 0 && dst != self.host && !self.hosts.contains(&dst) {
            return false;
        }
        let src_host = if dst == 0 { self.host } else { dst };
        let ptype = frame[3] & 0xff;
        let from = frame[0] as u8;
        let dst_net = (frame[9] >> 8) as u8;
        let who = self.asker(dst_net, from);
        let socket = [frame[10], frame[11]];
        let to_misc = frame[7] == 0 && frame[8] == MISC_SOCKET;
        match ptype {
            BOOT_DIRECTORY_REQUEST if to_misc && self.on => {
                // A directory longer than one Pup goes out as several
                // replies, 5 ms apart; the NetExec takes every reply that
                // comes while it listens.
                let packets = self.directory();
                self.log.push(format!("boot directory request from {from:o}: {} packets", packets.len()));
                for (k, data) in packets.into_iter().enumerate() {
                    let f = self.pup(src_host, dst_net, from, socket, MISC_SOCKET, BOOT_DIRECTORY_REPLY, [frame[4], frame[5]], &data);
                    self.pending.push_back((now + 2_000_000 + k as u64 * 5_000_000, f, false));
                }
                true
            }
            MICROCODE_REQUEST => {
                let id = frame[4];
                let bfn = requested(frame).unwrap_or_default();
                let Some(words) = self.find(who, bfn) else { return true };
                // Nothing acknowledges it, so sent is all that is known.
                self.settle(who, bfn, Outcome::Sent);
                self.log.push(format!("microcode request for {bfn:o} from {from:o}: {} words", words.len()));
                self.pending.clear();
                let body = &words[words.len().min(256)..];
                let mut t = now + 1_000_000;
                for (k, c) in body.chunks(CHUNK).enumerate() {
                    self.pending.push_back((t, self.pup(src_host, dst_net, from, socket, MISC_SOCKET, MICROCODE_ANSWER, [id, k as u16], c), false));
                    t += (c.len() as u64 + 20) * WORD_NS + 2_000_000;
                }
                let n = body.len().div_ceil(CHUNK) as u16;
                self.pending.push_back((t, self.pup(src_host, dst_net, from, socket, MISC_SOCKET, MICROCODE_ANSWER, [id, n], &[]), false));
                true
            }
            BOOT_FILE_REQUEST => {
                let bfn = frame[5];
                let Some(words) = self.find(who, bfn) else { return true };
                // A repeated request restarts a transfer to the same requester.
                self.log.push(format!("boot file request for {bfn:o} from {from:o}: {} words", words.len()));
                self.eftp = Some(Eftp { bfn, dst: from, dst_net, src_host, socket, data: words, seq: 0, ending: false, tries: 0 });
                self.eftp_send(now);
                true
            }
            EFTP_ACK if frame[7..9] == [0, EFTP_SOCKET] => {
                let Some(e) = &mut self.eftp else { return true };
                if from != e.dst || frame[5] != e.seq {
                    return true;
                }
                if e.ending {
                    self.log.push(format!("boot file sent to {from:o}"));
                    let bfn = e.bfn;
                    self.settle(who, bfn, Outcome::Sent);
                    self.eftp = None;
                    self.pending.retain(|p| !p.2);
                } else {
                    e.seq += 1;
                    self.eftp_send(now);
                }
                true
            }
            _ => false,
        }
    }

    /// Queue the EFTP packet the transfer waits to have acknowledged.
    fn eftp_send(&mut self, now: u64) {
        let Some(e) = &self.eftp else { return };
        let off = usize::from(e.seq) * EFTP_CHUNK;
        let ending = off >= e.data.len();
        let f = if ending {
            self.pup(e.src_host, e.dst_net, e.dst, e.socket, EFTP_SOCKET, EFTP_END, [0, e.seq], &[])
        } else {
            let end = (off + EFTP_CHUNK).min(e.data.len());
            self.pup(e.src_host, e.dst_net, e.dst, e.socket, EFTP_SOCKET, EFTP_DATA, [0, e.seq], &e.data[off..end])
        };
        if let Some(e) = self.eftp.as_mut() {
            e.ending = ending;
            e.tries = 0;
        }
        self.pending.retain(|p| !p.2);
        self.pending.push_back((now + EFTP_TURNAROUND_NS, f, true));
    }

    /// The next frame due by `now`.
    pub fn poll(&mut self, now: u64) -> Option<Frame> {
        if !self.on {
            return None;
        }
        if now >= self.bol_next {
            if let Some(loader) = &self.bol {
                self.bol_next = now + BOL_PERIOD_NS;
                if self.eftp.is_none() {
                    let mut f = vec![(0o377 << 8) | u16::from(self.host), BREATH_OF_LIFE];
                    f.extend_from_slice(&loader[2.min(loader.len())..]);
                    f.resize(256, 0);
                    return Some(f);
                }
            }
        }
        if !self.pending.front().is_some_and(|p| p.0 <= now) {
            return None;
        }
        let (_, f, eftp) = self.pending.pop_front()?;
        if let Some(mut e) = eftp.then(|| self.eftp.take()).flatten() {
            // Keep a copy to resend if no acknowledgement comes.
            e.tries += 1;
            if e.tries <= EFTP_TRIES {
                self.pending.push_back((now + EFTP_RETRY_NS, f.clone(), true));
                self.eftp = Some(e);
            } else {
                let (who, bfn) = (self.asker(e.dst_net, e.dst), e.bfn);
                self.settle(who, bfn, Outcome::Failed);
            }
        }
        Some(f)
    }

    /// When the next frame is due.
    pub fn next_event(&self) -> u64 {
        if !self.on {
            return u64::MAX;
        }
        let bol = if self.bol.is_some() { self.bol_next } else { u64::MAX };
        self.pending.front().map_or(u64::MAX, |p| p.0).min(bol)
    }
}

/// EtherBoot.mesa's bootLoaderProgram: an octal array with a commented
/// address before each word.  Every address is checked, so an incomplete
/// source cannot put a truncated loader on the wire.
pub fn ether_boot(bytes: &[u8]) -> Option<Vec<u16>> {
    let mut packet = Vec::new();
    let text = String::from_utf8_lossy(bytes);
    for line in text.split(['\r', '\n']) {
        let Some((address, data)) = line.trim().strip_prefix("--").and_then(|s| s.split_once("--")) else { continue };
        let Ok(index) = usize::from_str_radix(address.trim(), 8) else { continue };
        if index != 0o31 + packet.len() {
            return None;
        }
        let (word, _) = data.trim().split_once('B')?;
        packet.push(u16::from_str_radix(word, 8).ok()?);
    }
    (packet.len() == 0o426 - 0o31 + 1 && packet.starts_with(&[0, 0o602])).then_some(packet)
}

#[cfg(test)]
mod tests;
