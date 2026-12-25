//! A Drongo server's management API, as a client: JSON-RPC 2.0 over
//! plain HTTP/1.1 (`POST /rpc` with a bearer token), one call or a batch.
//!
//! The API speaks plain HTTP on purpose (see `drongo::api`): reach a
//! server on the loopback interface, or through a TLS proxy.  Every
//! answer is bounded, so a misbehaving server cannot fill memory.

use serde_json::{json, Value};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// The longest answer taken from a server.
const MAX_BODY: usize = 32 * 1024 * 1024;
/// The longest header line, and the most header lines.
const MAX_LINE: usize = 8 * 1024;
const MAX_HEADERS: usize = 64;
/// How long to wait to connect, for an answer, and for the answer to a
/// request that stores or copies files, however many.
const CONNECT: Duration = Duration::from_secs(4);
const ANSWER: Duration = Duration::from_secs(30);
const FILES: Duration = Duration::from_secs(600);

/// How long to wait for the answer to a call.
fn patience(method: &str) -> Duration {
    if method.starts_with("fs.file.") { FILES } else { ANSWER }
}

/// Where a server is and the token to call it with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    /// `host:port`, as the server's Management Address.
    pub address: String,
    /// The management token's secret (`drongo-…`).
    pub token: String,
}

impl Endpoint {
    /// Whether the server is on this computer, by its address: it is the
    /// same files both see.
    pub fn is_here(&self) -> bool {
        ["localhost:", "127.", "[::1]"].iter().any(|h| self.address.starts_with(h))
    }
}

/// Why a call did not come back with a result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// No connection to the server.
    Unreachable(String),
    /// The server does not know the token.
    Unauthorized,
    /// The answer was not JSON-RPC.
    Protocol(String),
    /// The server answered the call with a JSON-RPC error.
    Fault(Fault),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Unreachable(why) => f.write_str(&t!("client-unreachable", why = why)),
            Error::Unauthorized => f.write_str(&t!("client-unauthorized")),
            Error::Protocol(why) => f.write_str(&t!("client-not-understood", why = why)),
            Error::Fault(fault) => f.write_str(&fault.message),
        }
    }
}

/// A JSON-RPC error, by kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub kind: FaultKind,
    pub message: String,
    /// The parameter at fault, when the server names one (`data.field`).
    pub field: Option<String>,
}

/// The JSON-RPC error codes Drongo answers with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultKind {
    Parse,
    InvalidRequest,
    NoMethod,
    InvalidParams,
    /// The token's scope does not cover the method.
    Forbidden,
    Unauthorized,
    /// The server has not been through genesis yet: it answers only
    /// `genesis.*`.
    NotSetUp,
    /// The server refused or failed what was asked.
    Refused,
    Other(i64),
}

impl FaultKind {
    pub fn from_code(code: i64) -> FaultKind {
        match code {
            -32700 => FaultKind::Parse,
            -32600 => FaultKind::InvalidRequest,
            -32601 => FaultKind::NoMethod,
            -32602 => FaultKind::InvalidParams,
            -32003 => FaultKind::Forbidden,
            -32001 => FaultKind::Unauthorized,
            -32004 => FaultKind::NotSetUp,
            -32000 => FaultKind::Refused,
            other => FaultKind::Other(other),
        }
    }
}

/// One JSON-RPC response's result, or its error.
fn result_of(r: &Value) -> Result<Value, Error> {
    match (r.get("result"), r.get("error")) {
        (_, Some(e)) => Err(Error::Fault(fault_of(e))),
        (Some(v), None) => Ok(v.clone()),
        (None, None) => Err(Error::Protocol(t!("client-no-result"))),
    }
}

fn fault_of(v: &Value) -> Fault {
    let code = v.get("code").and_then(Value::as_i64).unwrap_or(0);
    let message = v.get("message").and_then(Value::as_str).map_or_else(|| t!("client-no-reason"), str::to_string);
    let field = v.get("data").and_then(|d| d.get("field")).and_then(Value::as_str).map(str::to_string);
    Fault { kind: FaultKind::from_code(code), message, field }
}

