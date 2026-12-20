//! The Internetwork Routing Service: circuits to other servers, their
//! state and traffic, and the networks reached through them.

use super::super::kit::{self, Here, Sort};
use super::super::{style, widgets};
use crate::model::{Circuit, CircuitState, RunState};
use eframe::egui::{self, RichText};
use serde_json::json;

const KINDS: &[&str] = &["Auto-dialed", "Manually dialed", "Dedicated"];
const SPEEDS: &[&str] = &["1200 bps", "2400 bps", "3600 bps", "4800 bps", "7200 bps", "9600 bps", "19200 bps", "28800 bps", "38400 bps", "48000 bps", "56000 bps"];

// Kinds and speeds are sent to the server as they are; only their
// labels are shown.

/// A circuit kind's label.
fn kind_label(kind: &str) -> String {
    match kind {
        "Auto-dialed" => t!("irs-kind-auto-dialed"),
        "Manually dialed" => t!("irs-kind-manually-dialed"),
        "Dedicated" => t!("irs-kind-dedicated"),
        other => other.to_string(),
    }
}

/// A line speed's label ("9600 bps").
fn speed_label(speed: &str) -> String {
    speed.strip_suffix(" bps").map_or_else(|| speed.to_string(), |rate| t!("irs-speed-bps", rate = rate))
}

#[derive(Clone)]
struct Edit {
    id: Option<i64>,
    description: String,
    kind: String,
    autostart: bool,
    speed: String,
    full_duplex: bool,
    line: String,
    phones: String,
    clusternet: u32,
}

impl Edit {
    fn new() -> Edit {
        Edit { id: None, description: String::new(), kind: "Dedicated".into(), autostart: true, speed: "9600 bps".into(), full_duplex: true, line: String::new(), phones: String::new(), clusternet: 0 }
    }
    fn of(c: &Circuit) -> Edit {
        Edit {
            id: Some(c.id),
            description: c.description.clone(),
            kind: c.kind.clone(),
            autostart: c.autostart,
            speed: c.speed.clone(),
            full_duplex: c.full_duplex,
            line: c.line.clone(),
            phones: c.phones.iter().map(|p| p.number.clone()).collect::<Vec<_>>().join(", "),
            clusternet: c.clusternet.unwrap_or(0),
        }
    }
}

