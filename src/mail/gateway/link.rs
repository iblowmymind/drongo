//! The link a gateway call is carried on: the HDLC of the Services Mail
//! Gateway (Services 11 `HDLCConfig`: `HDLCDriver`), which is X.25's LAPB
//! with frames numbered modulo 8.  The caller sends DISC, then SABM; its
//! commands have address 1 and the answerer's 3, and a response bears the
//! address of the command it is for.  A frame crosses TCP after its length
//! in two bytes and without its check sequence, as an emulated serial port
//! in its synchronous mode has it (`irs::lines`).

use crate::irs::lines::{self, Frames};
use std::collections::VecDeque;
use std::io::{Error, ErrorKind, Result};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// The most bytes of one packet: a data frame's word and its 566 bytes, or
/// more where the other end allows them.
pub const MAX_PACKET: usize = 1024;
/// Unanswered packets and tries, and the wait for an answer.
const WINDOW: usize = 7;
const TRIES: u32 = 30;
const ANSWER_WAIT: Duration = Duration::from_secs(4);
/// Packets that came while this end was sending; the protocol above sends
/// by turns, so more is an attack.
const MAX_WAITING: usize = 64;

const CALLER: u8 = 1;
const ANSWERER: u8 = 3;

const POLL: u8 = 0x10;
const SABM: u8 = 0x2f;
const DISC: u8 = 0x43;
const UA: u8 = 0x63;
const DM: u8 = 0x0f;
const FRMR: u8 = 0x87;
const RR: u8 = 0x01;
const REJ: u8 = 0x09;

pub struct Link {
    line: TcpStream,
    frames: Frames,
    /// The address of this end's commands, and of the other's.
    mine: u8,
    theirs: u8,
    /// The number of the oldest packet of `sent`, all of which wait for
    /// the other end to say it has them.
    oldest: u8,
    sent: VecDeque<Vec<u8>>,
    expected: u8,
    received: VecDeque<Vec<u8>>,
    /// A REJ is out for the packet expected.
    rejected: bool,
    /// When the other end is asked again, and how often it was.
    ask_at: Option<Instant>,
    asked: u32,
    /// Its answer is still out, and says nothing of packets sent after the
    /// question: none are sent until it comes.
    asking: bool,
    /// The other end hung up.
    ended: bool,
}

fn broken(why: &'static str) -> Error {
    Error::new(ErrorKind::InvalidData, why)
}

impl Link {
    fn new(line: TcpStream, mine: u8, theirs: u8) -> Result<Link> {
        line.set_nonblocking(false)?;
        line.set_write_timeout(Some(ANSWER_WAIT * 5))?;
        let _ = line.set_nodelay(true);
        Ok(Link { line, frames: Frames::default(), mine, theirs, oldest: 0, sent: VecDeque::new(), expected: 0, received: VecDeque::new(), rejected: false, ask_at: None, asked: 0, asking: false, ended: false })
    }

    /// Set the link up as the caller, trying for as long as `within`.
    pub fn call(line: TcpStream, within: Duration) -> Result<Link> {
        let mut link = Link::new(line, CALLER, ANSWERER)?;
        let until = Instant::now() + within;
        link.command(DISC, until)?;
        if link.command(SABM, until)? != UA {
            return Err(ErrorKind::ConnectionRefused.into());
        }
        Ok(link)
    }

    /// A line on which calls are answered, one after the other.
    pub fn answering(line: TcpStream) -> Result<Link> {
        Link::new(line, ANSWERER, CALLER)
    }

    /// Wait until `until` for a caller to set the link up.
    pub fn answer(&mut self, until: Instant) -> Result<bool> {
        while let Some((_, control, _)) = self.frame(until)? {
            match control & !POLL {
                SABM => {
                    self.reset();
                    self.respond(UA | control & POLL)?;
                    return Ok(true);
                }
                DISC => self.respond(UA | control & POLL)?,
                _ => {}
            }
        }
        Ok(false)
    }

    fn reset(&mut self) {
        (self.oldest, self.expected, self.rejected, self.ask_at, self.asked, self.asking, self.ended) = (0, 0, false, None, 0, false, false);
        self.sent.clear();
        self.received.clear();
    }

    /// Send a command until it is answered: UA or DM.
    fn command(&mut self, control: u8, until: Instant) -> Result<u8> {
        while Instant::now() < until {
            lines::send(&mut self.line, &[self.mine, control | POLL])?;
            let again = until.min(Instant::now() + ANSWER_WAIT);
            while let Some((address, control, _)) = self.frame(again)? {
                let answer = control & !POLL;
                if address == self.mine && matches!(answer, UA | DM) {
                    return Ok(answer);
                }
            }
        }
        Err(ErrorKind::TimedOut.into())
    }

    fn respond(&mut self, control: u8) -> Result<()> {
        lines::send(&mut self.line, &[self.theirs, control])
    }

