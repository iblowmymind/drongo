//! Every service on the server: how each one is, the buttons that start,
//! stop, enable and disable the one chosen (enabled: whether the server
//! runs it at all), and what was logged about it.

use super::super::grid::{Col, Grid};
use super::super::kit::{self, Go, Here};
use super::super::{frame, style, widgets};
use super::{log, Page};
use crate::fleet::Allowed;
use crate::model::{RunState, Service};
use eframe::egui::{self, RichText};
use serde_json::json;

#[derive(Default)]
pub struct State {
    /// The service chosen, by acronym.
    chosen: Option<String>,
    /// The server's own order, the enabled ones first, until a heading is
    /// clicked.
    sort: Option<kit::Sort>,
}

/// Whether a service is on: run, or on the active list to run at start.
fn on(s: &Service) -> bool {
    s.active || s.state != RunState::NotRun
}

/// How a service is, as its lamp shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Alarm,
    Started,
    Stopped,
    Disabled,
}

impl Health {
    pub fn of(s: &Service, alarm: bool) -> Health {
        match s.state {
            _ if !on(s) => Health::Disabled,
            RunState::Started if alarm => Health::Alarm,
            RunState::Started => Health::Started,
            RunState::Stopped | RunState::NotRun => Health::Stopped,
        }
    }

    pub fn text(self) -> String {
        match self {
            Health::Alarm => t!("services-state-alarm"),
            Health::Started => t!("services-state-started"),
            Health::Stopped => t!("services-state-stopped"),
            Health::Disabled => t!("services-state-disabled"),
        }
    }

    /// Its mark: a lamp, a square when it is stopped, a ring when it is
    /// disabled, so that they differ by more than colour.
    pub fn paint(self, ui: &egui::Ui, at: egui::Pos2) {
        let v = ui.visuals();
        match self {
            Health::Stopped => drop(ui.painter().rect_filled(egui::Rect::from_center_size(at, egui::vec2(8., 8.)), 1., style::secondary(v))),
            Health::Alarm | Health::Started | Health::Disabled => widgets::lamp(ui.painter(), at, self.lamp(v), style::field_stroke(v).color),
        }
    }

    /// Its mark and its name, in a cell.
    pub fn show(self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(9., 16.), egui::Sense::hover());
        self.paint(ui, rect.center());
        match self {
            Health::Stopped => drop(ui.label(widgets::strong(ui, self.text()))),
            Health::Disabled => drop(widgets::quiet(ui, self.text())),
            Health::Alarm | Health::Started => drop(ui.label(self.text())),
        }
    }

    /// The lamp's colour; None is a hollow lamp.
    pub fn lamp(self, v: &egui::Visuals) -> Option<egui::Color32> {
        match self {
            Health::Alarm => Some(style::amber(v)),
            Health::Started => Some(style::ok(v)),
            Health::Stopped => Some(style::secondary(v)),
            Health::Disabled => None,
        }
    }
}

/// What is wrong with a service that runs, or why it does not.
pub fn condition(here: &Here, s: &Service) -> String {
    let of = here.alarms.iter().map(|a| &a.condition).filter(|c| c.service() == Some(s.acronym.as_str()));
    // That it is stopped is its state.
    let said = of.filter(|c| !c.key.starts_with("service:") || s.state == RunState::NotRun);
    said.map(|c| if c.source == s.name { c.text.clone() } else { t!("services-condition-of", source = &c.source, condition = &c.text) }).collect::<Vec<_>>().join("; ")
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    frame::title(ui, &t!("services-title"), |_| {});
    let snap = here.snap.clone();
    let alarm = |a: &str| here.alarms.iter().any(|x| x.condition.service() == Some(a));
    let mut rows: Vec<(Health, Service)> = snap.services.iter().map(|s| (Health::of(s, alarm(&s.acronym)), s.clone())).collect();
    rows.sort_by_key(|(h, _)| *h == Health::Disabled);
    if let Some(sort) = st.sort {
        sort.apply(&mut rows, |(h, s), c| match c {
            0 => kit::SortKey::Number(f64::from(*h as u8)),
            1 => kit::text_key(&s.name),
            2 => kit::text_key(&s.acronym),
            _ => kit::text_key(&condition(here, s)),
        });
    }
    let selected = rows.iter().position(|(_, s)| st.chosen.as_ref() == Some(&s.acronym));
    let chosen = selected.and_then(|i| rows.get(i)).map(|(_, s)| s.clone());
    frame::bar(ui, |ui| toolbar(ui, here, chosen.as_ref()));
    if let Some(s) = &chosen {
        frame::pane(ui, frame::At::Bottom, "service", 170., |ui| {
            frame::band(ui, &s.name, |ui| {
                frame::right(ui, |ui| {
                    if ui.link(t!("services-event-log")).clicked() {
                        here.go = Some(Go::Log(s.name.clone()));
                    }
                });
            });
            // What it logged itself, and what others did to it.
            let log = here.conn.log();
            let about = log::events(log.iter().rev().filter(|l| l.source == s.name || l.message.contains(&s.name)));
            log::table(ui, "service-events", &about, None);
        });
    }
    let columns = [Col::new(t!("services-column-state"), 100.), Col::new(t!("services-column-service"), 270.), Col::new("", 70.), Col::rest(t!("services-column-condition"))];
    let mut marked = st.sort.unwrap_or(kit::Sort { column: usize::MAX, descending: false });
    let clicked = Grid::new("services", &columns).sort(&mut marked).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some((h, s)) = rows.get(r) else { return };
        let off = *h == Health::Disabled;
        match c {
            0 => h.show(ui),
            1 if off => drop(widgets::quiet(ui, &s.name)),
            1 => drop(ui.label(widgets::strong(ui, &s.name))),
            2 => drop(widgets::quiet(ui, &s.acronym)),
            _ => {
                let text = condition(here, s);
                ui.label(RichText::new(&text).color(style::warn(ui.visuals()))).on_hover_text(text);
            }
        }
    });
    if clicked.heading.is_some() {
        st.sort = Some(marked);
    }
    if let Some((_, s)) = clicked.row.and_then(|r| rows.get(r)) {
        st.chosen = Some(s.acronym.clone());
        if clicked.double {
            here.go = Page::of_service(&s.acronym).filter(|p| !p.hidden(here.conn)).map(Go::Page);
        }
    }
    let count = |f: fn(Health) -> bool| rows.iter().filter(|(h, _)| f(*h)).count();
    let started = count(|h| matches!(h, Health::Started | Health::Alarm));
    here.status.push(t!("services-status", started = started, stopped = count(|h| h == Health::Stopped), disabled = count(|h| h == Health::Disabled)));
}

