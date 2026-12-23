//! Internet Datagram Protocol packets (XSIS 028112, section 3): the 30-byte
//! header every XNS packet here is built from and parsed with.

use super::super::{xns_checksum, SERVER_MAC};

/// This server's place on the internet: its network and processor
/// numbers (the profile's Network Number and Processor Number).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Here {
    pub net: [u8; 4],
    pub host: [u8; 6],
}

impl Default for Here {
    fn default() -> Here {
        Here { net: [0, 0, 0, 1], host: SERVER_MAC }
    }
}

/// The processor number a server's printer answers at besides the
/// server's own.  A Printing call names no printer (a Xerox print server
/// had one), so each needs an address: the server's, locally
/// administered, with the printer's number in the manufacturer's part.
pub fn printer_host(server: [u8; 6], number: u16) -> [u8; 6] {
    let [high, low] = number.to_be_bytes();
    let [a, b, c, x, y, z] = server;
    [a ^ LOCALLY_ADMINISTERED, b ^ high, c ^ low, x, y, z]
}

/// Whether `host` is the server's processor number or one of its
/// printers'.
pub fn is_servers(server: [u8; 6], host: [u8; 6]) -> bool {
    host == server || (host[0] ^ server[0] == LOCALLY_ADMINISTERED && host[3..] == server[3..])
}

/// The bit of an Ethernet address's first byte that says no manufacturer
/// gave it.
const LOCALLY_ADMINISTERED: u8 = 2;

pub const HEADER: usize = 30;
/// Packet types (XSIS 028112 3.2).
pub const ROUTING: u8 = 1;
pub const ERROR: u8 = 3;
pub const PEX: u8 = 4;
pub const SPP: u8 = 5;
/// The Error Protocol's number for a packet to a socket nobody has
/// (XSIS 028112, section 6).
pub const NO_SOCKET: u16 = 2;
/// The IDP bound on a whole packet, header included.
pub const MAX_PACKET: usize = 576;

/// A network address: network, host and socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Addr {
    pub net: [u8; 4],
    pub host: [u8; 6],
    pub socket: u16,
}

impl Addr {
    /// The address as Courier marshals it (NetworkAddress: two words of
    /// network, three of host, one of socket).
    pub fn bytes(&self) -> [u8; 12] {
        let mut b = [0u8; 12];
        b[..4].copy_from_slice(&self.net);
        b[4..10].copy_from_slice(&self.host);
        b[10..].copy_from_slice(&self.socket.to_be_bytes());
        b
    }

    pub(super) fn read(b: &[u8]) -> Addr {
        Addr { net: [b[0], b[1], b[2], b[3]], host: [b[4], b[5], b[6], b[7], b[8], b[9]], socket: u16::from_be_bytes([b[10], b[11]]) }
    }
}

/// A received packet: its type, addresses and data (bounded by the length
/// the header states and the bytes that arrived).
#[derive(Clone, Debug)]
pub struct Packet<'a> {
    /// Routers crossed: the transport control's low four bits.
    pub hops: u8,
    pub ptype: u8,
    pub dst: Addr,
    pub src: Addr,
    pub data: &'a [u8],
}

impl<'a> Packet<'a> {
    /// Parse an IDP packet (the Ethernet frame's body); None if it is
    /// shorter than its header.
    pub fn parse(idp: &'a [u8]) -> Option<Packet<'a>> {
        if idp.len() < HEADER {
            return None;
        }
        let len = usize::from(u16::from_be_bytes([idp[2], idp[3]])).clamp(HEADER, idp.len());
        Some(Packet { hops: idp[4] & 0x0f, ptype: idp[5], dst: Addr::read(&idp[6..18]), src: Addr::read(&idp[18..30]), data: &idp[HEADER..len] })
    }
}

/// A checksummed IDP packet. It is whole words on the wire: after an odd
/// number of bytes comes a filler, in the checksum but not in the length
/// (XSIS 028112, "Length"). An 8010 drops a frame of odd length.
pub fn build(ptype: u8, dst: Addr, src: Addr, body: &[u8]) -> Vec<u8> {
    let mut pkt = vec![0u8; HEADER];
    pkt[2..4].copy_from_slice(&((HEADER + body.len()) as u16).to_be_bytes());
    pkt[5] = ptype;
    pkt[6..18].copy_from_slice(&dst.bytes());
    pkt[18..30].copy_from_slice(&src.bytes());
    pkt.extend_from_slice(body);
    pkt.resize(pkt.len().next_multiple_of(2), 0);
    let cs = xns_checksum(&pkt[2..]);
    pkt[0..2].copy_from_slice(&cs.to_be_bytes());
    pkt
}

/// A packet in answer to `req`: to its source, from this server on the
/// network and socket the request went to; with `fill_net`, a request to
/// network 0 ("this one") is answered from ours.
pub fn reply(req: &Packet, here: Here, ptype: u8, fill_net: bool, body: &[u8]) -> Vec<u8> {
    let net = if fill_net && req.dst.net == [0; 4] { here.net } else { req.dst.net };
    let src = Addr { net, host: here.host, socket: req.dst.socket };
    build(ptype, req.src, src, body)
}

/// An Error packet's error number, and the start of the packet it is about.
pub fn error<'a>(p: &Packet<'a>) -> Option<(u16, Packet<'a>)> {
    let number = u16::from_be_bytes([*p.data.first()?, *p.data.get(1)?]);
    Some((number, Packet::parse(p.data.get(4..)?)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Star OS 5.2 drops a frame of an odd length, as "Show " (5 bytes)
    /// from the Executive to its TTY window would be (61 bytes).
    #[test]
    fn a_packet_of_an_odd_length_goes_out_with_a_filler_byte() {
        let at = Addr { net: [0, 0, 0, 1], host: [0, 0, 0xaa, 0, 0x52, 1], socket: 5 };
        let pkt = build(SPP, at, at, b"0123456789abShow ");
        assert_eq!(pkt.len(), 48);
        assert_eq!(pkt[2..4], [0, 47], "the filler is not in the length");
        assert_eq!(Packet::parse(&pkt).unwrap().data, b"0123456789abShow ");
        assert!(crate::xns_checksum_ok(&pkt));
    }

    #[test]
    fn a_built_packet_parses_back_with_a_valid_checksum() {
        let a = Addr { net: [0, 0, 0, 1], host: [1, 2, 3, 4, 5, 6], socket: 5 };
        let b = Addr { net: [0, 0, 0, 1], host: SERVER_MAC, socket: 20 };
        let pkt = build(PEX, a, b, &[9, 8, 7]);
        assert_eq!(xns_checksum(&pkt[2..]), u16::from_be_bytes([pkt[0], pkt[1]]));
        let p = Packet::parse(&pkt).unwrap();
        assert_eq!((p.ptype, p.dst, p.src, p.data), (PEX, a, b, &[9u8, 8, 7][..]));
        let r = reply(&p, Here::default(), PEX, false, &[1]);
        let r = Packet::parse(&r).unwrap();
        assert_eq!((r.dst, r.src.socket), (b, 5));
    }
}
