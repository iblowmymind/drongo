//! The Internetwork Routing Service: the circuits to other servers with
//! the chosen one's settings, and the networks reached through them.

use super::super::grid::{Col, Grid};
use super::super::kit::{self, Here, Sort};
use super::super::{frame, network_number, style, widgets};
use super::services::Health;
use crate::model::{Circuit, CircuitState, Route, RunState};
use eframe::egui;
use serde_json::{json, Value};

const AUTO_DIALED: &str = "Auto-dialed";
const KINDS: &[&str] = &[AUTO_DIALED, "Manually dialed", "Dedicated"];
const SPEEDS: &[&str] = &["1200 bps", "2400 bps", "3600 bps", "4800 bps", "7200 bps", "9600 bps", "19200 bps", "28800 bps", "38400 bps", "48000 bps", "56000 bps"];

// Kinds and speeds are sent to the server as they are; only their
// labels are shown.

/// A circuit kind's label.
fn kind_label(kind: &str) -> String {
    match kind {
        "Auto-dialed" => t!("internetwork-routing-kind-auto-dialed"),
        "Manually dialed" => t!("internetwork-routing-kind-manually-dialed"),
        "Dedicated" => t!("internetwork-routing-kind-dedicated"),
        other => other.to_string(),
    }
}

/// A line speed's label ("9600 bps").
fn speed_label(speed: &str) -> String {
    speed.strip_suffix(" bps").map_or_else(|| speed.to_string(), |rate| t!("internetwork-routing-speed-bps", rate = rate))
}

/// A circuit's settings as edited; a new one's start empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Edit {
    id: Option<i64>,
    description: String,
    kind: String,
    autostart: bool,
    speed: String,
    full_duplex: bool,
    line: String,
    phones: String,
    /// Empty for none.
    clusternet: String,
}

impl Edit {
    fn of(c: &Circuit) -> Edit {
        Edit {
            id: Some(c.id),
            description: c.description.clone(),
            kind: c.kind.clone(),
            autostart: c.autostart,
            speed: c.speed.clone(),
            full_duplex: c.full_duplex,
            line: c.line.clone(),
            phones: c.phones.iter().map(|p| p.number.as_str()).collect::<Vec<_>>().join(", "),
            clusternet: c.clusternet.map(|n| kit::xerox_number(u64::from(n))).unwrap_or_default(),
        }
    }

    /// The clusternet's number, which an auto-dialed circuit has no part
    /// in; None when it is no number.
    fn clusternet(&self) -> Option<Option<u32>> {
        match self.clusternet.trim() {
            _ if self.kind == AUTO_DIALED => Some(None),
            "" => Some(None),
            text => network_number::read(text).ok().map(Some),
        }
    }

    /// Everything the server needs is given.
    fn complete(&self) -> bool {
        let line = if self.kind == AUTO_DIALED { &self.phones } else { &self.line };
        [&self.description, &self.kind, &self.speed, line].iter().all(|x| !x.trim().is_empty()) && self.clusternet().is_some()
    }

