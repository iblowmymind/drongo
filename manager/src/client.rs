//! A Drongo server's management API, as a client: a log on with a
//! Clearinghouse name and password (`POST /logon`), then JSON-RPC 2.0
//! (`POST /rpc`), one call or a batch, over plain HTTP.
//!
//! What keeps the person logged on is a session of the server's: this
//! program holds it in memory (`wire`), a browser as a cookie.  Neither
//! shows it nor writes it down, and the password is forgotten once sent.

#[cfg(not(target_family = "wasm"))]
mod wire;
#[cfg(target_family = "wasm")]
#[path = "client/wire_web.rs"]
mod wire;

use crate::host::Instant;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long to wait for an answer, and for the answer to a request that
/// stores or copies files, however many.
const ANSWER: Duration = Duration::from_secs(30);
const FILES: Duration = Duration::from_secs(600);

/// How long to wait for the answer to a call.
fn patience(method: &str) -> Duration {
    if method.starts_with("fs.file.") { FILES } else { ANSWER }
}

/// Where a server is, and the session with it, which every copy shares.
#[derive(Clone, Debug)]
pub struct Endpoint {
    /// `host:port`, one of its Manager Service's addresses.
    pub address: String,
    /// The cookie its sessions are kept as; a browser sees to that itself.
    #[cfg_attr(target_family = "wasm", expect(dead_code, reason = "the browser keeps the cookies"))]
    cookie: &'static str,
    session: Arc<Mutex<Session>>,
}

#[derive(Debug)]
struct Session {
    /// What the server knows it by; in a browser, a cookie holds it.
    id: Option<String>,
    /// When the person last did something here.
    touched: Instant,
}

impl Endpoint {
    pub fn new(address: impl Into<String>) -> Endpoint {
        Endpoint::of_app(address, drongo::api::COOKIE)
    }

    /// Of another of the server's apps, by its cookie.
    pub fn of_app(address: impl Into<String>, cookie: &'static str) -> Endpoint {
        Endpoint { address: address.into(), cookie, session: Arc::new(Mutex::new(Session { id: None, touched: Instant::now() })) }
    }

    /// With a session already open, which a program that runs the server
    /// itself has from it.
    pub fn with_session(address: impl Into<String>, id: String) -> Endpoint {
        let e = Endpoint::new(address);
        e.session().id = Some(id);
        e
    }

    fn session(&self) -> std::sync::MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The person did something: the server ends a session left alone.
    pub fn touch(&self) {
        self.session().touched = Instant::now();
    }

    fn idle(&self) -> u64 {
        self.session().touched.elapsed().as_secs()
    }

    /// Whether the server is on this computer, by its address: it is the
    /// same files both see.  A page sees no files but those given to it.
    pub fn is_here(&self) -> bool {
        cfg!(not(target_family = "wasm")) && ["localhost:", "127.", "[::1]"].iter().any(|h| self.address.starts_with(h))
    }
}

impl Endpoint {
    /// Whether nobody else on a network can read what is sent.
    pub fn is_private(&self) -> bool {
        #[cfg(target_family = "wasm")]
        return crate::host::trusted();
        #[cfg(not(target_family = "wasm"))]
        self.is_here()
    }
}

/// Why a call did not come back with a result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// No connection to the server.
    Unreachable(String),
    /// Nobody is logged on, or no longer; with the server's name, once it
    /// has one.
    LoggedOff(String),
    /// The log on was refused, for this reason.
    Refused { status: u16, why: String },
    /// The answer was not JSON-RPC.
    Protocol(String),
    /// The server answered the call with a JSON-RPC error.
    Fault(Fault),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Unreachable(why) => f.write_str(&t!("connection-error-unreachable", why = why)),
            Error::LoggedOff(_) => f.write_str(&t!("connection-error-logged-off")),
            Error::Refused { why, .. } => f.write_str(why),
            Error::Protocol(why) => f.write_str(&t!("connection-error-not-understood", why = why)),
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
    /// The person may not call the method.
    Forbidden,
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
        (None, None) => Err(Error::Protocol(t!("connection-error-no-result"))),
    }
}

fn fault_of(v: &Value) -> Fault {
    let code = v.get("code").and_then(Value::as_i64).unwrap_or(0);
    let message = v.get("message").and_then(Value::as_str).map_or_else(|| t!("connection-error-no-reason"), str::to_string);
    let field = v.get("data").and_then(|d| d.get("field")).and_then(Value::as_str).map(str::to_string);
    Fault { kind: FaultKind::from_code(code), message, field }
}

