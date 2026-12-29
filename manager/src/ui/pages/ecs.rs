//! The External Communication Service: its RS-232-C ports, IBM 3270 hosts
//! (each merged with its backing 3270 port), and the TCP-IP Services entry
//! in one list, with how much went over each and the chosen item's full
//! settings beside the traffic.  Host emulation starts and stops with the
//! service itself; ports, hosts, and the TCP-IP Services entry may be
//! changed at any time.

use super::super::entries::{self, Takes};
use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, style, widgets};
use super::services::Health;
use crate::model::{EmulatedHost, HostController, Port, RunState, TcpEntry};
use crate::saved::Tab as EntryTab;
use drongo::ecs::hosts::LANGUAGES;
use eframe::egui;
use serde_json::{json, Value};
use std::time::Duration;

const ASYNC_TERM: &str = "Asynchronous Terminal Emulation";
const ASYNC_DIAL: &str = "Asynchronous Dial-in";
const ASYNC_BOTH: &str = "Asynchronous Terminal Emulation and Dial-in";
const IBM_SNA: &str = "IBM 3270 SNA Emulation";
const IBM_BSC: &str = "IBM 3270 BSC Emulation";
const IBM_USES: &[&str] = &[IBM_BSC, IBM_SNA];
const USES: &[&str] = drongo::ecs::USES;
const DATA_BITS: &[&str] = &["five", "six", "seven", "eight"];
const PARITIES: &[&str] = &["none", "odd", "even"];
const STOP_BITS: &[&str] = &["one", "two"];
const PROTOCOLS: &[&str] = &["Automatic", "Raw TCP", "Telnet", "SSH"];
const BSC_BUFFERS: &[&str] = &["128", "256", "512"];
/// Preset terminal types offered beside the free-text field: none, those
/// of ViewPoint 2.0's emulators (Host Interfaces Reference, volume 9:
/// KSR35, VT100 with its VT52 mode, VT640, Tektronix 4014), VT220, ANSI,
/// and xterm.
const TERMINAL_TYPES: &[&str] = &["", "TTY35", "VT52", "VT100", "VT220", "VT640", "TEK4014", "ANSI", "xterm"];
// The settings above and below are sent to the server as they are; only
// their labels (from the functions after them) are shown.
const SPEEDS: &[&str] = &["50 bps", "75 bps", "110 bps", "134.5 bps", "150 bps", "300 bps", "600 bps", "1200 bps", "2400 bps", "3600 bps", "4800 bps", "7200 bps", "9600 bps", "19200 bps", "28800 bps", "38400 bps", "48000 bps", "56000 bps", "57600 bps"];
const IBM_3270: &str = "IBM 3270";
const NEW_BSC_PORT: &str = "__new_bsc__";
const NEW_SNA_PORT: &str = "__new_sna__";

/// A port use's label.
fn use_label(usage: &str) -> String {
    match usage {
        ASYNC_TERM => t!("external-communication-use-terminal"),
        ASYNC_DIAL => t!("external-communication-use-dial-in"),
        ASYNC_BOTH => t!("external-communication-use-terminal-and-dial-in"),
        IBM_SNA => t!("external-communication-use-ibm3270-sna"),
        IBM_BSC => t!("external-communication-use-ibm3270-bsc"),
        "Siemens 9750 MSV1 Emulation" => t!("external-communication-use-siemens"),
        "Fujitsu 6650 Emulation" => t!("external-communication-use-fujitsu"),
        "Hitachi 560 Emulation" => t!("external-communication-use-hitachi"),
        "Nec 6300 Emulation" => t!("external-communication-use-nec"),
        "Univac 50 Emulation" => t!("external-communication-use-univac"),
        other => other.to_string(),
    }
}

/// A count of data bits' label.
fn data_bits_label(bits: &str) -> String {
    match bits {
        "five" => t!("external-communication-data-bits-five"),
        "six" => t!("external-communication-data-bits-six"),
        "seven" => t!("external-communication-data-bits-seven"),
        "eight" => t!("external-communication-data-bits-eight"),
        other => other.to_string(),
    }
}

/// A parity's label.
fn parity_label(parity: &str) -> String {
    match parity {
        "none" => t!("external-communication-parity-none"),
        "odd" => t!("external-communication-parity-odd"),
        "even" => t!("external-communication-parity-even"),
        other => other.to_string(),
    }
}

/// A count of stop bits' label.
fn stop_bits_label(bits: &str) -> String {
    match bits {
        "one" => t!("external-communication-stop-bits-one"),
        "two" => t!("external-communication-stop-bits-two"),
        other => other.to_string(),
    }
}

/// A protocol's label.
fn protocol_label(protocol: &str) -> String {
    match protocol {
        "Automatic" => t!("external-communication-protocol-automatic"),
        "Raw TCP" => t!("external-communication-protocol-raw"),
        "Telnet" => t!("external-communication-protocol-telnet"),
        "SSH" => t!("external-communication-protocol-ssh"),
        other => other.to_string(),
    }
}

/// A terminal type's label: its name, as a host is told it.
fn terminal_type_label(name: &str) -> String {
    if name.is_empty() {
        t!("external-communication-terminal-type-none")
    } else {
        name.to_string()
    }
}

/// A line speed's label ("9600 bps").
fn speed_label(speed: &str) -> String {
    speed.strip_suffix(" bps").map_or_else(|| speed.to_string(), |rate| t!("external-communication-speed-bps", rate = rate))
}

fn identity(s: &str) -> String {
    s.to_string()
}

fn is_async_use(usage: &str) -> bool {
    matches!(usage, ASYNC_TERM | ASYNC_DIAL | ASYNC_BOTH)
}

fn is_ibm3270_use(usage: &str) -> bool {
    matches!(usage, IBM_BSC | IBM_SNA)
}

fn next_free_line(existing: &[Port]) -> u16 {
    (0..=drongo::ecs::LAST_LOCAL_LINE)
        .find(|n| !existing.iter().any(|p| p.line == *n))
        .unwrap_or(0)
}

fn valid_line(n: u16) -> bool {
    n <= drongo::ecs::LAST_LOCAL_LINE || drongo::ecs::ciu_slot(n).is_some()
}

/// Pending change to a port's SSH private key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum KeyAction {
    #[default]
    Keep,
    Set { pem: String, file: String },
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyTarget {
    Edit,
    Add,
}

/// A port's settings as edited.
#[derive(Clone, Debug, Default)]
struct Edit {
    /// Its name on the server; None for a new one.
    was: Option<String>,
    name: String,
    description: String,
    line: String,
    usage: String,
    data_bits: String,
    parity: String,
    stop_bits: String,
    speed: String,
    full_duplex: bool,
    flow: bool,
    dce: bool,
    autodialer: bool,
    access: String,
    auto_its: bool,
    host: String,
    protocol: String,
    terminal_type: String,
    ssh_user: String,
    ssh_has_key: bool,
    ssh_key_action: KeyAction,
    ssh_key_error: Option<String>,
    nrzi: bool,
    idle_flags: bool,
    /// When adding a new IBM 3270 port, optionally create the matching
    /// IBM 3270 Host entry in the same step.
    create_host: bool,
    host_name: String,
    host_address: String,
}

impl PartialEq for Edit {
    fn eq(&self, other: &Self) -> bool {
        self.was == other.was
            && self.name == other.name
            && self.description == other.description
            && self.line == other.line
            && self.usage == other.usage
            && self.data_bits == other.data_bits
            && self.parity == other.parity
            && self.stop_bits == other.stop_bits
            && self.speed == other.speed
            && self.full_duplex == other.full_duplex
            && self.flow == other.flow
            && self.dce == other.dce
            && self.autodialer == other.autodialer
            && self.access == other.access
            && self.auto_its == other.auto_its
            && self.host == other.host
            && self.protocol == other.protocol
            && self.terminal_type == other.terminal_type
            && self.ssh_user == other.ssh_user
            && self.ssh_has_key == other.ssh_has_key
            && self.ssh_key_action == other.ssh_key_action
            && self.nrzi == other.nrzi
            && self.idle_flags == other.idle_flags
            && self.create_host == other.create_host
            && self.host_name == other.host_name
            && self.host_address == other.host_address
    }
}

impl Eq for Edit {}

impl Edit {
    /// A new port with sensible defaults (next free local line, async
    /// terminal emulation, 9600 bps, 8N1, full duplex, Automatic).
    fn new(existing: &[Port]) -> Edit {
        Edit {
            line: next_free_line(existing).to_string(),
            usage: ASYNC_TERM.into(),
            data_bits: "eight".into(),
            parity: "none".into(),
            stop_bits: "one".into(),
            speed: "9600 bps".into(),
            full_duplex: true,
            protocol: "Automatic".into(),
            idle_flags: true,
            create_host: true,
            ..Edit::default()
        }
    }

