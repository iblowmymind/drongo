//! The 850/860 Gateway Service (GWS): a dial-in BSC line for Xerox 850
//! and 860 word processors.  Documents an 860 sends become mail for the
//! mail clerk, who forwards them; an 860 polls with `name/password` to
//! take a user's mail.  No GWS code survives (Services 11.2, SDS 12, SDS
//! 14), so this follows the 850/860 Gateway Service 10.0 booklet
//! (610E02830) and the 1988 Maintenance Guide and Activities Guide; the
//! 860's own framing of its identification and polls is not described
//! anywhere found, and Drongo's reading of it is in docs/COVERAGE.md.
//!
//! The line is a TCP connection carrying BSC characters (see
//! [`crate::rbs::bsc`]); the GWS answers calls at its line address.

use crate::prefix::{Db, Error};
use crate::rbs::bsc::{self, Frame, Station};
use crate::rbs::{ebcdic, Duplex};
use crate::server::Server;
use rusqlite::{params, OptionalExtension};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The line speeds Add Configuration offers.
pub const SPEEDS: &[&str] = &["300 bps", "600 bps", "1200 bps", "2400 bps", "3600 bps", "4800 bps", "7200 bps", "9600 bps"];
/// How long the GWS waits for the 860 (data, polls or acceptance): two
/// minutes, the booklet's get, put and control timeouts.
pub const TIMEOUT: Duration = Duration::from_secs(120);
/// EBCDIC BEL, an audible signal.
const BEL: u8 = 0x2f;

/// The configuration: the mail clerk and the port.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    /// `object:domain:organization`.
    pub clerk: String,
    pub duplex: Duplex,
    /// An index into SPEEDS.
    pub speed: usize,
    /// Drongo's: where calls are answered (`host:port`).
    pub address: String,
}

impl Config {
    fn text(&self) -> String {
        format!("clerk={}\nduplex={}\nspeed={}\naddress={}\n", self.clerk, self.duplex.index(), self.speed, self.address)
    }

    pub fn parse(t: &str) -> Config {
        let m: std::collections::HashMap<&str, &str> = t.lines().take(20).filter_map(|l| l.split_once('=')).collect();
        let s = |k: &str| m.get(k).map(|v| v.chars().filter(|c| !c.is_control()).take(200).collect()).unwrap_or_default();
        let i = |k: &str| m.get(k).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        Config { clerk: s("clerk"), duplex: Duplex::at(i("duplex")).unwrap_or_default(), speed: i("speed").min(SPEEDS.len() - 1), address: s("address") }
    }
}

/// The state of the line, as List Configuration names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LineState {
    #[default]
    Idle,
    Awaiting,
    Active,
}

impl LineState {
    pub fn words(self) -> &'static str {
        match self {
            LineState::Idle => "is idle",
            LineState::Awaiting => "is awaiting incoming calls",
            LineState::Active => "is active",
        }
    }
}

