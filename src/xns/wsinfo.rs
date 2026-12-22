//! The workstation information protocol on socket 24 (Pilot's Listener,
//! answered by every Services 11.2 server: `ListenerImpl` in
//! ServicesBaseConfig). Layouts from GlobalView 2.3's `WSInfo.mesa` and
//! `WSInfoClientImpl.mesa`; what a server answers from `ListenerImpl`.
//!
//! A request is a Packet Exchange packet (any client type) whose body is
//! an expedited Courier call: protocol range [3, 3], call (0),
//! transaction, program 23, version 6, procedure 1, then a request whose
//! first word is its kind. The answer goes back in the same exchange:
//!
//! - locate (0) [first, last: host, count, hosts: ARRAY count OF host]:
//!   a host within [first, last] and not among `hosts` returns
//!   locateReply (1) [size 0]; any other stays quiet. The surveying tool
//!   broadcasts it and lists every host that answers.
//! - pilotInfo (2): pilotInfoReply (3) [size 48, time, timeBooted,
//!   bootFileCreateDate, systemVolumeName, physicalVolumeName], each name
//!   a length word and 40 bytes.
//! - xdeInfo (4): xdeInfoReply (5) [size 26, loggedIn, bootFileVersion
//!   (a length word and 6 bytes), userName (a length and 40 bytes)].
//! - any other kind: reject (1) invalidArguments (3). Another program is
//!   noSuchProgramNumber (0), another version noSuchVersionNumber (1)
//!   [6, 6], another procedure noSuchProcedureValue (2).
//!
//! Services fills the volume names from its Pilot volumes, which Drongo
//! has none of: both are the server's own name, and their length word is
//! always 40, the end being the first NUL. `userName` is who is logged on
//! at the Executive, "object:domain:organization" (`NSExecAImpl` 46);
//! `loggedIn` stays FALSE all the same, on a real server too. The version is Services' herald version
//! (at most 6 characters); Drongo gives its own.

use super::courier::{Reader, Writer};
use super::netmgt::xerox_time;

pub const SOCKET: u16 = 24;
const PROGRAM: u32 = 23;
const VERSION: u16 = 6;
const PROCEDURE: u16 = 1;
const PROTOCOL: u16 = 3;

const CALL: u16 = 0;
const REJECT: u16 = 1;
const RETURN: u16 = 2;

const LOCATE: u16 = 0;
const LOCATE_REPLY: u16 = 1;
const PILOT_INFO: u16 = 2;
const PILOT_INFO_REPLY: u16 = 3;
const XDE_INFO: u16 = 4;
const XDE_INFO_REPLY: u16 = 5;

const NAME_BYTES: usize = 40;

/// What a request is answered with.
pub struct Info<'a> {
    pub host: [u8; 6],
    /// Unix seconds.
    pub now: i64,
    pub started: i64,
    pub built: i64,
    pub name: &'a str,
    pub version: &'a str,
    /// Who is logged on at the Executive, or nobody.
    pub user: &'a str,
}

#[derive(Clone, Copy)]
enum Rejected {
    NoSuchProgram = 0,
    NoSuchVersion = 1,
    NoSuchProcedure = 2,
    InvalidArguments = 3,
}

/// A name as WSInfo carries it: its length and `max` bytes, NUL padded.
fn fixed(w: &mut Writer, s: &str, max: usize) {
    let b: Vec<u8> = s.bytes().take(max).collect();
    let mut padded = b.clone();
    padded.resize(max, 0);
    w.word(b.len() as u16).bytes(&padded);
}

/// A volume name, which Services gives the full length whatever it is.
fn volume_name(w: &mut Writer, s: &str) {
    let mut b: Vec<u8> = s.bytes().take(NAME_BYTES).collect();
    b.resize(NAME_BYTES, 0);
    w.word(NAME_BYTES as u16).bytes(&b);
}

fn host(r: &mut Reader) -> Option<[u8; 6]> {
    let mut h = [0u8; 6];
    for pair in h.chunks_mut(2) {
        pair.copy_from_slice(&r.word().ok()?.to_be_bytes());
    }
    Some(h)
}

