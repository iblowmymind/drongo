//! A call between two gateways, on a link (Services 11.2 `MGWStreamImpl`).
//! The caller says its number and what it can do, and the answerer whether
//! it takes the call.  Then come messages, each a run of packets, which
//! the answerer says it took or refused.  A packet of a message is a word
//! and up to 566 bytes; the word is 1 on the last one of the call, else 0.

use super::link::Link;
use std::io::{Error, ErrorKind, Result};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// The most bytes of a message in one packet.
const PIECE: usize = 566;
/// How long the other end may take to answer or go on.
const WAIT: Duration = Duration::from_secs(120);
/// How long the caller tries to set up the link.
const DIAL_WAIT: Duration = Duration::from_secs(60);

/// What a caller's first packet begins with; the digits of its number
/// follow, a word each.  An older gateway sends the digits alone.
const HELLO: [u8; 4] = [3, 1, 0x81, 0];
/// The second packet, as Services 11.2 sends it: a message in the old form
/// for nobody, with an empty envelope.  An older gateway, which knows no
/// greeting, takes it, and so shows itself; a new one passes over it.
const PROBE: [u16; 32] = [1, 0, 4, 0, 0, 8, 2, 0, 2, 0, 2, 0, 0, 0, 0, 1, 5, 0, 0, 0, 0, 0, 0, 2, 2, 0, 0, 0, 3, 2, 0, 0];

/// The answers are three bytes, the last of them what is answered.
const fn answer(what: u8) -> [u8; 3] {
    [0, 1, what]
}

/// To a call: taken by a Mail Service of this kind, by an older one, or
/// refused.
const NEW: u8 = 4;
const OLD: u8 = 1;
/// To a message, and to a call.
const TAKEN: u8 = 1;
const REFUSED: u8 = 2;

/// What became of a message sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Taken,
    Refused,
}

/// How the two gateways of a call write their messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// As Services 11.2.
    New,
    /// As Services 11.0 and before.
    Old,
}

pub struct Call {
    link: Link,
    form: Form,
}

fn hung_up() -> Error {
    ErrorKind::ConnectionAborted.into()
}

impl Call {
    /// Call the gateway at the other end of `line`, as the one with the
    /// number `own`.
    pub fn place(line: TcpStream, own: &str) -> Result<Call> {
        let mut call = Call { link: Link::call(line, DIAL_WAIT)?, form: Form::New };
        let digits = own.bytes().filter(u8::is_ascii_digit).take(PIECE / 2).flat_map(|d| [0, d - b'0']);
        call.link.send(&HELLO.into_iter().chain(digits).collect::<Vec<_>>())?;
        call.link.send(&PROBE.map(u16::to_be_bytes).concat())?;
        match call.packet()?.as_slice() {
            [_, _, NEW] => {}
            [_, _, OLD] => call.form = Form::Old,
            [_, _, REFUSED] => return Err(ErrorKind::ConnectionRefused.into()),
            _ => return Err(ErrorKind::InvalidData.into()),
        }
        call.link.send(&[])?;
        Ok(call)
    }

    /// A line on which calls are answered.
    pub fn answering(line: TcpStream) -> Result<Call> {
        Link::answering(line).map(|link| Call { link, form: Form::New })
    }

    /// Answer the call that comes by `until`, if one does.
    pub fn answer(&mut self, until: Instant) -> Result<bool> {
        if !self.link.answer(until)? {
            return Ok(false);
        }
        // An older gateway goes on with its messages at once.
        if !self.packet()?.starts_with(&HELLO) {
            self.form = Form::Old;
            return Ok(true);
        }
        self.form = Form::New;
        self.packet()?;
        self.link.send(&answer(NEW))?;
        self.packet()?;
        Ok(true)
    }

    pub fn form(&self) -> Form {
        self.form
    }

    fn packet(&mut self) -> Result<Vec<u8>> {
        self.link.receive(WAIT)?.ok_or_else(hung_up)
    }

    /// Begin a message, the last of the call or not.
    pub fn message(&mut self, last: bool) -> Sending<'_> {
        Sending { call: self, piece: Vec::new(), last, refused: false }
    }

    /// The next packet of a message, as `message::read` asks for them;
    /// None where the call ends instead.
    pub fn piece(&mut self) -> Result<Option<Piece>> {
        let Some(mut packet) = self.link.receive(WAIT)? else { return Ok(None) };
        if packet.len() < 2 {
            return Err(ErrorKind::InvalidData.into());
        }
        let bytes = packet.split_off(2);
        Ok(Some(Piece { bytes, last: packet != [0, 0] }))
    }

    /// Tell the caller what became of its message, and pass over what it
    /// still sent of one that is refused.  Services 11.0 hangs up on that.
    pub fn tell(&mut self, verdict: Verdict) -> Result<()> {
        self.link.send(&answer(match verdict {
            Verdict::Taken => TAKEN,
            Verdict::Refused => REFUSED,
        }))?;
        while self.link.receive(WAIT)?.is_some_and(|p| p.len() >= 2) {}
        Ok(())
    }

    pub fn close(self) {
        self.link.close();
    }

    /// End this call and keep the line for the next.
    pub fn hang_up(&mut self) -> Result<()> {
        self.link.hang_up()
    }
}

/// Part of a message as a packet brings it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub bytes: Vec<u8>,
    /// No more come in this call.
    pub last: bool,
}

impl Piece {
    /// Whether the message goes on with another packet even where its
    /// bytes end here: a full one never ends a message.
    pub fn is_full(&self) -> bool {
        self.bytes.len() == PIECE
    }
}

/// A message on its way.
pub struct Sending<'a> {
    call: &'a mut Call,
    piece: Vec<u8>,
    last: bool,
    /// The other end refused it before its end: the rest isn't sent.
    refused: bool,
}

impl Sending<'_> {
    pub fn write(&mut self, mut bytes: &[u8]) -> Result<()> {
        while !bytes.is_empty() && !self.refused {
            if self.piece.len() == PIECE {
                let piece = std::mem::take(&mut self.piece);
                self.flush(&piece, false)?;
            }
            let (now, rest) = bytes.split_at(bytes.len().min(PIECE - self.piece.len()));
            self.piece.extend_from_slice(now);
            bytes = rest;
        }
        Ok(())
    }

    fn flush(&mut self, piece: &[u8], last: bool) -> Result<()> {
        self.call.link.send(&[&[0, u8::from(last)], piece].concat())?;
        self.refused = self.call.link.first_received() == Some(&answer(REFUSED));
        Ok(())
    }

    /// Send the rest, and what the other end says to the message.
    pub fn finish(mut self) -> Result<Verdict> {
        if !self.refused {
            // A full packet would leave the reader waiting for another.
            let piece = std::mem::take(&mut self.piece);
            let (first, rest) = if piece.len() == PIECE { piece.split_at(PIECE - 2) } else { (&[][..], &piece[..]) };
            if !first.is_empty() {
                self.flush(first, false)?;
            }
            self.flush(rest, self.last)?;
        }
        let verdict = match self.call.packet()?.as_slice() {
            [_, _, TAKEN] => Verdict::Taken,
            [_, _, REFUSED] => Verdict::Refused,
            _ => return Err(ErrorKind::InvalidData.into()),
        };
        self.call.link.send(&[])?;
        Ok(verdict)
    }
}

#[cfg(test)]
mod tests;
