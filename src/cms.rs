//! The Communications Monitoring Service (CMS): it watches one RS-232-C
//! line of a communication service on the same server and logs what
//! crosses it.  No CMS code survives (Services 11.2, SDS 12 and SDS 14
//! have none); this follows the Communications Monitoring Service 10.0
//! booklet (610E02870) and the 1988 Maintenance Guide.  Drongo's reading
//! of what the booklet leaves open is in docs/COVERAGE.md.
//!
//! Captured data goes into two working logs of fixed-length entries.
//! When the current one is full it is written to the local log file in
//! the server's working directory and the other one takes over; with
//! auto-logging, every Nth local log file is also copied to a File
//! Service directory under the log name and a time stamp.
//!
//! The lines Drongo has are TCP connections: the External Communication
//! Service's ports (host bridges and dial-in callers), and the local port
//! the Remote Batch and 850/860 Gateway Services use.  Each passes what
//! it sends and receives through a [`Tap`].  Drongo has no SNA or X.25
//! software, so only RS-232C monitoring captures anything.

use crate::prefix::{Db, Error};
use rusqlite::{params, OptionalExtension};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

/// The Executive's numbered menus.
macro_rules! menu {
    ($name:ident ($def:ident) { $($v:ident = $label:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($v),+
        }

        impl Default for $name {
            fn default() -> $name {
                $name::$def
            }
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),+];
            pub const LABELS: &'static [&'static str] = &[$($label),+];

            pub fn label(self) -> &'static str {
                Self::LABELS[self.index()]
            }

            pub fn index(self) -> usize {
                Self::ALL.iter().position(|x| *x == self).unwrap_or(0)
            }

            pub fn at(i: usize) -> Option<$name> {
                Self::ALL.get(i).copied()
            }
        }
    };
}

menu!(Protocol (Rs232c) { Sna = "SNA", X25 = "X.25", Rs232c = "RS-232C" });
menu!(Level (PathLuPu) { Sdlc = "SDLC", PathLuPu = "Path Control (LU & PU)", PathPu = "Path Control (PU Only)", All = "All Levels" });
menu!(Format (Hex) { Hex = "HEX", Octal = "OCTAL", Ascii = "ASCII", Ebcdic = "EBCDIC" });

impl Protocol {
    /// The word in a default log name and a log's banner.
    pub fn word(self) -> &'static str {
        match self {
            Protocol::Sna => "SNA",
            Protocol::X25 => "X25",
            Protocol::Rs232c => "RS232C",
        }
    }
}

/// The booklet's ranges.
pub const BYTES: std::ops::RangeInclusive<u16> = 40..=600;
pub const ENTRIES: std::ops::RangeInclusive<u16> = 100..=200;
pub const MAX_COMMENT: usize = 100;
/// The server's local port.
pub const LOCAL_LINE: u16 = 0;

/// Auto-logging: where, how many, how often.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Remote {
    /// `(Service:Domain:Organization)Drawer/Directory`.
    pub dir: String,
    pub max_logs: u32,
    /// Store every Nth local log file.
    pub every: u32,
}

/// The monitoring profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub protocol: Protocol,
    pub level: Level,
    pub bytes: u16,
    pub entries: u16,
    pub comment: String,
    pub statistics: bool,
    pub format: Format,
    pub line: u16,
    pub log_name: String,
    pub remote: Option<Remote>,
    /// Remote log files stored since auto-logging was set.
    pub filed: u32,
    /// The filing threshold was met: auto-logging has stopped.
    pub threshold: bool,
    /// Who set the profile.
    pub set_by: String,
}

impl Default for Profile {
    fn default() -> Profile {
        Profile {
            protocol: Protocol::Rs232c,
            level: Level::default(),
            bytes: 100,
            entries: 100,
            comment: String::new(),
            statistics: false,
            format: Format::Hex,
            line: LOCAL_LINE,
            log_name: default_log_name(Protocol::Rs232c, LOCAL_LINE),
            remote: None,
            filed: 0,
            threshold: false,
            set_by: String::new(),
        }
    }
}

