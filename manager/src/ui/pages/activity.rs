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
    kit::header(ui, "Activity", "Changes made from this manager since it started", |ui| {
        if ui.button("Copy as CSV").clicked() {
            let r: Vec<Vec<String>> = rows.iter().map(|a| vec![kit::stamp(a.time), a.server.clone(), a.method.clone(), a.params.clone(), a.outcome.clone().err().unwrap_or_else(|| "done".into())]).collect();
            ui.ctx().copy_text(kit::csv(&["Time (UTC)", "Server", "Method", "Parameters", "Outcome"], &r));
        }
    });
    kit::filter(ui, &mut s.filter, "Filter by server, method or parameter", 320.);
    ui.add_space(6.);
    if rows.is_empty() {
        widgets::hint(ui, "Nothing changed yet. Every change made here is listed, with how it went; each server also records them in its own Event Log under the token's name.");
        return;
    }
    kit::table(ui, "activity", &["Time", "Server", "Method", "Parameters", "Outcome"], None, rows.len(), None, ui.available_height() - 8., |r, c, ui| {
        let Some(a) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(kit::stamp(a.time))),
            1 => drop(ui.label(&a.server)),
            2 => drop(ui.label(RichText::new(&a.method).monospace())),
            3 => drop(ui.add(egui::Label::new(RichText::new(&a.params).monospace()).truncate())),
            _ => match &a.outcome {
                Ok(()) => drop(ui.label(RichText::new("Done").color(style::ok(ui.visuals())))),
                Err(e) => drop(ui.add(egui::Label::new(RichText::new(e).color(style::error(ui.visuals()))).truncate())),
            },
        }
    });
}
