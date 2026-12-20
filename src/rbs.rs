//! The Remote Batch Service (RBS): jobs between the network's File
//! Service and an IBM host or word processor over a binary synchronous
//! line, the RBS emulating a 2770, 2780 or 3780 remote batch terminal.
//! No RBS code survives (Services 11.2, SDS 12 and SDS 14 have none);
//! this follows the Services 11 manuals (notes in docs/audit/rbs.md).
//!
//! A job ("task") is a folder a user puts in a partner's job submission
//! drawer: an instructions document whose lines name what to send and
//! how (`DP: Payroll`), and the documents themselves.  What the partner
//! sends back lands in its output drawer.
//!
//! The RS-232-C line is a TCP connection carrying BSC characters as the
//! Hercules emulator's 2703 BSC adapter does, so an emulated MVS (JES2
//! RJE) or VM (RSCS) line is a partner.

pub mod bsc;
pub mod ebcdic;
pub mod run;

use crate::prefix::{Db, Error};
use rusqlite::{params, OptionalExtension};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Enums whose values are numbered choices on an Executive menu.
macro_rules! choices {
    ($(#[$m:meta])* $name:ident ($def:ident) { $($v:ident = $label:literal),+ $(,)? }) => {
        $(#[$m])*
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

            /// The menu label.
            pub fn label(self) -> &'static str {
                Self::LABELS[self.index()]
            }

            pub fn index(self) -> usize {
                Self::ALL.iter().position(|x| *x == self).unwrap_or(0)
            }

            /// The value at a menu index (from 0).
            pub fn at(i: usize) -> Option<$name> {
                Self::ALL.get(i).copied()
            }
        }
    };
}

choices!(
    /// How received data is taken, or how a document is sent.
    Interp (Dp) { Dp = "interpret as DP", Wp = "interpret as WP", Xns = "interpret as XNS", Uninterpreted = "uninterpreted (unknown format)" }
);

impl Interp {
    /// The file type in a received file's name, and the instructions
    /// document's word for it.
    pub fn word(self) -> &'static str {
        match self {
            Interp::Dp => "DP",
            Interp::Wp => "WP",
            Interp::Xns => "XNS",
            Interp::Uninterpreted => "Foreign",
        }
    }
}

choices!(LineUsage (Dedicated) { Dedicated = "dedicated", AutomaticDialing = "automatic dialing", ManualDialing = "manual dialing", AnswerOnly = "answer only" });
choices!(StationType (Primary) { Primary = "primary", Secondary = "secondary" });
choices!(Device (D3780) { D2770 = "2770", D2780 = "2780", D3780 = "3780" });
choices!(Peer (Mainframe) { Mainframe = "mainframe", WordProcessor = "word processor", Ibm5520 = "IBM 5520 Processor" });
choices!(Spooler (Jes) { Jes = "JES (MVS)", Power = "POWER (DOS/VSE)", Rscs = "RSCS (VM/370)", Other = "Other" });
choices!(Bid (NakAck) { NakAck = "NAK/ACK", WackAck = "WACK/ACK" });
choices!(Duplex (Full) { Full = "full duplex", Half = "half duplex" });
choices!(Speed (B9600) { B1200 = "1200 bps", B2400 = "2400 bps", B3600 = "3600 bps", B4800 = "4800 bps", B7200 = "7200 bps", B9600 = "9600 bps" });

impl Device {
    /// The block size a device uses unless told (the Activities Guide:
    /// 400 bytes for the 2780, 512 for the 3780).
    pub fn block(self) -> u16 {
        match self {
            Device::D2770 => 256,
            Device::D2780 => 400,
            Device::D3780 => 512,
        }
    }
}

/// The Filing type a file received uninterpreted is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FileType {
    Text,
    #[default]
    Unspecified,
    User(u32),
}

