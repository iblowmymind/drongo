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
const SPEEDS: &[&str] = &["50 bps", "75 bps", "110 bps", "134.5 bps", "150 bps", "300 bps", "600 bps", "1200 bps", "2400 bps", "3600 bps", "4800 bps", "7200 bps", "9600 bps", "19200 bps", "28800 bps", "38400 bps", "48000 bps", "56000 bps", "57600 bps"];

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
        kit::header(ui, "External Communication", "", |_| {});
        kit::unavailable(ui, "ports", here.allowed("ecs.ports"));
        return;
    };
    let running = here.snap.service("ECS").is_some_and(|s| s.state == RunState::Started);
    let in_use: u64 = ports.iter().map(|p| p.statistics.in_use).sum();
    kit::header(ui, "External Communication", &format!("{} port{} · {in_use} in use", ports.len(), kit::plural(ports.len())), |ui| {
        if ui.add_enabled(!running && here.may("ecs.port.put"), egui::Button::new("Add Port…")).on_disabled_hover_text("Stop the service to change ports.").clicked() {
            let next = ports.iter().map(|p| p.line).max().unwrap_or(0).saturating_add(1);
            st.edit = Some(Edit::new(next));
        }
    });
    widgets::page(ui, |ui| {
        if running {
            widgets::card(ui, "", |ui| {
                ui.horizontal(|ui| {
                    widgets::hint(ui, "Ports can be added, changed or deleted only while the External Communication Service is stopped.");
                    if here.button(ui, "services.stop", "Stop Service") {
                        here.change("Stopped External Communication Service", "services.stop", json!({"service": "ECS"}));
                    }
                });
            });
        }
        widgets::card(ui, "Ports", |ui| {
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
                widgets::hint(ui, "No ports. A port is a line workstations reach for terminal emulation, bridged here to a TCP host.");
                return;
            }
            let selected = rows.iter().position(|p| Some(&p.name) == st.selected.as_ref());
            let clicked = kit::table(ui, "ports", &["Line", "Port", "Use", "Speed", "Host", "In use", "Connections", "Traffic"], Some(&mut st.sort), rows.len(), selected, 280., |r, c, ui| {
                let Some(p) = rows.get(r) else { return };
                match c {
                    0 => drop(ui.label(p.line.to_string())),
                    1 => drop(ui.label(p.name.split(':').next().unwrap_or(&p.name)).on_hover_text(&p.description)),
                    2 => drop(ui.label(&p.usage)),
                    3 => drop(ui.label(format!("{} {}{}{}", p.speed, p.data_bits, p.parity.chars().next().unwrap_or('n'), p.stop_bits))),
                    4 => drop(ui.label(if p.host.is_empty() { "—" } else { &p.host })),
                    5 => kit::state(ui, (p.statistics.in_use > 0).then(|| style::ok(ui.visuals())), if p.statistics.in_use > 0 { "In use" } else { "Idle" }),
                    6 => drop(ui.label(format!("{} ({} denied)", p.statistics.connections, p.statistics.denied))),
                    _ => drop(ui.label(format!("{} out, {} in", kit::bytes(p.statistics.sent as f64), kit::bytes(p.statistics.received as f64)))),
                }
            });
            if let Some(p) = clicked.and_then(|r| rows.get(r)) {
                st.selected = Some(p.name.clone());
            }
            if let Some(p) = rows.iter().find(|p| Some(&p.name) == st.selected.as_ref()) {
                ui.horizontal(|ui| {
                    if ui.add_enabled(!running && here.may("ecs.port.put"), egui::Button::new("Edit…")).on_disabled_hover_text("Stop the service to change ports.").clicked() {
                        st.edit = Some(Edit::of(p));
                    }
                    if ui.add_enabled(!running && here.may("ecs.port.delete"), widgets::primary_button(ui, "Delete Port", true)).clicked() {
                        here.confirm("Delete Port", format!("Delete the port {}? Its Clearinghouse entry goes too.", p.name), "Delete", true, format!("Deleted port {}", p.name), vec![("ecs.port.delete", json!({"name": p.name}))]);
                    }
                });
            }
        });
        let since = crate::fleet::now_unix() - 3600;
        widgets::card(ui, "Serial traffic", |ui| {
            let series = here.conn.history(|h| h.rate("ecs.bytes", since));
            kit::graph(ui, 80., &[("bytes/s", series)], &|v| format!("{}/s", kit::bytes(v)));
        });
    });
    editor(ui.ctx(), here, st);
}

fn choice(ui: &mut egui::Ui, id: &str, value: &mut String, list: &[&str]) {
    egui::ComboBox::from_id_salt(id).selected_text(value.as_str()).width(260.).show_ui(ui, |ui| {
        for x in list {
            ui.selectable_value(value, (*x).to_string(), *x);
        }
    });
}

fn editor(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(e) = &mut st.edit else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(if e.was.is_some() { "Edit Port" } else { "Add Port" }, &mut open).default_width(480.).show(ctx, |ui| {
        widgets::form(ui, "port", |ui| {
            widgets::row(ui, "Name", |ui| ui.add(widgets::text_edit(&mut e.name).desired_width(260.)));
            widgets::row(ui, "Description", |ui| ui.add(widgets::text_edit(&mut e.description).desired_width(260.)));
            widgets::row(ui, "Line", |ui| ui.add(egui::DragValue::new(&mut e.line).range(1..=u16::MAX)));
            widgets::row(ui, "Use", |ui| choice(ui, "use", &mut e.usage, USES));
            widgets::row(ui, "Speed", |ui| choice(ui, "speed", &mut e.speed, SPEEDS));
            widgets::row(ui, "Data bits", |ui| choice(ui, "bits", &mut e.data_bits, DATA_BITS));
            widgets::row(ui, "Parity", |ui| choice(ui, "parity", &mut e.parity, PARITIES));
            widgets::row(ui, "Stop bits", |ui| choice(ui, "stop", &mut e.stop_bits, STOP_BITS));
            widgets::row(ui, "Line", |ui| {
                ui.checkbox(&mut e.full_duplex, "Full duplex");
                ui.checkbox(&mut e.flow, "XON/XOFF");
                ui.checkbox(&mut e.dce, "DCE")
            });
            widgets::row(ui, "Dialing", |ui| {
                ui.checkbox(&mut e.autodialer, "Autodialer");
                ui.checkbox(&mut e.auto_its, "Auto ITS")
            });
            widgets::row(ui, "Who may use it", |ui| ui.add(widgets::text_edit(&mut e.access).hint_text("everyone (or a group)").desired_width(260.)));
            widgets::row(ui, "Bridged to", |ui| ui.add(widgets::text_edit(&mut e.host).hint_text("host:port").desired_width(260.)));
        });
        ui.add_space(8.);
        match widgets::dialog_buttons(ui, "Save", !e.name.trim().is_empty() && e.line > 0, false) {
            Some(true) => {
                let mut p = json!({"port": e.json()});
                if let (Some(w), Some(o)) = (&e.was, p.as_object_mut()) {
                    o.insert("was".into(), json!(w));
                }
                here.change(format!("Saved port {}", e.name.trim()), "ecs.port.put", p);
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
