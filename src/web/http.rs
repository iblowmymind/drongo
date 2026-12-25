//! HTTP/1.1 as the management API and the web pages need it: a bounded
//! head, a body of known length read by whoever answers, keep-alive, and
//! answers held whole or streamed.

use std::borrow::Cow;
use std::io::{self, BufRead, Read, Write};
use std::net::IpAddr;

/// The most a request line and its headers may take.
pub const MAX_HEAD: usize = 16 * 1024;
/// The most of a body nobody read that is read past, to keep the
/// connection.
const MAX_SKIPPED: u64 = 64 * 1024;

/// A request up to its body.
#[derive(Debug, PartialEq, Eq)]
pub struct Head {
    pub method: String,
    /// The path as it was sent, with its query.
    pub path: String,
    /// Header names in lower case.
    pub headers: Vec<(String, String)>,
    /// How many bytes the body has.
    pub length: u64,
}

impl Head {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// Whether the client wants the connection closed after this.
    pub fn closes(&self) -> bool {
        self.header("connection").is_some_and(|v| v.eq_ignore_ascii_case("close"))
    }

    /// The cookie `name`, if it was sent.
    pub fn cookie(&self, name: &str) -> Option<&str> {
        self.header("cookie")?.split(';').filter_map(|c| c.trim().split_once('=')).find(|(n, _)| *n == name).map(|(_, v)| v)
    }

    /// Whether a page of another site or port sent this.  Browsers name
    /// the page's origin with every request that may change something;
    /// other programs do not.
    pub fn is_foreign(&self) -> bool {
        match self.header("origin") {
            Some(origin) => origin.split_once("://").map(|(_, host)| host).is_none_or(|h| !self.header("host").is_some_and(|own| own.eq_ignore_ascii_case(h))),
            None => false,
        }
    }

    /// Whether the browser reached this through TLS, which a proxy in
    /// front ends.
    pub fn is_encrypted(&self) -> bool {
        self.header("origin").is_some_and(|o| o.starts_with("https://"))
    }
}

/// A request, whose body is read by whoever answers it.
pub struct Request<'a> {
    pub head: Head,
    /// The computer it is from.
    pub from: IpAddr,
    body: io::Take<&'a mut dyn BufRead>,
}

impl<'a> Request<'a> {
    pub fn new(head: Head, from: IpAddr, r: &'a mut dyn BufRead) -> Request<'a> {
        let body = r.take(head.length);
        Request { head, from, body }
    }

    /// The whole body, when it is no longer than `most`.
    pub fn whole(&mut self, most: usize) -> io::Result<Result<Vec<u8>, Bad>> {
        if self.head.length > most as u64 {
            return Ok(Err(Bad::BodyTooLarge));
        }
        let mut body = vec![0; self.head.length as usize];
        self.body.read_exact(&mut body)?;
        Ok(Ok(body))
    }

    /// The body, to be read piece by piece; `head.length` says how much.
    pub fn body(&mut self) -> &mut (impl BufRead + use<'a>) {
        &mut self.body
    }

    /// Read past what is left of the body; false when it is too much.
    pub fn finish(mut self) -> io::Result<bool> {
        if self.body.limit() > MAX_SKIPPED {
            return Ok(false);
        }
        io::copy(&mut self.body, &mut io::sink())?;
        Ok(true)
    }
}

/// Why a request could not be read; each has its status line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bad {
    Malformed,
    HeadTooLarge,
    BodyTooLarge,
    /// No Content-Length on a body (chunked bodies are not taken).
    LengthRequired,
}

impl Bad {
    pub fn status(self) -> Status {
        match self {
            Bad::Malformed => Status(400, "Bad Request"),
            Bad::HeadTooLarge => Status(431, "Request Header Fields Too Large"),
            Bad::BodyTooLarge => Status(413, "Content Too Large"),
            Bad::LengthRequired => Status(411, "Length Required"),
        }
    }
}

/// Read one request's head; None when the client closed the connection
/// first.
pub fn read(r: &mut impl BufRead) -> io::Result<Result<Option<Head>, Bad>> {
    let mut head = Vec::new();
    loop {
        let mut line = Vec::new();
        let n = r.by_ref().take((MAX_HEAD + 1 - head.len().min(MAX_HEAD)) as u64).read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(if head.is_empty() { Ok(None) } else { Err(Bad::Malformed) });
        }
        head.extend_from_slice(&line);
        if head.len() > MAX_HEAD {
            return Ok(Err(Bad::HeadTooLarge));
        }
        if !line.ends_with(b"\n") {
            return Ok(Err(Bad::Malformed));
        }
        if line == b"\r\n" || line == b"\n" {
            if head.len() == line.len() {
                // Blank lines before a request are allowed.
                head.clear();
                continue;
            }
            break;
        }
    }
    Ok(parse(&head).map(Some))
}