#[derive(Default)]
pub struct State {
    sort: Sort,
    selected: Option<i64>,
    edit: Option<Edit>,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let Some(circuits) = here.snap.circuits.clone() else {
        super::services::header(ui, here, "IRS", &t!("irs-title"), "", |_, _| {});
        kit::unavailable(ui, &t!("irs-unavailable-circuits"), here.allowed("irs.circuits"));
        return;
    };
    let routes = here.snap.routes.clone().unwrap_or_default();
    let started = here.snap.service("IRS").is_some_and(|s| s.state == RunState::Started);
    let up = circuits.iter().filter(|c| matches!(c.status, CircuitState::Up { .. })).count();
    super::services::header(ui, here, "IRS", &t!("irs-title"), &if up < circuits.len() { t!("irs-header-down", count = circuits.len() - up) } else { String::new() }, |ui, here| {
        if here.button(ui, "irs.circuit.put", &t!("irs-add-circuit")) {
            st.edit = Some(Edit::new());
        }
    });
    widgets::page(ui, |ui| {
        if !started {
            widgets::card(ui, "", |ui| widgets::hint(ui, &t!("irs-off-hint")));
        }
        widgets::card(ui, &t!("irs-circuits"), |ui| {
            let mut rows: Vec<&Circuit> = circuits.iter().collect();
            st.sort.apply(&mut rows, |c, col| match col {
                0 => kit::SortKey::Number(c.id as f64),
                1 => kit::text_key(&c.description),
                2 => kit::text_key(&c.kind),
                3 => kit::text_key(&c.status.text()),
                4 => kit::SortKey::Number((c.statistics.packets_sent + c.statistics.packets_received) as f64),
                _ => kit::SortKey::Number(c.statistics.packets_rejected as f64),
            });
            if rows.is_empty() {
                widgets::hint(ui, &t!("irs-no-circuits"));
                return;
            }
            let selected = rows.iter().position(|c| Some(c.id) == st.selected);
            let headers = [t!("irs-col-number"), t!("irs-col-circuit"), t!("irs-col-kind"), t!("irs-col-state"), t!("irs-col-packets"), t!("irs-col-rejected"), t!("irs-col-line")];
            let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
            let clicked = kit::table(ui, "circuits", &headers, Some(&mut st.sort), rows.len(), selected, 240., |r, col, ui| {
                let Some(c) = rows.get(r) else { return };
                match col {
                    0 => drop(ui.label(c.id.to_string())),
                    1 => drop(ui.label(&c.description)),
                    2 => drop(ui.label(if c.autostart { t!("irs-kind-starts-itself", kind = kind_label(&c.kind)) } else { kind_label(&c.kind) })),
                    3 => {
                        let lamp = match c.status {
                            CircuitState::Up { .. } => Some(style::ok(ui.visuals())),
                            CircuitState::Acquired => Some(style::amber(ui.visuals())),
                            CircuitState::Stopped => None,
                        };
                        kit::state(ui, lamp, &c.status.text());
                    }
                    4 => drop(ui.label(t!("irs-packets", sent = kit::count(c.statistics.packets_sent as f64), received = kit::count(c.statistics.packets_received as f64)))),
                    5 => drop(ui.label(kit::count(c.statistics.packets_rejected as f64))),
                    _ => drop(ui.label(if c.kind == "Auto-dialed" { c.phones.iter().map(|p| p.number.clone()).collect::<Vec<_>>().join(", ") } else { c.line.clone() })),
                }
            });
            if let Some(c) = clicked.and_then(|r| rows.get(r)) {
                st.selected = Some(c.id);
            }
            if let Some(c) = circuits.iter().find(|c| Some(c.id) == st.selected) {
                ui.horizontal(|ui| {
                    let stopped = c.status == CircuitState::Stopped;
                    if stopped {
                        if here.button(ui, "irs.circuit.start", &t!("irs-start")) {
                            here.change(t!("irs-started-circuit", name = c.description), "irs.circuit.start", json!({"id": c.id}));
                        }
                    } else if here.button(ui, "irs.circuit.stop", &t!("irs-stop")) {
                        here.change(t!("irs-stopped-circuit", name = c.description), "irs.circuit.stop", json!({"id": c.id}));
                    }
                    if ui.add_enabled(stopped && here.may("irs.circuit.put"), egui::Button::new(t!("irs-edit-circuit"))).on_disabled_hover_text(t!("irs-stop-first")).clicked() {
                        st.edit = Some(Edit::of(c));
                    }
                    if ui.add_enabled(stopped && here.may("irs.circuit.delete"), widgets::primary_button(ui, &t!("irs-delete-button"), true)).on_disabled_hover_text(t!("irs-stop-first")).clicked() {
                        here.confirm(&t!("irs-delete-circuit-title"), t!("irs-delete-circuit-text", id = c.id, name = c.description), &t!("irs-delete-button"), true, t!("irs-deleted-circuit", name = c.description), vec![("irs.circuit.delete", json!({"id": c.id}))]);
                    }
                    let s = c.statistics;
                    widgets::quiet(ui, RichText::new(t!("irs-circuit-traffic", sent = kit::bytes(s.bytes_sent as f64), received = kit::bytes(s.bytes_received as f64), connections = s.connections, unanswered = s.no_answer)).small());
                });
            }
        });
        kit::split(ui, 0.5, |ui, side| match side {
            kit::Side::Left => widgets::card(ui, &t!("irs-routing-table"), |ui| {
                if routes.is_empty() {
                    widgets::hint(ui, &t!("irs-no-routes"));
                    return;
                }
                let headers = [t!("irs-col-network"), t!("irs-col-hops"), t!("irs-col-through")];
                let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
                kit::table(ui, "routes", &headers, None, routes.len(), None, 240., |r, c, ui| {
                    let Some(x) = routes.get(r) else { return };
                    match c {
                        0 => drop(ui.label(t!("irs-network-number", number = kit::xerox_number(u64::from(x.network)), octal = format!("{:o}", x.network)))),
                        1 => drop(ui.label(x.hops.to_string())),
                        _ => drop(ui.label(circuits.iter().find(|c| c.id == x.circuit).map_or_else(|| x.circuit.to_string(), |c| c.description.clone()))),
                    }
                });
            }),
            kit::Side::Right => widgets::card(ui, &t!("irs-topology"), |ui| topology(ui, here.snap.info.network_number, &circuits, &routes)),
        });
        let since = crate::fleet::now_unix() - 3600;
        widgets::card(ui, &t!("irs-packets-per-second"), |ui| {
            let series = here.conn.history(|h| h.rate("irs.packets", since));
            let name = t!("irs-graph-packets");
            kit::graph(ui, 80., &[(name.as_str(), series)], &|v| format!("{v:.1}"));
        });
    });
    editor(ui.ctx(), here, st);
}

