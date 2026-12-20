//! Network Management (Courier program 30, version 0), as every Services
//! 11.2 server exports it (`NetMgtServiceImplA` entry 3, program name
//! "Network Management" in its code).  Its dispatcher (entry 6) takes
//! procedures below 40 from a table the module's main body fills; the
//! procedures it serves are 1-8, 10-18, 21-24, 31 and 32, the rest are
//! NoSuchProcedure.  Layouts are the `NetMgtSupport` descriptions as
//! docs/COVERAGE.md gives them.  Drongo serves:
//!
//! - 1 (`NetMgtServiceImplB` entry 4): no arguments; returns [boot time,
//!   current time], two LONG CARDINALs of Xerox time
//!   (`NetMgtSupport` entry 8).  The Services 11.2 Server Monitor polls
//!   with this call (`ServerMonitorImpl` entry 16) and counts a server as
//!   restarted when the boot time changes ("Last restart").
//! - 2 (`NetMgtServiceImplB` entry 5): no arguments; returns the time the
//!   running boot file was built (`Runtime` 17), one LONG CARDINAL.
//! - 3 (B.11): no arguments; real memory in K words, rounded up to
//!   64K words (one CARDINAL).
//! - 4 (A.10): no arguments; the software version record [CARDINAL 2,
//!   CARDINAL 3, STRING, LONG CARDINAL null time, LONG CARDINAL Courier's
//!   start time].
//! - 5 (A.11): no arguments; the Courier programs the server exports.
//! - 6, 7, 8 (B.9, B.7, B.10): drives, logical volumes and their boot
//!   files, answered as a diskless Services server answers them.
//!
//! Not served: 10-12 (CPU and I/O reports sent to an address: no client
//! of them is known), 13-17, 31 and 32 (debugger, reboot, loading a boot
//! file and the maintenance panel of an 8010).

use super::courier::{Outcome, Reader, Reject, Writer};
use super::filing::tree::XEROX_EPOCH;

pub const PROGRAM: u32 = 30;
pub const VERSION: u16 = 0;

/// The procedure that returns [boot time, current time].
pub const TIMES: u16 = 1;
/// The procedure that returns the boot file's build time.
pub const BUILD_TIME: u16 = 2;
pub const MEMORY_SIZE: u16 = 3;
pub const SOFTWARE_VERSION: u16 = 4;
pub const PROGRAMS: u16 = 5;
pub const NEXT_DRIVE: u16 = 6;
pub const NEXT_VOLUME: u16 = 7;
pub const NEXT_BOOT_FILES: u16 = 8;

/// System.gmtEpoch, the null time: the fourth field of procedure 4's
/// record, a constant in Services' code.
pub const NULL_TIME: u32 = 0x7E05_9280;
/// The largest memory size procedure 3 can give: the last 64K-word step
/// a CARDINAL holds (Services keeps the low word of a larger figure;
/// Drongo stops here instead).
pub const MEMORY_CAP: u16 = 0xFFC0;

/// A Courier program the server answers, as procedure 5 lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exported {
    pub program: u32,
    pub low: u16,
    pub high: u16,
    pub name: &'static str,
}

/// What a call is answered from.
pub struct Context<'a> {
    /// When the server started, Unix seconds.
    pub started: i64,
    /// The server's time, Unix seconds.
    pub now: i64,
    /// The Courier programs this server answers.
    pub programs: &'a [Exported],
}

/// Unix seconds as a Courier time (seconds since 1901).
pub fn xerox_time(unix: i64) -> u32 {
    (unix + XEROX_EPOCH).clamp(0, i64::from(u32::MAX)) as u32
}

/// Courier time as Unix seconds.
pub fn unix_time(xerox: u32) -> i64 {
    i64::from(xerox) - XEROX_EPOCH
}

/// When this program was built: its executable's modification time, or
/// `started` when that cannot be read.
pub(crate) fn build_time(started: i64) -> i64 {
    std::env::current_exe()
        .and_then(std::fs::metadata)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(started, |d| d.as_secs() as i64)
}

/// Real memory of `bytes` as procedure 3 gives it: Services takes the
/// memory in 256-word pages and answers `((pages + 255) >> 8) << 6`, K
/// words rounded up to a 64K-word step.  An unknown size, or one past a
/// CARDINAL, is [`MEMORY_CAP`].
pub fn memory_kwords(bytes: Option<u64>) -> u16 {
    let Some(bytes) = bytes else { return MEMORY_CAP };
    let pages = bytes.div_ceil(512);
    let k = (pages.saturating_add(255) >> 8) << 6;
    u16::try_from(k).map_or(MEMORY_CAP, |k| k.min(MEMORY_CAP))
}