impl FileType {
    pub fn code(self) -> u32 {
        match self {
            FileType::Text => crate::xns::filing::attributes::T_TEXT,
            FileType::Unspecified => crate::xns::filing::attributes::T_UNSPECIFIED,
            FileType::User(n) => n,
        }
    }
}

/// How data received is taken (Set Interpretation changes it until the
/// service stops).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Interpretation {
    pub default: Interp,
    /// For uninterpreted data.
    pub file_type: FileType,
    /// The print (DC1) and punch (DC2) interpretations, when component
    /// selection codes come first.
    pub dcn: Option<(Interp, Interp)>,
    /// End each file sent with ETX.
    pub etx: bool,
}

/// A communication partner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Partner {
    pub name: String,
    pub description: String,
    /// Unix seconds.
    pub modified: i64,
    pub file_service: String,
    pub submission: String,
    /// Minutes between checks of the submission drawer.
    pub check: u8,
    pub output: String,
    pub usage: LineUsage,
    /// Hours of operation, minutes since midnight.
    pub hours: Option<(u16, u16)>,
    /// Dialing lines: jobs waiting, and minutes, before calling again.
    pub recreate: (u16, u8),
    /// Seconds of inactivity before the line is dropped.
    pub inactivity: Option<u16>,
    /// Automatic dialing: the number (`host:port`, or `ip*ip*ip*ip*port`
    /// as Hercules' dial digits).
    pub phone: String,
    pub ids: Option<(String, String)>,
    pub station: StationType,
    pub device: Device,
    pub peer: Peer,
    pub spooler: Spooler,
    pub signon: Option<(String, String)>,
    pub bid: Bid,
    pub block: u16,
    pub interpretation: Interpretation,
    /// Started with the service without asking.
    pub default_option: bool,
}

impl Default for Partner {
    fn default() -> Partner {
        Partner {
            name: String::new(),
            description: String::new(),
            modified: 0,
            file_service: String::new(),
            submission: String::new(),
            check: 1,
            output: String::new(),
            usage: LineUsage::Dedicated,
            hours: None,
            recreate: (1, 15),
            inactivity: None,
            phone: String::new(),
            ids: None,
            station: StationType::Primary,
            device: Device::D3780,
            peer: Peer::Mainframe,
            spooler: Spooler::Jes,
            signon: None,
            bid: Bid::NakAck,
            block: 512,
            interpretation: Interpretation::default(),
            default_option: false,
        }
    }
}

/// The longest field kept, in characters.
const MAX_FIELD: usize = 200;

fn field(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(MAX_FIELD).collect()
}

impl Partner {
    /// The partner as stored: `key=value` lines.
    pub fn text(&self) -> String {
        let mut v: Vec<(String, String)> = vec![
            ("name".into(), self.name.clone()),
            ("description".into(), self.description.clone()),
            ("modified".into(), self.modified.to_string()),
            ("fileService".into(), self.file_service.clone()),
            ("submission".into(), self.submission.clone()),
            ("check".into(), self.check.to_string()),
            ("output".into(), self.output.clone()),
            ("usage".into(), self.usage.index().to_string()),
            ("recreateJobs".into(), self.recreate.0.to_string()),
            ("recreateMinutes".into(), self.recreate.1.to_string()),
            ("phone".into(), self.phone.clone()),
            ("station".into(), self.station.index().to_string()),
            ("device".into(), self.device.index().to_string()),
            ("peer".into(), self.peer.index().to_string()),
            ("spooler".into(), self.spooler.index().to_string()),
            ("bid".into(), self.bid.index().to_string()),
            ("block".into(), self.block.to_string()),
            ("interpretation".into(), self.interpretation.default.index().to_string()),
            ("etx".into(), u8::from(self.interpretation.etx).to_string()),
            ("defaultOption".into(), u8::from(self.default_option).to_string()),
        ];
        match self.interpretation.file_type {
            FileType::Text => v.push(("fileType".into(), "text".into())),
            FileType::Unspecified => v.push(("fileType".into(), "unspecified".into())),
            FileType::User(n) => v.push(("fileType".into(), n.to_string())),
        }
        if let Some((a, b)) = self.hours {
            v.push(("hoursStart".into(), a.to_string()));
            v.push(("hoursEnd".into(), b.to_string()));
        }
        if let Some(n) = self.inactivity {
            v.push(("inactivity".into(), n.to_string()));
        }
        if let Some((t, u)) = &self.ids {
            v.push(("terminal".into(), t.clone()));
            v.push(("security".into(), u.clone()));
        }
        if let Some((on, off)) = &self.signon {
            v.push(("signon".into(), on.clone()));
            v.push(("signoff".into(), off.clone()));
        }
        if let Some((p, q)) = self.interpretation.dcn {
            v.push(("dc1".into(), p.index().to_string()));
            v.push(("dc2".into(), q.index().to_string()));
        }
        v.into_iter().map(|(k, x)| format!("{k}={}\n", field(&x))).collect()
    }

