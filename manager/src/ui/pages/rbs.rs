//! The Remote Batch Service: its RS-232-C port, the partner it runs with
//! and how received data is taken, its communication partners and its
//! statistics.  Partners are added and changed in the Executive (Add
//! Partner asks some twenty-five questions).

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::widgets;
use crate::fleet::Allowed;
use crate::model::{Interpretation, RbsPartner, RbsPort, RbsStatistics, RbsStatus, RunState};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::time::Duration;

const SPEEDS: &[&str] = &["1200 bps", "2400 bps", "3600 bps", "4800 bps", "7200 bps", "9600 bps"];
const INTERPRETATIONS: &[&str] = &["dp", "wp", "xns", "uninterpreted"];

/// How often the page asks again.
const FRESH: Duration = Duration::from_secs(5);

/// A button for a change the service makes only while started: off, and
/// saying why on hover, when the token may not or the service is stopped.
pub(super) fn gated(ui: &mut egui::Ui, here: &Here, method: &str, text: &str, started: bool) -> bool {
    let allowed = here.allowed(method);
    let r = ui.add_enabled(allowed == Allowed::Yes && started, egui::Button::new(text));
    let why = kit::why_not(allowed).or_else(|| (!started).then(|| t!("rbs-start-first")));
    match why {
        Some(w) => r.on_disabled_hover_text(w).clicked(),
        None => r.clicked(),
    }
}

/// A part of the page the token may not read, or the server lacks.
pub(super) fn missing(ui: &mut egui::Ui, here: &Here, method: &str) -> bool {
    match kit::why_not(here.allowed(method)) {
        Some(why) => {
            widgets::hint(ui, &why);
            true
        }
        None => false,
    }
}

/// Text the server wrote (a report or a log), in a well, scrolled.
pub(super) fn report(ui: &mut egui::Ui, id: &str, text: &str, height: f32) {
    widgets::list_well(ui, |ui| {
        egui::ScrollArea::vertical().id_salt(id).max_height(height).auto_shrink([false, true]).show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(text).monospace()).selectable(true).wrap());
        });
    });
}

/// Two cards side by side, as tall as the taller one needed last frame
/// so their bottoms line up; `card(ui, side)` fills each.
pub(super) fn level_cards(ui: &mut egui::Ui, id: &str, titles: [&str; 2], mut card: impl FnMut(&mut egui::Ui, kit::Side)) {
    let row = ui.make_persistent_id(id);
    let height = ui.ctx().data(|d| d.get_temp::<f32>(row)).unwrap_or(0.);
    let [left, right] = titles;
    let mut needed = 0_f32;
    kit::split(ui, 0.5, |ui, side| {
        let title = match side {
            kit::Side::Left => left,
            kit::Side::Right => right,
        };
        let ((), n) = widgets::card_at_least(ui, title, height, |ui| card(ui, side));
        needed = needed.max(n);
    });
    if (needed - height).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(row, needed));
        ui.ctx().request_repaint();
    }
}

/// A choice from `list`, each shown by its label.
pub(super) fn choice(ui: &mut egui::Ui, id: &str, value: &mut String, list: &[&str], label: fn(&str) -> String) {
    egui::ComboBox::from_id_salt(id).selected_text(label(value)).width(220.).show_ui(ui, |ui| {
        for x in list {
            ui.selectable_value(value, (*x).to_string(), label(x));
        }
    });
}

/// A line speed's label ("9600 bps").
pub(super) fn speed_label(speed: &str) -> String {
    speed.strip_suffix(" bps").map_or_else(|| speed.to_string(), |rate| t!("rbs-speed-bps", rate = rate))
}

/// `full` or `half` duplex.
pub(super) fn duplex_label(d: &str) -> String {
    match d {
        "half" => t!("rbs-duplex-half"),
        "full" => t!("rbs-duplex-full"),
        other => other.to_string(),
    }
}

fn interp_label(i: &str) -> String {
    match i {
        "dp" => t!("rbs-interp-dp"),
        "wp" => t!("rbs-interp-wp"),
        "xns" => t!("rbs-interp-xns"),
        "uninterpreted" => t!("rbs-interp-uninterpreted"),
        other => other.to_string(),
    }
}

