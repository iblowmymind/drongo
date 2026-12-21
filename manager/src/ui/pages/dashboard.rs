//! The fleet at a glance: who and what is on, every server's services,
//! the open alarms and the traffic.

use super::super::kit::{self, Sort};
use super::super::{style, widgets, Managed, View};
use super::services::Health;
use super::Page;
use crate::alarms::{Book, Severity};
use crate::fleet::{now_unix, Link, Users};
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

/// The services the matrix shows, in order, by the servers' own acronyms.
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
        let mut go = None;
        figures(ui, servers, alarms, &mut go);
        kit::level_split(ui, "dashboard-row", 0.68, |ui, side, height| match side {
            kit::Side::Left => widgets::card_at_least(ui, "", height, |ui| matrix(ui, servers, alarms, &mut s.sort, &mut go)).1,
            kit::Side::Right => widgets::card_at_least(ui, "", height, |ui| open_alarms(ui, alarms, &mut go, servers)).1,
        });
        if let Some(v) = go {
            *view = v;
        }
        let conns: Vec<_> = servers.iter().map(|m| &m.conn).collect();
        super::trends::show(ui, &conns, now_unix() - s.span.secs());
    });
}

fn figures(ui: &mut egui::Ui, servers: &[Managed], alarms: &Book, go: &mut Option<View>) {
    let snaps: Vec<_> = servers.iter().filter_map(|m| m.conn.snapshot()).collect();
    let online = servers.iter().filter(|m| m.conn.link() == Link::Online).count();
    let users = snaps.iter().filter_map(|s| s.users()).reduce(|a, b| Users { filing: a.filing + b.filing, executive: a.executive + b.executive });
    // Only a server that hosts its Ethernet knows who is on it.
    let stations = snaps.iter().filter_map(|s| s.workstations().map(|w| w.len())).reduce(|a, b| a + b);
    let counts = alarms.counts();
    let count = |s: Severity| counts.get(&s).copied().unwrap_or(0);
    let bad = count(Severity::Critical) + count(Severity::Major);
    let other = count(Severity::Minor) + count(Severity::Warning);
    let v = ui.visuals().clone();
    let none = || t!("dashboard-unknown");
    let items = [
        kit::Figure::new(t!("dashboard-servers-online"), t!("dashboard-servers-online-value", online = online, all = servers.len())).color((online < servers.len()).then(|| style::error(&v))),
        kit::Figure::new(t!("dashboard-users"), users.map_or_else(none, |u| u.total().to_string())).note(users.map_or_else(String::new, Users::note)),
        kit::Figure::new(t!("dashboard-workstations"), stations.map_or_else(none, |n| n.to_string())),
        kit::Figure::new(t!("dashboard-alarms"), (bad + other).to_string())
            .note(if bad > 0 && other > 0 { t!("dashboard-alarms-serious", count = bad) } else { String::new() })
            .color(if bad > 0 { Some(style::error(&v)) } else { (other > 0).then(|| style::amber(&v)) })
            .opens(),
    ];
    if kit::figures(ui, &items).is_some() {
        *go = Some(View::Alarms);
    }
}