    /// A stored partner; what is missing or wrong takes its default.
    pub fn parse(t: &str) -> Partner {
        let m: std::collections::HashMap<&str, &str> = t.lines().take(100).filter_map(|l| l.split_once('=')).collect();
        let s = |k: &str| m.get(k).map(|v| field(v)).unwrap_or_default();
        let n = |k: &str| m.get(k).and_then(|v| v.parse::<i64>().ok());
        let i = |k: &str| n(k).and_then(|x| usize::try_from(x).ok()).unwrap_or(0);
        let d = Partner::default();
        let small = |k: &str, lo: i64, hi: i64, def: i64| n(k).filter(|x| (lo..=hi).contains(x)).unwrap_or(def);
        let file_type = match m.get("fileType").copied() {
            Some("text") => FileType::Text,
            Some(x) => x.parse().map_or(FileType::Unspecified, FileType::User),
            None => FileType::Unspecified,
        };
        let pair = |a: &str, b: &str| m.contains_key(a).then(|| (s(a), s(b)));
        Partner {
            name: s("name"),
            description: s("description"),
            modified: n("modified").unwrap_or(0),
            file_service: s("fileService"),
            submission: s("submission"),
            check: small("check", 1, 59, 1) as u8,
            output: s("output"),
            usage: LineUsage::at(i("usage")).unwrap_or(d.usage),
            hours: match (n("hoursStart"), n("hoursEnd")) {
                (Some(a), Some(b)) if (0..1440).contains(&a) && (0..1440).contains(&b) => Some((a as u16, b as u16)),
                _ => None,
            },
            recreate: (small("recreateJobs", 1, 32767, 1) as u16, small("recreateMinutes", 1, 59, 15) as u8),
            inactivity: n("inactivity").filter(|x| (15..=32767).contains(x)).map(|x| x as u16),
            phone: s("phone"),
            ids: pair("terminal", "security"),
            station: StationType::at(i("station")).unwrap_or(d.station),
            device: Device::at(i("device")).unwrap_or(d.device),
            peer: Peer::at(i("peer")).unwrap_or(d.peer),
            spooler: Spooler::at(i("spooler")).unwrap_or(d.spooler),
            signon: pair("signon", "signoff"),
            bid: Bid::at(i("bid")).unwrap_or(d.bid),
            block: small("block", 64, 4096, 512) as u16,
            interpretation: Interpretation {
                default: Interp::at(i("interpretation")).unwrap_or_default(),
                file_type,
                dcn: match (n("dc1"), n("dc2")) {
                    (Some(a), Some(b)) => Some((Interp::at(a as usize).unwrap_or_default(), Interp::at(b as usize).unwrap_or_default())),
                    _ => None,
                },
                etx: n("etx") == Some(1),
            },
            default_option: n("defaultOption") == Some(1),
        }
    }
}

