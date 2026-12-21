//! The manager's own preferences.  Returns true when one changed.

use super::super::kit;
use super::super::widgets;
use crate::saved::{Appearance, Settings};
use eframe::egui;

/// `appearance` offers the light/dark choice (not when the manager is
/// inside another program's window).
pub fn show(ui: &mut egui::Ui, s: &mut Settings, appearance: bool) -> bool {
    let before = s.clone();
    kit::header(ui, &t!("preferences-title"), "", |_| {});
    widgets::page(ui, |ui| {
        kit::split(ui, 0.5, |ui, side| match side {
            kit::Side::Left => {
                widgets::card(ui, &t!("preferences-polling"), |ui| {
                    widgets::form(ui, "prefs-poll", |ui| {
                        widgets::row(ui, &t!("preferences-interval"), |ui| {
                            ui.add(egui::DragValue::new(&mut s.interval).range(1..=3600).suffix(t!("preferences-seconds")));
                        });
                    });
                });
                if appearance {
                    widgets::card(ui, &t!("preferences-appearance"), |ui| {
                        widgets::form(ui, "prefs-appearance", |ui| {
                            widgets::row(ui, &t!("preferences-theme"), |ui| {
                                let choices = [
                                    (Appearance::System, t!("preferences-follow-system")),
                                    (Appearance::Light, t!("preferences-light")),
                                    (Appearance::Dark, t!("preferences-dark")),
                                ];
                                kit::segmented(ui, &choices, &mut s.appearance, true);
                            });
                        });
                    });
                }
                widgets::card(ui, &t!("preferences-language"), |ui| {
                    let name = |l: &Option<String>| l.as_deref().map_or_else(|| t!("preferences-follow-system"), crate::i18n::language_name);
                    egui::ComboBox::from_id_salt("prefs-language").width(180.).selected_text(name(&s.language)).show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.language, None, t!("preferences-follow-system"));
                        for l in crate::i18n::locales() {
                            let choice = Some(l.to_string());
                            let text = name(&choice);
                            ui.selectable_value(&mut s.language, choice, text);
                        }
                    });
                });
            }
            kit::Side::Right => {
                widgets::card(ui, &t!("preferences-alarm-thresholds"), |ui| {
                    widgets::form(ui, "prefs-rules", |ui| {
                        widgets::row(ui, &t!("preferences-drawer-full"), |ui| {
                            let mut pct = (s.rules.drawer_full * 100.).round() as u32;
                            if ui.add(egui::DragValue::new(&mut pct).range(50..=100).suffix(t!("preferences-percent"))).changed() {
                                s.rules.drawer_full = pct as f32 / 100.;
                            }
                        });
                        widgets::row(ui, &t!("preferences-queue-long"), |ui| {
                            ui.add(egui::DragValue::new(&mut s.rules.queue_long).range(0..=10000));
                            widgets::quiet(ui, t!("preferences-zero-never"));
                        });
                        widgets::row(ui, &t!("preferences-mail-unread"), |ui| {
                            ui.add(egui::DragValue::new(&mut s.rules.mail_unread).range(0..=100000));
                            widgets::quiet(ui, t!("preferences-zero-never"));
                        });
                    });
                });
            }
        });
    });
    *s != before
}
