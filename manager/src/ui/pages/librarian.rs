//! The Librarian Service: its databases of libjects (the files XDE's
//! Librarian checks out and in), who may read and write each, how each
//! is backed up and whether it is in the Clearinghouse, and the libjects
//! in one.

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::widgets;
use crate::fleet::Allowed;
use crate::model::{LibBackup, LibDatabase, Libjects, RunState};
use eframe::egui;
use serde_json::json;
use std::time::Duration;

/// The most backup versions a database keeps.
const MAX_VERSIONS: u32 = 99;
/// Libjects listed at first, and how many more each Show More adds (the
/// server lists at most a thousand).
const PAGE: u32 = 200;
const MOST: u32 = 1000;

/// A database's settings as being edited.
#[derive(Clone, PartialEq, Eq)]
struct Edit {
    readers: String,
    writers: String,
    strong: bool,
    backup_path: String,
    versions: u32,
}

impl Edit {
    fn of(d: &LibDatabase) -> Edit {
        Edit { readers: d.readers.clone(), writers: d.writers.clone(), strong: d.authentication == "strong", backup_path: d.backup_path.clone(), versions: d.versions }
    }
}

#[derive(Default)]
pub struct State {
    databases: Fetch<Vec<LibDatabase>>,
    sort: Sort,
    selected: Option<String>,
    edit: Option<Edit>,
    creating: Option<String>,
    libjects: Fetch<Libjects>,
    /// The database and how many libjects were asked for.
    asked: Option<(String, u32)>,
    shown: u32,
    libject: Option<String>,
    filter: String,
    backup: Fetch<Vec<LibBackup>>,
    said: Vec<(bool, String)>,
    heights: (f32, f32),
    stale: bool,
}

fn authentication_label(strong: bool) -> String {
    if strong { t!("lib-auth-strong") } else { t!("lib-auth-simple") }
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let allowed = here.allowed("librarian.databases");
    if allowed != Allowed::Yes {
        super::services::header(ui, here, "LS", &t!("lib-title"), "", |_, _| {});
        kit::unavailable(ui, kit::Subject::Databases, allowed);
        return;
    }
    if st.backup.poll(here.conn) {
        match st.backup.value.take() {
            Some(Ok(v)) if v.is_empty() => st.said.push((false, t!("lib-nothing-to-back-up"))),
            Some(Ok(v)) => st.said.extend(v.into_iter().map(|b| if b.ok { (true, t!("lib-backed-up", name = b.database)) } else { (false, b.error.unwrap_or_default()) })),
            Some(Err(e)) => st.said.push((false, e)),
            None => {}
        }
    }
    if st.stale && !here.busy() {
        st.databases.request(here.conn, "librarian.databases", json!({}));
        st.libjects = Fetch::default();
        st.stale = false;
    }
    st.databases.keep_fresh(here.conn, "librarian.databases", json!({}), Duration::from_secs(10));
    let started = here.snap.service("LS").is_some_and(|s| s.state == RunState::Started);
    let databases = st.databases.ok().cloned().unwrap_or_default();
    let backing_up = st.backup.loading();
    super::services::header(ui, here, "LS", &t!("lib-title"), &if databases.is_empty() { String::new() } else { t!("lib-header-count", count = databases.len()) }, |ui, here| {
        if here.button(ui, "librarian.database.create", &t!("lib-create")) {
            st.creating = Some(String::new());
        }
        let any = databases.iter().any(|d| !d.backup_path.is_empty());
        let r = ui.add_enabled(any && !backing_up && here.may("librarian.backup"), egui::Button::new(t!("lib-back-up-now")));
        let r = match kit::why_not(here.allowed("librarian.backup")) {
            Some(why) => r.on_disabled_hover_text(why),
            None => r.on_disabled_hover_text(t!("lib-no-backup-paths")),
        };
        if r.clicked() {
            st.backup.change(here.conn, t!("lib-back-up-now"), "librarian.backup", json!({}));
        }
        if backing_up {
            ui.spinner();
        }
    });
    widgets::page(ui, |ui| {
        if !st.said.is_empty() {
            let mut clear = false;
            widgets::card(ui, &t!("lib-results"), |ui| {
                for (ok, line) in &st.said {
                    if *ok {
                        ui.label(line);
                    } else {
                        widgets::warning(ui, line);
                    }
                }
                clear = ui.button(t!("lib-clear-results")).clicked();
            });
            if clear {
                st.said.clear();
            }
        }
        if st.databases.ok().is_none() {
            st.databases.show(ui);
            return;
        }
        let tallest = st.heights.0.max(st.heights.1);
        let mut needed = (0., 0.);
        kit::split(ui, 0.5, |ui, side| match side {
            kit::Side::Left => {
                let ((), h) = widgets::card_at_least(ui, &t!("lib-databases"), tallest, |ui| list(ui, st, &databases));
                needed.0 = h;
            }
            kit::Side::Right => {
                let ((), h) = widgets::card_at_least(ui, "", tallest, |ui| settings(ui, here, st, &databases, started));
                needed.1 = h;
            }
        });
        if needed != st.heights {
            st.heights = needed;
            ui.ctx().request_repaint();
        }
        if let Some(d) = databases.iter().find(|d| Some(&d.name) == st.selected.as_ref()) {
            widgets::card(ui, &t!("lib-libjects", name = d.name.as_str()), |ui| libjects(ui, here, st, &d.name));
        }
    });
    create(ui.ctx(), here, st);
}

