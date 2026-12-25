//! The server's profile: a panel for each of its sections, each entry with
//! an editor fitting its kind, checked before it is sent; changes are
//! applied together.

use super::super::kit::{Fetch, Here};
use super::super::{adapters, frame, network_number, style, widgets};
use crate::model::{Kind, ProfileEntry};
use eframe::egui::{self, RichText};
use serde_json::json;
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Default)]
pub struct State {
    profile: Fetch<Vec<ProfileEntry>>,
    adapters: adapters::State,
    /// Edited values, by (section, entry).
    edits: BTreeMap<(String, String), String>,
}

/// Why a value does not fit its kind, if it does not.
pub fn check(kind: &Kind, v: &str) -> Option<String> {
    let v = v.trim();
    match kind {
        Kind::Text | Kind::Adapter | Kind::Addresses | Kind::Zone | Kind::Offset | Kind::Processor => None,
        Kind::Name => {
            let parts: Vec<&str> = v.split(':').map(str::trim).collect();
            (parts.len() != 3 || parts.iter().any(|p| p.is_empty() || p.len() > 40)).then(|| t!("configuration-check-name"))
        }
        Kind::Number { min, max } => match v.parse::<i64>() {
            Ok(n) if (*min..=*max).contains(&n) => None,
            Ok(_) | Err(_) => Some(t!("configuration-check-number", min = *min, max = *max)),
        },
        Kind::Network => network_number::read(v).err(),
        Kind::Choice { choices } => (!choices.iter().any(|c| c.eq_ignore_ascii_case(v))).then(|| t!("configuration-check-choice", choices = choices.join(", "))),
        Kind::Address => (!v.rsplit_once(':').is_some_and(|(h, p)| !h.is_empty() && p.parse::<u16>().is_ok())).then(|| t!("configuration-check-address")),
    }
}

/// A value as the page shows it.
fn written(kind: &Kind, value: &str) -> String {
    if *kind == Kind::Network { network_number::settled(value) } else { value.to_string() }
}

/// Why to ask before an entry is given this value, if there is a reason.
fn risk<'a>(e: &'a ProfileEntry, value: &str) -> Option<&'a str> {
    e.risk.as_ref().filter(|r| r.value.eq_ignore_ascii_case(value)).map(|r| r.why.as_str())
}

/// Whether an entry is on the page: the processor number is not, which the
/// server makes and nobody running it needs to see or change, nor are the
/// addresses a service has on a page of its own.
pub fn shown(e: &ProfileEntry) -> bool {
    !matches!(e.kind, Kind::Processor | Kind::Addresses)
}

type Section<'a> = (&'a str, Vec<&'a ProfileEntry>);

