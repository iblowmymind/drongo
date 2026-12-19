//! The fleet at a glance: figures, every server's services, the open
//! alarms and trends.

use super::super::kit::{self, Sort};
use super::super::{style, widgets, Managed, View};
use super::Page;
use crate::alarms::{Book, Severity};
use crate::fleet::{now_unix, Link};
use crate::model::RunState;
use eframe::egui::{self, RichText};

/// How far back the trends reach.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Span {
    Minutes15,
    #[default]
    Hour,
}

impl Span {
    fn secs(self) -> i64 {
        match self {
            Span::Minutes15 => 900,
            Span::Hour => 3600,
        }
    }
    fn text(self) -> &'static str {
        match self {
            Span::Minutes15 => "Last 15 minutes",
            Span::Hour => "Last hour",
        }
    }
}

#[derive(Default)]
pub struct State {
    span: Span,
    sort: Sort,
}

/// The services the matrix shows, in order.
const COLUMNS: [&str; 9] = ["CHS", "FS", "PS", "MS", "ECS", "BS", "IRS", "TS", "PUP"];

pub fn show(ui: &mut egui::Ui, servers: &mut [Managed], alarms: &Book, g: &mut super::Global, view: &mut View) {
    let s = &mut g.dashboard;
    kit::header(ui, "Dashboard", &format!("{} server{}", servers.len(), kit::plural(servers.len())), |ui| {
        egui::ComboBox::from_id_salt("span").selected_text(s.span.text()).show_ui(ui, |ui| {
            for sp in [Span::Minutes15, Span::Hour] {
                ui.selectable_value(&mut s.span, sp, sp.text());
            }
        });
    });
    widgets::page(ui, |ui| {
        tiles(ui, servers, alarms, view);
        ui.add_space(style::PAD);
        let mut go = None;
        kit::split(ui, 0.68, |ui, side| match side {
            kit::Side::Left => widgets::card(ui, "Services by server", |ui| matrix(ui, servers, &mut s.sort, &mut go)),
            kit::Side::Right => widgets::card(ui, "Open alarms", |ui| open_alarms(ui, alarms, &mut go, servers)),
        });
        if let Some(v) = go {
            *view = v;
        }
        trends(ui, servers, s.span);
    });
}

fn tiles(ui: &mut egui::Ui, servers: &[Managed], alarms: &Book, view: &mut View) {
    let snaps: Vec<_> = servers.iter().filter_map(|m| m.conn.snapshot()).collect();
    let online = servers.iter().filter(|m| m.conn.link() == Link::Online).count();
    let started: usize = snaps.iter().map(|s| s.services.iter().filter(|x| x.state == RunState::Started).count()).sum();
    let active: usize = snaps.iter().map(|s| s.services.iter().filter(|x| x.active).count()).sum();
    let pending: u64 = snaps.iter().flat_map(|s| s.printers.iter().flatten()).map(|p| p.pending).sum();
    let stopped_printers = snaps.iter().flat_map(|s| s.printers.iter().flatten()).filter(|p| !p.printing.started()).count();
    let messages: u64 = snaps.iter().flat_map(|s| s.mailboxes.iter().flatten()).map(|m| m.messages).sum();
    let new: u64 = snaps.iter().flat_map(|s| s.mailboxes.iter().flatten()).map(|m| m.new).sum();
    let circuits: Vec<_> = snaps.iter().flat_map(|s| s.circuits.iter().flatten()).collect();
    let up = circuits.iter().filter(|c| matches!(c.status, crate::model::CircuitState::Up { .. })).count();
    let counts = alarms.counts();
    let bad = counts.get(&Severity::Critical).copied().unwrap_or(0) + counts.get(&Severity::Major).copied().unwrap_or(0);
    let v = ui.visuals().clone();
    let items: [(&str, String, String, Option<egui::Color32>, View); 6] = [
        ("Servers online", format!("{online} / {}", servers.len()), if online == servers.len() { "All reachable".into() } else { format!("{} unreachable", servers.len() - online) }, (online < servers.len()).then(|| style::error(&v)), View::Dashboard),
        ("Services started", format!("{started}"), format!("{active} on the active lists"), (started < active).then(|| style::amber(&v)), View::Dashboard),
        ("Print queue", kit::count(pending as f64), if stopped_printers == 0 { "Every printer printing".into() } else { format!("{stopped_printers} printer{} stopped", kit::plural(stopped_printers)) }, (stopped_printers > 0).then(|| style::amber(&v)), View::Dashboard),
        ("Mail held", kit::count(messages as f64), format!("{} unread", kit::count(new as f64)), None, View::Dashboard),
        ("IRS circuits up", format!("{up} / {}", circuits.len()), if circuits.is_empty() { "No circuits".into() } else { format!("{} down", circuits.len() - up) }, (up < circuits.len()).then(|| style::amber(&v)), View::Dashboard),
        ("Alarms", format!("{bad}"), format!("{} open in all", alarms.open().len()), (bad > 0).then(|| style::error(&v)), View::Alarms),
    ];
    ui.columns(items.len(), |cols| {
        for (col, (label, value, note, color, go)) in cols.iter_mut().zip(items) {
            if kit::tile(col, label, &value, &note, color).clicked() && go != View::Dashboard {
                *view = go;
            }
        }
    });
}