/// The PEX body (identifier, client type, message) answering `pex`, or
/// None for no answer.
pub fn answer(pex: &[u8], info: &Info) -> Option<Vec<u8>> {
    let mut r = Reader::new(pex);
    let (id, client) = (r.long().ok()?, r.word().ok()?);
    let _range = (r.word().ok()?, r.word().ok()?);
    if r.word().ok()? != CALL {
        return None;
    }
    let tid = r.word().ok()?;
    let mut w = Writer::default();
    w.long(id).word(client).word(PROTOCOL).word(PROTOCOL);
    let reject = |mut w: Writer, why: Rejected| {
        w.word(REJECT).word(tid).word(why as u16);
        if matches!(why, Rejected::NoSuchVersion) {
            w.word(VERSION).word(VERSION);
        }
        Some(w.done())
    };
    let (program, version, procedure) = (r.long().ok()?, r.word().ok()?, r.word().ok()?);
    if program != PROGRAM {
        return reject(w, Rejected::NoSuchProgram);
    }
    if procedure != PROCEDURE {
        return reject(w, Rejected::NoSuchProcedure);
    }
    if version != VERSION {
        return reject(w, Rejected::NoSuchVersion);
    }
    match r.word().ok()? {
        LOCATE => {
            let (first, last, count) = (host(&mut r)?, host(&mut r)?, r.word().ok()?);
            let listed = (0..count).map(|_| host(&mut r)).collect::<Option<Vec<_>>>()?;
            if info.host < first || info.host > last || listed.contains(&info.host) {
                return None;
            }
            w.word(RETURN).word(tid).word(LOCATE_REPLY).word(0);
        }
        PILOT_INFO => {
            w.word(RETURN).word(tid).word(PILOT_INFO_REPLY).word(48);
            w.long(xerox_time(info.now)).long(xerox_time(info.started)).long(xerox_time(info.built));
            volume_name(&mut w, info.name);
            volume_name(&mut w, info.name);
        }
        XDE_INFO => {
            w.word(RETURN).word(tid).word(XDE_INFO_REPLY).word(26).bool(false);
            fixed(&mut w, info.version, 6);
            fixed(&mut w, info.user, NAME_BYTES);
        }
        _ => return reject(w, Rejected::InvalidArguments),
    }
    Some(w.done())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: [u8; 6] = [0, 0, 0xaa, 0, 8, 1];

    fn info() -> Info<'static> {
        Info { host: ME, now: 1_000_000, started: 999_000, built: 900_000, name: "Svc", version: "Drongo", user: "Ann:Drongo:Xerox" }
    }

    fn call(version: u16, kind: u16, rest: &[u8]) -> Vec<u8> {
        let mut w = Writer::default();
        w.long(0x0001_0002).word(0).word(3).word(3).word(CALL).word(0).long(PROGRAM).word(version).word(PROCEDURE).word(kind);
        w.bytes(rest);
        w.done()
    }

    fn words(b: &[u8]) -> Vec<u16> {
        b.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect()
    }

    fn locate(first: [u8; 6], last: [u8; 6], hosts: &[[u8; 6]]) -> Vec<u8> {
        let mut rest = Vec::new();
        for h in [first, last] {
            rest.extend_from_slice(&h);
        }
        rest.extend_from_slice(&(hosts.len() as u16).to_be_bytes());
        for h in hosts {
            rest.extend_from_slice(h);
        }
        call(VERSION, LOCATE, &rest)
    }

    #[test]
    fn a_locate_is_answered_by_a_host_in_its_range_that_it_does_not_list() {
        let all = ([0; 6], [0xff; 6]);
        let got = answer(&locate(all.0, all.1, &[]), &info()).expect("answered");
        assert_eq!(words(&got), [1, 2, 0, 3, 3, RETURN, 0, LOCATE_REPLY, 0], "same exchange, locateReply size 0");
        assert_eq!(answer(&locate(all.0, all.1, &[ME]), &info()), None, "already found");
        assert_eq!(answer(&locate([0, 0, 0xaa, 0, 9, 0], all.1, &[]), &info()), None, "below the range");
    }

    #[test]
    fn pilot_info_gives_the_times_and_the_server_name_in_forty_bytes() {
        let got = words(&answer(&call(VERSION, PILOT_INFO, &[]), &info()).expect("answered"));
        assert_eq!(got.len(), 9 + 48);
        assert_eq!(got[7..9], [PILOT_INFO_REPLY, 48]);
        let t = |i: usize| (u32::from(got[i]) << 16) | u32::from(got[i + 1]);
        assert_eq!([t(9), t(11), t(13)], [xerox_time(1_000_000), xerox_time(999_000), xerox_time(900_000)]);
        assert_eq!(got[15], 40, "always the full length");
        assert_eq!(got[16..19], [0x5376, 0x6300, 0], "Svc, then NULs");
        assert_eq!(got[36], 40, "second name after 20 words of bytes");
    }

    #[test]
    fn xde_info_names_who_is_logged_on_at_the_executive_and_still_says_nobody_is() {
        let got = words(&answer(&call(VERSION, XDE_INFO, &[]), &info()).expect("answered"));
        assert_eq!(got.len(), 9 + 26);
        assert_eq!(got[7..11], [XDE_INFO_REPLY, 26, 0, 6]);
        assert_eq!(got[14..16], [16, 0x416E], "Ann:Drongo:Xerox");
    }

    #[test]
    fn another_version_or_kind_is_rejected_as_listener_impl_does() {
        let got = words(&answer(&call(5, PILOT_INFO, &[]), &info()).expect("answered"));
        assert_eq!(got[5..], [REJECT, 0, Rejected::NoSuchVersion as u16, 6, 6]);
        let got = words(&answer(&call(VERSION, 9, &[]), &info()).expect("answered"));
        assert_eq!(got[5..], [REJECT, 0, Rejected::InvalidArguments as u16]);
    }

    #[test]
    fn a_cut_or_garbled_request_is_never_answered_wrongly_or_panics() {
        let whole = locate([0; 6], [0xff; 6], &[[1; 6], [2; 6]]);
        for n in 0..whole.len() {
            let _ = answer(&whole[..n], &info());
        }
        let mut seed = 0x1234_5678u32;
        for _ in 0..2000 {
            let len = (seed % 64) as usize;
            let junk: Vec<u8> = (0..len)
                .map(|_| {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    (seed >> 16) as u8
                })
                .collect();
            let _ = answer(&junk, &info());
        }
        let mut many = locate([0; 6], [0xff; 6], &[]);
        many[36..38].copy_from_slice(&0xffffu16.to_be_bytes());
        assert_eq!(answer(&many, &info()), None, "a count beyond the packet");
    }
}
