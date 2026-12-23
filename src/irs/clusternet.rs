//! A clusternet's lines: the Xerox Synchronous Point-to-Point Protocol
//! (December 1984), which a remote workstation speaks to the Internetwork
//! Routing Service.  ViewPoint calls it RemoteCom.
//!
//! Each end tells its host number and limits in MyOptions and acknowledges
//! the other's; then data packets carry XNS packets until one end asks to
//! terminate.  The bit-synchronous framing and its frame check stay in the
//! workstation's serial port: a line here carries whole frames.

use std::time::{Duration, Instant};

/// Packet types: a frame's first octet.
const CONTROL: u8 = 0;
const INTERNET_DATAGRAM: u8 = 12;
/// Control types, in the second octet's low six bits.
const NULL: u8 = 1;
const TERMINATE_REQUEST: u8 = 2;
const TERMINATE_REPLY: u8 = 3;
const ARE_YOU_THERE: u8 = 4;
const I_AM_HERE: u8 = 5;
const MY_OPTIONS: u8 = 10;
const OPTIONS_ACK: u8 = 11;
const VERSION_REJECT: u8 = 12;
const ADDRESS_REJECT: u8 = 14;
const SIZE_REJECT: u8 = 15;

/// The versions spoken: 3 is the 1984 standard's.  ViewPoint 2.0 opens with
/// 4, its options laid out the same, and stays with it when told of 3.
const VERSIONS: std::ops::RangeInclusive<u8> = 3..=4;
/// Entity class: a cluster system element, the router of a clusternet.
const CLUSTER_ELEMENT: u8 = 1;
/// An Internet packet's most octets, and what a data packet adds.
const DATAGRAM: usize = 576;
const HEADER: usize = 2;

const RETRANSMIT: Duration = Duration::from_secs(2);
/// How long options may go unacknowledged; also how long a line that is up
/// may be quiet before the workstation is asked whether it is there, and
/// how long it has to answer.
const GIVE_UP: Duration = Duration::from_secs(20);

pub type Host = [u8; 6];

/// What a line hands on.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// Both ends have agreed: packets may go to this workstation.
    Up(Host),
    Packet(Vec<u8>),
    Down,
    /// A frame that means nothing here.
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// No workstation has called.  It speaks first, so nothing is sent to
    /// a machine whose serial port isn't listening yet.
    Waiting,
    /// Its options are acknowledged and ours, sent first and last at these
    /// times, are not.
    Offered { host: Host, version: u8, first: Instant, last: Instant },
    /// Packets go both ways; when it was last heard, and asked since then
    /// whether it is still there.
    Up { host: Host, heard: Instant, asked: Option<Instant> },
}

/// One end of the protocol, the router's.
pub struct Line {
    here: Host,
    phase: Phase,
}

/// An XNS packet as a data packet.
pub fn data(idp: &[u8]) -> Vec<u8> {
    [&[INTERNET_DATAGRAM, 0], idp].concat()
}

impl Line {
    pub fn new(here: Host) -> Line {
        Line { here, phase: Phase::Waiting }
    }

    fn options(&self, version: u8) -> Vec<u8> {
        let size = ((DATAGRAM + HEADER) as u16).to_be_bytes();
        [&[CONTROL, MY_OPTIONS, version, *VERSIONS.start()][..], &self.here, &[CLUSTER_ELEMENT], &size].concat()
    }

