//! What time it is on the network: a broadcast for a Time Service, as a
//! server sets its clock at its start (Time Protocol version 2).

use super::Endpoint;
use crate::xns::courier::{Reader, Writer};
use crate::xns::filing::tree::XEROX_EPOCH;
use crate::xns::idp::Addr;
use std::sync::Arc;
use std::time::Duration;

const SOCKET: u16 = 8;
const PEX_TIME: u16 = 1;
const VERSION: u16 = 2;
const REQUEST: u16 = 1;
const RESPONSE: u16 = 2;
/// How long the broadcast waits for answers.
const LISTEN: Duration = Duration::from_millis(1500);
/// Xerox's clocks start in 1968, and an earlier time is a far later one.
const EARLIEST: i64 = 2_114_294_400;

/// The time a server of this network tells, in Unix time; none if none does.
pub fn on_network(ep: &Arc<Endpoint>) -> Option<i64> {
    let to = Addr { net: ep.here()?.net, host: [0xff; 6], socket: SOCKET };
    let ask = Writer::default().word(VERSION).word(REQUEST).done();
    ep.exchange(&[to], PEX_TIME, &ask, LISTEN).iter().find_map(|(_, body)| read(body))
}

fn read(body: &[u8]) -> Option<i64> {
    let r = &mut Reader::new(body);
    if (r.word().ok()?, r.word().ok()?) != (VERSION, RESPONSE) {
        return None;
    }
    let time = i64::from(r.long().ok()?);
    Some(if time < EARLIEST { time + (1 << 32) } else { time } - XEROX_EPOCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_servers_answer_is_read_and_anything_else_is_not() {
        let answer = |version, kind, time: u32| Writer::default().word(version).word(kind).long(time).word(0).word(0).word(0).done();
        assert_eq!(read(&answer(2, 2, XEROX_EPOCH as u32)), Some(0));
        assert_eq!(read(&answer(2, 2, 5)), Some((1 << 32) + 5 - XEROX_EPOCH), "after February 2036 the count starts again");
        for bad in [answer(2, 12, 7), answer(1, 2, 7), vec![0, 2, 0, 2, 9], Vec::new()] {
            assert_eq!(read(&bad), None, "{bad:?}");
        }
    }
}