/// The name a log gets until one is set: the protocol and the line.
pub fn default_log_name(p: Protocol, line: u16) -> String {
    format!("{}Log{line}", p.word())
}

fn clean(v: &str, n: usize) -> String {
    v.chars().filter(|c| !c.is_control()).take(n).collect()
}

impl Profile {
    fn text(&self) -> String {
        let r = self.remote.clone().unwrap_or_default();
        format!(
            "protocol={}\nlevel={}\nbytes={}\nentries={}\ncomment={}\nstatistics={}\nformat={}\nline={}\nlog={}\nauto={}\ndir={}\nmax={}\nevery={}\nfiled={}\nthreshold={}\nby={}\n",
            self.protocol.index(),
            self.level.index(),
            self.bytes,
            self.entries,
            self.comment,
            u8::from(self.statistics),
            self.format.index(),
            self.line,
            self.log_name,
            u8::from(self.remote.is_some()),
            r.dir,
            r.max_logs,
            r.every,
            self.filed,
            u8::from(self.threshold),
            self.set_by,
        )
    }

    /// A stored profile; anything missing or out of range is the default.
    pub fn parse(t: &str) -> Profile {
        let m: std::collections::HashMap<&str, &str> = t.lines().take(40).filter_map(|l| l.split_once('=')).collect();
        let s = |k: &str, n: usize| m.get(k).map(|v| clean(v, n)).unwrap_or_default();
        let n = |k: &str| m.get(k).and_then(|v| v.parse::<u32>().ok());
        let d = Profile::default();
        let protocol = n("protocol").and_then(|i| Protocol::at(i as usize)).unwrap_or(d.protocol);
        let line = n("line").and_then(|v| u16::try_from(v).ok()).unwrap_or(d.line);
        let log_name = s("log", 100);
        Profile {
            protocol,
            level: n("level").and_then(|i| Level::at(i as usize)).unwrap_or_default(),
            bytes: n("bytes").and_then(|v| u16::try_from(v).ok()).filter(|v| BYTES.contains(v)).unwrap_or(d.bytes),
            entries: n("entries").and_then(|v| u16::try_from(v).ok()).filter(|v| ENTRIES.contains(v)).unwrap_or(d.entries),
            comment: s("comment", MAX_COMMENT),
            statistics: n("statistics") == Some(1),
            format: n("format").and_then(|i| Format::at(i as usize)).filter(|f| protocol == Protocol::Rs232c || *f == Format::Hex).unwrap_or(Format::Hex),
            line,
            log_name: if log_name.is_empty() { default_log_name(protocol, line) } else { log_name },
            remote: (n("auto") == Some(1)).then(|| Remote { dir: s("dir", 200), max_logs: n("max").unwrap_or(1).max(1), every: n("every").unwrap_or(1).max(1) }),
            filed: n("filed").unwrap_or(0),
            threshold: n("threshold") == Some(1),
            set_by: s("by", 200),
        }
    }
}

/// Which way data crossed the line: Get came in from it, Put went out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Get,
    Put,
}

/// One log entry: the milliseconds since the one before, and at most
/// the profile's bytes per entry of data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub after_ms: u64,
    pub dir: Dir,
    pub data: Vec<u8>,
}

/// Transfers closer together than this in one direction share an entry,
/// as one transducer Get or Put.
const SAME_TRANSFER_MS: u128 = 20;

/// What a log's banner says, fixed when logging starts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Banner {
    pub version: String,
    pub service: String,
    pub server: String,
    pub network: String,
    pub processor: String,
    /// `LocalPort LocalPort` or `Port name` or `CIUPort CIU-A1`.
    pub port: String,
}

