//! The Error Protocol (XSIS 028112, section 5): packet type 3, telling a
//! packet's sender why it was thrown away.
//!
//! Which errors are sent, and how, follows Services 11.2 Pilot
//! (ServicesPilotConfig): `RouterImpl.2` builds every error packet, and its
//! callers say which: the router's input (`RouterImpl.15`) gives
//! noSocket (2) for a packet to this host on a socket nobody listens on;
//! a Packet Exchange socket (`PacketExchangeImpl`) and an SPP listener or
//! stream (`NetworkStreamMgr.12`, `NetworkStreamImpl`) give
//! invalidPacketType (5) for a packet of another type; a listener gives
//! protocolViolation (6) for a first packet that cannot open a connection
//! (destination connection ID not 0, source ID 0, sequence number not 0,
//! or not a system packet), and the echo server (`EchoServerImpl.1`) for
//! anything but an echo request.  A packet with a bad checksum is dropped
//! without one.
//!
//! `RouterImpl.2`: no error goes back for a packet sent to a multicast or
//! broadcast host, nor for an error packet; the error is addressed to the
//! packet's source, from the error socket (3) on this host, except that
//! errors 4 to 6, which a socket's owner sends, come from the socket the
//! packet was sent to (`SocketImpl.17` swaps the addresses, a source
//! network of 0 becoming ours and a multicast host ours).  Its data: the
//! error number, a parameter (0 for these), and the offending packet from
//! its checksum word on, as long as its IDP length says, at most 542 bytes
//! (`ByteBlt` into the 576-byte packet, after the 30-byte header and the
//! two words).

use super::idp::{self, Addr, Here, Packet};

/// The Error Protocol's packet type and socket.
pub const ERROR: u8 = 3;
pub const SOCKET: u16 = 3;

/// Error numbers (XSIS 028112, 5.2; Pilot's RouterImpl.2 classifies these
/// and 1000B-1006B en route).
pub const NO_SOCKET: u16 = 2;
pub const RESOURCE_LIMITS: u16 = 3;
pub const LISTENER_REJECT: u16 = 4;
pub const INVALID_PACKET_TYPE: u16 = 5;
pub const PROTOCOL_VIOLATION: u16 = 6;
/// The numbers a router on the way sends.
pub const DESTINATION_UNREACHABLE: u16 = 0o1002;
pub const HOP_COUNT_EXCEEDED: u16 = 0o1003;

/// How much of the offending packet goes back: 576 less the error
/// packet's header and its two words.
pub const COPIED: usize = idp::MAX_PACKET - idp::HEADER - 4;

/// The error packet answering `pkt` (a whole IDP packet) with `code`, or
/// None when none goes back.
pub fn report(pkt: &[u8], here: Here, code: u16, param: u16) -> Option<Vec<u8>> {
    let p = Packet::parse(pkt)?;
    if p.dst.host[0] & 1 != 0 || p.ptype == ERROR {
        return None;
    }
    let len = usize::from(u16::from_be_bytes([pkt[2], pkt[3]])).min(pkt.len());
    let mut body = Vec::with_capacity(4 + COPIED);
    body.extend_from_slice(&code.to_be_bytes());
    body.extend_from_slice(&param.to_be_bytes());
    body.extend_from_slice(&pkt[..len.min(COPIED)]);
    let src = if (4..=6).contains(&code) {
        let net = if p.dst.net == [0; 4] { here.net } else { p.dst.net };
        Addr { net, host: here.host, socket: p.dst.socket }
    } else {
        Addr { net: here.net, host: here.host, socket: SOCKET }
    };
    let dst = Addr { net: if p.src.net == [0; 4] { here.net } else { p.src.net }, ..p.src };
    Some(idp::build(ERROR, dst, src, &body))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here() -> Here {
        Here { net: [0, 0, 0, 7], host: [2, 0, 0, 0, 0, 1] }
    }

    fn packet(ptype: u8, dst_host: [u8; 6], socket: u16, data: &[u8]) -> Vec<u8> {
        let dst = Addr { net: [0, 0, 0, 7], host: dst_host, socket };
        let src = Addr { net: [0, 0, 0, 7], host: [2, 0, 0, 0, 0, 9], socket: 0x4001 };
        idp::build(ptype, dst, src, data)
    }

    #[test]
    fn a_no_socket_error_comes_from_the_error_socket_with_the_offending_packet() {
        let pkt = packet(idp::PEX, here().host, 77, &[1, 2, 3, 4]);
        let e = report(&pkt, here(), NO_SOCKET, 0).unwrap();
        let p = Packet::parse(&e).unwrap();
        assert_eq!(p.ptype, ERROR);
        assert_eq!(p.dst, Addr { net: [0, 0, 0, 7], host: [2, 0, 0, 0, 0, 9], socket: 0x4001 });
        assert_eq!(p.src, Addr { net: [0, 0, 0, 7], host: here().host, socket: SOCKET });
        assert_eq!(&p.data[..4], &[0, 2, 0, 0]);
        assert_eq!(&p.data[4..], &pkt[..]);
    }

    #[test]
    fn errors_four_to_six_come_from_the_socket_the_packet_was_sent_to() {
        let pkt = packet(idp::PEX, here().host, 5, &[0; 12]);
        let p = Packet::parse(&report(&pkt, here(), INVALID_PACKET_TYPE, 0).unwrap()).unwrap().src;
        assert_eq!(p, Addr { net: [0, 0, 0, 7], host: here().host, socket: 5 });
    }

    #[test]
    fn no_error_answers_a_broadcast_or_an_error_packet() {
        assert!(report(&packet(idp::PEX, [0xff; 6], 77, &[]), here(), NO_SOCKET, 0).is_none());
        assert!(report(&packet(ERROR, here().host, 77, &[0, 2, 0, 0]), here(), NO_SOCKET, 0).is_none());
    }

    #[test]
    fn at_most_542_bytes_of_the_offending_packet_go_back() {
        let pkt = packet(idp::PEX, here().host, 77, &[9; 546]);
        let e = report(&pkt, here(), NO_SOCKET, 0).unwrap();
        assert_eq!(e.len(), idp::MAX_PACKET);
        assert_eq!(Packet::parse(&e).unwrap().data.len(), 4 + 542);
    }
}
