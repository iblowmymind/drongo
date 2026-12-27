//! XModem (Ward Christensen's protocol, as ITS 10.0 `ITSXModemImpl` has
//! it): 128-byte blocks, SOH, block number and its complement, the data,
//! then a checksum byte or (where the receiver asks with `C`) a
//! CRC-16/XMODEM.  The receiver answers ACK or NAK; EOT ends; CAN gives
//! up.  CTRL-C typed in place of a block's start stops the command.

use super::tty::CTRL_C;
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
/// How many times a receiver asks for CRC before it takes the sender for
/// one that has only the checksum.
const CRC_TRIES: usize = 6;
/// How long either end waits for the other to start, or a receiver for a
/// block.
const WAIT: Duration = Duration::from_secs(10);
/// How long a sender waits for a block's answer before sending it again.
const ANSWER: Duration = Duration::from_secs(20);

/// Why a transfer failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    /// The other end gave up, or could not be made out.
    Lost,
    /// CTRL-C.
    Stopped,
    TooLarge,
}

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

fn within(its: &mut Its, wait: Duration) -> Result<Option<u8>, Failed> {
    its.byte_within(wait).map_err(|_| Failed::Lost)
}

fn give_up(its: &mut Its) -> Failed {
    let _ = its.put_raw(&[CAN]);
    Failed::Lost
}

/// Send `data` to the terminal's receiver; none of it is only its end.
pub fn send(its: &mut Its, data: &[u8]) -> Result<(), Failed> {
    let mut tries = 0;
    let check = loop {
        match within(its, WAIT)? {
            Some(NAK) => break Check::Sum,
            Some(CRC_START) => break Check::Crc,
            Some(CAN) => return Err(Failed::Lost),
            Some(CTRL_C) => return Err(Failed::Stopped),
            _ => {
                tries += 1;
                if tries >= TRIES {
                    return Err(Failed::Lost);
                }
            }
        }
    };
    for (i, chunk) in data.chunks(BLOCK).enumerate() {
        let b = block((i + 1) as u8, chunk, check);
        let mut tries = 0;
        'sent: loop {
            its.put_raw(&b).map_err(|_| Failed::Lost)?;
            loop {
                match within(its, ANSWER)? {
                    Some(ACK) => break 'sent,
                    // Asked for more than once before the first block came.
                    Some(CRC_START) if i == 0 => {}
                    Some(NAK) | None => break,
                    Some(_) => return Err(Failed::Lost),
                }
            }
            tries += 1;
            if tries >= TRIES {
                return Err(give_up(its));
            }
        }
    }
    // Real ITS takes the file for sent though its end is not answered.
    for _ in 0..TRIES {
        its.put_raw(&[EOT]).map_err(|_| Failed::Lost)?;
        if within(its, WAIT)? == Some(ACK) {
            break;
        }
    }
    Ok(())
}

/// Receive a file of at most `max` bytes from the terminal's sender (the
/// last block's filler is kept, as XModem can't tell it apart); why not,
/// and what had come.
pub fn receive(its: &mut Its, check: Check, max: usize) -> Result<Vec<u8>, (Failed, Vec<u8>)> {
    let mut out = Vec::new();
    match receive_to(its, check, max, &mut out) {
        Ok(()) => Ok(out),
        Err(f) => Err((f, out)),
    }
}

fn receive_to(its: &mut Its, mut check: Check, max: usize, out: &mut Vec<u8>) -> Result<(), Failed> {
    let mut misses = 0;
    let mut first = loop {
        its.put_raw(&[if check == Check::Crc { CRC_START } else { NAK }]).map_err(|_| Failed::Lost)?;
        if let Some(b) = within(its, WAIT)? {
            break b;
        }
        misses += 1;
        if misses >= TRIES {
            return Err(give_up(its));
        }
        if misses >= CRC_TRIES {
            check = Check::Sum;
        }
    };
    let mut expected: u8 = 1;
    let mut faults = 0;
    loop {
        match first {
            EOT => {
                let _ = its.put_raw(&[ACK]);
                return Ok(());
            }
            CTRL_C => return Err(Failed::Stopped),
            CAN => return Err(Failed::Lost),
            _ => {}
        }
        let answer = match block_in(its, check)? {
            Some((n, data)) if first == SOH && n == expected => {
                if out.len() + BLOCK > max {
                    let _ = its.put_raw(&[CAN]);
                    return Err(Failed::TooLarge);
                }
                out.extend_from_slice(&data);
                expected = expected.wrapping_add(1);
                ACK
            }
            // Sent again, our ACK lost: acknowledged and dropped.
            Some((n, _)) if first == SOH && n == expected.wrapping_sub(1) && !out.is_empty() => ACK,
            Some(_) if first == SOH => return Err(give_up(its)),
            _ => NAK,
        };
        if answer == NAK {
            faults += 1;
            if faults >= TRIES {
                return Err(give_up(its));
            }
        } else {
            faults = 0;
        }
        its.put_raw(&[answer]).map_err(|_| Failed::Lost)?;
        let mut misses = 0;
        first = loop {
            if let Some(b) = within(its, WAIT)? {
                break b;
            }
            misses += 1;
            if misses >= TRIES {
                return Err(give_up(its));
            }
        };
    }
}

/// The rest of a block: its number and data, None where it is cut short
/// or its check does not fit.
fn block_in(its: &mut Its, check: Check) -> Result<Option<(u8, Vec<u8>)>, Failed> {
    let len = 2 + BLOCK + if check == Check::Crc { 2 } else { 1 };
    let mut b = Vec::with_capacity(len);
    while b.len() < len {
        match within(its, Duration::from_secs(1))? {
            Some(x) => b.push(x),
            None => return Ok(None),
        }
    }
    let data = &b[2..2 + BLOCK];
    let good = match check {
        Check::Sum => b[2 + BLOCK] == sum(data),
        Check::Crc => b[2 + BLOCK..] == crc16(data).to_be_bytes(),
    };
    Ok((good && b[0] == 255 - b[1]).then(|| (b[0], data.to_vec())))
}