    /// Take in a frame: the frames to answer with, and what it brought.
    pub fn hear(&mut self, frame: &[u8], now: Instant) -> (Vec<Vec<u8>>, Option<Event>) {
        if let Phase::Up { heard, asked, .. } = &mut self.phase {
            (*heard, *asked) = (now, None);
        }
        let rejected = (vec![], Some(Event::Rejected));
        match frame {
            [INTERNET_DATAGRAM, _, idp @ ..] if matches!(self.phase, Phase::Up { .. }) => (vec![], Some(Event::Packet(idp.to_vec()))),
            [CONTROL, control, rest @ ..] => match control & 0x3f {
                MY_OPTIONS => self.hear_options(rest, now),
                OPTIONS_ACK => (vec![], self.acknowledged(now)),
                ARE_YOU_THERE => (vec![vec![CONTROL, I_AM_HERE]], None),
                TERMINATE_REQUEST => (vec![vec![CONTROL, TERMINATE_REPLY]], self.down()),
                TERMINATE_REPLY | VERSION_REJECT..=SIZE_REJECT => (vec![], self.down()),
                // Null passes the turn on a half-duplex line, and IAmHere
                // has said it all by coming.
                NULL | I_AM_HERE => (vec![], None),
                _ => rejected,
            },
            _ => rejected,
        }
    }

    fn hear_options(&mut self, o: &[u8], now: Instant) -> (Vec<Vec<u8>>, Option<Event>) {
        let &[highest, _, h0, h1, h2, h3, h4, h5, _class, s0, s1, ..] = o else { return (vec![], Some(Event::Rejected)) };
        // The rest is laid out as that version has it, so it isn't looked
        // at until the version is agreed on.
        if !VERSIONS.contains(&highest) {
            return (vec![vec![CONTROL, VERSION_REJECT, *VERSIONS.end()]], None);
        }
        let host = [h0, h1, h2, h3, h4, h5];
        if host == [0; 6] {
            return (vec![vec![CONTROL, ADDRESS_REJECT]], Some(Event::Rejected));
        }
        if usize::from(u16::from_be_bytes([s0, s1])) < DATAGRAM + HEADER {
            return (vec![vec![CONTROL, SIZE_REJECT]], Some(Event::Rejected));
        }
        // A workstation that tells them again while the line is up missed
        // the acknowledgement or has started again: it needs both.
        let event = match &mut self.phase {
            Phase::Up { host: was, .. } => (*was != host).then(|| {
                *was = host;
                Event::Up(host)
            }),
            Phase::Offered { host: was, version, last, .. } => {
                (*was, *version, *last) = (host, highest, now);
                None
            }
            Phase::Waiting => {
                self.phase = Phase::Offered { host, version: highest, first: now, last: now };
                None
            }
        };
        (vec![[&[CONTROL, OPTIONS_ACK][..], &host].concat(), self.options(highest)], event)
    }

    fn acknowledged(&mut self, now: Instant) -> Option<Event> {
        let Phase::Offered { host, .. } = self.phase else { return None };
        self.phase = Phase::Up { host, heard: now, asked: None };
        Some(Event::Up(host))
    }

    fn down(&mut self) -> Option<Event> {
        let was_up = matches!(self.phase, Phase::Up { .. });
        self.phase = Phase::Waiting;
        was_up.then_some(Event::Down)
    }

    /// What is due by now: our options again until they are acknowledged,
    /// or a question to a quiet workstation.
    pub fn tick(&mut self, now: Instant) -> (Option<Vec<u8>>, Option<Event>) {
        let past = |t: Instant, d: Duration| now.saturating_duration_since(t) >= d;
        match self.phase {
            Phase::Offered { first, .. } if past(first, GIVE_UP) => (None, self.down()),
            Phase::Offered { host, version, first, last } if past(last, RETRANSMIT) => {
                self.phase = Phase::Offered { host, version, first, last: now };
                (Some(self.options(version)), None)
            }
            Phase::Up { asked: Some(at), .. } if past(at, GIVE_UP) => (None, self.down()),
            Phase::Up { host, heard, asked: None } if past(heard, GIVE_UP) => {
                self.phase = Phase::Up { host, heard, asked: Some(now) };
                (Some(vec![CONTROL, ARE_YOU_THERE]), None)
            }
            _ => (None, None),
        }
    }
}

#[cfg(test)]
mod tests;
