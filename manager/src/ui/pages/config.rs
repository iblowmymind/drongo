//! The server's profile: every entry by section, with an editor fitting
//! its kind, checked before it is sent; changes are applied together.

use super::super::kit::{self, Fetch, Here};
use super::super::{style, widgets};
use crate::model::{Kind, ProfileEntry};
use eframe::egui::{self, RichText};
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct State {
    profile: Fetch<Vec<ProfileEntry>>,
    /// Edited values, by (section, entry).
    edits: BTreeMap<(String, String), String>,
    filter: String,
}

/// Why a value does not fit its kind, if it does not.
pub fn check(kind: &Kind, v: &str) -> Option<String> {
    let v = v.trim();
    match kind {
        Kind::Text | Kind::Zone | Kind::Offset | Kind::Processor => None,
        Kind::Name => {
            let parts: Vec<&str> = v.split(':').map(str::trim).collect();
            (parts.len() != 3 || parts.iter().any(|p| p.is_empty() || p.len() > 40)).then(|| t!("config-check-name"))
        }
        Kind::Number { min, max } => match v.parse::<i64>() {
            Ok(n) if (*min..=*max).contains(&n) => None,
            Ok(_) | Err(_) => Some(t!("config-check-number", min = *min, max = *max)),
        },
        Kind::Choice { choices } => (!choices.iter().any(|c| c.eq_ignore_ascii_case(v))).then(|| t!("config-check-choice", choices = choices.join(", "))),
        Kind::Address => (!v.rsplit_once(':').is_some_and(|(h, p)| !h.is_empty() && p.parse::<u16>().is_ok())).then(|| t!("config-check-address")),
    }
}

/// Whether an entry is on the page: it matches the filter, and it is not
/// the processor number, which the server makes and nobody running it
/// needs to see or change.
pub fn shown(e: &ProfileEntry, filter: &str) -> bool {
    e.kind != Kind::Processor && kit::matches(filter, &format!("{} {} {}", e.section, e.entry, e.value))
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    if st.profile.poll(here.conn) {
        st.edits.clear();
    }
    if st.profile.value.is_none() && !st.profile.loading() {
        st.profile.request(here.conn, "profile.get", json!({}));
    }
    let changed = st.edits.len();
    let problems: Vec<String> = st
        .profile
        .ok()
        .map(|entries| entries.iter().filter_map(|e| st.edits.get(&(e.section.clone(), e.entry.clone())).and_then(|v| check(&e.kind, v)).map(|p| t!("config-problem", entry = &e.entry, problem = p))).collect())
        .unwrap_or_default();
    kit::header(ui, &t!("config-title"), "", |ui| {
        let can = changed > 0 && problems.is_empty();
        let apply = ui.add_enabled_ui(can, |ui| here.primary(ui, "profile.set", &t!("config-apply", count = changed), false)).inner;
        if apply && can {
            for ((section, entry), value) in std::mem::take(&mut st.edits) {
                here.change(t!("config-set-done", entry = &entry, value = &value), "profile.set", json!({"section": section, "entry": entry, "value": value}));
            }
            st.profile = Fetch::default();
        }
        if ui.add_enabled(changed > 0, egui::Button::new(t!("config-revert"))).clicked() {
            st.edits.clear();
        }
        if ui.button(t!("config-reload")).clicked() {
            st.profile.request(here.conn, "profile.get", json!({}));
        }
    });
    for p in &problems {
        widgets::warning(ui, p);
    }
    kit::filter(ui, &mut st.filter, &t!("config-filter"), 240.);
    ui.add_space(6.);
    let may = here.may("profile.set");
    widgets::page(ui, |ui| {
        let Some(entries) = st.profile.show(ui).cloned() else { return };
        let mut section = String::new();
        let mut list: Vec<&ProfileEntry> = Vec::new();
        let flush = |ui: &mut egui::Ui, section: &str, list: &mut Vec<&ProfileEntry>, edits: &mut BTreeMap<(String, String), String>| {
            if list.is_empty() {
                return;
            }
            widgets::card(ui, section, |ui| {
                widgets::form(ui, &format!("profile-{section}"), |ui| {
                    for e in list.iter() {
                        let key = (e.section.clone(), e.entry.clone());
                        let edited = edits.contains_key(&key);
                        let label = if edited { RichText::new(t!("config-edited-entry", entry = &e.entry)).color(style::accent(ui.visuals())) } else { RichText::new(&e.entry) };
                        ui.label(label).on_hover_text(e.kind.hint());
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(may, |ui| entry(ui, e, edits));
                            if !e.default.is_empty() && e.value != e.default {
                                widgets::quiet(ui, RichText::new(t!("config-default", value = &e.default)).small());
                            }
                        });
                        ui.end_row();
                    }
                });
            });
            list.clear();
        };
        for e in entries.iter().filter(|e| shown(e, &st.filter)) {
            if e.section != section {
                flush(ui, &section, &mut list, &mut st.edits);
                section = e.section.clone();
            }
            list.push(e);
        }
        flush(ui, &section, &mut list, &mut st.edits);
        if !may {
            widgets::hint(ui, &t!("config-cant-change"));
        }
    });
}