fn matrix(ui: &mut egui::Ui, servers: &[Managed], sort: &mut Sort, view: &mut Option<View>) {
    if servers.is_empty() {
        widgets::hint(ui, "Add a server with File › Add Server… to see it here.");
        return;
    }
    let mut headers = vec!["Server"];
    headers.extend(COLUMNS);
    headers.push("Uptime");
    let mut order: Vec<usize> = (0..servers.len()).collect();
    sort.apply(&mut order, |i, c| match c {
        0 => kit::text_key(servers.get(*i).map_or("", |m| m.conn.label.as_str())),
        _ => kit::SortKey::Number(servers.get(*i).and_then(|m| m.conn.snapshot()).map_or(0., |s| s.info.uptime() as f64)),
    });
    let clicked = kit::table(ui, "matrix", &headers, Some(sort), order.len(), None, 400., |r, c, ui| {
        let Some(m) = order.get(r).and_then(|i| servers.get(*i)) else { return };
        let snap = m.conn.snapshot();
        match c {
            0 => {
                let lamp = kit::server_lamp(ui.visuals(), &m.conn.link(), None);
                kit::state(ui, lamp, &m.conn.label);
            }
            c if c <= COLUMNS.len() => {
                let acr = COLUMNS.get(c - 1).copied().unwrap_or("");
                let svc = snap.as_ref().and_then(|s| s.service(acr).cloned());
                let v = ui.visuals().clone();
                match svc {
                    None => widgets::quiet(ui, "—"),
                    Some(x) if !x.active && x.state == RunState::NotRun => widgets::quiet(ui, "Off"),
                    Some(x) => {
                        let color = match x.state {
                            RunState::Started => style::ok(&v),
                            RunState::Stopped => style::amber(&v),
                            RunState::NotRun => style::secondary(&v),
                        };
                        ui.label(RichText::new(x.state.text()).color(color))
                    }
                };
            }
            _ => {
                let up = snap.map(|s| kit::duration(s.info.uptime())).unwrap_or_else(|| "—".into());
                ui.label(up);
            }
        }
    });
    if let Some(i) = clicked.and_then(|r| order.get(r)) {
        *view = Some(View::Server(*i, Page::Services));
    }
}

fn open_alarms(ui: &mut egui::Ui, alarms: &Book, view: &mut Option<View>, servers: &[Managed]) {
    let open = alarms.open();
    if open.is_empty() {
        kit::state(ui, Some(style::ok(ui.visuals())), "Nothing needs attention.");
        return;
    }
    let now = now_unix();
    for a in open.iter().take(8) {
        ui.horizontal(|ui| {
            let c = style::severity(ui.visuals(), a.condition.severity);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(10., 16.), egui::Sense::hover());
            widgets::lamp(ui.painter(), rect.center(), (!a.acknowledged).then_some(c), c);
            let r = ui.add(egui::Label::new(format!("{}: {}", a.server, a.condition.text)).truncate().sense(egui::Sense::click()));
            if r.clicked() {
                if let Some(i) = servers.iter().position(|m| m.conn.label == a.server) {
                    *view = Some(View::Server(i, Page::Overview));
                }
            }
            r.on_hover_text(format!("{} · {} · {}", a.condition.severity.text(), a.condition.source, kit::ago(a.since, now)));
        });
    }
    if open.len() > 8 && ui.link(format!("{} more…", open.len() - 8)).clicked() {
        *view = Some(View::Alarms);
    }
}

/// A trend graph: its title, the series it shows, whether it shows the
/// series' rise per second, and how a value reads.
pub type Chart = (&'static str, &'static str, bool, fn(f64) -> String);

fn trends(ui: &mut egui::Ui, servers: &[Managed], span: Span) {
    let since = now_unix() - span.secs();
    let charts: [Chart; 6] = [
        ("Print queue", "print.pending", false, |v| kit::count(v)),
        ("Boot files sent / s", "boot.sent", true, |v| format!("{v:.2}")),
        ("Serial traffic", "ecs.bytes", true, |v| format!("{}/s", kit::bytes(v))),
        ("Routed packets / s", "irs.packets", true, |v| format!("{v:.1}")),
        ("Mail held", "mail.messages", false, |v| kit::count(v)),
        ("File Service pages used", "fs.pages", false, |v| kit::count(v)),
    ];
    for row in charts.chunks(3) {
        ui.columns(3, |cols| {
            for (col, (title, name, rate, fmt)) in cols.iter_mut().zip(row) {
                widgets::card(col, title, |ui| {
                    let series: Vec<(&str, Vec<(i64, f64)>)> = servers
                        .iter()
                        .map(|m| (m.conn.label.as_str(), m.conn.history(|h| if *rate { h.rate(name, since) } else { h.series(name, since) })))
                        .filter(|(_, s)| !s.is_empty())
                        .collect();
                    kit::graph(ui, 60., &series, fmt);
                    let latest: f64 = series.iter().filter_map(|(_, s)| s.last().map(|x| x.1)).sum();
                    widgets::quiet(ui, RichText::new(format!("Now {} across {} server{}", fmt(latest), series.len(), kit::plural(series.len()))).small());
                });
            }
        });
    }
}