    fn of(p: &Port) -> Edit {
        Edit {
            was: Some(p.name.clone()),
            name: short(&p.name).into(),
            description: p.description.clone(),
            line: p.line.to_string(),
            usage: p.usage.clone(),
            data_bits: p.data_bits.clone(),
            parity: p.parity.clone(),
            stop_bits: p.stop_bits.clone(),
            speed: p.speed.clone(),
            full_duplex: p.full_duplex,
            flow: p.flow.is_some(),
            dce: p.dce,
            autodialer: p.autodialer,
            access: p.access.clone(),
            auto_its: p.auto_its,
            host: p.host.clone(),
            protocol: p.protocol.clone(),
            terminal_type: p.terminal_type.clone(),
            ssh_user: p.ssh_user.clone(),
            ssh_has_key: p.ssh_has_key,
            ssh_key_action: KeyAction::Keep,
            ssh_key_error: None,
            nrzi: p.nrzi,
            idle_flags: p.idle_flags,
            create_host: false,
            host_name: String::new(),
            host_address: String::new(),
        }
    }

    fn line(&self) -> Option<u16> {
        self.line.trim().parse().ok().filter(|n| valid_line(*n))
    }

    fn is_async(&self) -> bool {
        is_async_use(&self.usage)
    }

    fn is_ibm3270(&self) -> bool {
        is_ibm3270_use(&self.usage)
    }

    fn is_sna(&self) -> bool {
        self.usage == IBM_SNA
    }

    fn dial_in(&self) -> bool {
        matches!(self.usage.as_str(), ASYNC_DIAL | ASYNC_BOTH)
    }

    /// The port reaches an async host, in some protocol, whether or not
    /// it also takes dial-in calls.
    fn emulation(&self) -> bool {
        matches!(self.usage.as_str(), ASYNC_TERM | ASYNC_BOTH)
    }

    /// A Telnet or SSH host may use the terminal's type.
    fn may_be_telnet(&self) -> bool {
        self.emulation() && self.protocol != "Raw TCP"
    }

    fn is_ssh(&self) -> bool {
        self.emulation() && self.protocol == "SSH"
    }

    /// Everything the server needs is given.
    fn complete(&self) -> bool {
        let base = self.line().is_some()
            && !self.name.trim().is_empty()
            && !self.usage.trim().is_empty()
            && !self.speed.trim().is_empty();
        if !base {
            return false;
        }
        if self.is_async() {
            if [&self.data_bits, &self.parity, &self.stop_bits].iter().any(|x| x.trim().is_empty()) {
                return false;
            }
            if self.may_be_telnet() && !drongo::ecs::terminal_type_fits(self.terminal_type.trim()) {
                return false;
            }
        }
        if self.was.is_none() && self.is_ibm3270() && self.create_host {
            return !self.host_name.trim().is_empty();
        }
        true
    }

    fn json(&self) -> Value {
        let mut obj = serde_json::Map::new();
        obj.insert("name".into(), json!(self.name.trim()));
        obj.insert("description".into(), json!(self.description));
        obj.insert("line".into(), json!(self.line()));
        obj.insert("use".into(), json!(self.usage));
        obj.insert("dataBits".into(), json!(self.data_bits));
        obj.insert("parity".into(), json!(self.parity));
        obj.insert("stopBits".into(), json!(self.stop_bits));
        obj.insert("speed".into(), json!(self.speed));
        obj.insert("fullDuplex".into(), json!(self.full_duplex));
        obj.insert("flow".into(), if self.is_async() && self.flow { json!({"xon": 17, "xoff": 19}) } else { Value::Null });
        obj.insert("dce".into(), json!(self.is_async() && self.dce));
        obj.insert("autodialer".into(), json!(self.autodialer));
        obj.insert("access".into(), json!(if self.emulation() { self.access.as_str() } else { "" }));
        obj.insert("autoIts".into(), json!(self.dial_in() && self.auto_its));
        obj.insert("host".into(), json!(if self.emulation() { self.host.trim() } else { "" }));
        obj.insert("protocol".into(), json!(if self.emulation() { self.protocol.as_str() } else { "Automatic" }));
        obj.insert("terminalType".into(), json!(if self.may_be_telnet() { self.terminal_type.trim() } else { "" }));
        obj.insert("sshUser".into(), json!(if self.is_ssh() { self.ssh_user.trim() } else { "" }));
        if self.is_ssh() {
            match &self.ssh_key_action {
                KeyAction::Keep => {}
                KeyAction::Set { pem, .. } => {
                    obj.insert("sshKey".into(), json!(pem));
                }
                KeyAction::Clear => {
                    obj.insert("sshKey".into(), json!(""));
                }
            }
        }
        obj.insert("nrzi".into(), json!(self.is_sna() && self.nrzi));
        obj.insert("idleFlags".into(), json!(!self.is_async() && self.idle_flags));
        Value::Object(obj)
    }

    fn paired_host_json(&self) -> Option<Value> {
        if self.was.is_some() || !self.is_ibm3270() || !self.create_host {
            return None;
        }
        let bsc = self.usage == IBM_BSC;
        Some(json!({
            "family": IBM_3270,
            "name": self.host_name.trim(),
            "description": self.description.trim(),
            "port": self.name.trim(),
            "address": self.host_address.trim(),
            "default": true,
            "controllers": [{
                "address": 1,
                "buffer": if bsc { 256 } else { 265 },
                "ports": 8,
                "language": "English (US)",
            }],
        }))
    }
}

/// A TCP-IP Services entry as edited in the bottom pane.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct TcpDraft {
    name: String,
    description: String,
}

impl TcpDraft {
    fn of(e: &TcpEntry) -> TcpDraft {
        TcpDraft { name: short(&e.name).to_string(), description: e.description.clone() }
    }
}

/// An IBM 3270 host's settings as edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct HostEdit {
    /// Its full name on the server; None for a new host.
    was: Option<String>,
    name: String,
    description: String,
    /// Backing RS-232-C port name, or `NEW_BSC_PORT` / `NEW_SNA_PORT`.
    port: String,
    phone: String,
    address: String,
    default: bool,
    controller_address: String,
    xid: String,
    devices: String,
    buffer: String,
    language: String,
    access: String,
}

impl HostEdit {
    fn new(ports: &[Port], ibm_hosts: &[EmulatedHost], can_create_port: bool) -> HostEdit {
        let unattached = ports
            .iter()
            .find(|p| is_ibm3270_use(&p.usage) && !ibm_hosts.iter().any(|h| h.port.eq_ignore_ascii_case(&p.name)))
            .map(|p| p.name.clone());
        let port = unattached
            .or_else(|| can_create_port.then(|| NEW_BSC_PORT.to_string()))
            .or_else(|| ports.iter().find(|p| is_ibm3270_use(&p.usage)).map(|p| p.name.clone()))
            .unwrap_or_default();
        let bsc = port == NEW_BSC_PORT || ports.iter().any(|p| p.name == port && p.usage == IBM_BSC);
        HostEdit {
            port,
            default: true,
            controller_address: "1".into(),
            devices: "8".into(),
            buffer: if bsc { "256".into() } else { "265".into() },
            language: "English (US)".into(),
            ..HostEdit::default()
        }
    }

    fn of(h: &EmulatedHost) -> HostEdit {
        let c = h.controllers.first().cloned().unwrap_or(HostController {
            address: 1,
            xid: String::new(),
            buffer: 256,
            ports: 8,
            access: Vec::new(),
            language: "English (US)".into(),
        });
        HostEdit {
            was: Some(h.name.clone()),
            name: short(&h.name).to_string(),
            description: h.description.clone(),
            port: h.port.clone(),
            phone: h.phone.clone(),
            address: h.address.clone(),
            default: h.default,
            controller_address: c.address.to_string(),
            xid: c.xid,
            devices: c.ports.to_string(),
            buffer: c.buffer.to_string(),
            language: if c.language.is_empty() { "English (US)".into() } else { c.language },
            access: c.access.first().cloned().unwrap_or_default(),
        }
    }

    fn is_bsc(&self, ports: &[Port]) -> bool {
        if self.port == NEW_BSC_PORT {
            true
        } else if self.port == NEW_SNA_PORT {
            false
        } else {
            ports.iter().any(|p| p.name.eq_ignore_ascii_case(&self.port) && p.usage == IBM_BSC)
        }
    }

    fn controller_address(&self, bsc: bool) -> Option<u8> {
        let n: u8 = self.controller_address.trim().parse().ok()?;
        let ok = if bsc { n <= 31 } else { n >= 1 };
        ok.then_some(n)
    }