/// The RBS's RS-232-C port.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Port {
    pub name: String,
    pub description: String,
    pub duplex: Duplex,
    pub autodialer: bool,
    pub speed: Speed,
    pub autostart: bool,
    /// Drongo's: where the line is.  A dedicated line connects to it,
    /// an answer-only or manual-dialing line listens on it.
    pub address: String,
}

impl Port {
    fn text(&self) -> String {
        format!(
            "name={}\ndescription={}\nduplex={}\nautodialer={}\nspeed={}\nautostart={}\naddress={}\n",
            field(&self.name),
            field(&self.description),
            self.duplex.index(),
            u8::from(self.autodialer),
            self.speed.index(),
            u8::from(self.autostart),
            field(&self.address)
        )
    }

    fn parse(t: &str) -> Port {
        let m: std::collections::HashMap<&str, &str> = t.lines().take(20).filter_map(|l| l.split_once('=')).collect();
        let s = |k: &str| m.get(k).map(|v| field(v)).unwrap_or_default();
        let i = |k: &str| m.get(k).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        Port {
            name: s("name"),
            description: s("description"),
            duplex: Duplex::at(i("duplex")).unwrap_or_default(),
            autodialer: i("autodialer") == 1,
            speed: Speed::at(i("speed")).unwrap_or_default(),
            autostart: i("autostart") == 1,
            address: s("address"),
        }
    }
}

/// Counters, as Show Statistics lists them.
macro_rules! counters {
    ($($f:ident),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct Counts {
            $(pub $f: u64),+
        }

        impl Counts {
            /// What has happened since `o` was taken.
            pub fn since(&self, o: &Counts) -> Counts {
                Counts { $($f: self.$f.saturating_sub(o.$f)),+ }
            }

            /// Each count with its field's name.
            pub fn named(&self) -> Vec<(&'static str, u64)> {
                vec![$((stringify!($f), self.$f)),+]
            }
        }
    };
}

counters!(
    jobs_sent, wp_sent, dp_sent, xns_sent, raw_sent, largest_sent,
    jobs_received, wp_received, dp_received, xns_received, raw_received, largest_received,
    aborted, aborted_receiving, aborted_sending, aborted_filing, aborted_user,
    connect_seconds, connections, attempts, bytes_sent, bytes_received, comm_errors, inactive_closes,
    naks_received, ttds_sent, enqs_sent, blocks_sent, waks_sent, enqs_received, blocks_received, checksum_errors, garbled,
    converted, fs_unavailable, filing_errors,
    bin_samples, bin_total, bin_max, send_waits, send_wait_seconds, receive_waits, receive_wait_seconds,
    scratch_max, scratch_short,
    fetch_seconds, send_seconds, receive_seconds, store_seconds,
);

impl Counts {
    /// Add a BSC line's counts.
    pub fn add_line(&mut self, c: &bsc::Counts) {
        self.naks_received += c.naks_received;
        self.enqs_sent += c.enqs_sent;
        self.blocks_sent += c.blocks_sent;
        self.waks_sent += c.waks_sent;
        self.enqs_received += c.enqs_received;
        self.blocks_received += c.blocks_received;
        self.garbled += c.garbled;
        self.bytes_sent += c.bytes_sent;
        self.bytes_received += c.bytes_received;
    }

    pub fn sent(&mut self, how: Interp, size: u64) {
        self.jobs_sent += 1;
        match how {
            Interp::Dp => self.dp_sent += 1,
            Interp::Wp => self.wp_sent += 1,
            Interp::Xns => self.xns_sent += 1,
            Interp::Uninterpreted => self.raw_sent += 1,
        }
        self.largest_sent = self.largest_sent.max(size);
    }

    pub fn received(&mut self, how: Interp, size: u64) {
        self.jobs_received += 1;
        match how {
            Interp::Dp => self.dp_received += 1,
            Interp::Wp => self.wp_received += 1,
            Interp::Xns => self.xns_received += 1,
            Interp::Uninterpreted => self.raw_received += 1,
        }
        self.largest_received = self.largest_received.max(size);
    }
}