fn parse(head: &[u8]) -> Result<Head, Bad> {
    let mut lines = std::str::from_utf8(head).map_err(|_| Bad::Malformed)?.lines();
    let mut first = lines.next().unwrap_or("").split(' ');
    let (Some(method), Some(path), Some(version), None) = (first.next(), first.next(), first.next(), first.next()) else { return Err(Bad::Malformed) };
    if !version.starts_with("HTTP/1.") || method.is_empty() || !path.starts_with('/') {
        return Err(Bad::Malformed);
    }
    let mut headers = Vec::new();
    for l in lines.filter(|l| !l.is_empty()) {
        let (n, v) = l.split_once(':').filter(|(n, _)| !n.is_empty() && !n.contains(' ')).ok_or(Bad::Malformed)?;
        headers.push((n.to_ascii_lowercase(), v.trim().to_string()));
    }
    let mut head = Head { method: method.to_string(), path: path.to_string(), headers, length: 0 };
    if head.header("transfer-encoding").is_some() {
        return Err(Bad::LengthRequired);
    }
    if let Some(v) = head.header("content-length") {
        head.length = v.parse().map_err(|_| Bad::Malformed)?;
    }
    Ok(head)
}

/// A status line's number and words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status(pub u16, pub &'static str);

impl Status {
    pub const OK: Status = Status(200, "OK");
    pub const NO_CONTENT: Status = Status(204, "No Content");
    pub const NOT_MODIFIED: Status = Status(304, "Not Modified");
    pub const UNAUTHORIZED: Status = Status(401, "Unauthorized");
    pub const FORBIDDEN: Status = Status(403, "Forbidden");
    pub const NOT_FOUND: Status = Status(404, "Not Found");
    pub const NOT_ALLOWED: Status = Status(405, "Method Not Allowed");
    pub const TOO_MANY: Status = Status(429, "Too Many Requests");
    pub const BAD_GATEWAY: Status = Status(502, "Bad Gateway");
    pub const UNAVAILABLE: Status = Status(503, "Service Unavailable");
}

/// What an answer carries.
pub enum Body {
    Whole(Cow<'static, [u8]>),
    /// So many bytes, sent as they are read.
    Stream(Box<dyn Read>, u64),
    /// Bytes sent as they are read, however many, in chunks.
    Endless(Box<dyn Read>),
}

pub struct Answer {
    pub status: Status,
    pub headers: Vec<(&'static str, Cow<'static, str>)>,
    pub body: Body,
}

impl Answer {
    pub fn new(status: Status, kind: &'static str, body: impl Into<Cow<'static, [u8]>>) -> Answer {
        Answer { status, headers: vec![("Content-Type", kind.into())], body: Body::Whole(body.into()) }
    }

    pub fn json(status: Status, body: &serde_json::Value) -> Answer {
        Answer::new(status, "application/json", body.to_string().into_bytes()).with("Cache-Control", "no-store")
    }

    /// Nothing but a status.
    pub fn empty(status: Status) -> Answer {
        Answer { status, headers: Vec::new(), body: Body::Whole(Cow::Borrowed(&[])) }
    }

    /// Why there is no other answer, as `{"message"}`.
    pub fn refusal(status: Status, why: &str) -> Answer {
        Answer::json(status, &serde_json::json!({ "message": why }))
    }

    pub fn with(mut self, name: &'static str, value: impl Into<Cow<'static, str>>) -> Answer {
        self.headers.push((name, value.into()));
        self
    }

    /// Send it; `bare` for HEAD, which wants no body.
    pub fn send(self, w: &mut impl Write, close: bool, bare: bool) -> io::Result<()> {
        let mut head = format!("HTTP/1.1 {} {}\r\nX-Content-Type-Options: nosniff\r\nConnection: {}\r\n", self.status.0, self.status.1, if close { "close" } else { "keep-alive" });
        for (n, v) in &self.headers {
            // A value can't end its line and begin another.
            head.push_str(&format!("{n}: {}\r\n", v.replace(['\r', '\n'], " ")));
        }
        match &self.body {
            // These two never have a body, nor say how long it is.
            _ if matches!(self.status, Status::NO_CONTENT | Status::NOT_MODIFIED) => {}
            Body::Whole(b) => head.push_str(&format!("Content-Length: {}\r\n", b.len())),
            Body::Stream(_, n) => head.push_str(&format!("Content-Length: {n}\r\n")),
            Body::Endless(_) => head.push_str("Transfer-Encoding: chunked\r\n"),
        }
        head.push_str("\r\n");
        w.write_all(head.as_bytes())?;
        if !bare {
            send_body(w, self.body)?;
        }
        w.flush()
    }
}

fn send_body(w: &mut impl Write, body: Body) -> io::Result<()> {
    match body {
        Body::Whole(b) => w.write_all(&b),
        Body::Stream(r, n) => match io::copy(&mut r.take(n), w)? {
            sent if sent == n => Ok(()),
            // Only closing the connection tells the client it is not all.
            _ => Err(io::ErrorKind::UnexpectedEof.into()),
        },
        Body::Endless(mut r) => {
            let mut piece = vec![0; 64 * 1024];
            loop {
                let n = r.read(&mut piece)?;
                write!(w, "{n:x}\r\n")?;
                w.write_all(piece.get(..n).unwrap_or_default())?;
                w.write_all(b"\r\n")?;
                if n == 0 {
                    return Ok(());
                }
            }
        }
    }
}
