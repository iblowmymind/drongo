//! What Xerox network services and the workstations on their network
//! share: Internet Datagram packets, the Time Protocol, and calendar dates
//! with clock offsets.

pub mod idp;
pub mod time;
pub mod time_protocol;

/// This server's 48-bit Ethernet address.
pub const SERVER_MAC: [u8; 6] = [0x00, 0x00, 0xaa, 0x00, 0x00, 0x86];
/// Xerox times count from 1901, Unix times from 1970.
pub const SECONDS_1901_TO_1970: i64 = 2_177_452_800;

/// The time now, in Unix time.
pub fn now_unix() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The XNS checksum: ones-complement add and left cycle, 177777 for none.
pub fn xns_checksum(b: &[u8]) -> u16 {
    let mut s: u32 = 0;
    for w in b.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])) {
        s += w as u32;
        s = (s & 0xffff) + (s >> 16);
        s = ((s << 1) & 0xffff) | (s >> 15);
    }
    if s == 0xffff { 0 } else { s as u16 }
}