    fn json(&self) -> Value {
        let phones: Vec<_> = self.phones.split(',').map(str::trim).filter(|s| !s.is_empty()).map(|n| json!({"number": n, "description": ""})).collect();
        let mut c = json!({
            "description": self.description.trim(), "kind": self.kind, "autostart": self.autostart, "speed": self.speed,
            "fullDuplex": self.full_duplex, "line": self.line.trim(), "phones": phones, "clusternet": self.clusternet().flatten(),
        });
        if let (Some(id), Some(o)) = (self.id, c.as_object_mut()) {
            o.insert("id".into(), json!(id));
        }
        c
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Circuits,
    Routes,
}

#[derive(Default)]
pub struct State {
    tab: Tab,
    sort: Sort,
    route_sort: Sort,
    selected: Option<i64>,
    edit: kit::Draft<Edit>,
    adding: Option<Edit>,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    super::services::title(ui, here, "IRS", &t!("internetwork-routing-title"), |ui, here| {
        if here.button(ui, "irs.circuit.put", &t!("internetwork-routing-add-circuit")) {
            st.adding = Some(Edit::default());
        }
    });
    let Some(circuits) = here.snap.circuits.clone() else {
        frame::padded(ui, |ui| kit::unavailable(ui, here.allowed("irs.circuits")));
        return;
    };
    let routes = here.snap.routes.clone().unwrap_or_default();
    let up = circuits.iter().filter(|c| matches!(c.status, CircuitState::Up { .. })).count();
    here.status.push(t!("internetwork-routing-status-circuits", count = circuits.len(), up = up));
    here.status.push(t!("internetwork-routing-status-networks", count = routes.len()));
    frame::tabs(ui, &[frame::Tab::new(Tab::Circuits, t!("internetwork-routing-circuits")).count(circuits.len()), frame::Tab::new(Tab::Routes, t!("internetwork-routing-routes")).count(routes.len())], &mut st.tab);
    match st.tab {
        Tab::Circuits => circuit_list(ui, here, st, &circuits),
        Tab::Routes => route_list(ui, st, &circuits, &routes),
    }
    add_dialog(ui.ctx(), here, st);
}

/// A circuit's state: up, waiting for the other end, or stopped.
fn state_cell(ui: &mut egui::Ui, s: &CircuitState) {
    match s {
        CircuitState::Up { .. } => kit::state(ui, Some(style::ok(ui.visuals())), &t!("internetwork-routing-state-up")),
        CircuitState::Acquired => kit::state(ui, Some(style::amber(ui.visuals())), &t!("internetwork-routing-state-waiting")),
        CircuitState::Stopped => Health::Stopped.show(ui),
    }
}

/// The router at a circuit's other end and its network, while it is up.
fn far_end(c: &Circuit) -> Option<(&str, u32)> {
    match &c.status {
        CircuitState::Up { router, network, .. } => Some((router, *network)),
        CircuitState::Acquired | CircuitState::Stopped => None,
    }
}

fn circuit_list(ui: &mut egui::Ui, here: &mut Here, st: &mut State, circuits: &[Circuit]) {
    let mut rows: Vec<&Circuit> = circuits.iter().collect();
    st.sort.apply(&mut rows, |c, col| match col {
        // What needs a look first.
        0 => kit::SortKey::Number(match c.status {
            CircuitState::Acquired => 0.,
            CircuitState::Stopped => 1.,
            CircuitState::Up { .. } => 2.,
        }),
        1 => kit::text_key(&c.description),
        2 => kit::text_key(&c.kind),
        3 => kit::SortKey::Number(c.speed.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0.)),
        4 => kit::text_key(far_end(c).map_or("", |f| f.0)),
        5 => kit::SortKey::Number(far_end(c).map_or(0., |f| f64::from(f.1))),
        6 => kit::SortKey::Number(c.statistics.packets_sent as f64),
        7 => kit::SortKey::Number(c.statistics.packets_received as f64),
        8 => kit::SortKey::Number(c.statistics.packets_rejected as f64),
        _ => kit::SortKey::Number(c.statistics.no_answer as f64),
    });
    if st.selected.is_none_or(|id| !circuits.iter().any(|c| c.id == id)) {
        st.selected = rows.first().map(|c| c.id);
    }
    let selected = rows.iter().position(|c| Some(c.id) == st.selected);
    let chosen = selected.and_then(|i| rows.get(i)).copied();
    let started = here.snap.service("IRS").is_some_and(|s| s.state == RunState::Started);
    frame::bar(ui, |ui| toolbar(ui, here, chosen, started));
    if let Some(c) = chosen {
        frame::pane(ui, frame::At::Bottom, "circuit", 270., |ui| circuit_pane(ui, here, st, c));
    }
    let columns = [
        Col::new(t!("internetwork-routing-col-state"), 88.),
        Col::rest(t!("internetwork-routing-col-circuit")),
        Col::new(t!("internetwork-routing-col-kind"), 116.),
        Col::new(t!("internetwork-routing-col-speed"), 90.),
        Col::new(t!("internetwork-routing-col-router"), 130.),
        Col::new(t!("internetwork-routing-col-network"), 84.).right(),
        Col::new(t!("internetwork-routing-col-sent"), 74.).right(),
        Col::new(t!("internetwork-routing-col-received"), 78.).right(),
        Col::new(t!("internetwork-routing-col-rejected"), 76.).right(),
        Col::new(t!("internetwork-routing-col-unanswered"), 90.).right(),
    ];
    let clicked = Grid::new("circuits", &columns).sort(&mut st.sort).selected(selected).show(ui, rows.len(), |r, col, ui| {
        let Some(c) = rows.get(r) else { return };
        let s = c.statistics;
        match col {
            0 => state_cell(ui, &c.status),
            1 => drop(ui.label(widgets::strong(ui, &c.description)).on_hover_text(&c.description)),
            2 => drop(ui.label(kind_label(&c.kind))),
            3 => drop(ui.label(speed_label(&c.speed))),
            4 => drop(ui.label(far_end(c).map_or("", |f| f.0)).on_hover_text(far_end(c).map_or("", |f| f.0))),
            5 => drop(ui.label(far_end(c).map(|f| kit::xerox_number(u64::from(f.1))).unwrap_or_default())),
            6 => drop(ui.label(kit::count(s.packets_sent as f64)).on_hover_text(kit::bytes(s.bytes_sent as f64))),
            7 => drop(ui.label(kit::count(s.packets_received as f64)).on_hover_text(kit::bytes(s.bytes_received as f64))),
            8 if s.packets_rejected > 0 => drop(ui.label(widgets::strong(ui, kit::count(s.packets_rejected as f64)).color(style::error(ui.visuals())))),
            8 => drop(ui.label("0")),
            _ => drop(ui.label(kit::count(s.no_answer as f64))),
        }
    });
    if let Some(c) = clicked.row.and_then(|r| rows.get(r)) {
        st.selected = Some(c.id);
    }
}

