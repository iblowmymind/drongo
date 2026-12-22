//! The Internetwork Routing Service: circuits to other networks
//! (`irs/config.db`) and the router that forwards XNS packets over them.
//!
//! A Drongo server has no phone lines, so each circuit's line is a TCP
//! connection to another router: a dedicated or manually dialed circuit
//! calls a `host:port` or answers at `:port`, and an auto-dialed one
//! calls the numbers on its phone list (each a `host:port`) in turn.
//! Packets cross a line as a two-byte length and the IDP packet, after a
//! greeting naming each end's router and network.  Routes are learned
//! with the Routing Information Protocol, sent over each circuit every
//! 30 seconds (and on the Ethernet, so workstations learn them too);
//! a route not heard of for 90 seconds, or whose circuit goes down, is
//! dropped.

use crate::prefix::{Db, Error};
use crate::xns::idp::{self, Here};
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

pub type Result<T> = std::result::Result<T, Error>;

/// Error Protocol numbers a router sends (XSIS 028112, 1002B and 1003B).
const DESTINATION_UNREACHABLE: u16 = 0o1002;
const HOP_COUNT_EXCEEDED: u16 = 0o1003;

/// Circuit types, as Add Circuit offers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    X25,
    AutoDialed,
    ManuallyDialed,
    Dedicated,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::X25, Kind::AutoDialed, Kind::ManuallyDialed, Kind::Dedicated];

    pub const fn text(self) -> &'static str {
        match self {
            Kind::X25 => "X.25 SVC",
            Kind::AutoDialed => "Auto-dialed",
            Kind::ManuallyDialed => "Manually dialed",
            Kind::Dedicated => "Dedicated",
        }
    }

    fn code(self) -> i64 {
        match self {
            Kind::X25 => 1,
            Kind::AutoDialed => 2,
            Kind::ManuallyDialed => 3,
            Kind::Dedicated => 4,
        }
    }

    fn from_code(c: i64) -> Kind {
        match c {
            1 => Kind::X25,
            2 => Kind::AutoDialed,
            3 => Kind::ManuallyDialed,
            _ => Kind::Dedicated,
        }
    }
}

