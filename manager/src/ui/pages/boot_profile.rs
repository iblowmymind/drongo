//! Adding the mappings of a BootService.profile on this computer: the
//! volume that holds its files, and which of them are there. The profile
//! of a Services boot server gives plain file names, which the server
//! finds on the volume chosen.

use super::super::kit::{self, Fetch, Here};
use super::super::{style, widgets};
use super::boot_presets::{files_table, place_row, Place};
use crate::model::ProfileFiles;
use eframe::egui;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

#[derive(Default)]
pub struct Form {
    path: String,
    /// The profile at the path `path` had when it was read.
    read: Option<(String, Result<String, String>)>,
    place: Option<Place>,
    files: Fetch<ProfileFiles>,
    /// What `files` was asked for.
    asked: Option<Value>,
}

/// Whether some of a profile's files name no volume, so one must be chosen.
fn needs_volume(profile: &str) -> bool {
    let files = profile.split(['\r', '\n']).filter_map(|l| l.trim().strip_prefix("Key:")?.split_whitespace().nth(3));
    files.into_iter().any(|f| !f.starts_with('['))
}

impl Form {
    fn text(&self) -> Option<&str> {
        self.read.as_ref()?.1.as_deref().ok()
    }

    fn params(&self) -> Option<Value> {
        let text = self.text()?;
        Some(match self.place.as_ref()? {
            Place::Named => json!({"text": text}),
            Place::On(volume) => json!({"text": text, "volume": volume}),
        })
    }

    fn read(&mut self) {
        let path = self.path.trim();
        if self.read.as_ref().is_some_and(|(read, _)| read == path) {
            return;
        }
        let file = Path::new(path);
        // A path still being typed is not yet a mistake.
        self.read = file.is_file().then(|| (path.to_string(), kit::read_file(file).map(|b| String::from_utf8_lossy(&b).into_owned())));
        if self.place == Some(Place::Named) && self.text().is_some_and(needs_volume) {
            self.place = None;
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, here: &mut Here) {
        widgets::form(ui, "boot-profile-form", |ui| {
            widgets::row(ui, &t!("boot-profile-path"), |ui| {
                ui.add(widgets::text_edit(&mut self.path).desired_width(430.));
                if ui.button(t!("boot-browse-fs")).clicked() {
                    if let Some(p) = kit::pick_file(&t!("boot-profile-pick")) {
                        self.path = p.display().to_string();
                    }
                }
            });
            self.read();
            let named = !self.text().is_some_and(needs_volume);
            place_row(ui, here, &mut self.place, named);
        });
        if let Some((_, Err(why))) = &self.read {
            widgets::warning(ui, why);
        }
        let Some(params) = self.params() else { return };
        if self.asked.as_ref() != Some(&params) {
            self.files = Fetch::default();
            self.asked = Some(params.clone());
        }
        // Files imported meanwhile show up here.
        self.files.keep_fresh(here.conn, "boot.profile.files", params, Duration::from_secs(5));
        ui.add_space(style::GAP);
        let Some(found) = self.files.show(ui) else { return };
        files_table(ui, &found.files);
        let out = found.files.iter().filter(|f| !f.entry.name.starts_with('[')).count();
        if out > 0 {
            ui.add_space(4.);
            kit::state(ui, Some(style::amber(ui.visuals())), &t!("boot-profile-left-out", count = out));
        }
        if !found.problems.is_empty() {
            ui.add_space(4.);
            ui.scope(|ui| kit::state(ui, Some(style::amber(ui.visuals())), &t!("boot-profile-problems", count = found.problems.len()))).response.on_hover_text(found.problems.join("\n"));
        }
    }

    /// What adding it takes, once some of its files can be mapped.
    pub fn ready(&self) -> Option<(String, Value)> {
        self.files.ok()?.files.iter().any(|f| f.entry.name.starts_with('[')).then_some(())?;
        let name = Path::new(self.path.trim()).file_name()?.to_string_lossy().into_owned();
        Some((name, self.params()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_of_plain_names_needs_a_volume_and_one_of_full_paths_does_not() {
        assert!(needs_volume("[Boot Service]\r-- Germs\rKey: DLion Germ 25200000030 DLion.germ\r"));
        assert!(needs_volume("Key: Alto Boot 10 <Murray>NetExec.boot\n"));
        assert!(!needs_volume("-- mine\nKey: DLion Germ 25200000030 [Cyan]<Boot>DLion.germ\n"));
    }
}
