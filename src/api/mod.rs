//! The management API: JSON-RPC 2.0 over HTTP at the profile's
//! Management Address (`POST /rpc`), for management tools that would
//! rather not type at the Executive.
//!
//! Every request carries a management token (`Authorization: Bearer
//! drongo-…`); Add Management Token at the Executive makes one, and the
//! token's scope (read, operate, admin) bounds what it may call.  Calls
//! that change anything are written to the server log under the token's
//! name.  The API speaks plain HTTP: keep the address on the loopback
//! interface (the default) or put it behind a TLS proxy.

pub mod http;
pub mod methods;
pub mod setup;
pub mod terminal;
pub mod tokens;

use crate::server::Server;
use methods::Fault;
use serde_json::{json, Value};
use std::io::{self, BufReader};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The most connections served at once; more are turned away.
const MAX_CONNECTIONS: usize = 32;
/// The most calls in one batch.
const MAX_BATCH: usize = 64;
/// How long a quiet connection is kept.
const IDLE: Duration = Duration::from_secs(60);

/// Listen at the profile's Management Address.
pub fn serve(server: &Arc<Server>) -> io::Result<SocketAddr> {
    let addr = server.profile(crate::prefix::profile::SERVER, "Management Address");
    let l = TcpListener::bind(&addr)?;
    let local = l.local_addr()?;
    let me = server.clone();
    let open = Arc::new(AtomicUsize::new(0));
    std::thread::Builder::new().name("management listener".into()).spawn(move || {
        for conn in l.incoming().flatten() {
            if open.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
                open.fetch_sub(1, Ordering::SeqCst);
                let mut c = conn;
                let _ = http::respond(&mut c, (503, "Service Unavailable"), &error_body(Value::Null, &Fault::new(methods::REFUSED, "too many connections")), true, &[]);
                continue;
            }
            let (me, open) = (me.clone(), open.clone());
            let spawned = std::thread::Builder::new().name("management".into()).spawn({
                let open = open.clone();
                move || {
                    let _ = connection(&me, conn);
                    open.fetch_sub(1, Ordering::SeqCst);
                }
            });
            if spawned.is_err() {
                open.fetch_sub(1, Ordering::SeqCst);
            }
        }
    })?;
    Ok(local)
}

fn error_body(id: Value, f: &Fault) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": f.code, "message": f.message}}).to_string()
}

/// Serve one connection's requests until it closes.
fn connection(server: &Arc<Server>, conn: TcpStream) -> io::Result<()> {
    conn.set_read_timeout(Some(IDLE))?;
    conn.set_write_timeout(Some(IDLE))?;
    let mut w = conn.try_clone()?;
    let mut r = BufReader::new(conn);
    loop {
        let req = match http::read(&mut r)? {
            Ok(Some(req)) => req,
            Ok(None) => return Ok(()),
            Err(bad) => return http::respond(&mut w, bad.status(), &error_body(Value::Null, &Fault::new(methods::INVALID_REQUEST, bad.status().1)), true, &[]),
        };
        let close = req.closes();
        let (status, body, extra) = answer(server, &req);
        http::respond(&mut w, status, &body, close, extra)?;
        if close {
            return Ok(());
        }
    }
}

/// The status, body and extra headers that answer a request.
fn answer(server: &Arc<Server>, req: &http::Request) -> ((u16, &'static str), String, &'static [(&'static str, &'static str)]) {
    const CHALLENGE: &[(&str, &str)] = &[("WWW-Authenticate", "Bearer realm=\"drongo\"")];
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") => ((200, "OK"), json!({"service": "Drongo management", "version": env!("CARGO_PKG_VERSION"), "rpc": "/rpc"}).to_string(), &[]),
        ("POST", "/rpc") => {
            let Some(token) = req.bearer().and_then(|s| tokens::check(&server.prefix.config, s)) else {
                // A wrong guess costs the guesser time.
                std::thread::sleep(Duration::from_millis(250));
                return ((401, "Unauthorized"), error_body(Value::Null, &Fault::new(methods::UNAUTHORIZED, "a valid management token is required")), CHALLENGE);
            };
            match rpc(server, &token, &req.body) {
                Some(body) => ((200, "OK"), body, &[]),
                None => ((204, "No Content"), String::new(), &[]),
            }
        }
        (_, "/" | "/rpc") => ((405, "Method Not Allowed"), error_body(Value::Null, &Fault::new(methods::INVALID_REQUEST, "method not allowed")), &[]),
        _ => ((404, "Not Found"), error_body(Value::Null, &Fault::new(methods::INVALID_REQUEST, "not found")), &[]),
    }
}

/// Answer a JSON-RPC body: one call or a batch.  None when every call
/// was a notification.
pub fn rpc(server: &Arc<Server>, token: &tokens::Token, body: &[u8]) -> Option<String> {
    let v: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => return Some(error_body(Value::Null, &Fault::new(methods::PARSE_ERROR, e.to_string()))),
    };
    match v {
        Value::Array(calls) => {
            if calls.is_empty() || calls.len() > MAX_BATCH {
                return Some(error_body(Value::Null, &Fault::new(methods::INVALID_REQUEST, format!("a batch holds 1 to {MAX_BATCH} calls"))));
            }
            let answers: Vec<Value> = calls.iter().filter_map(|c| one(server, token, c)).collect();
            (!answers.is_empty()).then(|| Value::Array(answers).to_string())
        }
        call => one(server, token, &call).map(|a| a.to_string()),
    }
}

/// Answer one call; None for a notification (no id).
fn one(server: &Arc<Server>, token: &tokens::Token, call: &Value) -> Option<Value> {
    let id = call.get("id").cloned();
    let fault = |f: Fault| json!({"jsonrpc": "2.0", "id": id.clone().unwrap_or(Value::Null), "error": {"code": f.code, "message": f.message}});
    let (Some("2.0"), Some(method)) = (call.get("jsonrpc").and_then(Value::as_str), call.get("method").and_then(Value::as_str)) else {
        return Some(fault(Fault::new(methods::INVALID_REQUEST, "a call has \"jsonrpc\": \"2.0\" and a \"method\"")));
    };
    let r = methods::dispatch(server, token, method, call.get("params").unwrap_or(&Value::Null));
    let answer = match r {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id.clone().unwrap_or(Value::Null), "result": result}),
        Err(f) => fault(f),
    };
    id.map(|_| answer)
}

#[cfg(test)]
mod tests;