    fn devices(&self) -> Option<u8> {
        self.devices.trim().parse().ok().filter(|n| (1..=8).contains(n))
    }

    fn buffer(&self) -> Option<u16> {
        self.buffer.trim().parse().ok().filter(|b| (60..=512).contains(b))
    }

    fn phone_valid(&self) -> bool {
        let p = self.phone.trim();
        p.is_empty() || drongo::ecs::hosts::phone_ok(p)
    }

    fn xid_valid(&self, bsc: bool) -> bool {
        let x = self.xid.trim();
        bsc || x.is_empty() || drongo::ecs::hosts::xid_ok(x)
    }

    fn complete_for(&self, bsc: bool) -> bool {
        !self.name.trim().is_empty()
            && !self.port.trim().is_empty()
            && self.controller_address(bsc).is_some()
            && self.devices().is_some()
            && self.buffer().is_some()
            && !self.language.trim().is_empty()
            && self.phone_valid()
            && self.xid_valid(bsc)
    }

    fn complete(&self, ports: &[Port]) -> bool {
        self.complete_for(self.is_bsc(ports))
    }

    fn json_for(&self, bsc: bool) -> Value {
        let devs = self.devices().unwrap_or(8);
        let access = vec![self.access.trim().to_string(); usize::from(devs)];
        let mut host = json!({
            "family": IBM_3270,
            "name": self.name.trim(),
            "description": self.description.trim(),
            "phone": if bsc { "" } else { self.phone.trim() },
            "address": self.address.trim(),
            "default": self.default,
            "controllers": [{
                "address": self.controller_address(bsc).unwrap_or(1),
                "xid": if bsc { "" } else { self.xid.trim() },
                "buffer": self.buffer().unwrap_or(if bsc { 256 } else { 265 }),
                "ports": devs,
                "access": access,
                "language": self.language,
            }],
        });
        if let Some(o) = host.as_object_mut() {
            match self.port.as_str() {
                NEW_BSC_PORT => {
                    o.insert("createPort".into(), json!("BSC"));
                }
                NEW_SNA_PORT => {
                    o.insert("createPort".into(), json!("SNA"));
                }
                p => {
                    o.insert("port".into(), json!(p));
                }
            }
        }
        host
    }

    fn json(&self, ports: &[Port]) -> Value {
        self.json_for(self.is_bsc(ports))
    }
}

/// A merged IBM 3270 host and its backing RS-232-C port as edited together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct IbmEdit {
    host: HostEdit,
    /// The backing RS-232-C port when present on the server.
    port: Option<Edit>,
}

impl IbmEdit {
    fn of(h: &EmulatedHost, p: Option<&Port>) -> IbmEdit {
        IbmEdit { host: HostEdit::of(h), port: p.map(Edit::of) }
    }

    fn is_bsc(&self, ports: &[Port]) -> bool {
        self.port.as_ref().map_or_else(|| self.host.is_bsc(ports), |p| p.usage == IBM_BSC)
    }

