//! Just enough HTTP/1.1 for the management API: bounded requests with a
//! Content-Length body, keep-alive, and JSON answers.

use std::io::{self, BufRead, Read, Write};

/// The most a request line and its headers may take.
pub const MAX_HEAD: usize = 16 * 1024;
/// The most a body may take.
/// The largest request body: a call carrying a file of the largest size
/// the API takes (`methods::more::MAX_PAYLOAD`), in base64, and its
/// other parameters.
pub const MAX_BODY: usize = super::methods::more::MAX_PAYLOAD.div_ceil(3) * 4 + 64 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub path: String,
    /// Header names in lower case.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// Whether the client wants the connection closed after this.
    pub fn closes(&self) -> bool {
        self.header("connection").is_some_and(|v| v.eq_ignore_ascii_case("close"))
    }

    /// The bearer token, if one was given.
    pub fn bearer(&self) -> Option<&str> {
        let v = self.header("authorization")?;
        let (kind, token) = v.split_once(' ')?;
        kind.eq_ignore_ascii_case("bearer").then(|| token.trim())
    }
}

/// Why a request could not be read; each has its status line.
#[derive(Debug, PartialEq, Eq)]
pub enum Bad {
    Malformed,
    HeadTooLarge,
    BodyTooLarge,
    /// No Content-Length on a body (chunked bodies are not taken).
    LengthRequired,
}

impl Bad {
    pub fn status(&self) -> (u16, &'static str) {
        match self {
            Bad::Malformed => (400, "Bad Request"),
            Bad::HeadTooLarge => (431, "Request Header Fields Too Large"),
            Bad::BodyTooLarge => (413, "Content Too Large"),
            Bad::LengthRequired => (411, "Length Required"),
        }
    }
}

/// Read one request; None when the client closed the connection first.
pub fn read(r: &mut impl BufRead) -> io::Result<Result<Option<Request>, Bad>> {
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
    let Ok(text) = std::str::from_utf8(&head) else { return Ok(Err(Bad::Malformed)) };
    let mut lines = text.lines();
    let mut first = lines.next().unwrap_or("").split(' ');
    let (Some(method), Some(path), Some(version), None) = (first.next(), first.next(), first.next(), first.next()) else { return Ok(Err(Bad::Malformed)) };
    if !version.starts_with("HTTP/1.") || method.is_empty() || !path.starts_with('/') {
        return Ok(Err(Bad::Malformed));
    }
    let mut headers = Vec::new();
    for l in lines.filter(|l| !l.is_empty()) {
        let Some((n, v)) = l.split_once(':') else { return Ok(Err(Bad::Malformed)) };
        if n.is_empty() || n.contains(' ') {
            return Ok(Err(Bad::Malformed));
        }
        headers.push((n.to_ascii_lowercase(), v.trim().to_string()));
    }
    let mut req = Request { method: method.to_string(), path: path.to_string(), headers, body: Vec::new() };
    if req.header("transfer-encoding").is_some() {
        return Ok(Err(Bad::LengthRequired));
    }
    let length = match req.header("content-length") {
        None => 0,
        Some(v) => match v.parse::<usize>() {
            Ok(n) if n > MAX_BODY => return Ok(Err(Bad::BodyTooLarge)),
            Ok(n) => n,
            Err(_) => return Ok(Err(Bad::Malformed)),
        },
    };
    req.body = vec![0; length];
    r.read_exact(&mut req.body)?;
    Ok(Ok(Some(req)))
}

/// Write a JSON answer.
pub fn respond(w: &mut impl Write, status: (u16, &str), body: &str, close: bool, extra: &[(&str, &str)]) -> io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: {}\r\n",
        status.0,
        status.1,
        body.len(),
        if close { "close" } else { "keep-alive" }
    );
    for (n, v) in extra {
        head.push_str(&format!("{n}: {v}\r\n"));
    }
    head.push_str("\r\n");
    w.write_all(head.as_bytes())?;
    w.write_all(body.as_bytes())?;
    w.flush()
}
