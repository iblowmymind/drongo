//! The manager's own preferences.  Returns true when one changed.

use super::super::{frame, widgets};
use crate::saved::{Appearance, Settings};
use eframe::egui;

/// `appearance` offers the choice of theme (not when the manager is
/// inside another program's window).
pub fn show(ui: &mut egui::Ui, s: &mut Settings, appearance: bool) -> bool {
    let before = s.clone();
    frame::title(ui, &t!("page-names-settings"), |_| {});
    let section = |ui: &mut egui::Ui, title: String, id: &str, content: &mut dyn FnMut(&mut egui::Ui)| {
        frame::panel(ui, &title, |_| {}, |ui| frame::padded(ui, |ui| widgets::form(ui, id, content)));
    };
    frame::panels(ui, |ui| {
        ui.set_max_width(460.);
        section(ui, t!("manager-settings-alarms"), "prefs-alarms", &mut |ui| {
            widgets::row(ui, &t!("manager-settings-drawer-full"), |ui| {
                let mut percent = (s.rules.drawer_full * 100.).round() as u32;
                if ui.add(egui::DragValue::new(&mut percent).range(50..=100)).changed() {
                    s.rules.drawer_full = percent as f32 / 100.;
                }
                ui.label(t!("manager-settings-percent"))
            });
            widgets::row(ui, &t!("manager-settings-queue-long"), |ui| {
                ui.add(egui::DragValue::new(&mut s.rules.queue_long).range(0..=10000));
                ui.label(t!("manager-settings-documents"))
            });
            widgets::row(ui, &t!("manager-settings-mail-unread"), |ui| {
                ui.add(egui::DragValue::new(&mut s.rules.mail_unread).range(0..=100_000));
                ui.label(t!("manager-settings-messages"))
            });
        });
        let languages = crate::i18n::choices(t!("manager-settings-follow-system"));
        if appearance || languages.is_some() {
            section(ui, t!("manager-settings-appearance"), "prefs-appearance", &mut |ui| {
                if appearance {
                    let themes = [(Appearance::System, t!("manager-settings-follow-system")), (Appearance::Light, t!("manager-settings-light")), (Appearance::Dark, t!("manager-settings-dark"))];
                    widgets::row(ui, &t!("manager-settings-theme"), |ui| frame::choice(ui, "prefs-theme", 220., &mut s.appearance, &themes));
                }
                if let Some(languages) = &languages {
                    widgets::row(ui, &t!("manager-settings-language"), |ui| frame::choice(ui, "prefs-language", 220., &mut s.language, languages));
                }
            });
        }
        section(ui, t!("manager-settings-files"), "prefs-files", &mut |ui| {
            widgets::row(ui, &t!("file-manager-save-as"), |ui| super::browse::save_as(ui, &mut s.save_as));
        });
        section(ui, t!("manager-settings-servers"), "prefs-servers", &mut |ui| {
            widgets::row(ui, &t!("manager-settings-interval"), |ui| {
                ui.add(egui::DragValue::new(&mut s.interval).range(1..=3600));
                ui.label(t!("manager-settings-seconds"))
            });
        });
    });
    *s != before
}