/// A connection to one server, kept open between calls and opened again
/// when the server has closed it.
pub struct Client {
    endpoint: Endpoint,
    conn: Option<(BufReader<TcpStream>, TcpStream)>,
    next_id: u64,
}

impl Client {
    pub fn new(endpoint: Endpoint) -> Client {
        Client { endpoint, conn: None, next_id: 1 }
    }

    pub fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    /// Call one method, as a single request rather than a batch of one,
    /// since a server not yet set up takes no batches.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        let id = self.next_id;
        self.next_id += 1;
        let answer = self.post(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string(), patience(method))?;
        let r: Value = serde_json::from_slice(&answer).map_err(|e| Error::Protocol(e.to_string()))?;
        result_of(&r)
    }

    /// Call several methods in one request; the answers come in the order
    /// of the calls.
    pub fn batch(&mut self, calls: &[(&str, Value)]) -> Result<Vec<Result<Value, Error>>, Error> {
        if calls.is_empty() {
            return Ok(Vec::new());
        }
        let first = self.next_id;
        self.next_id += calls.len() as u64;
        let body: Vec<Value> = calls
            .iter()
            .zip(first..)
            .map(|((method, params), id)| json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .collect();
        let text = Value::Array(body).to_string();
        let wait = calls.iter().map(|(method, _)| patience(method)).max().unwrap_or(ANSWER);
        let answer = self.post(&text, wait)?;
        let parsed: Value = serde_json::from_slice(&answer).map_err(|e| Error::Protocol(e.to_string()))?;
        let list = match parsed {
            Value::Array(list) => list,
            // A whole batch refused with one error.
            Value::Object(o) => match o.get("error") {
                Some(e) => return Err(Error::Fault(fault_of(e))),
                None => return Err(Error::Protocol(t!("client-batch-one-result"))),
            },
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => return Err(Error::Protocol(t!("client-not-json-rpc"))),
        };
        let mut out: Vec<Result<Value, Error>> = (0..calls.len()).map(|_| Err(Error::Protocol(t!("client-no-answer")))).collect();
        for r in list {
            let Some(id) = r.get("id").and_then(Value::as_u64) else { continue };
            let Some(slot) = id.checked_sub(first).and_then(|i| usize::try_from(i).ok()).and_then(|i| out.get_mut(i)) else { continue };
            *slot = result_of(&r);
        }
        Ok(out)
    }

    /// POST a body to /rpc and return the answer's body, trying once more
    /// on a fresh connection if a kept one was closed under us.  A request
    /// that only takes long is not sent again, as the server would store
    /// its files twice, and its connection is not used again: a late
    /// answer would be taken for the next one.
    fn post(&mut self, body: &str, wait: Duration) -> Result<Vec<u8>, Error> {
        let reused = self.conn.is_some();
        let answer = match self.exchange(body, wait) {
            Err(Exchange::Io(e)) if reused && !matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {
                self.conn = None;
                self.exchange(body, wait)
            }
            other => other,
        };
        if let Err(Exchange::Io(_)) = answer {
            self.conn = None;
        }
        answer.map_err(Exchange::into_error)
    }

    fn connect(&self) -> io::Result<(BufReader<TcpStream>, TcpStream)> {
        let mut last = io::Error::new(io::ErrorKind::NotFound, t!("client-no-host"));
        for addr in self.endpoint.address.to_socket_addrs()? {
            match TcpStream::connect_timeout(&addr, CONNECT) {
                Ok(s) => {
                    s.set_write_timeout(Some(ANSWER))?;
                    s.set_nodelay(true)?;
                    let w = s.try_clone()?;
                    return Ok((BufReader::new(s), w));
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    fn exchange(&mut self, body: &str, wait: Duration) -> Result<Vec<u8>, Exchange> {
        if self.conn.is_none() {
            self.conn = Some(self.connect().map_err(Exchange::Io)?);
        }
        let Some((r, w)) = self.conn.as_mut() else { return Err(Exchange::Io(io::Error::other(t!("client-no-connection")))) };
        let request = format!(
            "POST /rpc HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{}",
            self.endpoint.address,
            self.endpoint.token.trim(),
            body.len(),
            body
        );
        w.set_read_timeout(Some(wait)).map_err(Exchange::Io)?;
        w.write_all(request.as_bytes()).map_err(Exchange::Io)?;
        w.flush().map_err(Exchange::Io)?;
        let response = read_response(r).map_err(Exchange::Io)?;
        if response.close {
            self.conn = None;
        }
        match response.status {
            200 => Ok(response.body),
            204 => Ok(b"[]".to_vec()),
            401 => Err(Exchange::Answer(Error::Unauthorized)),
            // An error body may still say what went wrong.
            _ => match serde_json::from_slice::<Value>(&response.body).ok().and_then(|v| v.get("error").map(fault_of)) {
                Some(f) => Err(Exchange::Answer(Error::Fault(f))),
                None => Err(Exchange::Answer(Error::Protocol(t!("client-http-status", status = response.status)))),
            },
        }
    }
}

enum Exchange {
    Io(io::Error),
    Answer(Error),
}

impl Exchange {
    fn into_error(self) -> Error {
        match self {
            Exchange::Io(e) => Error::Unreachable(e.to_string()),
            Exchange::Answer(e) => e,
        }
    }
}

struct Response {
    status: u16,
    body: Vec<u8>,
    close: bool,
}

fn line(r: &mut impl BufRead) -> io::Result<String> {
    let mut buf = Vec::new();
    let n = r.by_ref().take(MAX_LINE as u64 + 1).read_until(b'\n', &mut buf)?;
    if n == 0 {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, t!("client-closed")));
    }
    if buf.len() > MAX_LINE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, t!("client-header-too-long")));
    }
    Ok(String::from_utf8_lossy(&buf).trim_end().to_string())
}

