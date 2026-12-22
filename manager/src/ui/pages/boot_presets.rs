//! Adding a boot preset: the set of mappings a kind of machine needs, on
//! the volume that holds its files, with the files still missing and where
//! each can be had.

use super::super::kit::{self, Fetch, Here};
use super::super::{style, widgets};
use super::boot::{chosen_or_prompt, kind_label, number_text};
use crate::model::{BootPreset, PresetFile};
use eframe::egui;
use serde_json::{json, Value};
use std::time::Duration;

/// Where the files of a preset or a profile are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// On the volumes their paths name.
    Named,
    On(String),
}

#[derive(Default)]
pub struct Form {
    list: Fetch<Vec<BootPreset>>,
    chosen: Option<BootPreset>,
    place: Option<Place>,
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
        let id = &self.chosen.as_ref()?.id;
        Some(match self.place.as_ref()? {
            Place::Named => json!({"id": id}),
            Place::On(volume) => json!({"id": id, "volume": volume}),
        })
    }

    /// The form; its files are listed once a preset and a volume are
    /// chosen.
    pub fn show(&mut self, ui: &mut egui::Ui, here: &mut Here) {
        self.list.keep_fresh(here.conn, "boot.presets", json!({}), Duration::from_secs(3600));
        let Some(presets) = self.list.show(ui).cloned() else { return };
        widgets::form(ui, "boot-preset-form", |ui| {
            widgets::row(ui, &t!("boot-preset"), |ui| {
                let shown = self.chosen.as_ref().map(title).unwrap_or_default();
                egui::ComboBox::from_id_salt("boot-preset").width(430.).selected_text(chosen_or_prompt(&shown, shown.clone())).show_ui(ui, |ui| {
                    for p in &presets {
                        if ui.selectable_label(self.chosen.as_ref() == Some(p), title(p)).clicked() {
                            if p.needs_volume && self.place == Some(Place::Named) {
                                self.place = None;
                            }
                            self.chosen = Some(p.clone());
                        }
                    }
                });
            });
            place_row(ui, here, &mut self.place, self.chosen.as_ref().is_none_or(|p| !p.needs_volume));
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

/// The row that asks where the files are; `named` offers the volumes in
/// their paths.
pub(super) fn place_row(ui: &mut egui::Ui, here: &Here, place: &mut Option<Place>, named: bool) {
    widgets::row(ui, &t!("boot-preset-volume"), |ui| {
        let shown = match &*place {
            None => String::new(),
            Some(Place::Named) => t!("boot-preset-volume-named"),
            Some(Place::On(v)) => v.split(':').next().unwrap_or(v).to_string(),
        };
        egui::ComboBox::from_id_salt("boot-preset-volume").width(220.).selected_text(chosen_or_prompt(&shown, shown.clone())).show_ui(ui, |ui| {
            if named {
                ui.selectable_value(place, Some(Place::Named), t!("boot-preset-volume-named"));
            }
            for v in here.snap.volumes.iter().flatten() {
                ui.selectable_value(place, Some(Place::On(v.name.clone())), v.name.split(':').next().unwrap_or(&v.name));
            }
        });
    });
}

pub(super) fn files_table(ui: &mut egui::Ui, files: &[PresetFile]) {
    let headers = [t!("boot-col-type"), t!("boot-col-number"), t!("boot-col-state"), t!("boot-col-file")];
    let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
    kit::table(ui, "boot-preset-files", &headers, None, files.len(), None, 250., |r, c, ui| {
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
