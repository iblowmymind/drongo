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
    fn text(self) -> String {
        match self {
            Span::Minutes15 => t!("dashboard-span-15-minutes"),
            Span::Hour => t!("dashboard-span-hour"),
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
    kit::header(ui, &t!("dashboard-title"), "", |ui| {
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
        // The two cards side by side are as tall as the taller one needed
        // last frame, so their bottoms line up.
        let row = ui.scope_id().with("dashboard-row");
        let height = ui.ctx().data(|d| d.get_temp::<f32>(row)).unwrap_or(0.);
        let mut needed = 0_f32;
        kit::split(ui, 0.68, |ui, side| {
            let ((), n) = match side {
                kit::Side::Left => widgets::card_at_least(ui, &t!("dashboard-services-by-server"), height, |ui| matrix(ui, servers, &mut s.sort, &mut go)),
                kit::Side::Right => widgets::card_at_least(ui, &t!("dashboard-open-alarms"), height, |ui| open_alarms(ui, alarms, &mut go, servers)),
            };
            needed = needed.max(n);
        });
        if (needed - height).abs() > 0.5 {
            ui.ctx().data_mut(|d| d.insert_temp(row, needed));
            ui.ctx().request_repaint();
        }
        if let Some(v) = go {
            *view = v;
        }
        trends(ui, servers, s.span);
    });
}

fn tiles(ui: &mut egui::Ui, servers: &[Managed], alarms: &Book, view: &mut View) {
    let snaps: Vec<_> = servers.iter().filter_map(|m| m.conn.snapshot()).collect();
    let online = servers.iter().filter(|m| m.conn.link() == Link::Online).count();
    let pending: u64 = snaps.iter().flat_map(|s| s.printers.iter().flatten()).map(|p| p.pending).sum();
    let stopped_printers = snaps.iter().flat_map(|s| s.printers.iter().flatten()).filter(|p| !p.printing.started()).count();
    let messages: u64 = snaps.iter().flat_map(|s| s.mailboxes.iter().flatten()).map(|m| m.messages).sum();
    let new: u64 = snaps.iter().flat_map(|s| s.mailboxes.iter().flatten()).map(|m| m.new).sum();
    let counts = alarms.counts();
    let bad = counts.get(&Severity::Critical).copied().unwrap_or(0) + counts.get(&Severity::Major).copied().unwrap_or(0);
    let v = ui.visuals().clone();
    let items: [(String, String, String, Option<egui::Color32>, View); 4] = [
        (
            t!("dashboard-servers-online"),
            t!("dashboard-servers-online-value", online = online, all = servers.len()),
            if online == servers.len() { String::new() } else { t!("dashboard-unreachable", count = servers.len() - online) },
            (online < servers.len()).then(|| style::error(&v)),
            View::Dashboard,
        ),
        (
            t!("dashboard-print-queue"),
            kit::count(pending as f64),
            if stopped_printers == 0 { String::new() } else { t!("dashboard-printers-stopped", count = stopped_printers) },
            (stopped_printers > 0).then(|| style::amber(&v)),
            View::Dashboard,
        ),
        (t!("dashboard-mail-held"), kit::count(messages as f64), if new == 0 { String::new() } else { t!("dashboard-unread", shown = kit::count(new as f64)) }, None, View::Dashboard),
        (
            t!("dashboard-alarms"),
            format!("{bad}"),
            if alarms.open().len() == bad { String::new() } else { t!("dashboard-open-in-all", count = alarms.open().len()) },
            (bad > 0).then(|| style::error(&v)),
            View::Alarms,
        ),
    ];
    ui.columns(items.len(), |cols| {
        for (col, (label, value, note, color, go)) in cols.iter_mut().zip(items) {
            if kit::tile(col, &label, &value, &note, color).clicked() && go != View::Dashboard {
                *view = go;
            }
        }
    });
}

fn matrix(ui: &mut egui::Ui, servers: &[Managed], sort: &mut Sort, view: &mut Option<View>) {
    if servers.is_empty() {
        widgets::hint(ui, &t!("dashboard-no-servers"));
        return;
    }
    let (server, uptime) = (t!("dashboard-column-server"), t!("dashboard-column-uptime"));
    let mut headers = vec![server.as_str()];
    // The services' own acronyms, as the server names them.
    headers.extend(COLUMNS);
    headers.push(uptime.as_str());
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
                    Some(x) if !x.active && x.state == RunState::NotRun => widgets::quiet(ui, t!("dashboard-service-off")),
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
        kit::state(ui, Some(style::ok(ui.visuals())), &t!("dashboard-no-alarms"));
        return;
    }
    let now = now_unix();
    for a in open.iter().take(8) {
        ui.horizontal(|ui| {
            let c = style::severity(ui.visuals(), a.condition.severity);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(10., 16.), egui::Sense::hover());
            widgets::lamp(ui.painter(), rect.center(), (!a.acknowledged).then_some(c), c);
            let r = ui.add(egui::Label::new(t!("dashboard-alarm-line", server = &a.server, text = &a.condition.text)).truncate().sense(egui::Sense::click()));
            if r.clicked() {
                if let Some(i) = servers.iter().position(|m| m.conn.label == a.server) {
                    *view = Some(View::Server(i, Page::Overview));
                }
            }
            r.on_hover_text(t!("dashboard-alarm-detail", severity = a.condition.severity.text(), source = &a.condition.source, since = kit::ago(a.since, now)));
        });
    }
    if open.len() > 8 && ui.link(t!("dashboard-more-alarms", count = open.len() - 8)).clicked() {
        *view = Some(View::Alarms);
    }
}

/// A trend graph: its title, the series it shows, whether it shows the
/// series' rise per second, and how a value reads.
pub type Chart = (String, &'static str, bool, fn(f64) -> String);

fn trends(ui: &mut egui::Ui, servers: &[Managed], span: Span) {
    let since = now_unix() - span.secs();
    let charts: [Chart; 6] = [
        (t!("dashboard-chart-print-queue"), "print.pending", false, |v| kit::count(v)),
        (t!("dashboard-chart-boot-files"), "boot.sent", true, |v| format!("{v:.2}")),
        (t!("dashboard-chart-serial-traffic"), "ecs.bytes", true, |v| t!("dashboard-bytes-per-second", amount = kit::bytes(v))),
        (t!("dashboard-chart-routed-packets"), "irs.packets", true, |v| format!("{v:.1}")),
        (t!("dashboard-chart-mail-held"), "mail.messages", false, |v| kit::count(v)),
        (t!("dashboard-chart-fs-pages"), "fs.pages", false, |v| kit::count(v)),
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
                });
            }
        });
    }
}