/// Line speeds, as Add Circuit offers them.
pub const SPEEDS: &[&str] = &["1200 bps", "2400 bps", "3600 bps", "4800 bps", "7200 bps", "9600 bps", "19200 bps", "28800 bps", "38400 bps", "48000 bps", "56000 bps"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Circuit {
    pub id: i64,
    pub description: String,
    pub kind: Kind,
    pub autostart: bool,
    /// An index into SPEEDS.
    pub speed: u8,
    pub full_duplex: bool,
    /// The clusternet the circuit belongs to, if any.
    pub clusternet: Option<u32>,
    /// Where the line goes: `host:port` to call, `:port` to answer.
    pub line: String,
    /// An auto-dialed circuit's numbers (`host:port`) and their
    /// descriptions, called in turn.
    pub phones: Vec<(String, String)>,
}

impl Default for Circuit {
    fn default() -> Circuit {
        Circuit { id: 0, description: String::new(), kind: Kind::Dedicated, autostart: false, speed: 5, full_duplex: true, clusternet: None, line: String::new(), phones: Vec::new() }
    }
}

impl Circuit {
    /// As circuit lists name it: `Dedicated Line to Headquarters`.
    pub fn label(&self) -> String {
        format!("{} {}", self.kind.text(), self.description)
    }

    /// The addresses to call, in turn; empty when the line answers.
    pub fn calls(&self) -> Vec<String> {
        match self.kind {
            Kind::AutoDialed => self.phones.iter().map(|(n, _)| n.clone()).collect(),
            _ if self.line.starts_with(':') || self.line.is_empty() => Vec::new(),
            _ => vec![self.line.clone()],
        }
    }

    /// Bits a second the line runs at.
    pub fn bps(&self) -> u64 {
        SPEEDS.get(usize::from(self.speed)).and_then(|s| s.split(' ').next()).and_then(|n| n.parse().ok()).unwrap_or(9600)
    }
}

/// Whether a line address is `host:port` or `:port`.
pub fn valid_line(s: &str) -> bool {
    let Some((host, port)) = s.trim().rsplit_once(':') else { return false };
    port.parse::<u16>().is_ok_and(|p| p != 0) && !host.contains(char::is_whitespace)
}

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS circuits (
    id INTEGER PRIMARY KEY AUTOINCREMENT, description TEXT NOT NULL, kind INTEGER NOT NULL, autostart INTEGER NOT NULL,
    speed INTEGER NOT NULL, full_duplex INTEGER NOT NULL, clusternet INTEGER, line TEXT NOT NULL, phones TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS x25 (one INTEGER PRIMARY KEY CHECK (one = 1), line INTEGER NOT NULL, autostart INTEGER NOT NULL,
    speed INTEGER NOT NULL, local_address TEXT NOT NULL, timeout INTEGER NOT NULL, retransmissions INTEGER NOT NULL,
    outstanding INTEGER NOT NULL, network_type INTEGER NOT NULL, protocol_id TEXT NOT NULL, svc_start INTEGER NOT NULL,
    svc_stop INTEGER NOT NULL, description TEXT NOT NULL);";

/// The kinds of public data network an X.25 network can be ("Network
/// types"); Tymnet's suits Ethernet, British Telecom and Uninet too.
pub const NETWORK_TYPES: [&str; 4] = ["Tymnet, Uninet", "Telenet", "DDX", "International DDX"];
/// The speeds an X.25 line runs at: SPEEDS' first six.
pub const X25_SPEEDS: usize = 6;
/// The most X.25 SVCs on the line.
pub const MAX_SVCS: usize = 8;

/// The IRS's X.25 network (Add X.25 Network): the HDLC parameters of its
/// line to the public data network, and the virtual circuits it may use.
/// An IRS has one at most.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct X25Network {
    /// The local port (0-63).
    pub line: u16,
    pub autostart: bool,
    /// An index into SPEEDS, below X25_SPEEDS.
    pub speed: u8,
    /// This end's X.121 address.
    pub local_address: String,
    /// Seconds (3-20).
    pub timeout: u8,
    /// 1-100.
    pub retransmissions: u8,
    /// Frames outstanding (1-7).
    pub outstanding: u8,
    /// An index into NETWORK_TYPES.
    pub network_type: u8,
    /// Eight hex digits.
    pub protocol_id: String,
    pub svc_start: u16,
    pub svc_stop: u16,
    pub description: String,
}

impl Default for X25Network {
    fn default() -> X25Network {
        X25Network { line: 0, autostart: false, speed: 5, local_address: String::new(), timeout: 6, retransmissions: 30, outstanding: 7, network_type: 0, protocol_id: "FFFFFFFF".into(), svc_start: 1, svc_stop: 8, description: String::new() }
    }
}

/// An X.121 address: up to fifteen digits.
pub fn x121_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 15 && s.chars().all(|c| c.is_ascii_digit())
}

/// What a circuit is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Stopped,
    /// Started: calling, or waiting for a call.
    Acquired,
    /// Connected to another router.
    Up { name: String, address: String, net: [u8; 4] },
}

/// A circuit's traffic.
#[derive(Debug, Default)]
pub struct Counters {
    pub packets_sent: AtomicU64,
    pub bytes_sent: AtomicU64,
    pub packets_received: AtomicU64,
    pub bytes_received: AtomicU64,
    pub packets_rejected: AtomicU64,
    pub connections: AtomicU64,
    pub no_answer: AtomicU64,
}

/// The counters' values at one time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub packets_sent: u64,
    pub bytes_sent: u64,
    pub packets_received: u64,
    pub bytes_received: u64,
    pub packets_rejected: u64,
    pub connections: u64,
    pub no_answer: u64,
}

