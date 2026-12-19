//! Every open alarm on every server, with acknowledgement, the ones
//! that cleared, and the thresholds alarms are raised at.

use super::super::kit::{self, Sort};
use super::super::{style, widgets};
use crate::alarms::{Book, Rules, Severity};
use crate::fleet::now_unix;
use eframe::egui::{self, RichText};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Open,
    Cleared,
    Rules,
}

#[derive(Default)]
pub struct State {
    tab: Tab,
    filter: String,
    sort: Sort,
    selected: Option<(String, String)>,
}

pub fn show(ui: &mut egui::Ui, book: &mut Book, rules: &mut Rules, g: &mut super::Global) {
    let s = &mut g.alarms;
    let open = book.open().len();
    kit::header(ui, "Alarms", &format!("{open} open, {} cleared", book.cleared.len()), |ui| {
        if ui.button("Acknowledge All").clicked() {
            let keys: Vec<(String, String)> = book.open().iter().map(|a| (a.server.clone(), a.condition.key.clone())).collect();
            for (srv, k) in keys {
                book.acknowledge(&srv, &k);
            }
        }
        if ui.button("Copy as CSV").clicked() {
            ui.ctx().copy_text(csv(book));
        }
    });
    kit::tabs(ui, &[(Tab::Open, "Open"), (Tab::Cleared, "Cleared"), (Tab::Rules, "Thresholds")], &mut s.tab);
    match s.tab {
        Tab::Open => open_tab(ui, book, s),
        Tab::Cleared => cleared(ui, book, s),
        Tab::Rules => thresholds(ui, rules),
    }
}

fn severity_cell(ui: &mut egui::Ui, sev: Severity, acknowledged: bool) {
    let c = style::severity(ui.visuals(), sev);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10., 16.), egui::Sense::hover());
    widgets::lamp(ui.painter(), rect.center(), (!acknowledged).then_some(c), c);
    ui.label(RichText::new(sev.text()).color(c));
}

fn open_tab(ui: &mut egui::Ui, book: &mut Book, s: &mut State) {
    ui.horizontal(|ui| {
        kit::filter(ui, &mut s.filter, "Filter alarms", 280.);
        let sel = s.selected.clone();
        if ui.add_enabled(sel.is_some(), egui::Button::new("Acknowledge")).clicked() {
            if let Some((srv, k)) = sel {
                book.acknowledge(&srv, &k);
            }
        }
    });
    ui.add_space(6.);
    let now = now_unix();
    let mut rows: Vec<_> = book.open().into_iter().filter(|a| kit::matches(&s.filter, &format!("{} {} {} {}", a.server, a.condition.source, a.condition.text, a.condition.severity.text()))).cloned().collect();
    s.sort.apply(&mut rows, |a, c| match c {
        0 => kit::SortKey::Number(f64::from(a.condition.severity as u8)),
        1 => kit::text_key(&a.server),
        2 => kit::text_key(&a.condition.source),
        3 => kit::text_key(&a.condition.text),
        _ => kit::SortKey::Number(a.since as f64),
    });
    if rows.is_empty() {
        kit::state(ui, Some(style::ok(ui.visuals())), "No open alarms.");
        return;
    }
    let selected = rows.iter().position(|a| s.selected.as_ref().is_some_and(|(srv, k)| *srv == a.server && *k == a.condition.key));
    let clicked = kit::table(ui, "open-alarms", &["Severity", "Server", "Source", "Condition", "Since"], Some(&mut s.sort), rows.len(), selected, ui.available_height() - 8., |r, c, ui| {
        let Some(a) = rows.get(r) else { return };
        match c {
            0 => severity_cell(ui, a.condition.severity, a.acknowledged),
            1 => drop(ui.label(&a.server)),
            2 => drop(ui.label(&a.condition.source)),
            3 => drop(ui.label(&a.condition.text)),
            _ => drop(ui.label(kit::ago(a.since, now)).on_hover_text(kit::stamp(a.since))),
        }
    });
    if let Some(a) = clicked.and_then(|r| rows.get(r)) {
        s.selected = Some((a.server.clone(), a.condition.key.clone()));
    }
}

fn cleared(ui: &mut egui::Ui, book: &Book, s: &mut State) {
    kit::filter(ui, &mut s.filter, "Filter alarms", 280.);
    ui.add_space(6.);
    let rows: Vec<_> = book.cleared.iter().rev().filter(|(a, _)| kit::matches(&s.filter, &format!("{} {} {}", a.server, a.condition.source, a.condition.text))).collect();
    if rows.is_empty() {
        widgets::hint(ui, "No alarm has cleared since the manager started.");
        return;
    }
    kit::table(ui, "cleared-alarms", &["Severity", "Server", "Condition", "Raised", "Cleared"], None, rows.len(), None, ui.available_height() - 8., |r, c, ui| {
        let Some((a, at)) = rows.get(r) else { return };
        match c {
            0 => severity_cell(ui, a.condition.severity, true),
            1 => drop(ui.label(&a.server)),
            2 => drop(ui.label(&a.condition.text)),
            3 => drop(ui.label(kit::stamp(a.since))),
            _ => drop(ui.label(kit::stamp(*at))),
        }
    });
}

fn thresholds(ui: &mut egui::Ui, rules: &mut Rules) {
    widgets::card(ui, "When to raise an alarm", |ui| {
        widgets::hint(ui, "Some alarms always rise: a server that cannot be reached, an active service that is not started, a printer stopped, a volume off line, an automatic circuit that is down. These thresholds set the rest. They apply to every server and are kept with your settings.");
        ui.add_space(6.);
        widgets::form(ui, "rules", |ui| {
            widgets::row(ui, "Drawer full at", |ui| {
                let mut pct = (rules.drawer_full * 100.).round() as u32;
                if ui.add(egui::DragValue::new(&mut pct).range(50..=100).suffix(" %")).changed() {
                    rules.drawer_full = pct as f32 / 100.;
                }
            });
            widgets::row(ui, "Print queue longer than", |ui| {
                ui.add(egui::DragValue::new(&mut rules.queue_long).range(0..=10000).suffix(" documents"));
                widgets::quiet(ui, "0 is never");
            });
            widgets::row(ui, "Unread mail past", |ui| {
                ui.add(egui::DragValue::new(&mut rules.mail_unread).range(0..=100000).suffix(" messages"));
                widgets::quiet(ui, "0 is never");
            });
        });
        widgets::hint(ui, "Changes take effect at once and are saved with your settings.");
    });
}

/// The open alarms as CSV.
pub fn csv(book: &Book) -> String {
    let rows: Vec<Vec<String>> = book
        .open()
        .iter()
        .map(|a| vec![a.condition.severity.text().into(), a.server.clone(), a.condition.source.clone(), a.condition.text.clone(), kit::stamp(a.since), a.acknowledged.to_string()])
        .collect();
    kit::csv(&["Severity", "Server", "Source", "Condition", "Since (UTC)", "Acknowledged"], &rows)
}