    /// The next frame by `until`: its address, its control byte and what
    /// follows.  Those for no end of this link are passed over.
    fn frame(&mut self, until: Instant) -> Result<Option<(u8, u8, Vec<u8>)>> {
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            self.line.set_read_timeout(Some(left))?;
            let Some(mut frame) = self.frames.next(&mut self.line)? else { continue };
            if frame.len() >= 2 && [CALLER, ANSWERER].contains(&frame[0]) {
                let information = frame.split_off(2);
                return Ok(Some((frame[0], frame[1], information)));
            }
        }
    }

    /// Send a packet, waiting while the window is full or the other end is
    /// asked what it has.
    pub fn send(&mut self, packet: &[u8]) -> Result<()> {
        while !self.ended && (self.sent.len() >= WINDOW || self.asking) {
            self.step(None)?;
        }
        if self.ended {
            return Err(ErrorKind::ConnectionAborted.into());
        }
        self.sent.push_back(packet.to_vec());
        self.send_numbered(self.sent.len() - 1)?;
        self.ask_at.get_or_insert_with(|| Instant::now() + ANSWER_WAIT);
        Ok(())
    }

    fn send_numbered(&mut self, at: usize) -> Result<()> {
        let number = (usize::from(self.oldest) + at) as u8 & 7;
        let frame = [&[self.mine, self.expected << 5 | number << 1], self.sent[at].as_slice()].concat();
        lines::send(&mut self.line, &frame)
    }

    /// The next packet; None if the other end hung up.  An error of kind
    /// `TimedOut` if none came within `within`.
    pub fn receive(&mut self, within: Duration) -> Result<Option<Vec<u8>>> {
        let until = Instant::now() + within;
        loop {
            if let Some(p) = self.received.pop_front() {
                return Ok(Some(p));
            }
            if self.ended {
                return Ok(None);
            }
            if Instant::now() >= until {
                return Err(ErrorKind::TimedOut.into());
            }
            self.step(Some(until))?;
        }
    }

    /// The packet that came first, if one has.
    pub fn first_received(&self) -> Option<&[u8]> {
        self.received.front().map(Vec::as_slice)
    }

    /// Take one frame, or ask the other end again when it is time.
    fn step(&mut self, until: Option<Instant>) -> Result<()> {
        let now = Instant::now();
        let until = [until, self.ask_at].into_iter().flatten().min().unwrap_or(now + ANSWER_WAIT);
        if let Some((address, control, information)) = self.frame(until)? {
            return self.take(address, control, information);
        }
        if self.ask_at.is_some_and(|t| t <= Instant::now()) {
            self.asked += 1;
            if self.asked > TRIES {
                return Err(ErrorKind::TimedOut.into());
            }
            self.ask_at = Some(Instant::now() + ANSWER_WAIT);
            self.asking = true;
            lines::send(&mut self.line, &[self.mine, RR | POLL | self.expected << 5])?;
        }
        Ok(())
    }

    fn take(&mut self, address: u8, control: u8, information: Vec<u8>) -> Result<()> {
        let command = address == self.theirs;
        let poll = control & POLL;
        if control & 1 == 0 {
            if !command || information.len() > MAX_PACKET {
                return Err(broken("a data frame no caller sends"));
            }
            self.acknowledged(control >> 5)?;
            if control >> 1 & 7 != self.expected {
                // Sent before, or one before it was lost.
                let answer = if self.rejected { RR } else { REJ };
                self.rejected = true;
                return self.respond(answer | poll | self.expected << 5);
            }
            if self.received.len() >= MAX_WAITING {
                return Err(broken("packets nobody waits for"));
            }
            self.expected = (self.expected + 1) & 7;
            self.rejected = false;
            self.received.push_back(information);
            return self.respond(RR | poll | self.expected << 5);
        }
        if control & 2 == 0 {
            self.acknowledged(control >> 5)?;
            // What the other end lacks once it says what it has.
            let answered = !command && poll != 0 && std::mem::take(&mut self.asking);
            if control & 0xf == REJ || answered {
                for at in 0..self.sent.len() {
                    self.send_numbered(at)?;
                }
            }
            if command && poll != 0 {
                self.respond(RR | POLL | self.expected << 5)?;
            }
            return Ok(());
        }
        match control & !POLL {
            DISC => {
                self.ended = true;
                self.respond(UA | poll)
            }
            DM => {
                self.ended = true;
                Ok(())
            }
            // The answer to the first was lost: nothing has been sent yet.
            SABM if self.received.is_empty() && self.expected == 0 && self.sent.is_empty() && self.oldest == 0 => self.respond(UA | poll),
            SABM | FRMR => Err(ErrorKind::ConnectionReset.into()),
            _ => Ok(()),
        }
    }

    /// The other end has every packet before number `next`.
    fn acknowledged(&mut self, next: u8) -> Result<()> {
        let n = usize::from(next.wrapping_sub(self.oldest) & 7);
        if n > self.sent.len() {
            return Err(broken("an answer to packets that were not sent"));
        }
        if n > 0 {
            self.sent.drain(..n);
            self.oldest = next;
            self.asked = 0;
            self.asking &= !self.sent.is_empty();
            self.ask_at = (!self.sent.is_empty()).then(|| Instant::now() + ANSWER_WAIT);
        }
        Ok(())
    }

    /// Hang up, once the other end has what was sent.
    pub fn close(mut self) {
        while !self.sent.is_empty() && !self.ended && self.step(None).is_ok() {}
        if !self.ended {
            let _ = self.command(DISC, Instant::now() + ANSWER_WAIT * 2);
        }
    }

    /// End a call but keep the line for the next.
    pub fn hang_up(&mut self) -> Result<()> {
        if !self.ended {
            self.command(DISC, Instant::now() + ANSWER_WAIT * 2)?;
        }
        self.reset();
        Ok(())
    }
}

#[cfg(test)]
pub mod tests;