/// The host's real memory in bytes, where it can be read (Linux's
/// /proc/meminfo); None elsewhere.
fn host_memory() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = info.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    kb.checked_mul(1024)
}

/// Procedure 4's record in Services' layout (`NetMgtSupport` entry 12):
/// the two CARDINALs and the null time are Services' constants, kept
/// as they are (what the CARDINALs stand for is not read); the STRING,
/// which Services fills with "D* Version 12.0", is Drongo's name and
/// version; the start time is Drongo's, as procedure 1 gives it.
fn software_version(started: i64) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(2).word(3).string(&format!("Drongo Version {}", env!("CARGO_PKG_VERSION"))).long(NULL_TIME).long(xerox_time(started));
    w.done()
}

/// Procedure 5's list (`NetMgtSupport` entry 7): a SEQUENCE of [LONG
/// CARDINAL program, CARDINAL lowest version, CARDINAL highest version,
/// STRING name, LONG CARDINAL]; Services' last LONG is of unknown use and
/// Drongo gives 0.
fn programs(list: &[Exported]) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(list.len() as u16);
    for p in list {
        w.long(p.program).word(p.low).word(p.high).string(p.name).long(0);
    }
    w.done()
}

/// The arguments' `n` words, or None when fewer came.
fn words(args: &[u8], n: usize) -> Option<Vec<u16>> {
    let mut r = Reader::new(args);
    (0..n).map(|_| r.word().ok()).collect()
}

/// Answer a call.
pub fn call(cx: &Context, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if version != VERSION {
        return Outcome::Reject(Reject::NoSuchVersion { low: VERSION, high: VERSION });
    }
    let bad = Outcome::Reject(Reject::InvalidArguments);
    match procedure {
        TIMES => Outcome::Return(Writer::default().long(xerox_time(cx.started)).long(xerox_time(cx.now)).done()),
        BUILD_TIME => Outcome::Return(Writer::default().long(xerox_time(build_time(cx.started))).done()),
        MEMORY_SIZE => Outcome::Return(Writer::default().word(memory_kwords(host_memory())).done()),
        SOFTWARE_VERSION => Outcome::Return(software_version(cx.started)),
        PROGRAMS => Outcome::Return(programs(cx.programs)),
        // A diskless Services server (System 22 set) answers [0, 0xFFFF]:
        // no drive after any index.  Drongo has no drives.
        NEXT_DRIVE => match words(args, 2) {
            Some(_) => Outcome::Return(Writer::default().word(0).word(0xFFFF).done()),
            None => bad,
        },
        // Diskless, every logical volume answer is the end: 13 zero
        // words (type, an empty label, status, size, free, a null ID).
        // Drongo keeps its files in host folders, not Pilot volumes.
        NEXT_VOLUME => match words(args, 5) {
            Some(_) => Outcome::Return(Writer::default().word(0).string("").word(0).long(0).long(0).bytes(&[0; 10]).done()),
            None => bad,
        },
        // A null next ID and four boot files [STRING, CARDINAL, CARDINAL]
        // (hard microcode, soft microcode, germ, Pilot).  Diskless
        // Services names the boot files it was loaded from; Drongo was
        // loaded from none, so the strings are empty.
        NEXT_BOOT_FILES => match words(args, 5) {
            Some(_) => {
                let mut w = Writer::default();
                w.bytes(&[0; 10]);
                for _ in 0..4 {
                    w.string("").word(0).word(0);
                }
                Outcome::Return(w.done())
            }
            None => bad,
        },
        _ => Outcome::Reject(Reject::NoSuchProcedure),
    }
}

/// Ask the server at `to` (its Courier socket) for [boot time, current
/// time] as the Server Monitor's poll does; None when it does not answer
/// with them.
pub fn times(ep: &std::sync::Arc<super::client::Endpoint>, to: super::idp::Addr) -> Option<(i64, i64)> {
    let mut c = super::client::Courier::open(ep, to).ok()?;
    let reply = c.call(PROGRAM, VERSION, TIMES, &[], None);
    c.close();
    let super::client::Reply::Return { results, .. } = reply.ok()? else { return None };
    let mut r = super::courier::Reader::new(&results);
    Some((unix_time(r.long().ok()?), unix_time(r.long().ok()?)))
}

#[cfg(test)]
mod tests;
