//! The hosts the External Communication Service's terminal emulations
//! reach (Add IBM 3270 Host and its kin): each host is reached through
//! one of the service's RS-232-C ports, as one or more emulated cluster
//! controllers (an IBM 3276, a Siemens 8171, ...).  A port may be
//! assigned a default host, and each family's emulation is started and
//! stopped on its own while the service runs.
//!
//! The prompts, the 27 controller languages and the port uses are the
//! Services 11.2 External Communication Service's (ECServiceConfig and
//! CommunicationServicesArea messages), in the order the ECS booklet's
//! screens give them.  A Drongo server has no synchronous line: an IBM
//! 3270 host's sessions go to a TN3270 server instead (the host
//! address), each 3270 data stream record as one message each way.

use super::{Ports, Result};
use rusqlite::{params, OptionalExtension};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

/// The kinds of host the service emulates a controller for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Ibm3270,
    Siemens9750,
    Fujitsu6650,
    Hitachi560,
    Nec6300,
    Univac50,
}

impl Family {
    pub const ALL: [Family; 6] = [Family::Ibm3270, Family::Siemens9750, Family::Fujitsu6650, Family::Hitachi560, Family::Nec6300, Family::Univac50];

    /// As the commands name it: "IBM 3270".
    pub fn name(self) -> &'static str {
        match self {
            Family::Ibm3270 => "IBM 3270",
            Family::Siemens9750 => "Siemens 9750",
            Family::Fujitsu6650 => "Fujitsu 6650",
            Family::Hitachi560 => "Hitachi 560",
            Family::Nec6300 => "NEC 6300",
            Family::Univac50 => "Univac 50",
        }
    }

    /// The controller emulated for it: "3276".
    pub fn controller(self) -> &'static str {
        match self {
            Family::Ibm3270 => "3276",
            Family::Siemens9750 => "8171",
            Family::Fujitsu6650 => "6651",
            Family::Hitachi560 => "560",
            Family::Nec6300 => "6300",
            Family::Univac50 => "50",
        }
    }

    pub fn index(self) -> u8 {
        match self {
            Family::Ibm3270 => 0,
            Family::Siemens9750 => 1,
            Family::Fujitsu6650 => 2,
            Family::Hitachi560 => 3,
            Family::Nec6300 => 4,
            Family::Univac50 => 5,
        }
    }

    pub fn at(i: u8) -> Option<Family> {
        Family::ALL.get(usize::from(i)).copied()
    }

    /// The family a port use (an index into USES) serves.
    pub fn of_use(usage: u8) -> Option<Family> {
        match usage {
            3 | 4 => Some(Family::Ibm3270),
            5 => Some(Family::Siemens9750),
            6 => Some(Family::Fujitsu6650),
            7 => Some(Family::Hitachi560),
            8 => Some(Family::Nec6300),
            9 => Some(Family::Univac50),
            _ => None,
        }
    }

    /// The Clearinghouse property its hosts are registered under, which
    /// holds the host's description: ibm3270Host, siemens9750Host, or the
    /// later families' types 10029-10032 (FujiHostSvcUtilitiesImpl).
    pub fn property(self) -> u32 {
        use crate::chs::property as p;
        match self {
            Family::Ibm3270 => p::IBM3270_HOST,
            Family::Siemens9750 => p::SIEMENS_9750_HOST,
            Family::Fujitsu6650 => p::FUJITSU_6650_HOST,
            Family::Hitachi560 => p::HITACHI_560_HOST,
            Family::Nec6300 => p::NEC_6300_HOST,
            Family::Univac50 => p::UNIVAC_50_HOST,
        }
    }

    /// The property its hosts' controllers are registered under
    /// (ibm3270HostData, siemens9750HostData, or the later families' 60),
    /// all in the same layout (`data_item`).
    pub fn data_property(self) -> u32 {
        use crate::chs::property as p;
        match self {
            Family::Ibm3270 => p::IBM3270_HOST_DATA,
            Family::Siemens9750 => p::SIEMENS_9750_HOST_DATA,
            Family::Fujitsu6650 | Family::Hitachi560 | Family::Nec6300 | Family::Univac50 => p::FUJI_HOST_DATA,
        }
    }

    /// Whether its commands are the Services 11 IBM and Siemens ones
    /// (Assign ... Default Host, List ... Hosts) rather than the later
    /// Japanese families' (Assign ... Host, List ... Host).
    pub fn western(self) -> bool {
        matches!(self, Family::Ibm3270 | Family::Siemens9750)
    }
}

