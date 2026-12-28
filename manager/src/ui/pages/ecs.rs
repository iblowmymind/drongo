//! The External Communication Service: its RS-232-C ports (with the TCP-IP
//! Services entry shown among them), how much went over each, the chosen
//! one's settings beside the traffic, and its IBM 3270 hosts and emulation.
//! A port changes only while the service is stopped; an IBM 3270 host
//! changes only while IBM 3270 emulation is stopped.

use super::super::entries::{self, Takes};
use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, style, widgets};
use super::services::Health;
use crate::model::{EmulatedHost, HostController, HostFamily, Port, RunState, TcpEntry};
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
const USES: &[&str] = drongo::ecs::USES;
const DATA_BITS: &[&str] = &["five", "six", "seven", "eight"];
const PARITIES: &[&str] = &["none", "odd", "even"];
const STOP_BITS: &[&str] = &["one", "two"];
const PROTOCOLS: &[&str] = &["Automatic", "Raw TCP", "Telnet"];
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

/// A port's settings as edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
    nrzi: bool,
    idle_flags: bool,
    /// When adding a new IBM 3270 port, optionally create the matching
    /// IBM 3270 Host entry in the same step.
    create_host: bool,
    host_name: String,
    host_address: String,
}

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

    /// A Telnet host may ask for the terminal's type.
    fn may_be_telnet(&self) -> bool {
        self.emulation() && self.protocol != "Raw TCP"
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
        json!({
            "name": self.name.trim(),
            "description": self.description,
            "line": self.line(),
            "use": self.usage,
            "dataBits": self.data_bits,
            "parity": self.parity,
            "stopBits": self.stop_bits,
            "speed": self.speed,
            "fullDuplex": self.full_duplex,
            "flow": if self.is_async() && self.flow { json!({"xon": 17, "xoff": 19}) } else { Value::Null },
            "dce": self.is_async() && self.dce,
            "autodialer": self.autodialer,
            "access": if self.emulation() { self.access.as_str() } else { "" },
            "autoIts": self.dial_in() && self.auto_its,
            "host": if self.emulation() { self.host.trim() } else { "" },
            "protocol": if self.emulation() { self.protocol.as_str() } else { "Automatic" },
            "terminalType": if self.may_be_telnet() { self.terminal_type.trim() } else { "" },
            "nrzi": self.is_sna() && self.nrzi,
            "idleFlags": !self.is_async() && self.idle_flags,
        })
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
    address: String,
    default: bool,
    controller_address: String,
    devices: String,
    buffer: String,
    language: String,
    access: String,
}