/// What can be done with the service chosen.
fn toolbar(ui: &mut egui::Ui, here: &mut Here, chosen: Option<&Service>) {
    let started = chosen.is_some_and(|s| s.state == RunState::Started);
    let enabled = chosen.is_some_and(on);
    // Pressed on something it can be done to.
    let button = |ui: &mut egui::Ui, here: &Here, can: bool, method: &str, text: &str| ui.add_enabled_ui(can, |ui| here.button(ui, method, text)).inner;
    let can_start = chosen.is_some() && enabled && !started;
    let starts = button(ui, here, can_start, chosen.map_or("services.start", start_method), &t!("services-start"));
    let stops = button(ui, here, started, "services.stop", &t!("services-stop"));
    frame::separator(ui);
    let enables = button(ui, here, chosen.is_some() && !enabled, "services.enable", &t!("services-enable"));
    let disables = button(ui, here, enabled, "services.disable", &t!("services-disable-ask"));
    let Some(s) = chosen else { return };
    if starts {
        start(here, s);
    }
    if stops {
        stop(here, s);
    }
    if enables {
        here.change(t!("services-enabled-done", name = &s.name), "services.enable", json!({"service": s.acronym}));
    }
    if disables {
        here.confirm(
            &t!("services-disable-title"),
            t!("services-disable-text", name = &s.name),
            &t!("services-disable"),
            true,
            t!("services-disabled-done", name = &s.name),
            vec![("services.disable", json!({"service": s.acronym}))],
        );
    }
    if let Some(p) = Page::of_service(&s.acronym).filter(|p| !p.hidden(here.conn)) {
        frame::right(ui, |ui| {
            if ui.button(t!("services-open-page", page = p.label())).clicked() {
                here.go = Some(Go::Page(p));
            }
        });
    }
}

/// The method that starts a service.
fn start_method(s: &Service) -> &'static str {
    match s.state {
        RunState::NotRun => "services.run",
        RunState::Started | RunState::Stopped => "services.start",
    }
}

fn stop(here: &mut Here, s: &Service) {
    here.change(t!("services-stopped-done", name = &s.name), "services.stop", json!({"service": s.acronym}));
}

fn start(here: &mut Here, s: &Service) {
    match s.state {
        RunState::Started => {}
        RunState::Stopped => here.change(t!("services-started-done", name = &s.name), "services.start", json!({"service": s.acronym})),
        RunState::NotRun => here.change(t!("services-ran-done", name = &s.name), "services.run", json!({"service": s.acronym})),
    }
}

/// The switch that starts and stops a service: on while it runs.
pub fn start_stop(ui: &mut egui::Ui, here: &mut Here, s: &Service) {
    let started = s.state == RunState::Started;
    let method = if started { "services.stop" } else { start_method(s) };
    let allowed = here.allowed(method);
    let r = kit::switch(ui, started, allowed == Allowed::Yes);
    let r = match allowed {
        Allowed::Yes => r.on_hover_text(if started { t!("services-stop-this") } else { t!("services-start-this") }),
        Allowed::Scope(sc) => r.on_hover_text(t!("services-cant-start-stop", scope = sc.name())),
        Allowed::Missing => r.on_hover_text(t!("services-too-old")),
        Allowed::Unknown => r.on_hover_text(t!("services-waiting")),
    };
    if r.clicked() {
        if started {
            stop(here, s);
        } else {
            start(here, s);
        }
    }
}

/// A service page's title, after the switch that starts and stops the
/// service; `right` gives its buttons, right to left.
pub fn title(ui: &mut egui::Ui, here: &mut Here, acronym: &str, title: &str, right: impl FnOnce(&mut egui::Ui, &mut Here)) {
    let service = here.snap.service(acronym).cloned();
    let here = std::cell::RefCell::new(here);
    frame::title_after(
        ui,
        |ui| {
            if let Some(s) = &service {
                start_stop(ui, &mut here.borrow_mut(), s);
            }
        },
        title,
        |ui| frame::right(ui, |ui| right(ui, &mut here.borrow_mut())),
    );
}

/// A service page's title, with the switch that starts and stops the
/// service to its left.
pub fn header(ui: &mut egui::Ui, here: &mut Here, acronym: &str, title: &str, note: &str, right: impl FnOnce(&mut egui::Ui, &mut Here)) {
    let service = here.snap.service(acronym).cloned();
    ui.horizontal(|ui| {
        if let Some(s) = &service {
            start_stop(ui, here, s);
            ui.add_space(4.);
        }
        ui.label(RichText::new(title).heading().color(ui.visuals().strong_text_color()));
        ui.add_space(8.);
        widgets::quiet(ui, note);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| right(ui, here));
    });
    ui.add_space(8.);
}
