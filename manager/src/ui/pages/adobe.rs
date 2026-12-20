//! The Adobe Service: the AR systems of XDE's Adobe tools, where each
//! keeps its ARs, its submit number and daily update window, its
//! Clearinghouse registration, its update list and its fields.  New
//! systems and field list changes come from description files, in the
//! Executive.

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::widgets;
use super::rbs::{gated, level_cards, missing, report};
use crate::fleet::Allowed;
use crate::model::{AdobeSystems, ArField, ArSystem, RunState, Text};
use eframe::egui;
use serde_json::{json, Map, Value};
use std::time::Duration;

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
        "bounded" => t!("adobe-type-bounded", length = f.max_length.unwrap_or(0)),
        "enumerated" => t!("adobe-type-enumerated", items = f.items),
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

#[derive(Clone)]
struct Edit {
    name: String,
    host: String,
    directory: String,
    next_submit: u32,
    start: String,
    stop: String,
}

#[derive(Clone)]
enum Dialog {
    Edit(Edit),
    /// Update Specified ARs: the system and the range.
    Update { name: String, first: u32, last: u32 },
}

#[derive(Default)]
pub struct State {
    systems: Fetch<AdobeSystems>,
    description: Fetch<Text>,
    /// The system whose description was asked for.
    described: Option<String>,
    sort: Sort,
    selected: Option<String>,
    dialog: Option<Dialog>,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let started = here.snap.service("Adobe").is_some_and(|s| s.state == RunState::Started);
    if !here.may("adobe.systems") {
        super::services::header(ui, here, "Adobe", &t!("adobe-title"), "", |_, _| {});
        missing(ui, here, "adobe.systems");
        return;
    }
    st.systems.keep_fresh(here.conn, "adobe.systems", json!({}), Duration::from_secs(5));
    let clients = st.systems.ok().map_or(0, |s| s.clients);
    let note = if clients > 0 { t!("adobe-header-clients", count = clients) } else { String::new() };
    super::services::header(ui, here, "Adobe", &t!("adobe-title"), &note, |_, _| {});
    widgets::page(ui, |ui| {
        let Some(all) = st.systems.show(ui).cloned() else { return };
        widgets::card(ui, &t!("adobe-systems-title"), |ui| {
            if all.systems.is_empty() {
                widgets::hint(ui, &t!("adobe-no-systems"));
                return;
            }
            let mut rows: Vec<&ArSystem> = all.systems.iter().collect();
            st.sort.apply(&mut rows, |x, c| match c {
                0 => kit::text_key(&x.name),
                1 => kit::text_key(&x.host),
                2 => kit::SortKey::Number(f64::from(x.version)),
                3 => kit::SortKey::Number(f64::from(x.next_submit)),
                4 => kit::SortKey::Number(f64::from(u8::from(x.registered))),
                _ => kit::SortKey::Number(x.update_count as f64),
            });
            let selected = rows.iter().position(|x| Some(&x.name) == st.selected.as_ref());
            let headers = [t!("adobe-col-system"), t!("adobe-col-location"), t!("adobe-col-version"), t!("adobe-col-next-submit"), t!("adobe-col-registered"), t!("adobe-col-updates")];
            let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
            let clicked = kit::table(ui, "adobe-systems", &headers, Some(&mut st.sort), rows.len(), selected, 200., |r, c, ui| {
                let Some(x) = rows.get(r) else { return };
                match c {
                    0 => drop(ui.label(&x.name)),
                    1 => drop(ui.label(t!("adobe-location", host = x.host, directory = x.directory))),
                    2 => drop(ui.label(x.version.to_string())),
                    3 => drop(ui.label(x.next_submit.to_string())),
                    4 => drop(ui.label(if x.registered { t!("adobe-yes") } else { t!("adobe-no") })),
                    _ => drop(ui.label(kit::count(x.update_count as f64))),
                }
            });
            if let Some(x) = clicked.and_then(|r| rows.get(r)) {
                st.selected = Some(x.name.clone());
            }
        });
        let Some(x) = all.systems.iter().find(|x| Some(&x.name) == st.selected.as_ref()) else { return };
        level_cards(ui, "adobe-top", [&x.name, &t!("adobe-fields-title")], |ui, side| match side {
            kit::Side::Left => system_card(ui, here, st, x, started),
            kit::Side::Right => {
                let headers = [t!("adobe-col-field"), t!("adobe-col-type")];
                let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
                kit::table(ui, "adobe-fields", &headers, None, x.fields.len(), None, 260., |r, c, ui| {
                    let Some(f) = x.fields.get(r) else { return };
                    match c {
                        0 => drop(ui.label(&f.name)),
                        _ => drop(ui.label(field_type(f))),
                    }
                });
            }
        });
        widgets::card(ui, &t!("adobe-description-title"), |ui| {
            if missing(ui, here, "adobe.system.description") {
                return;
            }
            if st.described.as_ref() != Some(&x.name) {
                st.described = Some(x.name.clone());
                st.description.request(here.conn, "adobe.system.description", json!({"name": x.name}));
            }
            st.description.keep_fresh(here.conn, "adobe.system.description", json!({"name": x.name}), Duration::from_secs(30));
            if let Some(d) = st.description.show(ui) {
                report(ui, "adobe-description", &d.text, 320.);
            }
        });
    });
    dialogs(ui.ctx(), here, st);
}

