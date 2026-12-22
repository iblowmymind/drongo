//! The Adobe Service: the AR systems of XDE's Adobe tools, and below them
//! where the chosen one keeps its ARs, its submit number, daily update
//! window and update list, its fields and its description file.  New
//! systems and field list changes come from description files, in the
//! Executive.

use super::super::entries::{self, Takes};
use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, style, widgets};
use super::rbs::report;
use crate::fleet::Allowed;
use crate::model::{AdobeSystems, ArField, ArSystem, RunState, Text};
use crate::saved::Tab as Entries;
use eframe::egui;
use serde_json::{json, Map, Value};
use std::time::Duration;

/// The highest submit number.
const MAX_SUBMIT: u32 = 2_147_483_647;

/// `hh:mm` or `hh:mm:ss` on the 24-hour clock, as the server takes it.
fn clock_ok(s: &str) -> bool {
    let parts: Vec<&str> = s.trim().split(':').collect();
    let n = |i: usize, max: u32| parts.get(i).is_some_and(|p| p.trim().parse::<u32>().is_ok_and(|v| v <= max));
    matches!(parts.len(), 2 | 3) && n(0, 23) && n(1, 59) && (parts.len() == 2 || n(2, 59))
}

fn field_type(f: &ArField) -> String {
    match f.kind.as_str() {
        "arId" => t!("adobe-type-ar-id"),
        "dateTime" => t!("adobe-type-date-time"),
        "numeric" => t!("adobe-type-numeric"),
        "bounded" => t!("adobe-type-bounded"),
        "enumerated" => t!("adobe-type-enumerated"),
        "unbounded" => t!("adobe-type-unbounded"),
        other => other.to_string(),
    }
}

fn activity_label(status: &str) -> String {
    match status {
        "open" => t!("adobe-activity-open"),
        "readerIn" => t!("adobe-activity-reading"),
        "writerIn" => t!("adobe-activity-writing"),
        "writerWaiting" => t!("adobe-activity-writer-waiting"),
        other => other.to_string(),
    }
}

/// Whether a system's name is fully qualified, as Register System needs.
fn qualified(name: &str) -> bool {
    name.split(':').filter(|p| !p.trim().is_empty()).count() == 3
}

/// A system's settings as edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Edit {
    host: String,
    directory: String,
    next_submit: String,
    start: String,
    stop: String,
}

impl Edit {
    fn of(x: &ArSystem) -> Edit {
        Edit { host: x.host.clone(), directory: x.directory.clone(), next_submit: x.next_submit.to_string(), start: x.start.clone().unwrap_or_default(), stop: x.stop.clone().unwrap_or_default() }
    }

    /// The change to send, once everything in it is right.
    fn json(&self, name: &str) -> Option<Value> {
        let next = self.next_submit.trim().parse::<u32>().ok().filter(|n| (1..=MAX_SUBMIT).contains(n))?;
        if self.host.trim().is_empty() || self.directory.trim().is_empty() {
            return None;
        }
        let mut p = Map::new();
        p.insert("name".into(), json!(name));
        p.insert("host".into(), json!(self.host.trim()));
        p.insert("directory".into(), json!(self.directory.trim()));
        p.insert("nextSubmit".into(), json!(next));
        for (k, v) in [("start", self.start.trim()), ("stop", self.stop.trim())] {
            if clock_ok(v) {
                p.insert(k.into(), json!(v));
            } else if !v.is_empty() {
                return None;
            }
        }
        Some(Value::Object(p))
    }
}

/// Update Specified ARs: the system, and the range as typed.
struct Update {
    name: String,
    first: String,
    last: String,
}