fn usage_label(u: &str) -> String {
    match u {
        "dedicated" => t!("rbs-usage-dedicated"),
        "automatic dialing" => t!("rbs-usage-automatic-dialing"),
        "manual dialing" => t!("rbs-usage-manual-dialing"),
        "answer only" => t!("rbs-usage-answer-only"),
        other => other.to_string(),
    }
}

fn peer_label(p: &str) -> String {
    match p {
        "mainframe" => t!("rbs-peer-mainframe"),
        "word processor" => t!("rbs-peer-word-processor"),
        other => other.to_string(),
    }
}

fn station_label(s: &str) -> String {
    match s {
        "primary" => t!("rbs-station-primary"),
        "secondary" => t!("rbs-station-secondary"),
        other => other.to_string(),
    }
}

fn yes_no(b: bool) -> String {
    if b {
        t!("rbs-yes")
    } else {
        t!("rbs-no")
    }
}

/// A file type: `text`, `unspecified` or a number.
fn file_type_label(v: &Value) -> String {
    match v {
        Value::String(t) if t == "text" => t!("rbs-file-type-text"),
        Value::String(t) if t == "unspecified" => t!("rbs-file-type-unspecified"),
        Value::Number(n) => n.to_string(),
        other @ (Value::Null | Value::Bool(_) | Value::String(_) | Value::Array(_) | Value::Object(_)) => other.to_string(),
    }
}

/// An interpretation's rows in a form.
fn interpretation_rows(ui: &mut egui::Ui, i: &Interpretation) {
    widgets::row(ui, &t!("rbs-row-received"), |ui| ui.label(interp_label(&i.default)));
    if i.default == "uninterpreted" {
        widgets::row(ui, &t!("rbs-row-file-type"), |ui| ui.label(file_type_label(&i.file_type)));
    }
    if let Some(d) = &i.dcn {
        widgets::row(ui, &t!("rbs-row-print"), |ui| ui.label(interp_label(&d.print)));
        widgets::row(ui, &t!("rbs-row-punch"), |ui| ui.label(interp_label(&d.punch)));
    }
    widgets::row(ui, &t!("rbs-row-etx"), |ui| ui.label(yes_no(i.etx)));
}

#[derive(Clone)]
struct PortEdit {
    adding: bool,
    name: String,
    description: String,
    duplex: String,
    speed: String,
    autodialer: bool,
    autostart: bool,
    address: String,
}

impl PortEdit {
    fn of(p: Option<&RbsPort>) -> PortEdit {
        match p {
            Some(p) => PortEdit { adding: false, name: p.name.clone(), description: p.description.clone(), duplex: p.duplex.clone(), speed: p.speed.clone(), autodialer: p.autodialer, autostart: p.autostart, address: p.address.clone() },
            None => PortEdit { adding: true, name: String::new(), description: String::new(), duplex: "full".into(), speed: "9600 bps".into(), autodialer: false, autostart: true, address: String::new() },
        }
    }
}

#[derive(Clone)]
struct InterpEdit {
    default: String,
    /// `text`, `unspecified` or `number`.
    file_type: String,
    number: u32,
    dcn: bool,
    print: String,
    punch: String,
    etx: bool,
}

impl InterpEdit {
    fn of(i: Option<&Interpretation>) -> InterpEdit {
        let i = i.cloned().unwrap_or_else(|| Interpretation { default: "dp".into(), ..Interpretation::default() });
        let (file_type, number) = match &i.file_type {
            Value::Number(n) => ("number".to_string(), n.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0)),
            Value::String(t) if t == "text" => ("text".to_string(), 0),
            Value::Null | Value::Bool(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => ("unspecified".to_string(), 0),
        };
        let (print, punch) = i.dcn.as_ref().map_or_else(|| ("dp".to_string(), "dp".to_string()), |d| (d.print.clone(), d.punch.clone()));
        InterpEdit { default: i.default, file_type, number, dcn: i.dcn.is_some(), print, punch, etx: i.etx }
    }
}

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    Port(PortEdit),
    Interpretation(InterpEdit),
}

