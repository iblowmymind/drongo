//! The Sequenced Packet Protocol (XSIS 028112, section 7), the listening
//! end: connections opened by workstations to a server socket, carrying
//! subsequence-typed data with end-of-message marks.
//!
//! Each packet's 12-byte header: connection control (system 80H, send
//! acknowledgement 40H, attention 20H, end of message 10H), subsequence
//! type, source and destination connection IDs, sequence number,
//! acknowledge number (the next packet expected) and allocation number
//! (the last packet that may be sent). Data packets use up sequence
//! numbers; system packets carry the next one without using it.
//!
//! Lost packets come back: the workstation's acknowledgements and probes
//! name what it has, and anything sent and not acknowledged goes again
//! when it probes or when an acknowledgement is overdue (`tick`).
//!
//! A real server's processor spaces its packets out; Drongo's does not,
//! and an 8010 or a 6085 takes several milliseconds to put one away. So
//! the packets under way are held to what the workstation has shown it
//! keeps up with (`Flight`), not to all its allocation allows at once.

use super::idp::{self, Addr, Packet};
use std::collections::VecDeque;
use std::time::Duration;

const SYSTEM: u8 = 0x80;
const SEND_ACK: u8 = 0x40;
const ATTENTION: u8 = 0x20;
const EOM: u8 = 0x10;
pub const SST_END: u8 = 254;
pub const SST_END_REPLY: u8 = 255;
const HEADER: usize = 12;
/// Data bytes in one packet: the IDP bound less both headers.
pub const MAX_DATA: usize = idp::MAX_PACKET - idp::HEADER - HEADER;
/// Packets the workstation may send beyond the next one expected.
const WINDOW: u16 = 7;
/// How long an acknowledgement may take before packets go again: at
/// first, and the bounds of what is learnt (Pilot NetworkStreamImpl,
/// `rexmtrDefaults`).
const RESEND: Duration = Duration::from_millis(500);
const RESEND_FLOOR: Duration = Duration::from_millis(200);
const RESEND_CEILING: Duration = Duration::from_secs(24);
const IDLE: Duration = Duration::from_secs(300);
/// The most packets kept for a connection before it is given up: room
/// for the largest bulk transfer and its answer.
const MAX_QUEUE: usize = super::courier::MAX_BULK / MAX_DATA + 64;
/// The client is asked for data it has unasked (a file being sent, a
/// stream's output) only while fewer packets than this wait to go, so a
/// file of any size goes as fast as the other end takes it.
const POLL_ROOM: usize = 128;

/// Data for the other end: a subsequence type, bytes, end of message,
/// and whether it is an attention (out-of-band) packet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Out {
    pub sst: u8,
    pub data: Vec<u8>,
    pub eom: bool,
    pub attention: bool,
}

/// What uses a connection: given each packet's data in order, it answers
/// with data to send.
pub trait Client {
    fn data(&mut self, sst: u8, data: &[u8], eom: bool) -> Vec<Out>;
    /// An attention packet (its one byte of data): by default nothing.
    fn attention(&mut self, _byte: u8) -> Vec<Out> {
        Vec::new()
    }
    /// Data the client has for the other end unasked (a terminal
    /// stream's output), looked for on each tick.
    fn poll(&mut self) -> Vec<Out> {
        Vec::new()
    }
    /// How long the other end may say nothing before the connection is
    /// given up.
    fn idle_limit(&self) -> Duration {
        IDLE
    }
}

/// A packet of ours, sent or waiting for the workstation's allocation.
struct Pending {
    seq: u16,
    cc: u8,
    sst: u8,
    data: Vec<u8>,
    sent: bool,
}

/// How many packets may be under way at once. It starts small and grows
/// as they are acknowledged; when some are lost it drops and stays under
/// what lost them for the rest of the connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Flight {
    now: usize,
    most: usize,
}

impl Flight {
    const START: Flight = Flight { now: 2, most: usize::MAX };

    /// `n` packets were acknowledged of a full flight.
    fn grow(&mut self, n: usize) {
        self.now = self.now.saturating_add(n).min(self.most);
    }

    /// Of `sent` packets some were lost.
    fn lost(&mut self, sent: usize) {
        self.most = (sent * 2 / 3).max(1);
        self.now = self.most;
    }
}

/// How far the connection has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Open,
    /// The workstation asked to close and was answered: waiting for its
    /// end reply.
    Closing,
    Closed,
}