fn list(ui: &mut egui::Ui, st: &mut State, databases: &[LibDatabase]) {
    let mut rows: Vec<&LibDatabase> = databases.iter().collect();
    st.sort.apply(&mut rows, |d, col| match col {
        0 => kit::text_key(&d.name),
        1 => kit::text_key(&d.authentication),
        2 => kit::text_key(&d.backup_path),
        3 => kit::SortKey::Number(if d.registered { 1. } else { 0. }),
        _ => kit::SortKey::Number(d.bytes.unwrap_or(0) as f64),
    });
    if rows.is_empty() {
        widgets::hint(ui, &t!("lib-no-databases"));
        return;
    }
    let selected = rows.iter().position(|d| Some(&d.name) == st.selected.as_ref());
    let headers = [t!("lib-col-database"), t!("lib-col-authentication"), t!("lib-col-backup"), t!("lib-col-registered"), t!("lib-col-size")];
    let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
    let clicked = kit::table(ui, "lib-databases", &headers, Some(&mut st.sort), rows.len(), selected, 240., |r, col, ui| {
        let Some(d) = rows.get(r) else { return };
        match col {
            0 => drop(ui.label(&d.name)),
            1 => drop(ui.label(authentication_label(d.authentication == "strong"))),
            2 => drop(ui.label(if d.backup_path.is_empty() { t!("lib-no-backup") } else { t!("lib-backup-versions", path = d.backup_path.as_str(), versions = d.versions) })),
            3 => drop(ui.label(if d.registered { t!("lib-yes") } else { t!("lib-no") })),
            _ => drop(ui.label(d.bytes.map(|b| kit::bytes(b as f64)).unwrap_or_default())),
        }
    });
    if let Some(d) = clicked.and_then(|r| rows.get(r)) {
        if st.selected.as_ref() != Some(&d.name) {
            st.edit = None;
            st.libject = None;
            st.filter.clear();
        }
        st.selected = Some(d.name.clone());
    }
}