/// List Configuration's statistics, in its order.
macro_rules! stats {
    ($($f:ident => $text:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct Stats {
            $(pub $f: u64),+
        }

        impl Stats {
            /// Each statistic with its words.
            pub fn lines(&self) -> Vec<(u64, &'static str)> {
                vec![$((self.$f, $text)),+]
            }

            /// Each statistic with its field's name.
            pub fn named(&self) -> Vec<(&'static str, u64)> {
                vec![$((stringify!($f), self.$f)),+]
            }
        }
    };
}

stats!(
    sessions => "total sessions",
    blocks_sent => "total blocks sent",
    naks_received => "total send blocks NAK'd by remote",
    ttds_sent => "TTDs sent",
    blocks_received => "good data blocks received",
    waks_sent => "WAKs sent",
    enqs_sent => "ENQs sent",
    enqs_received => "ENQs received",
    checksum_errors => "received checksum errors",
    garbled => "garbled data errors",
    audible => "audible signals received",
    invalid_ids => "invalid terminal IDs received",
    open_folder_failures => "open mail folder failures",
    delete_failures => "delete mail failures",
    deliver_failures => "deliver mail failures",
    translation_failures => "850 to 860 translation filter logic failures",
    format_850 => "850 format errors",
    format_860 => "860 format errors",
    gets_aborted => "gets aborted",
    get_timeouts => "get timeouts",
    security_ids => "security IDs received",
    invalid_polls => "invalid file polls received",
    search_failures => "mail folder search failures",
    clearinghouse_down => "clearinghouse down",
    puts_aborted => "puts aborted",
    put_timeouts => "put timeouts",
    remote_disconnects => "remote disconnects",
    control_timeouts => "control send timeouts",
    create_failures => "create failures",
    create_timeouts => "create timeouts",
    unexpected_controls => "unexpected controls received",
    unexpected_behavior => "unexpected remote behavior",
);

impl Stats {
    /// Whether List Configuration always shows a statistic (the booklet:
    /// sessions, blocks sent and good blocks received).
    pub fn always(text: &str) -> bool {
        matches!(text, "total sessions" | "total blocks sent" | "good data blocks received")
    }
}

struct Worker {
    stop: Arc<AtomicBool>,
    handle: std::thread::JoinHandle<()>,
}

/// The GWS's store (`gws/config.db`): its name and configuration; and
/// while it runs, the line's state and the statistics.
pub struct Store {
    db: Db,
    state: Mutex<LineState>,
    stats: Mutex<Stats>,
    worker: Mutex<Option<Worker>>,
}

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);";

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store, Error> {
        std::fs::create_dir_all(dir)?;
        Ok(Store { db: Db::open(&dir.join("config.db"), SCHEMA)?, state: Mutex::default(), stats: Mutex::default(), worker: Mutex::default() })
    }

    fn setting(&self, k: &str) -> Option<String> {
        self.db.lock().query_row("SELECT value FROM settings WHERE key = ?1", params![k], |r| r.get(0)).optional().ok().flatten()
    }

    fn set_setting(&self, k: &str, v: Option<&str>) -> Result<(), Error> {
        let c = self.db.lock();
        match v {
            Some(v) => c.execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)", params![k, v])?,
            None => c.execute("DELETE FROM settings WHERE key = ?1", params![k])?,
        };
        Ok(())
    }

    pub fn name(&self) -> Option<(String, String)> {
        Some((self.setting("name")?, self.setting("description").unwrap_or_default()))
    }

    pub fn set_name(&self, name: &str, description: &str) -> Result<(), Error> {
        self.set_setting("name", Some(name))?;
        self.set_setting("description", Some(description))
    }

    pub fn config(&self) -> Option<Config> {
        self.setting("config").map(|t| Config::parse(&t))
    }

    pub fn set_config(&self, c: Option<&Config>) -> Result<(), Error> {
        self.set_setting("config", c.map(Config::text).as_deref())
    }

    pub fn state(&self) -> LineState {
        *lock(&self.state)
    }

    fn set_state(&self, s: LineState) {
        *lock(&self.state) = s;
    }

    pub fn stats(&self) -> std::sync::MutexGuard<'_, Stats> {
        lock(&self.stats)
    }

    /// The service starts: statistics reset (the booklet: at each boot or
    /// restart) and, configured, the line answered.
    pub fn start(&self, server: &Arc<Server>) {
        self.stop(true);
        *self.stats() = Stats::default();
        let Some(c) = self.config() else { return self.set_state(LineState::Idle) };
        let listener = match TcpListener::bind(c.address.as_str()) {
            Ok(l) => l,
            Err(_) => {
                self.stats().create_failures += 1;
                return self.set_state(LineState::Idle);
            }
        };
        let _ = listener.set_nonblocking(true);
        self.set_state(LineState::Awaiting);
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, me) = (stop.clone(), server.clone());
        if let Ok(handle) = std::thread::Builder::new().name("gws".into()).spawn(move || answer(&me, &listener, &c, &flag)) {
            *lock(&self.worker) = Some(Worker { stop, handle });
        }
    }

    /// Stop answering; with `wait`, until the line is given up (never
    /// while holding the server's lock).
    pub fn stop(&self, wait: bool) {
        let w = lock(&self.worker).take();
        if let Some(w) = w {
            w.stop.store(true, Ordering::SeqCst);
            if wait {
                let _ = w.handle.join();
            }
        }
        self.set_state(LineState::Idle);
    }
}

