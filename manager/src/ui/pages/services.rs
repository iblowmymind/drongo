//! Every service on the server: started or stopped (the switch at the
//! left), enabled or disabled (whether the server runs it at all, the
//! button at the right), and how each one is.

use super::super::kit::{self, Here};
use super::super::{frame, style, widgets};
use crate::fleet::Allowed;
use crate::model::{RunState, Service};
use eframe::egui::{self, RichText};
use serde_json::json;
use std::collections::BTreeSet;

pub struct State {
    /// Services ticked for a bulk action, by acronym.
    chosen: BTreeSet<String>,
    sort: kit::Sort,
}

impl Default for State {
    /// In the server's own order: sorted by no column there is.
    fn default() -> State {
        State { chosen: BTreeSet::new(), sort: kit::Sort { column: usize::MAX, descending: false } }
    }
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

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let snap = here.snap.clone();
    let started = snap.services.iter().filter(|s| s.state == RunState::Started).count();
    kit::header(ui, &t!("services-title"), &t!("services-started-of", started = started, all = snap.services.len()), |ui| {
        let chosen: Vec<Service> = snap.services.iter().filter(|s| st.chosen.contains(&s.acronym)).cloned().collect();
        if !chosen.is_empty() {
            if here.button(ui, "services.stop", &t!("services-stop-chosen", count = chosen.len())) {
                for s in chosen.iter().filter(|s| s.state == RunState::Started) {
                    here.change(t!("services-stopped-done", name = &s.name), "services.stop", json!({"service": s.acronym}));
                }
            }
            if here.button(ui, "services.start", &t!("services-start-chosen", count = chosen.len())) {
                for s in &chosen {
                    start(here, s);
                }
            }
        }
    });
    widgets::page(ui, |ui| {
        widgets::card(ui, "", |ui| {
            let mut rows = snap.services.clone();
            st.sort.apply(&mut rows, |s, c| match c {
                1 => kit::SortKey::Number(f64::from(u8::from(s.state != RunState::Started))),
                2 => kit::text_key(&s.name),
                3 => kit::SortKey::Number(f64::from(Health::of(s, false) as u8)),
                // The server's own order.
                _ => kit::SortKey::Number(0.),
            });
            let headers = ["", &t!("services-column-run"), &t!("services-column-service"), &t!("services-column-state"), ""];
            kit::table(ui, "services", &headers, Some(&mut st.sort), rows.len(), None, f32::INFINITY, |r, c, ui| {
                let Some(s) = rows.get(r) else { return };
                match c {
                    0 => {
                        let mut ticked = st.chosen.contains(&s.acronym);
                        if ui.checkbox(&mut ticked, "").changed() {
                            if ticked {
                                st.chosen.insert(s.acronym.clone());
                            } else {
                                st.chosen.remove(&s.acronym);
                            }
                        }
                    }
                    1 => start_stop(ui, here, s),
                    2 => {
                        ui.label(widgets::strong(ui, &s.name));
                        widgets::quiet(ui, RichText::new(&s.acronym).small());
                    }
                    3 => {
                        let health = Health::of(s, false);
                        kit::state(ui, health.lamp(ui.visuals()), &health.text());
                    }
                    _ => drop(ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| enable_disable(ui, here, s))),
                }
            });
        });
    });
}

fn start(here: &mut Here, s: &Service) {
    match s.state {
        RunState::Started => {}
        RunState::Stopped => here.change(t!("services-started-done", name = &s.name), "services.start", json!({"service": s.acronym})),
        RunState::NotRun => here.change(t!("services-ran-done", name = &s.name), "services.run", json!({"service": s.acronym})),
    }
}

/// The button that enables and disables a service: whether the server
/// runs it at all.
fn enable_disable(ui: &mut egui::Ui, here: &mut Here, s: &Service) {
    let is_on = on(s);
    let (enable, disable) = (here.allowed("services.enable"), here.allowed("services.disable"));
    // Older servers: on is activate + run/start, off is stop + deactivate.
    let fallback = enable == Allowed::Missing;
    let can = if fallback { here.may("services.activate") && here.may("services.deactivate") } else { enable == Allowed::Yes && disable == Allowed::Yes };
    let text = if is_on { t!("services-disable") } else { t!("services-enable") };
    let button = egui::Button::new(text).min_size(egui::vec2(72., 0.));
    if ui.add_enabled(can, button).on_disabled_hover_text(t!("services-cant-enable")).clicked() {
        toggle(here, s, is_on, fallback);
    }
}

fn toggle(here: &mut Here, s: &Service, is_on: bool, fallback: bool) {
    let name = s.name.clone();
    let p = json!({"service": s.acronym});
    match (is_on, fallback) {
        (true, false) => here.confirm(
            &t!("services-disable-title"),
            t!("services-disable-text", name = &name),
            &t!("services-disable"),
            true,
            t!("services-disabled-done", name = &name),
            vec![("services.disable", p)],
        ),
        (true, true) => {
            let mut calls = Vec::new();
            if s.state == RunState::Started {
                calls.push(("services.stop", p.clone()));
            }
            calls.push(("services.deactivate", p));
            here.confirm(
                &t!("services-disable-title"),
                t!("services-disable-text", name = &name),
                &t!("services-disable"),
                true,
                t!("services-disabled-done", name = &name),
                calls,
            );
        }
        (false, false) => here.change(t!("services-enabled-done", name = &name), "services.enable", p),
        (false, true) => {
            here.change(t!("services-enabled-done", name = &name), "services.activate", p);
            start(here, s);
        }
    }
}

/// The switch that starts and stops a service: on while it runs.
pub fn start_stop(ui: &mut egui::Ui, here: &mut Here, s: &Service) {
    let started = s.state == RunState::Started;
    let method = match s.state {
        RunState::Started => "services.stop",
        RunState::Stopped => "services.start",
        RunState::NotRun => "services.run",
    };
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
            here.change(t!("services-stopped-done", name = &s.name), "services.stop", json!({"service": s.acronym}));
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
