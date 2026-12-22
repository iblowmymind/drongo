//! What one end of an SPP connection has for the other, sent and resent as
//! Pilot does it (NetworkStreamImpl.mesa, 1987, which GlobalView, ViewPoint
//! and Services 11.2 share): both ends Drongo plays use it, the server's
//! ([`super::spp`]) and the client's ([`super::client`]).
//!
//! * **At most five packets go unacknowledged** (`xmtr.maxAlloc`, 4 beyond
//!   the one the other end waits for), however many it allows. Interlisp-D
//!   Medley on the 6085 allows six and has five receive buffers.
//! * An acknowledgement is asked for with the packet in the middle of those
//!   five and with the last one that may go (`AssignSeqAndAssertSend`), and
//!   here also with the last there is, so that a lost one shows at once.
//! * **Only the oldest packet goes again**, asking for an acknowledgement
//!   (`Retransmitter`), when it has waited [`RESEND`] or the other end
//!   probes. The answer names the next one missing, which has waited as
//!   long and follows at once. Sending all of them again would run the
//!   other end out of the same buffers a second time.

use super::spp::{before, ATTENTION, EOM, MAX_DATA, SEND_ACK};
use std::collections::VecDeque;
use std::time::Duration;

/// Packets sent beyond the oldest unacknowledged (`SppOps.sppWindowSize`).
const AHEAD: u16 = 4;
/// How long a packet waits for its acknowledgement (`initialLocal`).
pub const RESEND: Duration = Duration::from_millis(500);

/// A packet's contents: everything but the connection's own numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub seq: u16,
    pub cc: u8,
    pub sst: u8,
    pub data: Vec<u8>,
}

struct Pending {
    piece: Piece,
    /// When it last went; `None` until the other end's allocation lets it.
    sent: Option<Duration>,
}

/// Why packets are looked for: whether the other end asked what there is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Turn,
    /// The other end's probe: what it does not acknowledge was lost.
    Probed,
}

/// Packets sent and not acknowledged, then those waiting to go, in sequence.
#[derive(Default)]
pub struct Outgoing {
    queue: VecDeque<Pending>,
    /// Our next sequence number.
    next: u16,
    /// The other end's last acknowledge and allocation numbers.
    acked: u16,
    alloc: u16,
    /// How many packets went again.
    pub resent: u64,
}

impl Outgoing {
    /// The sequence number of the next packet queued, which system packets
    /// carry without using it.
    pub fn next(&self) -> u16 {
        self.next
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Whether something sent has not been acknowledged.
    pub fn in_flight(&self) -> bool {
        self.queue.front().is_some_and(|p| p.sent.is_some())
    }

    /// Queue data as packets, an end of message on the last.
    pub fn push(&mut self, sst: u8, data: &[u8], eom: bool, attention: bool) {
        let chunks: Vec<&[u8]> = if data.is_empty() { vec![&[]] } else { data.chunks(MAX_DATA).collect() };
        let last = chunks.len() - 1;
        for (k, chunk) in chunks.into_iter().enumerate() {
            let cc = if eom && k == last { EOM } else { 0 } | if attention { ATTENTION } else { 0 };
            self.queue.push_back(Pending { piece: Piece { seq: self.next, cc, sst, data: chunk.to_vec() }, sent: None });
            self.next = self.next.wrapping_add(1);
        }
    }

    /// The acknowledge and allocation numbers of a packet from the other end;
    /// an old packet's say nothing.
    pub fn heard(&mut self, ack: u16, alloc: u16) {
        if before(ack, self.acked) {
            return;
        }
        self.acked = ack;
        self.alloc = alloc;
        while self.queue.front().is_some_and(|p| before(p.piece.seq, ack)) {
            self.queue.pop_front();
        }
    }

    /// The packets to send now.
    pub fn take(&mut self, why: Why, now: Duration) -> Vec<Piece> {
        let mut go = Vec::new();
        if let Some(oldest) = self.queue.front_mut() {
            if oldest.sent.is_some_and(|at| why == Why::Probed || now.saturating_sub(at) >= RESEND) {
                oldest.sent = Some(now);
                self.resent += 1;
                go.push(Piece { cc: oldest.piece.cc | SEND_ACK, ..oldest.piece.clone() });
            }
        }
        let most = self.acked.wrapping_add(AHEAD);
        let last = if before(self.alloc, most) { self.alloc } else { most };
        let middle = self.acked.wrapping_add(AHEAD / 2);
        let end = self.next.wrapping_sub(1);
        for p in self.queue.iter_mut().take_while(|p| !before(last, p.piece.seq)).filter(|p| p.sent.is_none()) {
            p.sent = Some(now);
            let seq = p.piece.seq;
            let ask = if seq == middle || seq == last || seq == end { SEND_ACK } else { 0 };
            go.push(Piece { cc: p.piece.cc | ask, ..p.piece.clone() });
        }
        go
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seqs(pieces: &[Piece]) -> Vec<(u16, bool)> {
        pieces.iter().map(|p| (p.seq, p.cc & SEND_ACK != 0)).collect()
    }

    fn ten_packets(alloc: u16) -> Outgoing {
        let mut o = Outgoing::default();
        o.heard(0, alloc);
        o.push(1, &[0; 10 * MAX_DATA], true, false);
        o
    }

    #[test]
    fn five_packets_go_at_most_and_the_middle_and_last_ask_for_an_answer() {
        let mut o = ten_packets(7);
        let first = o.take(Why::Turn, Duration::ZERO);
        assert_eq!(seqs(&first), [(0, false), (1, false), (2, true), (3, false), (4, true)]);
        o.heard(3, 10);
        assert_eq!(seqs(&o.take(Why::Turn, Duration::ZERO)), [(5, true), (6, false), (7, true)]);
        // A smaller allocation counts as it is.
        let mut o = ten_packets(1);
        assert_eq!(seqs(&o.take(Why::Turn, Duration::ZERO)), [(0, false), (1, true)]);
    }

    #[test]
    fn a_lost_packet_goes_again_alone_and_the_answer_brings_the_next() {
        let mut o = ten_packets(20);
        o.take(Why::Turn, Duration::ZERO);
        assert!(o.take(Why::Turn, RESEND - Duration::from_millis(1)).is_empty());
        assert_eq!(seqs(&o.take(Why::Turn, RESEND)), [(0, true)]);
        // Packet 3 was lost too: it has waited as long, and goes with what
        // the acknowledgement makes room for.
        o.heard(3, 20);
        assert_eq!(seqs(&o.take(Why::Turn, RESEND)), [(3, true), (5, true), (6, false), (7, true)]);
        assert_eq!(o.resent, 2);
        // A probe need not wait.
        assert_eq!(seqs(&o.take(Why::Probed, RESEND)), [(3, true)]);
    }

    #[test]
    fn an_old_packets_numbers_change_nothing() {
        let mut o = ten_packets(20);
        o.take(Why::Turn, Duration::ZERO);
        o.heard(4, 20);
        o.heard(2, 2);
        assert_eq!((o.len(), o.acked, o.alloc), (6, 4, 20));
    }
}