    fn complete(&self, ports: &[Port]) -> bool {
        let bsc = self.is_bsc(ports);
        self.host.complete_for(bsc) && self.port.as_ref().is_none_or(Edit::complete)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Selection {
    Port(String),
    Ibm3270(String),
    Tcp,
}

enum Row<'a> {
    Port(&'a Port),
    Ibm3270 { host: &'a EmulatedHost, port: Option<&'a Port> },
}

impl<'a> Row<'a> {
    fn port(&self) -> Option<&'a Port> {
        match self {
            Row::Port(p) => Some(p),
            Row::Ibm3270 { port, .. } => *port,
        }
    }

    fn matches(&self, sel: &Selection) -> bool {
        match (self, sel) {
            (Row::Port(p), Selection::Port(n)) => p.name == *n,
            (Row::Ibm3270 { host, .. }, Selection::Ibm3270(n)) => host.name == *n,
            (Row::Port(_) | Row::Ibm3270 { .. }, Selection::Tcp | Selection::Port(_) | Selection::Ibm3270(_)) => false,
        }
    }

    fn selection(&self) -> Selection {
        match self {
            Row::Port(p) => Selection::Port(p.name.clone()),
            Row::Ibm3270 { host, .. } => Selection::Ibm3270(host.name.clone()),
        }
    }
}

fn build_rows<'a>(ports: &'a [Port], ibm_hosts: &'a [EmulatedHost]) -> Vec<Row<'a>> {
    let mut rows = Vec::with_capacity(ports.len() + ibm_hosts.len());
    for p in ports {
        let claimed = is_ibm3270_use(&p.usage) && ibm_hosts.iter().any(|h| h.port.eq_ignore_ascii_case(&p.name));
        if !claimed {
            rows.push(Row::Port(p));
        }
    }
    for host in ibm_hosts {
        let port = ports.iter().find(|p| p.name.eq_ignore_ascii_case(&host.port));
        rows.push(Row::Ibm3270 { host, port });
    }
    rows
}

#[derive(Default)]
pub struct State {
    sort: Sort,
    selected: Option<Selection>,
    /// The chosen standalone port's settings.
    edit: kit::Draft<Edit>,
    /// The chosen merged IBM 3270 host and backing port's settings.
    ibm_edit: kit::Draft<IbmEdit>,
    /// The TCP-IP Services entry when selected in the grid.
    tcp_draft: kit::Draft<TcpDraft>,
    adding: Option<Edit>,
    adding_host: Option<HostEdit>,
    picking_key: Option<(KeyTarget, crate::host::Picking)>,
    /// The TCP-IP Services entry, None when there is none.
    tcp: Fetch<Option<TcpEntry>>,
    tcp_edit: Option<TcpEntry>,
    tcp_stale: bool,
}

fn load_ssh_key(path: &std::path::Path) -> Result<(String, String), String> {
    let bytes = kit::read_file(path)?;
    let pem = String::from_utf8(bytes).map_err(|_| t!("external-communication-ssh-key-invalid-utf8"))?;
    drongo::ecs::ssh_key_valid(&pem)?;
    let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok((pem, file))
}

fn poll_key_picker(st: &mut State) {
    let Some((target, mut picker)) = st.picking_key.take() else { return };
    if let Some(paths) = picker.take() {
        if let Some(path) = paths.into_iter().next() {
            let slot = match target {
                KeyTarget::Edit => Some(&mut st.edit.now),
                KeyTarget::Add => st.adding.as_mut(),
            };
            if let Some(edit) = slot {
                match load_ssh_key(&path) {
                    Ok((pem, file)) => {
                        edit.ssh_key_action = KeyAction::Set { pem, file };
                        edit.ssh_key_error = None;
                    }
                    Err(err) => {
                        edit.ssh_key_error = Some(err);
                    }
                }
            }
        }
    } else {
        st.picking_key = Some((target, picker));
    }
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    poll_key_picker(st);
    let service = here.snap.service("ECS").cloned();
    let running = service.as_ref().is_some_and(|s| s.state == RunState::Started);
    if here.may("ecs.tcp") {
        if st.tcp_stale && here.settled() {
            st.tcp.expire();
            st.tcp_stale = false;
        }
        st.tcp.keep_fresh(here.conn, "ecs.tcp", json!({}), Duration::from_secs(10));
    }
    let ibm = here.snap.hosts.as_ref().and_then(|all| all.iter().find(|f| f.family == IBM_3270)).cloned();
    let ports_for_add = here.snap.ports.clone().unwrap_or_default();
    let ibm_hosts_for_add = ibm.as_ref().map(|f| f.hosts.clone()).unwrap_or_default();

    // `services::title` lays out buttons right-to-left, so emit in reverse
    // to display left-to-right: TCP-IP Services… | Add IBM 3270 Host… | Add Port…
    super::services::title(ui, here, "ECS", &t!("external-communication-title"), |ui, here| {
        if here.button(ui, "ecs.port.put", &t!("external-communication-add-port")) {
            st.adding = Some(Edit::new(&ports_for_add));
        }
        if here.button(ui, "ecs.host.put", &t!("external-communication-add-host")) {
            st.adding_host = Some(HostEdit::new(&ports_for_add, &ibm_hosts_for_add, true));
        }
        let known = st.tcp.ok().is_some();
        if here.button_when(ui, known, "ecs.tcp.put", &t!("external-communication-tcp-entry")) {
            let mut e = st.tcp.ok().cloned().flatten().unwrap_or_default();
            e.name = short(&e.name).to_string();
            st.tcp_edit = Some(e);
        }
    });
    tcp_dialog(ui.ctx(), here, st);

    let Some(ports) = here.snap.ports.clone() else {
        frame::padded(ui, |ui| kit::unavailable(ui, here.allowed("ecs.ports")));
        return;
    };
    let tcp_entry = st.tcp.ok().cloned().flatten();
    let ibm_hosts = ibm.as_ref().map(|f| f.hosts.clone()).unwrap_or_default();
    let ibm_sessions = ibm.as_ref().map_or(0, |f| f.sessions);

    let mut rows = build_rows(&ports, &ibm_hosts);
    let standalone_count = rows.iter().filter(|r| matches!(r, Row::Port(_))).count();
    let in_use = rows.iter().filter(|r| matches!(r, Row::Port(p) if p.statistics.in_use > 0)).count();
    here.status.push(t!("external-communication-status", count = standalone_count, used = in_use));
    here.status.push(t!("external-communication-status-hosts", count = ibm_hosts.len(), used = ibm_sessions));

    if let Some(s) = service.filter(|_| !running) {
        frame::bar(ui, |ui| Health::of(&s, false).show(ui));
    }
    st.sort.apply(&mut rows, |row, c| match c {
        0 => kit::SortKey::Number(row.port().map_or(f64::INFINITY, |p| f64::from(p.line))),
        1 => match row {
            Row::Port(p) => kit::text_key(&p.name),
            Row::Ibm3270 { host, .. } => kit::text_key(&host.name),
        },
        2 => match row {
            Row::Port(p) => kit::text_key(&p.usage),
            Row::Ibm3270 { port, .. } => kit::text_key(port.map_or(IBM_BSC, |p| p.usage.as_str())),
        },
        3 => kit::text_key(row.port().map_or("", |p| p.speed.as_str())),
        4 => match row {
            Row::Port(p) => kit::text_key(&p.host),
            Row::Ibm3270 { host, .. } => kit::text_key(&host.address),
        },
        5 => kit::SortKey::Number(row.port().map_or(0., |p| p.statistics.in_use as f64)),
        6 => kit::SortKey::Number(row.port().map_or(0., |p| p.statistics.connections as f64)),
        7 => kit::SortKey::Number(row.port().map_or(0., |p| p.statistics.denied as f64)),
        8 => kit::SortKey::Number(row.port().map_or(0., |p| p.statistics.sent as f64)),
        _ => kit::SortKey::Number(row.port().map_or(0., |p| p.statistics.received as f64)),
    });

    let still_valid = st.selected.as_ref().is_some_and(|sel| match sel {
        Selection::Tcp => tcp_entry.is_some(),
        Selection::Port(_) | Selection::Ibm3270(_) => rows.iter().any(|r| r.matches(sel)),
    });
    if !still_valid {
        st.selected = rows.first().map(Row::selection).or_else(|| tcp_entry.as_ref().map(|_| Selection::Tcp));
    }

    let selected_idx = st.selected.as_ref().and_then(|sel| match sel {
        Selection::Tcp => tcp_entry.as_ref().map(|_| rows.len()),
        Selection::Port(_) | Selection::Ibm3270(_) => rows.iter().position(|r| r.matches(sel)),
    });

    match st.selected.clone() {
        Some(Selection::Port(n)) => {
            if let Some(Row::Port(p)) = rows.iter().find(|r| matches!(r, Row::Port(p) if p.name == n)) {
                frame::pane(ui, frame::At::Bottom, "port", 326., |ui| port_pane(ui, here, st, p));
            }
        }
        Some(Selection::Ibm3270(n)) => {
            if let Some(Row::Ibm3270 { host, port }) = rows.iter().find(|r| matches!(r, Row::Ibm3270 { host, .. } if host.name == n)) {
                frame::pane(ui, frame::At::Bottom, "ibm-host", 455., |ui| ibm_pane(ui, here, st, host, *port, &ports, &ibm_hosts));
            }
        }
        Some(Selection::Tcp) => {
            if let Some(tcp) = tcp_entry.as_ref() {
                frame::pane(ui, frame::At::Bottom, "port", 240., |ui| tcp_pane(ui, here, st, tcp));
            }
        }
        None => {}
    }

    let columns = [
        Col::new(t!("external-communication-col-line"), 52.).right(),
        Col::new(t!("external-communication-col-name"), 126.),
        Col::rest(t!("external-communication-col-use")),
        Col::new(t!("external-communication-col-settings"), 168.),
        Col::new(t!("external-communication-col-host"), 126.),
        Col::new(t!("external-communication-col-in-use"), 56.).right(),
        Col::new(t!("external-communication-col-connections"), 92.).right(),
        Col::new(t!("external-communication-col-denied"), 58.).right(),
        Col::new(t!("external-communication-col-sent"), 64.).right(),
        Col::new(t!("external-communication-col-received"), 68.).right(),
    ];
    let total = rows.len() + usize::from(tcp_entry.is_some());
    let clicked = Grid::new("ports", &columns).sort(&mut st.sort).selected(selected_idx).show(ui, total, |r, c, ui| {
        if let Some(row) = rows.get(r) {
            match row {
                Row::Port(p) => {
                    let s = &p.statistics;
                    match c {
                        0 => drop(ui.label(p.line.to_string())),
                        1 => drop(ui.label(widgets::strong(ui, short(&p.name))).on_hover_text(&p.name)),
                        2 => drop(ui.label(use_label(&p.usage)).on_hover_text(use_label(&p.usage))),
                        3 => {
                            let text = if is_async_use(&p.usage) {
                                t!("external-communication-line-settings", speed = speed_label(&p.speed), bits = data_bits_label(&p.data_bits), parity = &p.parity)
                            } else if p.full_duplex {
                                t!("external-communication-sync-settings-full", speed = speed_label(&p.speed))
                            } else {
                                t!("external-communication-sync-settings-half", speed = speed_label(&p.speed))
                            };
                            drop(ui.label(text));
                        }
                        4 => drop(ui.label(&p.host)),
                        5 if s.in_use > 0 => drop(ui.label(widgets::strong(ui, kit::count(s.in_use as f64)))),
                        5 => {}
                        6 => drop(ui.label(kit::count(s.connections as f64))),
                        7 if s.denied > 0 => drop(ui.label(widgets::strong(ui, kit::count(s.denied as f64)).color(style::error(ui.visuals())))),
                        7 => {}
                        8 => drop(ui.label(kit::bytes(s.sent as f64))),
                        _ => drop(ui.label(kit::bytes(s.received as f64))),
                    }
                }
                Row::Ibm3270 { host, port } => match c {
                    0 => match port {
                        Some(p) => drop(ui.label(p.line.to_string())),
                        None => drop(widgets::quiet(ui, "—")),
                    },
                    1 => {
                        let hover = match port {
                            Some(p) => format!("{}\n{}", host.name, p.name),
                            None => host.name.clone(),
                        };
                        drop(ui.label(widgets::strong(ui, short(&host.name))).on_hover_text(hover));
                    }
                    2 => {
                        let label = use_label(port.map_or(IBM_BSC, |p| p.usage.as_str()));
                        drop(ui.label(&label).on_hover_text(label));
                    }
                    3 => {
                        let devices = total_devices(host);
                        let text = match port {
                            Some(p) => t!("external-communication-ibm3270-settings", speed = speed_label(&p.speed), devices = devices),
                            None => t!("external-communication-ibm3270-settings-devices", devices = devices),
                        };
                        drop(ui.label(text));
                    }
                    4 => drop(ui.label(&host.address)),
                    5 if port.is_some_and(|p| p.statistics.in_use > 0) => {
                        if let Some(p) = port {
                            drop(ui.label(widgets::strong(ui, kit::count(p.statistics.in_use as f64))));
                        }
                    }
                    5 => {}
                    6 => {
                        if let Some(p) = port {
                            drop(ui.label(kit::count(p.statistics.connections as f64)));
                        }
                    }
                    7 if port.is_some_and(|p| p.statistics.denied > 0) => {
                        if let Some(p) = port {
                            drop(ui.label(widgets::strong(ui, kit::count(p.statistics.denied as f64)).color(style::error(ui.visuals()))));
                        }
                    }
                    7 => {}
                    8 => {
                        if let Some(p) = port {
                            drop(ui.label(kit::bytes(p.statistics.sent as f64)));
                        }
                    }
                    _ => {
                        if let Some(p) = port {
                            drop(ui.label(kit::bytes(p.statistics.received as f64)));
                        }
                    }
                },
            }
        } else if let Some(tcp) = tcp_entry.as_ref() {
            match c {
                0 => drop(widgets::quiet(ui, "—")),
                1 => drop(ui.label(widgets::strong(ui, short(&tcp.name))).on_hover_text(&tcp.name)),
                2 => drop(ui.label(t!("external-communication-use-tcp-ip"))),
                4 => drop(ui.label(&tcp.description)),
                _ => {}
            }
        }
    });
    if let Some(r) = clicked.row {
        if let Some(row) = rows.get(r) {
            st.selected = Some(row.selection());
        } else if tcp_entry.is_some() {
            st.selected = Some(Selection::Tcp);
        }
    }

    add_dialog(ui.ctx(), here, st);
    add_host_dialog(ui.ctx(), here, st, &ports);
}

fn total_devices(h: &EmulatedHost) -> u32 {
    h.controllers.iter().map(|c| u32::from(c.ports)).sum()
}

fn short(name: &str) -> &str {
    name.split(':').next().unwrap_or(name)
}

/// Send a port's settings.
fn put(here: &mut Here, e: &Edit) {
    let mut p = json!({"port": e.json()});
    if let (Some(w), Some(o)) = (&e.was, p.as_object_mut()) {
        o.insert("was".into(), json!(w));
    }
    here.change(t!("external-communication-saved-port", name = e.name.trim()), "ecs.port.put", p);
    if let Some(host) = e.paired_host_json() {
        here.change(t!("external-communication-saved-host", name = e.host_name.trim()), "ecs.host.put", json!({"host": host}));
    }
}

fn put_host(here: &mut Here, e: &HostEdit, ports: &[Port]) {
    let mut p = json!({"host": e.json(ports)});
    if let (Some(w), Some(o)) = (&e.was, p.as_object_mut()) {
        o.insert("was".into(), json!(w));
    }
    here.change(t!("external-communication-saved-host", name = e.name.trim()), "ecs.host.put", p);
}

fn confirm_delete_host(here: &mut Here, name: &str) {
    here.confirm(
        &t!("external-communication-delete-host"),
        t!("external-communication-delete-host-text", name = name),
        &t!("external-communication-delete-button"),
        true,
        t!("external-communication-deleted-host", name = name),
        vec![("ecs.host.delete", json!({"name": name}))],
    );
}

/// The chosen port's settings, beside what goes over the lines.
fn port_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, p: &Port) {
    st.edit.follow(&p.name, Edit::of(p));
    let may = here.may("ecs.port.put");
    let mut delete = false;
    let save = frame::band(ui, &p.name, |ui| {
        frame::right(ui, |ui| {
            let complete = st.edit.now.complete();
            let save = st.edit.buttons(ui, may && complete);
            delete = here.button(ui, "ecs.port.delete", &t!("external-communication-delete-port-ask"));
            save
        })
    });
    if delete {
        here.confirm(
            &t!("external-communication-delete-port"),
            t!("external-communication-delete-port-text", name = p.name),
            &t!("external-communication-delete-button"),
            true,
            t!("external-communication-deleted-port", name = p.name),
            vec![("ecs.port.delete", json!({"name": p.name}))],
        );
    }
    if save {
        put(here, &st.edit.now);
    }
    let room = (ui.available_width() * 0.64).max(460.);
    frame::pane(ui, frame::At::Left, "port-form", room, |ui| {
        egui::ScrollArea::vertical().id_salt("port-form").auto_shrink([false, false]).show(ui, |ui| {
            frame::padded(ui, |ui| {
                ui.add_enabled_ui(may, |ui| form(ui, here, "port", &mut st.edit.now, KeyTarget::Edit, &mut st.picking_key));
            });
        });
    });
    let since = crate::fleet::now_unix() - 3600;
    frame::padded(ui, |ui| super::trends::serial(ui, here.conn, since));
}

