//! The server log: what each service and the Executive recorded, newest
//! last, followed live; older lines are fetched on request.

use super::super::kit::{self, Fetch, Here};
use super::super::{style, widgets};
use crate::model::LogLine;
use eframe::egui::{self, RichText};
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct State {
    filter: String,
    source: Option<String>,
    follow: bool,
    older: Fetch<Vec<LogLine>>,
    /// Lines fetched from before what polling brought.
    earlier: BTreeMap<i64, LogLine>,
    started: bool,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    if !st.started {
        st.started = true;
        st.follow = true;
    }
    if st.older.poll(here.conn) {
        if let Some(Ok(lines)) = st.older.value.take() {
            for l in lines {
                st.earlier.insert(l.id, l);
            }
        }
    }
    let mut lines: BTreeMap<i64, LogLine> = st.earlier.clone();
    for l in here.conn.log() {
        lines.insert(l.id, l);
    }
    let mut sources: Vec<String> = lines.values().map(|l| l.source.clone()).collect();
    sources.sort();
    sources.dedup();
    let shown: Vec<&LogLine> = lines.values().filter(|l| st.source.as_ref().is_none_or(|s| *s == l.source) && kit::matches(&st.filter, &format!("{} {}", l.source, l.message))).collect();
    kit::header(ui, "Event Log", &format!("{} line{} held", lines.len(), kit::plural(lines.len())), |ui| {
        if ui.button("Copy as CSV").clicked() {
            let rows: Vec<Vec<String>> = shown.iter().map(|l| vec![kit::stamp(l.time), l.source.clone(), l.message.clone()]).collect();
            ui.ctx().copy_text(kit::csv(&["Time (UTC)", "Source", "Message"], &rows));
        }
        let first = lines.keys().next().copied();
        if ui.add_enabled(!st.older.loading() && first.is_some_and(|f| f > 1), egui::Button::new("Load Older")).clicked() {
            if let Some(f) = first {
                st.older.request(here.conn, "server.log", json!({"before": f, "limit": 500}));
            }
        }
        ui.checkbox(&mut st.follow, "Follow");
    });
    ui.horizontal(|ui| {
        kit::filter(ui, &mut st.filter, "Filter messages", 280.);
        egui::ComboBox::from_id_salt("log-source").selected_text(st.source.clone().unwrap_or_else(|| "Every source".into())).show_ui(ui, |ui| {
            ui.selectable_value(&mut st.source, None, "Every source");
            for s in &sources {
                ui.selectable_value(&mut st.source, Some(s.clone()), s);
            }
        });
    });
    ui.add_space(6.);
    if shown.is_empty() {
        widgets::hint(ui, "Nothing logged matches.");
        return;
    }
    let h = ui.available_height() - 8.;
    widgets::list_well(ui, |ui| {
        egui::ScrollArea::vertical().stick_to_bottom(st.follow).max_height(h).auto_shrink([false, false]).show_rows(ui, 20., shown.len(), |ui, range| {
            for l in shown.get(range).unwrap_or_default() {
                ui.horizontal(|ui| {
                    widgets::quiet(ui, RichText::new(kit::stamp(l.time)).monospace());
                    let color = if l.source == "Management" { style::accent(ui.visuals()) } else { ui.visuals().strong_text_color() };
                    ui.add_sized([110., 18.], egui::Label::new(RichText::new(&l.source).color(color)).truncate());
                    ui.add(egui::Label::new(&l.message).truncate());
                });
            }
        });
    });
}
