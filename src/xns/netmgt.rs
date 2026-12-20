//! Network Management (Courier program 30, version 0), as every Services
//! 11.2 server exports it (`NetMgtServiceImplA` entry 3, program name
//! "Network Management" in its code).  Its dispatcher (entry 6) takes
//! procedures below 40 from a table the module's main body fills; the
//! procedures it serves are 1-8, 10-18, 21-24, 31 and 32, the rest are
//! NoSuchProcedure.  Drongo serves the two a Server Monitor and the
//! Executive need to know a server is up:
//!
//! - 1 (`NetMgtServiceImplB` entry 4): no arguments; returns [boot time,
//!   current time], two LONG CARDINALs of Xerox time
//!   (`NetMgtSupport` entry 8).  The Services 11.2 Server Monitor polls
//!   with this call (`ServerMonitorImpl` entry 16) and counts a server as
//!   restarted when the boot time changes ("Last restart").
//! - 2 (`NetMgtServiceImplB` entry 5): no arguments; returns the time the
//!   running boot file was built (`Runtime` 17), one LONG CARDINAL.
//!
//! The others (volume and disk statistics, remote boot and interrupt,
//! counters) are listed in docs/COVERAGE.md and not served.

use super::courier::{Outcome, Reject, Writer};
use super::filing::tree::XEROX_EPOCH;

pub const PROGRAM: u32 = 30;
pub const VERSION: u16 = 0;

/// The procedure that returns [boot time, current time].
pub const TIMES: u16 = 1;
/// The procedure that returns the boot file's build time.
pub const BUILD_TIME: u16 = 2;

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

/// Answer a call; `started` is when the server started and `now` the
/// server's time, both Unix seconds.
pub fn call(started: i64, now: i64, version: u16, procedure: u16) -> Outcome {
    if version != VERSION {
        return Outcome::Reject(Reject::NoSuchVersion { low: VERSION, high: VERSION });
    }
    match procedure {
        TIMES => Outcome::Return(Writer::default().long(xerox_time(started)).long(xerox_time(now)).done()),
        BUILD_TIME => Outcome::Return(Writer::default().long(xerox_time(build_time(started))).done()),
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
