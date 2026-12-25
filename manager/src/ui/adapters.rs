//! The Ethernet adapters of a server's computer, to pick one from.

use super::kit::Fetch;
use crate::fleet::Connection;
use crate::model::Adapter;
use eframe::egui;
use serde_json::json;
use std::time::Duration;

/// How often the list is asked for: an adapter may be plugged in, or
/// what the server lacked installed, while the page is open.
const FRESH: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct State(Fetch<Vec<Adapter>>);

impl State {
    /// Keep the list fresh, while a page shows it.
    pub fn keep(&mut self, conn: &mut Connection) {
        self.0.keep_fresh(conn, "network.adapters", json!({}), FRESH);
    }

    /// Pick one into `name`, or say why there is none.
    pub fn pick(&self, ui: &mut egui::Ui, width: f32, name: &mut String) {
        let Some(list) = self.0.show(ui) else { return };
        // One that is not there now is shown by its name.
        let shown = match list.iter().find(|a| a.name == *name) {
            Some(a) => a.label.clone(),
            None if name.is_empty() => t!("shared-choose"),
            None => name.clone(),
        };
        egui::ComboBox::from_id_salt("ethernet-adapter").width(width).selected_text(shown).show_ui(ui, |ui| {
            for a in list {
                ui.selectable_value(name, a.name.clone(), &a.label);
            }
        });
    }
}
