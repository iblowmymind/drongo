//! The transport X.400 runs on: the ISO transport protocol's class 0 in
//! packets over TCP (RFC 1006), which took the place of the X.25 and
//! 802.2 lines of Services 11.2.

use std::io::{Error, ErrorKind, Read, Result, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

const REQUEST: u8 = 0xE0;
const CONFIRM: u8 = 0xD0;
const DATA: u8 = 0xF0;
/// Ends the data that belongs together.
const LAST: u8 = 0x80;

const SIZE: u8 = 0xC0;
const CALLING: u8 = 0xC1;
const CALLED: u8 = 0xC2;
/// The largest packet asked for and sent, as a power of two.
const LARGEST: u8 = 11;
const SMALLEST: u8 = 7;
/// The most data taken at once: more than any checkpoint.
const MAX_DATA: usize = 65 * 1024 * 1024;

pub struct Transport {
    line: TcpStream,
    /// The most data in one packet.
    piece: usize,
}

fn malformed() -> Error {
    ErrorKind::InvalidData.into()
}

fn parameter(code: u8, value: &[u8]) -> Vec<u8> {
    [&[code, value.len() as u8], value].concat()
}

struct Opening {
    /// The number the sender knows the connection by.
    from: [u8; 2],
    size: Option<u8>,
    called: Vec<u8>,
}

fn read_opening(b: &[u8]) -> Option<Opening> {
    let mut o = Opening { from: b.get(4..6)?.try_into().ok()?, size: None, called: Vec::new() };
    let mut rest = b.get(7..)?;
    while let [code, n, more @ ..] = rest {
        let (value, after) = more.split_at_checked((*n).into())?;
        match *code {
            SIZE => o.size = value.first().copied(),
            CALLED => o.called = value.to_vec(),
            _ => {}
        }
        rest = after;
    }
    Some(o)
}

fn piece(size: Option<u8>) -> usize {
    (1 << size.unwrap_or(LARGEST).clamp(SMALLEST, LARGEST)) - 3
}

impl Transport {
    pub fn connect(line: TcpStream, calling: &[u8], called: &[u8], wait: Duration) -> Result<Transport> {
        let mut t = Transport { line, piece: piece(None) };
        let mut request = vec![0, 0, 0, 1, 0];
        for (code, value) in [(CALLING, calling), (CALLED, called), (SIZE, &[LARGEST][..])] {
            if !value.is_empty() {
                request.extend(parameter(code, value));
            }
        }
        t.write(REQUEST, &request, &[])?;
        let answer = t.packet(Instant::now() + wait)?;
        if answer.get(1).ok_or_else(malformed)? & 0xF0 != CONFIRM {
            return Err(ErrorKind::ConnectionRefused.into());
        }
        t.piece = piece(read_opening(&answer).ok_or_else(malformed)?.size);
        Ok(t)
    }

    /// Answer who connected on `line`: the connection and the selector it
    /// is for.
    pub fn answer(line: TcpStream, wait: Duration) -> Result<(Transport, Vec<u8>)> {
        let mut t = Transport { line, piece: piece(None) };
        let request = t.packet(Instant::now() + wait)?;
        if request.get(1).ok_or_else(malformed)? & 0xF0 != REQUEST {
            return Err(malformed());
        }
        let o = read_opening(&request).ok_or_else(malformed)?;
        t.piece = piece(o.size);
        let mut confirm = vec![o.from[0], o.from[1], 0, 1, 0];
        confirm.extend(parameter(SIZE, &[o.size.unwrap_or(LARGEST).clamp(SMALLEST, LARGEST)]));
        confirm.extend(parameter(CALLED, &o.called));
        t.write(CONFIRM, &confirm, &[])?;
        Ok((t, o.called))
    }

    fn write(&mut self, kind: u8, header: &[u8], data: &[u8]) -> Result<()> {
        let mut out = vec![3, 0];
        let length = 4 + 2 + header.len() + data.len();
        out.extend(u16::try_from(length).map_err(|_| malformed())?.to_be_bytes());
        out.extend([header.len() as u8 + 1, kind]);
        out.extend(header);
        out.extend(data);
        self.line.write_all(&out)
    }

    fn fill(&mut self, b: &mut [u8], until: Instant) -> Result<()> {
        let mut done = 0;
        while done < b.len() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(ErrorKind::TimedOut.into());
            }
            self.line.set_read_timeout(Some(left))?;
            match self.line.read(&mut b[done..]) {
                Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                Ok(n) => done += n,
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Err(ErrorKind::TimedOut.into()),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// The next packet, from its header's length on.
    fn packet(&mut self, until: Instant) -> Result<Vec<u8>> {
        let mut head = [0; 4];
        self.fill(&mut head, until)?;
        let length = usize::from(u16::from_be_bytes([head[2], head[3]]));
        if head[0] != 3 || length < 6 {
            return Err(malformed());
        }
        let mut b = vec![0; length - 4];
        self.fill(&mut b, until)?;
        Ok(b)
    }

    pub fn send(&mut self, data: &[u8]) -> Result<()> {
        let mut pieces = data.chunks(self.piece).peekable();
        while let Some(p) = pieces.next() {
            let last = if pieces.peek().is_none() { LAST } else { 0 };
            self.write(DATA, &[last], p)?;
        }
        Ok(())
    }

    /// The next data that belongs together, by `until`.
    pub fn receive(&mut self, until: Instant) -> Result<Vec<u8>> {
        let mut data = Vec::new();
        loop {
            let b = self.packet(until)?;
            match b.as_slice() {
                [2, DATA, end, more @ ..] => {
                    data.extend_from_slice(more);
                    if data.len() > MAX_DATA {
                        return Err(malformed());
                    }
                    if end & LAST != 0 {
                        return Ok(data);
                    }
                }
                _ => return Err(ErrorKind::ConnectionAborted.into()),
            }
        }
    }
}
