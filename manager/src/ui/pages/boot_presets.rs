//! Adding a boot preset: the set of mappings a kind of machine needs, on
//! the folder that holds its files, with the files still missing and where
//! each can be had.

use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here};
use super::super::entries::{self, Takes};
use super::super::{style, widgets};
use super::boot::{chosen_or_prompt, kind_label, number_text};
use crate::model::{BootPreset, PresetFile};
use eframe::egui;
use serde_json::{json, Value};
use std::time::Duration;
use crate::host::Instant;

/// How long typing has to stop before the server is asked.
const SETTLED: Duration = Duration::from_millis(400);

/// Where the files of a preset or a profile are, as typed:
/// `[Volume]<Drawer>Folder>`, or empty for where their own paths say.
#[derive(Default)]
pub(super) struct Place {
    text: String,
    /// What was typed last, and since when.
    typed: Option<(String, Instant)>,
}

impl Place {
    /// The row that asks for it.
    pub fn row(&mut self, ui: &mut egui::Ui, here: &mut Here) {
        widgets::row(ui, &t!("boot-preset-place"), |ui| entries::field_with(ui, here, &mut self.text, 430., Takes::Folder, "[Volume]<Drawer>Folder>"));
        let now = self.text.trim();
        if self.typed.as_ref().is_none_or(|(typed, _)| typed != now) {
            self.typed = Some((now.to_string(), Instant::now()));
            ui.ctx().request_repaint_after(SETTLED);
        }
    }

    /// `params` with the place in them, once it is typed; `needed` when the
    /// files' own paths do not say where they are.
    pub fn params(&self, mut params: Value, needed: bool) -> Option<Value> {
        let (text, since) = self.typed.as_ref()?;
        if text.is_empty() {
            return (!needed).then_some(params);
        }
        *params.get_mut("place")? = json!(text);
        (since.elapsed() >= SETTLED).then_some(params)
    }
}

#[derive(Default)]
pub struct Form {
    list: Fetch<Vec<BootPreset>>,
    chosen: Option<BootPreset>,
    place: Place,
    files: Fetch<Vec<PresetFile>>,
    /// What `files` was asked for.
    asked: Option<Value>,
}

fn title(p: &BootPreset) -> String {
    format!("{} · {}", p.machine, p.label)
}

impl Form {
    /// The parameters of `boot.preset.files` and `boot.preset.add`, once
    /// everything is chosen.
    fn params(&self) -> Option<Value> {
        let p = self.chosen.as_ref()?;
        self.place.params(json!({"id": p.id, "place": ""}), p.needs_volume)
    }

    /// The form; its files are listed once a preset is chosen and where
    /// they are is known.
    pub fn show(&mut self, ui: &mut egui::Ui, here: &mut Here) {
        self.list.keep_fresh(here.conn, "boot.presets", json!({}), Duration::from_secs(3600));
        let Some(presets) = self.list.show(ui).cloned() else { return };
        widgets::form(ui, "boot-preset-form", |ui| {
            widgets::row(ui, &t!("boot-preset"), |ui| {
                let shown = self.chosen.as_ref().map(title).unwrap_or_default();
                egui::ComboBox::from_id_salt("boot-preset").width(430.).selected_text(chosen_or_prompt(&shown, shown.clone())).show_ui(ui, |ui| {
                    for p in &presets {
                        if ui.selectable_label(self.chosen.as_ref() == Some(p), title(p)).clicked() {
                            self.chosen = Some(p.clone());
                        }
                    }
                });
            });
            self.place.row(ui, here);
        });
        let Some(params) = self.params() else { return };
        if self.asked.as_ref() != Some(&params) {
            self.files = Fetch::default();
            self.asked = Some(params.clone());
        }
        // Files imported meanwhile show up here.
        self.files.keep_fresh(here.conn, "boot.preset.files", params, Duration::from_secs(5));
        ui.add_space(style::GAP);
        if let Some(files) = self.files.show(ui) {
            files_table(ui, files);
            missing(ui, files);
        }
    }

    /// What adding it takes, once its files have been shown.
    pub fn ready(&self) -> Option<(String, Value)> {
        self.files.ok()?;
        Some((title(self.chosen.as_ref()?), self.params()?))
    }
}

