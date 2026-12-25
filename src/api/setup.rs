//! The management API of a prefix genesis has not set up: only
//! `genesis.status`, `genesis.parseNetwork`, `network.adapters`,
//! `genesis.run` (the network's first server) and `genesis.join` (another one) answer; anything else is
//! "not set up" (-32004).  It is opened by a temporary user and password,
//! made each time the server starts and kept nowhere, which whoever runs
//! the server shows on its console.  Genesis ends them and their sessions:
//! the administrator it was given, or one of the network it joined, logs
//! on next.

use super::{error, methods, COOKIE};
use crate::genesis::{self, Admin, Genesis, Join, Wire};
use crate::prefix::profile::{self, ADDRESSES, LISTENS, MANAGER, SERVER};
use crate::prefix::Prefix;
use crate::web::http::{Answer, Request, Status};
use crate::web::sessions::{credentials, Guesses, Sessions, MAX_LOGON};
use crate::web::{self, page, App, Listening};
use serde_json::{json, Value};
use std::io;
use std::net::{SocketAddr, TcpListener, ToSocketAddrs};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The method is not served until genesis.
pub const NOT_SET_UP: i64 = -32004;

/// The temporary user.
pub const USER: &str = "setup";

/// The setup API, listening, until it is dropped.
pub struct Setup {
    /// Where it answers.
    pub addr: SocketAddr,
    /// The temporary user's password.
    pub password: String,
    setting: Arc<Setting>,
    _listening: Vec<Listening>,
}

impl Setup {
    /// Whether genesis is done, by this API or as `finish` was told.
    pub fn done(&self) -> bool {
        self.setting.done.load(Ordering::SeqCst)
    }

    /// Genesis was done another way (at the terminal): the temporary user
    /// is no more.
    pub fn finish(&self) {
        self.setting.done.store(true, Ordering::SeqCst);
    }

    /// A session for the program that runs the server, as what the cookie
    /// holds.
    pub fn session(&self, program: &str) -> io::Result<String> {
        self.setting.sessions.open_for_program((), program)
    }
}

/// A password someone reads off a screen and types: no letter or digit
/// that looks like another.
fn make_password() -> io::Result<String> {
    const LETTERS: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz23456789-";
    let raw = crate::prefix::secret::random::<12>()?;
    // 31 of them; the dash only parts the groups.
    let letters: Vec<u8> = raw.iter().map(|b| LETTERS[usize::from(*b) % 31]).collect();
    Ok(letters.chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("-"))
}

/// How many servers of one machine find addresses by themselves.
const ON_ONE_MACHINE: u16 = 10;

