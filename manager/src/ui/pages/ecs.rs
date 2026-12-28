//! The External Communication Service: its RS-232-C ports, how much went
//! over each, and the chosen one's settings beside the traffic.  A port
//! changes only while the service is stopped.

use super::super::entries::{self, Takes};
use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, style, widgets};
use super::services::Health;
use crate::model::{Port, RunState, TcpEntry};
use crate::saved::Tab;
use eframe::egui;
use serde_json::{json, Value};
use std::time::Duration;

const USES: &[&str] = &["Asynchronous Terminal Emulation", "Asynchronous Dial-in", "Asynchronous Terminal Emulation and Dial-in"];
const DATA_BITS: &[&str] = &["five", "six", "seven", "eight"];
const PARITIES: &[&str] = &["none", "odd", "even"];
const STOP_BITS: &[&str] = &["one", "two"];
const PROTOCOLS: &[&str] = &["Automatic", "Raw TCP", "Telnet"];
/// The terminal types offered: none, those of ViewPoint 2.0's emulators
/// (Host Interfaces Reference, volume 9: a KSR35 teletype, VT100 with its
/// VT52 mode, VT640, Tektronix 4014) and VT220.
const TERMINAL_TYPES: &[&str] = &["", "TTY35", "VT52", "VT100", "VT220", "VT640", "TEK4014"];
// The settings above and below are sent to the server as they are; only
// their labels (from the functions after them) are shown.
const SPEEDS: &[&str] = &["50 bps", "75 bps", "110 bps", "134.5 bps", "150 bps", "300 bps", "600 bps", "1200 bps", "2400 bps", "3600 bps", "4800 bps", "7200 bps", "9600 bps", "19200 bps", "28800 bps", "38400 bps", "48000 bps", "56000 bps", "57600 bps"];

