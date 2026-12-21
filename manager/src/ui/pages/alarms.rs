//! Every open alarm on every server, with acknowledgement, and the ones
//! that cleared.  Alarm thresholds live in Preferences.

use super::super::kit::{self, Sort};
use super::super::{style, widgets};
use crate::alarms::{Book, Severity};
use crate::fleet::now_unix;
use eframe::egui::{self, RichText};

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
    sort: Sort,
    selected: Option<(String, String)>,
}

pub fn show(ui: &mut egui::Ui, book: &mut Book, g: &mut super::Global) {
    let s = &mut g.alarms;
    let open_count = book.open().len();
    let cleared_count = book.cleared.len();
    let note = if open_count > 0 { t!("alarms-page-open-count", count = open_count) } else { String::new() };
    kit::header(ui, &t!("alarms-page-title"), &note, |ui| {
        if ui.add_enabled(open_count > 0, egui::Button::new(t!("alarms-page-acknowledge-all"))).clicked() {
            let keys: Vec<(String, String)> = book.open().iter().map(|a| (a.server.clone(), a.condition.key.clone())).collect();
            for (srv, k) in keys {
                book.acknowledge(&srv, &k);
            }
        }
        if ui.button(t!("alarms-page-copy-csv")).clicked() {
            ui.ctx().copy_text(csv(book));
        }
    });
    let open_lbl = format!("{} ({open_count})", t!("alarms-page-tab-open"));
    let cleared_lbl = format!("{} ({cleared_count})", t!("alarms-page-tab-cleared"));
    kit::tabs(ui, &[(Tab::Open, open_lbl.as_str()), (Tab::Cleared, cleared_lbl.as_str())], &mut s.tab);
    match s.tab {
        Tab::Open => open_tab(ui, book, s),
        Tab::Cleared => cleared(ui, book, s),
    }
}

fn severity_cell(ui: &mut egui::Ui, sev: Severity, acknowledged: bool) {
    let c = style::severity(ui.visuals(), sev);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10., 16.), egui::Sense::hover());
    widgets::lamp(ui.painter(), rect.center(), (!acknowledged).then_some(c), c);
    ui.label(RichText::new(sev.text()).color(c));
}

fn open_tab(ui: &mut egui::Ui, book: &mut Book, s: &mut State) {
    widgets::card(ui, "", |ui| {
        ui.horizontal(|ui| {
            kit::filter(ui, &mut s.filter, &t!("alarms-page-filter"), 280.);
            let sel = s.selected.clone();
            if ui.add_enabled(sel.is_some(), egui::Button::new(t!("alarms-page-acknowledge"))).clicked() {
                if let Some((srv, k)) = sel {
                    book.acknowledge(&srv, &k);
                }
            }
        });
        ui.add_space(4.);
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
            kit::state(ui, Some(style::ok(ui.visuals())), &t!("alarms-page-none-open"));
            return;
        }
        let selected = rows.iter().position(|a| s.selected.as_ref().is_some_and(|(srv, k)| *srv == a.server && *k == a.condition.key));
        let headers = [t!("alarms-page-column-severity"), t!("alarms-page-column-server"), t!("alarms-page-column-source"), t!("alarms-page-column-condition"), t!("alarms-page-column-since")];
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        let height = (ui.available_height() - 16.).max(160.);
        let clicked = kit::table(ui, "open-alarms", &headers, Some(&mut s.sort), rows.len(), selected, height, |r, c, ui| {
            let Some(a) = rows.get(r) else { return };
            match c {
                0 => severity_cell(ui, a.condition.severity, a.acknowledged),
                1 => drop(ui.label(widgets::strong(ui, &a.server))),
                2 => drop(ui.label(&a.condition.source)),
                3 => drop(ui.label(&a.condition.text)),
                _ => drop(ui.label(kit::ago(a.since, now)).on_hover_text(kit::stamp(a.since))),
            }
        });
        if let Some(a) = clicked.and_then(|r| rows.get(r)) {
            s.selected = Some((a.server.clone(), a.condition.key.clone()));
        }
    });
}

fn cleared(ui: &mut egui::Ui, book: &Book, s: &mut State) {
    widgets::card(ui, "", |ui| {
        kit::filter(ui, &mut s.filter, &t!("alarms-page-filter"), 280.);
        ui.add_space(4.);
        let rows: Vec<_> = book.cleared.iter().rev().filter(|(a, _)| kit::matches(&s.filter, &format!("{} {} {}", a.server, a.condition.source, a.condition.text))).collect();
        if rows.is_empty() {
            widgets::hint(ui, &t!("alarms-page-none-cleared"));
            return;
        }
        let headers = [t!("alarms-page-column-severity"), t!("alarms-page-column-server"), t!("alarms-page-column-condition"), t!("alarms-page-column-raised"), t!("alarms-page-column-cleared")];
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        let height = (ui.available_height() - 16.).max(160.);
        kit::table(ui, "cleared-alarms", &headers, None, rows.len(), None, height, |r, c, ui| {
            let Some((a, at)) = rows.get(r) else { return };
            match c {
                0 => severity_cell(ui, a.condition.severity, true),
                1 => drop(ui.label(widgets::strong(ui, &a.server))),
                2 => drop(ui.label(&a.condition.text)),
                3 => drop(ui.label(kit::stamp(a.since))),
                _ => drop(ui.label(kit::stamp(*at))),
            }
        });
    });
}

/// The open alarms as CSV.
pub fn csv(book: &Book) -> String {
    let rows: Vec<Vec<String>> = book
        .open()
        .iter()
        .map(|a| vec![a.condition.severity.text(), a.server.clone(), a.condition.source.clone(), a.condition.text.clone(), kit::stamp(a.since), a.acknowledged.to_string()])
        .collect();
    let headers = [
        t!("alarms-page-column-severity"),
        t!("alarms-page-column-server"),
        t!("alarms-page-column-source"),
        t!("alarms-page-column-condition"),
        t!("alarms-page-column-since"),
        t!("alarms-page-column-acknowledged"),
    ];
    let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
    kit::csv(&headers, &rows)
}