fn settings(ui: &mut egui::Ui, here: &mut Here, st: &mut State, databases: &[LibDatabase], started: bool) {
    let Some(d) = databases.iter().find(|d| Some(&d.name) == st.selected.as_ref()) else {
        widgets::hint(ui, &t!("lib-choose-database"));
        return;
    };
    widgets::title_label(ui, &d.name);
    ui.add_space(4.);
    let server = Edit::of(d);
    let mut e = st.edit.clone().unwrap_or_else(|| server.clone());
    let may = here.may("librarian.database.set");
    widgets::form(ui, "lib-settings", |ui| {
        widgets::row(ui, &t!("lib-row-readers"), |ui| ui.add_enabled(may, widgets::text_edit(&mut e.readers).desired_width(220.)));
        widgets::row(ui, &t!("lib-row-writers"), |ui| ui.add_enabled(may, widgets::text_edit(&mut e.writers).desired_width(220.)));
        widgets::row(ui, &t!("lib-row-authentication"), |ui| {
            ui.add_enabled_ui(may, |ui| {
                egui::ComboBox::from_id_salt("lib-auth").selected_text(authentication_label(e.strong)).width(220.).show_ui(ui, |ui| {
                    ui.selectable_value(&mut e.strong, true, authentication_label(true));
                    ui.selectable_value(&mut e.strong, false, authentication_label(false));
                });
            })
        });
        widgets::row(ui, &t!("lib-row-backup-path"), |ui| ui.add_enabled(may, widgets::text_edit(&mut e.backup_path).desired_width(220.)));
        widgets::row(ui, &t!("lib-row-versions"), |ui| ui.add_enabled(may && !e.backup_path.trim().is_empty(), egui::DragValue::new(&mut e.versions).range(1..=MAX_VERSIONS)));
        widgets::row(ui, &t!("lib-row-registered"), |ui| ui.label(if d.registered { t!("lib-yes") } else { t!("lib-no") }));
        widgets::row(ui, &t!("lib-row-modified"), |ui| ui.label(d.modified.map(kit::stamp).unwrap_or_default()));
    });
    let changed = e != server;
    st.edit = changed.then(|| e.clone());
    ui.add_space(8.);
    ui.horizontal(|ui| {
        let r = ui.add_enabled(changed && may, widgets::primary_button(ui, &t!("lib-save"), false));
        let r = match kit::why_not(here.allowed("librarian.database.set")) {
            Some(why) => r.on_disabled_hover_text(why),
            None => r,
        };
        if r.clicked() {
            let readers = if e.readers.trim().is_empty() { "*" } else { e.readers.trim() };
            let writers = if e.writers.trim().is_empty() { "*" } else { e.writers.trim() };
            let params = json!({"name": d.name, "readers": readers, "writers": writers, "authentication": if e.strong { "strong" } else { "simple" }, "backupPath": e.backup_path.trim(), "versions": e.versions});
            here.change(t!("lib-saved", name = d.name.as_str()), "librarian.database.set", params);
            st.edit = None;
            st.stale = true;
        }
        if changed && ui.button(t!("lib-revert")).clicked() {
            st.edit = None;
        }
        if d.registered {
            if here.button(ui, "librarian.database.unregister", &t!("lib-unregister")) {
                here.change(t!("lib-unregistered", name = d.name.as_str()), "librarian.database.unregister", json!({"name": d.name}));
                st.stale = true;
            }
        } else if here.button(ui, "librarian.database.register", &t!("lib-register")) {
            here.change(t!("lib-registered", name = d.name.as_str()), "librarian.database.register", json!({"name": d.name}));
            st.stale = true;
        }
        let r = ui.add_enabled(!started && here.may("librarian.database.destroy"), widgets::primary_button(ui, &t!("lib-destroy"), true));
        let r = r.on_disabled_hover_text(if started { t!("lib-stop-first") } else { kit::why_not(here.allowed("librarian.database.destroy")).unwrap_or_default() });
        if r.clicked() {
            here.confirm(&t!("lib-destroy-title"), t!("lib-destroy-text", name = d.name.as_str()), &t!("lib-destroy"), true, t!("lib-destroyed", name = d.name.as_str()), vec![("librarian.database.destroy", json!({"name": d.name}))]);
            st.selected = None;
            st.edit = None;
            st.stale = true;
        }
    });
}