/// Statistics: the counts, and when things happened.
#[derive(Clone, Debug, Default)]
pub struct Statistics {
    pub counts: Counts,
    /// The counts at the last reset, and when it was.
    pub base: Counts,
    pub reset_at: i64,
    pub started: i64,
    /// When the current connection was made.
    pub connected_since: Option<i64>,
    /// When the input bin first held its most.
    pub bin_max_at: Option<i64>,
}

/// The partner the service runs with, and how to stop it.
struct Worker {
    stop: Arc<AtomicBool>,
    handle: std::thread::JoinHandle<()>,
}

/// The RBS's store (`rbs/config.db`): its name, port and partners; and
/// while it runs, the current partner, the interpretation Set
/// Interpretation gave, and the statistics.
pub struct Store {
    db: Db,
    current: Mutex<Option<Partner>>,
    interpretation: Mutex<Option<Interpretation>>,
    stats: Mutex<Statistics>,
    worker: Mutex<Option<Worker>>,
    /// Names for files to come (`//*RBSRECEIVEDFILENAME:` in JCL sent).
    names: Mutex<std::collections::VecDeque<String>>,
}

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS partners (name TEXT PRIMARY KEY COLLATE NOCASE, partner TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);";

/// The most partners kept.
pub const MAX_PARTNERS: usize = 64;