/// Listen at the Manager Service's addresses.  Another server of this
/// machine may have the usual ones: then all of `LISTENS`, unless someone
/// changed one, move by the same tens of ports to where nothing listens,
/// and the profile says so.
fn first_free(prefix: &Prefix) -> io::Result<Vec<TcpListener>> {
    let usual = LISTENS.map(|(section, entry)| profile::find(section, entry).map_or("", |e| e.default));
    let now = LISTENS.map(|(section, entry)| prefix.get_or(section, entry, ""));
    if now != usual {
        let (open, taken): (Vec<_>, Vec<_>) = profile::addresses(&prefix.get_or(MANAGER, ADDRESSES, "")).iter().map(TcpListener::bind).partition(Result::is_ok);
        let open: Vec<TcpListener> = open.into_iter().flatten().collect();
        return match taken.into_iter().find_map(Result::err) {
            Some(e) if open.is_empty() => Err(e),
            _ => Ok(open),
        };
    }
    let mut taken = None;
    for by in (0..ON_ONE_MACHINE).map(|n| n * 10) {
        let at = usual.map(|list| profile::addresses(list).iter().map(|a| moved(a, by)).collect::<Vec<_>>());
        // Kept until all are known to be free.
        match at.iter().map(|list| list.iter().map(listen).collect::<io::Result<Vec<_>>>()).collect::<io::Result<Vec<_>>>() {
            Ok(all) => {
                if by > 0 {
                    for ((section, entry), list) in LISTENS.iter().zip(&at) {
                        prefix.set(section, entry, &list.join(", ")).map_err(io::Error::other)?;
                    }
                }
                return Ok(LISTENS.iter().zip(all).find(|((section, _), _)| *section == MANAGER).map(|(_, open)| open).unwrap_or_default());
            }
            Err(e) => taken = Some(e),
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

/// Serve the setup API and the web Manager for the prefix at `root` at its
/// Manager Service's addresses.
pub fn serve(root: &Path) -> io::Result<Setup> {
    let prefix = Prefix::open(root).map_err(io::Error::other)?;
    let open = first_free(&prefix)?;
    let password = make_password()?;
    let setting = Arc::new(Setting { prefix, password: password.clone(), sessions: Sessions::new(COOKIE, super::KEEP), guesses: Guesses::default(), done: AtomicBool::new(false), lock: std::sync::Mutex::new(()) });
    let listening = open.into_iter().map(|l| web::serve("setup", l, Arc::new(Api(setting.clone())))).collect::<io::Result<Vec<_>>>()?;
    let addr = listening.first().map(|l| l.addr).ok_or(io::ErrorKind::AddrNotAvailable)?;
    Ok(Setup { addr, password, setting, _listening: listening })
}

/// What its addresses share.
struct Setting {
    prefix: Prefix,
    password: String,
    sessions: Sessions<()>,
    guesses: Guesses,
    done: AtomicBool,
    /// One genesis at a time.
    lock: std::sync::Mutex<()>,
}

struct Api(Arc<Setting>);

impl App for Api {
    fn answer(&self, req: &mut Request) -> io::Result<Answer> {
        let s = &*self.0;
        if s.done.load(Ordering::SeqCst) {
            // What was asked is for the server that comes next: closing
            // the connection has it asked again.
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        let path = req.head.path.split('?').next().unwrap_or_default().to_string();
        Ok(match (req.head.method.as_str(), path.as_str()) {
            ("POST", "/logon") => match req.whole(MAX_LOGON)? {
                Ok(body) => s.log_on(req, &body),
                Err(bad) => Answer::refusal(bad.status(), bad.status().1),
            },
            ("POST", "/logoff") => {
                s.sessions.of(&req.head).map(|open| s.sessions.end(open.id));
                Answer::empty(Status::NO_CONTENT).with("Set-Cookie", s.sessions.clear_cookie())
            }
            // No name: that is what a prefix not set up has none of.
            ("POST", "/rpc") if s.sessions.of(&req.head).is_none() => Answer::json(Status::UNAUTHORIZED, &json!({"server": "", "message": "Nobody is logged on."})),
            ("POST", "/rpc") => match req.whole(MAX_LOGON)? {
                Ok(body) => Answer::json(Status::OK, &s.call(&body)),
                Err(bad) => Answer::refusal(bad.status(), bad.status().1),
            },
            ("GET" | "HEAD", _) => page::manager(&req.head),
            _ => Answer::refusal(Status::NOT_FOUND, "Not found."),
        })
    }
}

impl Setting {
    fn log_on(&self, req: &Request, body: &[u8]) -> Answer {
        if let Some(answer) = self.guesses.refusal(req.from) {
            return answer;
        }
        // The hashes are compared, whose first difference says nothing.
        let hash = |s: &str| <sha2::Sha256 as sha2::Digest>::digest(s.trim().to_lowercase().as_bytes());
        if !credentials(body).is_some_and(|(name, password)| name.trim().eq_ignore_ascii_case(USER) && hash(&password) == hash(&self.password)) {
            self.guesses.wrong(req.from);
            return Answer::refusal(Status::UNAUTHORIZED, "Invalid name and password.");
        }
        self.guesses.right(req.from);
        match self.sessions.open((), req.from.to_string()) {
            Ok(secret) => Answer::json(Status::OK, &json!({ "name": USER })).with("Set-Cookie", self.sessions.set_cookie(&req.head, &secret)),
            Err(e) => Answer::refusal(Status::UNAVAILABLE, &e.to_string()),
        }
    }

    fn call(&self, body: &[u8]) -> Value {
        let call: Value = match serde_json::from_slice(body) {
            Ok(v) => v,
            Err(e) => return error(Value::Null, &methods::Fault::new(methods::PARSE_ERROR, e.to_string())),
        };
        let id = call.get("id").cloned().unwrap_or(Value::Null);
        let method = call.get("method").and_then(Value::as_str).unwrap_or("");
        let params = call.get("params").cloned().unwrap_or(Value::Null);
        match call_method(self, method, &params) {
            Ok(v) => json!({"jsonrpc": "2.0", "id": id, "result": v}),
            Err((code, message, data)) => {
                let mut e = error(id, &methods::Fault::new(code, message));
                if let Some(d) = data {
                    e["error"]["data"] = d;
                }
                e
            }
        }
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

/// network.adapters -> [{name, label}]; why there are none is the error.
pub fn adapters() -> Result<Value, Failure> {
    let list = crate::net::pcap::adapters().map_err(|e| (methods::REFUSED, e, None))?;
    Ok(list.iter().map(|d| json!({"name": d.name, "label": d.label()})).collect())
}

fn call_method(ctx: &Setting, method: &str, params: &Value) -> Result<Value, Failure> {
    match method {
        "genesis.status" => {
            let done = genesis::done(&ctx.prefix);
            Ok(if done { json!({"done": true, "server": ctx.prefix.get(SERVER, "Server Name")}) } else { json!({"done": false}) })
        }
        "genesis.parseNetwork" => parse_network(params),
        "network.adapters" => adapters(),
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

/// genesis.run {network, adapter? (of network.adapters; else it hosts a
/// NetHub), server, description?, domain, organization, admin:
/// {name, password, description?}, fileService} -> {server, network}.
fn run(ctx: &Setting, p: &Value) -> Result<Value, Failure> {
    set_up(ctx, || {
        let network = genesis::parse_network(&text(p, "network")?).map_err(|e| field("network", e))?;
        let named = Named::read(p)?;
        let (name, password) = admin(p)?;
        let admin = Admin { name, password, description: p.get("admin").map(description).unwrap_or_default() };
        let adapter = p.get("adapter").map(|_| text(p, "adapter")).transpose()?;
        let g = Genesis { network, adapter, server: named.full(), description: description(p), admin, file_service: text(p, "fileService")? };
        genesis::run(&ctx.prefix, &g).map_err(|e| named.blame(e))?;
        Ok(network)
    })
}

/// genesis.join {hub or adapter, server, description?, domain, organization, admin:
/// {name, password}} -> {server, network}: the administrator is one
/// of the network on the NetHub at `hub`, or on the Ethernet of `adapter`.
fn join(ctx: &Setting, p: &Value) -> Result<Value, Failure> {
    set_up(ctx, || {
        let named = Named::read(p)?;
        let (admin, password) = admin(p)?;
        let wire = if p.get("adapter").is_some() { Wire::adapter(&text(p, "adapter")?) } else { Wire::hub(&text(p, "hub")?) }.map_err(|e| named.blame(e))?;
        let g = Join { wire, server: named.full(), description: description(p), admin, password };
        let network = genesis::find(&g.wire).map_err(|e| named.blame(e))?;
        genesis::join(&ctx.prefix, &g, &network).map_err(|e| named.blame(e))?;
        Ok(network.network)
    })
}

/// Set the prefix up with `how`, once.
fn set_up(ctx: &Setting, how: impl FnOnce() -> Result<u32, Failure>) -> Result<Value, Failure> {
    let _one = ctx.lock.lock().unwrap_or_else(|e| e.into_inner());
    if genesis::done(&ctx.prefix) {
        return Err((methods::FORBIDDEN, "Genesis has already been done on this prefix.".into(), None));
    }
    let network = how()?;
    ctx.done.store(true, Ordering::SeqCst);
    Ok(json!({"server": ctx.prefix.get(SERVER, "Server Name"), "network": network}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web::call::Connection;
    use std::time::Duration;

    fn post(addr: SocketAddr, session: &str, path: &str, body: &Value) -> crate::web::call::Answer {
        Connection::default().post(&addr.to_string(), path, &[("Cookie", &format!("{COOKIE}={session}"))], body.to_string().as_bytes(), Duration::from_secs(20)).unwrap()
    }

    fn call(addr: SocketAddr, session: &str, method: &str, params: Value) -> Value {
        serde_json::from_slice(&post(addr, session, "/rpc", &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})).body).unwrap()
    }

    fn log_on(s: &Setup) -> String {
        let a = post(s.addr, "", "/logon", &json!({"name": "Setup", "password": s.password}));
        a.cookie(COOKIE).unwrap().to_string()
    }

    #[test]
    fn a_new_prefix_is_set_up_by_the_temporary_user_who_is_then_no_more() {
        let d = std::env::temp_dir().join(format!("drongo-setup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = Prefix::open(&d).unwrap();
        p.set(MANAGER, ADDRESSES, "127.0.0.1:0").unwrap();
        drop(p);
        let s = serve(&d).unwrap();
        assert_eq!(s.password.len(), 14, "{}", s.password);
        assert_eq!(post(s.addr, "", "/logon", &json!({"name": USER, "password": "wrong"})).status, 401);
        assert_eq!(call(s.addr, "", "genesis.status", Value::Null)["server"], "");
        let on = log_on(&s);
        assert_eq!(call(s.addr, &on, "genesis.status", Value::Null)["result"], json!({"done": false}));
        assert_eq!(call(s.addr, &on, "services.list", Value::Null)["error"]["code"], NOT_SET_UP);
        assert_eq!(call(s.addr, &on, "genesis.parseNetwork", json!({"text": "1-34"}))["result"], json!({"network": 134, "text": "0-134"}));
        let mut g = json!({"network": "1-510", "server": "Foxdale", "domain": "", "organization": "OurOrg", "admin": {"name": "Matthew Bennett", "password": "secret"}, "fileService": "Foxdale FS"});
        let r = call(s.addr, &on, "genesis.run", g.clone());
        assert_eq!((&r["error"]["code"], &r["error"]["data"]["field"]), (&json!(methods::INVALID_PARAMS), &json!("domain")), "{r}");
        g["domain"] = json!("OurDomain");
        g["processor"] = json!("01-02-03-04-05-06");
        let r = call(s.addr, &on, "genesis.run", g.clone());
        assert_eq!(r["result"]["server"], "Foxdale:OurDomain:OurOrg", "{r}");
        assert_eq!(r["result"]["network"], 1510);
        assert!(s.done());
        let log_on = json!({"name": USER, "password": s.password}).to_string();
        assert!(Connection::default().post(&s.addr.to_string(), "/logon", &[], log_on.as_bytes(), Duration::from_secs(5)).is_err(), "the temporary user is no more");
        let p = Prefix::open(&d).unwrap();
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
            p.set(MANAGER, ADDRESSES, "127.0.0.1:0").unwrap();
            (d, p)
        };
        let (_, p) = prefix("first");
        let admin = Admin { name: "Blue".into(), password: "secret".into(), description: String::new() };
        genesis::run(&p, &Genesis { network: 1510, adapter: None, server: "One:PARC:Xerox".into(), description: String::new(), admin, file_service: "Files".into() }).unwrap();
        p.set("Network", "Attachment", "Join NetHub").unwrap();
        p.set("Network", "NetHub Address", &hub.addr.to_string()).unwrap();
        p.set_active(crate::catalog::Service::Clearinghouse, true).unwrap();
        let _first = crate::server::Server::start(p).unwrap();
        let (d, p) = prefix("second");
        drop(p);
        let s = serve(&d).unwrap();
        let on = log_on(&s);
        let mut g = json!({"hub": hub.addr.to_string(), "server": "Two", "domain": "PARC", "organization": "Xerox", "admin": {"name": "Blue", "password": "wrong1"}});
        let r = call(s.addr, &on, "genesis.join", g.clone());
        assert_eq!(r["error"]["data"], json!({"field": "admin.name", "reason": "Invalid name and password."}), "{r}");
        g["admin"]["password"] = json!("secret");
        let mut wired = g.clone();
        wired["adapter"] = json!("drongo-no-such-adapter");
        let r = call(s.addr, &on, "genesis.join", wired);
        assert_eq!(r["error"]["data"]["field"], "adapter", "{r}");
        let r = call(s.addr, &on, "genesis.join", g);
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
        let on = |n: u16| format!("localhost:{}", port(&b) - 5 + n);
        assert_eq!(LISTENS.map(|(s, e)| p.get(s, e).unwrap()), [on(4), on(6), on(5), on(7)]);
    }
}