#[derive(Default)]
pub struct State {
    status: Fetch<RbsStatus>,
    partners: Fetch<Vec<RbsPartner>>,
    stats: Fetch<RbsStatistics>,
    since_reset: bool,
    sort: Sort,
    selected: Option<String>,
    dialog: Dialog,
}

impl State {
    /// Ask for everything again (after a change, which the server answers
    /// first).
    fn reload(&mut self, here: &mut Here) {
        self.status.request(here.conn, "rbs.status", json!({}));
        self.partners.request(here.conn, "rbs.partners", json!({}));
        self.stats.request(here.conn, "rbs.statistics", json!({"sinceReset": self.since_reset}));
    }
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let started = here.snap.service("RBS").is_some_and(|s| s.state == RunState::Started);
    if !here.may("rbs.status") {
        super::services::header(ui, here, "RBS", &t!("rbs-title"), "", |_, _| {});
        missing(ui, here, "rbs.status");
        return;
    }
    st.status.keep_fresh(here.conn, "rbs.status", json!({}), FRESH);
    st.partners.keep_fresh(here.conn, "rbs.partners", json!({}), FRESH);
    st.stats.keep_fresh(here.conn, "rbs.statistics", json!({"sinceReset": st.since_reset}), FRESH);
    let status = st.status.ok().cloned();
    let note = match status.as_ref().and_then(|s| s.current.clone()) {
        Some(p) => t!("rbs-header-partner", name = p),
        None if started => t!("rbs-header-idle"),
        None => String::new(),
    };
    super::services::header(ui, here, "RBS", &t!("rbs-title"), &note, |_, _| {});
    widgets::page(ui, |ui| {
        let Some(status) = status.clone().or_else(|| st.status.show(ui).cloned()) else { return };
        if let Some(s) = st.stats.ok() {
            let tiles = [
                (t!("rbs-tile-sent"), s.count("jobsSent")),
                (t!("rbs-tile-received"), s.count("jobsReceived")),
                (t!("rbs-tile-aborted"), s.count("aborted")),
                (t!("rbs-tile-connections"), s.count("connections")),
            ];
            ui.columns(4, |c| {
                for (ui, (l, n)) in c.iter_mut().zip(tiles) {
                    kit::tile(ui, &l, &kit::count(n as f64), "", None);
                }
            });
            ui.add_space(8.);
        }
        level_cards(ui, "rbs-top", [&t!("rbs-port-title"), &t!("rbs-running-title")], |ui, side| match side {
            kit::Side::Left => port_card(ui, here, st, &status, started),
            kit::Side::Right => {
                widgets::form(ui, "rbs-running", |ui| {
                    widgets::row(ui, &t!("rbs-row-partner"), |ui| ui.label(status.current.clone().unwrap_or_else(|| t!("rbs-no-partner"))));
                    if let Some(i) = &status.interpretation {
                        interpretation_rows(ui, i);
                    }
                });
                ui.add_space(4.);
                if gated(ui, here, "rbs.interpretation.set", &t!("rbs-set-interpretation"), started && status.partners > 0) {
                    st.dialog = Dialog::Interpretation(InterpEdit::of(status.interpretation.as_ref()));
                }
            }
        });
        partners_card(ui, here, st, started);
        statistics_card(ui, here, st, started);
    });
    dialogs(ui.ctx(), here, st);
}