/// Logging while the service runs: the two working logs.
#[derive(Default)]
struct Run {
    logging: bool,
    /// Which working log is current (0: Log # 1).
    current: usize,
    /// A working log has been used since the server started.
    used: bool,
    logs: [Vec<Entry>; 2],
    last: Option<Instant>,
    banner: Banner,
    /// The profile logging started with (every Set command stops it).
    profile: Profile,
    /// Local log files written since logging started.
    written: u32,
}

/// The CMS's store (`cms/config.db`): its name and monitoring profile;
/// and while the server runs, the working logs.
pub struct Store {
    db: Db,
    run: Mutex<Run>,
    /// The line being logged, or NOT_LOGGING: what a [`Tap`] checks first.
    watching: AtomicU32,
    /// Remote filing in progress (the "outstanding file operation").
    filing: Mutex<Option<std::thread::JoinHandle<()>>>,
    server: Mutex<Weak<crate::server::Server>>,
}

const NOT_LOGGING: u32 = u32::MAX;

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);";

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Why logging could not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotStarted {
    SnaSoftware,
    X25Software,
}

impl NotStarted {
    pub fn text(self) -> &'static str {
        match self {
            NotStarted::SnaSoftware => "SNA software not loaded.",
            NotStarted::X25Software => "X25 software not loaded.",
        }
    }
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store, Error> {
        std::fs::create_dir_all(dir)?;
        Ok(Store {
            db: Db::open(&dir.join("config.db"), SCHEMA)?,
            run: Mutex::default(),
            watching: AtomicU32::new(NOT_LOGGING),
            filing: Mutex::default(),
            server: Mutex::default(),
        })
    }

    /// The server whose working directory and File Services logs go to.
    pub fn attach(&self, server: Weak<crate::server::Server>) {
        *lock(&self.server) = server;
    }

    fn setting(&self, k: &str) -> Option<String> {
        self.db.lock().query_row("SELECT value FROM settings WHERE key = ?1", params![k], |r| r.get(0)).optional().ok().flatten()
    }

    fn set_setting(&self, k: &str, v: &str) -> Result<(), Error> {
        self.db.lock().execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)", params![k, v])?;
        Ok(())
    }

    pub fn name(&self) -> Option<(String, String)> {
        Some((self.setting("name")?, self.setting("description").unwrap_or_default()))
    }

    pub fn set_name(&self, name: &str, description: &str) -> Result<(), Error> {
        self.set_setting("name", name)?;
        self.set_setting("description", description)
    }

    pub fn profile(&self) -> Profile {
        self.setting("profile").map(|t| Profile::parse(&t)).unwrap_or_default()
    }

    /// Change the profile; logging stops, as every Set command does.
    pub fn set_profile(&self, p: &Profile) -> Result<(), Error> {
        self.stop_logging();
        self.save_profile(p)
    }

    fn save_profile(&self, p: &Profile) -> Result<(), Error> {
        self.set_setting("profile", &p.text())
    }

    /// Start logging into the working log not last used.
    pub fn start_logging(&self, banner: Banner) -> Result<usize, NotStarted> {
        let p = self.profile();
        match p.protocol {
            Protocol::Sna => return Err(NotStarted::SnaSoftware),
            Protocol::X25 => return Err(NotStarted::X25Software),
            Protocol::Rs232c => {}
        }
        let mut r = lock(&self.run);
        if r.used {
            r.current = 1 - r.current;
        }
        r.used = true;
        let c = r.current;
        r.logs[c].clear();
        r.logging = true;
        r.last = None;
        r.written = 0;
        r.banner = banner;
        r.profile = p.clone();
        self.watching.store(u32::from(p.line), Ordering::SeqCst);
        Ok(c)
    }

    pub fn stop_logging(&self) {
        self.watching.store(NOT_LOGGING, Ordering::SeqCst);
        lock(&self.run).logging = false;
    }

    /// The current working log and whether logging into it; None before
    /// any logging since the server started.
    pub fn active(&self) -> Option<(usize, bool)> {
        let r = lock(&self.run);
        r.used.then_some((r.current, r.logging))
    }

    /// A working log's entries.
    pub fn log(&self, i: usize) -> Vec<Entry> {
        lock(&self.run).logs.get(i).cloned().unwrap_or_default()
    }

    pub fn banner(&self) -> Banner {
        lock(&self.run).banner.clone()
    }

    /// Whether remote filing is in progress.
    pub fn filing_busy(&self) -> bool {
        lock(&self.filing).as_ref().is_some_and(|h| !h.is_finished())
    }

    /// Wait for remote filing in progress; true if there was some.
    pub fn complete_filing(&self) -> bool {
        let h = lock(&self.filing).take();
        h.map(std::thread::JoinHandle::join).is_some()
    }

    /// Data crossing `line`, if it is the one being logged.
    pub fn capture(&self, line: u16, dir: Dir, data: &[u8]) {
        if data.is_empty() || self.watching.load(Ordering::Relaxed) != u32::from(line) {
            return;
        }
        let now = Instant::now();
        let mut r = lock(&self.run);
        if !r.logging {
            return;
        }
        let p = r.profile.clone();
        let per = usize::from(p.bytes);
        let since = r.last.map_or(0, |l| now.duration_since(l).as_millis());
        r.last = Some(now);
        let mut rest = data;
        // A transfer close behind the last one in the same direction
        // fills up its entry first.
        let c = r.current;
        if let Some(e) = r.logs[c].last_mut().filter(|e| e.dir == dir && since < SAME_TRANSFER_MS && e.data.len() < per) {
            let take = (per - e.data.len()).min(rest.len());
            e.data.extend_from_slice(&rest[..take]);
            rest = &rest[take..];
        }
        let mut after = u64::try_from(since).unwrap_or(u64::MAX);
        for chunk in rest.chunks(per) {
            let c = r.current;
            if r.logs[c].len() >= usize::from(p.entries) {
                // The full log is written out (it stays readable in its
                // slot until reused) and the other one takes over.
                r.written += 1;
                let (banner, entries, n) = (r.banner.clone(), r.logs[c].clone(), r.written);
                r.current = 1 - c;
                let o = r.current;
                r.logs[o].clear();
                drop(r);
                self.store_local(&p, &banner, &entries, n);
                r = lock(&self.run);
            }
            let c = r.current;
            r.logs[c].push(Entry { after_ms: after, dir, data: chunk.to_vec() });
            after = 0;
        }
    }

    /// A full working log written to the local log file, and with
    /// auto-logging every Nth time copied to the remote directory.
    fn store_local(&self, p: &Profile, banner: &Banner, entries: &[Entry], n: u32) {
        let Some(server) = lock(&self.server).upgrade() else { return };
        let when = crate::exec::format::local_date(crate::store::now_unix());
        let text = render(banner, p, entries, p.format, &format!("{} {when}", p.log_name));
        if let Err(e) = server.boot.put(&p.log_name, text.as_bytes()) {
            server.log_failure(SOURCE, &format!("No attempt to perform remote filing operation. ({e})"));
            return;
        }
        // Auto-logging as stored now: filing may have met the threshold
        // or turned it off since logging started.
        let stored = self.profile();
        let Some(remote) = stored.remote.clone().filter(|_| !stored.threshold) else { return };
        if !n.is_multiple_of(remote.every.max(1)) {
            return;
        }
        // One remote filing at a time: the next waits for the last.
        self.complete_filing();
        let me = Arc::downgrade(&server);
        let (profile, banner, entries) = (p.clone(), banner.clone(), entries.to_vec());
        let h = std::thread::Builder::new().name("cms filing".into()).spawn(move || {
            if let Some(server) = me.upgrade() {
                let _ = file_remote(&server, &profile, &remote, &banner, &entries, None);
            }
        });
        *lock(&self.filing) = h.ok();
    }
}

