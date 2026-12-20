//! The manager's own preferences.  Returns true when one changed.

use super::super::kit;
use super::super::widgets;
use crate::saved::{Appearance, Settings};
use eframe::egui;
use std::path::Path;

/// `file` is where settings are kept; `appearance` offers the light/dark
/// choice (not when the manager is inside another program's window).
pub fn show(ui: &mut egui::Ui, s: &mut Settings, file: Option<&Path>, appearance: bool) -> bool {
    let before = s.clone();
    kit::header(ui, "Preferences", "", |_| {});
    widgets::page(ui, |ui| {
        widgets::card(ui, "Polling", |ui| {
            widgets::form(ui, "prefs-poll", |ui| {
                widgets::row(ui, "Check servers every", |ui| {
                    ui.add(egui::DragValue::new(&mut s.interval).range(1..=3600).suffix(" s"));
                });
            });
            widgets::hint(ui, "Graphs keep the last 720 checks.");
        });
        if appearance {
            widgets::card(ui, "Appearance", |ui| {
                ui.horizontal(|ui| {
                    for (a, t) in [(Appearance::System, "Follow the system"), (Appearance::Light, "Light"), (Appearance::Dark, "Dark")] {
                        ui.radio_value(&mut s.appearance, a, t);
                    }
                });
            });
        }
        widgets::card(ui, "Alarm thresholds", |ui| {
            widgets::form(ui, "prefs-rules", |ui| {
                widgets::row(ui, "Drawer full at", |ui| {
                    let mut pct = (s.rules.drawer_full * 100.).round() as u32;
                    if ui.add(egui::DragValue::new(&mut pct).range(50..=100).suffix(" %")).changed() {
                        s.rules.drawer_full = pct as f32 / 100.;
                    }
                });
                widgets::row(ui, "Print queue longer than", |ui| ui.add(egui::DragValue::new(&mut s.rules.queue_long).range(0..=10000)));
                widgets::row(ui, "Unread mail past", |ui| ui.add(egui::DragValue::new(&mut s.rules.mail_unread).range(0..=100000)));
            });
        });
        widgets::card(ui, "Where settings are kept", |ui| {
            match file {
                Some(p) => {
                    widgets::command(ui, &p.display().to_string());
                    widgets::hint(ui, "The file holds your servers' tokens and is readable only by you.");
                }
                None => widgets::hint(ui, "Nowhere: these settings last until the manager is closed."),
            }
        });
    });
    *s != before
}
