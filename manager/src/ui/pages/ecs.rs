//! The External Communication Service: RS-232-C ports, how each is set
//! up and where its line goes, and its traffic.

use super::super::kit::{self, Here, Sort};
use super::super::{style, widgets};
use crate::model::{Port, RunState};
use eframe::egui;
use serde_json::{json, Value};

const USES: &[&str] = &["Asynchronous Terminal Emulation", "Asynchronous Dial-in", "Asynchronous Terminal Emulation and Dial-in"];
const DATA_BITS: &[&str] = &["five", "six", "seven", "eight"];
const PARITIES: &[&str] = &["none", "odd", "even"];
const STOP_BITS: &[&str] = &["one", "two"];
// The settings above and below are sent to the server as they are; only
// their labels (from the functions after them) are shown.
const SPEEDS: &[&str] = &["50 bps", "75 bps", "110 bps", "134.5 bps", "150 bps", "300 bps", "600 bps", "1200 bps", "2400 bps", "3600 bps", "4800 bps", "7200 bps", "9600 bps", "19200 bps", "28800 bps", "38400 bps", "48000 bps", "56000 bps", "57600 bps"];

/// A port use's label.
fn use_label(usage: &str) -> String {
    match usage {
        "Asynchronous Terminal Emulation" => t!("ecs-use-terminal"),
        "Asynchronous Dial-in" => t!("ecs-use-dial-in"),
        "Asynchronous Terminal Emulation and Dial-in" => t!("ecs-use-terminal-and-dial-in"),
        other => other.to_string(),
    }
}

/// A count of data bits' label.
fn data_bits_label(bits: &str) -> String {
    match bits {
        "five" => t!("ecs-data-bits-five"),
        "six" => t!("ecs-data-bits-six"),
        "seven" => t!("ecs-data-bits-seven"),
        "eight" => t!("ecs-data-bits-eight"),
        other => other.to_string(),
    }
}

/// A parity's label.
fn parity_label(parity: &str) -> String {
    match parity {
        "none" => t!("ecs-parity-none"),
        "odd" => t!("ecs-parity-odd"),
        "even" => t!("ecs-parity-even"),
        other => other.to_string(),
    }
}

/// A count of stop bits' label.
fn stop_bits_label(bits: &str) -> String {
    match bits {
        "one" => t!("ecs-stop-bits-one"),
        "two" => t!("ecs-stop-bits-two"),
        other => other.to_string(),
    }
}

/// A line speed's label ("9600 bps").
fn speed_label(speed: &str) -> String {
    speed.strip_suffix(" bps").map_or_else(|| speed.to_string(), |rate| t!("ecs-speed-bps", rate = rate))
}

/// A port being edited.
#[derive(Clone)]
struct Edit {
    was: Option<String>,
    name: String,
    description: String,
    line: u16,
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
}

impl Edit {
    fn new(line: u16) -> Edit {
        Edit {
            was: None,
            name: String::new(),
            description: String::new(),
            line,
            usage: USES.first().copied().unwrap_or("").into(),
            data_bits: "eight".into(),
            parity: "none".into(),
            stop_bits: "one".into(),
            speed: "9600 bps".into(),
            full_duplex: true,
            flow: false,
            dce: false,
            autodialer: false,
            access: String::new(),
            auto_its: false,
            host: String::new(),
        }
    }

    fn of(p: &Port) -> Edit {
        Edit {
            was: Some(p.name.clone()),
            name: p.name.split(':').next().unwrap_or(&p.name).into(),
            description: p.description.clone(),
            line: p.line,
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
        }
    }

    fn json(&self) -> Value {
        json!({
            "name": self.name.trim(), "description": self.description, "line": self.line, "use": self.usage,
            "dataBits": self.data_bits, "parity": self.parity, "stopBits": self.stop_bits, "speed": self.speed,
            "fullDuplex": self.full_duplex, "flow": if self.flow { json!({"xon": 17, "xoff": 19}) } else { Value::Null },
            "dce": self.dce, "autodialer": self.autodialer, "access": self.access, "autoIts": self.auto_its, "host": self.host.trim(),
        })
    }
}

