//! Binary synchronous communications (BSC, IBM GA27-3004), point to
//! point, as a 2780 or 3780 speaks it: contention for the line with ENQ,
//! text in blocks (STX ... ETB, the last of a file ... ETX; transparent
//! text as DLE STX ... DLE ETB/ETX with DLE doubled), answered by ACK0 and
//! ACK1 in turn, WACK (wait) or NAK (send again); EOT gives up the line.
//!
//! The line is a TCP connection as Hercules' 2703 BSC adapter carries
//! one: the characters alone, no SYN fill and no block check (BCC), which
//! the adapter's hardware would have made and checked.

use std::io;
use std::time::Duration;

pub const SOH: u8 = 0x01;
pub const STX: u8 = 0x02;
pub const ETX: u8 = 0x03;
pub const DLE: u8 = 0x10;
pub const DC1: u8 = 0x11;
pub const DC2: u8 = 0x12;
pub const IGS: u8 = 0x1d;
pub const IRS: u8 = 0x1e;
pub const ITB: u8 = 0x1f;
pub const ETB: u8 = 0x26;
pub const ESC: u8 = 0x27;
pub const ENQ: u8 = 0x2d;
pub const SYN: u8 = 0x32;
pub const EOT: u8 = 0x37;
pub const NAK: u8 = 0x3d;
/// The second characters of DLE sequences.
pub const ACK0: u8 = 0x70;
pub const ACK1: u8 = 0x61;
pub const WACK: u8 = 0x6b;
pub const RVI: u8 = 0x7c;

/// How long a station waits for an answer (GA27-3004's 3 second timeout).
pub const ANSWER: Duration = Duration::from_secs(3);
/// How long a receiving station waits for the next block (20 seconds).
pub const RECEIVE: Duration = Duration::from_secs(20);
/// Tries before giving up: bids, and sends of one block.
const BIDS: usize = 15;
const RETRIES: usize = 7;
/// The longest block taken in, in bytes.
pub const MAX_BLOCK: usize = 4096;

/// A line's two directions.
pub trait Line {
    fn send(&mut self, b: &[u8]) -> io::Result<()>;
    /// The next character within `wait`, SYNs skipped; None if none came.
    fn next(&mut self, wait: Duration) -> io::Result<Option<u8>>;
}

impl Line for std::net::TcpStream {
    fn send(&mut self, b: &[u8]) -> io::Result<()> {
        use std::io::Write;
        self.write_all(b)
    }

    fn next(&mut self, wait: Duration) -> io::Result<Option<u8>> {
        use std::io::Read;
        self.set_read_timeout(Some(wait.max(Duration::from_millis(1))))?;
        let mut b = [0u8; 1];
        loop {
            match self.read(&mut b) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(_) if b[0] == SYN => continue,
                Ok(_) => return Ok(Some(b[0])),
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => return Ok(None),
                Err(e) => return Err(e),
            }
        }
    }
}

/// What came in a frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frame {
    Enq,
    Eot,
    Nak,
    Ack(u8),
    Wack,
    Rvi,
    /// A text block: its data (DLE doubling taken out), whether it ends a
    /// file (ETX), whether it was transparent.
    Text { data: Vec<u8>, last: bool, transparent: bool },
    /// A bid with the station's identification before the ENQ (a
    /// switched line's ID sequence).
    Id(Vec<u8>),
    /// DLE EOT: the other station asks to hang up.
    DisconnectRequest,
    /// Characters that make no frame.
    Garbled,
}

/// The longest identification before an ENQ (GA27-3004: 15).
const MAX_ID: usize = 15;

/// Read one frame, or None when nothing came within `wait`.
pub fn read_frame(line: &mut dyn Line, wait: Duration) -> io::Result<Option<Frame>> {
    let Some(first) = line.next(wait)? else { return Ok(None) };
    let more = |line: &mut dyn Line| -> io::Result<u8> { line.next(ANSWER)?.ok_or_else(|| io::ErrorKind::TimedOut.into()) };
    Ok(Some(match first {
        ENQ => Frame::Enq,
        EOT => Frame::Eot,
        NAK => Frame::Nak,
        DLE => match more(line)? {
            ACK0 => Frame::Ack(0),
            ACK1 => Frame::Ack(1),
            WACK => Frame::Wack,
            RVI => Frame::Rvi,
            EOT => Frame::DisconnectRequest,
            STX => {
                let mut data = Vec::new();
                loop {
                    let c = more(line)?;
                    if c != DLE {
                        if data.len() < MAX_BLOCK {
                            data.push(c);
                        }
                        continue;
                    }
                    match more(line)? {
                        DLE => data.push(DLE),
                        ETB => break Frame::Text { data, last: false, transparent: true },
                        ETX => break Frame::Text { data, last: true, transparent: true },
                        ENQ => break Frame::Garbled,
                        SYN => {}
                        other => {
                            data.push(DLE);
                            data.push(other);
                        }
                    }
                }
            }
            _ => Frame::Garbled,
        },
        STX | SOH => {
            let mut data = Vec::new();
            loop {
                match more(line)? {
                    ETB => break Frame::Text { data, last: false, transparent: false },
                    ETX => break Frame::Text { data, last: true, transparent: false },
                    ENQ => break Frame::Garbled,
                    STX if first == SOH => {}
                    c => {
                        if data.len() < MAX_BLOCK {
                            data.push(c);
                        }
                    }
                }
            }
        }
        other => {
            let mut id = vec![other];
            loop {
                match line.next(ANSWER)? {
                    Some(ENQ) => break Frame::Id(id),
                    Some(c) if id.len() < MAX_ID && !matches!(c, STX | SOH | DLE | EOT | ETX | ETB) => id.push(c),
                    _ => break Frame::Garbled,
                }
            }
        }
    }))
}