/// The server log's name for this service.
pub const SOURCE: &str = "Communications Monitoring Service";

/// Copy a working log to `remote`'s directory as the log name plus a time
/// stamp (Save Log gives its own comment).  Counts the file against the
/// filing threshold; a directory that can't be reached turns auto-logging
/// off.  The stored file's name, or the reason.
pub fn file_remote(server: &crate::server::Server, p: &Profile, remote: &Remote, banner: &Banner, entries: &[Entry], comment: Option<&str>) -> Result<String, String> {
    let saving = comment.is_some();
    let stamp = crate::exec::format::local_date(crate::store::now_unix());
    let file = format!("{}{stamp}", p.log_name);
    let mut shown = p.clone();
    if let Some(c) = comment {
        shown.comment = c.to_string();
    }
    let text = render(banner, &shown, entries, p.format, &format!("{}!{file}", remote.dir));
    let who = cms_user(server);
    let r = crate::exec::remote::resolve_for(server, who.as_ref(), &remote.dir).map_err(str::to_string).and_then(|mut place| {
        let filing_who = who.as_ref().map(|u| {
            let n = crate::chs::Name::parse(&u.name, &crate::chs::Name::default());
            [n.organization, n.domain, n.object]
        });
        let r = place.store_typed(&file, text.as_bytes(), crate::xns::filing::tree::now(), filing_who, None);
        place.finish();
        r
    });
    match &r {
        Ok(_) => {
            server.log(SOURCE, &format!("{file}... stored."));
            if !saving {
                let mut now = server.cms.profile();
                now.filed = now.filed.saturating_add(1);
                if now.filed >= remote.max_logs {
                    now.threshold = true;
                    server.log(SOURCE, "Filing threshold reached: auto-logging stopped.");
                }
                let _ = server.cms.save_profile(&now);
            }
        }
        Err(why) if !saving => {
            server.log(SOURCE, why);
            server.log_failure(SOURCE, "Profile ERROR found in Remote Directory...auto logging disabled.");
            let mut now = server.cms.profile();
            now.remote = None;
            now.filed = 0;
            now.threshold = false;
            let _ = server.cms.save_profile(&now);
        }
        Err(_) => {}
    }
    r.map(|()| file)
}