impl Update {
    fn range(&self) -> Option<(u32, u32)> {
        let (first, last) = (self.first.trim().parse().ok()?, self.last.trim().parse().ok()?);
        (1 <= first && first <= last && last - first < 1_000_000).then_some((first, last))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Settings,
    Fields,
    Description,
}

#[derive(Default)]
pub struct State {
    systems: Fetch<AdobeSystems>,
    description: Fetch<Text>,
    /// The system whose description was asked for.
    described: Option<String>,
    sort: Sort,
    selected: Option<String>,
    tab: Tab,
    edit: kit::Draft<Edit>,
    update: Option<Update>,
    stale: bool,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    super::services::title(ui, here, "Adobe", &t!("adobe-title"), |_, _| {});
    let allowed = here.allowed("adobe.systems");
    if allowed != Allowed::Yes {
        frame::padded(ui, |ui| kit::unavailable(ui, kit::Subject::ArSystems, allowed));
        return;
    }
    if st.stale && here.settled() {
        st.systems.expire();
        st.stale = false;
    }
    st.systems.keep_fresh(here.conn, "adobe.systems", json!({}), Duration::from_secs(5));
    let Some(all) = st.systems.ok().cloned() else {
        frame::padded(ui, |ui| {
            st.systems.show(ui);
        });
        return;
    };
    here.status.push(t!("adobe-status", count = all.systems.len()));
    here.status.push(t!("adobe-status-clients", count = all.clients));
    let mut rows: Vec<&ArSystem> = all.systems.iter().collect();
    st.sort.apply(&mut rows, |x, c| match c {
        0 => kit::text_key(&x.name),
        1 => kit::text_key(&x.host),
        2 => kit::SortKey::Number(f64::from(x.version)),
        3 => kit::SortKey::Number(f64::from(x.next_submit)),
        4 => kit::SortKey::Number(f64::from(u8::from(x.registered))),
        5 => kit::SortKey::Number(x.update_count as f64),
        _ => kit::text_key(x.start.as_deref().unwrap_or_default()),
    });
    if st.selected.as_ref().is_none_or(|n| !all.systems.iter().any(|x| x.name == *n)) {
        st.selected = rows.first().map(|x| x.name.clone());
    }
    let selected = rows.iter().position(|x| Some(&x.name) == st.selected.as_ref());
    let chosen = selected.and_then(|i| rows.get(i)).copied();
    let started = here.snap.service("Adobe").is_some_and(|s| s.state == RunState::Started);
    frame::bar(ui, |ui| toolbar(ui, here, st, chosen, started));
    if let Some(x) = chosen {
        let size = (ui.available_height() * 0.6).max(200.);
        frame::pane(ui, frame::At::Bottom, "ar-system", size, |ui| system_pane(ui, here, st, x, started));
    }
    let columns = [
        Col::new(t!("adobe-col-system"), 190.),
        Col::rest(t!("adobe-col-location")),
        Col::new(t!("adobe-col-version"), 64.).right(),
        Col::new(t!("adobe-col-next-submit"), 80.).right(),
        Col::new(t!("adobe-col-registered"), 84.),
        Col::new(t!("adobe-col-updates"), 80.).right(),
        Col::new(t!("adobe-col-window"), 140.),
    ];
    let clicked = Grid::new("adobe-systems", &columns).sort(&mut st.sort).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(x) = rows.get(r) else { return };
        let place = t!("adobe-location", host = x.host, directory = x.directory);
        match c {
            0 => drop(ui.label(widgets::strong(ui, &x.name)).on_hover_text(&x.name)),
            1 => drop(ui.label(&place).on_hover_text(&place)),
            2 => drop(ui.label(x.version.to_string())),
            3 => drop(ui.label(kit::count(f64::from(x.next_submit)))),
            4 if x.registered => drop(ui.label(t!("adobe-yes"))),
            4 => drop(ui.label(egui::RichText::new(t!("adobe-no")).color(style::warn(ui.visuals())))),
            5 if x.update_count > 0 => drop(ui.label(widgets::strong(ui, kit::count(x.update_count as f64)))),
            5 => drop(ui.label("0")),
            _ => match (&x.start, &x.stop) {
                (Some(a), Some(b)) => drop(ui.label(t!("adobe-window", start = a, stop = b))),
                _ => drop(widgets::quiet(ui, t!("adobe-no-window"))),
            },
        }
    });
    if let Some(x) = clicked.row.and_then(|r| rows.get(r)) {
        st.selected = Some(x.name.clone());
    }
    update_dialog(ui.ctx(), here, st);
}

