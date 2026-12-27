//! The times in mail, for a workstation whose clock is not the server's
//! (`chs::workstation::Workaround::ClockOffset`): it reads them by its own
//! clock, and what it posts is kept by the server's.
//!
//! A message has times in its envelope (the postmark; a report's, of when
//! each recipient had the message, and those of the envelope it quotes), in
//! its heading (when it expires, by when a reply is wanted, and the
//! envelope and heading of each message forwarded in it), and in each body
//! part that is a file (its attributes', and those of the files in it).
//! Every one is 32 bits, so a message moved from one clock to another is as
//! long as it was, and is patched where they are.

use super::{report, Service, POSTMARK};
use crate::mail::heading::{FORWARDED_HEADINGS, HEADING_PART};
use crate::mail::rname::RName;
use crate::mail::{Body, Delivery, Message};
use crate::time::Shift;
use crate::xns::courier::{FileSource, Malformed, Reader};
use crate::xns::filing::serial;
use crate::xns::spool::Spool;
use std::io::{BufRead, BufReader, Read};

/// Heading attributes that are times: the expiry date and the reply-by date.
const HEADING_TIMES: [u32; 2] = [11, 12];
/// The deepest messages nest that are forwarded in one another, or reports
/// of reports.
const MAX_DEPTH: usize = 16;

/// Where a time is, and what it is.
pub type At = (u64, u32);

/// Bytes read through for their times.
struct Walk<'a> {
    r: Reader<'a>,
    len: usize,
    /// Where these bytes start in the whole.
    base: u64,
}