/// The CMS as a Filing client: its own Clearinghouse name and key, so a
/// remote directory's access list decides, as the booklet says.
fn cms_user(server: &crate::server::Server) -> Option<crate::exec::User> {
    let (name, _) = server.cms.name()?;
    let n = crate::chs::Name::parse(&name, &crate::chs::Name::default());
    Some(crate::exec::User { name: n.to_string(), admin: false, key: server.chs.simple_key(&n) })
}

const CONTROL: [&str; 32] = [
    "NUL", "SOH", "STX", "ETX", "EOT", "ENQ", "ACK", "BEL", "BS", "HT", "LF", "VT", "FF", "CR", "SO", "SI", "DLE", "DC1", "DC2", "DC3", "DC4", "NAK", "SYN", "ETB", "CAN", "EM", "SUB", "ESC", "FS", "GS", "RS", "US",
];

/// Data in a display format: hexadecimal and octal digits; ASCII (seven
/// bits, control characters by name, as in the booklet's `<CRLF>`); EBCDIC
/// translated to ASCII first.
pub fn shown(data: &[u8], f: Format) -> String {
    match f {
        Format::Hex => data.iter().map(|b| format!("{b:02X}")).collect(),
        Format::Octal => data.iter().map(|b| format!("{b:03o}")).collect::<Vec<_>>().join(" "),
        Format::Ascii => ascii(data.iter().copied()),
        Format::Ebcdic => ascii(data.iter().map(|&b| crate::rbs::ebcdic::from_ebcdic(b))),
    }
}

fn ascii(data: impl Iterator<Item = u8>) -> String {
    data.map(|b| match b & 0x7f {
        c @ 0..=31 => CONTROL[usize::from(c)].to_string(),
        127 => "DEL".to_string(),
        c => char::from(c).to_string(),
    })
    .collect()
}

