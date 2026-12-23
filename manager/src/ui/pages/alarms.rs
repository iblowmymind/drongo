//! Every open alarm on every server, with acknowledgement, and the ones
//! that cleared; below, what the server logged about the one chosen.
//! Alarm thresholds live in Settings.

use super::super::grid::{Col, Grid};
use super::super::kit::{self, Confirm, Sort};
use super::super::{frame, widgets, Managed, View};
use super::dashboard::{domain_choice, domain_of, page_of, severity};
use super::log;
use crate::alarms::{Alarm, Book, Severity};
use crate::fleet::now_unix;
use eframe::egui;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Open,
    Cleared,
}

#[derive(Default)]
pub struct State {
    tab: Tab,
    filter: String,
    severity: Option<Severity>,
    domain: String,
    /// Worst first until a heading is clicked.
    sort: Option<Sort>,
    /// The alarm chosen: its server's label and its key.
    selected: Option<(String, String)>,
}

/// An alarm as a row: its server's name, and when it cleared.
struct Row {
    server: String,
    alarm: Alarm,
    cleared: Option<i64>,
}

/// The page; what it says in the status bar.
pub fn show(ui: &mut egui::Ui, servers: &[Managed], book: &mut Book, g: &mut super::Global, view: &mut View, confirm: &mut Option<Confirm>) -> Vec<String> {
    let s = &mut g.alarms;
    let of = |a: &Alarm| servers.iter().find(|m| m.conn.label == a.server);
    let row = |a: &Alarm, cleared| Row { server: of(a).map_or_else(|| a.server.clone(), Managed::name), alarm: a.clone(), cleared };
    let mut rows: Vec<Row> = match s.tab {
        Tab::Open => book.open().into_iter().map(|a| row(a, None)).collect(),
        Tab::Cleared => book.cleared.iter().rev().map(|(a, at)| row(a, Some(*at))).collect(),
    };
    let open = book.open();
    let (all, acknowledged) = (open.len(), open.iter().filter(|a| a.acknowledged.is_some()).count());
    rows.retain(|r| {
        let c = &r.alarm.condition;
        s.severity.is_none_or(|x| x == c.severity) && (s.domain.is_empty() || of(&r.alarm).is_some_and(|m| domain_of(m) == s.domain)) && kit::matches(&s.filter, &format!("{} {} {}", r.server, c.source, c.text))
    });
    if let Some(sort) = s.sort {
        sort.apply(&mut rows, |r, c| match c {
            0 => kit::SortKey::Number(f64::from(r.alarm.condition.severity as u8)),
            1 => kit::text_key(&r.server),
            2 => kit::text_key(&r.alarm.condition.source),
            3 => kit::text_key(&r.alarm.condition.text),
            4 => kit::SortKey::Number(r.alarm.since as f64),
            _ => kit::SortKey::Number(r.cleared.or(r.alarm.acknowledged).unwrap_or(0) as f64),
        });
    }
    frame::title(ui, &t!("alarms-page-title"), |ui| {
        frame::right(ui, |ui| {
            if ui.add_enabled(!rows.is_empty(), egui::Button::new(t!("alarms-page-copy-csv"))).clicked() {
                ui.ctx().copy_text(csv(&rows, s.tab));
            }
        });
    });
    if frame::tabs(ui, &[frame::Tab::new(Tab::Open, t!("alarms-page-tab-open")).count(all), frame::Tab::new(Tab::Cleared, t!("alarms-page-tab-cleared")).count(book.cleared.len())], &mut s.tab) {
        s.selected = None;
        s.sort = None;
        return Vec::new();
    }
    let is = |r: &Row, k: &(String, String)| r.alarm.server == k.0 && r.alarm.condition.key == k.1;
    let mut chosen = s.selected.as_ref().and_then(|k| rows.iter().position(|r| is(r, k)));
    let mut acknowledge = Vec::new();
    frame::bar(ui, |ui| {
        if s.tab == Tab::Open {
            let one = chosen.and_then(|i| rows.get(i)).filter(|r| r.alarm.acknowledged.is_none());
            if ui.add_enabled(one.is_some(), egui::Button::new(t!("alarms-page-acknowledge"))).clicked() {
                acknowledge.extend(one);
            }
            if ui.add_enabled(rows.iter().any(|r| r.alarm.acknowledged.is_none()), egui::Button::new(t!("alarms-page-acknowledge-all"))).clicked() {
                acknowledge.extend(rows.iter());
            }
        }
        frame::right(ui, |ui| {
            domain_choice(ui, servers, &mut s.domain);
            let mut severities = vec![(None, t!("alarms-page-all-severities"))];
            severities.extend([Severity::Critical, Severity::Major, Severity::Minor, Severity::Warning].map(|x| (Some(x), x.text())));
            frame::choice(ui, "severity", 110., &mut s.severity, &severities);
            kit::filter(ui, &mut s.filter, &t!("alarms-page-filter"), 220.);
        });
    });
    for r in acknowledge {
        book.acknowledge(&r.alarm.server, &r.alarm.condition.key, now_unix());
    }
    if let Some(r) = chosen.and_then(|i| rows.get(i)) {
        frame::pane(ui, frame::At::Bottom, "alarm", 190., |ui| about(ui, servers, r, view, confirm));
    }
    if all == 0 && s.tab == Tab::Open {
        kit::nothing(ui, &t!("alarms-page-none-open"));
        return Vec::new();
    }
    let last = if s.tab == Tab::Open { t!("alarms-page-column-acknowledged") } else { t!("alarms-page-column-cleared") };
    let columns = [
        Col::new(t!("alarms-page-column-severity"), 96.),
        Col::new(t!("alarms-page-column-server"), 190.),
        Col::new(t!("alarms-page-column-source"), 260.),
        Col::rest(t!("alarms-page-column-condition")),
        Col::new(t!("alarms-page-column-since"), 76.).right(),
        Col::new(last, 104.).right(),
    ];
    let mut marked = s.sort.unwrap_or(Sort { column: usize::MAX, descending: false });
    let clicked = Grid::new("alarms", &columns).sort(&mut marked).selected(chosen).show(ui, rows.len(), |r, c, ui| {
        let Some(row) = rows.get(r) else { return };
        let a = &row.alarm;
        match c {
            0 => severity(ui, a),
            1 => drop(ui.label(&row.server)),
            2 => drop(ui.label(&a.condition.source).on_hover_text(&a.condition.source)),
            3 => drop(ui.label(widgets::strong(ui, &a.condition.text)).on_hover_text(&a.condition.text)),
            4 => drop(ui.label(kit::when(a.since)).on_hover_text(kit::stamp(a.since))),
            _ => {
                if let Some(at) = row.cleared.or(a.acknowledged) {
                    widgets::quiet(ui, kit::when(at)).on_hover_text(kit::stamp(at));
                }
            }
        }
    });
    if clicked.heading.is_some() {
        s.sort = Some(marked);
    }
    if clicked.row.is_some() {
        chosen = clicked.row;
    }
    s.selected = chosen.and_then(|i| rows.get(i)).map(|r| (r.alarm.server.clone(), r.alarm.condition.key.clone()));
    if clicked.double {
        if let Some((i, r)) = chosen.and_then(|i| rows.get(i)).and_then(|r| Some((servers.iter().position(|m| m.conn.label == r.alarm.server)?, r))) {
            *view = View::Server(i, page_of(&r.alarm));
        }
    }
    vec![t!("alarms-page-status", open = all, acknowledged = acknowledged)]
}