/// The sections in the profile's own order, down two columns about as long
/// as each other.
fn columns(entries: &[ProfileEntry]) -> [Vec<Section<'_>>; 2] {
    let mut sections: Vec<Section> = Vec::new();
    for e in entries.iter().filter(|e| shown(e)) {
        match sections.iter_mut().find(|(name, _)| *name == e.section) {
            Some((_, list)) => list.push(e),
            None => sections.push((&e.section, vec![e])),
        }
    }
    let mut out = [Vec::new(), Vec::new()];
    let mut long = [0, 0];
    for s in sections {
        let n = usize::from(long[1] < long[0]);
        // A title takes about as much as two entries.
        if let (Some(l), Some(c)) = (long.get_mut(n), out.get_mut(n)) {
            *l += s.1.len() + 2;
            c.push(s);
        }
    }
    out
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    // What is being edited stays put under it.
    if st.edits.is_empty() && here.settled() {
        st.profile.keep_fresh(here.conn, "profile.get", json!({}), Duration::from_secs(15));
    } else {
        st.profile.poll(here.conn);
    }
    let entries = st.profile.ok().cloned().unwrap_or_default();
    if entries.iter().any(|e| e.kind == Kind::Adapter) {
        st.adapters.keep(here.conn);
    }
    let changed = st.edits.len();
    let fits = entries.iter().all(|e| st.edits.get(&(e.section.clone(), e.entry.clone())).is_none_or(|v| check(&e.kind, v).is_none()));
    let may = here.may("profile.set");
    frame::title(ui, &t!("page-names-configuration"), |ui| {
        frame::right(ui, |ui| {
            let apply = ui.add_enabled_ui(changed > 0 && fits, |ui| here.primary(ui, "profile.set", &t!("configuration-apply", count = changed), false)).inner;
            if ui.add_enabled(changed > 0, egui::Button::new(t!("configuration-revert"))).clicked() {
                st.edits.clear();
            } else if apply {
                for ((section, entry), value) in std::mem::take(&mut st.edits) {
                    let known = entries.iter().find(|e| e.section == section && e.entry == entry);
                    let shown = known.map_or_else(|| value.clone(), |e| written(&e.kind, &value));
                    let done = t!("configuration-set-done", entry = &entry, value = &shown);
                    let set = json!({"section": section, "entry": entry, "value": value});
                    match known.and_then(|e| risk(e, &value)) {
                        Some(why) => here.confirm(&t!("configuration-risk", entry = &entry, value = shown), why.to_string(), &t!("configuration-risk-set"), true, done, vec![("profile.set", set)]),
                        None => here.change(done, "profile.set", set),
                    }
                }
                st.profile.expire();
            }
        });
    });
    if changed > 0 {
        here.status.push(t!("configuration-unsaved", count = changed));
    }
    if st.profile.ok().is_none() {
        frame::padded(ui, |ui| {
            st.profile.show(ui);
        });
        return;
    }
    let columns = columns(&entries);
    frame::panels(ui, |ui| {
        frame::row_of(ui, columns.len(), |ui, n| {
            ui.spacing_mut().item_spacing.y = 10.;
            for (section, list) in columns.get(n).into_iter().flatten() {
                let head = |ui: &mut egui::Ui| {
                    if list.iter().any(|e| default_beside(e).is_some()) {
                        widgets::quiet(ui, t!("configuration-default"));
                    }
                };
                frame::panel(ui, section, head, |ui| {
                    frame::padded(ui, |ui| {
                        widgets::form(ui, &format!("profile-{section}"), |ui| {
                            for e in list {
                                row(ui, e, may, &mut st.edits, &st.adapters);
                            }
                        });
                    });
                });
            }
        });
    });
}

/// An entry: its name, its editor, and at the right what it was or, when
/// it is another, its default.
fn row(ui: &mut egui::Ui, e: &ProfileEntry, may: bool, edits: &mut BTreeMap<(String, String), String>, adapters: &adapters::State) {
    let edited = edits.contains_key(&(e.section.clone(), e.entry.clone()));
    let name = if edited { widgets::strong(ui, &e.entry).color(style::accent(ui.visuals())) } else { RichText::new(&e.entry) };
    hinted(ui.label(name), e);
    ui.horizontal(|ui| {
        ui.add_enabled_ui(may, |ui| entry(ui, e, edits, adapters));
        let beside = if edited { Some(t!("configuration-was", value = written(&e.kind, &e.value))) } else { default_beside(e) };
        if let Some(text) = beside {
            frame::right(ui, |ui| ui.add(egui::Label::new(RichText::new(text).color(style::secondary(ui.visuals()))).truncate()));
        }
    });
    ui.end_row();
}

/// The default, when the entry's value is another.
fn default_beside(e: &ProfileEntry) -> Option<String> {
    Some(&e.default).filter(|d| !d.is_empty() && **d != e.value).map(|d| written(&e.kind, d))
}

/// With the form of the entry's value as a tooltip, if it needs one.
fn hinted(r: egui::Response, e: &ProfileEntry) -> egui::Response {
    match e.kind.hint() {
        Some(hint) => r.on_hover_text(hint),
        None => r,
    }
}