/// Why a transfer stopped.
#[derive(Debug, PartialEq, Eq)]
pub enum Failed {
    /// No answer to the bid, or to a block, after the retries.
    NoAnswer,
    /// The other station sent EOT (it gave up), or the connection closed.
    Disconnected,
    /// The other station bid at the same time and wins (we are secondary).
    Contention,
}

impl From<io::Error> for Failed {
    fn from(_: io::Error) -> Failed {
        Failed::Disconnected
    }
}

/// Counts for Show Statistics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub blocks_sent: u64,
    pub naks_received: u64,
    pub enqs_sent: u64,
    pub waks_sent: u64,
    pub enqs_received: u64,
    pub blocks_received: u64,
    pub garbled: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
}

/// One station on a line.
pub struct Station<'a> {
    pub line: &'a mut dyn Line,
    /// The primary station wins when both bid at once.
    pub primary: bool,
    pub counts: Counts,
}

/// A block as sent.
pub fn frame(data: &[u8], last: bool, transparent: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 4);
    if transparent {
        out.extend_from_slice(&[DLE, STX]);
        for &b in data {
            out.push(b);
            if b == DLE {
                out.push(DLE);
            }
        }
        out.extend_from_slice(&[DLE, if last { ETX } else { ETB }]);
    } else {
        out.push(STX);
        out.extend_from_slice(data);
        out.push(if last { ETX } else { ETB });
    }
    out
}

impl Station<'_> {
    /// Bid for the line: ENQ until ACK0.
    pub fn bid(&mut self) -> Result<(), Failed> {
        for _ in 0..BIDS {
            self.line.send(&[ENQ])?;
            self.counts.enqs_sent += 1;
            match read_frame(self.line, ANSWER)? {
                Some(Frame::Ack(0)) => return Ok(()),
                Some(Frame::Enq | Frame::Id(_)) => {
                    self.counts.enqs_received += 1;
                    if !self.primary {
                        return Err(Failed::Contention);
                    }
                }
                Some(Frame::Eot) => return Err(Failed::Disconnected),
                _ => {}
            }
        }
        Err(Failed::NoAnswer)
    }

    /// Send blocks, the last of a file ending in ETX; the line must be
    /// ours (bid).  Ends without EOT.
    pub fn send_blocks(&mut self, blocks: &[Block]) -> Result<(), Failed> {
        let mut want = 1u8;
        for b in blocks {
            let data = &b.data;
            let f = frame(data, b.last, b.transparent);
            let mut tries = 0;
            let mut resend = true;
            loop {
                if resend {
                    self.line.send(&f)?;
                    self.counts.blocks_sent += 1;
                    self.counts.bytes_sent += data.len() as u64;
                }
                match read_frame(self.line, ANSWER)? {
                    Some(Frame::Ack(n)) if n == want => break,
                    Some(Frame::Rvi) => break,
                    Some(Frame::Wack) => {
                        // Wait: ask again with ENQ until the answer comes.
                        self.line.send(&[ENQ])?;
                        self.counts.enqs_sent += 1;
                        resend = false;
                        continue;
                    }
                    Some(Frame::Nak) => {
                        self.counts.naks_received += 1;
                        resend = true;
                    }
                    Some(Frame::Eot) => return Err(Failed::Disconnected),
                    Some(Frame::Ack(_)) => {
                        // The other station still answers the block before:
                        // this one was lost; send it again.
                        resend = true;
                    }
                    None => {
                        // No answer: ask for it again (ENQ).
                        self.line.send(&[ENQ])?;
                        self.counts.enqs_sent += 1;
                        resend = false;
                    }
                    Some(_) => {
                        self.counts.garbled += 1;
                        resend = true;
                    }
                }
                tries += 1;
                if tries > RETRIES {
                    let _ = self.line.send(&[EOT]);
                    return Err(Failed::NoAnswer);
                }
            }
            want ^= 1;
        }
        Ok(())
    }

    /// Give up the line.
    pub fn end(&mut self) -> Result<(), Failed> {
        self.line.send(&[EOT])?;
        Ok(())
    }

    /// Take a transmission the other station bid for (its ENQ already
    /// read): every file it sends, until EOT.
    pub fn receive(&mut self) -> Result<Vec<Received>, Failed> {
        self.line.send(&[DLE, ACK0])?;
        let mut files = Vec::new();
        let mut current = Received::default();
        // The answer to the last good block, sent again on ENQ.
        let mut last_answer = [DLE, ACK0];
        let mut next = 1u8;
        loop {
            match read_frame(self.line, RECEIVE)? {
                None => return Err(Failed::NoAnswer),
                Some(Frame::Eot | Frame::DisconnectRequest) => {
                    if !current.blocks.is_empty() {
                        files.push(std::mem::take(&mut current));
                    }
                    return Ok(files);
                }
                Some(Frame::Enq) => {
                    self.counts.enqs_received += 1;
                    self.line.send(&last_answer)?;
                }
                Some(Frame::Text { data, last, transparent }) => {
                    self.counts.blocks_received += 1;
                    self.counts.bytes_received += data.len() as u64;
                    current.transparent |= transparent;
                    current.blocks.push(data);
                    if last {
                        files.push(std::mem::take(&mut current));
                    }
                    last_answer = [DLE, if next == 1 { ACK1 } else { ACK0 }];
                    next ^= 1;
                    self.line.send(&last_answer)?;
                }
                Some(Frame::Garbled) => {
                    self.counts.garbled += 1;
                    self.line.send(&[NAK])?;
                }
                Some(_) => {
                    self.counts.garbled += 1;
                    self.line.send(&[NAK])?;
                }
            }
        }
    }
}

