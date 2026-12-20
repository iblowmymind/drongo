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
    kit::header(ui, &t!("preferences-title"), "", |_| {});
    widgets::page(ui, |ui| {
        widgets::card(ui, &t!("preferences-polling"), |ui| {
            widgets::form(ui, "prefs-poll", |ui| {
                widgets::row(ui, &t!("preferences-interval"), |ui| {
                    ui.add(egui::DragValue::new(&mut s.interval).range(1..=3600).suffix(t!("preferences-seconds")));
                });
            });
            widgets::hint(ui, &t!("preferences-graphs-keep"));
        });
        if appearance {
            widgets::card(ui, &t!("preferences-appearance"), |ui| {
                ui.horizontal(|ui| {
                    for (a, t) in [(Appearance::System, t!("preferences-follow-system")), (Appearance::Light, t!("preferences-light")), (Appearance::Dark, t!("preferences-dark"))] {
                        ui.radio_value(&mut s.appearance, a, t);
                    }
                });
            });
        }
        widgets::card(ui, &t!("preferences-language"), |ui| {
            let name = |l: &Option<String>| l.as_deref().map_or_else(|| t!("preferences-follow-system"), crate::i18n::language_name);
            egui::ComboBox::from_id_salt("prefs-language").selected_text(name(&s.language)).show_ui(ui, |ui| {
                ui.selectable_value(&mut s.language, None, t!("preferences-follow-system"));
                for l in crate::i18n::locales() {
                    let choice = Some(l.to_string());
                    let text = name(&choice);
                    ui.selectable_value(&mut s.language, choice, text);
                }
            });
        });
        widgets::card(ui, &t!("preferences-alarm-thresholds"), |ui| {
            widgets::form(ui, "prefs-rules", |ui| {
                widgets::row(ui, &t!("preferences-drawer-full"), |ui| {
                    let mut pct = (s.rules.drawer_full * 100.).round() as u32;
                    if ui.add(egui::DragValue::new(&mut pct).range(50..=100).suffix(t!("preferences-percent"))).changed() {
                        s.rules.drawer_full = pct as f32 / 100.;
                    }
                });
                widgets::row(ui, &t!("preferences-queue-long"), |ui| ui.add(egui::DragValue::new(&mut s.rules.queue_long).range(0..=10000)));
                widgets::row(ui, &t!("preferences-mail-unread"), |ui| ui.add(egui::DragValue::new(&mut s.rules.mail_unread).range(0..=100000)));
            });
        });
        widgets::card(ui, &t!("preferences-where-kept"), |ui| {
            match file {
                Some(p) => {
                    widgets::command(ui, &p.display().to_string());
                    widgets::hint(ui, &t!("preferences-file-hint"));
                }
                None => widgets::hint(ui, &t!("preferences-nowhere")),
            }
        });
    });
    *s != before
}