/// The chosen alarm: what its server logged about it, the way to the page
/// it is about, and for a damaged database the way to put it back.
fn about(ui: &mut egui::Ui, servers: &[Managed], r: &Row, view: &mut View, confirm: &mut Option<Confirm>) {
    let c = &r.alarm.condition;
    let Some((i, m)) = servers.iter().enumerate().find(|(_, m)| m.conn.label == r.alarm.server) else { return frame::band(ui, &c.text, |_| {}) };
    let page = page_of(&r.alarm);
    frame::band(ui, &c.text, |ui| {
        frame::right(ui, |ui| {
            if ui.button(t!("alarms-page-open-page", page = page.label())).clicked() {
                *view = View::Server(i, page);
            }
            let snap = m.conn.snapshot().filter(|_| r.cleared.is_none());
            if let Some(d) = snap.as_ref().and_then(|s| c.restorable(s)) {
                if kit::button(ui, m.conn.can("databases.restore"), &t!("alarms-page-restore")) {
                    *confirm = Some(restore(m, d));
                }
            }
        });
    });
    let service = c.service().and_then(|a| m.conn.snapshot()?.service(a).map(|s| s.name.clone())).unwrap_or_default();
    log::table(ui, "alarm-events", &events_about(&m.conn.log(), &c.source, &service), None);
}

/// The question before a damaged database's last good copy is put back.
fn restore(m: &Managed, d: &crate::model::DamagedDatabase) -> Confirm {
    let made = d.copy.map(kit::stamp).unwrap_or_default();
    Confirm {
        title: t!("alarms-page-restore-title", database = &d.title),
        text: t!("alarms-page-restore-text", made = made),
        button: t!("alarms-page-restore-button"),
        destructive: true,
        server: m.conn.label.clone(),
        calls: vec![("databases.restore".into(), serde_json::json!({"database": d.path}))],
        done: t!("alarms-page-restore-done", database = &d.title),
        forget: None,
    }
}

/// The events naming what an alarm is about; when there are none, what
/// its service logged.
fn events_about(log: &[crate::model::LogLine], source: &str, service: &str) -> Vec<log::Event> {
    let names = |l: &&crate::model::LogLine| !source.is_empty() && l.message.contains(source);
    let named = log::events(log.iter().rev().filter(names));
    if named.is_empty() { log::events(log.iter().rev().filter(|l| l.source == service)) } else { named }
}

fn csv(rows: &[Row], tab: Tab) -> String {
    let last = if tab == Tab::Open { t!("alarms-page-column-acknowledged") } else { t!("alarms-page-column-cleared") };
    let headers = [t!("alarms-page-column-severity"), t!("alarms-page-column-server"), t!("alarms-page-column-source"), t!("alarms-page-column-condition"), t!("alarms-page-column-since"), last];
    let rows: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            let c = &r.alarm.condition;
            vec![c.severity.text(), r.server.clone(), c.source.clone(), c.text.clone(), kit::stamp(r.alarm.since), r.cleared.or(r.alarm.acknowledged).map(kit::stamp).unwrap_or_default()]
        })
        .collect();
    kit::csv(&headers.each_ref().map(String::as_str), &rows)
}