/// The TCP-IP Services entry when selected in the grid.
fn tcp_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, tcp: &TcpEntry) {
    st.tcp_draft.follow(&tcp.name, TcpDraft::of(tcp));
    let may = here.may("ecs.tcp.put");
    let mut delete = false;
    let save = frame::band(ui, &tcp.name, |ui| {
        frame::right(ui, |ui| {
            let complete = !st.tcp_draft.now.name.trim().is_empty();
            let save = st.tcp_draft.buttons(ui, may && complete);
            delete = here.button(ui, "ecs.tcp.delete", &t!("external-communication-delete-button"));
            save
        })
    });
    if delete {
        here.change(t!("external-communication-tcp-deleted"), "ecs.tcp.delete", json!({}));
        st.tcp_stale = true;
    }
    if save {
        let name = st.tcp_draft.now.name.trim();
        here.change(t!("external-communication-tcp-saved", name = name), "ecs.tcp.put", json!({"name": name, "description": st.tcp_draft.now.description.trim()}));
        st.tcp_stale = true;
    }
    let room = (ui.available_width() * 0.64).max(460.);
    frame::pane(ui, frame::At::Left, "tcp-form", room, |ui| {
        frame::padded(ui, |ui| {
            ui.add_enabled_ui(may, |ui| {
                widgets::form(ui, "tcp-pane-form", |ui| {
                    widgets::row(ui, &t!("external-communication-row-name"), |ui| ui.add(widgets::text_edit(&mut st.tcp_draft.now.name).desired_width(240.)));
                    widgets::row(ui, &t!("external-communication-row-description"), |ui| ui.add(widgets::text_edit(&mut st.tcp_draft.now.description).desired_width(240.)));
                });
            });
        });
    });
    let since = crate::fleet::now_unix() - 3600;
    frame::padded(ui, |ui| super::trends::serial(ui, here.conn, since));
}

fn port_choices(ports: &[Port], allow_new_port: bool) -> Vec<(String, String)> {
    let mut choices: Vec<(String, String)> = ports
        .iter()
        .filter(|p| is_ibm3270_use(&p.usage))
        .map(|p| {
            let link = if p.usage == IBM_SNA { t!("external-communication-link-sna") } else { t!("external-communication-link-bsc") };
            (p.name.clone(), format!("{} ({link})", short(&p.name)))
        })
        .collect();
    if allow_new_port {
        choices.push((NEW_BSC_PORT.to_string(), t!("external-communication-new-bsc-port")));
        choices.push((NEW_SNA_PORT.to_string(), t!("external-communication-new-sna-port")));
    }
    choices
}