fn entry(ui: &mut egui::Ui, e: &ProfileEntry, edits: &mut BTreeMap<(String, String), String>) {
    let key = (e.section.clone(), e.entry.clone());
    let mut v = edits.get(&key).cloned().unwrap_or_else(|| e.value.clone());
    match &e.kind {
        Kind::Choice { choices } => {
            egui::ComboBox::from_id_salt(("choice", &e.section, &e.entry)).selected_text(v.clone()).width(240.).show_ui(ui, |ui| {
                for c in choices {
                    ui.selectable_value(&mut v, c.clone(), c);
                }
            });
        }
        Kind::Number { min, max } => {
            let mut n: i64 = v.trim().parse().unwrap_or(*min);
            if ui.add(egui::DragValue::new(&mut n).range(*min..=*max)).changed() {
                v = n.to_string();
            }
        }
        Kind::Text | Kind::Name | Kind::Address | Kind::Processor | Kind::Offset | Kind::Zone => {
            ui.add(widgets::text_edit(&mut v).desired_width(260.)).on_hover_text(e.kind.hint());
            if let Some(p) = check(&e.kind, &v) {
                ui.label(RichText::new(p).small().color(style::error(ui.visuals())));
            }
        }
    }
    if v != e.value {
        edits.insert(key, v);
    } else {
        edits.remove(&key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_processor_number_is_never_on_the_page() {
        let entry = |name: &str, kind: Kind| ProfileEntry { section: "Server".into(), entry: name.into(), value: "1".into(), default: String::new(), kind };
        assert!(!shown(&entry("Processor Number", Kind::Processor), ""));
        assert!(shown(&entry("Network Number", Kind::Number { min: 1, max: 9 }), ""));
        assert!(!shown(&entry("Network Number", Kind::Number { min: 1, max: 9 }), "printer"), "the filter still applies");
    }

    #[test]
    fn values_are_checked_by_kind_before_they_are_sent() {
        assert_eq!(check(&Kind::Number { min: 1, max: 10 }, "11"), Some("A number from 1 to 10.".into()));
        assert_eq!(check(&Kind::Number { min: 1, max: 10 }, " 7 "), None);
        assert!(check(&Kind::Name, "Drongo:Xerox").is_some());
        assert_eq!(check(&Kind::Name, "Drongo:Drongo:Xerox"), None);
        assert!(check(&Kind::Address, "localhost").is_some());
        assert_eq!(check(&Kind::Address, "localhost:3335"), None);
        assert_eq!(check(&Kind::Choice { choices: vec!["ASCII".into(), "VT100".into()] }, "vt100"), None);
    }
}
