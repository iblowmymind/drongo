//! One server at a glance: who it is, how its services are, what it
//! holds and how it has been doing.

use super::super::kit::{self, Here};
use super::super::{style, widgets};
use super::Page;
use crate::fleet::now_unix;
use crate::model::RunState;
use eframe::egui::{self, RichText};

#[derive(Default)]
pub struct State {}

pub fn show(ui: &mut egui::Ui, here: &mut Here, _st: &mut State) {
    let s = here.snap.clone();
    let info = &s.info;
    let label = here.conn.label.clone();
    kit::header(ui, &label, &info.description, |ui| {
        // Right to left: Refresh, then Stop Server at its left.
        if ui.button(t!("overview-refresh")).clicked() {
            here.conn.refresh();
        }
        if here.button(ui, "server.stop", &t!("overview-stop-server")) {
            here.confirm(&t!("overview-stop-server-title"), t!("overview-stop-server-text", server = label), &t!("overview-stop-server-button"), true, t!("overview-stopped-server"), vec![("server.stop", serde_json::Value::Null)]);
        }
    });
    widgets::page(ui, |ui| {
        kit::split(ui, 0.5, |ui, side| match side {
            kit::Side::Left => {
                widgets::card(ui, &t!("overview-server"), |ui| {
                    widgets::form(ui, "ov-server", |ui| {
                        let rows: [(String, String); 7] = [
                            (t!("overview-name"), info.name.clone()),
                            (t!("overview-drongo"), match &s.version {
                                Some(v) => v.drongo.clone(),
                                None => info.version.clone(),
                            }),
                            (t!("overview-network-number"), kit::xerox_number(info.network_number)),
                            (t!("overview-ethernet"), info.network.clone()),
                            (t!("overview-prefix"), info.prefix.clone()),
                            (t!("overview-up-for"), kit::duration(info.uptime())),
                            (t!("overview-address"), here.conn.endpoint.address.clone()),
                        ];
                        for (k, v) in rows {
                            widgets::row(ui, &k, |ui| ui.add(egui::Label::new(v).selectable(true)));
                        }
                        let who = s.whoami.as_ref().map(|w| t!("overview-signed-in-as-value", name = &w.name, scope = w.scope.name())).unwrap_or_else(|| "—".into());
                        widgets::row(ui, &t!("overview-signed-in-as"), |ui| ui.label(who));
                    });
                });
            }
            kit::Side::Right => {
                widgets::card(ui, &t!("overview-services"), |ui| {
                    let mut go = None;
                    for svc in &s.services {
                        ui.horizontal(|ui| {
                            let v = ui.visuals().clone();
                            let (lamp, text) = match svc.state {
                                RunState::Started => (Some(style::ok(&v)), t!("overview-started")),
                                RunState::Stopped => (Some(style::amber(&v)), t!("overview-stopped")),
                                RunState::NotRun if svc.active => (Some(style::amber(&v)), t!("overview-not-run")),
                                RunState::NotRun => (None, t!("overview-off")),
                            };
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(10., 16.), egui::Sense::hover());
                            widgets::lamp(ui.painter(), rect.center(), lamp, style::secondary(&v));
                            if ui.link(&svc.name).clicked() {
                                go = Some(Page::ALL.into_iter().find(|p| p.service() == Some(svc.acronym.as_str())).unwrap_or(Page::Services));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| widgets::quiet(ui, text));
                        });
                    }
                    if let Some(p) = go {
                        here.go = Some(p);
                    }
                });
            }
        });
        let g = s.gauges();
        let num = |k: &str| g.get(k).copied().unwrap_or(0.);
        let figures: [(String, String, String, Page); 6] = [
            (t!("overview-figure-clearinghouse"), s.domains.as_ref().map_or("—".into(), |d| d.len().to_string()), t!("overview-figure-domains", count = s.domains.as_ref().map_or(0, Vec::len)), Page::Clearinghouse),
            (t!("overview-figure-files"), kit::count(num("fs.drawers")), t!("overview-figure-drawers", count = num("fs.drawers"), pages = num("fs.pages"), shown = kit::count(num("fs.pages"))), Page::Files),
            (t!("overview-figure-print"), kit::count(num("print.pending")), t!("overview-figure-waiting"), Page::Print),
            (
                t!("overview-figure-mail"),
                kit::count(num("mail.messages")),
                if num("mail.new") > 0. { t!("overview-figure-held-unread", unread = kit::count(num("mail.new"))) } else { t!("overview-figure-held") },
                Page::Mail,
            ),
            (t!("overview-figure-communication"), kit::count(num("ecs.inUse")), t!("overview-figure-ports-in-use", ports = s.ports.as_ref().map_or(0, Vec::len)), Page::Communication),
            (t!("overview-figure-routing"), kit::count(num("irs.up")), t!("overview-figure-circuits-up"), Page::Routing),
        ];
        ui.columns(figures.len(), |cols| {
            for (col, (label, value, note, page)) in cols.iter_mut().zip(figures) {
                if kit::tile(col, &label, &value, &note, None).clicked() {
                    here.go = Some(page);
                }
            }
        });
        ui.add_space(style::PAD);
        let since = now_unix() - 3600;
        let charts: [super::dashboard::Chart; 3] = [
            (t!("overview-chart-print-queue"), "print.pending", false, |v| kit::count(v)),
            (t!("overview-chart-boot-files"), "boot.sent", true, |v| format!("{v:.2}")),
            (t!("overview-chart-routed-packets"), "irs.packets", true, |v| format!("{v:.1}")),
        ];
        ui.columns(3, |cols| {
            for (col, (title, name, rate, fmt)) in cols.iter_mut().zip(charts) {
                widgets::card(col, &title, |ui| {
                    let series = here.conn.history(|h| if rate { h.rate(name, since) } else { h.series(name, since) });
                    kit::graph(ui, 60., &[(here.conn.label.as_str(), series)], &fmt);
                });
            }
        });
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