fn matrix(ui: &mut egui::Ui, servers: &[Managed], alarms: &Book, sort: &mut Sort, view: &mut Option<View>) {
    kit::card_title(ui, &t!("dashboard-services-by-server"), |ui| {
        let legend = [Health::Started, Health::Stopped, Health::Alarm, Health::Disabled].map(|h| (h.lamp(ui.visuals()), h.text()));
        kit::legend(ui, &legend);
    });
    if servers.is_empty() {
        widgets::hint(ui, &t!("dashboard-no-servers"));
        return;
    }
    let (server, uptime) = (t!("dashboard-column-server"), t!("dashboard-column-uptime"));
    let mut headers = vec![server.as_str()];
    headers.extend(COLUMNS);
    headers.push(uptime.as_str());
    let mut order: Vec<usize> = (0..servers.len()).collect();
    sort.apply(&mut order, |i, c| {
        let Some(m) = servers.get(*i) else { return kit::SortKey::Number(0.) };
        let snap = m.conn.snapshot();
        match c {
            0 => kit::text_key(&m.conn.label),
            c if c <= COLUMNS.len() => {
                let service = COLUMNS.get(c - 1).and_then(|a| snap.as_ref()?.service(a));
                kit::SortKey::Number(service.map_or(9., |s| f64::from(Health::of(s, false) as u8)))
            }
            _ => kit::SortKey::Number(snap.map_or(0., |s| s.info.uptime() as f64)),
        }
    });
    let open = alarms.open();
    let clicked = kit::table(ui, "matrix", &headers, Some(sort), order.len(), None, 400., |r, c, ui| {
        let Some(m) = order.get(r).and_then(|i| servers.get(*i)) else { return };
        let snap = m.conn.snapshot();
        match c {
            0 => {
                let lamp = kit::server_lamp(ui.visuals(), &m.conn.link(), None);
                kit::state(ui, lamp, &m.conn.label);
            }
            c if c <= COLUMNS.len() => {
                let acronym = COLUMNS.get(c - 1).copied().unwrap_or("");
                // Under the middle of the heading.
                let heading = egui::WidgetText::from(RichText::new(acronym).small()).into_galley(ui, None, f32::INFINITY, egui::TextStyle::Small);
                let (rect, response) = ui.allocate_exact_size(egui::vec2(heading.size().x, 16.), egui::Sense::hover());
                match snap.as_ref().and_then(|s| s.service(acronym)) {
                    Some(s) => {
                        let alarm = open.iter().find(|a| a.server == m.conn.label && a.condition.service() == Some(acronym));
                        let health = Health::of(s, alarm.is_some());
                        widgets::lamp(ui.painter(), rect.center(), health.lamp(ui.visuals()), style::secondary(ui.visuals()));
                        let why = alarm.map_or_else(|| health.text(), |a| a.condition.text.clone());
                        response.on_hover_text(t!("dashboard-service-state", service = &s.name, state = why));
                    }
                    None => drop(ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "—", egui::TextStyle::Body.resolve(ui.style()), style::secondary(ui.visuals()))),
                }
            }
            _ => drop(ui.label(snap.map_or_else(|| "—".into(), |s| kit::duration(s.info.uptime())))),
        }
    });
    if let Some(i) = clicked.and_then(|r| order.get(r)) {
        *view = Some(View::Server(*i, Page::Services));
    }
}

fn open_alarms(ui: &mut egui::Ui, alarms: &Book, view: &mut Option<View>, servers: &[Managed]) {
    let open = alarms.open();
    kit::card_title(ui, &t!("dashboard-open-alarms"), |ui| {
        if ui.link(t!("dashboard-all-alarms")).clicked() {
            *view = Some(View::Alarms);
        }
    });
    if open.is_empty() {
        kit::state(ui, Some(style::ok(ui.visuals())), &t!("dashboard-no-alarms"));
        return;
    }
    let now = now_unix();
    const SHOWN: usize = 6;
    for a in open.iter().take(SHOWN) {
        ui.horizontal(|ui| {
            let c = style::severity(ui.visuals(), a.condition.severity);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(10., 16.), egui::Sense::hover());
            widgets::lamp(ui.painter(), rect.center(), (!a.acknowledged).then_some(c), c);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::quiet(ui, RichText::new(kit::ago(a.since, now)).small());
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let r = ui.add(egui::Label::new(t!("dashboard-alarm-line", server = &a.server, text = &a.condition.text)).truncate().sense(egui::Sense::click()));
                    if r.clicked() {
                        if let Some(i) = servers.iter().position(|m| m.conn.label == a.server) {
                            let page = Page::ALL.into_iter().find(|p| p.service().is_some() && p.service() == a.condition.service()).unwrap_or(Page::Overview);
                            *view = Some(View::Server(i, page));
                        }
                    }
                    r.on_hover_text(t!("dashboard-alarm-detail", severity = a.condition.severity.text(), source = &a.condition.source, since = kit::ago(a.since, now)));
                });
            });
        });
    }
    if open.len() > SHOWN && ui.link(t!("dashboard-more-alarms", count = open.len() - SHOWN)).clicked() {
        *view = Some(View::Alarms);
    }
}