fn port_card(ui: &mut egui::Ui, here: &mut Here, st: &mut State, status: &RbsStatus, started: bool) {
    match &status.port {
        None => widgets::hint(ui, &t!("rbs-no-port")),
        Some(p) => {
            widgets::form(ui, "rbs-port", |ui| {
                widgets::row(ui, &t!("rbs-row-name"), |ui| ui.label(&p.name));
                if !p.description.is_empty() {
                    widgets::row(ui, &t!("rbs-row-description"), |ui| ui.label(&p.description));
                }
                widgets::row(ui, &t!("rbs-row-duplex"), |ui| ui.label(duplex_label(&p.duplex)));
                widgets::row(ui, &t!("rbs-row-speed"), |ui| ui.label(speed_label(&p.speed)));
                widgets::row(ui, &t!("rbs-row-autodialer"), |ui| ui.label(if p.autodialer { t!("rbs-autodialer-rs366") } else { t!("rbs-autodialer-none") }));
                widgets::row(ui, &t!("rbs-row-autostart"), |ui| ui.label(yes_no(p.autostart)));
                widgets::row(ui, &t!("rbs-row-address"), |ui| ui.label(&p.address));
            });
        }
    }
    ui.add_space(4.);
    ui.horizontal(|ui| {
        let text = if status.port.is_some() { t!("rbs-edit-port") } else { t!("rbs-add-port") };
        if gated(ui, here, "rbs.port.put", &text, started) {
            st.dialog = Dialog::Port(PortEdit::of(status.port.as_ref()));
        }
        if let Some(p) = &status.port {
            if gated(ui, here, "rbs.port.delete", &t!("rbs-delete-port"), started) {
                here.confirm(&t!("rbs-delete-port-title"), t!("rbs-delete-port-text", name = p.name), &t!("rbs-delete-button"), true, t!("rbs-deleted-port", name = p.name), vec![("rbs.port.delete", json!({}))]);
            }
        }
    });
}

fn partners_card(ui: &mut egui::Ui, here: &mut Here, st: &mut State, started: bool) {
    widgets::card(ui, &t!("rbs-partners-title"), |ui| {
        let Some(list) = st.partners.show(ui).cloned() else { return };
        if list.is_empty() {
            widgets::hint(ui, &t!("rbs-no-partners"));
            return;
        }
        let mut rows: Vec<&RbsPartner> = list.iter().collect();
        st.sort.apply(&mut rows, |p, c| match c {
            0 => kit::text_key(&p.name),
            1 => kit::text_key(&p.file_service),
            2 => kit::text_key(&p.device),
            3 => kit::text_key(&p.usage),
            _ => kit::SortKey::Number(f64::from(u8::from(p.default))),
        });
        let selected = rows.iter().position(|p| Some(&p.name) == st.selected.as_ref());
        let headers = [t!("rbs-col-partner"), t!("rbs-col-file-service"), t!("rbs-col-device"), t!("rbs-col-usage"), t!("rbs-col-default")];
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        let clicked = kit::table(ui, "rbs-partners", &headers, Some(&mut st.sort), rows.len(), selected, 200., |r, c, ui| {
            let Some(p) = rows.get(r) else { return };
            match c {
                0 => drop(ui.label(&p.name)),
                1 => drop(ui.label(&p.file_service)),
                2 => drop(ui.label(t!("rbs-device-with", device = p.device, peer = peer_label(&p.peer)))),
                3 => drop(ui.label(usage_label(&p.usage))),
                _ => drop(ui.label(if p.default { t!("rbs-default-mark") } else { String::new() })),
            }
        });
        if let Some(p) = clicked.and_then(|r| rows.get(r)) {
            st.selected = Some(p.name.clone());
        }
        let Some(p) = list.iter().find(|p| Some(&p.name) == st.selected.as_ref()) else { return };
        widgets::divider(ui, 8.);
        ui.horizontal(|ui| {
            widgets::title_label(ui, &p.name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if gated(ui, here, "rbs.partner.delete", &t!("rbs-delete-partner"), started) {
                    here.confirm(&t!("rbs-delete-partner-title"), t!("rbs-delete-partner-text", name = p.name), &t!("rbs-delete-button"), true, t!("rbs-deleted-partner", name = p.name), vec![("rbs.partner.delete", json!({"name": p.name}))]);
                }
            });
        });
        kit::split(ui, 0.5, |ui, side| match side {
            kit::Side::Left => widgets::form(ui, "rbs-partner-a", |ui| {
                if !p.description.is_empty() {
                    widgets::row(ui, &t!("rbs-row-description"), |ui| ui.label(&p.description));
                }
                widgets::row(ui, &t!("rbs-row-file-service"), |ui| ui.label(&p.file_service));
                widgets::row(ui, &t!("rbs-row-submission"), |ui| ui.label(t!("rbs-submission-every", drawer = p.submission, minutes = p.check)));
                widgets::row(ui, &t!("rbs-row-output"), |ui| ui.label(&p.output));
                widgets::row(ui, &t!("rbs-row-usage"), |ui| ui.label(usage_label(&p.usage)));
                if !p.phone.is_empty() {
                    widgets::row(ui, &t!("rbs-row-phone"), |ui| ui.label(&p.phone));
                }
                widgets::row(ui, &t!("rbs-row-hours"), |ui| ui.label(p.hours.as_ref().map_or_else(|| t!("rbs-all-hours"), |h| t!("rbs-hours", start = h.start, end = h.end))));
                if p.usage != "dedicated" {
                    widgets::row(ui, &t!("rbs-row-recreate"), |ui| ui.label(t!("rbs-recreate", jobs = p.recreate.jobs, minutes = p.recreate.minutes)));
                }
                if let Some(n) = p.inactivity {
                    widgets::row(ui, &t!("rbs-row-inactivity"), |ui| ui.label(t!("rbs-seconds", seconds = n)));
                }
                if let (Some(t), Some(u)) = (&p.terminal, &p.security) {
                    widgets::row(ui, &t!("rbs-row-terminal"), |ui| ui.label(t));
                    widgets::row(ui, &t!("rbs-row-security"), |ui| ui.label(u));
                }
                if p.modified > 0 {
                    widgets::row(ui, &t!("rbs-row-modified"), |ui| ui.label(kit::stamp(p.modified)));
                }
            }),
            kit::Side::Right => widgets::form(ui, "rbs-partner-b", |ui| {
                widgets::row(ui, &t!("rbs-row-device"), |ui| ui.label(t!("rbs-device-with", device = p.device, peer = peer_label(&p.peer))));
                widgets::row(ui, &t!("rbs-row-station"), |ui| ui.label(station_label(&p.station)));
                if let Some(s) = &p.spooler {
                    widgets::row(ui, &t!("rbs-row-spooler"), |ui| ui.label(s));
                }
                if let Some(b) = &p.bid {
                    widgets::row(ui, &t!("rbs-row-bid"), |ui| ui.label(b));
                }
                widgets::row(ui, &t!("rbs-row-block"), |ui| ui.label(t!("rbs-bytes", bytes = p.block)));
                match &p.signon {
                    Some(Value::String(on)) => drop(widgets::row(ui, &t!("rbs-row-signon"), |ui| ui.label(RichText::new(on).monospace()))),
                    Some(_) => drop(widgets::row(ui, &t!("rbs-row-signon"), |ui| widgets::quiet(ui, t!("rbs-signon-hidden")))),
                    None => {}
                }
                if let Some(off) = &p.signoff {
                    widgets::row(ui, &t!("rbs-row-signoff"), |ui| ui.label(RichText::new(off).monospace()));
                }
                interpretation_rows(ui, &p.interpretation);
                widgets::row(ui, &t!("rbs-row-default"), |ui| ui.label(yes_no(p.default)));
            }),
        });
    });
}