fn toolbar(ui: &mut egui::Ui, here: &mut Here, chosen: Option<&Circuit>, started: bool) {
    let stopped = chosen.map(|c| c.status == CircuitState::Stopped);
    let start = here.button_when(ui, started && stopped == Some(true), "irs.circuit.start", &t!("internetwork-routing-start"));
    let stop = here.button_when(ui, stopped == Some(false), "irs.circuit.stop", &t!("internetwork-routing-stop"));
    let delete = here.button_when(ui, stopped == Some(true), "irs.circuit.delete", &t!("internetwork-routing-delete-ask"));
    let Some(c) = chosen else { return };
    if start {
        here.change(t!("internetwork-routing-started-circuit", name = c.description), "irs.circuit.start", json!({"id": c.id}));
    }
    if stop {
        here.change(t!("internetwork-routing-stopped-circuit", name = c.description), "irs.circuit.stop", json!({"id": c.id}));
    }
    if delete {
        here.confirm(&t!("internetwork-routing-delete-circuit-title"), t!("internetwork-routing-delete-circuit-text", name = c.description), &t!("internetwork-routing-delete-button"), true, t!("internetwork-routing-deleted-circuit", name = c.description), vec![("irs.circuit.delete", json!({"id": c.id}))]);
    }
}

fn put(here: &mut Here, e: &Edit) {
    here.change(t!("internetwork-routing-saved-circuit", name = e.description.trim()), "irs.circuit.put", json!({"circuit": e.json()}));
}

/// The chosen circuit's settings, beside what is routed.
fn circuit_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, c: &Circuit) {
    st.edit.follow(&c.id.to_string(), Edit::of(c));
    let stopped = c.status == CircuitState::Stopped;
    let may = stopped && here.may("irs.circuit.put");
    let save = frame::band(ui, &c.description, |ui| {
        frame::right(ui, |ui| {
            let complete = st.edit.now.complete();
            let save = st.edit.buttons(ui, may && complete);
            if !stopped {
                widgets::quiet(ui, t!("internetwork-routing-stop-to-change"));
            }
            save
        })
    });
    if save {
        put(here, &st.edit.now);
    }
    let room = (ui.available_width() * 0.6).max(420.);
    frame::pane(ui, frame::At::Left, "circuit-form", room, |ui| {
        egui::ScrollArea::vertical().id_salt("circuit-form").auto_shrink([false, false]).show(ui, |ui| {
            frame::padded(ui, |ui| {
                ui.add_enabled_ui(may, |ui| form(ui, "circuit", &mut st.edit.now));
            });
        });
    });
    let since = crate::fleet::now_unix() - 3600;
    frame::padded(ui, |ui| super::trends::routed(ui, here.conn, since));
}