/// A connection to one server.
pub struct Client {
    endpoint: Endpoint,
    wire: wire::Wire,
    next_id: u64,
}

/// An HTTP answer.
struct Answer {
    status: u16,
    body: Vec<u8>,
}

impl Answer {
    fn json(&self) -> Option<Value> {
        serde_json::from_slice(&self.body).ok()
    }

    fn text(&self, key: &str) -> Option<String> {
        self.json()?.get(key)?.as_str().map(str::to_string)
    }
}

impl Client {
    pub fn new(endpoint: Endpoint) -> Client {
        Client { endpoint, wire: wire::Wire::default(), next_id: 1 }
    }

    pub fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    /// Log on, in place of any session there is.
    pub async fn log_on(&mut self, name: &str, password: &str) -> Result<(), Error> {
        self.endpoint.touch();
        let r = self.wire.post(&self.endpoint, "/logon", &json!({"name": name, "password": password}).to_string(), ANSWER).await?;
        match r.status {
            200 => Ok(()),
            status => Err(Error::Refused { status, why: r.text("message").unwrap_or_else(|| t!("connection-error-http-status", status = status)) }),
        }
    }

    /// End the session.
    pub async fn log_off(&mut self) -> Result<(), Error> {
        let r = self.wire.post(&self.endpoint, "/logoff", "{}", ANSWER).await;
        self.endpoint.session().id = None;
        r.map(drop)
    }

    /// Call one method, as a single request rather than a batch of one,
    /// since a server not yet set up takes no batches.
    pub async fn ask(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        let id = self.next_id;
        self.next_id += 1;
        let answer = self.post(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string(), patience(method)).await?;
        let r: Value = serde_json::from_slice(&answer).map_err(|e| Error::Protocol(e.to_string()))?;
        result_of(&r)
    }

    /// Call several methods in one request; the answers come in the order
    /// of the calls.
    pub async fn ask_all(&mut self, calls: &[(&str, Value)]) -> Result<Vec<Result<Value, Error>>, Error> {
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
        let answer = self.post(&text, wait).await?;
        let parsed: Value = serde_json::from_slice(&answer).map_err(|e| Error::Protocol(e.to_string()))?;
        let list = match parsed {
            Value::Array(list) => list,
            // A whole batch refused with one error.
            Value::Object(o) => match o.get("error") {
                Some(e) => return Err(Error::Fault(fault_of(e))),
                None => return Err(Error::Protocol(t!("connection-error-batch-one-result"))),
            },
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => return Err(Error::Protocol(t!("connection-error-not-json-rpc"))),
        };
        let mut out: Vec<Result<Value, Error>> = (0..calls.len()).map(|_| Err(Error::Protocol(t!("connection-error-no-answer")))).collect();
        for r in list {
            let Some(id) = r.get("id").and_then(Value::as_u64) else { continue };
            let Some(slot) = id.checked_sub(first).and_then(|i| usize::try_from(i).ok()).and_then(|i| out.get_mut(i)) else { continue };
            *slot = result_of(&r);
        }
        Ok(out)
    }

    /// POST a body to /rpc and return the answer's body.
    async fn post(&mut self, body: &str, wait: Duration) -> Result<Vec<u8>, Error> {
        let r = self.wire.post(&self.endpoint, "/rpc", body, wait).await?;
        match r.status {
            200 => Ok(r.body),
            204 => Ok(b"[]".to_vec()),
            401 => Err(Error::LoggedOff(r.text("server").unwrap_or_default())),
            // An error body may still say what went wrong.
            status => match r.json().and_then(|v| v.get("error").map(fault_of)) {
                Some(f) => Err(Error::Fault(f)),
                None => Err(Error::Protocol(t!("connection-error-http-status", status = status))),
            },
        }
    }
}

/// The same, for a program without a window, which waits for each answer.
#[cfg(not(target_family = "wasm"))]
impl Client {
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        crate::host::now(self.ask(method, params))
    }

    pub fn batch(&mut self, calls: &[(&str, Value)]) -> Result<Vec<Result<Value, Error>>, Error> {
        crate::host::now(self.ask_all(calls))
    }
}

#[cfg(test)]
mod tests;