/// A port use's label.
fn use_label(usage: &str) -> String {
    match usage {
        "Asynchronous Terminal Emulation" => t!("external-communication-use-terminal"),
        "Asynchronous Dial-in" => t!("external-communication-use-dial-in"),
        "Asynchronous Terminal Emulation and Dial-in" => t!("external-communication-use-terminal-and-dial-in"),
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

/// The terminal types to choose from, with the port's own `now` when it is
/// another, set in the Executive or through the API.
fn terminal_types(now: &str) -> Vec<&str> {
    let other = Some(now).filter(|n| !TERMINAL_TYPES.contains(n));
    TERMINAL_TYPES.iter().copied().chain(other).collect()
}

/// A line speed's label ("9600 bps").
fn speed_label(speed: &str) -> String {
    speed.strip_suffix(" bps").map_or_else(|| speed.to_string(), |rate| t!("external-communication-speed-bps", rate = rate))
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
}

impl Edit {
    /// A new port's: empty, but for the protocol, which need not be known.
    fn new() -> Edit {
        Edit { protocol: "Automatic".into(), ..Edit::default() }
    }

    fn of(p: &Port) -> Edit {
        Edit {
            was: Some(p.name.clone()),
            name: p.name.split(':').next().unwrap_or(&p.name).into(),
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
        }
    }

    fn line(&self) -> Option<u16> {
        self.line.trim().parse().ok().filter(|n| *n > 0)
    }

    /// The port reaches a host, in some protocol, whether or not it also
    /// takes dial-in calls.
    fn emulation(&self) -> bool {
        self.usage.starts_with("Asynchronous Terminal Emulation")
    }

    /// A Telnet host may ask for the terminal's type.
    fn may_be_telnet(&self) -> bool {
        self.emulation() && self.protocol != "Raw TCP"
    }

    /// Everything the server needs is given.
    fn complete(&self) -> bool {
        self.line().is_some() && [&self.name, &self.usage, &self.data_bits, &self.parity, &self.stop_bits, &self.speed].iter().all(|x| !x.trim().is_empty())
    }

    fn json(&self) -> Value {
        json!({
            "name": self.name.trim(), "description": self.description, "line": self.line(), "use": self.usage,
            "dataBits": self.data_bits, "parity": self.parity, "stopBits": self.stop_bits, "speed": self.speed,
            "fullDuplex": self.full_duplex, "flow": if self.flow { json!({"xon": 17, "xoff": 19}) } else { Value::Null },
            "dce": self.dce, "autodialer": self.autodialer, "access": self.access, "autoIts": self.auto_its, "host": self.host.trim(),
            "protocol": self.protocol, "terminalType": self.terminal_type,
        })
    }
}

#[derive(Default)]
pub struct State {
    sort: Sort,
    selected: Option<String>,
    /// The chosen port's settings.
    edit: kit::Draft<Edit>,
    adding: Option<Edit>,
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
    super::services::title(ui, here, "ECS", &t!("external-communication-title"), |ui, here| {
        ui.add_enabled_ui(!running, |ui| {
            if here.button(ui, "ecs.port.put", &t!("external-communication-add-port")) {
                st.adding = Some(Edit::new());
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
    });
    tcp_dialog(ui.ctx(), here, st);
    let Some(ports) = here.snap.ports.clone() else {
        frame::padded(ui, |ui| kit::unavailable(ui, here.allowed("ecs.ports")));
        return;
    };
    let in_use = ports.iter().filter(|p| p.statistics.in_use > 0).count();
    here.status.push(t!("external-communication-status", count = ports.len(), used = in_use));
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
    if st.selected.as_ref().is_none_or(|n| !ports.iter().any(|p| p.name == *n)) {
        st.selected = rows.first().map(|p| p.name.clone());
    }
    let selected = rows.iter().position(|p| Some(&p.name) == st.selected.as_ref());
    if let Some(p) = selected.and_then(|i| rows.get(i)) {
        frame::pane(ui, frame::At::Bottom, "port", 300., |ui| port_pane(ui, here, st, p, running));
    }
    let columns = [
        Col::new(t!("external-communication-col-line"), 58.).right(),
        Col::new(t!("external-communication-col-port"), 120.),
        Col::rest(t!("external-communication-col-use")),
        Col::new(t!("external-communication-col-settings"), 190.),
        Col::new(t!("external-communication-col-host"), 130.),
        Col::new(t!("external-communication-col-in-use"), 60.).right(),
        Col::new(t!("external-communication-col-connections"), 90.).right(),
        Col::new(t!("external-communication-col-denied"), 62.).right(),
        Col::new(t!("external-communication-col-sent"), 76.).right(),
        Col::new(t!("external-communication-col-received"), 76.).right(),
    ];
    let clicked = Grid::new("ports", &columns).sort(&mut st.sort).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(p) = rows.get(r) else { return };
        let s = &p.statistics;
        match c {
            0 => drop(ui.label(p.line.to_string())),
            1 => drop(ui.label(widgets::strong(ui, short(&p.name))).on_hover_text(&p.name)),
            2 => drop(ui.label(use_label(&p.usage)).on_hover_text(use_label(&p.usage))),
            3 => drop(ui.label(t!("external-communication-line-settings", speed = speed_label(&p.speed), bits = data_bits_label(&p.data_bits), parity = &p.parity))),
            4 => drop(ui.label(&p.host)),
            5 if s.in_use > 0 => drop(ui.label(widgets::strong(ui, kit::count(s.in_use as f64)))),
            5 => {}
            6 => drop(ui.label(kit::count(s.connections as f64))),
            7 if s.denied > 0 => drop(ui.label(widgets::strong(ui, kit::count(s.denied as f64)).color(style::error(ui.visuals())))),
            7 => {}
            8 => drop(ui.label(kit::bytes(s.sent as f64))),
            _ => drop(ui.label(kit::bytes(s.received as f64))),
        }
    });
    if let Some(p) = clicked.row.and_then(|r| rows.get(r)) {
        st.selected = Some(p.name.clone());
    }
    add_dialog(ui.ctx(), here, st);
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
}

/// The chosen port's settings, beside what goes over the lines.
fn port_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, p: &Port, running: bool) {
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
        here.confirm(&t!("external-communication-delete-port"), t!("external-communication-delete-port-text", name = p.name), &t!("external-communication-delete-button"), true, t!("external-communication-deleted-port", name = p.name), vec![("ecs.port.delete", json!({"name": p.name}))]);
    }
    if save {
        put(here, &st.edit.now);
    }
    let room = (ui.available_width() * 0.64).max(420.);
    frame::pane(ui, frame::At::Left, "port-form", room, |ui| {
        egui::ScrollArea::vertical().id_salt("port-form").auto_shrink([false, false]).show(ui, |ui| {
            frame::padded(ui, |ui| {
                ui.add_enabled_ui(may, |ui| form(ui, here, "port", &mut st.edit.now));
            });
        });
    });
    let since = crate::fleet::now_unix() - 3600;
    frame::padded(ui, |ui| super::trends::serial(ui, here.conn, since));
}

/// A port's settings, in two columns.
fn form(ui: &mut egui::Ui, here: &mut Here, id: &str, e: &mut Edit) {
    const WIDE: f32 = 200.;
    frame::row_shares(ui, &[1.1, 1.], |ui, n| match n {
        0 => widgets::form(ui, &format!("{id}-0"), |ui| {
            let text = |ui: &mut egui::Ui, label: String, value: &mut String, hint: String| {
                widgets::row(ui, &label, |ui| ui.add(widgets::text_edit(value).hint_text(hint).desired_width(WIDE)));
            };
            text(ui, t!("external-communication-row-name"), &mut e.name, String::new());
            text(ui, t!("external-communication-row-description"), &mut e.description, String::new());
            text(ui, t!("external-communication-row-line-number"), &mut e.line, String::new());
            widgets::row(ui, &t!("external-communication-row-use"), |ui| frame::setting(ui, &format!("{id}-use"), WIDE, &mut e.usage, USES, use_label));
            text(ui, t!("external-communication-row-host"), &mut e.host, t!("external-communication-host-hint"));
            widgets::row(ui, &t!("external-communication-row-access"), |ui| entries::field_with(ui, here, &mut e.access, WIDE - 30., Takes::One(Tab::Groups), &t!("external-communication-access-hint")));
            if e.emulation() {
                widgets::row(ui, &t!("external-communication-row-protocol"), |ui| frame::setting(ui, &format!("{id}-protocol"), WIDE, &mut e.protocol, PROTOCOLS, protocol_label));
            }
        }),
        _ => widgets::form(ui, &format!("{id}-1"), |ui| {
            const WIDE: f32 = 130.;
            widgets::row(ui, &t!("external-communication-row-speed"), |ui| frame::setting(ui, &format!("{id}-speed"), WIDE, &mut e.speed, SPEEDS, speed_label));
            widgets::row(ui, &t!("external-communication-row-data-bits"), |ui| frame::setting(ui, &format!("{id}-bits"), WIDE, &mut e.data_bits, DATA_BITS, data_bits_label));
            widgets::row(ui, &t!("external-communication-row-parity"), |ui| frame::setting(ui, &format!("{id}-parity"), WIDE, &mut e.parity, PARITIES, parity_label));
            widgets::row(ui, &t!("external-communication-row-stop-bits"), |ui| frame::setting(ui, &format!("{id}-stop"), WIDE, &mut e.stop_bits, STOP_BITS, stop_bits_label));
            widgets::row(ui, &t!("external-communication-row-line"), |ui| {
                ui.checkbox(&mut e.full_duplex, t!("external-communication-full-duplex"));
                ui.checkbox(&mut e.flow, t!("external-communication-xon-xoff"))
            });
            widgets::row(ui, "", |ui| {
                ui.checkbox(&mut e.dce, t!("external-communication-dce"));
                ui.checkbox(&mut e.autodialer, t!("external-communication-autodialer"));
                ui.checkbox(&mut e.auto_its, t!("external-communication-auto-its"))
            });
            if e.may_be_telnet() {
                widgets::row(ui, &t!("external-communication-row-terminal-type"), |ui| {
                    let now = e.terminal_type.clone();
                    frame::setting(ui, &format!("{id}-terminal"), WIDE, &mut e.terminal_type, &terminal_types(&now), terminal_type_label)
                });
            }
        }),
    });
}

fn add_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(e) = &mut st.adding else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("external-communication-add-port-title"), &mut open).default_width(660.).show(ctx, |ui| {
        form(ui, here, "new-port", e);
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
    fn a_new_port_starts_with_nothing_chosen_and_is_added_once_all_is() {
        let mut e = Edit::new();
        assert!(!e.complete());
        for (field, value) in [(&mut e.name, "Modem"), (&mut e.line, "2"), (&mut e.usage, "Asynchronous Dial-in"), (&mut e.speed, "2400 bps"), (&mut e.data_bits, "seven"), (&mut e.parity, "even")] {
            *field = value.into();
        }
        assert!(!e.complete(), "no stop bits yet");
        e.stop_bits = "one".into();
        assert!(e.complete());
        assert_eq!(e.json()["line"], 2);
        e.line = "0".into();
        assert!(!e.complete(), "lines count from 1");
    }

    #[test]
    fn a_protocol_is_for_a_port_that_reaches_a_host_and_a_terminal_type_for_one_that_may_be_telnet() {
        let mut e = Edit::new();
        let mut asked = |usage: &str, protocol: &str| {
            (e.usage, e.protocol) = (usage.into(), protocol.into());
            (e.emulation(), e.may_be_telnet())
        };
        assert_eq!(asked(USES[0], "Automatic"), (true, true));
        assert_eq!(asked(USES[2], "Telnet"), (true, true));
        assert_eq!(asked(USES[0], "Raw TCP"), (true, false));
        assert_eq!(asked(USES[1], "Automatic"), (false, false));
        assert_eq!(asked("IBM 3270 SNA Emulation", "Automatic"), (false, false));
    }

    #[test]
    fn a_terminal_type_set_elsewhere_stays_among_those_to_choose_from() {
        assert_eq!(terminal_types(""), TERMINAL_TYPES);
        assert_eq!(terminal_types("VT220"), TERMINAL_TYPES);
        assert_eq!(terminal_types("xterm").split_last(), Some((&"xterm", TERMINAL_TYPES)));
    }
}