#[derive(Default)]
pub struct State {
    sort: Sort,
    selected: Option<String>,
    edit: Option<Edit>,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let Some(ports) = here.snap.ports.clone() else {
        super::services::header(ui, here, "ECS", &t!("ecs-title"), "", |_, _| {});
        kit::unavailable(ui, &t!("ecs-unavailable-ports"), here.allowed("ecs.ports"));
        return;
    };
    let running = here.snap.service("ECS").is_some_and(|s| s.state == RunState::Started);
    let in_use: u64 = ports.iter().map(|p| p.statistics.in_use).sum();
    super::services::header(ui, here, "ECS", &t!("ecs-title"), &if in_use > 0 { t!("ecs-header-in-use", count = in_use) } else { String::new() }, |ui, here| {
        if ui.add_enabled(!running && here.may("ecs.port.put"), egui::Button::new(t!("ecs-add-port"))).on_disabled_hover_text(t!("ecs-stop-to-change")).clicked() {
            let next = ports.iter().map(|p| p.line).max().unwrap_or(0).saturating_add(1);
            st.edit = Some(Edit::new(next));
        }
    });
    widgets::page(ui, |ui| {
        if running {
            widgets::card(ui, "", |ui| {
                widgets::hint(ui, &t!("ecs-running-hint"));
            });
        }
        widgets::card(ui, &t!("ecs-ports"), |ui| {
            let mut rows: Vec<&Port> = ports.iter().collect();
            st.sort.apply(&mut rows, |p, c| match c {
                0 => kit::SortKey::Number(f64::from(p.line)),
                1 => kit::text_key(&p.name),
                2 => kit::text_key(&p.usage),
                3 => kit::text_key(&p.speed),
                4 => kit::text_key(&p.host),
                5 => kit::SortKey::Number(p.statistics.in_use as f64),
                6 => kit::SortKey::Number(p.statistics.connections as f64),
                _ => kit::SortKey::Number((p.statistics.sent + p.statistics.received) as f64),
            });
            if rows.is_empty() {
                widgets::hint(ui, &t!("ecs-no-ports"));
                return;
            }
            let selected = rows.iter().position(|p| Some(&p.name) == st.selected.as_ref());
            let headers = [t!("ecs-col-line"), t!("ecs-col-port"), t!("ecs-col-use"), t!("ecs-col-speed"), t!("ecs-col-host"), t!("ecs-col-in-use"), t!("ecs-col-connections"), t!("ecs-col-traffic")];
            let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
            let clicked = kit::table(ui, "ports", &headers, Some(&mut st.sort), rows.len(), selected, 280., |r, c, ui| {
                let Some(p) = rows.get(r) else { return };
                match c {
                    0 => drop(ui.label(p.line.to_string())),
                    1 => drop(ui.label(p.name.split(':').next().unwrap_or(&p.name)).on_hover_text(&p.description)),
                    2 => drop(ui.label(use_label(&p.usage))),
                    3 => {
                        let parity = parity_label(&p.parity).chars().next().map_or_else(|| "n".to_string(), String::from);
                        drop(ui.label(t!("ecs-line-settings", speed = speed_label(&p.speed), bits = data_bits_label(&p.data_bits), parity = parity, stop = stop_bits_label(&p.stop_bits))));
                    }
                    4 => drop(ui.label(if p.host.is_empty() { "—" } else { &p.host })),
                    5 => kit::state(ui, (p.statistics.in_use > 0).then(|| style::ok(ui.visuals())), &if p.statistics.in_use > 0 { t!("ecs-in-use") } else { t!("ecs-idle") }),
                    6 => drop(ui.label(t!("ecs-connections", connections = p.statistics.connections, denied = p.statistics.denied))),
                    _ => drop(ui.label(t!("ecs-traffic", sent = kit::bytes(p.statistics.sent as f64), received = kit::bytes(p.statistics.received as f64)))),
                }
            });
            if let Some(p) = clicked.and_then(|r| rows.get(r)) {
                st.selected = Some(p.name.clone());
            }
            if let Some(p) = rows.iter().find(|p| Some(&p.name) == st.selected.as_ref()) {
                ui.horizontal(|ui| {
                    if ui.add_enabled(!running && here.may("ecs.port.put"), egui::Button::new(t!("ecs-edit-port"))).on_disabled_hover_text(t!("ecs-stop-to-change")).clicked() {
                        st.edit = Some(Edit::of(p));
                    }
                    if ui.add_enabled(!running && here.may("ecs.port.delete"), widgets::primary_button(ui, &t!("ecs-delete-port"), true)).clicked() {
                        here.confirm(&t!("ecs-delete-port"), t!("ecs-delete-port-text", name = p.name), &t!("ecs-delete-button"), true, t!("ecs-deleted-port", name = p.name), vec![("ecs.port.delete", json!({"name": p.name}))]);
                    }
                });
            }
        });
        let since = crate::fleet::now_unix() - 3600;
        widgets::card(ui, &t!("ecs-serial-traffic"), |ui| {
            let series = here.conn.history(|h| h.rate("ecs.bytes", since));
            let name = t!("ecs-graph-bytes");
            kit::graph(ui, 80., &[(name.as_str(), series)], &|v| t!("ecs-bytes-per-second", bytes = kit::bytes(v)));
        });
    });
    editor(ui.ctx(), here, st);
}