impl<'a> Walk<'a> {
    fn new(b: &'a [u8], base: u64) -> Walk<'a> {
        Walk { r: Reader::new(b), len: b.len(), base }
    }

    fn at(&self) -> u64 {
        self.base + (self.len - self.r.rest().len()) as u64
    }

    fn time(&mut self, found: &mut Vec<At>) -> Result<(), Malformed> {
        let at = self.at();
        found.push((at, self.r.long()?));
        Ok(())
    }

    /// A sequence of [LONG type, SEQUENCE OF UNSPECIFIED], each value given
    /// to `each` with its type and where it starts.
    fn items(&mut self, mut each: impl FnMut(u32, &[u8], u64)) -> Result<(), Malformed> {
        for _ in 0..self.r.word()? {
            let kind = self.r.long()?;
            let rest = self.r.rest();
            let words = self.r.words()?.len();
            each(kind, &rest[2..2 + words * 2], self.at() - words as u64 * 2);
        }
        Ok(())
    }

    fn envelope(&mut self, depth: usize, found: &mut Vec<At>) -> Result<(), Malformed> {
        self.items(|kind, v, at| {
            let mut w = Walk::new(v, at);
            // One that can't be read has no times to move.
            let _ = match kind {
                POSTMARK => RName::read(&mut w.r).and_then(|_| w.time(found)),
                report::ITEM if depth < MAX_DEPTH => w.report(depth + 1, found),
                _ => Ok(()),
            };
        })
    }

    /// EnvelopeFormat1's Report (see `report`).
    fn report(&mut self, depth: usize, found: &mut Vec<At>) -> Result<(), Malformed> {
        self.envelope(depth, found)?;
        let delivered = self.r.word()? == 0;
        self.r.word()?;
        if !delivered {
            RName::read(&mut self.r)?;
            self.time(found)?;
        }
        if self.r.word()? == 1 {
            for _ in 0..self.r.word()? {
                RName::read(&mut self.r)?;
                self.r.word()?;
                self.r.word()?;
                self.time(found)?;
            }
        }
        Ok(())
    }

    fn heading(&mut self, depth: usize, found: &mut Vec<At>) -> Result<(), Malformed> {
        self.items(|kind, v, at| {
            let mut w = Walk::new(v, at);
            let _ = match kind {
                k if HEADING_TIMES.contains(&k) => w.time(found),
                FORWARDED_HEADINGS if depth < MAX_DEPTH => w.forwarded(depth + 1, found),
                _ => Ok(()),
            };
        })
    }

    /// The messages forwarded in one: each its envelope, its heading, its
    /// body parts' numbers and the message it was forwarded in.
    fn forwarded(&mut self, depth: usize, found: &mut Vec<At>) -> Result<(), Malformed> {
        for _ in 0..self.r.word()? {
            self.envelope(depth, found)?;
            self.heading(depth, found)?;
            self.r.words()?;
            if self.r.word()? == 1 {
                self.r.word()?;
            }
        }
        Ok(())
    }
}

/// The times in a sequence of envelope items.
fn of_envelope(b: &[u8]) -> Vec<At> {
    let mut found = Vec::new();
    let _ = Walk::new(b, 0).envelope(0, &mut found);
    found
}

/// The times in a body part of type `kind`.
fn of_part(kind: u32, r: &mut dyn BufRead) -> Vec<At> {
    let mut found = Vec::new();
    if kind == HEADING_PART {
        let mut b = Vec::new();
        if r.take(MAX_HEADING).read_to_end(&mut b).is_ok() {
            let _ = Walk::new(&b, 0).heading(0, &mut found);
        }
        return found;
    }
    // Every file is one of Filing's serialized files, whatever its type; a
    // note is not.
    serial::times(r).unwrap_or_default()
}

/// The longest heading looked through.
const MAX_HEADING: u64 = 1 << 24;

/// Each time as `f` makes it, in the bytes that take its place.
fn moved(times: Vec<At>, f: impl Fn(u32) -> u32) -> Vec<(u64, [u8; 4])> {
    times.into_iter().map(|(at, t)| (at, f(t).to_be_bytes())).collect()
}

fn patch(b: &mut [u8], with: &[(u64, [u8; 4])]) {
    for (at, t) in with {
        if let Some(to) = b.get_mut(*at as usize..*at as usize + 4) {
            to.copy_from_slice(t);
        }
    }
}

/// A sequence of envelope items a workstation gives, by the server's clock.
pub(super) fn envelope_back(clock: Shift, mut items: Vec<u8>) -> Vec<u8> {
    if !clock.is_none() {
        let with = moved(of_envelope(&items), |t| clock.back(t));
        patch(&mut items, &with);
    }
    items
}

/// A body part a workstation posts, by the server's clock.
pub(super) fn part_back(clock: Shift, kind: u32, mut b: Vec<u8>) -> Vec<u8> {
    if !clock.is_none() {
        let with = moved(of_part(kind, &mut &b[..]), |t| clock.back(t));
        patch(&mut b, &with);
    }
    b
}

/// The same for one that came to disk.
pub(super) fn spool_back(clock: Shift, kind: u32, mut spool: Spool) -> std::io::Result<Body> {
    if !clock.is_none() {
        let with = moved(of_part(kind, &mut BufReader::new(spool.reopen()?)), |t| clock.back(t));
        spool.patch(&with)?;
    }
    Ok(spool.into())
}

impl Service {
    /// A mailbox's messages, their envelopes by the caller's clock.
    pub(super) fn deliveries(&self, mailbox: &str) -> Vec<Delivery> {
        let mut all = self.store.deliveries(mailbox).unwrap_or_default();
        let clock = self.dir.shift;
        if !clock.is_none() {
            for m in all.iter_mut().map(|d| &mut d.message) {
                m.clock_offset += clock.as_seconds();
                let with = moved(of_envelope(&m.optional), |t| clock.out(t));
                patch(&mut m.optional, &with);
            }
        }
        all
    }

    /// Body part `n` of a message, by the caller's clock.
    pub(super) fn part(&self, m: &Message, n: usize) -> crate::mail::Result<Vec<u8>> {
        let mut b = self.store.part(m, n)?;
        let clock = self.dir.shift;
        if let (false, Some((kind, _))) = (clock.is_none(), m.parts.get(n)) {
            let with = moved(of_part(*kind, &mut &b[..]), |t| clock.out(t));
            patch(&mut b, &with);
        }
        Ok(b)
    }

    /// The body parts `which` (all if empty) of a message, one after
    /// another, by the caller's clock.
    pub(super) fn content(&self, m: &Message, which: &[usize]) -> crate::mail::Result<FileSource> {
        let whole = self.store.content(m, which)?;
        let clock = self.dir.shift;
        if clock.is_none() {
            return Ok(whole);
        }
        let all: Vec<usize> = (0..m.parts.len()).collect();
        let mut with = Vec::new();
        let mut base = 0;
        for &n in if which.is_empty() { &all } else { which } {
            let Some((kind, _)) = m.parts.get(n) else { continue };
            let one = self.store.content(m, &[n])?;
            let len = one.len();
            let times = of_part(*kind, &mut BufReader::new(one));
            with.extend(moved(times, |t| clock.out(t)).into_iter().map(|(at, t)| (base + at, t)));
            base += len;
        }
        Ok(whole.patched(with))
    }
}

#[cfg(test)]
mod tests;
