//! The management API of a prefix genesis has not set up: only
//! `genesis.status`, `genesis.parseNetwork` and `genesis.run` answer;
//! anything else is "not set up" (-32004).  A one-time setup token
//! (`drongo-setup-…`), printed when the server starts and kept in
//! `<prefix>/setup-token` (owner-only) until genesis, opens it, as does
//! any management token already made.  `genesis.run` makes an admin
//! token named `manager` and gives its secret back once.

use super::{http, methods, tokens};
use crate::genesis::{self, Admin, Genesis};
use crate::prefix::profile::SERVER;
use crate::prefix::Prefix;
use serde_json::{json, Value};
use std::io::{self, BufReader};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The method is not served until genesis.
pub const NOT_SET_UP: i64 = -32004;

pub const TOKEN_FILE: &str = "setup-token";
const TOKEN_PREFIX: &str = "drongo-setup-";

/// The setup API, listening.
pub struct Setup {
    pub addr: SocketAddr,
    /// The setup token's secret.
    pub token: String,
    /// Set when genesis is done, by this API or by `finish`.
    pub done: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
    listener: Option<std::thread::JoinHandle<()>>,
}

impl Setup {
    /// Stop listening and wait until the address is free.
    pub fn close(mut self) {
        self.stop();
        if let Some(h) = self.listener.take() {
            let _ = h.join();
        }
    }

