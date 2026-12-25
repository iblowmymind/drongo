//! Requests to a server: plain HTTP/1.1 with bodies held whole, over a
//! connection kept open between them.  Every answer is bounded, so a
//! misbehaving server cannot fill memory.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// The longest answer taken.
const MAX_BODY: usize = 32 * 1024 * 1024;
/// The longest header line, and the most header lines.
const MAX_LINE: usize = 8 * 1024;
const MAX_HEADERS: usize = 64;
/// How long to wait to connect, and to send.
const CONNECT: Duration = Duration::from_secs(4);
const SEND: Duration = Duration::from_secs(30);

/// Why there is no answer.
#[derive(Debug)]
pub enum Problem {
    Io(io::Error),
    /// The address names no host.
    NoHost,
    Closed,
    /// What came is not an HTTP/1 answer, or not a whole one.
    NotHttp,
    TooLong,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Problem::Io(e) => e.fmt(f),
            Problem::NoHost => f.write_str("the address names no host"),
            Problem::Closed => f.write_str("the server closed the connection"),
            Problem::NotHttp => f.write_str("not an HTTP/1 answer"),
            Problem::TooLong => f.write_str("the answer is too long"),
        }
    }
}

impl From<io::Error> for Problem {
    fn from(e: io::Error) -> Problem {
        Problem::Io(e)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
    /// Header names in lower case.
    pub headers: Vec<(String, String)>,
}

impl Answer {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// What the cookie `name` is set to, if it is; empty when it is taken
    /// away.
    pub fn cookie(&self, name: &str) -> Option<&str> {
        let set = self.headers.iter().filter(|(n, _)| n == "set-cookie").filter_map(|(_, v)| v.split(';').next()?.split_once('='));
        set.filter(|(n, _)| n.trim() == name).last().map(|(_, v)| v.trim())
    }

    fn closes(&self) -> bool {
        self.header("connection").is_some_and(|v| v.eq_ignore_ascii_case("close"))
    }
}

/// A connection to one server, opened when it is needed.
#[derive(Default)]
pub struct Connection {
    open: Option<(BufReader<TcpStream>, TcpStream)>,
}

impl Connection {
    /// POST a JSON body to `path` at `address`, trying once more on a fresh
    /// connection if a kept one was closed under us.  A request that only
    /// takes long is not sent again, as the server would do it twice, and
    /// its connection is not used again: a late answer would be taken for
    /// the next one.
    pub fn post(&mut self, address: &str, path: &str, headers: &[(&str, &str)], body: &[u8], wait: Duration) -> Result<Answer, Problem> {
        let mut request = format!("POST {path} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n", body.len());
        for (n, v) in headers {
            request.push_str(&format!("{n}: {v}\r\n"));
        }
        request.push_str("\r\n");
        let kept = self.open.is_some();
        let answer = match self.exchange(address, request.as_bytes(), body, wait) {
            Err(Problem::Io(e)) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => Err(Problem::Io(e)),
            Err(Problem::Io(_) | Problem::Closed) if kept => {
                self.open = None;
                self.exchange(address, request.as_bytes(), body, wait)
            }
            other => other,
        };
        if answer.as_ref().map_or(true, Answer::closes) {
            self.open = None;
        }
        answer
    }

