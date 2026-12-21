//! One server at a glance: who it is, who is on it, how its services
//! are and its traffic.

use super::super::kit::{self, Here};
use super::super::{style, widgets};
use super::services::Health;
use super::Page;
use crate::fleet::now_unix;
use crate::model::RunState;
use eframe::egui::{self, RichText};

#[derive(Default)]
pub struct State {}

/// The services' tiles in a row.
const ACROSS: usize = 3;

pub fn show(ui: &mut egui::Ui, here: &mut Here, _st: &mut State) {
    let s = here.snap.clone();
    let info = &s.info;
    let label = here.conn.label.clone();
    kit::header(ui, &label, &info.description, |ui| {
        if here.button(ui, "server.stop", &t!("overview-stop-server")) {
            here.confirm(&t!("overview-stop-server-title"), t!("overview-stop-server-text", server = label), &t!("overview-stop-server-button"), true, t!("overview-stopped-server"), vec![("server.stop", serde_json::Value::Null)]);
        }
    });
    widgets::page(ui, |ui| {
        let started = s.services.iter().filter(|x| x.state == RunState::Started).count();
        let stopped = s.services.iter().filter(|x| Health::of(x, false) == Health::Stopped).count();
        let users = s.users();
        let items = [
            kit::Figure::new(t!("overview-uptime"), kit::duration(info.uptime())).note(t!("overview-since", time = kit::stamp(info.started))),
            kit::Figure::new(t!("overview-services"), t!("overview-services-started", started = started, all = s.services.len()))
                .note(if stopped > 0 { t!("overview-services-stopped", count = stopped) } else { String::new() })
                .opens(),
            kit::Figure::new(t!("overview-users"), users.map_or_else(|| "—".into(), |u| u.total().to_string())).note(users.map_or_else(String::new, |u| u.note())).opens(),
            kit::Figure::new(t!("overview-workstations"), s.workstations().map_or_else(|| "—".into(), |x| x.len().to_string())).opens(),
        ];
        match kit::figures(ui, &items) {
            Some(1) => here.go = Some(Page::Services),
            Some(_) => here.go = Some(Page::Network),
            None => {}
        }
        kit::level_split(ui, "overview-row", 0.42, |ui, side, height| match side {
            kit::Side::Left => widgets::card_at_least(ui, &t!("overview-server"), height, |ui| details(ui, here)).1,
            kit::Side::Right => widgets::card_at_least(ui, "", height, |ui| services(ui, here)).1,
        });
        super::trends::show(ui, &[&*here.conn], now_unix() - 3600);
        if !s.problems.is_empty() {
            widgets::card(ui, &t!("overview-couldnt-read"), |ui| {
                for (m, why) in &s.problems {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(m).monospace());
                        widgets::quiet(ui, why);
                    });
                }
            });
        }
    });
}

fn details(ui: &mut egui::Ui, here: &Here) {
    let s = &here.snap;
    let info = &s.info;
    let rows = [
        (t!("overview-name"), Some(info.name.clone())),
        (t!("overview-xns-network"), Some(kit::xerox_number(info.network_number))),
        (t!("overview-pup-network"), info.pup_network.map(|n| format!("{n:o}#"))),
        (t!("overview-ethernet"), Some(info.network.clone())),
        (t!("overview-address"), Some(here.conn.endpoint.address.clone())),
        (t!("overview-prefix"), Some(info.prefix.clone())),
        (t!("overview-drongo"), Some(s.version.as_ref().map_or_else(|| info.version.clone(), |v| v.drongo.clone()))),
        (t!("overview-signed-in-as"), s.whoami.as_ref().map(|w| t!("overview-signed-in-as-value", name = &w.name, scope = w.scope.name()))),
    ];
    widgets::form(ui, "ov-server", |ui| {
        for (name, value) in rows {
            if let Some(value) = value {
                widgets::row(ui, &name, |ui| ui.add(egui::Label::new(value).selectable(true).truncate()));
            }
        }
    });
}

/// Each service with its lamp; a click opens its page.
fn services(ui: &mut egui::Ui, here: &mut Here) {
    kit::card_title(ui, &t!("overview-services"), |ui| {
        if ui.link(t!("overview-manage")).clicked() {
            here.go = Some(Page::Services);
        }
    });
    let services = here.snap.services.clone();
    for row in services.chunks(ACROSS) {
        ui.columns(ACROSS, |cols| {
            for (ui, x) in cols.iter_mut().zip(row) {
                let health = Health::of(x, false);
                let r = egui::Frame::new()
                    .fill(style::field_fill(ui.visuals()))
                    .stroke(style::hairline(ui.visuals()))
                    .corner_radius(style::RADIUS)
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_width(ui.available_width());
                            kit::lamp(ui, health.lamp(ui.visuals()));
                            ui.add(egui::Label::new(&x.name).selectable(false).truncate());
                        });
                    })
                    .response
                    .interact(egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(t!("overview-service-state", service = &x.name, state = health.text()));
                if r.clicked() {
                    // A disabled service has no page of its own to open.
                    let page = Page::ALL.into_iter().find(|p| p.service() == Some(x.acronym.as_str())).filter(|_| health != Health::Disabled);
                    here.go = Some(page.unwrap_or(Page::Services));
                }
            }
        });
    }
}