fn statistics_card(ui: &mut egui::Ui, here: &mut Here, st: &mut State, started: bool) {
    widgets::card(ui, &t!("rbs-statistics-title"), |ui| {
        ui.horizontal(|ui| {
            let was = st.since_reset;
            ui.selectable_value(&mut st.since_reset, false, t!("rbs-since-start"));
            ui.selectable_value(&mut st.since_reset, true, t!("rbs-since-reset"));
            if was != st.since_reset {
                st.stats.request(here.conn, "rbs.statistics", json!({"sinceReset": st.since_reset}));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if gated(ui, here, "rbs.statistics.reset", &t!("rbs-reset-statistics"), started) {
                    here.change(t!("rbs-statistics-reset"), "rbs.statistics.reset", json!({}));
                    st.stats.request(here.conn, "rbs.statistics", json!({"sinceReset": st.since_reset}));
                }
            });
        });
        let Some(s) = st.stats.show(ui).cloned() else { return };
        widgets::quiet(ui, t!("rbs-statistics-span", since = kit::stamp(s.since), span = kit::duration(s.now - s.since)));
        report(ui, "rbs-report", &s.text, 320.);
    });
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let mut open = true;
    let mut close = false;
    let mut changed = false;
    match &mut st.dialog {
        Dialog::None => return,
        Dialog::Port(e) => {
            let title = if e.adding { t!("rbs-add-port-title") } else { t!("rbs-edit-port-title") };
            widgets::dialog(&title, &mut open).default_width(440.).show(ctx, |ui| {
                widgets::form(ui, "rbs-port-edit", |ui| {
                    widgets::row(ui, &t!("rbs-row-name"), |ui| ui.add(widgets::text_edit(&mut e.name).desired_width(240.)));
                    widgets::row(ui, &t!("rbs-row-description"), |ui| ui.add(widgets::text_edit(&mut e.description).desired_width(240.)));
                    widgets::row(ui, &t!("rbs-row-duplex"), |ui| choice(ui, "rbs-duplex", &mut e.duplex, &["full", "half"], duplex_label));
                    widgets::row(ui, &t!("rbs-row-speed"), |ui| choice(ui, "rbs-speed", &mut e.speed, SPEEDS, speed_label));
                    widgets::row(ui, &t!("rbs-row-address"), |ui| ui.add(widgets::text_edit(&mut e.address).hint_text(t!("rbs-address-placeholder")).desired_width(240.)));
                    widgets::row(ui, "", |ui| {
                        ui.checkbox(&mut e.autodialer, t!("rbs-autodialer"));
                        ui.checkbox(&mut e.autostart, t!("rbs-autostart"))
                    });
                });
                ui.add_space(8.);
                let ok = !e.name.trim().is_empty() && e.address.trim().rsplit_once(':').is_some_and(|(h, p)| !h.is_empty() && p.parse::<u16>().is_ok());
                match widgets::dialog_buttons(ui, &t!("rbs-save-button"), ok, false) {
                    Some(true) => {
                        let port = json!({"name": e.name.trim(), "description": e.description.trim(), "duplex": e.duplex, "speed": e.speed, "autodialer": e.autodialer, "autostart": e.autostart, "address": e.address.trim()});
                        here.change(t!("rbs-saved-port", name = e.name.trim()), "rbs.port.put", json!({"port": port}));
                        changed = true;
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Interpretation(e) => {
            widgets::dialog(&t!("rbs-interpretation-title"), &mut open).default_width(440.).show(ctx, |ui| {
                widgets::form(ui, "rbs-interp-edit", |ui| {
                    widgets::row(ui, &t!("rbs-row-received"), |ui| choice(ui, "rbs-default", &mut e.default, INTERPRETATIONS, interp_label));
                    if e.default == "uninterpreted" {
                        widgets::row(ui, &t!("rbs-row-file-type"), |ui| {
                            choice(ui, "rbs-file-type", &mut e.file_type, &["text", "unspecified", "number"], |f| match f {
                                "text" => t!("rbs-file-type-text"),
                                "unspecified" => t!("rbs-file-type-unspecified"),
                                _ => t!("rbs-file-type-number"),
                            });
                            if e.file_type == "number" {
                                ui.add(egui::DragValue::new(&mut e.number).range(0..=2_147_483_647));
                            }
                        });
                    }
                    widgets::row(ui, "", |ui| ui.checkbox(&mut e.dcn, t!("rbs-dcn")));
                    if e.dcn {
                        widgets::row(ui, &t!("rbs-row-print"), |ui| choice(ui, "rbs-print", &mut e.print, INTERPRETATIONS, interp_label));
                        widgets::row(ui, &t!("rbs-row-punch"), |ui| choice(ui, "rbs-punch", &mut e.punch, INTERPRETATIONS, interp_label));
                    }
                    widgets::row(ui, "", |ui| ui.checkbox(&mut e.etx, t!("rbs-etx")));
                });
                ui.add_space(8.);
                match widgets::dialog_buttons(ui, &t!("rbs-save-button"), true, false) {
                    Some(true) => {
                        let file_type = match e.file_type.as_str() {
                            "number" => json!(e.number),
                            other => json!(other),
                        };
                        let dcn = if e.dcn { json!({"print": e.print, "punch": e.punch}) } else { Value::Null };
                        here.change(t!("rbs-interpretation-set"), "rbs.interpretation.set", json!({"interpretation": {"default": e.default, "fileType": file_type, "dcn": dcn, "etx": e.etx}}));
                        changed = true;
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
    }
    if changed {
        st.reload(here);
    }
    if close || !open {
        st.dialog = Dialog::None;
    }
}