/// The languages an emulated controller can support: variants of EBCDIC
/// the host must be set to as well.
pub const LANGUAGES: [&str; 27] = [
    "Austrian",
    "Austrian (Alternate)",
    "Belgian",
    "Brazilian",
    "Canadian (French)",
    "Danish",
    "Danish (Alternate)",
    "English (UK)",
    "English (US)",
    "Finnish",
    "Finnish (Alternate)",
    "French",
    "German",
    "German (Alternate)",
    "International",
    "Italian",
    "Japanese (English)",
    "Japanese (Kana)",
    "Norwegian",
    "Norwegian (Alternate)",
    "Portugese",
    "Spanish",
    "Spanish (Alternate)",
    "Spanish Speaking",
    "Swedish",
    "Swedish (Alternate)",
    "Japanese (Kanji)",
];

/// English (US), which the booklet says to choose unless told otherwise.
pub const ENGLISH_US: u8 = 8;
/// What Services offers for a Siemens controller.
pub const GERMAN: u8 = 12;

/// The languages in Services' own numbering, as a controller's language
/// word holds it in the Clearinghouse and List reads it back
/// (ECServiceConfig's List switch): English (US) is 0, and anything past
/// Spanish Speaking and English (UK) is Japanese (Kanji).
pub const SERVICES_LANGUAGES: [&str; 27] = [
    "English (US)",
    "Austrian",
    "Austrian (Alternate)",
    "German",
    "German (Alternate)",
    "Belgian",
    "Brazilian",
    "Canadian (French)",
    "Danish",
    "Danish (Alternate)",
    "Norwegian",
    "Norwegian (Alternate)",
    "Finnish",
    "Finnish (Alternate)",
    "Swedish",
    "Swedish (Alternate)",
    "French",
    "International",
    "Italian",
    "Japanese (English)",
    "Japanese (Kana)",
    "Portugese",
    "Spanish",
    "Spanish (Alternate)",
    "Spanish Speaking",
    "English (UK)",
    "Japanese (Kanji)",
];

/// A language (an index into LANGUAGES) as Services numbers it.
pub fn services_language(language: u8) -> u16 {
    let name = LANGUAGES.get(usize::from(language)).copied().unwrap_or("English (US)");
    SERVICES_LANGUAGES.iter().position(|l| *l == name).map_or(0, |i| i as u16)
}

/// The sizes of buffers to an IBM 3270 host on a BSC line, as Services
/// offers them (a choice, not a number).
pub const BSC_BUFFERS: [u16; 3] = [128, 256, 512];
/// The one size of buffers to a Siemens 9750 host.
pub const SIEMENS_BUFFER: u16 = 256;
/// The addresses of an emulated Siemens 8171 controller.
pub const SIEMENS_ADDRESSES: std::ops::RangeInclusive<u8> = 0..=7;

/// The IBM 3278 model a host's terminals are registered as.
const TERMINAL_MODEL: u16 = 2;

/// A controller's link type word in the Clearinghouse: 0 SDLC/SNA, 1 BSC;
/// a Siemens controller keeps 0FFFFH, which List shows as the Siemens
/// 8171 Emulation Protocol.
pub fn link_word(f: Family, bsc: bool) -> u16 {
    match f {
        Family::Siemens9750 => 0xffff,
        _ => u16::from(bsc),
    }
}

/// What List shows for a link type word.
pub fn link_text(word: u16) -> &'static str {
    match word {
        0 => "SDLC/SNA",
        1 => "BSC",
        _ => "Siemens 8171 Emulation Protocol",
    }
}

