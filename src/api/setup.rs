//! The management API of a prefix genesis has not set up: only
//! `genesis.status`, `genesis.parseNetwork`, `genesis.run` (the network's
//! first server) and `genesis.join` (another one) answer;
//! anything else is "not set up" (-32004).  A one-time setup token
//! (`drongo-setup-…`), printed when the server starts and kept in
//! `<prefix>/setup-token` (owner-only) until genesis, opens it, as does
//! any management token already made.  Either makes an admin
//! token named `manager` and gives its secret back once.

use super::{http, methods, tokens};
use crate::genesis::{self, Admin, Genesis, Join};
use crate::prefix::profile::{self, SERVER};
use crate::prefix::Prefix;
use serde_json::{json, Value};
use std::io::{self, BufReader};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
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

/// The addresses a server listens on for people, by their profile entries.
const LISTENS: [&str; 3] = ["Executive Address", "Management Address", "ITS Address"];
/// How many servers of one machine find addresses by themselves.
const ON_ONE_MACHINE: u16 = 10;

/// Listen at the Management Address.  Another server of this machine may
/// have the usual one: then all of `LISTENS`, unless someone changed one,
/// move by the same tens of ports to where nothing listens, and the
/// profile says so.
fn first_free(prefix: &Prefix) -> io::Result<TcpListener> {
    let usual = LISTENS.map(|e| profile::find(SERVER, e).map_or("", |e| e.default));
    let now = LISTENS.map(|e| prefix.get_or(SERVER, e, ""));
    if now != usual {
        return TcpListener::bind(&now[1]);
    }
    let mut taken = None;
    for by in (0..ON_ONE_MACHINE).map(|n| n * 10) {
        let at = usual.map(|a| moved(a, by));
        let [e, m, i] = at.each_ref().map(listen);
        match (e, m, i) {
            (Ok(_), Ok(m), Ok(_)) => {
                if by > 0 {
                    for (entry, a) in LISTENS.iter().zip(&at) {
                        prefix.set(SERVER, entry, a).map_err(io::Error::other)?;
                    }
                }
                return Ok(m);
            }
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => taken = Some(e),
        }
    }
    Err(taken.unwrap_or_else(|| io::Error::from(io::ErrorKind::AddrInUse)))
}

/// Listen at the first address `at` stands for, if none of them is taken:
/// `localhost` is often both `::1` and `127.0.0.1`, and a server on the one
/// would hide a second server on the other.
fn listen(at: impl ToSocketAddrs) -> io::Result<TcpListener> {
    let (mut first, mut refused) = (None, None);
    for a in at.to_socket_addrs()? {
        match TcpListener::bind(a) {
            Ok(l) => first = first.or(Some(l)),
            Err(e) if e.kind() == io::ErrorKind::AddrInUse => return Err(e),
            Err(e) => refused = Some(e),
        }
    }
    first.ok_or_else(|| refused.unwrap_or_else(|| io::ErrorKind::AddrNotAvailable.into()))
}

/// `host:port`, `by` ports on.
fn moved(addr: &str, by: u16) -> String {
    match addr.rsplit_once(':').and_then(|(h, p)| Some((h, p.parse::<u16>().ok()?))) {
        Some((host, port)) => format!("{host}:{}", port.saturating_add(by)),
        None => addr.to_string(),
    }
}

/// Serve the setup API for the prefix at `root` at its Management
/// Address until genesis is done.
pub fn serve(root: &Path) -> io::Result<Setup> {
    let prefix = Prefix::open(root).map_err(io::Error::other)?;
    let l = first_free(&prefix)?;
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
        "genesis.join" => join(ctx, params),
        _ => Err((NOT_SET_UP, "not set up: run genesis first".into(), None)),
    }
}

/// A text parameter; its absence is said of its field.
fn text(p: &Value, key: &str) -> Result<String, Failure> {
    p.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| field(key, &format!("\"{key}\" (a string) is required")))
}

/// The server's name as it is given: `server`, `domain`, `organization`.
struct Named {
    server: String,
    domain: String,
    organization: String,
}

impl Named {
    fn read(p: &Value) -> Result<Named, Failure> {
        Ok(Named { server: text(p, "server")?.trim().into(), domain: text(p, "domain")?.trim().into(), organization: text(p, "organization")?.trim().into() })
    }

    fn full(&self) -> String {
        format!("{}:{}:{}", self.server, self.domain, self.organization)
    }

    /// A bad part of the server's name is reported against its own field.
    fn blame(&self, e: genesis::Problem) -> Failure {
        let f = match e.field {
            "server" if self.server.is_empty() || self.server.contains(':') => "server",
            "server" if self.domain.is_empty() => "domain",
            "server" if self.organization.is_empty() => "organization",
            f => f,
        };
        field(f, &e.reason)
    }
}

/// {name, password} of `admin`.
fn admin(p: &Value) -> Result<(String, String), Failure> {
    let admin = p.get("admin").ok_or_else(|| field("admin", "\"admin\" {name, password} is required"))?;
    let part = |key: &str, whole: &str| admin.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| field(whole, &format!("\"{whole}\" (a string) is required")));
    Ok((part("name", "admin.name")?, part("password", "admin.password")?))
}