/// A file received: its blocks as they came.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Received {
    pub blocks: Vec<Vec<u8>>,
    pub transparent: bool,
}

/// The records of non-transparent blocks: split at IRS (and the 2780's
/// ITB), IGS n standing for n - 0x40 blanks (3780 space compression).
/// The component selection (DC1 print, DC2 punch) at a block's start is
/// given back, with the records.
pub fn records(blocks: &[Vec<u8>]) -> (Option<u8>, Vec<Vec<u8>>) {
    let mut out = Vec::new();
    let mut component = None;
    for b in blocks {
        let mut rec = Vec::new();
        let mut i = 0;
        if let Some(&c) = b.first() {
            if c == DC1 || c == DC2 {
                component.get_or_insert(c);
                i = 1;
            }
        }
        while i < b.len() {
            match b[i] {
                IRS | ITB => out.push(std::mem::take(&mut rec)),
                IGS if i + 1 < b.len() => {
                    let n = b[i + 1].saturating_sub(0x40) as usize;
                    rec.extend(std::iter::repeat_n(0x40, n));
                    i += 1;
                }
                ESC if i + 1 < b.len() => i += 1,
                c => rec.push(c),
            }
            i += 1;
        }
        if !rec.is_empty() {
            out.push(rec);
        }
    }
    (component, out)
}

/// A block to send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub data: Vec<u8>,
    /// Ends a file (ETX rather than ETB).
    pub last: bool,
    pub transparent: bool,
}

/// Records packed into blocks of at most `max` bytes, each record ended
/// by IRS; the last block ends the file.
pub fn blocks(records: &[Vec<u8>], max: usize) -> Vec<Block> {
    let mut out = Vec::new();
    let mut cur = Vec::new();
    for r in records {
        if !cur.is_empty() && cur.len() + r.len() + 1 > max {
            out.push(Block { data: std::mem::take(&mut cur), last: false, transparent: false });
        }
        cur.extend_from_slice(r);
        cur.push(IRS);
    }
    out.push(Block { data: cur, last: true, transparent: false });
    out
}

/// Bytes as transparent blocks of at most `max` bytes.
pub fn raw_blocks(data: &[u8], max: usize) -> Vec<Block> {
    let chunks: Vec<&[u8]> = if data.is_empty() { vec![&[][..]] } else { data.chunks(max.max(1)).collect() };
    let n = chunks.len();
    chunks.into_iter().enumerate().map(|(i, c)| Block { data: c.to_vec(), last: i + 1 == n, transparent: true }).collect()
}

/// A record with runs of three or more blanks as IGS and a count (the
/// 3780's space compression; the count is 0x40 + the number of blanks).
pub fn compress(rec: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rec.len());
    let mut i = 0;
    while i < rec.len() {
        let run = rec[i..].iter().take(63).take_while(|&&b| b == 0x40).count();
        if run >= 3 {
            out.push(IGS);
            out.push(0x40 + run as u8);
            i += run;
        } else {
            out.push(rec[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests;