/// What can be done with the system chosen.
fn toolbar(ui: &mut egui::Ui, here: &mut Here, st: &mut State, chosen: Option<&ArSystem>, started: bool) {
    let registered = chosen.map(|x| x.registered);
    // Registering needs its full name.
    let whole = chosen.is_some_and(|x| qualified(&x.name));
    let register = here.button_when(ui, started && whole && registered == Some(false), "adobe.system.register", &t!("adobe-register"));
    let unregister = here.button_when(ui, started && registered == Some(true), "adobe.system.unregister", &t!("adobe-unregister-ask"));
    let all = here.button_when(ui, started && chosen.is_some(), "adobe.system.update", &t!("adobe-update-all"));
    let some = here.button_when(ui, started && chosen.is_some(), "adobe.system.update", &t!("adobe-update-some"));
    let destroy = here.button_when(ui, !started && chosen.is_some(), "adobe.system.destroy", &t!("adobe-destroy-ask"));
    let Some(name) = chosen.map(|x| x.name.as_str()) else { return };
    st.stale |= register || unregister || all || destroy;
    if register {
        here.change(t!("adobe-registered", name = name), "adobe.system.register", json!({"name": name}));
    }
    if unregister {
        here.confirm(&t!("adobe-unregister-title"), t!("adobe-unregister-text", name = name), &t!("adobe-unregister"), true, t!("adobe-unregistered", name = name), vec![("adobe.system.unregister", json!({"name": name}))]);
    }
    if all {
        here.change(t!("adobe-queued-all", name = name), "adobe.system.update", json!({"name": name}));
    }
    if some {
        st.update = Some(Update { name: name.to_string(), first: String::new(), last: String::new() });
    }
    if destroy {
        here.confirm(&t!("adobe-destroy-title"), t!("adobe-destroy-text", name = name), &t!("adobe-destroy"), true, t!("adobe-destroyed", name = name), vec![("adobe.system.destroy", json!({"name": name}))]);
    }
}

/// The chosen system: its settings, fields and description file.
fn system_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, x: &ArSystem, started: bool) {
    st.edit.follow(&x.name, Edit::of(x));
    let may = started && here.may("adobe.system.set");
    let change = st.edit.now.json(&x.name);
    frame::band(ui, &x.name, |_| {});
    let tabs = [
        frame::Tab::new(Tab::Settings, t!("adobe-tab-settings")),
        frame::Tab::new(Tab::Fields, t!("adobe-fields-title")).count(x.fields.len()),
        frame::Tab::new(Tab::Description, t!("adobe-description-title")),
    ];
    let mut to = st.tab;
    let mut save = false;
    frame::tabs_over(ui, &tabs, &mut to, |ui| {
        if st.tab == Tab::Settings {
            save = st.edit.buttons(ui, may && change.is_some());
        }
    });
    if let Some(p) = change.filter(|_| save) {
        here.change(t!("adobe-saved", name = x.name), "adobe.system.set", p);
        st.stale = true;
    }
    match st.tab {
        Tab::Settings => frame::padded(ui, |ui| settings(ui, here, &mut st.edit.now, x, may)),
        Tab::Fields => fields(ui, &x.fields),
        Tab::Description => {
            let allowed = here.allowed("adobe.system.description");
            if allowed != Allowed::Yes {
                frame::padded(ui, |ui| kit::unavailable(ui, kit::Subject::ArSystems, allowed));
            } else {
                if st.described.as_ref() != Some(&x.name) {
                    st.described = Some(x.name.clone());
                    st.description = Fetch::default();
                }
                st.description.keep_fresh(here.conn, "adobe.system.description", json!({"name": x.name}), Duration::from_secs(30));
                if let Some(d) = st.description.show(ui) {
                    report(ui, "adobe-description", &d.text);
                }
            }
        }
    }
    st.tab = to;
}

