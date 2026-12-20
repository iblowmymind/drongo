//! Every change made through the manager, on every server, newest first.

use super::super::kit::{self};
use super::super::{style, widgets, Managed};
use eframe::egui::{self, RichText};

#[derive(Default)]
pub struct State {
    filter: String,
}

pub fn show(ui: &mut egui::Ui, servers: &[Managed], g: &mut super::Global) {
    let s = &mut g.activity;
    let mut all: Vec<_> = servers.iter().flat_map(|m| m.conn.activity()).collect();
    all.sort_by_key(|a| std::cmp::Reverse(a.time));
    let rows: Vec<_> = all.iter().filter(|a| kit::matches(&s.filter, &format!("{} {} {}", a.server, a.method, a.params))).collect();
    let headers = [t!("activity-column-time"), t!("activity-column-server"), t!("activity-column-method"), t!("activity-column-parameters"), t!("activity-column-outcome")];
    let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
    kit::header(ui, &t!("activity-title"), "", |ui| {
        if ui.button(t!("activity-copy-csv")).clicked() {
            let r: Vec<Vec<String>> = rows.iter().map(|a| vec![kit::stamp(a.time), a.server.clone(), a.method.clone(), a.params.clone(), a.outcome.clone().err().unwrap_or_else(|| t!("activity-outcome-done"))]).collect();
            ui.ctx().copy_text(kit::csv(&headers, &r));
        }
    });
    kit::filter(ui, &mut s.filter, &t!("activity-filter"), 320.);
    ui.add_space(6.);
    if rows.is_empty() {
        widgets::hint(ui, &t!("activity-empty"));
        return;
    }
    kit::table(ui, "activity", &headers, None, rows.len(), None, ui.available_height() - 8., |r, c, ui| {
        let Some(a) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(kit::stamp(a.time))),
            1 => drop(ui.label(&a.server)),
            2 => drop(ui.label(RichText::new(&a.method).monospace())),
            3 => drop(ui.add(egui::Label::new(RichText::new(&a.params).monospace()).truncate())),
            _ => match &a.outcome {
                Ok(()) => drop(ui.label(RichText::new(t!("activity-done")).color(style::ok(ui.visuals())))),
                Err(e) => drop(ui.add(egui::Label::new(RichText::new(e).color(style::error(ui.visuals()))).truncate())),
            },
        }
    });
}