impl Store {
    pub fn open(dir: &Path) -> Result<Store, Error> {
        std::fs::create_dir_all(dir)?;
        Ok(Store {
            db: Db::open(&dir.join("config.db"), SCHEMA)?,
            current: Mutex::default(),
            interpretation: Mutex::default(),
            stats: Mutex::default(),
            worker: Mutex::default(),
            names: Mutex::default(),
        })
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

    /// The service's Clearinghouse name and description, once given.
    pub fn name(&self) -> Option<(String, String)> {
        Some((self.setting("name")?, self.setting("description").unwrap_or_default()))
    }

    pub fn set_name(&self, name: &str, description: &str) -> Result<(), Error> {
        self.set_setting("name", Some(&field(name)))?;
        self.set_setting("description", Some(&field(description)))
    }

    pub fn port(&self) -> Option<Port> {
        self.setting("port").map(|t| Port::parse(&t))
    }

    pub fn set_port(&self, p: Option<&Port>) -> Result<(), Error> {
        self.set_setting("port", p.map(Port::text).as_deref())
    }

    pub fn partners(&self) -> Vec<Partner> {
        let c = self.db.lock();
        let Ok(mut q) = c.prepare("SELECT partner FROM partners ORDER BY rowid") else { return Vec::new() };
        q.query_map([], |r| r.get::<_, String>(0)).map(|rows| rows.flatten().map(|t| Partner::parse(&t)).collect()).unwrap_or_default()
    }

    pub fn partner(&self, name: &str) -> Option<Partner> {
        self.partners().into_iter().find(|p| p.name.eq_ignore_ascii_case(name))
    }

    /// Keep a partner, replacing the one named `was`.  Only one partner
    /// is the default.
    pub fn put_partner(&self, was: Option<&str>, p: &Partner) -> Result<(), Error> {
        let mut c = self.db.lock();
        let t = c.transaction()?;
        if let Some(w) = was {
            t.execute("UPDATE partners SET name = ?2, partner = ?3 WHERE name = ?1", params![w, p.name, p.text()])?;
        }
        if t.query_row("SELECT 1 FROM partners WHERE name = ?1", params![p.name], |_| Ok(())).optional()?.is_none() {
            let n: i64 = t.query_row("SELECT COUNT(*) FROM partners", [], |r| r.get(0))?;
            if n as usize >= MAX_PARTNERS {
                return Err(Error::Io(std::io::Error::other("too many communication partners")));
            }
            t.execute("INSERT INTO partners (name, partner) VALUES (?1, ?2)", params![p.name, p.text()])?;
        }
        if p.default_option {
            let others: Vec<(String, String)> = {
                let mut q = t.prepare("SELECT name, partner FROM partners WHERE name <> ?1")?;
                let rows = q.query_map(params![p.name], |r| Ok((r.get(0)?, r.get(1)?)))?;
                rows.flatten().collect()
            };
            for (n, text) in others {
                let mut o = Partner::parse(&text);
                if o.default_option {
                    o.default_option = false;
                    t.execute("UPDATE partners SET partner = ?2 WHERE name = ?1", params![n, o.text()])?;
                }
            }
        }
        t.commit()?;
        Ok(())
    }

    pub fn delete_partner(&self, name: &str) -> Result<bool, Error> {
        Ok(self.db.lock().execute("DELETE FROM partners WHERE name = ?1", params![name])? > 0)
    }

    /// The partner the service is running with.
    pub fn current(&self) -> Option<Partner> {
        self.current.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// How data received is taken now: Set Interpretation's, else the
    /// current partner's.
    pub fn interpretation(&self) -> Option<Interpretation> {
        let o = *self.interpretation.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        o.or_else(|| self.current().map(|p| p.interpretation))
    }

    pub fn set_interpretation(&self, i: Option<Interpretation>) {
        *self.interpretation.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = i;
    }

    pub fn stats(&self) -> std::sync::MutexGuard<'_, Statistics> {
        self.stats.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Show Statistics: since the start, or since the last reset (and
    /// reset), with the time the collection started.
    pub fn statistics(&self, since_reset: bool, reset: bool, now: i64) -> (Counts, Statistics) {
        let mut s = self.stats();
        let all = s.clone();
        let c = if since_reset { s.counts.since(&s.base) } else { s.counts };
        if reset {
            s.base = s.counts;
            s.reset_at = now;
        }
        (c, all)
    }

    pub fn push_name(&self, n: String) {
        let mut q = self.names.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if q.len() < 64 {
            q.push_back(n);
        }
    }

    pub fn pop_name(&self) -> Option<String> {
        self.names.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pop_front()
    }

    /// Run with `partner` (the worker connects, sends and receives),
    /// stopping any partner before.
    pub fn begin(&self, server: Arc<crate::server::Server>, partner: Partner) {
        self.end(true);
        let stop = Arc::new(AtomicBool::new(false));
        *self.current.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(partner.clone());
        let flag = stop.clone();
        let handle = std::thread::Builder::new().name("rbs".into()).spawn(move || run::worker(&server, &partner, &flag));
        if let Ok(handle) = handle {
            *self.worker.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Worker { stop, handle });
        }
    }

    /// The service starts: fresh statistics, no Set Interpretation.
    pub fn starting(&self, now: i64) {
        *self.stats() = Statistics { started: now, reset_at: now, ..Statistics::default() };
        self.set_interpretation(None);
    }

    /// Stop the partner's work; with `wait`, until the worker has seen
    /// it (never while holding the server's lock, which the worker takes).
    pub fn end(&self, wait: bool) {
        let w = self.worker.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        if let Some(w) = w {
            w.stop.store(true, Ordering::SeqCst);
            if wait {
                let _ = w.handle.join();
            }
        }
        *self.current.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }
}

/// `hh:mm` as minutes since midnight.
pub fn parse_time(s: &str) -> Option<u16> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (u16, u16) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Minutes since midnight as `h:mm` (Show Partner's way: `7:15`).
pub fn show_time(t: u16) -> String {
    format!("{}:{:02}", t / 60, t % 60)
}

/// Whether `now` (minutes since midnight) is within the hours, which
/// may run past midnight (18:00 to 07:15).
pub fn within(hours: Option<(u16, u16)>, now: u16) -> bool {
    match hours {
        None => true,
        Some((a, b)) if a <= b => (a..b).contains(&now),
        Some((a, b)) => now >= a || now < b,
    }
}

#[cfg(test)]
mod tests;