fn entry(ui: &mut egui::Ui, e: &ProfileEntry, edits: &mut BTreeMap<(String, String), String>, adapters: &adapters::State) {
    let key = (e.section.clone(), e.entry.clone());
    let now = written(&e.kind, &e.value);
    let mut v = edits.get(&key).cloned().unwrap_or_else(|| now.clone());
    match &e.kind {
        Kind::Choice { choices } => {
            egui::ComboBox::from_id_salt(("choice", &e.section, &e.entry)).selected_text(v.clone()).width(200.).show_ui(ui, |ui| {
                for c in choices {
                    ui.selectable_value(&mut v, c.clone(), c);
                }
            });
        }
        Kind::Adapter => adapters.pick(ui, 200., &mut v),
        Kind::Network => {
            let r = hinted(network_number::field(ui, &mut v, |t| t.desired_width(100.)), e);
            if let Some(p) = Some(&v).filter(|v| **v != now).and_then(|v| network_number::problem(v, &r)) {
                ui.label(RichText::new(p).small().color(style::error(ui.visuals())));
            }
        }
        Kind::Number { .. } | Kind::Text | Kind::Name | Kind::Address | Kind::Addresses | Kind::Processor | Kind::Offset | Kind::Zone => {
            let width = if matches!(e.kind, Kind::Number { .. }) { 100. } else { 200. };
            hinted(ui.add(widgets::text_edit(&mut v).desired_width(width)), e);
            if let Some(p) = Some(&v).filter(|v| **v != e.value).and_then(|v| check(&e.kind, v)) {
                ui.label(RichText::new(p).small().color(style::error(ui.visuals())));
            }
        }
    }
    if v != now {
        edits.insert(key, v);
    } else {
        edits.remove(&key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn an(section: &str, entry: &str, kind: Kind) -> ProfileEntry {
        ProfileEntry { section: section.into(), entry: entry.into(), value: "1".into(), default: String::new(), kind, risk: None }
    }

    #[test]
    fn the_processor_number_is_never_on_the_page() {
        let entries = [an("Server", "Processor Number", Kind::Processor), an("Server", "Network Number", Kind::Network)];
        let [left, right] = columns(&entries);
        let names: Vec<&str> = left.iter().chain(&right).flat_map(|(_, l)| l.iter().map(|e| e.entry.as_str())).collect();
        assert_eq!(names, ["Network Number"]);
    }

    #[test]
    fn only_the_risky_value_of_an_entry_is_asked_about() {
        let mut e = an("Clearinghouse Service", "Allow Xerox Servers", Kind::Choice { choices: vec!["No".into(), "Yes".into()] });
        assert_eq!(risk(&e, "Yes"), None);
        e.risk = Some(crate::model::Risk { value: "Yes".into(), why: "Because.".into() });
        assert_eq!((risk(&e, "Yes"), risk(&e, "No")), (Some("Because."), None));
    }

    #[test]
    fn sections_keep_their_order_and_fill_the_shorter_column() {
        let mut entries = vec![an("Server", "a", Kind::Text), an("Server", "b", Kind::Text), an("Server", "c", Kind::Text)];
        entries.extend([an("Network", "d", Kind::Text), an("Time", "e", Kind::Text), an("Pup", "f", Kind::Text)]);
        let names = |c: &Vec<Section>| c.iter().map(|(s, _)| s.to_string()).collect::<Vec<_>>();
        let [left, right] = columns(&entries);
        assert_eq!((names(&left), names(&right)), (vec!["Server".to_string(), "Pup".into()], vec!["Network".to_string(), "Time".into()]));
    }

    #[test]
    fn values_are_checked_by_kind_before_they_are_sent() {
        assert_eq!(check(&Kind::Number { min: 1, max: 10 }, "11"), Some("A number from 1 to 10.".into()));
        assert_eq!(check(&Kind::Number { min: 1, max: 10 }, " 7 "), None);
        assert_eq!(check(&Kind::Network, "1-050"), None);
        assert!(check(&Kind::Network, "0-000").is_some());
        assert!(check(&Kind::Name, "Drongo:Xerox").is_some());
        assert_eq!(check(&Kind::Name, "Drongo:Drongo:Xerox"), None);
        assert!(check(&Kind::Address, "localhost").is_some());
        assert_eq!(check(&Kind::Address, "localhost:3335"), None);
        assert_eq!(check(&Kind::Choice { choices: vec!["ASCII".into(), "VT100".into()] }, "vt100"), None);
    }
}