impl HostEdit {
    fn new(ports: &[Port], can_create_port: bool) -> HostEdit {
        let port = ports
            .iter()
            .find(|p| is_ibm3270_use(&p.usage))
            .map(|p| p.name.clone())
            .or_else(|| can_create_port.then(|| NEW_BSC_PORT.to_string()))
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
            address: h.address.clone(),
            default: h.default,
            controller_address: c.address.to_string(),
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

    fn complete(&self, ports: &[Port]) -> bool {
        let bsc = self.is_bsc(ports);
        !self.name.trim().is_empty()
            && !self.port.trim().is_empty()
            && self.controller_address(bsc).is_some()
            && self.devices().is_some()
            && self.buffer().is_some()
            && !self.language.trim().is_empty()
    }

    fn json(&self, ports: &[Port]) -> Value {
        let bsc = self.is_bsc(ports);
        let devs = self.devices().unwrap_or(8);
        let access = vec![self.access.trim().to_string(); usize::from(devs)];
        let mut host = json!({
            "family": IBM_3270,
            "name": self.name.trim(),
            "description": self.description.trim(),
            "address": self.address.trim(),
            "default": self.default,
            "controllers": [{
                "address": self.controller_address(bsc).unwrap_or(1),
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
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Ports,
    Ibm3270,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum PortSelection {
    Port(String),
    Tcp,
}

#[derive(Default)]
pub struct State {
    tab: Tab,
    sort: Sort,
    host_sort: Sort,
    selected: Option<PortSelection>,
    selected_host: Option<String>,
    /// The chosen port's settings.
    edit: kit::Draft<Edit>,
    /// The TCP-IP Services entry when selected in the Ports grid.
    tcp_draft: kit::Draft<TcpDraft>,
    /// The chosen IBM 3270 host's settings.
    host_edit: kit::Draft<HostEdit>,
    adding: Option<Edit>,
    adding_host: Option<HostEdit>,
    /// The TCP-IP Services entry, None when there is none.
    tcp: Fetch<Option<TcpEntry>>,
    tcp_edit: Option<TcpEntry>,
    tcp_stale: bool,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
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
    let emulating = running && ibm.as_ref().is_some_and(|f| f.emulating || f.sessions > 0);
    let ports_for_add = here.snap.ports.clone().unwrap_or_default();

    super::services::title(ui, here, "ECS", &t!("external-communication-title"), |ui, here| match st.tab {
        Tab::Ports => {
            ui.add_enabled_ui(!running, |ui| {
                if here.button(ui, "ecs.port.put", &t!("external-communication-add-port")) {
                    st.adding = Some(Edit::new(&ports_for_add));
                }
                let known = st.tcp.ok().is_some();
                if here.button_when(ui, known, "ecs.tcp.put", &t!("external-communication-tcp-entry")) {
                    let mut e = st.tcp.ok().cloned().flatten().unwrap_or_default();
                    e.name = short(&e.name).to_string();
                    st.tcp_edit = Some(e);
                }
            })
            .response
            .on_disabled_hover_text(t!("external-communication-stop-to-change"));
        }
        Tab::Ibm3270 => {
            ui.add_enabled_ui(!emulating, |ui| {
                if here.button(ui, "ecs.host.put", &t!("external-communication-add-host")) {
                    st.adding_host = Some(HostEdit::new(&ports_for_add, !running));
                }
            })
            .response
            .on_disabled_hover_text(t!("external-communication-stop-emulation-to-change"));
        }
    });
    tcp_dialog(ui.ctx(), here, st);

    let Some(ports) = here.snap.ports.clone() else {
        frame::padded(ui, |ui| kit::unavailable(ui, here.allowed("ecs.ports")));
        return;
    };
    let tcp_entry = st.tcp.ok().cloned().flatten();
    let ibm_hosts = ibm.as_ref().map(|f| f.hosts.clone()).unwrap_or_default();

    let in_use = ports.iter().filter(|p| p.statistics.in_use > 0).count();
    here.status.push(t!("external-communication-status", count = ports.len(), used = in_use));
    here.status.push(t!("external-communication-status-hosts", count = ibm_hosts.len()));

    let port_count = ports.len() + usize::from(tcp_entry.is_some());
    frame::tabs(
        ui,
        &[
            frame::Tab::new(Tab::Ports, t!("external-communication-tab-ports")).count(port_count),
            frame::Tab::new(Tab::Ibm3270, t!("external-communication-tab-ibm3270")).count(ibm_hosts.len()),
        ],
        &mut st.tab,
    );

    match st.tab {
        Tab::Ports => show_ports(ui, here, st, service, running, &ports, tcp_entry.as_ref(), &ibm_hosts),
        Tab::Ibm3270 => show_hosts(ui, here, st, running, &ports, ibm.as_ref()),
    }

    add_dialog(ui.ctx(), here, st);
    add_host_dialog(ui.ctx(), here, st, &ports, running);
}

#[expect(clippy::too_many_arguments, reason = "the Ports tab draws the ports grid, optional TCP-IP entry row, and linked IBM 3270 host names")]
fn show_ports(
    ui: &mut egui::Ui,
    here: &mut Here,
    st: &mut State,
    service: Option<crate::model::Service>,
    running: bool,
    ports: &[Port],
    tcp_entry: Option<&TcpEntry>,
    ibm_hosts: &[EmulatedHost],
) {
    if let Some(s) = service.filter(|_| !running) {
        frame::bar(ui, |ui| Health::of(&s, false).show(ui));
    }
    let mut rows: Vec<&Port> = ports.iter().collect();
    st.sort.apply(&mut rows, |p, c| match c {
        0 => kit::SortKey::Number(f64::from(p.line)),
        1 => kit::text_key(&p.name),
        2 => kit::text_key(&p.usage),
        3 => kit::text_key(&p.speed),
        4 => kit::text_key(&p.host),
        5 => kit::SortKey::Number(p.statistics.in_use as f64),
        6 => kit::SortKey::Number(p.statistics.connections as f64),
        7 => kit::SortKey::Number(p.statistics.denied as f64),
        8 => kit::SortKey::Number(p.statistics.sent as f64),
        _ => kit::SortKey::Number(p.statistics.received as f64),
    });

    let still_valid = match &st.selected {
        Some(PortSelection::Port(n)) => ports.iter().any(|p| p.name == *n),
        Some(PortSelection::Tcp) => tcp_entry.is_some(),
        None => false,
    };
    if !still_valid {
        st.selected = rows
            .first()
            .map(|p| PortSelection::Port(p.name.clone()))
            .or_else(|| tcp_entry.map(|_| PortSelection::Tcp));
    }

    let selected_idx = match &st.selected {
        Some(PortSelection::Port(n)) => rows.iter().position(|p| p.name == *n),
        Some(PortSelection::Tcp) => tcp_entry.map(|_| rows.len()),
        None => None,
    };

    match &st.selected {
        Some(PortSelection::Port(n)) => {
            if let Some(p) = rows.iter().find(|p| p.name == *n) {
                frame::pane(ui, frame::At::Bottom, "port", 326., |ui| port_pane(ui, here, st, p, running, ibm_hosts));
            }
        }
        Some(PortSelection::Tcp) => {
            if let Some(tcp) = tcp_entry {
                frame::pane(ui, frame::At::Bottom, "port", 240., |ui| tcp_pane(ui, here, st, tcp, running));
            }
        }
        None => {}
    }

    let columns = [
        Col::new(t!("external-communication-col-line"), 52.).right(),
        Col::new(t!("external-communication-col-port"), 122.),
        Col::rest(t!("external-communication-col-use")),
        Col::new(t!("external-communication-col-settings"), 168.),
        Col::new(t!("external-communication-col-host"), 122.),
        Col::new(t!("external-communication-col-in-use"), 56.).right(),
        Col::new(t!("external-communication-col-connections"), 92.).right(),
        Col::new(t!("external-communication-col-denied"), 58.).right(),
        Col::new(t!("external-communication-col-sent"), 64.).right(),
        Col::new(t!("external-communication-col-received"), 68.).right(),
    ];
    let total = rows.len() + usize::from(tcp_entry.is_some());
    let clicked = Grid::new("ports", &columns).sort(&mut st.sort).selected(selected_idx).show(ui, total, |r, c, ui| {
        if let Some(p) = rows.get(r) {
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
                4 => {
                    let text = if is_ibm3270_use(&p.usage) {
                        linked_host_names(&p.name, ibm_hosts)
                    } else {
                        p.host.clone()
                    };
                    drop(ui.label(text));
                }
                5 if s.in_use > 0 => drop(ui.label(widgets::strong(ui, kit::count(s.in_use as f64)))),
                5 => {}
                6 => drop(ui.label(kit::count(s.connections as f64))),
                7 if s.denied > 0 => drop(ui.label(widgets::strong(ui, kit::count(s.denied as f64)).color(style::error(ui.visuals())))),
                7 => {}
                8 => drop(ui.label(kit::bytes(s.sent as f64))),
                _ => drop(ui.label(kit::bytes(s.received as f64))),
            }
        } else if let Some(tcp) = tcp_entry {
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
        if let Some(p) = rows.get(r) {
            st.selected = Some(PortSelection::Port(p.name.clone()));
        } else if tcp_entry.is_some() {
            st.selected = Some(PortSelection::Tcp);
        }
    }
}

fn linked_host_names(port_name: &str, ibm_hosts: &[EmulatedHost]) -> String {
    ibm_hosts
        .iter()
        .filter(|h| h.port.eq_ignore_ascii_case(port_name))
        .map(|h| short(&h.name))
        .collect::<Vec<_>>()
        .join(", ")
}

fn show_hosts(ui: &mut egui::Ui, here: &mut Here, st: &mut State, ecs_running: bool, ports: &[Port], ibm: Option<&HostFamily>) {
    let Some(family) = ibm else {
        frame::padded(ui, |ui| kit::unavailable(ui, here.allowed("ecs.hosts")));
        return;
    };
    let hosts = &family.hosts;
    let started = ecs_running && family.emulating;
    let quiescing = ecs_running && !family.emulating && family.sessions > 0;
    let configurable = !started && !quiescing;

    let mut rows: Vec<&EmulatedHost> = hosts.iter().collect();
    st.host_sort.apply(&mut rows, |h, c| match c {
        0 => kit::text_key(&h.name),
        1 => kit::text_key(&h.description),
        2 => kit::text_key(host_link(h, ports)),
        3 => kit::text_key(&h.port),
        4 => kit::text_key(&h.address),
        5 => kit::SortKey::Number(total_devices(h) as f64),
        _ => kit::SortKey::Number(f64::from(u8::from(h.default))),
    });
    if st.selected_host.as_ref().is_none_or(|n| !hosts.iter().any(|h| h.name == *n)) {
        st.selected_host = rows.first().map(|h| h.name.clone());
    }
    let selected = rows.iter().position(|h| Some(&h.name) == st.selected_host.as_ref());
    let chosen = selected.and_then(|i| rows.get(i)).copied();

    frame::bar(ui, |ui| {
        if started {
            kit::state(ui, Some(style::ok(ui.visuals())), &t!("external-communication-state-started"));
        } else if quiescing {
            kit::state(ui, Some(style::amber(ui.visuals())), &t!("external-communication-state-quiescing"));
        } else {
            kit::state(ui, None, &t!("external-communication-state-stopped"));
        }
        frame::separator(ui);
        if here.button_when(ui, ecs_running && configurable, "ecs.emulation.start", &t!("external-communication-emulation-start")) {
            here.change(t!("external-communication-emulation-started"), "ecs.emulation.start", json!({"family": IBM_3270}));
        }
        if here.button_when(ui, started || quiescing, "ecs.emulation.stop", &t!("external-communication-emulation-stop")) {
            if family.sessions > 0 {
                here.confirm(
                    &t!("external-communication-emulation-stop-title"),
                    t!("external-communication-emulation-stop-text"),
                    &t!("external-communication-emulation-stop"),
                    true,
                    t!("external-communication-emulation-stopped"),
                    vec![("ecs.emulation.stop", json!({"family": IBM_3270, "disconnect": true}))],
                );
            } else {
                here.change(t!("external-communication-emulation-stopped"), "ecs.emulation.stop", json!({"family": IBM_3270, "disconnect": false}));
            }
        }
        if let Some(h) = chosen {
            frame::separator(ui);
            if here.button_when(ui, configurable, "ecs.host.delete", &t!("external-communication-delete-host-ask")) {
                confirm_delete_host(here, &h.name);
            }
        }
        if family.sessions > 0 {
            frame::separator(ui);
            widgets::quiet(ui, t!("external-communication-sessions", count = family.sessions));
        } else if !configurable {
            frame::separator(ui);
            widgets::quiet(ui, t!("external-communication-stop-emulation-to-change"));
        }
    });

    if let Some(h) = chosen {
        frame::pane(ui, frame::At::Bottom, "ibm-host", 270., |ui| host_pane(ui, here, st, h, ports, configurable));
    } else {
        frame::padded(ui, |ui| widgets::quiet(ui, t!("external-communication-no-hosts")));
    }

    let columns = [
        Col::new(t!("external-communication-col-host"), 130.),
        Col::rest(t!("external-communication-row-description")),
        Col::new(t!("external-communication-col-link"), 90.),
        Col::new(t!("external-communication-col-port"), 130.),
        Col::new(t!("external-communication-col-tn3270"), 170.),
        Col::new(t!("external-communication-col-devices"), 72.).right(),
        Col::new(t!("external-communication-col-default"), 72.),
    ];
    let clicked = Grid::new("ibm-hosts", &columns).sort(&mut st.host_sort).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(h) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(widgets::strong(ui, short(&h.name))).on_hover_text(&h.name)),
            1 => drop(ui.label(&h.description)),
            2 => drop(ui.label(host_link(h, ports))),
            3 => drop(ui.label(short(&h.port)).on_hover_text(&h.port)),
            4 => drop(ui.label(&h.address)),
            5 => drop(ui.label(total_devices(h).to_string())),
            _ if h.default => drop(ui.label(widgets::strong(ui, t!("external-communication-default-yes")))),
            _ => {}
        }
    });
    if let Some(h) = clicked.row.and_then(|r| rows.get(r)) {
        st.selected_host = Some(h.name.clone());
    }
}

fn host_link(h: &EmulatedHost, ports: &[Port]) -> &'static str {
    let sna = ports.iter().any(|p| p.name.eq_ignore_ascii_case(&h.port) && p.usage == IBM_SNA);
    if sna { "SDLC/SNA" } else { "BSC" }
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
fn port_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, p: &Port, running: bool, ibm_hosts: &[EmulatedHost]) {
    st.edit.follow(&p.name, Edit::of(p));
    let may = !running && here.may("ecs.port.put");
    let mut delete = false;
    let save = frame::band(ui, &p.name, |ui| {
        frame::right(ui, |ui| {
            let complete = st.edit.now.complete();
            let save = st.edit.buttons(ui, may && complete);
            delete = here.button_when(ui, !running, "ecs.port.delete", &t!("external-communication-delete-port-ask"));
            if running {
                widgets::quiet(ui, t!("external-communication-stop-to-change"));
            }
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
    let linked = linked_host_names(&p.name, ibm_hosts);
    let room = (ui.available_width() * 0.64).max(460.);
    frame::pane(ui, frame::At::Left, "port-form", room, |ui| {
        egui::ScrollArea::vertical().id_salt("port-form").auto_shrink([false, false]).show(ui, |ui| {
            frame::padded(ui, |ui| {
                ui.add_enabled_ui(may, |ui| form(ui, here, "port", &mut st.edit.now, &linked));
            });
        });
    });
    let since = crate::fleet::now_unix() - 3600;
    frame::padded(ui, |ui| super::trends::serial(ui, here.conn, since));
}

/// The TCP-IP Services entry when selected in the Ports grid.
fn tcp_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, tcp: &TcpEntry, running: bool) {
    st.tcp_draft.follow(&tcp.name, TcpDraft::of(tcp));
    let may = !running && here.may("ecs.tcp.put");
    let mut delete = false;
    let save = frame::band(ui, &tcp.name, |ui| {
        frame::right(ui, |ui| {
            let complete = !st.tcp_draft.now.name.trim().is_empty();
            let save = st.tcp_draft.buttons(ui, may && complete);
            delete = here.button_when(ui, !running, "ecs.tcp.delete", &t!("external-communication-delete-button"));
            if running {
                widgets::quiet(ui, t!("external-communication-stop-to-change"));
            }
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

/// The chosen IBM 3270 host's settings.
fn host_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, h: &EmulatedHost, ports: &[Port], configurable: bool) {
    st.host_edit.follow(&h.name, HostEdit::of(h));
    let may = configurable && here.may("ecs.host.put");
    let mut delete = false;
    let save = frame::band(ui, &h.name, |ui| {
        frame::right(ui, |ui| {
            let complete = st.host_edit.now.complete(ports);
            let save = st.host_edit.buttons(ui, may && complete);
            delete = here.button_when(ui, configurable, "ecs.host.delete", &t!("external-communication-delete-host-ask"));
            if !configurable {
                widgets::quiet(ui, t!("external-communication-stop-emulation-to-change"));
            }
            save
        })
    });
    if delete {
        confirm_delete_host(here, &h.name);
    }
    if save {
        put_host(here, &st.host_edit.now, ports);
    }
    egui::ScrollArea::vertical().id_salt("host-form").auto_shrink([false, false]).show(ui, |ui| {
        frame::padded(ui, |ui| {
            ui.add_enabled_ui(may, |ui| host_form(ui, here, "host", &mut st.host_edit.now, ports, false));
        });
    });
}

/// A port's settings, in two columns, showing only fields relevant to the
/// chosen port use.
fn form(ui: &mut egui::Ui, here: &mut Here, id: &str, e: &mut Edit, linked_hosts: &str) {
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
                text(ui, t!("external-communication-row-host"), &mut e.host, t!("external-communication-host-hint"));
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
                if e.was.is_some() && e.is_ibm3270() && !linked_hosts.is_empty() {
                    widgets::row(ui, &t!("external-communication-row-linked-hosts"), |ui| widgets::quiet(ui, linked_hosts));
                }
            }
        }),
    });
}

fn host_form(ui: &mut egui::Ui, here: &mut Here, id: &str, e: &mut HostEdit, ports: &[Port], allow_new_port: bool) {
    const WIDE: f32 = 210.;
    let mut port_choices: Vec<(String, String)> = ports
        .iter()
        .filter(|p| is_ibm3270_use(&p.usage))
        .map(|p| {
            let link = if p.usage == IBM_SNA { t!("external-communication-link-sna") } else { t!("external-communication-link-bsc") };
            (p.name.clone(), format!("{} ({link})", short(&p.name)))
        })
        .collect();
    if allow_new_port {
        port_choices.push((NEW_BSC_PORT.to_string(), t!("external-communication-new-bsc-port")));
        port_choices.push((NEW_SNA_PORT.to_string(), t!("external-communication-new-sna-port")));
    }
    let bsc = e.is_bsc(ports);
    frame::row_shares(ui, &[1.1, 1.], |ui, n| match n {
        0 => widgets::form(ui, &format!("{id}-0"), |ui| {
            widgets::row(ui, &t!("external-communication-row-name"), |ui| ui.add(widgets::text_edit(&mut e.name).desired_width(WIDE)));
            widgets::row(ui, &t!("external-communication-row-description"), |ui| ui.add(widgets::text_edit(&mut e.description).desired_width(WIDE)));
            widgets::row(ui, &t!("external-communication-col-port"), |ui| frame::choice(ui, &format!("{id}-port"), WIDE, &mut e.port, &port_choices));
            widgets::row(ui, &t!("external-communication-row-tn3270-host"), |ui| ui.add(widgets::text_edit(&mut e.address).hint_text(t!("external-communication-host-hint")).desired_width(WIDE)));
            widgets::row(ui, &t!("external-communication-row-default"), |ui| ui.checkbox(&mut e.default, t!("external-communication-default-checkbox")));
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
        }),
    });
}

fn add_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(e) = &mut st.adding else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("external-communication-add-port-title"), &mut open).default_width(680.).show(ctx, |ui| {
        form(ui, here, "new-port", e, "");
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

fn add_host_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State, ports: &[Port], ecs_running: bool) {
    let Some(e) = &mut st.adding_host else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("external-communication-add-host-title"), &mut open).default_width(680.).show(ctx, |ui| {
        host_form(ui, here, "new-host", e, ports, !ecs_running);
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

    #[test]
    fn host_edit_builds_create_port_or_existing_port_payload() {
        let mut e = HostEdit::new(&[], true);
        assert_eq!(e.port, NEW_BSC_PORT);
        e.name = "VM370".into();
        e.address = "127.0.0.1:3270".into();
        assert!(e.complete(&[]));
        let j = e.json(&[]);
        assert_eq!(j["createPort"], "BSC");
        assert_eq!(j["name"], "VM370");
        assert_eq!(j["controllers"][0]["ports"], 8);
    }
}