/// The buffer sizes a host takes (PU MAXDATA), and the usual one.
pub const BUFFERS: std::ops::RangeInclusive<u16> = 60..=512;
pub const USUAL_BUFFER: u16 = 265;
/// The ports (devices) an emulated controller has.
pub const PORTS: std::ops::RangeInclusive<u8> = 1..=8;
/// The most controllers one host has (IBMHostSvcUserInterfaceImpl entry 7
/// adds none to a host with two).
pub const MAX_CONTROLLERS: usize = 2;

/// One emulated cluster controller of a host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Controller {
    /// BSC: 0-31; SDLC: the station address, 1-255; a Siemens 8171: 0-7.
    pub address: u8,
    /// A switched SDLC line's exchange identification (PU IDNUM), in hex.
    pub xid: String,
    pub buffer: u16,
    pub ports: u8,
    /// The group allowed to use each port; everyone where empty.
    pub access: Vec<String>,
    /// An index into LANGUAGES.
    pub language: u8,
}

impl Default for Controller {
    fn default() -> Controller {
        Controller { address: 1, xid: String::new(), buffer: USUAL_BUFFER, ports: 8, access: Vec::new(), language: ENGLISH_US }
    }
}

impl Controller {
    /// The answers offered for a family's new controller (entry 18 of
    /// Services' IBM and Siemens user interfaces, FujiHostPrivateImpl
    /// entry 11): Siemens' is at 0 and speaks German.
    pub fn offered(family: Family, bsc: bool) -> Controller {
        match (family, bsc) {
            (Family::Siemens9750, _) => Controller { address: 0, buffer: SIEMENS_BUFFER, language: GERMAN, ..Controller::default() },
            (_, true) => Controller { buffer: BSC_BUFFERS[1], ..Controller::default() },
            (_, false) => Controller::default(),
        }
    }

    /// The group allowed on port `n`; empty for everyone.
    pub fn group(&self, n: u8) -> &str {
        self.access.get(usize::from(n)).map_or("", String::as_str)
    }
}

/// A host, as Add ... Host keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Host {
    pub family: Family,
    /// Its Clearinghouse name, "object:domain:organization".
    pub name: String,
    pub description: String,
    /// The RS-232-C port it is reached through.
    pub port: String,
    /// The number dialed for it, on a switched line; empty on a leased one.
    pub phone: String,
    pub controllers: Vec<Controller>,
    /// Drongo's: where its sessions go (an IBM 3270 host's TN3270
    /// server), `host:port`.
    pub address: String,
}

/// A phone number as the service takes it: digits and the dialer's
/// marks (`# * = < >`), up to 50 of them (IBMHostSvcUserInterfaceImpl
/// entry 16 reads it into 50 characters).
pub fn phone_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 50 && s.chars().all(|c| c.is_ascii_digit() || "#*=<>".contains(c))
}

/// An XID as the service takes it: the five hex digits of PU IDNUM
/// (IBMHostSvcUserInterfaceImpl entry 6).
pub fn xid_ok(s: &str) -> bool {
    s.len() == 5 && s.chars().all(|c| c.is_ascii_hexdigit())
}