    /// Stop listening (genesis is done, or the server is going): the
    /// address is free for the server's own API.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Make the setup token and keep it in the prefix, owner-only.
fn make_token(root: &Path) -> io::Result<String> {
    let raw = crate::prefix::secret::random::<24>()?;
    let token: String = std::iter::once(TOKEN_PREFIX.to_string()).chain(raw.iter().map(|b| format!("{b:02x}"))).collect();
    let path = root.join(TOKEN_FILE);
    let _ = std::fs::remove_file(&path);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    io::Write::write_all(&mut o.open(&path)?, format!("{token}\n").as_bytes())?;
    Ok(token)
}

/// Serve the setup API for the prefix at `root` at its Management
/// Address until genesis is done.
pub fn serve(root: &Path) -> io::Result<Setup> {
    let prefix = Prefix::open(root).map_err(io::Error::other)?;
    let addr = prefix.get_or(SERVER, "Management Address", "localhost:3335");
    let l = TcpListener::bind(&addr)?;
    l.set_nonblocking(true)?;
    let local = l.local_addr()?;
    let token = make_token(root)?;
    let done = Arc::new(AtomicBool::new(false));
    let stopped = Arc::new(AtomicBool::new(false));
    let ctx = Arc::new(Ctx { prefix, token: token.clone(), root: root.to_path_buf(), done: done.clone(), lock: std::sync::Mutex::new(()) });
    let stop = stopped.clone();
    let listener = std::thread::Builder::new().name("setup listener".into()).spawn(move || {
        while !stop.load(Ordering::SeqCst) && !ctx.done.load(Ordering::SeqCst) {
            match l.accept() {
                Ok((conn, _)) => {
                    let ctx = ctx.clone();
                    let _ = std::thread::Builder::new().name("setup".into()).spawn(move || connection(&ctx, conn));
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(50)),
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
    })?;
    Ok(Setup { addr: local, token, done, stopped, listener: Some(listener) })
}

/// Genesis was done another way (at the terminal): the setup token goes.
pub fn finish(root: &Path, s: &Setup) {
    s.done.store(true, Ordering::SeqCst);
    s.stop();
    let _ = std::fs::remove_file(root.join(TOKEN_FILE));
}

struct Ctx {
    prefix: Prefix,
    token: String,
    root: PathBuf,
    done: Arc<AtomicBool>,
    /// One genesis at a time.
    lock: std::sync::Mutex<()>,
}

fn connection(ctx: &Ctx, conn: TcpStream) -> io::Result<()> {
    conn.set_nonblocking(false)?;
    conn.set_read_timeout(Some(Duration::from_secs(60)))?;
    let mut w = conn.try_clone()?;
    let mut r = BufReader::new(conn);
    loop {
        let req = match http::read(&mut r)? {
            Ok(Some(req)) => req,
            Ok(None) => return Ok(()),
            Err(bad) => return http::respond(&mut w, bad.status(), &error(Value::Null, methods::INVALID_REQUEST, bad.status().1, None), true, &[]),
        };
        let close = req.closes() || ctx.done.load(Ordering::SeqCst);
        let (status, body) = answer(ctx, &req);
        http::respond(&mut w, status, &body, close, &[])?;
        if close {
            return Ok(());
        }
    }
}

fn error(id: Value, code: i64, message: &str, data: Option<Value>) -> String {
    let mut e = json!({"code": code, "message": message});
    if let Some(d) = data {
        e["data"] = d;
    }
    json!({"jsonrpc": "2.0", "id": id, "error": e}).to_string()
}

/// Whether `given` is the setup token (compared in constant time) or a
/// management token.
fn allowed(ctx: &Ctx, given: &str) -> bool {
    let a = given.as_bytes();
    let b = ctx.token.as_bytes();
    let same = a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0;
    (same && !ctx.done.load(Ordering::SeqCst)) || tokens::check(&ctx.prefix.config, given).is_some()
}

fn answer(ctx: &Ctx, req: &http::Request) -> ((u16, &'static str), String) {
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") => ((200, "OK"), json!({"service": "Drongo management", "version": env!("CARGO_PKG_VERSION"), "rpc": "/rpc", "setUp": false}).to_string()),
        ("POST", "/rpc") => {
            if !req.bearer().is_some_and(|t| allowed(ctx, t)) {
                std::thread::sleep(Duration::from_millis(250));
                return ((401, "Unauthorized"), error(Value::Null, methods::UNAUTHORIZED, "the setup token or a management token is required", None));
            }
            let call: Value = match serde_json::from_slice(&req.body) {
                Ok(v) => v,
                Err(e) => return ((200, "OK"), error(Value::Null, methods::PARSE_ERROR, &e.to_string(), None)),
            };
            let id = call.get("id").cloned().unwrap_or(Value::Null);
            let method = call.get("method").and_then(Value::as_str).unwrap_or("");
            let params = call.get("params").cloned().unwrap_or(Value::Null);
            let body = match call_method(ctx, method, &params) {
                Ok(v) => json!({"jsonrpc": "2.0", "id": id, "result": v}).to_string(),
                Err((code, message, data)) => error(id, code, &message, data),
            };
            ((200, "OK"), body)
        }
        _ => ((404, "Not Found"), error(Value::Null, methods::INVALID_REQUEST, "not found", None)),
    }
}

type Failure = (i64, String, Option<Value>);

fn field(name: &str, reason: &str) -> Failure {
    (methods::INVALID_PARAMS, reason.to_string(), Some(json!({"field": name, "reason": reason})))
}

/// genesis.parseNetwork {text} → {network, text}: the number and the
/// Xerox form it is shown in.
pub fn parse_network(params: &Value) -> Result<Value, Failure> {
    let text = params.get("text").and_then(Value::as_str).ok_or_else(|| field("text", "\"text\" (a string) is required"))?;
    let n = genesis::parse_network(text).map_err(|e| field("network", e))?;
    Ok(json!({"network": n, "text": crate::exec::format::number(u64::from(n))}))
}

fn call_method(ctx: &Ctx, method: &str, params: &Value) -> Result<Value, Failure> {
    match method {
        "genesis.status" => {
            let done = genesis::done(&ctx.prefix);
            Ok(if done { json!({"done": true, "server": ctx.prefix.get(SERVER, "Server Name")}) } else { json!({"done": false}) })
        }
        "genesis.parseNetwork" => parse_network(params),
        "genesis.run" => run(ctx, params),
        _ => Err((NOT_SET_UP, "not set up: run genesis first".into(), None)),
    }
}

fn run(ctx: &Ctx, p: &Value) -> Result<Value, Failure> {
    let _one = ctx.lock.lock().unwrap_or_else(|e| e.into_inner());
    if genesis::done(&ctx.prefix) {
        return Err((methods::FORBIDDEN, "Genesis has already been done on this prefix.".into(), None));
    }
    let text = |key: &str| -> Result<String, Failure> { p.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| field(key, &format!("\"{key}\" (a string) is required"))) };
    let network = genesis::parse_network(&text("network")?).map_err(|e| field("network", e))?;
    let (server, domain, organization) = (text("server")?, text("domain")?, text("organization")?);
    let admin = p.get("admin").ok_or_else(|| field("admin", "\"admin\" {name, password} is required"))?;
    let a = |key: &str| -> Result<String, Failure> {
        admin.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| field(if key == "name" { "admin.name" } else { "admin.password" }, &format!("\"admin.{key}\" (a string) is required")))
    };
    let g = Genesis {
        network,
        server: format!("{}:{}:{}", server.trim(), domain.trim(), organization.trim()),
        description: p.get("description").and_then(Value::as_str).unwrap_or("").to_string(),
        admin: Admin { name: a("name")?, password: a("password")?, description: admin.get("description").and_then(Value::as_str).unwrap_or("").to_string() },
        file_service: text("fileService")?,
    };
    genesis::run(&ctx.prefix, &g).map_err(|e| {
        // A bad part of the server's name is reported against its own field.
        let f = match e.field {
            "server" if server.trim().is_empty() || server.contains(':') => "server",
            "server" if domain.trim().is_empty() => "domain",
            "server" if organization.trim().is_empty() => "organization",
            f => f,
        };
        field(f, &e.reason)
    })?;
    let secret = tokens::create(&ctx.prefix.config, "manager", tokens::Scope::Admin).map_err(|r| (methods::REFUSED, r.message(), None))?;
    let _ = std::fs::remove_file(ctx.root.join(TOKEN_FILE));
    ctx.done.store(true, Ordering::SeqCst);
    Ok(json!({"server": ctx.prefix.get(SERVER, "Server Name"), "network": network, "token": secret}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn post(addr: SocketAddr, token: &str, body: Value) -> Value {
        let mut c = TcpStream::connect(addr).unwrap();
        let b = body.to_string();
        write!(c, "POST /rpc HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len()).unwrap();
        let mut out = String::new();
        c.read_to_string(&mut out).unwrap();
        serde_json::from_str(out.split("\r\n\r\n").nth(1).unwrap()).unwrap()
    }

    fn call(addr: SocketAddr, token: &str, method: &str, params: Value) -> Value {
        post(addr, token, json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}))
    }

    #[test]
    fn a_new_prefix_is_set_up_over_the_api_with_its_setup_token_and_nothing_else() {
        let d = std::env::temp_dir().join(format!("drongo-setup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = Prefix::open(&d).unwrap();
        p.set(SERVER, "Management Address", "127.0.0.1:0").unwrap();
        drop(p);
        let s = serve(&d).unwrap();
        assert!(s.token.starts_with(TOKEN_PREFIX));
        assert_eq!(std::fs::read_to_string(d.join(TOKEN_FILE)).unwrap().trim(), s.token);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(d.join(TOKEN_FILE)).unwrap().permissions()) & 0o777, 0o600);
        assert_eq!(call(s.addr, "drongo-wrong", "genesis.status", Value::Null)["error"]["code"], methods::UNAUTHORIZED);
        assert_eq!(call(s.addr, &s.token, "genesis.status", Value::Null)["result"], json!({"done": false}));
        assert_eq!(call(s.addr, &s.token, "services.list", Value::Null)["error"]["code"], NOT_SET_UP);
        assert_eq!(call(s.addr, &s.token, "genesis.parseNetwork", json!({"text": "1-34"}))["result"], json!({"network": 134, "text": "0-134"}));
        let mut g = json!({"network": "1-510", "server": "Foxdale", "domain": "", "organization": "OurOrg", "admin": {"name": "Matthew Bennett", "password": "secret"}, "fileService": "Foxdale FS"});
        let r = call(s.addr, &s.token, "genesis.run", g.clone());
        assert_eq!((&r["error"]["code"], &r["error"]["data"]["field"]), (&json!(methods::INVALID_PARAMS), &json!("domain")), "{r}");
        g["domain"] = json!("OurDomain");
        g["processor"] = json!("01-02-03-04-05-06");
        let r = call(s.addr, &s.token, "genesis.run", g.clone());
        assert_eq!(r["result"]["server"], "Foxdale:OurDomain:OurOrg", "{r}");
        assert_eq!(r["result"]["network"], 1510);
        let manager = r["result"]["token"].as_str().unwrap().to_string();
        assert!(s.done.load(Ordering::SeqCst));
        assert!(!d.join(TOKEN_FILE).exists(), "genesis takes the setup token away");
        let p = Prefix::open(&d).unwrap();
        assert_eq!(tokens::check(&p.config, &manager).map(|t| t.scope), Some(tokens::Scope::Admin));
        assert!(genesis::done(&p));
        let processor = p.get(SERVER, "Processor Number").unwrap();
        assert!(processor.starts_with("00-00-AA-"), "genesis picks the processor number itself, whatever it is sent: {processor}");
    }
}
