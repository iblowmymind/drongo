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
        "CHS" => "Names every user, workstation and service: the directory every other service asks.",
        "FS" => "File drawers on volumes, reached from workstations' desktops and file drawers.",
        "PS" => "Takes Interpress masters and prints them on the server's printers (to PDF).",
        "MS" => "Mail transport and inbaskets for every user with a mailbox here.",
        "ECS" => "RS-232-C ports for terminal emulation and TTY access, bridged to TCP hosts.",
        "BS" => "Network boot: germs, microcode and boot files for workstations without a disk.",
        "IRS" => "Routes XNS packets between networks over circuits to other servers.",
        "TS" => "Gives workstations the time and time zone at boot.",
        "PUP" => "The Alto-era Pup services: boot, name lookup, FTP, Leaf, mail and Telnet.",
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
    kit::header(ui, "Services", &format!("{} · {on_count} of {} on, {started} started", snap.info.name, snap.services.len()), |ui| {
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
            widgets::hint(ui, "A service that is off is not run at all: it takes no requests, holds no sockets and is not registered in the Clearinghouse. Turning one on runs and starts it, and the server runs it again when it starts. Stop pauses a service that stays on.");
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
            let r = if can { r.on_hover_text(if is_on { "Turn this service off" } else { "Turn this service on" }) } else { r.on_hover_text("Turning services on and off needs a token with admin scope.") };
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
            format!("Turn {name} off? It stops now, takes no more requests and is not run when the server starts again."),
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
                format!("Turn {name} off? It stops now and is not run when the server starts again. (This server's Drongo keeps it loaded until it restarts.)"),
                "Turn Off",
                true,
                format!("Turned {name} off"),
                calls,
            );
        }
        (false, false) => here.change(format!("Turned {name} on"), "services.enable", p),
        (false, true) => {
            here.change(format!("Put {name} on the active list"), "services.activate", p);
            start(here, s);
        }
    }
}
