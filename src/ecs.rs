//! The External Communication Service's RS-232-C ports (`ecs/config.db`),
//! as Add RS232C Port configures them, and the sessions through them.
//!
//! A Drongo server has no serial hardware: each port's line reaches a
//! host over TCP instead (its host address), so a workstation's
//! asynchronous terminal emulation through the port talks to that host,
//! in the port's `Protocol`.

use crate::prefix::{Db, Error};
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub type Result<T> = std::result::Result<T, Error>;

/// What a port is for ("Type of use for which port is intended").
pub const USES: &[&str] = &[
    "Asynchronous Terminal Emulation",
    "Asynchronous Dial-in",
    "Asynchronous Terminal Emulation and Dial-in",
    "IBM 3270 SNA Emulation",
    "IBM 3270 BSC Emulation",
    "Siemens 9750 MSV1 Emulation",
    "Fujitsu 6650 Emulation",
    "Hitachi 560 Emulation",
    "Nec 6300 Emulation",
    "Univac 50 Emulation",
];
/// The IBM 3270 uses, SDLC/SNA and BSC.
pub const SNA: u8 = 3;
pub const BSC: u8 = 4;
pub const DATA_BITS: &[&str] = &["five", "six", "seven", "eight"];
pub const PARITIES: &[&str] = &["none", "odd", "even"];
pub const STOP_BITS: &[&str] = &["one", "two"];
pub const SPEEDS: &[&str] = &[
    "50 bps", "75 bps", "110 bps", "134.5 bps", "150 bps", "300 bps", "600 bps", "1200 bps", "2400 bps", "3600 bps", "4800 bps", "7200 bps", "9600 bps", "19200 bps", "28800 bps", "38400 bps", "48000 bps",
    "56000 bps", "57600 bps",
];

/// The most a server's own ports are numbered: 0 to 63 ("Enter local port
/// number"), the CIUs' coming after them.
pub const LAST_LOCAL_LINE: u16 = 63;

/// A port's autodialer, by the number the Clearinghouse and the
/// configuration file know it by (Services 11.2 ShowPortImpl entry 8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dialer {
    #[default]
    None = 0,
    RacalVadic = 1,
    Hayes = 2,
    VenTel = 3,
    Rs366 = 4,
    V25bis = 5,
    HayesPulse = 6,
    HayesTouchTone = 7,
}

impl Dialer {
    const ALL: [Dialer; 8] = [Dialer::None, Dialer::RacalVadic, Dialer::Hayes, Dialer::VenTel, Dialer::Rs366, Dialer::V25bis, Dialer::HayesPulse, Dialer::HayesTouchTone];

    pub fn at(n: u8) -> Option<Dialer> {
        Dialer::ALL.get(usize::from(n)).copied()
    }

    pub fn named(label: &str) -> Option<Dialer> {
        Dialer::ALL.into_iter().find(|d| d.label().eq_ignore_ascii_case(label))
    }

    pub fn label(self) -> &'static str {
        match self {
            Dialer::None => "none",
            Dialer::RacalVadic => "Racal-Vadic",
            Dialer::Hayes => "Hayes",
            Dialer::VenTel => "Ven-Tel",
            Dialer::Rs366 => "RS366",
            Dialer::V25bis => "V25bis",
            Dialer::HayesPulse => "Hayes command set on a pulse dialed line",
            Dialer::HayesTouchTone => "Hayes command set on a touch-tone dialed line",
        }
    }

    /// What the Clearinghouse keeps: both ways a Hayes dials are "Hayes"
    /// there (ECSOperatorCommandImpl2 entry 7).
    fn registered(self) -> Dialer {
        match self {
            Dialer::HayesPulse | Dialer::HayesTouchTone => Dialer::Hayes,
            d => d,
        }
    }
}

/// How a port talks to its host (Drongo's own), by the number the
/// configuration file knows it by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Protocol {
    /// Characters as they are, until the host sends a Telnet command.
    #[default]
    Automatic = 0,
    /// Characters as they are, 255 among them.
    Raw = 1,
    /// Telnet from the start.
    Telnet = 2,
    /// SSH (key or interactive terminal password prompt).
    Ssh = 3,
}

/// The protocols' names, by their numbers.
pub const PROTOCOLS: &[&str] = &["Automatic", "Raw TCP", "Telnet", "SSH"];