/// What a connection has seen, for the server log when it ends: a
/// transfer that stalls or breaks shows here as packets out of order or
/// resent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Data packets taken in order.
    pub taken: u64,
    /// Data packets ahead of one not yet come, dropped.
    pub ahead: u64,
    /// Data packets that came again.
    pub duplicates: u64,
    /// Our packets sent again.
    pub resent: u64,
}

pub struct Connection<C: Client> {
    local: Addr,
    pub remote: Addr,
    mine: u16,
    pub theirs: u16,
    /// The next sequence number expected from the workstation.
    next_in: u16,
    /// Our next sequence number.
    next_out: u16,
    /// The workstation's last acknowledge and allocation numbers.
    acked: u16,
    alloc: u16,
    queue: VecDeque<Pending>,
    state: State,
    /// The workstation has used our connection ID.
    established: bool,
    last_heard: Duration,
    last_sent: Duration,
    flight: Flight,
    /// How long an acknowledgement may take, learnt from those that came.
    resend: Duration,
    /// Times the packets under way have gone.
    tries: u32,
    opened: Duration,
    pub counts: Counts,
    pub client: C,
}

/// Sequence numbers wrap: a is before b.
fn before(a: u16, b: u16) -> bool {
    (b.wrapping_sub(a) as i16) > 0
}

impl<C: Client> Connection<C> {
    /// A connection opened by `first`, the workstation's first packet to
    /// our socket; `mine` is our connection ID.
    pub fn open(first: &Packet, here: idp::Here, mine: u16, client: C, now: Duration) -> Option<Connection<C>> {
        let h = first.data.get(..HEADER)?;
        let theirs = u16::from_be_bytes([h[2], h[3]]);
        let local = Addr {
            net: if first.dst.net == [0; 4] { here.net } else { first.dst.net },
            host: here.host,
            socket: first.dst.socket,
        };
        let remote = Addr {
            net: if first.src.net == [0; 4] { here.net } else { first.src.net },
            ..first.src
        };
        Some(Connection {
            local,
            remote,
            mine,
            theirs,
            next_in: 0,
            next_out: 0,
            acked: 0,
            alloc: 0,
            queue: VecDeque::new(),
            state: State::Open,
            established: false,
            last_heard: now,
            last_sent: now,
            flight: Flight::START,
            resend: RESEND,
            tries: 0,
            opened: now,
            counts: Counts::default(),
            client,
        })
    }

    /// Whether the workstation has used our connection ID, which it does
    /// from then on.
    pub fn established(&self) -> bool {
        self.established
    }

    /// Our connection ID.
    pub fn mine(&self) -> u16 {
        self.mine
    }

    pub fn closed(&self) -> bool {
        self.state == State::Closed
    }

    /// The connection has been quiet too long.
    pub fn idle(&self, now: Duration) -> bool {
        now.saturating_sub(self.last_heard) > self.client.idle_limit()
    }