impl Counters {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            packets_sent: self.packets_sent.load(Relaxed),
            bytes_sent: self.bytes_sent.load(Relaxed),
            packets_received: self.packets_received.load(Relaxed),
            bytes_received: self.bytes_received.load(Relaxed),
            packets_rejected: self.packets_rejected.load(Relaxed),
            connections: self.connections.load(Relaxed),
            no_answer: self.no_answer.load(Relaxed),
        }
    }
}

impl Snapshot {
    pub fn since(self, base: Snapshot) -> Snapshot {
        Snapshot {
            packets_sent: self.packets_sent.saturating_sub(base.packets_sent),
            bytes_sent: self.bytes_sent.saturating_sub(base.bytes_sent),
            packets_received: self.packets_received.saturating_sub(base.packets_received),
            bytes_received: self.bytes_received.saturating_sub(base.bytes_received),
            packets_rejected: self.packets_rejected.saturating_sub(base.packets_rejected),
            connections: self.connections.saturating_sub(base.connections),
            no_answer: self.no_answer.saturating_sub(base.no_answer),
        }
    }
}

/// A route to another network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route {
    pub net: [u8; 4],
    /// Hops from here: a neighbour's own network is 2.
    pub delay: u16,
    pub circuit: i64,
    heard: Instant,
}

/// Unreachable, in RIP.
pub const INFINITY: u16 = 16;
const RIP_SOCKET: u16 = 1;
const RIP_RESPONSE: u16 = 2;
const PERIOD: Duration = Duration::from_secs(30);
const EXPIRY: Duration = Duration::from_secs(90);
const GREETING: &[u8; 8] = b"XNS-IRS1";
/// The largest packet a line carries.
const MAX_FRAME: usize = 1500;

/// A started circuit's line.
struct Live {
    state: State,
    stop: Arc<AtomicBool>,
    stream: Option<TcpStream>,
}

type Deliver = Arc<dyn Fn(&[u8]) + Send + Sync>;