pub(super) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS hosts (
    name TEXT PRIMARY KEY COLLATE NOCASE, family INTEGER NOT NULL, description TEXT NOT NULL, port TEXT NOT NULL,
    phone TEXT NOT NULL, controllers TEXT NOT NULL, address TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS default_hosts (port TEXT NOT NULL COLLATE NOCASE, family INTEGER NOT NULL, host TEXT NOT NULL, PRIMARY KEY (port, family));
CREATE TABLE IF NOT EXISTS emulation (family INTEGER PRIMARY KEY, started INTEGER NOT NULL);";

fn controllers_text(cs: &[Controller]) -> String {
    let v: Vec<serde_json::Value> = cs
        .iter()
        .map(|c| serde_json::json!({"address": c.address, "xid": c.xid, "buffer": c.buffer, "ports": c.ports, "access": c.access, "language": c.language}))
        .collect();
    serde_json::Value::Array(v).to_string()
}

/// The controllers kept as text; what can't be read is left out.
pub fn controllers_from(text: &str) -> Vec<Controller> {
    let Ok(serde_json::Value::Array(v)) = serde_json::from_str::<serde_json::Value>(text) else { return Vec::new() };
    v.iter()
        .take(MAX_CONTROLLERS)
        .filter_map(|c| {
            let n = |k: &str| c.get(k).and_then(serde_json::Value::as_u64);
            let ports = u8::try_from(n("ports")?).ok().filter(|p| PORTS.contains(p))?;
            Some(Controller {
                address: u8::try_from(n("address")?).ok()?,
                xid: c.get("xid").and_then(|x| x.as_str()).filter(|x| x.is_empty() || xid_ok(x)).unwrap_or("").to_string(),
                buffer: u16::try_from(n("buffer")?).ok().filter(|b| BUFFERS.contains(b))?,
                ports,
                access: c.get("access").and_then(|a| a.as_array()).map(|a| a.iter().take(usize::from(ports)).map(|g| g.as_str().unwrap_or("").chars().take(200).collect()).collect()).unwrap_or_default(),
                language: u8::try_from(n("language")?).ok().filter(|l| usize::from(*l) < LANGUAGES.len())?,
            })
        })
        .collect()
}

impl Ports {
    pub fn hosts(&self, family: Family) -> Result<Vec<Host>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT name, description, port, phone, controllers, address FROM hosts WHERE family = ?1 ORDER BY name")?;
        let rows = q.query_map(params![family.index()], |r| {
            Ok(Host {
                family,
                name: r.get(0)?,
                description: r.get(1)?,
                port: r.get(2)?,
                phone: r.get(3)?,
                controllers: controllers_from(&r.get::<_, String>(4)?),
                address: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn host(&self, family: Family, name: &str) -> Result<Option<Host>> {
        Ok(self.hosts(family)?.into_iter().find(|h| h.name.eq_ignore_ascii_case(name)))
    }

    /// Any family's host by its name (hosts share the Clearinghouse's
    /// names, so one name is one host).
    pub fn any_host(&self, name: &str) -> Result<Option<Host>> {
        for f in Family::ALL {
            if let Some(h) = self.host(f, name)? {
                return Ok(Some(h));
            }
        }
        Ok(None)
    }

    /// Add a host, or replace the one named `was`, which is then no port's
    /// default host; it becomes its port's if that has none
    /// (IBMHostSvcUserInterfaceImpl entry 7, by catch 20).
    pub fn put_host(&self, was: Option<&str>, h: &Host) -> Result<()> {
        let c = self.db.lock();
        if let Some(w) = was {
            c.execute("DELETE FROM hosts WHERE name = ?1", params![w])?;
            c.execute("DELETE FROM default_hosts WHERE host = ?1", params![w])?;
        }
        c.execute(
            "INSERT INTO hosts (name, family, description, port, phone, controllers, address) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![h.name, h.family.index(), h.description, h.port, h.phone, controllers_text(&h.controllers), h.address],
        )?;
        c.execute("INSERT OR IGNORE INTO default_hosts (port, family, host) VALUES (?1, ?2, ?3)", params![h.port, h.family.index(), h.name])?;
        Ok(())
    }

    pub fn delete_host(&self, name: &str) -> Result<bool> {
        let c = self.db.lock();
        c.execute("DELETE FROM default_hosts WHERE host = ?1", params![name])?;
        Ok(c.execute("DELETE FROM hosts WHERE name = ?1", params![name])? > 0)
    }

    /// The host a port reaches by default, for a family.
    pub fn default_host(&self, port: &str, family: Family) -> Result<Option<String>> {
        let c = self.db.lock();
        Ok(c.query_row("SELECT host FROM default_hosts WHERE port = ?1 AND family = ?2", params![port, family.index()], |r| r.get(0)).optional()?)
    }

    pub fn set_default_host(&self, port: &str, family: Family, host: &str) -> Result<()> {
        self.db.lock().execute(
            "INSERT INTO default_hosts (port, family, host) VALUES (?1, ?2, ?3) ON CONFLICT (port, family) DO UPDATE SET host = ?3",
            params![port, family.index(), host],
        )?;
        Ok(())
    }

    /// A port's default host goes, or goes on under the port's new name.
    pub fn move_default_host(&self, port: &str, to: Option<(&str, Family)>) -> Result<()> {
        let c = self.db.lock();
        if let Some((new, family)) = to {
            c.execute("UPDATE default_hosts SET port = ?1 WHERE port = ?2 AND family = ?3", params![new, port, family.index()])?;
            c.execute("DELETE FROM default_hosts WHERE port = ?1 AND family <> ?2", params![new, family.index()])?;
        }
        if to.is_none_or(|(new, _)| !new.eq_ignore_ascii_case(port)) {
            c.execute("DELETE FROM default_hosts WHERE port = ?1", params![port])?;
        }
        Ok(())
    }

    /// Whether a host is some port's default.
    pub fn is_default_host(&self, host: &str) -> Result<bool> {
        Ok(self.db.lock().prepare("SELECT 1 FROM default_hosts WHERE host = ?1")?.exists(params![host])?)
    }

    /// Whether a family's emulation is to run while the service does
    /// (kept across restarts).  Stopping it refuses new sessions; those
    /// open are ended by the caller, or end by themselves (quiescing).
    pub fn emulating(&self, family: Family) -> bool {
        let c = self.db.lock();
        c.query_row("SELECT started FROM emulation WHERE family = ?1", params![family.index()], |r| r.get::<_, bool>(0)).optional().ok().flatten().unwrap_or(false)
    }

    pub fn set_emulating(&self, family: Family, on: bool) -> Result<()> {
        if on {
            self.sessions(family).started_at(crate::time::DateTime::now().unix_seconds());
        }
        self.db.lock().execute(
            "INSERT INTO emulation (family, started) VALUES (?1, ?2) ON CONFLICT (family) DO UPDATE SET started = ?2",
            params![family.index(), on],
        )?;
        Ok(())
    }

    /// A family's sessions now open.
    pub fn sessions(&self, family: Family) -> Arc<Sessions> {
        self.emulations.lock().unwrap_or_else(|p| p.into_inner()).entry(family).or_default().clone()
    }

    /// The hosts, of any family, reached through `port`.
    pub fn hosts_on(&self, port: &str) -> Result<Vec<Host>> {
        let mut v = Vec::new();
        for f in Family::ALL {
            v.extend(self.hosts(f)?.into_iter().filter(|h| h.port.eq_ignore_ascii_case(port)));
        }
        Ok(v)
    }

}

/// The terminal a session's address names, or None for any that is free.
/// Services 11.2 (SNALUExecImpl) takes the low byte alone, 255 for any:
/// Star writes 65535, the XWS emulator 255 below a `Screen` byte.
pub fn terminal_number(address: u16) -> Option<u8> {
    let [_, n] = address.to_be_bytes();
    (n != 0xFF).then_some(n)
}

/// The IBM 3278 a workstation's emulation can show, from the high byte of
/// its terminal address.  Services 11.2 checks the host's BIND against it
/// (SNALUSessionImpl2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    /// 24 lines of 80, which every emulation has.
    #[default]
    Model2,
    /// 12 lines of 40 (number 4).
    Model1,
    /// 32 lines of 80 (number 1).
    Model3,
    /// 43 lines of 80 (number 2).
    Model4,
    /// 27 lines of 132 (number 3).
    Model5,
}

impl Screen {
    /// 0 and 255 leave it open.  5 is any size up to 43 lines and 132
    /// columns: the host is given the one every emulation has.
    pub fn of(address: u16) -> Screen {
        match address.to_be_bytes()[0] {
            1 => Screen::Model3,
            2 => Screen::Model4,
            3 => Screen::Model5,
            4 => Screen::Model1,
            _ => Screen::Model2,
        }
    }

    /// Its default screen's lines and columns, then its alternate one's.
    pub fn sizes(self) -> [u16; 4] {
        match self {
            Screen::Model1 => [12, 40, 12, 40],
            Screen::Model2 => [24, 80, 24, 80],
            Screen::Model3 => [24, 80, 32, 80],
            Screen::Model4 => [24, 80, 43, 80],
            Screen::Model5 => [24, 80, 27, 132],
        }
    }
}

/// A virtual controller as a session names it (Services 8.0 Programmer's
/// Guide B.2.5): the host's name, `#`, the controller's number in octal
/// and `B`, such as `PaloAltoHost#5B`.  A name without a number means the
/// host with all its controllers.
pub fn controller_name(name: &str) -> (&str, Option<u8>) {
    let number = |s: &str| u8::from_str_radix(s.strip_suffix(['B', 'b'])?, 8).ok();
    match name.rsplit_once('#') {
        Some((host, n)) if number(n).is_some() => (host, number(n)),
        _ => (name, None),
    }
}

/// One device of a host: its number across the host's controllers in
/// order (what sessions and statistics go by), and its controller and
/// port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub number: u16,
    pub controller: usize,
    pub port: u8,
}

impl Host {
    /// The devices of the controller numbered `address`, or of all of
    /// them; None if the host has no such controller.
    pub fn places(&self, address: Option<u8>) -> Option<Vec<Place>> {
        let known = address.is_none_or(|a| self.controllers.iter().any(|c| c.address == a));
        let all = self.controllers.iter().enumerate().flat_map(|(i, c)| (0..c.ports).map(move |port| (i, c.address, port)));
        known.then(|| {
            (0..).zip(all).filter(|(_, (_, a, _))| address.is_none_or(|want| want == *a)).map(|(number, (controller, _, port))| Place { number, controller, port }).collect()
        })
    }
}

/// A family's open sessions: the devices in use, and the sessions'
/// stop flags; and each device's use since the server started.
#[derive(Debug, Default)]
pub struct Sessions {
    open: std::sync::Mutex<Vec<(String, u16, Arc<std::sync::atomic::AtomicBool>)>>,
    count: AtomicU32,
    devices: std::sync::Mutex<Vec<(String, u16, Device)>>,
    /// When the emulation was last started in this run (Unix seconds); 0
    /// if it has not been.
    started: std::sync::atomic::AtomicI64,
}

/// One device's use, as Show RS232C Port Statistics gives it: its
/// present or last user, that session's start and end (Unix seconds), and
/// the sessions refused because it was in use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Device {
    pub user: String,
    pub start: i64,
    pub end: Option<i64>,
    pub busy_rejects: u64,
}

impl Sessions {
    /// Take a device of a host for `user`; None if it is in use (a busy
    /// reject).
    pub fn take(&self, host: &str, terminal: u16, user: &str, now: i64) -> Option<Arc<std::sync::atomic::AtomicBool>> {
        let mut open = self.open.lock().unwrap_or_else(|p| p.into_inner());
        let busy = open.iter().any(|(h, t, _)| h.eq_ignore_ascii_case(host) && *t == terminal);
        self.with_device(host, terminal, |d| match busy {
            true => d.busy_rejects += 1,
            false => *d = Device { user: user.to_string(), start: now, end: None, busy_rejects: d.busy_rejects },
        });
        if busy {
            return None;
        }
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        open.push((host.to_string(), terminal, stop.clone()));
        self.count.store(open.len() as u32, Ordering::Relaxed);
        Some(stop)
    }

    /// Whether a device of a host is in a session.
    pub fn in_use(&self, host: &str, terminal: u16) -> bool {
        self.open.lock().unwrap_or_else(|p| p.into_inner()).iter().any(|(h, t, _)| h.eq_ignore_ascii_case(host) && *t == terminal)
    }

    pub fn give_back(&self, host: &str, terminal: u16, now: i64) {
        let mut open = self.open.lock().unwrap_or_else(|p| p.into_inner());
        open.retain(|(h, t, _)| !(h.eq_ignore_ascii_case(host) && *t == terminal));
        self.count.store(open.len() as u32, Ordering::Relaxed);
        self.with_device(host, terminal, |d| d.end = d.end.or(Some(now)));
    }

    fn with_device(&self, host: &str, terminal: u16, f: impl FnOnce(&mut Device)) {
        let mut devices = self.devices.lock().unwrap_or_else(|p| p.into_inner());
        match devices.iter_mut().find(|(h, t, _)| h.eq_ignore_ascii_case(host) && *t == terminal) {
            Some((_, _, d)) => f(d),
            None => {
                let mut d = Device::default();
                f(&mut d);
                devices.push((host.to_string(), terminal, d));
            }
        }
    }

    /// The devices of `host` used since the server started, by address.
    pub fn devices(&self, host: &str) -> Vec<(u16, Device)> {
        let mut v: Vec<(u16, Device)> = self.devices.lock().unwrap_or_else(|p| p.into_inner()).iter().filter(|(h, _, _)| h.eq_ignore_ascii_case(host)).map(|(_, t, d)| (*t, d.clone())).collect();
        v.sort_by_key(|(t, _)| *t);
        v
    }

    /// Note that the emulation was started now.
    pub fn started_at(&self, now: i64) {
        self.started.store(now, Ordering::Relaxed);
    }

    /// When the emulation was last started in this run.
    pub fn started(&self) -> Option<i64> {
        Some(self.started.load(Ordering::Relaxed)).filter(|t| *t != 0)
    }

    pub fn active(&self) -> u32 {
        self.count.load(Ordering::Relaxed)
    }

    /// End every session.
    pub fn stop(&self) {
        for (_, _, f) in self.open.lock().unwrap_or_else(|p| p.into_inner()).iter() {
            f.store(true, Ordering::Relaxed);
        }
    }
}

/// A host's controllers as ibm3270HostData (20002),
/// siemens9750HostData (20003) and the later families' property 60 hold
/// them, the layout Services writes (ECServiceConfig's IBM, Siemens and
/// Fuji host utilities, FujiHostSvcUtilitiesImpl entry 13 the same as IBM's; described by
/// CHEntriesImpl): a sequence of controllers, each its address, its number
/// of ports, its link type word, its language in Services' numbering, then
/// a sequence of its ports, each its terminal's IBM 3278 model
/// (CHEntryConvertImpl takes 1 to 5; Services' hosts all have 2) and the
/// group allowed on the port (an empty name for
/// everyone).  `bsc` says whether the host's port is a BSC line.
pub fn data_item(h: &Host, bsc: bool) -> Vec<u16> {
    let n = crate::chs::Name::parse(&h.name, &crate::chs::Name::default());
    let mut w = crate::xns::courier::Writer::default();
    w.word(h.controllers.len() as u16);
    for c in &h.controllers {
        w.word(u16::from(c.address)).word(u16::from(c.ports)).word(link_word(h.family, bsc)).word(services_language(c.language));
        w.word(u16::from(c.ports));
        for p in 0..c.ports {
            w.word(TERMINAL_MODEL);
            let g = c.group(p);
            let group = if g.is_empty() { crate::chs::Name::default() } else { crate::chs::Name::parse(g, &crate::chs::Name::new("", &n.domain, &n.organization)) };
            group.write(&mut w);
        }
    }
    w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect()
}

/// What a host's Clearinghouse entry says: its description under its
/// family's property, its controllers (`data_item`) and this server's
/// address (where its sessions are had); and an IBM 3270 host's port
/// (IBMHostSvcUtilitiesImpl entry 14).
pub fn items(h: &Host, bsc: bool, at: crate::xns::idp::Addr) -> Vec<(u32, Vec<u16>)> {
    use crate::chs::{name_item, property, string_item, Name};
    let mut items = vec![
        (h.family.property(), string_item(&h.description)),
        (h.family.data_property(), data_item(h, bsc)),
        (property::ADDRESS_LIST, crate::xns::address_item(at)),
    ];
    if h.family == Family::Ibm3270 {
        items.push((property::IBM3270_HOST_BACK, name_item(&Name::parse(&h.port, &Name::default()))));
    }
    items
}

/// Register a host in the Clearinghouse.
pub fn register(chs: &crate::chs::Database, h: &Host, bsc: bool, at: crate::xns::idp::Addr) -> crate::chs::Result<()> {
    chs.enter(&crate::chs::Name::parse(&h.name, &crate::chs::Name::default()), &items(h, bsc, at))
}

#[cfg(test)]
mod tests;