/// Read one HTTP/1.1 response: status line, headers, a body by
/// Content-Length or chunks.
fn read_response(r: &mut impl BufRead) -> io::Result<Response> {
    let status_line = line(r)?;
    let mut parts = status_line.split_whitespace();
    let version = parts.next().unwrap_or("");
    if !version.starts_with("HTTP/1.") {
        return Err(io::Error::new(io::ErrorKind::InvalidData, t!("client-not-http")));
    }
    let status: u16 = parts.next().and_then(|s| s.parse().ok()).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, t!("client-no-status")))?;
    let mut length: Option<usize> = None;
    let mut chunked = false;
    let mut close = version == "HTTP/1.0";
    for _ in 0..=MAX_HEADERS {
        let h = line(r)?;
        if h.is_empty() {
            let body = if chunked { read_chunks(r)? } else { read_exact_body(r, length.unwrap_or(0))? };
            return Ok(Response { status, body, close });
        }
        let Some((name, value)) = h.split_once(':') else { continue };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = Some(value.parse().map_err(|_| io::Error::new(io::ErrorKind::InvalidData, t!("client-bad-length")))?),
            "transfer-encoding" => chunked = value.eq_ignore_ascii_case("chunked"),
            "connection" => close = value.eq_ignore_ascii_case("close"),
            _ => {}
        }
    }
    Err(io::Error::new(io::ErrorKind::InvalidData, t!("client-too-many-headers")))
}

fn read_exact_body(r: &mut impl BufRead, n: usize) -> io::Result<Vec<u8>> {
    if n > MAX_BODY {
        return Err(io::Error::new(io::ErrorKind::InvalidData, t!("client-too-long")));
    }
    let mut body = vec![0; n];
    r.read_exact(&mut body)?;
    Ok(body)
}

fn read_chunks(r: &mut impl BufRead) -> io::Result<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let size_line = line(r)?;
        let size = usize::from_str_radix(size_line.split(';').next().unwrap_or("").trim(), 16).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, t!("client-bad-chunk")))?;
        if size == 0 {
            // Trailers, up to the blank line.
            while !line(r)?.is_empty() {}
            return Ok(body);
        }
        if body.len() + size > MAX_BODY {
            return Err(io::Error::new(io::ErrorKind::InvalidData, t!("client-too-long")));
        }
        let start = body.len();
        body.resize(start + size, 0);
        r.read_exact(body.get_mut(start..).unwrap_or_default())?;
        line(r)?;
    }
}

#[cfg(test)]
mod tests;