/// A setting picked from `list`, each shown by its label.
fn choice(ui: &mut egui::Ui, id: &str, value: &mut String, list: &[&str], label: fn(&str) -> String) {
    egui::ComboBox::from_id_salt(id).selected_text(label(value)).width(260.).show_ui(ui, |ui| {
        for x in list {
            ui.selectable_value(value, (*x).to_string(), label(x));
        }
    });
}

fn editor(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(e) = &mut st.edit else { return };
    let mut open = true;
    let mut close = false;
    let title = if e.was.is_some() { t!("ecs-edit-port-title") } else { t!("ecs-add-port-title") };
    widgets::dialog(&title, &mut open).default_width(480.).show(ctx, |ui| {
        widgets::form(ui, "port", |ui| {
            widgets::row(ui, &t!("ecs-row-name"), |ui| ui.add(widgets::text_edit(&mut e.name).desired_width(260.)));
            widgets::row(ui, &t!("ecs-row-description"), |ui| ui.add(widgets::text_edit(&mut e.description).desired_width(260.)));
            widgets::row(ui, &t!("ecs-row-line-number"), |ui| ui.add(egui::DragValue::new(&mut e.line).range(1..=u16::MAX)));
            widgets::row(ui, &t!("ecs-row-use"), |ui| choice(ui, "use", &mut e.usage, USES, use_label));
            widgets::row(ui, &t!("ecs-row-speed"), |ui| choice(ui, "speed", &mut e.speed, SPEEDS, speed_label));
            widgets::row(ui, &t!("ecs-row-data-bits"), |ui| choice(ui, "bits", &mut e.data_bits, DATA_BITS, data_bits_label));
            widgets::row(ui, &t!("ecs-row-parity"), |ui| choice(ui, "parity", &mut e.parity, PARITIES, parity_label));
            widgets::row(ui, &t!("ecs-row-stop-bits"), |ui| choice(ui, "stop", &mut e.stop_bits, STOP_BITS, stop_bits_label));
            widgets::row(ui, &t!("ecs-row-line"), |ui| {
                ui.checkbox(&mut e.full_duplex, t!("ecs-full-duplex"));
                ui.checkbox(&mut e.flow, t!("ecs-xon-xoff"));
                ui.checkbox(&mut e.dce, t!("ecs-dce"))
            });
            widgets::row(ui, &t!("ecs-row-dialing"), |ui| {
                ui.checkbox(&mut e.autodialer, t!("ecs-autodialer"));
                ui.checkbox(&mut e.auto_its, t!("ecs-auto-its"))
            });
            widgets::row(ui, &t!("ecs-row-access"), |ui| ui.add(widgets::text_edit(&mut e.access).hint_text(t!("ecs-access-hint")).desired_width(260.)));
            widgets::row(ui, &t!("ecs-row-host"), |ui| ui.add(widgets::text_edit(&mut e.host).hint_text(t!("ecs-host-hint")).desired_width(260.)));
        });
        ui.add_space(8.);
        match widgets::dialog_buttons(ui, &t!("ecs-save-button"), !e.name.trim().is_empty() && e.line > 0, false) {
            Some(true) => {
                let mut p = json!({"port": e.json()});
                if let (Some(w), Some(o)) = (&e.was, p.as_object_mut()) {
                    o.insert("was".into(), json!(w));
                }
                here.change(t!("ecs-saved-port", name = e.name.trim()), "ecs.port.put", p);
                close = true;
            }
            Some(false) => close = true,
            None => {}
        }
    });
    if close || !open {
        st.edit = None;
    }
}