pub(super) fn files_table(ui: &mut egui::Ui, files: &[PresetFile]) {
    let columns = [Col::new(t!("boot-col-type"), 90.), Col::new(t!("boot-col-number"), 80.), Col::new(t!("boot-col-state"), 90.), Col::rest(t!("boot-col-file"))];
    Grid::new("boot-preset-files", &columns).fit(250.).show(ui, files.len(), |r, c, ui| {
        let Some(f) = files.get(r) else { return };
        match c {
            0 => drop(ui.label(kind_label(&f.entry.kind))),
            1 => drop(ui.label(number_text(&f.entry))),
            2 if f.entry.here => kit::state(ui, Some(style::ok(ui.visuals())), &t!("boot-state-ready")),
            2 => kit::state(ui, Some(style::error(ui.visuals())), &t!("boot-state-missing")),
            _ => {
                let r = ui.add(egui::Label::new(&f.entry.name).truncate());
                if let Some(now) = f.replaced() {
                    r.on_hover_text(t!("boot-preset-replaces", file = now));
                }
            }
        }
    });
    let replaced = files.iter().filter(|f| f.replaced().is_some()).count();
    if replaced > 0 {
        ui.add_space(4.);
        kit::state(ui, Some(style::amber(ui.visuals())), &t!("boot-preset-replaced", count = replaced));
    }
}

/// The places files are missing from, each with how many and its address.
fn sources(files: &[PresetFile]) -> Vec<(Option<&crate::model::PresetSource>, usize)> {
    let mut out: Vec<(Option<&crate::model::PresetSource>, usize)> = Vec::new();
    let mut names: Vec<&str> = Vec::new();
    for f in files.iter().filter(|f| !f.entry.here) {
        // One file can have several numbers.
        if names.contains(&f.entry.name.as_str()) {
            continue;
        }
        names.push(&f.entry.name);
        match out.iter_mut().find(|(s, _)| *s == f.from.as_ref()) {
            Some((_, n)) => *n += 1,
            None => out.push((f.from.as_ref(), 1)),
        }
    }
    out
}

fn missing(ui: &mut egui::Ui, files: &[PresetFile]) {
    let sources = sources(files);
    if sources.is_empty() {
        return;
    }
    ui.add_space(style::GAP);
    ui.label(t!("boot-preset-import"));
    for (from, count) in sources {
        ui.horizontal(|ui| match from {
            Some(s) => {
                ui.label(t!("boot-preset-from", count = count));
                ui.hyperlink_to(&s.place, &s.url).on_hover_text(&s.url);
            }
            None => drop(ui.label(t!("boot-preset-own", count = count))),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_server_is_asked_for_a_place_once_typing_stops_and_for_none_only_when_the_paths_say_it() {
        let place = |text: &str, ago: Duration| Place { text: text.into(), typed: Instant::now().checked_sub(ago).map(|t| (text.to_string(), t)) };
        let ask = |p: Place, needed| p.params(json!({"id": "x", "place": ""}), needed);
        assert_eq!(ask(place("[Cyan]<Boot>", SETTLED), true), Some(json!({"id": "x", "place": "[Cyan]<Boot>"})));
        assert_eq!(ask(place("[Cyan]<Bo", Duration::ZERO), true), None, "still typing");
        assert_eq!(ask(place("", SETTLED), true), None);
        assert_eq!(ask(place("", SETTLED), false), Some(json!({"id": "x", "place": ""})));
    }

    #[test]
    fn missing_files_are_counted_once_by_the_place_they_can_be_had() {
        let file = |name: &str, here: bool, place: Option<&str>| {
            json!({"number": 1, "xns": false, "name": name, "here": here, "from": place.map(|p| json!({"place": p, "url": "https://x"}))})
        };
        let files: Vec<PresetFile> = crate::model::parse(
            "boot.preset.files",
            json!([file("a", false, Some("P")), file("a", false, Some("P")), file("b", true, Some("P")), file("c", false, None), file("d", false, Some("P"))]),
        )
        .unwrap_or_default();
        let found: Vec<(Option<&str>, usize)> = sources(&files).iter().map(|(s, n)| (s.map(|s| s.place.as_str()), *n)).collect();
        assert_eq!(found, [(Some("P"), 2), (None, 1)]);
    }
}