fn settings(ui: &mut egui::Ui, here: &mut Here, e: &mut Edit, x: &ArSystem, may: bool) {
    frame::row_of(ui, 2, |ui, n| match n {
        0 => widgets::form(ui, "adobe-settings-a", |ui| {
            let text = |ui: &mut egui::Ui, label: String, value: &mut String, width: f32, hint: String| {
                widgets::row(ui, &label, |ui| ui.add_enabled(may, widgets::text_edit(value).hint_text(hint).desired_width(width)));
            };
            widgets::row(ui, &t!("adobe-row-host"), |ui| ui.add_enabled_ui(may, |ui| entries::field(ui, here, &mut e.host, 260., Takes::One(Entries::Volumes))));
            text(ui, t!("adobe-row-directory"), &mut e.directory, 260., String::new());
            text(ui, t!("adobe-row-next-submit"), &mut e.next_submit, 100., String::new());
            text(ui, t!("adobe-row-start"), &mut e.start, 100., t!("adobe-time-placeholder"));
            text(ui, t!("adobe-row-stop"), &mut e.stop, 100., t!("adobe-time-placeholder"));
        }),
        _ => widgets::form(ui, "adobe-settings-b", |ui| {
            widgets::row(ui, &t!("adobe-row-last-ar"), |ui| ui.label(kit::count(f64::from(x.last_ar))));
            widgets::row(ui, &t!("adobe-row-update-list"), |ui| ui.add(egui::Label::new(if x.updates.is_empty() { t!("adobe-update-list-empty") } else { x.updates.clone() }).truncate()));
            widgets::row(ui, &t!("adobe-row-accelerators"), |ui| ui.label(t!("adobe-accelerators", status = activity_label(&x.activity.status), readers = x.activity.readers)));
        }),
    });
}

fn fields(ui: &mut egui::Ui, fields: &[ArField]) {
    let columns = [Col::new(t!("adobe-col-field"), 220.), Col::new(t!("adobe-col-type"), 160.), Col::rest(t!("adobe-col-choices"))];
    Grid::new("adobe-fields", &columns).show(ui, fields.len(), |r, c, ui| {
        let Some(f) = fields.get(r) else { return };
        match c {
            0 => drop(ui.label(widgets::strong(ui, &f.name))),
            1 => drop(ui.label(field_type(f))),
            _ => {
                let said = f.max_length.map_or_else(|| f.choices.join(", "), |n| n.to_string());
                ui.label(&said).on_hover_text(&said);
            }
        }
    });
}

fn update_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(u) = &mut st.update else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("adobe-update-title", name = u.name.as_str()), &mut open).default_width(360.).show(ctx, |ui| {
        widgets::form(ui, "adobe-update", |ui| {
            widgets::row(ui, &t!("adobe-row-first"), |ui| ui.add(widgets::text_edit(&mut u.first).desired_width(100.)));
            widgets::row(ui, &t!("adobe-row-last"), |ui| ui.add(widgets::text_edit(&mut u.last).desired_width(100.)));
        });
        ui.add_space(8.);
        let range = u.range();
        match widgets::dialog_buttons(ui, &t!("adobe-update-button"), range.is_some(), false) {
            Some(true) => {
                if let Some((first, last)) = range {
                    here.change(t!("adobe-queued", name = u.name.as_str(), first = first, last = last), "adobe.system.update", json!({"name": u.name, "first": first, "last": last}));
                    st.stale = true;
                }
                close = true;
            }
            Some(false) => close = true,
            None => {}
        }
    });
    if close || !open {
        st.update = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_systems_settings_are_sent_only_when_its_times_and_number_are_right() {
        let mut e = Edit { host: "Classic:PARC:Xerox".into(), directory: "Star ARs".into(), next_submit: "8214".into(), ..Edit::default() };
        assert!(e.json("Star Bugs").unwrap().get("start").is_none(), "a time not given is left as it was");
        e.start = "2:00".into();
        assert_eq!(e.json("Star Bugs").unwrap()["start"], "2:00");
        e.stop = "25:00".into();
        assert_eq!(e.json("Star Bugs"), None);
        e.stop.clear();
        e.next_submit = "0".into();
        assert_eq!(e.json("Star Bugs"), None);
    }

    #[test]
    fn a_range_of_ars_runs_from_the_first_to_the_last() {
        let range = |first: &str, last: &str| Update { name: String::new(), first: first.into(), last: last.into() }.range();
        assert_eq!(range("4", "24"), Some((4, 24)));
        assert_eq!(range("24", "4"), None);
        assert_eq!(range("", "4"), None);
        assert_eq!(range("0", "4"), None);
    }
}
