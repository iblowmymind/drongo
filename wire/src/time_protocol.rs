//! The XNS Time Protocol, versions 1 and 2: a workstation asks for the
//! time as it starts, and many wait until a server has told it.

use crate::idp::{self, Here, Packet, PEX};
use crate::time::Zone;

pub const OLD_PEX: u8 = 0o173;
pub const SOCKET: u16 = 8;
pub const PEX_CLIENT_TIME: u16 = 1;
/// What a Time Protocol version 2 packet asks: a workstation the time, or
/// another time server the time to set its clock by.
pub const TIME_REQUEST: u16 = 1;
pub const INTERNAL_TIME_REQUEST: u16 = 11;
/// How far the clock given may be off, in milliseconds.
pub const TIME_TOLERANCE: u16 = 10;
/// Time servers follow the clock with the highest version: 0 is one nobody
/// has set, and each setting by hand counts one up.
pub const CLOCK_VERSION: u16 = 1;
/// 1968-01-01 in seconds since 1901: a time server's clock before this is not valid.
pub const WEDGED_BEFORE: u32 = 0x7e05_9280;

/// The answer to `idp`, if it is a request for the time, from a server at
/// `here` whose clock shows `t` in Xerox time.
pub fn answer(idp: &[u8], here: Here, t: u32, zone: Option<Zone>) -> Option<Vec<u8>> {
    let req = Packet::parse(idp)?;
    let (ptype, payload) = (req.ptype, req.data);
    if !matches!(ptype, PEX | OLD_PEX) || req.dst.socket != SOCKET || payload.len() < 6 {
        return None;
    }
    let client_type = u16::from_be_bytes([payload[4], payload[5]]);
    // The old form asks by the client type alone (Services 11.2
    // TimeServerImpl.15 takes a packet with nothing after it for one).
    let old = client_type == PEX_CLIENT_TIME && (ptype == OLD_PEX || payload.len() == 6);
    let word = |at: usize| payload.get(at..at + 2).map(|w| u16::from_be_bytes([w[0], w[1]]));
    let internal = match (old, client_type, word(6), word(8)) {
        (true, ..) | (_, PEX_CLIENT_TIME, Some(2), Some(TIME_REQUEST)) => false,
        (_, PEX_CLIENT_TIME, Some(2), Some(INTERNAL_TIME_REQUEST)) => true,
        _ => return None,
    };

    // A time server whose clock reads before 1968 is wedged: it answers
    // only requests sent to it, not broadcasts (SDS 14 GVDS
    // TimeServerImpl.ReadValidTime and HandleTimeRequest).
    if t < WEDGED_BEFORE && req.dst.host == [0xff; 6] {
        return None;
    }
    let z = zone.unwrap_or(Zone { east_minutes: 0, dst_start: 0, dst_end: 0 });
    let (east, hours, minutes) = z.parts();
    let mut body = Vec::with_capacity(30);
    body.extend_from_slice(&payload[0..4]); // PEX ID
    body.extend_from_slice(&(if old { 2u16 } else { PEX_CLIENT_TIME }).to_be_bytes());
    if old {
        // TimeServerFormatOld (PupGateway, 1982): time, zone (a bit for
        // east, the hours, the minutes), the daylight time days, three
        // spare words; filled in as Services 11.2 TimeServerImpl.8 does.
        body.extend_from_slice(&t.to_be_bytes());
        for w in [u16::from(east) << 15 | u16::from(hours) << 8 | u16::from(minutes), z.dst_start, z.dst_end, 0, 0, 0] {
            body.extend_from_slice(&w.to_be_bytes());
        }
    } else if internal {
        // SDS 14 GVDS TimeServerImpl.HandleInternalTimeRequest: version 2,
        // type 12, the time, how far it may be off, the clock's version.
        for w in [2u16, INTERNAL_TIME_REQUEST + 1, (t >> 16) as u16, t as u16, 0, TIME_TOLERANCE, 0, CLOCK_VERSION] {
            body.extend_from_slice(&w.to_be_bytes());
        }
    } else {
        // Time Protocol v2 response: version 2, type 2 (response), time,
        // the zone (west 0, east 1; hours, minutes), the daylight time
        // days, accuracy known (1), the tolerance.
        for w in [2u16, 2, (t >> 16) as u16, t as u16, u16::from(east), u16::from(hours), u16::from(minutes), z.dst_start, z.dst_end, 1, 0, TIME_TOLERANCE] {
            body.extend_from_slice(&w.to_be_bytes());
        }
    }
    Some(idp::reply(&req, here, ptype, true, &body))
}