    /// How the connection went, for the server log: how long it was
    /// open and its counts.
    pub fn summary(&self, now: Duration) -> String {
        let c = self.counts;
        format!(
            "{} s, {} packets taken, {} ahead of a lost one, {} again, {} of ours resent",
            now.saturating_sub(self.opened).as_secs(),
            c.taken,
            c.ahead,
            c.duplicates,
            c.resent
        )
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

    fn queue(&mut self, out: Vec<Out>) {
        for o in out {
            let chunks: Vec<&[u8]> = if o.data.is_empty() { vec![&[]] } else { o.data.chunks(MAX_DATA).collect() };
            let last = chunks.len() - 1;
            for (k, chunk) in chunks.into_iter().enumerate() {
                let cc = if o.eom && k == last { EOM } else { 0 } | if o.attention { ATTENTION } else { 0 };
                self.queue.push_back(Pending { seq: self.next_out, cc, sst: o.sst, data: chunk.to_vec(), sent: false });
                self.next_out = self.next_out.wrapping_add(1);
            }
        }
        if self.queue.len() > MAX_QUEUE {
            self.state = State::Closed;
        }
    }

    /// Take what the client has for the other end unasked, while there is
    /// room for it.
    fn refill(&mut self) {
        while self.state == State::Open && self.queue.len() < POLL_ROOM {
            let out = self.client.poll();
            if out.is_empty() {
                break;
            }
            self.queue(out);
        }
    }

    /// Packets sent and not acknowledged.
    fn under_way(&self) -> usize {
        self.queue.iter().take_while(|p| p.sent).count()
    }

    /// Forget what the workstation acknowledged, and learn from it how
    /// many packets it keeps up with and how soon it answers.
    fn acknowledged(&mut self, now: Duration) {
        let under_way = self.under_way();
        while self.queue.front().is_some_and(|p| before(p.seq, self.acked)) {
            self.queue.pop_front();
        }
        let n = under_way - self.under_way();
        if n == 0 {
            return;
        }
        if under_way >= self.flight.now {
            self.flight.grow(n);
        }
        if self.tries == 1 {
            // Pilot's: one and a half times what it took, weighed one to
            // three against what was learnt before.
            let took = now.saturating_sub(self.last_sent) * 3 / 2;
            self.resend = ((self.resend * 3 + took) / 4).clamp(RESEND_FLOOR, RESEND_CEILING);
        }
        self.tries = u32::from(self.under_way() > 0);
    }

    /// Send what the allocation and the flight allow; with `again`, what
    /// was sent and not acknowledged too. The last packet asks for an
    /// acknowledgement.
    fn transmit(&mut self, again: bool, now: Duration) -> Vec<Vec<u8>> {
        if again {
            self.flight.lost(self.under_way());
        }
        let limit = self.alloc;
        // In sequence order: only the head up to the allocation may go.
        let go: Vec<usize> = (0..self.queue.len().min(self.flight.now))
            .take_while(|&i| !before(limit, self.queue[i].seq))
            .filter(|&i| again || !self.queue[i].sent)
            .collect();
        let n = go.len();
        let mut pkts = Vec::with_capacity(n);
        for (k, i) in go.into_iter().enumerate() {
            let p = &self.queue[i];
            if p.sent {
                self.counts.resent += 1;
            }
            let cc = p.cc | if k + 1 == n { SEND_ACK } else { 0 };
            pkts.push(self.packet(cc, p.sst, p.seq, &p.data));
            self.queue[i].sent = true;
        }
        if n > 0 {
            self.last_sent = now;
            self.tries = if again { self.tries.saturating_add(1) } else { 1 };
        }
        pkts
    }

    /// A packet from the workstation; the packets to send back.
    pub fn receive(&mut self, pkt: &Packet, now: Duration) -> Vec<Vec<u8>> {
        let Some(h) = pkt.data.get(..HEADER) else { return Vec::new() };
        let rd = |i: usize| u16::from_be_bytes([h[i], h[i + 1]]);
        let (cc, sst, dst_id, seq, ack, alloc) = (h[0], h[1], rd(4), rd(6), rd(8), rd(10));
        if dst_id != self.mine && dst_id != 0 {
            return Vec::new();
        }
        self.last_heard = now;
        self.established |= dst_id == self.mine;
        if !before(ack, self.acked) {
            self.acked = ack;
            self.alloc = alloc;
        }
        self.acknowledged(now);
        let send_ack = cc & SEND_ACK != 0;
        let mut need_ack = send_ack || dst_id == 0;
        let mut again = false;
        if cc & SYSTEM != 0 {
            // A probe: anything it does not acknowledge was lost.
            again = send_ack && self.queue.front().is_some_and(|p| p.sent);
        } else if seq == self.next_in {
            self.next_in = self.next_in.wrapping_add(1);
            self.counts.taken += 1;
            need_ack = true;
            let data = &pkt.data[HEADER..];
            match sst {
                SST_END => {
                    self.queue(vec![Out { sst: SST_END_REPLY, data: Vec::new(), eom: false, attention: false }]);
                    self.state = State::Closing;
                }
                SST_END_REPLY => self.state = State::Closed,
                _ if cc & ATTENTION != 0 => {
                    let out = self.client.attention(data.first().copied().unwrap_or(0));
                    self.queue(out);
                }
                _ => {
                    let out = self.client.data(sst, data, cc & EOM != 0);
                    self.queue(out);
                }
            }
        } else {
            // A duplicate, or one ahead of a lost packet: say what we have.
            if before(seq, self.next_in) {
                self.counts.duplicates += 1;
            } else {
                self.counts.ahead += 1;
            }
            need_ack = true;
        }
        // Acknowledgements make room: fill it before sending.
        self.refill();
        let mut pkts = self.transmit(again, now);
        if pkts.is_empty() && need_ack && self.state != State::Closed {
            pkts.push(self.packet(SYSTEM, 0, self.next_out, &[]));
        }
        pkts
    }

    /// Send what the client has for the other end, and resend what has
    /// gone unacknowledged too long, less often each time.
    pub fn tick(&mut self, now: Duration) -> Vec<Vec<u8>> {
        self.refill();
        if self.queue.front().is_some_and(|p| p.sent) && now.saturating_sub(self.last_sent) >= (self.resend * self.tries.max(1)).min(RESEND_CEILING) {
            return self.transmit(true, now);
        }
        self.transmit(false, now)
    }
}

/// The connection IDs a packet carries: source (the workstation's) and
/// destination.
pub fn ids(pkt: &Packet) -> Option<(u16, u16)> {
    let h = pkt.data.get(..HEADER)?;
    Some((u16::from_be_bytes([h[2], h[3]]), u16::from_be_bytes([h[4], h[5]])))
}

/// Whether a packet opens a connection: it is the first, and carries a
/// connection ID of its own and none of ours. Services 11.2 Pilot's listener
/// (`NetworkStreamMgr.12`) also wants a system packet; here data may open too.
pub fn opens(pkt: &Packet) -> bool {
    ids(pkt).is_some_and(|(theirs, ours)| theirs != 0 && ours == 0) && pkt.data.get(6..8) == Some(&[0, 0])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::SERVER_MAC;

    pub(crate) fn ws() -> Addr {
        Addr { net: [0, 0, 0, 1], host: [2, 0, 0, 0, 0, 9], socket: 0x8001 }
    }

    /// A workstation packet to the server's socket 5.
    pub(crate) fn from_ws(cc: u8, sst: u8, ids: (u16, u16), seq: u16, ack: u16, alloc: u16, data: &[u8]) -> Vec<u8> {
        let mut body = vec![cc, sst];
        for w in [ids.0, ids.1, seq, ack, alloc] {
            body.extend_from_slice(&w.to_be_bytes());
        }
        body.extend_from_slice(data);
        idp::build(idp::SPP, Addr { net: [0, 0, 0, 1], host: SERVER_MAC, socket: 5 }, ws(), &body)
    }

    pub(crate) fn header(pkt: &[u8]) -> (u8, u8, u16, u16, u16, u16, Vec<u8>) {
        let p = Packet::parse(pkt).unwrap();
        let rd = |i: usize| u16::from_be_bytes([p.data[i], p.data[i + 1]]);
        (p.data[0], p.data[1], rd(4), rd(6), rd(8), rd(10), p.data[HEADER..].to_vec())
    }

    /// The workstation's end of a connection: it takes what comes in
    /// order and acknowledges it.
    pub(crate) struct Workstation {
        ids: (u16, u16),
        seq: u16,
        taken: u16,
        alloc: u16,
    }

    impl Workstation {
        pub(crate) fn new(ids: (u16, u16), alloc: u16) -> Workstation {
            Workstation { ids, seq: 0, taken: 0, alloc }
        }

        /// Send a packet: the (connection control, datastream type, data)
        /// of all that comes back.
        pub(crate) fn send<C: Client>(&mut self, c: &mut Connection<C>, now: Duration, cc: u8, sst: u8, data: &[u8]) -> Vec<(u8, u8, Vec<u8>)> {
            let p = from_ws(cc, sst, self.ids, self.seq, self.taken, self.taken + self.alloc, data);
            self.seq += 1;
            let out = c.receive(&Packet::parse(&p).unwrap(), now);
            self.take(c, now, out)
        }

        /// Take packets, and those their acknowledgement brings.
        pub(crate) fn take<C: Client>(&mut self, c: &mut Connection<C>, now: Duration, mut out: Vec<Vec<u8>>) -> Vec<(u8, u8, Vec<u8>)> {
            let mut got = Vec::new();
            loop {
                let before = self.taken;
                for p in &out {
                    let (cc, sst, _, seq, _, _, data) = header(p);
                    if cc & SYSTEM == 0 && seq == self.taken {
                        self.taken += 1;
                        got.push((cc, sst, data));
                    }
                }
                if self.taken == before {
                    return got;
                }
                let ack = from_ws(SYSTEM, 0, self.ids, self.seq, self.taken, self.taken + self.alloc, &[]);
                out = c.receive(&Packet::parse(&ack).unwrap(), now);
            }
        }
    }

    struct Upper;
    impl Client for Upper {
        fn data(&mut self, sst: u8, data: &[u8], eom: bool) -> Vec<Out> {
            vec![Out { sst, data: data.to_ascii_uppercase(), eom, attention: false }]
        }
    }

    #[test]
    fn data_is_answered_acknowledged_and_resent_until_acknowledged() {
        let now = Duration::ZERO;
        let first = from_ws(0, 0, (0x1234, 0), 0, 0, 3, b"hi");
        let here = idp::Here { net: [0, 0, 0, 1], host: SERVER_MAC };
        let mut c = Connection::open(&Packet::parse(&first).unwrap(), here, 0x55, Upper, now).unwrap();
        let out = c.receive(&Packet::parse(&first).unwrap(), now);
        assert_eq!(out.len(), 1);
        let (cc, sst, theirs, seq, ack, _, data) = header(&out[0]);
        assert_eq!((cc & !SEND_ACK, sst, theirs, seq, ack, data), (0, 0, 0x1234, 0, 1, b"HI".to_vec()));
        // Not acknowledged: sent again when that is overdue, not before.
        assert!(c.tick(Duration::from_millis(400)).is_empty());
        assert_eq!(c.tick(RESEND).len(), 1);
        // Acknowledged by the next packet: nothing more to resend.
        let next = from_ws(EOM, 0, (0x1234, 0x55), 1, 1, 3, b"yo");
        let out = c.receive(&Packet::parse(&next).unwrap(), RESEND);
        let (cc, _, _, seq, ack, _, data) = header(&out[0]);
        assert_eq!((cc & EOM, seq, ack, data), (EOM, 1, 2, b"YO".to_vec()));
        let probe = from_ws(SYSTEM | SEND_ACK, 0, (0x1234, 0x55), 2, 2, 3, &[]);
        let out = c.receive(&Packet::parse(&probe).unwrap(), RESEND);
        let (cc, _, _, seq, ack, _, _) = header(&out[0]);
        assert_eq!((cc, seq, ack), (SYSTEM, 2, 2), "a probe with everything acknowledged gets a system packet");
    }

    /// Pre-Dec 1985 Pilot (including 8037 NSInstaller) opens SPP with a SYSTEM
    /// packet (cc = 0x80), dst_id = 0, and SEND_ACK clear.  It must receive an
    /// immediate SYSTEM reply carrying our connection ID, with local/remote net
    /// filled in if the client sent net 0.
    #[test]
    fn system_establish_without_send_ack_replies_and_fills_net() {
        let now = Duration::ZERO;
        let here = idp::Here { net: [0, 0, 0, 7], host: SERVER_MAC };
        let mut body = vec![SYSTEM, 0];
        for w in [0x1234u16, 0, 0, 0, 0] {
            body.extend_from_slice(&w.to_be_bytes());
        }
        let first = idp::build(
            idp::SPP,
            Addr { net: [0; 4], host: SERVER_MAC, socket: 5 },
            Addr { net: [0; 4], host: [2, 0, 0, 0, 0, 9], socket: 10069 },
            &body,
        );
        let pkt = Packet::parse(&first).unwrap();
        let mut c = Connection::open(&pkt, here, 0x55, Upper, now).unwrap();
        let out = c.receive(&pkt, now);
        assert_eq!(out.len(), 1, "must acknowledge SYSTEM establish even without SEND_ACK");
        let reply = Packet::parse(&out[0]).unwrap();
        assert_eq!(reply.src.net, here.net, "zero dst.net filled with here.net");
        assert_eq!(reply.dst.net, here.net, "zero src.net filled with here.net");
        let rd = |i: usize| u16::from_be_bytes([reply.data[i], reply.data[i + 1]]);
        assert_eq!(reply.data[0], SYSTEM);
        assert_eq!((rd(2), rd(4), rd(6), rd(8), rd(10)), (0x55, 0x1234, 0, 0, WINDOW));
    }

    /// A client with more to send than the other end takes (a file sent
    /// as bulk data) is asked for it only as the queue empties: waiting
    /// packets stay few however long the other end is slow, and each
    /// acknowledgement brings more at once.
    #[test]
    fn data_sent_unasked_is_taken_only_as_the_queue_has_room() {
        struct Endless;
        impl Client for Endless {
            fn data(&mut self, _: u8, _: &[u8], _: bool) -> Vec<Out> {
                Vec::new()
            }
            fn poll(&mut self) -> Vec<Out> {
                vec![Out { sst: 1, data: vec![0; 10 * MAX_DATA], eom: false, attention: false }]
            }
        }
        let first = from_ws(0, 0, (7, 0), 0, 0, 0, &[]);
        let here = idp::Here { net: [0, 0, 0, 1], host: SERVER_MAC };
        let mut c = Connection::open(&Packet::parse(&first).unwrap(), here, 9, Endless, Duration::ZERO).unwrap();
        for k in 0..2000 {
            c.tick(Duration::from_millis(k));
        }
        assert!(c.queue.len() < POLL_ROOM + 10, "{} packets waiting", c.queue.len());
        assert!(!c.closed());
        // Everything acknowledged: the acknowledgement itself brings more.
        let ack = from_ws(SYSTEM, 0, (7, 9), 0, c.next_out, 200, &[]);
        let out = c.receive(&Packet::parse(&ack).unwrap(), Duration::from_secs(3));
        assert!(!out.is_empty() && c.queue.len() >= POLL_ROOM, "{} sent, {} waiting", out.len(), c.queue.len());
    }

    #[test]
    fn the_allocation_holds_back_data_and_a_close_is_answered() {
        let now = Duration::ZERO;
        let first = from_ws(0, 0, (7, 0), 0, 0, 0, &[b'a'; 1200]);
        let here = idp::Here { net: [0, 0, 0, 1], host: SERVER_MAC };
        let mut c = Connection::open(&Packet::parse(&first).unwrap(), here, 9, Upper, now).unwrap();
        // Allocation 0: one packet (sequence 0) may go; the rest wait.
        let out = c.receive(&Packet::parse(&first).unwrap(), now);
        assert_eq!(out.len(), 1);
        assert_eq!(header(&out[0]).6.len(), MAX_DATA);
        let more = from_ws(SYSTEM, 0, (7, 9), 1, 1, 2, &[]);
        assert_eq!(c.receive(&Packet::parse(&more).unwrap(), now).len(), 2);
        let end = from_ws(0, SST_END, (7, 9), 1, 3, 4, &[]);
        let out = c.receive(&Packet::parse(&end).unwrap(), now);
        assert_eq!(header(&out[0]).1, SST_END_REPLY);
        let reply = from_ws(0, SST_END_REPLY, (7, 9), 2, 4, 5, &[]);
        c.receive(&Packet::parse(&reply).unwrap(), now);
        assert!(c.closed());
    }

    /// Star OS 5.2 fetching its desktop: its 8010 keeps two packets that
    /// come together and loses the third, and says nothing until asked.
    /// Sent all its allocation allowed, every third packet took a second.
    #[test]
    fn a_workstation_that_loses_packets_sent_together_is_sent_no_more_than_it_keeps() {
        struct File;
        impl Client for File {
            fn data(&mut self, sst: u8, _: &[u8], _: bool) -> Vec<Out> {
                vec![Out { sst, data: vec![0; 60 * MAX_DATA], eom: true, attention: false }]
            }
        }
        let here = idp::Here { net: [0, 0, 0, 1], host: SERVER_MAC };
        let first = from_ws(EOM, 0, (7, 0), 0, 0, 8, b"send it");
        let first = Packet::parse(&first).unwrap();
        let mut now = Duration::ZERO;
        let mut c = Connection::open(&first, here, 9, File, now).unwrap();
        let mut out = c.receive(&first, now);
        let mut next = 0;
        while next < 60 {
            let mut asked = false;
            for p in out.iter().take(2) {
                let (cc, _, _, seq, ..) = header(p);
                next += u16::from(seq == next);
                asked |= cc & SEND_ACK != 0;
            }
            now += Duration::from_millis(10);
            assert!(now < Duration::from_secs(2), "{next} packets of 60 in {now:?}, {} resent", c.counts.resent);
            out = if asked { c.receive(&Packet::parse(&from_ws(SYSTEM, 0, (7, 9), 1, next, next + 8, &[])).unwrap(), now) } else { c.tick(now) };
        }
        assert!(c.counts.resent <= 4, "{} resent", c.counts.resent);
    }
}
