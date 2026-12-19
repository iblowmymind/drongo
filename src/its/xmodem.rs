//! XModem (Ward Christensen's protocol, as the ITS guide's Store and
//! Retrieve File use it): 128-byte blocks, SOH, block number and its
//! complement, the data, then a checksum byte or (receiver asked with
//! `C`) a CRC-16/XMODEM.  The receiver answers ACK or NAK; EOT ends; CAN
//! gives up.

use super::Its;
use std::time::Duration;

pub const SOH: u8 = 0x01;
pub const EOT: u8 = 0x04;
pub const ACK: u8 = 0x06;
pub const NAK: u8 = 0x15;
pub const CAN: u8 = 0x18;
pub const SUB: u8 = 0x1a;
pub const CRC_START: u8 = b'C';
pub const BLOCK: usize = 128;

/// Tries at one block (or at starting) before giving up.
const TRIES: usize = 10;
/// How long a receiver waits for a block, and a sender for an answer.
const WAIT: Duration = Duration::from_secs(10);
/// How long a sender waits for the receiver to start.
const START_WAIT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Sum,
    Crc,
}

pub fn crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &b in data {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x1021 } else { crc << 1 };
        }
    }
    crc
}

fn sum(data: &[u8]) -> u8 {
    data.iter().fold(0u8, |a, &b| a.wrapping_add(b))
}

/// One block as sent.
pub fn block(n: u8, data: &[u8], check: Check) -> Vec<u8> {
    let mut d = data.to_vec();
    d.resize(BLOCK, SUB);
    let mut out = vec![SOH, n, 255 - n];
    out.extend_from_slice(&d);
    match check {
        Check::Sum => out.push(sum(&d)),
        Check::Crc => out.extend_from_slice(&crc16(&d).to_be_bytes()),
    }
    out
}

const LOST: &str = "File transfer failed.";

/// Send `data` to the terminal's receiver.
pub fn send(its: &mut Its, data: &[u8]) -> Result<(), &'static str> {
    let check = loop {
        match its.byte_within(START_WAIT).map_err(|_| LOST)? {
            Some(NAK) => break Check::Sum,
            Some(CRC_START) => break Check::Crc,
            Some(CAN) | None => return Err(LOST),
            Some(_) => {}
        }
    };
    let chunks: Vec<&[u8]> = if data.is_empty() { vec![&[][..]] } else { data.chunks(BLOCK).collect() };
    for (i, chunk) in chunks.iter().enumerate() {
        let b = block((i + 1) as u8, chunk, check);
        let mut sent = false;
        for _ in 0..TRIES {
            its.put_raw(&b).map_err(|_| LOST)?;
            match its.byte_within(WAIT).map_err(|_| LOST)? {
                Some(ACK) => {
                    sent = true;
                    break;
                }
                Some(CAN) => return Err(LOST),
                _ => {}
            }
        }
        if !sent {
            return Err(LOST);
        }
    }
    for _ in 0..TRIES {
        its.put_raw(&[EOT]).map_err(|_| LOST)?;
        if its.byte_within(WAIT).map_err(|_| LOST)? == Some(ACK) {
            return Ok(());
        }
    }
    Err(LOST)
}

/// Why a receive failed, and what had come.
#[derive(Debug)]
pub struct Failed {
    pub why: &'static str,
    pub partial: Vec<u8>,
}

/// Receive a file of at most `max` bytes from the terminal's sender
/// (the last block's padding is kept, as XModem can't tell it apart).
pub fn receive(its: &mut Its, check: Check, max: usize) -> Result<Vec<u8>, Failed> {
    let mut out = Vec::new();
    let fail = |out: Vec<u8>| Failed { why: LOST, partial: out };
    let start = if check == Check::Crc { CRC_START } else { NAK };
    let mut expected: u8 = 1;
    let mut answer = start;
    let mut misses = 0;
    loop {
        if its.put_raw(&[answer]).is_err() {
            return Err(fail(out));
        }
        let first = match its.byte_within(WAIT) {
            Ok(Some(b)) => b,
            Ok(None) => {
                misses += 1;
                if misses >= TRIES {
                    return Err(fail(out));
                }
                answer = if out.is_empty() && expected == 1 { start } else { NAK };
                continue;
            }
            Err(_) => return Err(fail(out)),
        };
        match first {
            EOT => {
                let _ = its.put_raw(&[ACK]);
                return Ok(out);
            }
            CAN => return Err(fail(out)),
            SOH => {}
            _ => {
                answer = NAK;
                continue;
            }
        }
        let len = 2 + BLOCK + if check == Check::Crc { 2 } else { 1 };
        let mut b = Vec::with_capacity(len);
        while b.len() < len {
            match its.byte_within(Duration::from_secs(1)) {
                Ok(Some(x)) => b.push(x),
                _ => break,
            }
        }
        if b.len() < len || b[0] != 255 - b[1] {
            answer = NAK;
            misses += 1;
            if misses >= TRIES {
                return Err(fail(out));
            }
            continue;
        }
        let data = &b[2..2 + BLOCK];
        let good = match check {
            Check::Sum => b[2 + BLOCK] == sum(data),
            Check::Crc => u16::from_be_bytes([b[2 + BLOCK], b[3 + BLOCK]]) == crc16(data),
        };
        if !good {
            answer = NAK;
            continue;
        }
        if b[0] == expected {
            if out.len() + BLOCK > max {
                let _ = its.put_raw(&[CAN, CAN]);
                return Err(Failed { why: "File too large.", partial: out });
            }
            out.extend_from_slice(data);
            expected = expected.wrapping_add(1);
        }
        // A block sent again (our ACK lost) is acknowledged and dropped.
        misses = 0;
        answer = ACK;
    }
}
