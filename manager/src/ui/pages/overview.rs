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
        if ui.button("Refresh").clicked() {
            here.conn.refresh();
        }
    });
    widgets::page(ui, |ui| {
        kit::split(ui, 0.5, |ui, side| match side {
            kit::Side::Left => {
                widgets::card(ui, "Server", |ui| {
                    widgets::form(ui, "ov-server", |ui| {
                        let rows: [(&str, String); 8] = [
                            ("Name", info.name.clone()),
                            ("Drongo", match &s.version {
                                Some(v) => format!("{} (API {})", v.drongo, v.api),
                                None => info.version.clone(),
                            }),
                            ("Network number", kit::xerox_number(info.network_number)),
                            ("Processor number", info.processor.clone()),
                            ("Ethernet", info.network.clone()),
                            ("Prefix", info.prefix.clone()),
                            ("Up for", kit::duration(info.uptime())),
                            ("Management", here.conn.endpoint.address.clone()),
                        ];
                        for (k, v) in rows {
                            widgets::row(ui, k, |ui| ui.add(egui::Label::new(v).selectable(true)));
                        }
                        let who = s.whoami.as_ref().map(|w| format!("{} ({} scope)", w.name, w.scope.name())).unwrap_or_else(|| "—".into());
                        widgets::row(ui, "Signed in as", |ui| ui.label(who));
                    });
                });
            }
            kit::Side::Right => {
                widgets::card(ui, "Services", |ui| {
                    let mut go = None;
                    for svc in &s.services {
                        ui.horizontal(|ui| {
                            let v = ui.visuals().clone();
                            let (lamp, text) = match svc.state {
                                RunState::Started => (Some(style::ok(&v)), "Started"),
                                RunState::Stopped => (Some(style::amber(&v)), "Stopped"),
                                RunState::NotRun if svc.active => (Some(style::amber(&v)), "Not run"),
                                RunState::NotRun => (None, "Off"),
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
        let figures: [(&str, String, String, Page); 6] = [
            ("Clearinghouse", s.domains.as_ref().map_or("—".into(), |d| d.len().to_string()), "domains".into(), Page::Clearinghouse),
            ("File Service", kit::count(num("fs.drawers")), format!("drawers, {} pages", kit::count(num("fs.pages"))), Page::Files),
            ("Print Service", kit::count(num("print.pending")), format!("waiting on {} printer{}", s.printers.as_ref().map_or(0, Vec::len), kit::plural(s.printers.as_ref().map_or(0, Vec::len))), Page::Print),
            ("Mail Service", kit::count(num("mail.messages")), format!("held, {} unread", kit::count(num("mail.new"))), Page::Mail),
            ("Communication", kit::count(num("ecs.inUse")), format!("of {} ports in use", s.ports.as_ref().map_or(0, Vec::len)), Page::Communication),
            ("Routing", kit::count(num("irs.up")), format!("circuits up, {} routes", kit::count(num("irs.routes"))), Page::Routing),
        ];
        ui.columns(figures.len(), |cols| {
            for (col, (label, value, note, page)) in cols.iter_mut().zip(figures) {
                if kit::tile(col, label, &value, &note, None).clicked() {
                    here.go = Some(page);
                }
            }
        });
        ui.add_space(style::PAD);
        let since = now_unix() - 3600;
        let charts: [super::dashboard::Chart; 3] = [
            ("Print queue", "print.pending", false, |v| kit::count(v)),
            ("Boot files sent / s", "boot.sent", true, |v| format!("{v:.2}")),
            ("Routed packets / s", "irs.packets", true, |v| format!("{v:.1}")),
        ];
        ui.columns(3, |cols| {
            for (col, (title, name, rate, fmt)) in cols.iter_mut().zip(charts) {
                widgets::card(col, title, |ui| {
                    let series = here.conn.history(|h| if rate { h.rate(name, since) } else { h.series(name, since) });
                    kit::graph(ui, 60., &[(here.conn.label.as_str(), series)], &fmt);
                });
            }
        });
        if !s.problems.is_empty() {
            widgets::card(ui, "Parts the server did not report", |ui| {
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
