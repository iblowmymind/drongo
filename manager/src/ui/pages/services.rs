//! Every service on the server: switched on or off (whether the server
//! runs it at all), started or stopped, and what each one is doing.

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

/// What a service does, for the operator who has not met it.
fn about(acronym: &str) -> &'static str {
    match acronym {
        "CHS" => "The directory of every user, workstation and service.",
        "FS" => "Shared file drawers for workstations.",
        "PS" => "Prints documents sent from workstations.",
        "MS" => "Mail for every user with a mailbox here.",
        "ECS" => "Serial ports for terminal sessions with other computers.",
        "BS" => "Starts workstations over the network.",
        "IRS" => "Connects this network to networks at other servers.",
        "TS" => "Gives workstations the time.",
        "PUP" => "Services for Altos and other Pup machines.",
        _ => "",
    }
}

/// Whether a service is on: run, or on the active list to run at start.
fn on(s: &Service) -> bool {
    s.active || s.state != RunState::NotRun
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let snap = here.snap.clone();
    let on_count = snap.services.iter().filter(|s| on(s)).count();
    let started = snap.services.iter().filter(|s| s.state == RunState::Started).count();
    kit::header(ui, "Services", &if started < on_count { format!("{} turned on but not started", on_count - started) } else { String::new() }, |ui| {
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
        widgets::card(ui, "", |ui| {
            if on_count == 0 {
                widgets::hint(ui, "Nothing runs on this server yet. Turn on the services it should offer; each one's page appears in the sidebar once it is on.");
            }
            widgets::hint(ui, "A service that is turned off doesn't run, even after a restart. Stop pauses a service until you start it again.");
        });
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
            let is_on = on(s);
            let (enable, disable) = (here.allowed("services.enable"), here.allowed("services.disable"));
            // Older servers: on is activate + run/start, off is stop + deactivate.
            let fallback = enable == Allowed::Missing;
            let can = if fallback { here.may("services.activate") && here.may("services.deactivate") } else { enable == Allowed::Yes && disable == Allowed::Yes };
            let r = kit::switch(ui, is_on, can);
            let r = if can { r.on_hover_text(if is_on { "Turn this service off" } else { "Turn this service on" }) } else { r.on_hover_text("Your token can't turn services on or off. It needs admin access.") };
            if r.clicked() {
                toggle(here, s, is_on, fallback);
            }
            ui.add_space(6.);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(widgets::strong(ui, &s.name));
                    widgets::quiet(ui, RichText::new(&s.acronym).small());
                });
                widgets::quiet(ui, RichText::new(about(&s.acronym)).small());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                match s.state {
                    RunState::Started => {
                        if here.button(ui, "services.stop", "Stop") {
                            here.change(format!("Stopped {}", s.name), "services.stop", json!({"service": s.acronym}));
                        }
                    }
                    RunState::Stopped => {
                        if here.button(ui, "services.start", "Start") {
                            start(here, s);
                        }
                    }
                    RunState::NotRun if is_on => {
                        if here.button(ui, "services.run", "Run Now") {
                            start(here, s);
                        }
                    }
                    RunState::NotRun => {}
                }
                ui.add_space(8.);
                let (lamp, text) = match (is_on, s.state) {
                    (false, _) => (None, "Off".to_string()),
                    (true, RunState::Started) => (Some(style::ok(&v)), "Started".into()),
                    (true, RunState::Stopped) => (Some(style::amber(&v)), "Stopped".into()),
                    (true, RunState::NotRun) => (Some(style::amber(&v)), "On, runs at next start".into()),
                };
                ui.add_sized([170., 20.], |ui: &mut egui::Ui| ui.horizontal(|ui| kit::state(ui, lamp, &text)).response);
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
            "Turn Service Off",
            format!("Turn {name} off? It stops now and stays off after a restart."),
            "Turn Off",
            true,
            format!("Turned {name} off"),
            vec![("services.disable", p)],
        ),
        (true, true) => {
            let mut calls = Vec::new();
            if s.state == RunState::Started {
                calls.push(("services.stop", p.clone()));
            }
            calls.push(("services.deactivate", p));
            here.confirm(
                "Turn Service Off",
                format!("Turn {name} off? It stops now and stays off after a restart."),
                "Turn Off",
                true,
                format!("Turned {name} off"),
                calls,
            );
        }
        (false, false) => here.change(format!("Turned {name} on"), "services.enable", p),
        (false, true) => {
            here.change(format!("Turned {name} on"), "services.activate", p);
            start(here, s);
        }
    }
}