    fn exchange(&mut self, address: &str, head: &[u8], body: &[u8], wait: Duration) -> Result<Answer, Problem> {
        let (r, w) = match &mut self.open {
            Some(open) => open,
            none => none.insert(connect(address)?),
        };
        w.set_read_timeout(Some(wait))?;
        w.write_all(head)?;
        w.write_all(body)?;
        w.flush()?;
        read(r)
    }
}

fn connect(address: &str) -> Result<(BufReader<TcpStream>, TcpStream), Problem> {
    let mut last = Problem::NoHost;
    for a in address.to_socket_addrs()? {
        match TcpStream::connect_timeout(&a, CONNECT) {
            Ok(s) => {
                s.set_write_timeout(Some(SEND))?;
                s.set_nodelay(true)?;
                let w = s.try_clone()?;
                return Ok((BufReader::new(s), w));
            }
            Err(e) => last = Problem::Io(e),
        }
    }
    Err(last)
}

fn line(r: &mut impl BufRead) -> Result<String, Problem> {
    let mut buf = Vec::new();
    if r.by_ref().take(MAX_LINE as u64 + 1).read_until(b'\n', &mut buf)? == 0 {
        return Err(Problem::Closed);
    }
    if buf.len() > MAX_LINE {
        return Err(Problem::TooLong);
    }
    Ok(String::from_utf8_lossy(&buf).trim_end().to_string())
}

/// Read one answer: status line, headers, a body by Content-Length or
/// chunks.
fn read(r: &mut impl BufRead) -> Result<Answer, Problem> {
    let first = line(r)?;
    let status = first.strip_prefix("HTTP/1.").and_then(|l| l.split_whitespace().nth(1)?.parse().ok()).ok_or(Problem::NotHttp)?;
    let mut answer = Answer { status, body: Vec::new(), headers: Vec::new() };
    loop {
        let h = line(r)?;
        if h.is_empty() {
            break;
        }
        if answer.headers.len() == MAX_HEADERS {
            return Err(Problem::TooLong);
        }
        let Some((name, value)) = h.split_once(':') else { continue };
        answer.headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
    }
    if answer.header("transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked")) {
        loop {
            let size = line(r)?;
            let size = usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16).map_err(|_| Problem::NotHttp)?;
            if size == 0 {
                // Trailers, up to the blank line.
                while !line(r)?.is_empty() {}
                break;
            }
            take(r, size, &mut answer.body)?;
            line(r)?;
        }
    } else if let Some(length) = answer.header("content-length") {
        let length = length.parse().map_err(|_| Problem::NotHttp)?;
        take(r, length, &mut answer.body)?;
    }
    Ok(answer)
}

/// Read `n` more bytes of a body.
fn take(r: &mut impl BufRead, n: usize, body: &mut Vec<u8>) -> Result<(), Problem> {
    if n > MAX_BODY.saturating_sub(body.len()) {
        return Err(Problem::TooLong);
    }
    match r.take(n as u64).read_to_end(body)? {
        got if got == n => Ok(()),
        _ => Err(Problem::Closed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn answer(text: String) -> Result<Answer, Problem> {
        read(&mut Cursor::new(text.into_bytes()))
    }

    #[test]
    fn an_answer_is_read_by_content_length_or_by_chunks() {
        let got = answer("HTTP/1.1 200 OK\r\nContent-Length: 5\r\nSet-Cookie: a=1; HttpOnly\r\n\r\nhello".into()).unwrap();
        assert_eq!((got.status, got.body.as_slice(), got.closes()), (200, &b"hello"[..], false));
        assert_eq!((got.cookie("a"), got.cookie("b")), (Some("1"), None));
        let got = answer("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n3\r\nabc\r\n2;x\r\nde\r\n0\r\n\r\n".into()).unwrap();
        assert_eq!((got.body.as_slice(), got.closes()), (&b"abcde"[..], true));
    }

    #[test]
    fn an_answer_too_long_or_malformed_is_refused_not_read() {
        assert!(matches!(answer(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", MAX_BODY + 1)), Err(Problem::TooLong)));
        assert!(matches!(answer("SSH-2.0-OpenSSH\r\n\r\n".into()), Err(Problem::NotHttp)));
        assert!(matches!(answer(format!("HTTP/1.1 200 OK\r\nX: {}\r\n\r\n", "a".repeat(MAX_LINE + 10))), Err(Problem::TooLong)));
        assert!(matches!(answer(format!("HTTP/1.1 200 OK\r\n{}\r\n", "X: y\r\n".repeat(MAX_HEADERS + 2))), Err(Problem::TooLong)));
        assert!(matches!(answer("HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhel".into()), Err(Problem::Closed)));
    }
}
