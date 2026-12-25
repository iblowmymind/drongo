//! The manager's own preferences.  Returns true when one changed.

use super::super::{frame, widgets};
use crate::saved::{Appearance, Settings};
use eframe::egui;

/// `appearance` offers the choice of theme (not when the manager is
/// inside another program's window).
pub fn show(ui: &mut egui::Ui, s: &mut Settings, appearance: bool) -> bool {
    let before = s.clone();
    frame::title(ui, &t!("preferences-title"), |_| {});
    let section = |ui: &mut egui::Ui, title: String, id: &str, content: &mut dyn FnMut(&mut egui::Ui)| {
        frame::panel(ui, &title, |_| {}, |ui| frame::padded(ui, |ui| widgets::form(ui, id, content)));
    };
    frame::panels(ui, |ui| {
        ui.set_max_width(460.);
        section(ui, t!("preferences-alarms"), "prefs-alarms", &mut |ui| {
            widgets::row(ui, &t!("preferences-drawer-full"), |ui| {
                let mut percent = (s.rules.drawer_full * 100.).round() as u32;
                if ui.add(egui::DragValue::new(&mut percent).range(50..=100)).changed() {
                    s.rules.drawer_full = percent as f32 / 100.;
                }
                ui.label(t!("preferences-percent"))
            });
            widgets::row(ui, &t!("preferences-queue-long"), |ui| {
                ui.add(egui::DragValue::new(&mut s.rules.queue_long).range(0..=10000));
                ui.label(t!("preferences-documents"))
            });
            widgets::row(ui, &t!("preferences-mail-unread"), |ui| {
                ui.add(egui::DragValue::new(&mut s.rules.mail_unread).range(0..=100_000));
                ui.label(t!("preferences-messages"))
            });
        });
        section(ui, t!("preferences-appearance"), "prefs-appearance", &mut |ui| {
            if appearance {
                let themes = [(Appearance::System, t!("preferences-follow-system")), (Appearance::Light, t!("preferences-light")), (Appearance::Dark, t!("preferences-dark"))];
                widgets::row(ui, &t!("preferences-theme"), |ui| frame::choice(ui, "prefs-theme", 220., &mut s.appearance, &themes));
            }
            let mut languages = vec![(None, t!("preferences-follow-system"))];
            languages.extend(crate::i18n::locales().into_iter().map(|l| l.to_string()).map(|l| (Some(l.clone()), crate::i18n::language_name(&l))));
            widgets::row(ui, &t!("preferences-language"), |ui| frame::choice(ui, "prefs-language", 220., &mut s.language, &languages));
        });
        section(ui, t!("preferences-files"), "prefs-files", &mut |ui| {
            widgets::row(ui, &t!("browse-save-as"), |ui| super::browse::save_as(ui, &mut s.save_as));
        });
        section(ui, t!("preferences-servers"), "prefs-servers", &mut |ui| {
            widgets::row(ui, &t!("preferences-interval"), |ui| {
                ui.add(egui::DragValue::new(&mut s.interval).range(1..=3600));
                ui.label(t!("preferences-seconds"))
            });
        });
    });
    *s != before
}