fn form(ui: &mut egui::Ui, id: &str, e: &mut Edit) {
    const WIDE: f32 = 280.;
    widgets::form(ui, id, |ui| {
        widgets::row(ui, &t!("internetwork-routing-row-description"), |ui| ui.add(widgets::text_edit(&mut e.description).desired_width(WIDE)));
        widgets::row(ui, &t!("internetwork-routing-row-kind"), |ui| frame::setting(ui, &format!("{id}-kind"), WIDE, &mut e.kind, KINDS, kind_label));
        widgets::row(ui, &t!("internetwork-routing-row-speed"), |ui| frame::setting(ui, &format!("{id}-speed"), WIDE, &mut e.speed, SPEEDS, speed_label));
        if e.kind == AUTO_DIALED {
            widgets::row(ui, &t!("internetwork-routing-row-phones"), |ui| ui.add(widgets::text_edit(&mut e.phones).hint_text(t!("internetwork-routing-phones-hint")).desired_width(WIDE)));
        } else {
            widgets::row(ui, &t!("internetwork-routing-row-line"), |ui| ui.add(widgets::text_edit(&mut e.line).hint_text(t!("internetwork-routing-line-hint")).desired_width(WIDE)));
            widgets::row(ui, &t!("internetwork-routing-row-clusternet"), |ui| network_number::field(ui, &mut e.clusternet, |t| t.desired_width(WIDE)));
        }
        widgets::row(ui, &t!("internetwork-routing-row-options"), |ui| {
            ui.checkbox(&mut e.autostart, t!("internetwork-routing-autostart"));
            ui.checkbox(&mut e.full_duplex, t!("internetwork-routing-full-duplex"))
        });
    });
}

fn route_list(ui: &mut egui::Ui, st: &mut State, circuits: &[Circuit], routes: &[Route]) {
    let through = |r: &Route| circuits.iter().find(|c| c.id == r.circuit);
    let circuit = |r: &Route| through(r).map_or_else(|| r.circuit.to_string(), |c| c.description.clone());
    let router = |r: &Route| through(r).and_then(far_end).map_or_else(String::new, |f| f.0.to_string());
    let mut rows: Vec<&Route> = routes.iter().collect();
    st.route_sort.apply(&mut rows, |r, col| match col {
        0 => kit::SortKey::Number(f64::from(r.network)),
        1 => kit::SortKey::Number(f64::from(r.hops)),
        2 => kit::text_key(&circuit(r)),
        _ => kit::text_key(&router(r)),
    });
    let columns = [Col::new(t!("internetwork-routing-col-network"), 120.).right(), Col::new(t!("internetwork-routing-col-hops"), 70.).right(), Col::new(t!("internetwork-routing-col-circuit"), 260.), Col::rest(t!("internetwork-routing-col-router"))];
    Grid::new("routes", &columns).sort(&mut st.route_sort).show(ui, rows.len(), |r, col, ui| {
        let Some(x) = rows.get(r) else { return };
        match col {
            0 => drop(ui.label(widgets::strong(ui, kit::xerox_number(u64::from(x.network))))),
            1 => drop(ui.label(x.hops.to_string())),
            2 => drop(ui.label(circuit(x))),
            _ => drop(ui.label(router(x))),
        }
    });
}

fn add_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(e) = &mut st.adding else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("internetwork-routing-add-circuit-title"), &mut open).default_width(460.).show(ctx, |ui| {
        form(ui, "new-circuit", e);
        ui.add_space(8.);
        match widgets::dialog_buttons(ui, &t!("internetwork-routing-add-button"), e.complete(), false) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circuit_needs_a_line_or_the_numbers_to_call_as_its_kind_has_it() {
        let mut e = Edit { description: "Stamford".into(), kind: AUTO_DIALED.into(), speed: "9600 bps".into(), line: "stamford:4101".into(), ..Edit::default() };
        assert!(!e.complete(), "an auto-dialed circuit needs numbers to call");
        e.phones = "stamford:4101, stamford:4102".into();
        assert!(e.complete());
        assert_eq!(e.json()["phones"][1]["number"], "stamford:4102");
        e.clusternet = "15-000".into();
        assert_eq!(e.json()["clusternet"], Value::Null, "an auto-dialed circuit leads to a router, never to a workstation");
        e.kind = "Manually dialed".into();
        assert_eq!(e.json()["clusternet"], 15_000);
        e.clusternet = "0-000".into();
        assert!(!e.complete());
        e.clusternet = String::new();
        assert_eq!(e.json()["clusternet"], Value::Null);
    }
}
