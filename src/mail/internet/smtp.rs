//! Handing a message to an internet mail provider with SMTP (RFC 5321).
//!
//! A message is out of Drongo's hands once its last line is sent: if the
//! answer to that never comes, nobody can tell whether it went, and
//! `Failure::Unsure` says so, so that it is not sent again in silence.

use super::imap::{self, words};
use std::io::{self, BufRead, Read, Write};

/// The longest line of an answer, and the most lines of one.
const MAX_LINE: u64 = 4096;
const MAX_LINES: usize = 200;

/// The server's answer: its code and words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub code: u16,
    pub text: String,
}

impl Answer {
    pub fn good(&self) -> bool {
        self.code / 100 == 2
    }

    /// Whether it is worth asking again later.
    pub fn for_now(&self) -> bool {
        self.code / 100 == 4
    }
}

/// Why a message did not go, or may not have.
#[derive(Debug)]
pub enum Failure {
    /// It certainly did not go.
    NotSent(imap::Failure),
    /// The server refused it.
    Refused(Answer),
    /// The connection broke when the message was with the server.
    Unsure(io::Error),
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Failure {
        Failure::NotSent(e.into())
    }
}

impl From<imap::Failure> for Failure {
    fn from(f: imap::Failure) -> Failure {
        Failure::NotSent(f)
    }
}

/// What a line's text may not have: the end of the line.
fn safe(s: &str) -> imap::Result<&str> {
    if s.chars().any(|c| c.is_control() || c == '<' || c == '>') { Err(imap::Failure::Confused) } else { Ok(s) }
}

pub struct Client<S: Read + Write> {
    line: io::BufReader<S>,
}

impl<S: Read + Write> Client<S> {
    pub fn new(line: S) -> Client<S> {
        Client { line: io::BufReader::new(line) }
    }

    pub fn line(&self) -> &S {
        self.line.get_ref()
    }

    /// Take the server's greeting.
    pub fn greet(&mut self) -> imap::Result<()> {
        self.expect().map(|_| ())
    }

    /// Say who calls.  The name is none: the server knows where from, and
    /// this one's own is nobody's business.
    pub fn hello(&mut self) -> imap::Result<()> {
        self.ask("EHLO [127.0.0.1]").map(|_| ())
    }

    /// Ask to go on under TLS; the connection to do that on.
    pub fn start_tls(mut self) -> imap::Result<S> {
        self.ask("STARTTLS")?;
        // Anything said already was not under TLS.
        if self.line.buffer().is_empty() { Ok(self.line.into_inner()) } else { Err(imap::Failure::Confused) }
    }

    pub fn log_on(&mut self, name: &str, password: &str) -> imap::Result<()> {
        self.put(&format!("AUTH PLAIN {}\r\n", super::plain(name, password)))?;
        let a = self.answer()?;
        if a.good() { Ok(()) } else { Err(imap::Failure::LogOn(format!("{} {}", a.code, a.text))) }
    }

    /// Offer a message from `from`: what the server says of each address.
    /// Those it takes get the message with `send`.
    pub fn offer(&mut self, from: &str, to: &[String]) -> Result<Vec<Answer>, Failure> {
        self.put(&format!("MAIL FROM:<{}>\r\n", safe(from)?))?;
        let a = self.answer()?;
        if !a.good() {
            return Err(Failure::Refused(a));
        }
        let mut said = Vec::new();
        for t in to {
            self.put(&format!("RCPT TO:<{}>\r\n", safe(t)?))?;
            said.push(self.answer()?);
        }
        Ok(said)
    }

    /// Send the message that was offered.  `last` is called once, when all
    /// but its end is with the server; if it fails, the message does not go.
    pub fn send(&mut self, message: &[u8], last: impl FnOnce() -> io::Result<()>) -> Result<(), Failure> {
        self.put("DATA\r\n")?;
        let a = self.answer()?;
        if a.code != 354 {
            return Err(Failure::Refused(a));
        }
        let s = self.line.get_mut();
        // Every line ends as it should and a dot at the start of one is
        // doubled, so that nothing in the message can pass for its end.
        for l in message.strip_suffix(b"\n").unwrap_or(message).split(|b| *b == b'\n') {
            if l.first() == Some(&b'.') {
                s.write_all(b".")?;
            }
            s.write_all(l.strip_suffix(b"\r").unwrap_or(l))?;
            s.write_all(b"\r\n")?;
        }
        s.flush()?;
        last()?;
        let end = |s: &mut S| s.write_all(b".\r\n").and_then(|()| s.flush());
        end(s).map_err(Failure::Unsure)?;
        match self.answer() {
            Ok(a) if a.good() => Ok(()),
            Ok(a) => Err(Failure::Refused(a)),
            Err(imap::Failure::Line(e)) => Err(Failure::Unsure(e)),
            Err(_) => Err(Failure::Unsure(io::ErrorKind::InvalidData.into())),
        }
    }

    pub fn leave(&mut self) {
        let _ = self.ask("QUIT");
    }

    fn put(&mut self, s: &str) -> io::Result<()> {
        let w = self.line.get_mut();
        w.write_all(s.as_bytes())?;
        w.flush()
    }

    fn ask(&mut self, s: &str) -> imap::Result<Answer> {
        self.put(&format!("{s}\r\n"))?;
        self.expect()
    }

    fn expect(&mut self) -> imap::Result<Answer> {
        let a = self.answer()?;
        if a.good() { Ok(a) } else { Err(imap::Failure::Refused(format!("{} {}", a.code, a.text))) }
    }

    fn answer(&mut self) -> imap::Result<Answer> {
        let mut text = Vec::new();
        for _ in 0..MAX_LINES {
            let mut line = Vec::new();
            (&mut self.line).take(MAX_LINE).read_until(b'\n', &mut line)?;
            if line.is_empty() {
                return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
            }
            let code = line.get(..3).and_then(|c| std::str::from_utf8(c).ok()).and_then(|c| c.parse::<u16>().ok()).filter(|c| (200..600).contains(c)).ok_or(imap::Failure::Confused)?;
            if line.last() != Some(&b'\n') {
                return Err(imap::Failure::Confused);
            }
            text.push(words(line.get(4..).unwrap_or_default()));
            match line.get(3) {
                Some(b'-') => {}
                Some(_) | None => return Ok(Answer { code, text: words(text.join(" ").as_bytes()) }),
            }
        }
        Err(imap::Failure::Confused)
    }
}

#[cfg(test)]
pub mod tests;