/// A log file: the banner (Appendix C), then each entry.
pub fn render(b: &Banner, p: &Profile, entries: &[Entry], f: Format, filed_on: &str) -> String {
    let kind = match p.protocol {
        Protocol::Rs232c => "RS232C".to_string(),
        Protocol::X25 => "X25".to_string(),
        Protocol::Sna => format!("SNA/3270/{}", p.level.label()),
    };
    let mut t = format!(
        "{}\n{} {kind} monitor log of:\n    Server Name: {}\n    Network: {}, Processor: {}\n    Hardware: Drongo ({} {})\n    Network Administrator: {}\nFiled on: {filed_on}\n{}\nData Collected from RS232C {}, Line # {}\n",
        b.version,
        b.service,
        b.server,
        b.network,
        b.processor,
        std::env::consts::OS,
        std::env::consts::ARCH,
        p.set_by,
        p.comment,
        b.port,
        p.line,
    );
    for e in entries {
        let way = match e.dir {
            Dir::Get => "Get",
            Dir::Put => "Put",
        };
        t.push_str(&format!("[T + {} mSec] RS232C Transducer {way}[status = success] [length = {}] <{}>\n", e.after_ms, e.data.len(), shown(&e.data, f)));
    }
    t
}

/// Where one line's traffic goes: nowhere, or the CMS.
#[derive(Clone, Default)]
pub struct Tap {
    cms: Option<Arc<Store>>,
    line: u16,
}

impl Tap {
    pub fn new(cms: Arc<Store>, line: u16) -> Tap {
        Tap { cms: Some(cms), line }
    }

    /// Data that came in from the line.
    pub fn get(&self, data: &[u8]) {
        if let Some(c) = &self.cms {
            c.capture(self.line, Dir::Get, data);
        }
    }

    /// Data sent out on the line.
    pub fn put(&self, data: &[u8]) {
        if let Some(c) = &self.cms {
            c.capture(self.line, Dir::Put, data);
        }
    }
}

/// A binary synchronous line, tapped.
pub struct TappedLine<'a> {
    pub inner: &'a mut dyn crate::rbs::bsc::Line,
    pub tap: Tap,
}

impl crate::rbs::bsc::Line for TappedLine<'_> {
    fn send(&mut self, b: &[u8]) -> std::io::Result<()> {
        self.tap.put(b);
        self.inner.send(b)
    }

    fn next(&mut self, wait: std::time::Duration) -> std::io::Result<Option<u8>> {
        let c = self.inner.next(wait)?;
        if let Some(c) = c {
            self.tap.get(&[c]);
        }
        Ok(c)
    }
}

/// A dial-in caller's terminal, tapped.
pub struct TappedTerm<'a> {
    pub inner: &'a mut dyn crate::exec::term::Term,
    pub tap: Tap,
}

impl crate::exec::term::Term for TappedTerm<'_> {
    fn put(&mut self, s: &str) -> std::io::Result<()> {
        self.tap.put(s.replace('\n', "\r\n").as_bytes());
        self.inner.put(s)
    }

    fn key(&mut self) -> std::io::Result<u8> {
        let k = self.inner.key()?;
        self.tap.get(&[k]);
        Ok(k)
    }

    fn echoes(&self) -> bool {
        self.inner.echoes()
    }

    fn page(&self) -> usize {
        self.inner.page()
    }

    fn put_bytes(&mut self, b: &[u8]) -> std::io::Result<()> {
        self.inner.put_bytes(b)?;
        self.tap.put(b);
        Ok(())
    }

    fn byte_within(&mut self, wait: std::time::Duration) -> std::io::Result<Option<u8>> {
        let b = self.inner.byte_within(wait)?;
        if let Some(b) = b {
            self.tap.get(&[b]);
        }
        Ok(b)
    }
    fn key_within(&mut self, wait: std::time::Duration) -> std::io::Result<Option<u8>> {
        let k = self.inner.key_within(wait)?;
        if let Some(k) = k {
            self.tap.get(&[k]);
        }
        Ok(k)
    }
}

#[cfg(test)]
mod tests;