fn libjects(ui: &mut egui::Ui, here: &mut Here, st: &mut State, database: &str) {
    match here.allowed("librarian.libjects") {
        Allowed::Yes => {}
        other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => {
            widgets::warning(ui, &kit::why_not(other).unwrap_or_default());
            return;
        }
    }
    let shown = st.shown.clamp(PAGE, MOST);
    if st.asked.as_ref() != Some(&(database.to_string(), shown)) {
        if st.asked.as_ref().is_none_or(|(d, _)| d != database) {
            st.libjects = Fetch::default();
        }
        st.asked = Some((database.to_string(), shown));
        st.libjects.request(here.conn, "librarian.libjects", json!({"database": database, "limit": shown}));
    }
    st.libjects.keep_fresh(here.conn, "librarian.libjects", json!({"database": database, "limit": shown}), Duration::from_secs(10));
    let Some(page) = st.libjects.show(ui).cloned() else { return };
    ui.horizontal(|ui| {
        kit::filter(ui, &mut st.filter, &t!("lib-filter"), 220.);
        let out = page.libjects.iter().filter(|l| l.checked_out_by.is_some()).count();
        widgets::quiet(ui, t!("lib-checked-out-count", count = out));
    });
    ui.add_space(4.);
    let rows: Vec<&crate::model::Libject> = page.libjects.iter().filter(|l| kit::matches(&st.filter, &l.name) || l.checked_out_by.as_deref().is_some_and(|u| kit::matches(&st.filter, u))).collect();
    if rows.is_empty() {
        widgets::hint(ui, &t!("lib-no-libjects"));
    } else {
        let selected = rows.iter().position(|l| Some(&l.name) == st.libject.as_ref());
        let headers = [t!("lib-col-libject"), t!("lib-col-checked-out-by")];
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        let clicked = kit::table(ui, "lib-libjects", &headers, None, rows.len(), selected, 260., |r, col, ui| {
            let Some(l) = rows.get(r) else { return };
            match col {
                0 => drop(ui.label(&l.name)),
                _ => drop(ui.label(l.checked_out_by.clone().unwrap_or_default())),
            }
        });
        if let Some(l) = clicked.and_then(|r| rows.get(r)) {
            st.libject = Some(l.name.clone());
        }
    }
    ui.add_space(4.);
    ui.horizontal(|ui| {
        let chosen = page.libjects.iter().find(|l| Some(&l.name) == st.libject.as_ref() && l.checked_out_by.is_some());
        let r = ui.add_enabled(chosen.is_some() && here.may("librarian.libject.checkin"), egui::Button::new(t!("lib-check-in")));
        let r = match kit::why_not(here.allowed("librarian.libject.checkin")) {
            Some(why) => r.on_disabled_hover_text(why),
            None => r,
        };
        if let (true, Some(l)) = (r.clicked(), chosen) {
            here.change(t!("lib-checked-in", name = l.name.as_str()), "librarian.libject.checkin", json!({"database": database, "name": l.name}));
            st.stale = true;
        }
        if page.more {
            if shown < MOST {
                if ui.button(t!("lib-show-more")).clicked() {
                    st.shown = shown + PAGE;
                }
            } else {
                widgets::quiet(ui, t!("lib-first-only", count = MOST));
            }
        }
    });
}

fn create(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(name) = &mut st.creating else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("lib-create-title"), &mut open).default_width(400.).show(ctx, |ui| {
        widgets::form(ui, "lib-create", |ui| widgets::row(ui, &t!("lib-row-name"), |ui| ui.add(widgets::text_edit(name).desired_width(220.))));
        ui.add_space(8.);
        match widgets::dialog_buttons(ui, &t!("lib-create-button"), !name.trim().is_empty(), false) {
            Some(true) => {
                let name = name.trim();
                here.change(t!("lib-created", name = name), "librarian.database.create", json!({"name": name}));
                st.selected = Some(name.to_string());
                st.stale = true;
                close = true;
            }
            Some(false) => close = true,
            None => {}
        }
    });
    if close || !open {
        st.creating = None;
    }
}