pub struct Router {
    db: Db,
    me: Weak<Router>,
    here: Mutex<(Here, String)>,
    live: Mutex<HashMap<i64, Live>>,
    counters: Mutex<HashMap<i64, Arc<Counters>>>,
    routes: Mutex<HashMap<[u8; 4], Route>>,
    deliver: Mutex<Option<Deliver>>,
    pub forwarded_packets: AtomicU64,
    pub forwarded_bytes: AtomicU64,
    /// Reset Statistics Counters: when, the totals then and each
    /// circuit's counters then.
    reset: Mutex<(i64, u64, u64, HashMap<i64, Snapshot>)>,
    ticking: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Router {
    pub fn open(dir: &Path) -> Result<Arc<Router>> {
        std::fs::create_dir_all(dir)?;
        let db = Db::open(&dir.join("config.db"), SCHEMA)?;
        Ok(Arc::new_cyclic(|me| Router {
            db,
            me: me.clone(),
            here: Mutex::new((Here::default(), String::new())),
            live: Mutex::new(HashMap::new()),
            counters: Mutex::new(HashMap::new()),
            routes: Mutex::new(HashMap::new()),
            deliver: Mutex::new(None),
            forwarded_packets: AtomicU64::new(0),
            forwarded_bytes: AtomicU64::new(0),
            reset: Mutex::new((crate::store::now_unix(), 0, 0, HashMap::new())),
            ticking: AtomicBool::new(false),
        }))
    }

    // --- Configuration ---

    pub fn circuits(&self) -> Result<Vec<Circuit>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT id, description, kind, autostart, speed, full_duplex, clusternet, line, phones FROM circuits ORDER BY id")?;
        let rows = q.query_map([], |r| {
            let phones: String = r.get(8)?;
            Ok(Circuit {
                id: r.get(0)?,
                description: r.get(1)?,
                kind: Kind::from_code(r.get(2)?),
                autostart: r.get(3)?,
                speed: r.get(4)?,
                full_duplex: r.get(5)?,
                clusternet: r.get(6)?,
                line: r.get(7)?,
                phones: phones.lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.to_string(), b.to_string())).collect(),
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn x25(&self) -> Result<Option<X25Network>> {
        let c = self.db.lock();
        Ok(c.query_row(
            "SELECT line, autostart, speed, local_address, timeout, retransmissions, outstanding, network_type, protocol_id, svc_start, svc_stop, description FROM x25",
            [],
            |r| {
                Ok(X25Network {
                    line: r.get(0)?,
                    autostart: r.get(1)?,
                    speed: r.get::<_, u8>(2)?.min(X25_SPEEDS as u8 - 1),
                    local_address: r.get(3)?,
                    timeout: r.get(4)?,
                    retransmissions: r.get(5)?,
                    outstanding: r.get(6)?,
                    network_type: r.get::<_, u8>(7)?.min(NETWORK_TYPES.len() as u8 - 1),
                    protocol_id: r.get(8)?,
                    svc_start: r.get(9)?,
                    svc_stop: r.get(10)?,
                    description: r.get(11)?,
                })
            },
        )
        .optional()?)
    }

    /// Define the X.25 network, or replace it.
    pub fn put_x25(&self, n: &X25Network) -> Result<()> {
        self.db.lock().execute(
            "INSERT OR REPLACE INTO x25 (one, line, autostart, speed, local_address, timeout, retransmissions, outstanding, network_type, protocol_id, svc_start, svc_stop, description)
             VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![n.line, n.autostart, n.speed, n.local_address, n.timeout, n.retransmissions, n.outstanding, n.network_type, n.protocol_id, n.svc_start, n.svc_stop, n.description],
        )?;
        Ok(())
    }

    pub fn delete_x25(&self) -> Result<bool> {
        Ok(self.db.lock().execute("DELETE FROM x25", [])? > 0)
    }

    /// The X.25 SVCs defined.
    pub fn svcs(&self) -> Vec<Circuit> {
        self.circuits().unwrap_or_default().into_iter().filter(|c| c.kind == Kind::X25).collect()
    }

    pub fn circuit(&self, id: i64) -> Result<Option<Circuit>> {
        Ok(self.circuits()?.into_iter().find(|c| c.id == id))
    }

    /// Add a circuit (id 0) or replace one; its id.
    pub fn put(&self, c: &Circuit) -> Result<i64> {
        let phones: String = c.phones.iter().map(|(n, d)| format!("{}\t{}\n", n.replace(['\t', '\n'], " "), d.replace(['\t', '\n'], " "))).collect();
        let k = self.db.lock();
        let p = params![c.description, c.kind.code(), c.autostart, c.speed, c.full_duplex, c.clusternet, c.line, phones];
        if c.id == 0 {
            k.execute("INSERT INTO circuits (description, kind, autostart, speed, full_duplex, clusternet, line, phones) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)", p)?;
            Ok(k.last_insert_rowid())
        } else {
            k.execute(
                "UPDATE circuits SET description = ?1, kind = ?2, autostart = ?3, speed = ?4, full_duplex = ?5, clusternet = ?6, line = ?7, phones = ?8 WHERE id = ?9",
                params![c.description, c.kind.code(), c.autostart, c.speed, c.full_duplex, c.clusternet, c.line, phones, c.id],
            )?;
            Ok(c.id)
        }
    }

    pub fn delete(&self, id: i64) -> Result<bool> {
        self.stop(id);
        Ok(self.db.lock().execute("DELETE FROM circuits WHERE id = ?1", params![id])? > 0)
    }

    // --- State ---

    /// The network and processor this router is on, and its name.
    pub fn set_here(&self, here: Here, name: &str) {
        *lock(&self.here) = (here, name.to_string());
    }

    fn here(&self) -> (Here, String) {
        lock(&self.here).clone()
    }

    /// Where packets from circuits for this network go: the local
    /// network's Ethernet (and the server's own services).
    pub fn attach(&self, deliver: Deliver) {
        *lock(&self.deliver) = Some(deliver);
    }

    pub fn state(&self, id: i64) -> State {
        lock(&self.live).get(&id).map_or(State::Stopped, |l| l.state.clone())
    }

    pub fn counters(&self, id: i64) -> Arc<Counters> {
        lock(&self.counters).entry(id).or_default().clone()
    }

    /// The routes known, by network.
    pub fn routes(&self) -> Vec<Route> {
        let mut v: Vec<Route> = lock(&self.routes).values().copied().collect();
        v.sort_by_key(|r| r.net);
        v
    }

    /// Routing Information Protocol entries for the local network: the
    /// routes through circuits.
    pub fn rip_entries(&self) -> Vec<([u8; 4], u16)> {
        self.routes().iter().map(|r| (r.net, r.delay)).collect()
    }

    /// Reset Statistics Counters.
    pub fn reset_statistics(&self) {
        let snaps = lock(&self.counters).iter().map(|(id, c)| (*id, c.snapshot())).collect();
        *lock(&self.reset) = (crate::store::now_unix(), self.forwarded_packets.load(Relaxed), self.forwarded_bytes.load(Relaxed), snaps);
    }

    /// When the counters were last reset, the totals forwarded since, and
    /// a circuit's counters since.
    pub fn since_reset(&self, id: i64) -> (i64, u64, u64, Snapshot) {
        let r = lock(&self.reset);
        let now = self.counters(id).snapshot();
        (r.0, self.forwarded_packets.load(Relaxed).saturating_sub(r.1), self.forwarded_bytes.load(Relaxed).saturating_sub(r.2), now.since(r.3.get(&id).copied().unwrap_or_default()))
    }

    // --- Starting and stopping ---

    /// Start the circuits that start with the service.
    pub fn start_service(&self) {
        for c in self.circuits().unwrap_or_default().into_iter().filter(|c| c.autostart) {
            let _ = self.start(&c);
        }
    }

    pub fn stop_service(&self) {
        let ids: Vec<i64> = lock(&self.live).keys().copied().collect();
        for id in ids {
            self.stop(id);
        }
    }

    /// Start Circuit: acquire the line and keep it up.  An error says why
    /// the line cannot be acquired.
    pub fn start(&self, c: &Circuit) -> std::result::Result<(), String> {
        if c.kind == Kind::X25 && self.x25().ok().flatten().is_none() {
            return Err("No X.25 network has been defined.".into());
        }
        let calls = c.calls();
        let listener = if calls.is_empty() {
            let addr = if c.line.starts_with(':') { format!("0.0.0.0{}", c.line) } else { c.line.clone() };
            let l = TcpListener::bind(&addr).map_err(|e| format!("Cannot answer at {}: {e}", c.line))?;
            l.set_nonblocking(true).map_err(|e| e.to_string())?;
            Some(l)
        } else {
            None
        };
        let stop = Arc::new(AtomicBool::new(false));
        {
            let mut live = lock(&self.live);
            if live.contains_key(&c.id) {
                return Err("Circuit is already started.".into());
            }
            live.insert(c.id, Live { state: State::Acquired, stop: stop.clone(), stream: None });
        }
        self.tick_forever();
        let me = self.me.upgrade().ok_or("the router is gone")?;
        let id = c.id;
        std::thread::Builder::new()
            .name(format!("irs circuit {id}"))
            .spawn(move || me.keep_up(id, calls, listener, &stop))
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Stop Circuit.
    pub fn stop(&self, id: i64) {
        if let Some(l) = lock(&self.live).remove(&id) {
            l.stop.store(true, Relaxed);
            if let Some(s) = l.stream {
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
        }
        self.circuit_down(id);
    }

    fn set_state(&self, id: i64, state: State, stream: Option<TcpStream>) {
        if let Some(l) = lock(&self.live).get_mut(&id) {
            l.state = state;
            l.stream = stream;
        }
    }

    fn circuit_down(&self, id: i64) {
        lock(&self.routes).retain(|_, r| r.circuit != id);
    }

    /// Call or answer until stopped; each connection runs until it drops.
    fn keep_up(&self, id: i64, calls: Vec<String>, listener: Option<TcpListener>, stop: &AtomicBool) {
        let counters = self.counters(id);
        let mut next = 0;
        while !stop.load(Relaxed) {
            let conn = match &listener {
                Some(l) => match l.accept() {
                    Ok((s, _)) => Some(s),
                    Err(_) => {
                        std::thread::sleep(Duration::from_millis(100));
                        continue;
                    }
                },
                None => {
                    let to = &calls[next % calls.len()];
                    next += 1;
                    let s = std::net::ToSocketAddrs::to_socket_addrs(to.as_str()).ok().and_then(|mut a| a.next()).and_then(|a| TcpStream::connect_timeout(&a, Duration::from_secs(5)).ok());
                    if s.is_none() {
                        counters.no_answer.fetch_add(1, Relaxed);
                        for _ in 0..20 {
                            if stop.load(Relaxed) {
                                return;
                            }
                            std::thread::sleep(Duration::from_millis(100));
                        }
                    }
                    s
                }
            };
            let Some(s) = conn else { continue };
            if stop.load(Relaxed) {
                return;
            }
            let _ = s.set_nonblocking(false);
            let _ = self.serve(id, s, stop, &counters);
            self.circuit_down(id);
            self.set_state(id, State::Acquired, None);
        }
    }

    /// Greet the other router, then carry packets until the line drops.
    fn serve(&self, id: i64, mut s: TcpStream, stop: &AtomicBool, counters: &Counters) -> std::io::Result<()> {
        let (here, name) = self.here();
        s.set_nodelay(true)?;
        s.set_write_timeout(Some(Duration::from_secs(10)))?;
        let mut hello = GREETING.to_vec();
        hello.extend_from_slice(&here.net);
        let n = name.as_bytes();
        hello.push(n.len().min(255) as u8);
        hello.extend_from_slice(&n[..n.len().min(255)]);
        s.write_all(&hello)?;
        s.set_read_timeout(Some(Duration::from_secs(10)))?;
        let mut head = [0u8; 13];
        s.read_exact(&mut head)?;
        if &head[..8] != GREETING {
            counters.packets_rejected.fetch_add(1, Relaxed);
            return Ok(());
        }
        let net: [u8; 4] = [head[8], head[9], head[10], head[11]];
        let mut peer = vec![0u8; usize::from(head[12])];
        s.read_exact(&mut peer)?;
        let address = s.peer_addr().map(|a| a.to_string()).unwrap_or_default();
        counters.connections.fetch_add(1, Relaxed);
        self.set_state(id, State::Up { name: String::from_utf8_lossy(&peer).into_owned(), address, net }, Some(s.try_clone()?));
        self.advertise(id);
        // Reads time out now and then so a stop is noticed.
        s.set_read_timeout(Some(Duration::from_millis(500)))?;
        let mut buf = vec![0u8; MAX_FRAME];
        loop {
            if stop.load(Relaxed) {
                return Ok(());
            }
            let mut len = [0u8; 2];
            match s.read_exact(&mut len) {
                Ok(()) => {}
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => continue,
                Err(e) => return Err(e),
            }
            let n = usize::from(u16::from_be_bytes(len));
            if n > MAX_FRAME {
                counters.packets_rejected.fetch_add(1, Relaxed);
                return Ok(());
            }
            s.set_read_timeout(Some(Duration::from_secs(10)))?;
            s.read_exact(&mut buf[..n])?;
            s.set_read_timeout(Some(Duration::from_millis(500)))?;
            counters.packets_received.fetch_add(1, Relaxed);
            counters.bytes_received.fetch_add(n as u64, Relaxed);
            self.arrived(id, &buf[..n], counters);
        }
    }

    // --- Packets ---

    fn send(&self, id: i64, idp: &[u8]) -> bool {
        let stream = lock(&self.live).get(&id).and_then(|l| l.stream.as_ref().and_then(|s| s.try_clone().ok()));
        let Some(mut s) = stream else { return false };
        let mut f = (idp.len() as u16).to_be_bytes().to_vec();
        f.extend_from_slice(idp);
        if s.write_all(&f).is_err() {
            return false;
        }
        let c = self.counters(id);
        c.packets_sent.fetch_add(1, Relaxed);
        c.bytes_sent.fetch_add(idp.len() as u64, Relaxed);
        true
    }

    /// A packet for another network, from the local one or a circuit:
    /// send it on toward that network.  Whether this router took it.
    pub fn forward(&self, idp: &[u8]) -> bool {
        let Some(p) = idp::Packet::parse(idp) else { return false };
        let (here, _) = self.here();
        // A packet for this host is this host's, whatever network it
        // names (Pilot's router input looks at the host first).
        if p.dst.net == [0; 4] || p.dst.net == here.net || p.dst.host == here.host {
            return false;
        }
        // Services 11.2 INRImpl.8: a packet that has crossed 15 routers
        // goes back to its source as hopCountExceeded (1003B), and one
        // for a network with no route as destinationUnreachable (1002B);
        // this router's own packets get neither (without a route they go
        // as they are, to the router the sender chose).
        let from_here = p.src.host == here.host;
        // The hop count is the transport control's low four bits.
        let hops = idp[4] & 0x0f;
        if hops >= 15 {
            if !from_here {
                self.report(idp, here, HOP_COUNT_EXCEEDED);
            }
            return true;
        }
        let Some(route) = lock(&self.routes).get(&p.dst.net).copied() else {
            if from_here {
                return false;
            }
            self.report(idp, here, DESTINATION_UNREACHABLE);
            return true;
        };
        let out = one_hop_on(idp);
        if self.send(route.circuit, &out) {
            self.forwarded_packets.fetch_add(1, Relaxed);
            self.forwarded_bytes.fetch_add(out.len() as u64, Relaxed);
        }
        true
    }

    /// An Error Protocol packet about `idp` back to its source: onto the
    /// local network, or on toward the source's.
    fn report(&self, idp: &[u8], here: Here, code: u16) {
        let Some(e) = crate::xns::error::report(idp, here, code, 0) else { return };
        let Some(p) = idp::Packet::parse(&e) else { return };
        if p.dst.net == here.net {
            let d = lock(&self.deliver).clone();
            if let Some(d) = d {
                d(&e);
            }
        } else {
            self.forward(&e);
        }
    }

    fn arrived(&self, id: i64, pkt: &[u8], counters: &Counters) {
        let Some(p) = idp::Packet::parse(pkt) else {
            counters.packets_rejected.fetch_add(1, Relaxed);
            return;
        };
        let (here, _) = self.here();
        if p.ptype == idp::ROUTING && p.dst.socket == RIP_SOCKET && (p.dst.net == here.net || p.dst.net == [0; 4]) {
            self.learn(id, p.data);
            return;
        }
        if p.dst.net == here.net || p.dst.net == [0; 4] {
            let d = lock(&self.deliver).clone();
            if let Some(d) = d {
                d(pkt);
                self.forwarded_packets.fetch_add(1, Relaxed);
                self.forwarded_bytes.fetch_add(pkt.len() as u64, Relaxed);
            }
        } else if !self.forward(pkt) {
            counters.packets_rejected.fetch_add(1, Relaxed);
        }
    }

    /// A RIP response from the router at the other end of a circuit.
    fn learn(&self, id: i64, data: &[u8]) {
        if data.len() < 2 || u16::from_be_bytes([data[0], data[1]]) != RIP_RESPONSE {
            return;
        }
        let (here, _) = self.here();
        let now = Instant::now();
        let mut routes = lock(&self.routes);
        for e in data[2..].as_chunks::<6>().0 {
            let net = [e[0], e[1], e[2], e[3]];
            let delay = u16::from_be_bytes([e[4], e[5]]).saturating_add(1).min(INFINITY);
            if net == here.net || net == [0; 4] || net == [0xff; 4] {
                continue;
            }
            match routes.get(&net) {
                Some(r) if r.circuit == id && delay >= INFINITY => {
                    routes.remove(&net);
                }
                Some(r) if r.circuit != id && r.delay <= delay => {}
                _ if delay >= INFINITY => {}
                _ => {
                    routes.insert(net, Route { net, delay, circuit: id, heard: now });
                }
            }
        }
    }

    /// The RIP response a circuit is sent: this network, and the routes
    /// not learned from that circuit (split horizon).
    fn rip_for(&self, id: Option<i64>) -> Vec<u8> {
        let (here, _) = self.here();
        let mut body = RIP_RESPONSE.to_be_bytes().to_vec();
        body.extend_from_slice(&here.net);
        body.extend_from_slice(&1u16.to_be_bytes());
        for r in self.routes().iter().filter(|r| Some(r.circuit) != id) {
            body.extend_from_slice(&r.net);
            body.extend_from_slice(&r.delay.to_be_bytes());
        }
        body
    }

    fn advertise(&self, id: i64) {
        let (here, _) = self.here();
        let src = idp::Addr { net: here.net, host: here.host, socket: RIP_SOCKET };
        let dst = idp::Addr { net: [0; 4], host: [0xff; 6], socket: RIP_SOCKET };
        self.send(id, &idp::build(idp::ROUTING, dst, src, &self.rip_for(Some(id))));
    }

    /// Every 30 seconds while circuits run: tell each circuit and the
    /// local network the routes, and forget routes not heard of.
    fn tick_forever(&self) {
        if self.ticking.swap(true, Relaxed) {
            return;
        }
        let me = self.me.clone();
        let _ = std::thread::Builder::new().name("irs routing".into()).spawn(move || loop {
            std::thread::sleep(PERIOD);
            let Some(r) = me.upgrade() else { return };
            r.tick();
        });
    }

    fn tick(&self) {
        lock(&self.routes).retain(|_, r| r.heard.elapsed() < EXPIRY);
        let up: Vec<i64> = lock(&self.live).iter().filter(|(_, l)| matches!(l.state, State::Up { .. })).map(|(id, _)| *id).collect();
        for id in up {
            self.advertise(id);
        }
        if !self.routes().is_empty() {
            let (here, _) = self.here();
            let src = idp::Addr { net: here.net, host: here.host, socket: RIP_SOCKET };
            let dst = idp::Addr { net: here.net, host: [0xff; 6], socket: RIP_SOCKET };
            let d = lock(&self.deliver).clone();
            if let Some(d) = d {
                d(&idp::build(idp::ROUTING, dst, src, &self.rip_for(None)));
            }
        }
    }
}

impl crate::services::Router for Router {
    fn forward(&self, idp: &[u8]) -> bool {
        Router::forward(self, idp)
    }

    fn routes(&self) -> Vec<([u8; 4], u16)> {
        self.rip_entries()
    }

    fn attach(&self, deliver: Deliver) {
        Router::attach(self, deliver);
    }
}

/// A packet as it goes on to the next router: one more in its hop count,
/// and the checksum, where it carries one, made anew. That covers the
/// filler byte after an odd length.
fn one_hop_on(idp: &[u8]) -> Vec<u8> {
    let mut out = idp.to_vec();
    out[4] = (idp[4] & 0xf0) | ((idp[4] & 0x0f) + 1);
    if out[..2] != [0xff; 2] {
        let len = usize::from(u16::from_be_bytes([out[2], out[3]])).next_multiple_of(2).clamp(idp::HEADER, out.len());
        let cs = crate::xns_checksum(&out[2..len]);
        out[..2].copy_from_slice(&cs.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests;
