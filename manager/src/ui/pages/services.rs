//! Every service on the server: started or stopped (the switch at the
//! left), enabled or disabled (whether the server runs it at all, the
//! button at the right), and what each one is doing.

use super::super::kit::{self, Here};
use super::super::{style, widgets};
use crate::fleet::Allowed;
use crate::model::{RunState, Service};
use eframe::egui::{self, RichText};
use serde_json::json;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct State {
    /// Services ticked for a bulk action, by acronym.
    chosen: BTreeSet<String>,
}

/// Whether a service is on: run, or on the active list to run at start.
fn on(s: &Service) -> bool {
    s.active || s.state != RunState::NotRun
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let snap = here.snap.clone();
    let on_count = snap.services.iter().filter(|s| on(s)).count();
    let started = snap.services.iter().filter(|s| s.state == RunState::Started).count();
    kit::header(ui, "Services", &if started < on_count { format!("{} enabled but not started", on_count - started) } else { String::new() }, |ui| {
        let chosen: Vec<Service> = snap.services.iter().filter(|s| st.chosen.contains(&s.acronym)).cloned().collect();
        if !chosen.is_empty() {
            if here.button(ui, "services.stop", &format!("Stop {}", chosen.len())) {
                for s in chosen.iter().filter(|s| s.state == RunState::Started) {
                    here.change(format!("Stopped {}", s.name), "services.stop", json!({"service": s.acronym}));
                }
            }
            if here.button(ui, "services.start", &format!("Start {}", chosen.len())) {
                for s in &chosen {
                    start(here, s);
                }
            }
            widgets::quiet(ui, format!("{} chosen", chosen.len()));
        }
    });
    widgets::page(ui, |ui| {
        if on_count == 0 {
            widgets::card(ui, "", |ui| {
                widgets::hint(ui, "Nothing runs on this server yet. Enable the services it should offer; each one's page appears in the sidebar once it is enabled.");
            });
        }
        for s in snap.services.clone() {
            row(ui, here, st, &s);
        }
    });
}

fn start(here: &mut Here, s: &Service) {
    match s.state {
        RunState::Started => {}
        RunState::Stopped => here.change(format!("Started {}", s.name), "services.start", json!({"service": s.acronym})),
        RunState::NotRun => here.change(format!("Ran {}", s.name), "services.run", json!({"service": s.acronym})),
    }
}

fn row(ui: &mut egui::Ui, here: &mut Here, st: &mut State, s: &Service) {
    let v = ui.visuals().clone();
    style::group_frame(&v).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let mut ticked = st.chosen.contains(&s.acronym);
            if ui.checkbox(&mut ticked, "").changed() {
                if ticked {
                    st.chosen.insert(s.acronym.clone());
                } else {
                    st.chosen.remove(&s.acronym);
                }
            }
            start_stop(ui, here, s);
            ui.add_space(6.);
            ui.horizontal(|ui| {
                ui.label(widgets::strong(ui, &s.name));
                widgets::quiet(ui, RichText::new(&s.acronym).small());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let is_on = on(s);
                let (enable, disable) = (here.allowed("services.enable"), here.allowed("services.disable"));
                // Older servers: on is activate + run/start, off is stop + deactivate.
                let fallback = enable == Allowed::Missing;
                let can = if fallback { here.may("services.activate") && here.may("services.deactivate") } else { enable == Allowed::Yes && disable == Allowed::Yes };
                let text = if is_on { "Disable" } else { "Enable" };
                let r = ui.add_enabled(can, egui::Button::new(text)).on_disabled_hover_text("Your token can't enable or disable services. It needs admin access.");
                if r.clicked() {
                    toggle(here, s, is_on, fallback);
                }
                ui.add_space(8.);
                let (lamp, text) = match (is_on, s.state) {
                    (false, _) => (None, "Disabled"),
                    (true, RunState::Started) => (Some(style::ok(&v)), "Started"),
                    (true, RunState::Stopped) => (Some(style::amber(&v)), "Stopped"),
                    (true, RunState::NotRun) => (Some(style::amber(&v)), "Enabled, runs at next start"),
                };
                ui.add_sized([170., 20.], |ui: &mut egui::Ui| ui.horizontal(|ui| kit::state(ui, lamp, text)).response);
            });
        });
    });
    ui.add_space(4.);
}

fn toggle(here: &mut Here, s: &Service, is_on: bool, fallback: bool) {
    let name = s.name.clone();
    let p = json!({"service": s.acronym});
    match (is_on, fallback) {
        (true, false) => here.confirm(
            "Disable Service",
            format!("Disable {name}? It stops now and stays off after a restart."),
            "Disable",
            true,
            format!("Disabled {name}"),
            vec![("services.disable", p)],
        ),
        (true, true) => {
            let mut calls = Vec::new();
            if s.state == RunState::Started {
                calls.push(("services.stop", p.clone()));
            }
            calls.push(("services.deactivate", p));
            here.confirm(
                "Disable Service",
                format!("Disable {name}? It stops now and stays off after a restart."),
                "Disable",
                true,
                format!("Disabled {name}"),
                calls,
            );
        }
        (false, false) => here.change(format!("Enabled {name}"), "services.enable", p),
        (false, true) => {
            here.change(format!("Enabled {name}"), "services.activate", p);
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
        Allowed::Yes => r.on_hover_text(if started { "Stop this service" } else { "Start this service" }),
        Allowed::Scope(sc) => r.on_hover_text(format!("Your token can't start or stop services. It needs {} access.", sc.name())),
        Allowed::Missing => r.on_hover_text("This server's Drongo is too old for this."),
        Allowed::Unknown => r.on_hover_text("Waiting for the server."),
    };
    if r.clicked() {
        if started {
            here.change(format!("Stopped {}", s.name), "services.stop", json!({"service": s.acronym}));
        } else {
            start(here, s);
        }
    }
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