/// This network in the middle, each circuit's far network around it,
/// and the networks behind those further out.
fn topology(ui: &mut egui::Ui, here_net: u64, circuits: &[Circuit], routes: &[crate::model::Route]) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 220.), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let v = ui.visuals();
    let c = rect.center();
    let node = |at: egui::Pos2, text: &str, lit: Option<egui::Color32>| {
        let galley = p.layout_no_wrap(text.to_string(), egui::FontId::proportional(11.), v.text_color());
        let r = egui::Rect::from_center_size(at, galley.size() + egui::vec2(16., 10.));
        p.rect(r, 6., style::field_fill(v), egui::Stroke::new(1., lit.unwrap_or(style::field_stroke(v).color)), egui::StrokeKind::Inside);
        p.galley(r.center() - galley.size() / 2., galley, v.text_color());
    };
    let n = circuits.len().max(1) as f32;
    let radius = (rect.height() / 2. - 24.).min(rect.width() / 3.);
    for (i, ci) in circuits.iter().enumerate() {
        let a = std::f32::consts::TAU * i as f32 / n - std::f32::consts::FRAC_PI_2;
        let at = c + egui::vec2(a.cos() * radius * 1.4, a.sin() * radius);
        let (lit, label) = match &ci.status {
            CircuitState::Up { router, network, .. } => (Some(style::ok(v)), t!("irs-topology-up", router = router, network = *network)),
            CircuitState::Acquired => (Some(style::amber(v)), t!("irs-topology-waiting", name = ci.description)),
            CircuitState::Stopped => (None, t!("irs-topology-stopped", name = ci.description)),
        };
        let stroke = egui::Stroke::new(if lit.is_some() { 2. } else { 1. }, lit.unwrap_or(style::hairline(v).color));
        p.line_segment([c, at], stroke);
        let far: Vec<u32> = routes.iter().filter(|r| r.circuit == ci.id && r.hops > 1).map(|r| r.network).collect();
        if !far.is_empty() {
            let out = c + egui::vec2(a.cos() * radius * 2.1, a.sin() * radius * 1.35);
            p.line_segment([at, out], egui::Stroke::new(1., style::hairline(v).color));
            node(out, &t!("irs-topology-more", count = far.len()), None);
        }
        node(at, &label, lit);
    }
    node(c, &t!("irs-topology-here", network = here_net), Some(style::accent(v)));
    if circuits.is_empty() {
        p.text(c + egui::vec2(0., 40.), egui::Align2::CENTER_CENTER, t!("irs-topology-none"), egui::FontId::proportional(11.), style::secondary(v));
    }
}

/// A setting picked from `list`, each shown by its label.
fn choice(ui: &mut egui::Ui, id: &str, value: &mut String, list: &[&str], label: fn(&str) -> String) {
    egui::ComboBox::from_id_salt(id).selected_text(label(value)).width(220.).show_ui(ui, |ui| {
        for x in list {
            ui.selectable_value(value, (*x).to_string(), label(x));
        }
    });
}

fn editor(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(e) = &mut st.edit else { return };
    let mut open = true;
    let mut close = false;
    let title = if e.id.is_some() { t!("irs-edit-circuit-title") } else { t!("irs-add-circuit-title") };
    widgets::dialog(&title, &mut open).default_width(460.).show(ctx, |ui| {
        widgets::form(ui, "circuit", |ui| {
            widgets::row(ui, &t!("irs-row-description"), |ui| ui.add(widgets::text_edit(&mut e.description).desired_width(260.)));
            widgets::row(ui, &t!("irs-row-kind"), |ui| choice(ui, "kind", &mut e.kind, KINDS, kind_label));
            widgets::row(ui, &t!("irs-row-speed"), |ui| choice(ui, "cspeed", &mut e.speed, SPEEDS, speed_label));
            widgets::row(ui, "", |ui| {
                ui.checkbox(&mut e.autostart, t!("irs-autostart"));
                ui.checkbox(&mut e.full_duplex, t!("irs-full-duplex"))
            });
            if e.kind == "Auto-dialed" {
                widgets::row(ui, &t!("irs-row-phones"), |ui| ui.add(widgets::text_edit(&mut e.phones).hint_text(t!("irs-phones-hint")).desired_width(260.)));
            } else {
                widgets::row(ui, &t!("irs-row-line"), |ui| ui.add(widgets::text_edit(&mut e.line).hint_text(t!("irs-line-hint")).desired_width(260.)));
            }
            widgets::row(ui, &t!("irs-row-clusternet"), |ui| {
                ui.add(egui::DragValue::new(&mut e.clusternet).range(0..=u32::MAX));
                widgets::quiet(ui, t!("irs-clusternet-zero"))
            });
        });
        ui.add_space(8.);
        match widgets::dialog_buttons(ui, &t!("irs-save-button"), !e.description.trim().is_empty(), false) {
            Some(true) => {
                let phones: Vec<_> = e.phones.split(',').map(str::trim).filter(|s| !s.is_empty()).map(|n| json!({"number": n, "description": ""})).collect();
                let mut c = json!({"description": e.description.trim(), "kind": e.kind, "autostart": e.autostart, "speed": e.speed, "fullDuplex": e.full_duplex, "line": e.line.trim(), "phones": phones, "clusternet": if e.clusternet == 0 { serde_json::Value::Null } else { json!(e.clusternet) }});
                if let (Some(id), Some(o)) = (e.id, c.as_object_mut()) {
                    o.insert("id".into(), json!(id));
                }
                here.change(t!("irs-saved-circuit", name = e.description.trim()), "irs.circuit.put", json!({"circuit": c}));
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