fn description(p: &Value) -> String {
    p.get("description").and_then(Value::as_str).unwrap_or("").to_string()
}

/// genesis.run {network, server, description?, domain, organization, admin:
/// {name, password, description?}, fileService} -> {server, network, token}.
fn run(ctx: &Ctx, p: &Value) -> Result<Value, Failure> {
    set_up(ctx, || {
        let network = genesis::parse_network(&text(p, "network")?).map_err(|e| field("network", e))?;
        let named = Named::read(p)?;
        let (name, password) = admin(p)?;
        let admin = Admin { name, password, description: p.get("admin").map(description).unwrap_or_default() };
        let g = Genesis { network, server: named.full(), description: description(p), admin, file_service: text(p, "fileService")? };
        genesis::run(&ctx.prefix, &g).map_err(|e| named.blame(e))?;
        Ok(network)
    })
}

/// genesis.join {hub, server, description?, domain, organization, admin:
/// {name, password}} -> {server, network, token}: the administrator is one
/// of the network on the NetHub at `hub`.
fn join(ctx: &Ctx, p: &Value) -> Result<Value, Failure> {
    set_up(ctx, || {
        let named = Named::read(p)?;
        let (admin, password) = admin(p)?;
        let g = Join { hub: text(p, "hub")?.trim().to_string(), server: named.full(), description: description(p), admin, password };
        let network = genesis::find(&g.hub).map_err(|e| named.blame(e))?;
        genesis::join(&ctx.prefix, &g, &network).map_err(|e| named.blame(e))?;
        Ok(network.network)
    })
}

/// Set the prefix up with `how`, once, and hand over the Manager's token.
fn set_up(ctx: &Ctx, how: impl FnOnce() -> Result<u32, Failure>) -> Result<Value, Failure> {
    let _one = ctx.lock.lock().unwrap_or_else(|e| e.into_inner());
    if genesis::done(&ctx.prefix) {
        return Err((methods::FORBIDDEN, "Genesis has already been done on this prefix.".into(), None));
    }
    let network = how()?;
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

    #[test]
    fn a_new_prefix_joins_the_servers_of_a_nethub_over_the_api() {
        let hub = crate::net::hub::Hub::serve("127.0.0.1:0", None).unwrap();
        let prefix = |tag: &str| {
            let d = std::env::temp_dir().join(format!("drongo-setup-join-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            let p = Prefix::open(&d).unwrap();
            p.set(SERVER, "Management Address", "127.0.0.1:0").unwrap();
            (d, p)
        };
        let (_, p) = prefix("first");
        let admin = Admin { name: "Blue".into(), password: "secret".into(), description: String::new() };
        genesis::run(&p, &Genesis { network: 1510, server: "One:PARC:Xerox".into(), description: String::new(), admin, file_service: "Files".into() }).unwrap();
        p.set("Network", "Attachment", "Join NetHub").unwrap();
        p.set("Network", "NetHub Address", &hub.addr.to_string()).unwrap();
        p.set_active(crate::catalog::Service::Clearinghouse, true).unwrap();
        let _first = crate::server::Server::start(p).unwrap();
        let (d, p) = prefix("second");
        drop(p);
        let s = serve(&d).unwrap();
        let mut g = json!({"hub": hub.addr.to_string(), "server": "Two", "domain": "PARC", "organization": "Xerox", "admin": {"name": "Blue", "password": "wrong1"}});
        let r = call(s.addr, &s.token, "genesis.join", g.clone());
        assert_eq!(r["error"]["data"], json!({"field": "admin.name", "reason": "Invalid name and password."}), "{r}");
        g["admin"]["password"] = json!("secret");
        let r = call(s.addr, &s.token, "genesis.join", g);
        assert_eq!((&r["result"]["server"], &r["result"]["network"]), (&json!("Two:PARC:Xerox"), &json!(1510)), "{r}");
        assert!(genesis::done(&Prefix::open(&d).unwrap()));
    }

    #[test]
    fn a_name_with_one_of_its_addresses_taken_is_taken() {
        let port = || TcpListener::bind("127.0.0.1:0").unwrap();
        let (free, taken) = (port().local_addr().unwrap(), port());
        let both = [free, taken.local_addr().unwrap()];
        assert_eq!(listen(&both[..]).unwrap_err().kind(), io::ErrorKind::AddrInUse);
        drop(taken);
        assert_eq!(listen(&both[..]).unwrap().local_addr().unwrap(), free);
    }

    #[test]
    fn a_second_server_on_one_machine_finds_addresses_of_its_own() {
        let new = |tag: &str| {
            let d = std::env::temp_dir().join(format!("drongo-setup-ports-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            (serve(&d).unwrap(), Prefix::open(&d).unwrap())
        };
        let (a, _) = new("one");
        let (b, p) = new("two");
        let port = |s: &Setup| s.addr.port();
        assert_eq!((port(&a) % 10, port(&b) % 10), (5, 5));
        assert!(port(&b) > port(&a), "{} then {}", a.addr, b.addr);
        assert_eq!(LISTENS.map(|e| p.get(SERVER, e).unwrap()), [4, 5, 6].map(|n| format!("localhost:{}", port(&b) - 5 + n)));
    }
}