impl Protocol {
    pub fn at(n: u8) -> Option<Protocol> {
        [Protocol::Automatic, Protocol::Raw, Protocol::Telnet, Protocol::Ssh].get(usize::from(n)).copied()
    }

    pub fn label(self) -> &'static str {
        PROTOCOLS[self as usize]
    }
}

/// The longest terminal type name (RFC 1091, section 6).
const MAX_TERMINAL_TYPE: usize = 40;

/// Whether a Telnet or SSH host can be given `name` as its terminal's type:
/// up to 40 characters of ASCII (RFC 1091), none of them a space or a
/// control.  The empty name is none, which is refused when asked for.
pub fn terminal_type_fits(name: &str) -> bool {
    name.len() <= MAX_TERMINAL_TYPE && name.bytes().all(|b| b.is_ascii_graphic())
}

/// The longest SSH private key PEM accepted from the API or manager (bytes).
pub const MAX_SSH_KEY: usize = 65_536;

/// Whether `pem` is a valid SSH private key (encrypted or unencrypted).
pub fn ssh_key_valid(pem: &str) -> std::result::Result<(), String> {
    ssh::validate_key(pem)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Port {
    /// Its Clearinghouse name, "object:domain:organization".
    pub name: String,
    pub description: String,
    /// The local port (line) number.
    pub line: u16,
    /// An index into USES.
    pub usage: u8,
    pub data_bits: u8,
    pub parity: u8,
    pub stop_bits: u8,
    pub speed: u8,
    pub full_duplex: bool,
    /// XOn and XOff characters, if the equipment does that flow control.
    pub flow: Option<(u8, u8)>,
    /// The port behaves as a modem (DCE) rather than a terminal (DTE).
    pub dce: bool,
    pub dialer: Dialer,
    /// The group allowed to use the port; everyone if empty.
    pub access: String,
    /// Dial-in users go straight to the local ITS.
    pub auto_its: bool,
    /// Where the line goes: `host:port` (port optional for SSH, default 22).
    pub host: String,
    /// How it talks to that host.
    pub protocol: Protocol,
    /// The terminal type a Telnet or SSH host is given when it asks; none
    /// if empty.
    pub terminal_type: String,
    /// Optional SSH username; if empty, prompted on the terminal (`login: `).
    pub ssh_user: String,
    /// Optional SSH private key (PEM/OpenSSH); sealed on disk, never sent
    /// back over the API.
    pub ssh_key: ssh::PrivateKey,
    /// Where dial-in callers come in (Drongo's: a TCP address Telnet
    /// clients call); none if empty.
    pub dial_in: String,
    /// A bit-synchronous line encodes data NRZI (else NRZ).
    pub nrzi: bool,
    /// A bit-synchronous line idles with flags (else marks).
    pub idle_flags: bool,
}

impl Default for Port {
    /// A port as Add RS232C Port offers it before anything is typed:
    /// terminal emulation, eight bits, no parity, one stop bit, 9600 bps,
    /// full duplex, a terminal (DTE), open to everyone.
    fn default() -> Port {
        Port {
            name: String::new(),
            description: String::new(),
            line: 0,
            usage: 0,
            data_bits: 3,
            parity: 0,
            stop_bits: 0,
            speed: 12,
            full_duplex: true,
            flow: None,
            dce: false,
            dialer: Dialer::None,
            access: String::new(),
            auto_its: false,
            host: String::new(),
            protocol: Protocol::Automatic,
            terminal_type: String::new(),
            ssh_user: String::new(),
            ssh_key: ssh::PrivateKey::None,
            dial_in: String::new(),
            nrzi: false,
            idle_flags: false,
        }
    }
}

impl Port {
    /// Asynchronous terminal emulation goes out through it.
    pub fn emulation(&self) -> bool {
        matches!(self.usage, 0 | 2)
    }

    /// Asynchronous dial-in callers come in through it.
    pub fn dial_in(&self) -> bool {
        matches!(self.usage, 1 | 2)
    }

    /// The port has a Clearinghouse entry: those only for dial-in and the
    /// Siemens 9750 ones have none (ECSOperatorCommandImpl2 entries 9
    /// and 10).
    pub fn registered(&self) -> bool {
        self.usage != 1 && self.family() != Some(hosts::Family::Siemens9750)
    }

    /// Whom the port belongs to (CHEntries `PortClientType`): the
    /// Interactive Terminal Service for any dial-in, terminal emulation,
    /// or the host family's own number.
    fn owner(&self) -> u16 {
        use hosts::Family;
        match self.family() {
            None if self.dial_in() => 2,
            None => 6,
            Some(Family::Ibm3270) => 5,
            Some(Family::Siemens9750) => 11,
            Some(Family::Fujitsu6650) => 13,
            Some(Family::Hitachi560) => 14,
            Some(Family::Nec6300) => 15,
            Some(Family::Univac50) => 16,
        }
    }

    /// The host family whose emulation it carries, if any.
    pub fn family(&self) -> Option<hosts::Family> {
        hosts::Family::of_use(self.usage)
    }

    /// A bit-synchronous (SDLC) line: IBM 3270 SNA only.  Add RS232C
    /// Port gives every other host use, Siemens 9750 and the Fujitsu,
    /// Hitachi, NEC and Univac ones included, the byte-synchronous (BSC)
    /// line type (Services 11.2 ECSOperatorCommandImpl2 entry 3: the port
    /// record's word 15 is 2 for IBM 3270 SNA, 3 for the rest).
    pub fn bit_synchronous(&self) -> bool {
        self.usage == SNA
    }

    /// A byte-synchronous (BSC) host line: every host use but IBM 3270 SNA.
    pub fn bsc(&self) -> bool {
        self.family().is_some() && !self.bit_synchronous()
    }
}

/// The port's RS232CData record (CHEntries rs232CData, 20001), as the
/// Clearinghouse keeps it for workstations and Services 11.2 fills it
/// (ECSOperatorCommandImpl2 entry 7): preemption is allowed on a port for
/// both terminal emulation and dial-in, the dialer has the line's number,
/// characters are always echoed by the application, and no list of valid
/// line speeds is given.
pub fn data_item(p: &Port) -> Vec<u16> {
    let mut w = crate::xns::courier::Writer::default();
    w.bool(ciu_slot(p.line).is_some()).word(p.owner()).bool(p.emulation() && p.dial_in()).word(p.line).word(p.line);
    w.word(u16::from(!p.full_duplex)).word(p.dialer.registered() as u16).word(u16::from(p.data_bits)).word(0);
    // FlowControl: its type (none, xOnXOff), then the two characters
    // (GVX CHEntries `DescribeFlowControl`; PARC's CHEntries0.cr has the
    // three words as padding and a CARDINAL "for now").
    let (on, off) = p.flow.unwrap_or((0, 0));
    w.word(u16::from(p.flow.is_some())).word(u16::from(on)).word(u16::from(off));
    w.word(u16::from(p.speed)).word(u16::from(p.parity)).word(u16::from(p.stop_bits)).bool(p.dce);
    crate::chs::Name::parse(&p.access, &crate::chs::Name::default()).write(&mut w);
    w.word(0);
    w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect()
}

/// A port's use since the service started.
#[derive(Debug, Default)]
pub struct Statistics {
    pub sent: AtomicU64,
    pub received: AtomicU64,
    pub connections: AtomicU64,
    pub denied: AtomicU64,
    pub in_use: AtomicU64,
    /// The line's present or last session, for Show RS232C Port
    /// Statistics.
    pub session: Mutex<Option<LineSession>>,
    /// The ended sessions' connect times in seconds: total, shortest and
    /// longest.
    pub connect: Mutex<ConnectTimes>,
}

/// One session on an asynchronous line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineSession {
    /// Who has the line; empty when nobody is known (a dial-in caller).
    pub user: String,
    /// When it began and ended, in Unix seconds.
    pub start: i64,
    pub end: Option<i64>,
    /// The line's characters sent and received when it began, and when
    /// it ended.
    pub at_start: (u64, u64),
    pub at_end: Option<(u64, u64)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConnectTimes {
    pub total: u64,
    pub min: Option<u64>,
    pub max: u64,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Statistics {
    fn counts(&self) -> (u64, u64) {
        (self.sent.load(Ordering::Relaxed), self.received.load(Ordering::Relaxed))
    }

    /// A session begins on the line, for `user` (empty if not known).
    pub fn begin(&self, user: &str, now: i64) {
        *lock(&self.session) = Some(LineSession { user: user.to_string(), start: now, end: None, at_start: self.counts(), at_end: None });
    }

    /// The line's session ends: its connect time is counted.
    pub fn end(&self, now: i64) {
        let counts = self.counts();
        let mut session = lock(&self.session);
        let Some(s) = session.as_mut().filter(|s| s.end.is_none()) else { return };
        s.end = Some(now);
        s.at_end = Some(counts);
        let t = u64::try_from(now - s.start).unwrap_or(0);
        let mut c = lock(&self.connect);
        c.total += t;
        c.min = Some(c.min.map_or(t, |m| m.min(t)));
        c.max = c.max.max(t);
    }
}

pub mod dialin;
pub mod hosts;
pub mod known;
pub mod ssh;
pub mod tcp;
pub mod tn3270;

pub struct Ports {
    db: Db,
    sealer: Arc<crate::prefix::Sealer>,
    /// Each host family's open sessions.
    emulations: Mutex<HashMap<hosts::Family, Arc<hosts::Sessions>>>,
    stats: Mutex<HashMap<u16, Arc<Statistics>>>,
    /// Where the dial-in ports are called.
    pub dial_ins: dialin::Listeners,
}

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS ports (
    name TEXT PRIMARY KEY COLLATE NOCASE, description TEXT NOT NULL, line INTEGER NOT NULL UNIQUE, usage INTEGER NOT NULL,
    data_bits INTEGER NOT NULL, parity INTEGER NOT NULL, stop_bits INTEGER NOT NULL, speed INTEGER NOT NULL,
    full_duplex INTEGER NOT NULL, xon INTEGER, xoff INTEGER, dce INTEGER NOT NULL, autodialer INTEGER NOT NULL,
    access TEXT NOT NULL, auto_its INTEGER NOT NULL, host TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS interface_units (
    name TEXT PRIMARY KEY COLLATE NOCASE, description TEXT NOT NULL, number INTEGER NOT NULL UNIQUE,
    boards INTEGER NOT NULL, processor TEXT NOT NULL);";

/// The first line number of the 873 Communication Interface Units'
/// ports: CIU `n`'s port `slot` (A1 0 .. B4 7) is line FIRST_CIU_LINE +
/// 16n + slot, after the server's own lines (PortCIUStableDataImpl entry
/// 34).
pub const FIRST_CIU_LINE: u16 = LAST_LOCAL_LINE + 1;
/// The most CIUs one service keeps.
pub const MAX_CIUS: u16 = 64;
/// An 873's port names, board A then board B.
pub const CIU_PORTS: [&str; 8] = ["A1", "A2", "A3", "A4", "B1", "B2", "B3", "B4"];

/// An 873 Communication Interface Unit (Add Communication Interface
/// Unit): a box of RS-232-C ports on the Ethernet, run by this service.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ciu {
    /// Its Clearinghouse name, "object:domain:organization".
    pub name: String,
    pub description: String,
    /// Its place in the line numbering (see FIRST_CIU_LINE).
    pub number: u16,
    /// One board (ports A1-A4) or two (A1-B4).
    pub boards: u8,
    /// Its processor number, as typed.
    pub processor: String,
}

impl Ciu {
    /// The line of port `slot` (0 A1 .. 7 B4).
    pub fn line(&self, slot: u8) -> u16 {
        FIRST_CIU_LINE + self.number * 16 + u16::from(slot)
    }
}

/// Which CIU number and port a line is, if it is a CIU's.
pub fn ciu_slot(line: u16) -> Option<(u16, u8)> {
    let n = line.checked_sub(FIRST_CIU_LINE)?;
    let slot = u8::try_from(n % 16).ok().filter(|s| *s < 8)?;
    (n / 16 < MAX_CIUS).then_some((n / 16, slot))
}

impl Ports {
    pub(crate) fn db(&self) -> &Db {
        &self.db
    }

    pub fn open(dir: &Path, sealer: Arc<crate::prefix::Sealer>) -> Result<Ports> {
        std::fs::create_dir_all(dir)?;
        let db = Db::open(&dir.join("config.db"), &format!("{SCHEMA}\n{}\n{}\n{}", hosts::SCHEMA, tcp::SCHEMA, known::SCHEMA))?;
        // Prefixes made before dial-in addresses, synchronous lines,
        // protocols and SSH lack the columns.
        db.add_columns(&[
            ("ports", "dial_in", "TEXT NOT NULL DEFAULT ''"),
            ("ports", "nrzi", "INTEGER NOT NULL DEFAULT 0"),
            ("ports", "idle_flags", "INTEGER NOT NULL DEFAULT 0"),
            ("ports", "protocol", "INTEGER NOT NULL DEFAULT 0"),
            ("ports", "terminal_type", "TEXT NOT NULL DEFAULT ''"),
            ("ports", "ssh_user", "TEXT NOT NULL DEFAULT ''"),
            ("ports", "ssh_key", "BLOB NOT NULL DEFAULT X''"),
        ])?;
        Ok(Ports { db, sealer, emulations: Mutex::new(HashMap::new()), stats: Mutex::new(HashMap::new()), dial_ins: dialin::Listeners::default() })
    }

    pub fn ports(&self) -> Result<Vec<Port>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT name, description, line, usage, data_bits, parity, stop_bits, speed, full_duplex, xon, xoff, dce, autodialer, access, auto_its, host, dial_in, nrzi, idle_flags, protocol, terminal_type, ssh_user, ssh_key FROM ports ORDER BY line")?;
        let rows = q.query_map([], |r| {
            let flow = match (r.get::<_, Option<u8>>(9)?, r.get::<_, Option<u8>>(10)?) {
                (Some(a), Some(b)) => Some((a, b)),
                _ => None,
            };
            let sealed_key: Vec<u8> = r.get(22)?;
            let ssh_key = if sealed_key.is_empty() {
                ssh::PrivateKey::None
            } else {
                let pem = self.sealer.open(&sealed_key).and_then(|b| String::from_utf8(b).ok());
                pem.map_or(ssh::PrivateKey::Unreadable(sealed_key), ssh::PrivateKey::Pem)
            };
            Ok(Port {
                name: r.get(0)?,
                description: r.get(1)?,
                line: r.get(2)?,
                usage: r.get(3)?,
                data_bits: r.get(4)?,
                parity: r.get(5)?,
                stop_bits: r.get(6)?,
                speed: r.get(7)?,
                full_duplex: r.get(8)?,
                flow,
                dce: r.get(11)?,
                dialer: Dialer::at(r.get(12)?).unwrap_or_default(),
                access: r.get(13)?,
                auto_its: r.get(14)?,
                dial_in: r.get(16)?,
                host: r.get(15)?,
                nrzi: r.get(17)?,
                idle_flags: r.get(18)?,
                protocol: Protocol::at(r.get(19)?).unwrap_or_default(),
                terminal_type: r.get(20)?,
                ssh_user: r.get(21)?,
                ssh_key,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn port(&self, name: &str) -> Result<Option<Port>> {
        Ok(self.ports()?.into_iter().find(|p| p.name.eq_ignore_ascii_case(name)))
    }

    pub fn by_line(&self, line: u16) -> Result<Option<Port>> {
        Ok(self.ports()?.into_iter().find(|p| p.line == line))
    }

    /// Add a port, or replace the one named `was`.
    pub fn put(&self, was: Option<&str>, p: &Port) -> Result<()> {
        let c = self.db.lock();
        if let Some(w) = was {
            c.execute("DELETE FROM ports WHERE name = ?1", params![w])?;
        }
        let (xon, xoff) = p.flow.map_or((None, None), |(a, b)| (Some(a), Some(b)));
        let sealed_key = match &p.ssh_key {
            ssh::PrivateKey::None => Vec::new(),
            ssh::PrivateKey::Pem(pem) => self.sealer.seal(pem.as_bytes()),
            ssh::PrivateKey::Unreadable(sealed) => sealed.clone(),
        };
        c.execute(
            "INSERT INTO ports (name, description, line, usage, data_bits, parity, stop_bits, speed, full_duplex, xon, xoff, dce, autodialer, access, auto_its, host, dial_in, nrzi, idle_flags, protocol, terminal_type, ssh_user, ssh_key)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)",
            params![p.name, p.description, p.line, p.usage, p.data_bits, p.parity, p.stop_bits, p.speed, p.full_duplex, xon, xoff, p.dce, p.dialer as u8, p.access, p.auto_its, p.host, p.dial_in, p.nrzi, p.idle_flags, p.protocol as u8, p.terminal_type, p.ssh_user, sealed_key],
        )?;
        drop(c);
        self.prune_host_keys()
    }

    pub fn delete(&self, name: &str) -> Result<bool> {
        let gone = self.db.lock().execute("DELETE FROM ports WHERE name = ?1", params![name])? > 0;
        self.prune_host_keys()?;
        Ok(gone)
    }

    pub fn line_taken(&self, line: u16, except: Option<&str>) -> Result<bool> {
        let c = self.db.lock();
        let other: Option<String> = c.query_row("SELECT name FROM ports WHERE line = ?1", params![line], |r| r.get(0)).optional()?;
        Ok(other.is_some_and(|o| except.is_none_or(|e| !o.eq_ignore_ascii_case(e))))
    }

    pub fn cius(&self) -> Result<Vec<Ciu>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT name, description, number, boards, processor FROM interface_units ORDER BY number")?;
        let rows = q.query_map([], |r| Ok(Ciu { name: r.get(0)?, description: r.get(1)?, number: r.get(2)?, boards: r.get(3)?, processor: r.get(4)? }))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn ciu(&self, name: &str) -> Result<Option<Ciu>> {
        Ok(self.cius()?.into_iter().find(|c| c.name.eq_ignore_ascii_case(name)))
    }

    /// The CIU a line belongs to, if any.
    pub fn ciu_of(&self, line: u16) -> Option<Ciu> {
        let (n, _) = ciu_slot(line)?;
        self.cius().ok()?.into_iter().find(|c| c.number == n)
    }

    /// Add a CIU (a new number), or replace the one named `was` (its
    /// number kept).  Err if all MAX_CIUS numbers are taken.
    pub fn put_ciu(&self, was: Option<&str>, ciu: &Ciu) -> Result<Ciu> {
        let mut ciu = ciu.clone();
        let old = match was {
            Some(w) => self.ciu(w)?,
            None => None,
        };
        ciu.number = match old {
            Some(o) => o.number,
            None => {
                let used: Vec<u16> = self.cius()?.iter().map(|c| c.number).collect();
                (0..MAX_CIUS).find(|n| !used.contains(n)).ok_or_else(|| Error::Io(std::io::Error::other("too many Communication Interface Units")))?
            }
        };
        let c = self.db.lock();
        if let Some(w) = was {
            c.execute("DELETE FROM interface_units WHERE name = ?1", params![w])?;
        }
        c.execute(
            "INSERT INTO interface_units (name, description, number, boards, processor) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![ciu.name, ciu.description, ciu.number, ciu.boards, ciu.processor],
        )?;
        Ok(ciu)
    }

    pub fn delete_ciu(&self, name: &str) -> Result<bool> {
        Ok(self.db.lock().execute("DELETE FROM interface_units WHERE name = ?1", params![name])? > 0)
    }

    pub fn statistics(&self, line: u16) -> Arc<Statistics> {
        self.stats.lock().unwrap_or_else(|p| p.into_inner()).entry(line).or_default().clone()
    }
}

/// Call a TCP host, `host:port`, at each of its addresses in turn (a name
/// may have an IPv6 address nothing listens on before its IPv4 one).
fn dial(host: &str) -> Option<std::net::TcpStream> {
    let addresses = std::net::ToSocketAddrs::to_socket_addrs(host).ok()?;
    addresses.take(MAX_ADDRESSES).find_map(|a| std::net::TcpStream::connect_timeout(&a, std::time::Duration::from_secs(10)).ok())
}

/// The most of a host's addresses called.
const MAX_ADDRESSES: usize = 4;

/// Bridge a terminal session to a port's host.  A host that can't be
/// reached is said so, as the Communication Services messages word it.
/// `known` is what is known of an SSH host.
pub fn bridge(port: &Port, known: known::Known, keys: std::sync::mpsc::Receiver<u8>, out: std::sync::mpsc::SyncSender<Vec<u8>>, stats: Arc<Statistics>, tap: crate::cms::Tap) {
    let telnet = match port.protocol {
        Protocol::Ssh => return ssh::bridge(port, known, keys, out, stats, tap),
        Protocol::Raw => TelnetUse::Never,
        Protocol::Automatic => TelnetUse::Answered,
        Protocol::Telnet => TelnetUse::Opened,
    };
    match dial(&port.host) {
        Some(conn) => carry(conn, telnet, &port.terminal_type, keys, out, stats, tap),
        None => {
            let _ = out.send(b"\r\nmedium connection failed (bad phone number or no answer)\r\n".to_vec());
        }
    }
}

/// Whether a host called is spoken to in Telnet.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TelnetUse {
    Never,
    /// From the host's first Telnet command on.
    Answered,
    /// From the start.
    Opened,
}

/// Carry a terminal session to a host called: keys go to it, what it sends
/// comes back, counted in `stats` and passed through `tap` (the host is on
/// the line: what goes to it is put, what comes from it is got).
fn carry(conn: std::net::TcpStream, speaks_telnet: TelnetUse, terminal_type: &str, keys: std::sync::mpsc::Receiver<u8>, out: std::sync::mpsc::SyncSender<Vec<u8>>, stats: Arc<Statistics>, tap: crate::cms::Tap) {
    stats.connections.fetch_add(1, Ordering::Relaxed);
    stats.in_use.store(1, Ordering::Relaxed);
    let _ = conn.set_nodelay(true);
    let Ok(mut to_host) = conn.try_clone() else { return };
    let mut telnet = Telnet::new(terminal_type);
    if speaks_telnet == TelnetUse::Opened {
        // A host that is gone already is found so by the first read.
        let _ = to_host.write_all(&telnet.open());
    }
    let stats2 = stats.clone();
    let tap2 = tap.clone();
    // Once the host speaks Telnet, what is typed goes as Telnet data.
    let telnet_host = Arc::new(AtomicBool::new(telnet.seen));
    let speaks = telnet_host.clone();
    let writer = std::thread::spawn(move || {
        while let Ok(k) = keys.recv() {
            let mut b = vec![k];
            b.extend(keys.try_iter());
            stats2.sent.fetch_add(b.len() as u64, Ordering::Relaxed);
            tap2.put(&b);
            let b = if speaks.load(Ordering::Relaxed) { telnet_data(&b) } else { b };
            if to_host.write_all(&b).is_err() {
                break;
            }
        }
        let _ = to_host.shutdown(std::net::Shutdown::Both);
    });
    let mut from_host = conn;
    let mut buf = [0u8; 1024];
    loop {
        match from_host.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let (data, answer) = match speaks_telnet {
                    TelnetUse::Never => (buf[..n].to_vec(), Vec::new()),
                    TelnetUse::Answered | TelnetUse::Opened => telnet.filter(&buf[..n]),
                };
                if telnet.seen {
                    telnet_host.store(true, Ordering::Relaxed);
                }
                if !answer.is_empty() && from_host.write_all(&answer).is_err() {
                    break;
                }
                stats.received.fetch_add(data.len() as u64, Ordering::Relaxed);
                tap.get(&data);
                if !data.is_empty() && out.send(data).is_err() {
                    break;
                }
            }
        }
    }
    let _ = from_host.shutdown(std::net::Shutdown::Both);
    stats.in_use.store(0, Ordering::Relaxed);
    drop(out);
    let _ = writer.join();
}

/// The user's end of a Telnet connection: the commands in what a host
/// sends are taken out, and its option requests answered.  The host may
/// echo and suppress go-ahead; Drongo gives its terminal type, if it has
/// one, and suppresses go-ahead where it offered to.  Nothing else is
/// agreed to.
#[derive(Default)]
struct Telnet {
    state: TelnetState,
    /// The host is a Telnet server: the port says so, or it has sent a
    /// Telnet command.
    seen: bool,
    /// The type given when the host asks; none if empty.
    terminal_type: Vec<u8>,
    /// The options that are not off, the host's (WILL) and Drongo's (DO)
    /// by the verb that turns them on.
    options: HashMap<(u8, u8), Agreed>,
    /// The subnegotiation being read, as far as one asked for goes.
    sub: Vec<u8>,
}

/// How far an option is agreed on (RFC 1143, without its queue: Drongo
/// asks only once, as a session opens).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Agreed {
    /// Drongo asked for it: the host's yes needs no answer.
    Asked,
    On,
}

/// Typed characters as Telnet data (RFC 854): IAC doubled, and a
/// carriage return alone followed by NUL.
pub fn telnet_data(typed: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(typed.len() + 4);
    for (i, &b) in typed.iter().enumerate() {
        out.push(b);
        match b {
            IAC => out.push(IAC),
            b'\r' if typed.get(i + 1) != Some(&b'\n') => out.push(0),
            _ => {}
        }
    }
    out
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum TelnetState {
    #[default]
    Data,
    Iac,
    Option(u8),
    Sub,
    SubIac,
}

const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
const SB: u8 = 250;
const SE: u8 = 240;
const ECHO: u8 = 1;
const SUPPRESS_GO_AHEAD: u8 = 3;
const TERMINAL_TYPE: u8 = 24;
const SEND: u8 = 1;
const IS: u8 = 0;

impl Telnet {
    fn new(terminal_type: &str) -> Telnet {
        Telnet { terminal_type: terminal_type.as_bytes().to_vec(), ..Telnet::default() }
    }

    /// Speak first: ask for what makes a character-at-a-time terminal of
    /// the connection (the host echoes, and neither end sends go-aheads:
    /// RFC 857, RFC 858), and offer the terminal type.
    fn open(&mut self) -> Vec<u8> {
        self.seen = true;
        let mut asks = vec![(WILL, SUPPRESS_GO_AHEAD), (DO, SUPPRESS_GO_AHEAD), (DO, ECHO)];
        if !self.terminal_type.is_empty() {
            asks.insert(0, (WILL, TERMINAL_TYPE));
        }
        asks.into_iter()
            .flat_map(|(verb, option)| {
                self.options.insert((if verb == DO { WILL } else { DO }, option), Agreed::Asked);
                [IAC, verb, option]
            })
            .collect()
    }

    /// The answer to the host's `verb` for an option.  One that changes
    /// nothing gets none, so that the two ends can't answer each other
    /// for ever (RFC 854).
    fn negotiate(&mut self, verb: u8, option: u8) -> Option<[u8; 3]> {
        let (on, yes, no) = if matches!(verb, WILL | WONT) { (WILL, DO, DONT) } else { (DO, WILL, WONT) };
        let had = self.options.remove(&(on, option));
        if verb != on {
            return (had == Some(Agreed::On)).then_some([IAC, no, option]);
        }
        let agreed = had.is_some()
            || match on {
                WILL => matches!(option, ECHO | SUPPRESS_GO_AHEAD),
                _ => option == TERMINAL_TYPE && !self.terminal_type.is_empty(),
            };
        if !agreed {
            return Some([IAC, no, option]);
        }
        self.options.insert((on, option), Agreed::On);
        had.is_none().then_some([IAC, yes, option])
    }

    fn filter(&mut self, input: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let (mut data, mut answer) = (Vec::new(), Vec::new());
        for &b in input {
            self.state = match (self.state, b) {
                (TelnetState::Data, IAC) => {
                    self.seen = true;
                    TelnetState::Iac
                }
                (TelnetState::Data, _) => {
                    data.push(b);
                    TelnetState::Data
                }
                (TelnetState::Iac, IAC) => {
                    data.push(IAC);
                    TelnetState::Data
                }
                (TelnetState::Iac, WILL | WONT | DO | DONT) => TelnetState::Option(b),
                (TelnetState::Iac, SB) => {
                    self.sub.clear();
                    TelnetState::Sub
                }
                (TelnetState::Iac, _) => TelnetState::Data,
                (TelnetState::Option(verb), option) => {
                    answer.extend(self.negotiate(verb, option).into_iter().flatten());
                    TelnetState::Data
                }
                (TelnetState::Sub, IAC) => TelnetState::SubIac,
                (TelnetState::Sub, _) => {
                    // One more than the only one answered has.
                    if self.sub.len() < 3 {
                        self.sub.push(b);
                    }
                    TelnetState::Sub
                }
                (TelnetState::SubIac, SE) => {
                    if self.sub == [TERMINAL_TYPE, SEND] && !self.terminal_type.is_empty() {
                        answer.extend([IAC, SB, TERMINAL_TYPE, IS]);
                        answer.extend(&self.terminal_type);
                        answer.extend([IAC, SE]);
                    }
                    TelnetState::Data
                }
                (TelnetState::SubIac, _) => TelnetState::Sub,
            };
        }
        (data, answer)
    }
}

#[cfg(test)]
mod tests;