/// Answer calls, one at a time.
fn answer(server: &Arc<Server>, l: &TcpListener, c: &Config, stop: &AtomicBool) {
    while !stop.load(Ordering::SeqCst) {
        match l.accept() {
            Ok((s, _)) => {
                let _ = s.set_nonblocking(false);
                let _ = s.set_nodelay(true);
                server.gws.set_state(LineState::Active);
                session(server, c, s, stop);
                server.gws.set_state(LineState::Awaiting);
            }
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// A poll: `name/password`, in the text of a block.
pub fn parse_poll(text: &str) -> Option<(String, String)> {
    let t = text.trim();
    let (n, p) = t.split_once('/')?;
    (!n.trim().is_empty() && !p.contains('/') && !t.contains(['\r', '\n'])).then(|| (n.trim().to_string(), p.to_string()))
}

/// Whether a terminal ID names an 850 or 860 (EBCDIC or ASCII digits).
pub fn identifies(id: &[u8]) -> bool {
    let ascii: Vec<u8> = id.iter().map(|&b| if (0xf0..=0xf9).contains(&b) { ebcdic::from_ebcdic(b) } else { b }).collect();
    ascii.windows(3).any(|w| w == b"850" || w == b"860")
}

fn text_of(f: &bsc::Received) -> String {
    if f.transparent {
        f.blocks.concat().iter().map(|&b| char::from(b)).collect()
    } else {
        let (_, recs) = bsc::records(&f.blocks);
        let lines: Vec<String> = recs.iter().map(|r| r.iter().map(|&b| char::from(ebcdic::from_ebcdic(b))).collect()).collect();
        lines.join("\r")
    }
}

/// One caller.
fn session(server: &Arc<Server>, c: &Config, mut line: TcpStream, stop: &AtomicBool) {
    server.gws.stats().sessions += 1;
    let mut tapped = crate::cms::TappedLine { inner: &mut line, tap: crate::cms::Tap::new(server.cms.clone(), crate::cms::LOCAL_LINE) };
    let mut st = Station { line: &mut tapped, primary: false, counts: bsc::Counts::default() };
    let mut identified = false;
    while !stop.load(Ordering::SeqCst) {
        match bsc::read_frame(st.line, TIMEOUT) {
            Ok(None) => {
                server.gws.stats().get_timeouts += 1;
                break;
            }
            Err(_) => break,
            Ok(Some(Frame::Enq)) => {
                identified = true;
                match st.receive() {
                    Ok(files) => {
                        if !take(server, c, &mut st, files) {
                            break;
                        }
                    }
                    Err(_) => {
                        server.gws.stats().gets_aborted += 1;
                        break;
                    }
                }
            }
            Ok(Some(Frame::Id(id))) => {
                if identifies(&id) {
                    identified = true;
                }
                st.counts.enqs_received += 1;
                match st.receive() {
                    Ok(files) => {
                        if !take(server, c, &mut st, files) {
                            break;
                        }
                    }
                    Err(_) => {
                        server.gws.stats().gets_aborted += 1;
                        break;
                    }
                }
            }
            Ok(Some(Frame::DisconnectRequest)) => {
                server.gws.stats().remote_disconnects += 1;
                break;
            }
            Ok(Some(Frame::Garbled)) => st.counts.garbled += 1,
            Ok(Some(_)) => server.gws.stats().unexpected_controls += 1,
        }
    }
    if !identified {
        server.gws.stats().invalid_ids += 1;
    }
    let counts = st.counts;
    let _ = line.shutdown(std::net::Shutdown::Both);
    let mut s = server.gws.stats();
    s.blocks_sent += counts.blocks_sent;
    s.naks_received += counts.naks_received;
    s.blocks_received += counts.blocks_received;
    s.enqs_sent += counts.enqs_sent;
    s.enqs_received += counts.enqs_received;
    s.garbled += counts.garbled;
}

/// What the 860 sent: polls answered with the user's mail, documents
/// delivered to the mail clerk.  False when the line failed.
fn take(server: &Server, c: &Config, st: &mut Station<'_>, files: Vec<bsc::Received>) -> bool {
    for f in files {
        let text = text_of(&f);
        if text.bytes().any(|b| b == BEL) || f.blocks.iter().flatten().any(|&b| b == BEL && !f.transparent) {
            server.gws.stats().audible += 1;
        }
        if let Some((user, password)) = (!f.transparent).then(|| parse_poll(&text)).flatten() {
            if !send_mail(server, st, &user, &password) {
                return false;
            }
            continue;
        }
        if text.contains('/') && text.len() < 100 && !text.contains('\r') {
            server.gws.stats().invalid_polls += 1;
        }
        let from = server.gws.name().map_or_else(|| server.name(), |(n, _)| n);
        if !server.send_mail(&from, "850/860 Gateway Service document", &text, std::slice::from_ref(&c.clerk)).is_ok_and(|bad| bad.is_empty()) {
            server.gws.stats().deliver_failures += 1;
        }
    }
    true
}

/// Send a user's mail to the 860, each message deleted once sent.
fn send_mail(server: &Server, st: &mut Station<'_>, user: &str, password: &str) -> bool {
    let (d, o) = server.domain();
    let name = crate::chs::Name::parse(user, &crate::chs::Name::new("", &d, &o));
    let Some(who) = server.chs.distinguished(&name).filter(|n| server.chs.check_password(n, password)) else {
        server.gws.stats().search_failures += 1;
        return true;
    };
    let mailbox = who.to_string();
    let Ok(deliveries) = server.mail.deliveries(&mailbox) else {
        server.gws.stats().open_folder_failures += 1;
        return true;
    };
    for d in deliveries {
        let text = server.mail.part(&d.message, 1).map(|b| crate::mail::format::note_text(&b)).unwrap_or_default();
        let lines: Vec<Vec<u8>> = text.split(['\r', '\n']).map(|l| l.bytes().map(ebcdic::to_ebcdic).collect()).collect();
        let blocks = bsc::blocks(&lines, 512);
        let sent = st.bid().and_then(|()| st.send_blocks(&blocks));
        let _ = st.end();
        if sent.is_err() {
            let mut s = server.gws.stats();
            s.puts_aborted += 1;
            if sent == Err(bsc::Failed::NoAnswer) {
                s.put_timeouts += 1;
            }
            return false;
        }
        if server.mail.delete(&mailbox, d.index, d.index).is_err() {
            server.gws.stats().delete_failures += 1;
        }
    }
    true
}

#[cfg(test)]
mod tests;