/// The chosen merged IBM 3270 host and its backing RS-232-C port's
/// settings, beside what goes over the line.
fn ibm_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, h: &EmulatedHost, port: Option<&Port>, ports: &[Port], ibm_hosts: &[EmulatedHost]) {
    let fresh = IbmEdit::of(h, port);
    st.ibm_edit.follow(&h.name, fresh.clone());
    let may_host = here.may("ecs.host.put");
    let may_port = here.may("ecs.port.put");
    let port_changed = st.ibm_edit.now.port != fresh.port;
    let host_changed = st.ibm_edit.now.host != fresh.host;
    let (port_renamed, link_changed) = match (&st.ibm_edit.now.port, &fresh.port) {
        (Some(now), Some(was)) => (!now.name.trim().eq_ignore_ascii_case(was.name.trim()), now.usage != was.usage),
        _ => (false, false),
    };
    let need_host = host_changed || port_renamed || link_changed;
    let can_save = st.ibm_edit.now.complete(ports) && (!port_changed || may_port) && (!need_host || may_host);
    let title = match port {
        Some(p) => format!("{}  ·  {}", h.name, short(&p.name)),
        None => h.name.clone(),
    };
    let mut delete = false;
    let save = frame::band(ui, &title, |ui| {
        frame::right(ui, |ui| {
            let save = st.ibm_edit.buttons(ui, can_save);
            delete = here.button(ui, "ecs.host.delete", &t!("external-communication-delete-host-ask"));
            save
        })
    });
    if delete {
        let shared = port.is_some_and(|p| ibm_hosts.iter().filter(|other| other.port.eq_ignore_ascii_case(&p.name)).count() > 1);
        if let Some(p) = port.filter(|_| !shared && here.may("ecs.port.delete")) {
            here.confirm(
                &t!("external-communication-delete-host"),
                t!("external-communication-delete-host-and-port-text", name = &h.name, port = &p.name),
                &t!("external-communication-delete-button"),
                true,
                t!("external-communication-deleted-host", name = &h.name),
                vec![("ecs.host.delete", json!({"name": h.name})), ("ecs.port.delete", json!({"name": p.name}))],
            );
        } else {
            confirm_delete_host(here, &h.name);
        }
    }
    if save {
        if port_changed {
            if let Some(port_now) = &st.ibm_edit.now.port {
                put(here, port_now);
            }
        }
        if need_host {
            let mut host_now = st.ibm_edit.now.host.clone();
            if let Some(port_now) = &st.ibm_edit.now.port {
                host_now.port = port_now.name.trim().to_string();
            }
            let bsc = st.ibm_edit.now.is_bsc(ports);
            let mut p = json!({"host": host_now.json_for(bsc)});
            if let (Some(w), Some(o)) = (&host_now.was, p.as_object_mut()) {
                o.insert("was".into(), json!(w));
            }
            here.change(t!("external-communication-saved-host", name = host_now.name.trim()), "ecs.host.put", p);
        }
    }
    let other_hosts = port
        .map(|p| {
            ibm_hosts
                .iter()
                .filter(|other| other.name != h.name && other.port.eq_ignore_ascii_case(&p.name))
                .map(|other| short(&other.name))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let bsc = st.ibm_edit.now.is_bsc(ports);
    let room = (ui.available_width() * 0.68).max(520.);
    frame::pane(ui, frame::At::Left, "port-form", room, |ui| {
        egui::ScrollArea::vertical().id_salt("ibm-form").auto_shrink([false, false]).show(ui, |ui| {
            frame::padded(ui, |ui| {
                const WIDE: f32 = 200.;
                frame::row_shares(ui, &[1.08, 1.], |ui, n| match n {
                    0 => {
                        widgets::subheading(ui, &t!("external-communication-section-host"));
                        ui.add_space(4.);
                        let he = &mut st.ibm_edit.now.host;
                        let orphan = st.ibm_edit.now.port.is_none();
                        let choices = if orphan { port_choices(ports, true) } else { Vec::new() };
                        ui.add_enabled_ui(may_host, |ui| {
                            widgets::form(ui, "ibm-host-form", |ui| {
                                widgets::row(ui, &t!("external-communication-row-name"), |ui| ui.add(widgets::text_edit(&mut he.name).desired_width(WIDE)));
                                widgets::row(ui, &t!("external-communication-row-description"), |ui| ui.add(widgets::text_edit(&mut he.description).desired_width(WIDE)));
                                if orphan {
                                    widgets::row(ui, &t!("external-communication-col-port"), |ui| frame::choice(ui, "ibm-host-port", WIDE, &mut he.port, &choices));
                                }
                                widgets::row(ui, &t!("external-communication-row-tn3270-host"), |ui| ui.add(widgets::text_edit(&mut he.address).hint_text(t!("external-communication-host-hint")).desired_width(WIDE)));
                                widgets::row(ui, &t!("external-communication-row-default"), |ui| ui.checkbox(&mut he.default, t!("external-communication-default-checkbox")));
                                widgets::row(ui, &t!("external-communication-row-controller"), |ui| ui.add(widgets::text_edit(&mut he.controller_address).desired_width(WIDE)));
                                widgets::row(ui, &t!("external-communication-row-devices"), |ui| ui.add(widgets::text_edit(&mut he.devices).desired_width(WIDE)));
                                widgets::row(ui, &t!("external-communication-row-buffer"), |ui| {
                                    if bsc {
                                        if !BSC_BUFFERS.contains(&he.buffer.as_str()) {
                                            he.buffer = "256".into();
                                        }
                                        frame::setting(ui, "ibm-host-buffer", WIDE, &mut he.buffer, BSC_BUFFERS, identity);
                                    } else {
                                        ui.add(widgets::text_edit(&mut he.buffer).desired_width(WIDE));
                                    }
                                });
                                widgets::row(ui, &t!("external-communication-row-language"), |ui| frame::setting(ui, "ibm-host-language", WIDE, &mut he.language, &LANGUAGES, identity));
                                widgets::row(ui, &t!("external-communication-row-access"), |ui| entries::field_with(ui, here, &mut he.access, WIDE - 30., Takes::One(EntryTab::Groups), &t!("external-communication-access-hint")));
                                if !bsc || !he.xid.is_empty() {
                                    widgets::row(ui, &t!("external-communication-row-xid"), |ui| ui.add(widgets::text_edit(&mut he.xid).hint_text(t!("external-communication-xid-hint")).desired_width(WIDE)));
                                }
                                if !bsc || !he.phone.is_empty() {
                                    widgets::row(ui, &t!("external-communication-row-phone"), |ui| ui.add(widgets::text_edit(&mut he.phone).desired_width(WIDE)));
                                }
                            });
                        });
                    }
                    _ => {
                        if let Some(pe) = &mut st.ibm_edit.now.port {
                            widgets::subheading(ui, &t!("external-communication-section-port"));
                            ui.add_space(4.);
                            ui.add_enabled_ui(may_port, |ui| {
                                widgets::form(ui, "ibm-port-form", |ui| {
                                    widgets::row(ui, &t!("external-communication-row-name"), |ui| ui.add(widgets::text_edit(&mut pe.name).desired_width(WIDE)));
                                    widgets::row(ui, &t!("external-communication-row-description"), |ui| ui.add(widgets::text_edit(&mut pe.description).desired_width(WIDE)));
                                    widgets::row(ui, &t!("external-communication-row-line-number"), |ui| ui.add(widgets::text_edit(&mut pe.line).desired_width(WIDE)));
                                    widgets::row(ui, &t!("external-communication-row-use"), |ui| frame::setting(ui, "ibm-port-use", WIDE, &mut pe.usage, IBM_USES, use_label));
                                    widgets::row(ui, &t!("external-communication-row-speed"), |ui| frame::setting(ui, "ibm-port-speed", WIDE, &mut pe.speed, SPEEDS, speed_label));
                                    widgets::row(ui, &t!("external-communication-row-line"), |ui| {
                                        ui.checkbox(&mut pe.full_duplex, t!("external-communication-full-duplex"));
                                        ui.checkbox(&mut pe.idle_flags, t!("external-communication-idle-flags"));
                                    });
                                    if pe.is_sna() {
                                        widgets::row(ui, "", |ui| {
                                            ui.checkbox(&mut pe.nrzi, t!("external-communication-nrzi"));
                                            ui.checkbox(&mut pe.autodialer, t!("external-communication-autodialer"));
                                        });
                                    }
                                    if !other_hosts.is_empty() {
                                        widgets::row(ui, &t!("external-communication-row-shared-with"), |ui| widgets::quiet(ui, &other_hosts));
                                    }
                                });
                            });
                        }
                    }
                });
            });
        });
    });
    let since = crate::fleet::now_unix() - 3600;
    frame::padded(ui, |ui| super::trends::serial(ui, here.conn, since));
}

/// A port's settings, in two columns, showing only fields relevant to the
/// chosen port use.
fn form(ui: &mut egui::Ui, here: &mut Here, id: &str, e: &mut Edit, key_target: KeyTarget, picking_key: &mut Option<(KeyTarget, crate::host::Picking)>) {
    const WIDE: f32 = 210.;
    frame::row_shares(ui, &[1.15, 1.], |ui, n| match n {
        0 => widgets::form(ui, &format!("{id}-0"), |ui| {
            let text = |ui: &mut egui::Ui, label: String, value: &mut String, hint: String| {
                widgets::row(ui, &label, |ui| ui.add(widgets::text_edit(value).hint_text(hint).desired_width(WIDE)));
            };
            text(ui, t!("external-communication-row-name"), &mut e.name, String::new());
            text(ui, t!("external-communication-row-description"), &mut e.description, String::new());
            text(ui, t!("external-communication-row-line-number"), &mut e.line, String::new());
            widgets::row(ui, &t!("external-communication-row-use"), |ui| frame::setting(ui, &format!("{id}-use"), WIDE, &mut e.usage, USES, use_label));
            if e.emulation() {
                let host_hint = if e.is_ssh() { t!("external-communication-ssh-host-hint") } else { t!("external-communication-host-hint") };
                text(ui, t!("external-communication-row-host"), &mut e.host, host_hint);
                widgets::row(ui, &t!("external-communication-row-protocol"), |ui| frame::setting(ui, &format!("{id}-protocol"), WIDE, &mut e.protocol, PROTOCOLS, protocol_label));
                if e.may_be_telnet() {
                    widgets::row(ui, &t!("external-communication-row-terminal-type"), |ui| {
                        ui.add(widgets::text_edit(&mut e.terminal_type).hint_text(t!("external-communication-terminal-type-none")).desired_width(WIDE - 86.));
                        egui::ComboBox::from_id_salt(format!("{id}-terminal-presets"))
                            .width(80.)
                            .selected_text(t!("external-communication-terminal-presets"))
                            .show_ui(ui, |ui| {
                                for preset in TERMINAL_TYPES {
                                    ui.selectable_value(&mut e.terminal_type, (*preset).to_string(), terminal_type_label(preset));
                                }
                            });
                    });
                    if !drongo::ecs::terminal_type_fits(e.terminal_type.trim()) {
                        widgets::row(ui, "", |ui| widgets::warning(ui, &t!("external-communication-terminal-type-invalid")));
                    }
                }
                if e.is_ssh() {
                    text(ui, t!("external-communication-row-ssh-user"), &mut e.ssh_user, t!("external-communication-ssh-user-hint"));
                    widgets::row(ui, &t!("external-communication-row-ssh-key"), |ui| {
                        let status = match &e.ssh_key_action {
                            KeyAction::Keep if e.ssh_has_key => t!("external-communication-ssh-key-loaded"),
                            KeyAction::Keep => t!("external-communication-ssh-key-none"),
                            KeyAction::Set { file, .. } => t!("external-communication-ssh-key-pending", name = file),
                            KeyAction::Clear => t!("external-communication-ssh-key-clear-pending"),
                        };
                        let has_effective = match e.ssh_key_action {
                            KeyAction::Keep => e.ssh_has_key,
                            KeyAction::Set { .. } => true,
                            KeyAction::Clear => false,
                        };
                        ui.vertical(|ui| {
                            widgets::quiet(ui, status);
                            ui.horizontal(|ui| {
                                let picking = picking_key.is_some();
                                if ui.add_enabled(!picking, egui::Button::new(t!("external-communication-ssh-key-upload"))).clicked() {
                                    *picking_key = Some((key_target, crate::host::pick(&t!("external-communication-ssh-key-pick-title"), crate::host::Pick::File)));
                                }
                                if has_effective && ui.button(t!("external-communication-ssh-key-clear")).clicked() {
                                    e.ssh_key_action = if e.ssh_has_key { KeyAction::Clear } else { KeyAction::Keep };
                                    e.ssh_key_error = None;
                                }
                            });
                        });
                    });
                    if let Some(err) = &e.ssh_key_error {
                        widgets::row(ui, "", |ui| widgets::warning(ui, err));
                    } else {
                        widgets::row(ui, "", |ui| widgets::quiet(ui, t!("external-communication-ssh-password-hint")));
                    }
                }
                widgets::row(ui, &t!("external-communication-row-access"), |ui| entries::field_with(ui, here, &mut e.access, WIDE - 30., Takes::One(EntryTab::Groups), &t!("external-communication-access-hint")));
            }
            if e.was.is_none() && e.is_ibm3270() {
                widgets::row(ui, "", |ui| ui.checkbox(&mut e.create_host, t!("external-communication-add-ibm-host-checkbox")));
                if e.create_host {
                    text(ui, t!("external-communication-row-ibm-host-name"), &mut e.host_name, String::new());
                    text(ui, t!("external-communication-row-tn3270-host"), &mut e.host_address, t!("external-communication-host-hint"));
                }
            }
        }),
        _ => widgets::form(ui, &format!("{id}-1"), |ui| {
            const WIDE: f32 = 140.;
            widgets::row(ui, &t!("external-communication-row-speed"), |ui| frame::setting(ui, &format!("{id}-speed"), WIDE, &mut e.speed, SPEEDS, speed_label));
            if e.is_async() {
                widgets::row(ui, &t!("external-communication-row-data-bits"), |ui| frame::setting(ui, &format!("{id}-bits"), WIDE, &mut e.data_bits, DATA_BITS, data_bits_label));
                widgets::row(ui, &t!("external-communication-row-parity"), |ui| frame::setting(ui, &format!("{id}-parity"), WIDE, &mut e.parity, PARITIES, parity_label));
                widgets::row(ui, &t!("external-communication-row-stop-bits"), |ui| frame::setting(ui, &format!("{id}-stop"), WIDE, &mut e.stop_bits, STOP_BITS, stop_bits_label));
                widgets::row(ui, &t!("external-communication-row-line"), |ui| {
                    ui.checkbox(&mut e.full_duplex, t!("external-communication-full-duplex"));
                    ui.checkbox(&mut e.flow, t!("external-communication-xon-xoff"));
                });
                widgets::row(ui, "", |ui| {
                    ui.checkbox(&mut e.dce, t!("external-communication-dce"));
                    ui.checkbox(&mut e.autodialer, t!("external-communication-autodialer"));
                    if e.dial_in() {
                        ui.checkbox(&mut e.auto_its, t!("external-communication-auto-its"));
                    }
                });
            } else {
                widgets::row(ui, &t!("external-communication-row-line"), |ui| {
                    ui.checkbox(&mut e.full_duplex, t!("external-communication-full-duplex"));
                });
                if e.is_sna() {
                    widgets::row(ui, "", |ui| {
                        ui.checkbox(&mut e.nrzi, t!("external-communication-nrzi"));
                        ui.checkbox(&mut e.idle_flags, t!("external-communication-idle-flags"));
                        ui.checkbox(&mut e.autodialer, t!("external-communication-autodialer"));
                    });
                }
            }
        }),
    });
}

fn host_form(ui: &mut egui::Ui, here: &mut Here, id: &str, e: &mut HostEdit, ports: &[Port], allow_new_port: bool) {
    const WIDE: f32 = 210.;
    let port_choices = port_choices(ports, allow_new_port);
    let bsc = e.is_bsc(ports);
    frame::row_shares(ui, &[1.1, 1.], |ui, n| match n {
        0 => widgets::form(ui, &format!("{id}-0"), |ui| {
            widgets::row(ui, &t!("external-communication-row-name"), |ui| ui.add(widgets::text_edit(&mut e.name).desired_width(WIDE)));
            widgets::row(ui, &t!("external-communication-row-description"), |ui| ui.add(widgets::text_edit(&mut e.description).desired_width(WIDE)));
            widgets::row(ui, &t!("external-communication-col-port"), |ui| frame::choice(ui, &format!("{id}-port"), WIDE, &mut e.port, &port_choices));
            widgets::row(ui, &t!("external-communication-row-tn3270-host"), |ui| ui.add(widgets::text_edit(&mut e.address).hint_text(t!("external-communication-host-hint")).desired_width(WIDE)));
            widgets::row(ui, &t!("external-communication-row-default"), |ui| ui.checkbox(&mut e.default, t!("external-communication-default-checkbox")));
            if !bsc {
                widgets::row(ui, &t!("external-communication-row-phone"), |ui| ui.add(widgets::text_edit(&mut e.phone).desired_width(WIDE)));
            }
        }),
        _ => widgets::form(ui, &format!("{id}-1"), |ui| {
            const WIDE: f32 = 200.;
            widgets::row(ui, &t!("external-communication-row-controller"), |ui| ui.add(widgets::text_edit(&mut e.controller_address).desired_width(WIDE)));
            widgets::row(ui, &t!("external-communication-row-devices"), |ui| ui.add(widgets::text_edit(&mut e.devices).desired_width(WIDE)));
            widgets::row(ui, &t!("external-communication-row-buffer"), |ui| {
                if bsc {
                    if !BSC_BUFFERS.contains(&e.buffer.as_str()) {
                        e.buffer = "256".into();
                    }
                    frame::setting(ui, &format!("{id}-buffer"), WIDE, &mut e.buffer, BSC_BUFFERS, identity);
                } else {
                    ui.add(widgets::text_edit(&mut e.buffer).desired_width(WIDE));
                }
            });
            widgets::row(ui, &t!("external-communication-row-language"), |ui| frame::setting(ui, &format!("{id}-language"), WIDE, &mut e.language, &LANGUAGES, identity));
            widgets::row(ui, &t!("external-communication-row-access"), |ui| entries::field_with(ui, here, &mut e.access, WIDE - 30., Takes::One(EntryTab::Groups), &t!("external-communication-access-hint")));
            if !bsc {
                widgets::row(ui, &t!("external-communication-row-xid"), |ui| ui.add(widgets::text_edit(&mut e.xid).hint_text(t!("external-communication-xid-hint")).desired_width(WIDE)));
            }
        }),
    });
}

fn add_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(e) = &mut st.adding else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("external-communication-add-port-title"), &mut open).default_width(680.).show(ctx, |ui| {
        form(ui, here, "new-port", e, KeyTarget::Add, &mut st.picking_key);
        ui.add_space(8.);
        match widgets::dialog_buttons(ui, &t!("external-communication-add-button"), e.complete(), false) {
            Some(true) => {
                put(here, e);
                close = true;
            }
            Some(false) => close = true,
            None => {}
        }
    });
    if close || !open {
        st.adding = None;
    }
}