fn system_card(ui: &mut egui::Ui, here: &mut Here, st: &mut State, x: &ArSystem, started: bool) {
    widgets::form(ui, "adobe-system", |ui| {
        widgets::row(ui, &t!("adobe-row-location"), |ui| ui.label(t!("adobe-location", host = x.host, directory = x.directory)));
        widgets::row(ui, &t!("adobe-row-version"), |ui| ui.label(x.version.to_string()));
        widgets::row(ui, &t!("adobe-row-next-submit"), |ui| ui.label(x.next_submit.to_string()));
        widgets::row(ui, &t!("adobe-row-last-ar"), |ui| ui.label(x.last_ar.to_string()));
        widgets::row(ui, &t!("adobe-row-update-window"), |ui| {
            ui.label(match (&x.start, &x.stop) {
                (Some(a), Some(b)) => t!("adobe-window", start = a, stop = b),
                _ => t!("adobe-no-window"),
            })
        });
        widgets::row(ui, &t!("adobe-row-update-list"), |ui| ui.label(if x.updates.is_empty() { t!("adobe-update-list-empty") } else { x.updates.clone() }));
        widgets::row(ui, &t!("adobe-row-registered"), |ui| ui.label(if x.registered { t!("adobe-yes") } else { t!("adobe-no") }));
        widgets::row(ui, &t!("adobe-row-accelerators"), |ui| ui.label(t!("adobe-accelerators", status = activity_label(&x.activity.status), readers = x.activity.readers)));
    });
    ui.add_space(4.);
    ui.horizontal_wrapped(|ui| {
        if gated(ui, here, "adobe.system.set", &t!("adobe-edit"), started) {
            st.dialog = Some(Dialog::Edit(Edit {
                name: x.name.clone(),
                host: x.host.clone(),
                directory: x.directory.clone(),
                next_submit: x.next_submit.max(1),
                start: x.start.clone().unwrap_or_default(),
                stop: x.stop.clone().unwrap_or_default(),
            }));
        }
        if x.registered {
            if gated(ui, here, "adobe.system.unregister", &t!("adobe-unregister"), started) {
                here.confirm(&t!("adobe-unregister-title"), t!("adobe-unregister-text", name = x.name), &t!("adobe-unregister"), true, t!("adobe-unregistered", name = x.name), vec![("adobe.system.unregister", json!({"name": x.name}))]);
            }
        } else if started && !qualified(&x.name) {
            ui.add_enabled(false, egui::Button::new(t!("adobe-register"))).on_disabled_hover_text(t!("adobe-not-qualified"));
        } else if gated(ui, here, "adobe.system.register", &t!("adobe-register"), started) {
            here.change(t!("adobe-registered", name = x.name), "adobe.system.register", json!({"name": x.name}));
            st.systems.request(here.conn, "adobe.systems", json!({}));
        }
        if gated(ui, here, "adobe.system.update", &t!("adobe-update-all"), started) {
            here.change(t!("adobe-queued-all", name = x.name), "adobe.system.update", json!({"name": x.name}));
            st.systems.request(here.conn, "adobe.systems", json!({}));
        }
        if gated(ui, here, "adobe.system.update", &t!("adobe-update-some"), started) {
            st.dialog = Some(Dialog::Update { name: x.name.clone(), first: 1, last: x.last_ar.max(1) });
        }
        let allowed = here.allowed("adobe.system.destroy");
        let r = ui.add_enabled(allowed == Allowed::Yes && !started, widgets::primary_button(ui, &t!("adobe-destroy"), true));
        let r = match kit::why_not(allowed) {
            Some(why) => r.on_disabled_hover_text(why),
            None => r.on_disabled_hover_text(t!("adobe-stop-first")),
        };
        if r.clicked() {
            here.confirm(&t!("adobe-destroy-title"), t!("adobe-destroy-text", name = x.name), &t!("adobe-destroy"), true, t!("adobe-destroyed", name = x.name), vec![("adobe.system.destroy", json!({"name": x.name}))]);
            st.selected = None;
        }
    });
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(d) = &mut st.dialog else { return };
    let mut open = true;
    let mut close = false;
    let mut changed = false;
    match d {
        Dialog::Edit(e) => {
            widgets::dialog(&t!("adobe-edit-title", name = e.name), &mut open).default_width(440.).show(ctx, |ui| {
                widgets::form(ui, "adobe-edit", |ui| {
                    widgets::row(ui, &t!("adobe-row-host"), |ui| ui.add(widgets::text_edit(&mut e.host).desired_width(240.)));
                    widgets::row(ui, &t!("adobe-row-directory"), |ui| ui.add(widgets::text_edit(&mut e.directory).desired_width(240.)));
                    widgets::row(ui, &t!("adobe-row-next-submit"), |ui| ui.add(egui::DragValue::new(&mut e.next_submit).range(1..=2_147_483_647)));
                    widgets::row(ui, &t!("adobe-row-start"), |ui| ui.add(widgets::text_edit(&mut e.start).hint_text(t!("adobe-time-placeholder")).desired_width(100.)));
                    widgets::row(ui, &t!("adobe-row-stop"), |ui| ui.add(widgets::text_edit(&mut e.stop).hint_text(t!("adobe-time-placeholder")).desired_width(100.)));
                });
                ui.add_space(8.);
                let time = |t: &str| t.trim().is_empty() || clock_ok(t);
                let ok = !e.host.trim().is_empty() && !e.directory.trim().is_empty() && time(&e.start) && time(&e.stop);
                match widgets::dialog_buttons(ui, &t!("adobe-save-button"), ok, false) {
                    Some(true) => {
                        let mut p = Map::new();
                        p.insert("name".into(), json!(e.name));
                        p.insert("host".into(), json!(e.host.trim()));
                        p.insert("directory".into(), json!(e.directory.trim()));
                        p.insert("nextSubmit".into(), json!(e.next_submit));
                        for (k, v) in [("start", &e.start), ("stop", &e.stop)] {
                            if !v.trim().is_empty() {
                                p.insert(k.into(), json!(v.trim()));
                            }
                        }
                        here.change(t!("adobe-saved", name = e.name), "adobe.system.set", Value::Object(p));
                        changed = true;
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Update { name, first, last } => {
            widgets::dialog(&t!("adobe-update-title", name = name.as_str()), &mut open).default_width(360.).show(ctx, |ui| {
                widgets::form(ui, "adobe-update", |ui| {
                    widgets::row(ui, &t!("adobe-row-first"), |ui| ui.add(egui::DragValue::new(first).range(1..=u32::MAX)));
                    widgets::row(ui, &t!("adobe-row-last"), |ui| ui.add(egui::DragValue::new(last).range(1..=u32::MAX)));
                });
                ui.add_space(8.);
                let ok = *first <= *last && *last - *first < 1_000_000;
                match widgets::dialog_buttons(ui, &t!("adobe-update-button"), ok, false) {
                    Some(true) => {
                        here.change(t!("adobe-queued", name = name.as_str(), first = *first, last = *last), "adobe.system.update", json!({"name": name, "first": *first, "last": *last}));
                        changed = true;
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
    }
    if changed {
        st.systems.request(here.conn, "adobe.systems", json!({}));
    }
    if close || !open {
        st.dialog = None;
    }
}
