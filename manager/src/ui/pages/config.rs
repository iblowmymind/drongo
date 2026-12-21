//! The server's profile: a list of its sections, and the entries of the
//! one chosen, each with an editor fitting its kind, checked before it is sent; changes are applied together.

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
    section: String,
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
    let note = if changed > 0 { t!("config-unsaved", count = changed) } else { String::new() };
    kit::header(ui, &t!("config-title"), &note, |ui| {
        let can = changed > 0 && problems.is_empty();
        let apply = ui.add_enabled_ui(can, |ui| here.primary(ui, "profile.set", &t!("config-apply"), false)).inner;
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
    let may = here.may("profile.set");
    let Some(entries) = st.profile.show(ui).cloned() else { return };
    let entries: Vec<&ProfileEntry> = entries.iter().filter(|e| shown(e, &st.filter)).collect();
    // The sections in the profile's own order.
    let mut sections: Vec<&str> = Vec::new();
    for e in &entries {
        if !sections.contains(&e.section.as_str()) {
            sections.push(&e.section);
        }
    }
    let mut current = sections.iter().position(|s| *s == st.section).unwrap_or(0);
    kit::split(ui, 0.24, |ui, side| match side {
        kit::Side::Left => widgets::card(ui, "", |ui| {
            let width = ui.available_width();
            kit::filter(ui, &mut st.filter, &t!("config-filter"), width);
            ui.add_space(4.);
            let titles: Vec<String> = sections.iter().map(|s| if st.edits.keys().any(|(section, _)| section == s) { t!("config-edited-entry", entry = *s) } else { (*s).to_string() }).collect();
            let rows: Vec<(usize, &str)> = titles.iter().map(String::as_str).enumerate().collect();
            egui::ScrollArea::vertical().max_height((ui.available_height() - 16.).max(120.)).auto_shrink([false, true]).show(ui, |ui| {
                if widgets::nav(ui, &rows, &mut current, true) {
                    st.section = sections.get(current).map(|s| (*s).to_string()).unwrap_or_default();
                }
            });
        }),
        kit::Side::Right => {
            widgets::page(ui, |ui| {
                let Some(section) = sections.get(current) else {
                    widgets::card(ui, "", |ui| widgets::hint(ui, &t!("config-none-match")));
                    return;
                };
                widgets::card(ui, section, |ui| {
                    widgets::form(ui, &format!("profile-{section}"), |ui| {
                        for e in entries.iter().filter(|e| e.section == *section) {
                            let edited = st.edits.contains_key(&(e.section.clone(), e.entry.clone()));
                            let label = if edited { RichText::new(t!("config-edited-entry", entry = &e.entry)).color(style::accent(ui.visuals())) } else { RichText::new(&e.entry) };
                            ui.label(label).on_hover_text(e.kind.hint());
                            ui.horizontal(|ui| {
                                ui.add_enabled_ui(may, |ui| entry(ui, e, &mut st.edits));
                                if !e.default.is_empty() && e.value != e.default {
                                    widgets::quiet(ui, RichText::new(t!("config-default", value = &e.default)).small());
                                }
                            });
                            ui.end_row();
                        }
                    });
                    if !may {
                        widgets::hint(ui, &t!("config-cant-change"));
                    }
                });
            });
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
        Kind::Number { .. } | Kind::Text | Kind::Name | Kind::Address | Kind::Processor | Kind::Offset | Kind::Zone => {
            let width = if matches!(e.kind, Kind::Number { .. }) { 100. } else { 260. };
            ui.add(widgets::text_edit(&mut v).desired_width(width)).on_hover_text(e.kind.hint());
            if let Some(p) = Some(&v).filter(|v| **v != e.value).and_then(|v| check(&e.kind, v)) {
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