fn add_host_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State, ports: &[Port]) {
    let Some(e) = &mut st.adding_host else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("external-communication-add-host-title"), &mut open).default_width(680.).show(ctx, |ui| {
        host_form(ui, here, "new-host", e, ports, true);
        ui.add_space(8.);
        match widgets::dialog_buttons(ui, &t!("external-communication-add-button"), e.complete(ports), false) {
            Some(true) => {
                put_host(here, e, ports);
                close = true;
            }
            Some(false) => close = true,
            None => {}
        }
    });
    if close || !open {
        st.adding_host = None;
    }
}

/// The TCP-IP Services entry's name and description.
fn tcp_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(e) = &mut st.tcp_edit else { return };
    let set = st.tcp.ok().is_some_and(Option::is_some);
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("external-communication-tcp-title"), &mut open).default_width(420.).show(ctx, |ui| {
        widgets::form(ui, "tcp-entry", |ui| {
            widgets::row(ui, &t!("external-communication-row-name"), |ui| ui.add(widgets::text_edit(&mut e.name).desired_width(240.)));
            widgets::row(ui, &t!("external-communication-row-description"), |ui| ui.add(widgets::text_edit(&mut e.description).desired_width(240.)));
        });
        ui.add_space(8.);
        // One row, however tall the space left is.
        let row = egui::vec2(ui.available_width(), style::CONTROL);
        ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let name = e.name.trim();
            match widgets::dialog_buttons_here(ui, &t!("external-communication-tcp-save"), !name.is_empty(), false) {
                Some(true) => {
                    here.change(t!("external-communication-tcp-saved", name = name), "ecs.tcp.put", json!({"name": name, "description": e.description.trim()}));
                    close = true;
                }
                Some(false) => close = true,
                None => {}
            }
            if set && here.button(ui, "ecs.tcp.delete", &t!("external-communication-delete-button")) {
                here.change(t!("external-communication-tcp-deleted"), "ecs.tcp.delete", json!({}));
                close = true;
            }
        });
    });
    if close || !open {
        st.tcp_edit = None;
        st.tcp_stale = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_port_starts_with_sensible_defaults_and_accepts_line_zero() {
        let mut e = Edit::new(&[]);
        assert_eq!(e.line, "0");
        assert_eq!(e.usage, ASYNC_TERM);
        assert_eq!(e.speed, "9600 bps");
        assert_eq!(e.data_bits, "eight");
        assert!(!e.complete(), "a name is still required");
        e.name = "Console".into();
        assert!(e.complete());
        assert_eq!(e.json()["line"], 0);
        e.line = "75".into();
        assert!(!e.complete(), "line 75 is neither local (0..=63) nor a CIU slot (0..=7)");
        e.line = "0".into();
        e.terminal_type = "VT 220".into();
        assert!(!e.complete(), "terminal types cannot contain spaces");
        e.terminal_type = "xterm-256color".into();
        assert!(e.complete());
    }

    #[test]
    fn a_protocol_is_for_a_port_that_reaches_a_host_and_a_terminal_type_for_one_that_may_be_telnet() {
        let mut e = Edit::new(&[]);
        let mut asked = |usage: &str, protocol: &str| {
            (e.usage, e.protocol) = (usage.into(), protocol.into());
            (e.emulation(), e.may_be_telnet())
        };
        assert_eq!(asked(ASYNC_TERM, "Automatic"), (true, true));
        assert_eq!(asked(ASYNC_BOTH, "Telnet"), (true, true));
        assert_eq!(asked(ASYNC_TERM, "Raw TCP"), (true, false));
        assert_eq!(asked(ASYNC_DIAL, "Automatic"), (false, false));
        assert_eq!(asked(IBM_SNA, "Automatic"), (false, false));
        assert_eq!(asked(IBM_BSC, "Automatic"), (false, false));
    }

    #[test]
    fn an_ibm_3270_port_can_pair_with_a_new_host_in_one_step() {
        let mut e = Edit::new(&[]);
        e.name = "MainframePort".into();
        e.usage = IBM_BSC.into();
        assert!(e.create_host);
        assert!(!e.complete(), "host name required when creating paired IBM 3270 host");
        e.host_name = "VM370".into();
        e.host_address = "127.0.0.1:3270".into();
        assert!(e.complete());
        let h = e.paired_host_json();
        assert!(h.is_some());
        if let Some(h) = h {
            assert_eq!(h["name"], "VM370");
            assert_eq!(h["port"], "MainframePort");
            assert_eq!(h["address"], "127.0.0.1:3270");
        }
    }

    fn sample_port(name: &str, line: u16, usage: &str) -> Port {
        Port {
            name: name.into(),
            description: String::new(),
            line,
            usage: usage.into(),
            data_bits: "eight".into(),
            parity: "none".into(),
            stop_bits: "one".into(),
            speed: "9600 bps".into(),
            full_duplex: true,
            flow: None,
            dce: false,
            autodialer: false,
            access: String::new(),
            auto_its: false,
            host: String::new(),
            protocol: "Automatic".into(),
            terminal_type: String::new(),
            ssh_user: String::new(),
            ssh_has_key: false,
            nrzi: false,
            idle_flags: true,
            statistics: crate::model::PortStatistics::default(),
        }
    }

    #[test]
    fn ssh_port_edit_tracks_user_and_key_actions_without_leaking_unchanged_key() {
        let mut p = sample_port("Bastion:D:O", 3, ASYNC_TERM);
        p.protocol = "SSH".into();
        p.ssh_user = "alice".into();
        p.ssh_has_key = true;
        let mut e = Edit::of(&p);
        assert!(e.is_ssh());
        assert!(e.may_be_telnet(), "SSH ports also carry a terminal type");
        assert_eq!(e.json()["sshUser"], "alice");
        assert!(e.json().get("sshKey").is_none(), "Keep omits sshKey");

        e.ssh_key_action = KeyAction::Set { pem: "KEY".into(), file: "id_ed25519".into() };
        assert_ne!(e, Edit::of(&p), "staging a key counts as an unsaved change");
        assert_eq!(e.json()["sshKey"], "KEY");

        e.ssh_key_action = KeyAction::Clear;
        assert_eq!(e.json()["sshKey"], "");

        e.protocol = "Raw TCP".into();
        assert!(!e.is_ssh());
        assert!(e.json().get("sshKey").is_none());
    }

    fn sample_host(name: &str, port: &str) -> EmulatedHost {
        EmulatedHost {
            name: name.into(),
            description: "Mainframe".into(),
            port: port.into(),
            phone: String::new(),
            address: "127.0.0.1:3270".into(),
            default: true,
            controllers: vec![HostController {
                address: 1,
                xid: String::new(),
                buffer: 256,
                ports: 8,
                access: Vec::new(),
                language: "English (US)".into(),
            }],
        }
    }

    #[test]
    fn host_edit_builds_create_port_or_existing_port_payload() {
        let mut e = HostEdit::new(&[], &[], true);
        assert_eq!(e.port, NEW_BSC_PORT);
        e.name = "VM370".into();
        e.address = "127.0.0.1:3270".into();
        assert!(e.complete(&[]));
        let j = e.json(&[]);
        assert_eq!(j["createPort"], "BSC");
        assert_eq!(j["name"], "VM370");
        assert_eq!(j["controllers"][0]["ports"], 8);
    }

    #[test]
    fn build_rows_merges_claimed_3270_port_and_keeps_others_standalone() {
        let ports = [
            sample_port("Async:D:O", 0, ASYNC_TERM),
            sample_port("VmPort:D:O", 1, IBM_BSC),
            sample_port("Spare3270:D:O", 2, IBM_SNA),
        ];
        let hosts = [sample_host("VM370:D:O", "VmPort:D:O")];
        let rows = build_rows(&ports, &hosts);
        assert_eq!(rows.len(), 3);
        assert!(matches!(rows.first(), Some(Row::Port(p)) if p.name == "Async:D:O"));
        assert!(matches!(rows.get(1), Some(Row::Port(p)) if p.name == "Spare3270:D:O"));
        assert!(matches!(rows.get(2), Some(Row::Ibm3270 { host, port: Some(p) }) if host.name == "VM370:D:O" && p.name == "VmPort:D:O"));
        // New host prefers the unattached 3270 port over creating a new one.
        let new_host = HostEdit::new(&ports, &hosts, true);
        assert_eq!(new_host.port, "Spare3270:D:O");
    }

    #[test]
    fn ibm_edit_tracks_link_switch_and_validates_xid_and_phone() {
        let p = sample_port("VmPort:D:O", 1, IBM_BSC);
        let h = sample_host("VM370:D:O", "VmPort:D:O");
        let ports = [p.clone()];
        let mut edit = IbmEdit::of(&h, Some(&p));
        assert!(edit.is_bsc(&ports));
        assert!(edit.complete(&ports));

        if let Some(pe) = &mut edit.port {
            pe.usage = IBM_SNA.into();
        }
        assert!(!edit.is_bsc(&ports), "edited port usage drives BSC/SNA mode");
        edit.host.xid = "bad".into();
        assert!(!edit.complete(&ports), "SNA XID must be 5 hex digits");
        edit.host.xid = "012AB".into();
        edit.host.phone = "555-bad".into();
        assert!(!edit.complete(&ports), "phone accepts only digits and # * = < >");
        edit.host.phone = "5551234".into();
        assert!(edit.complete(&ports));
        let payload = edit.host.json_for(edit.is_bsc(&ports));
        assert_eq!(payload["phone"], "5551234");
        assert_eq!(payload["controllers"][0]["xid"], "012AB");
    }
}
