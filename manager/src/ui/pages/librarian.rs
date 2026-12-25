//! The Librarian Service: its databases of libjects (the files XDE's
//! Librarian checks out and in), and below them the chosen one's
//! libjects, who may read and write them, and how they are backed up.

use super::super::entries::{self, Takes};
use super::super::grid::{Col, Grid};
use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{frame, style, widgets};
use crate::fleet::Allowed;
use crate::model::{LibBackup, LibDatabase, Libject, Libjects, RunState};
use crate::saved::Tab as Entries;
use eframe::egui;
use serde_json::{json, Value};
use std::time::Duration;

/// The most backup versions a database keeps.
const MAX_VERSIONS: u32 = 100;
/// Libjects on a page of the list.
const PAGE: usize = 200;

/// A database's settings as being edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Edit {
    readers: String,
    writers: String,
    strong: bool,
    backup_path: String,
    versions: String,
}

impl Edit {
    fn of(d: &LibDatabase) -> Edit {
        Edit { readers: d.readers.clone(), writers: d.writers.clone(), strong: d.authentication == "strong", backup_path: d.backup_path.clone(), versions: d.versions.to_string() }
    }

    fn versions(&self) -> Option<u32> {
        self.versions.trim().parse().ok().filter(|n| (1..=MAX_VERSIONS).contains(n))
    }

    fn json(&self, name: &str) -> Value {
        // No group is anyone.
        let group = |g: &str| if g.trim().is_empty() { "*".to_string() } else { g.trim().to_string() };
        json!({"name": name, "readers": group(&self.readers), "writers": group(&self.writers), "authentication": if self.strong { "strong" } else { "simple" }, "backupPath": self.backup_path.trim(), "versions": self.versions()})
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Libjects,
    Settings,
}

/// Which libjects are listed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Wanted {
    database: String,
    matching: String,
    checked_out: bool,
    offset: usize,
}

#[derive(Default)]
pub struct State {
    databases: Fetch<Vec<LibDatabase>>,
    sort: Sort,
    selected: Option<String>,
    tab: Tab,
    edit: kit::Draft<Edit>,
    creating: Option<String>,
    wanted: Wanted,
    asked: Option<Wanted>,
    libjects: Fetch<Libjects>,
    libject: Option<String>,
    backup: Fetch<Vec<LibBackup>>,
    stale: bool,
}

fn authentication_label(strong: bool) -> String {
    if strong { t!("librarian-auth-strong") } else { t!("librarian-auth-simple") }
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    super::services::title(ui, here, "LS", &t!("librarian-title"), |ui, here| {
        if here.button(ui, "librarian.database.create", &t!("librarian-create")) {
            st.creating = Some(String::new());
        }
    });
    let allowed = here.allowed("librarian.databases");
    if allowed != Allowed::Yes {
        frame::padded(ui, |ui| kit::unavailable(ui, allowed));
        return;
    }
    if st.backup.poll(here.conn) {
        match st.backup.value.take() {
            Some(Ok(all)) => here.notes.extend(all.into_iter().map(|b| if b.ok { Ok(t!("librarian-backed-up", name = b.database)) } else { Err(b.error.unwrap_or_default()) })),
            Some(Err(e)) => here.notes.push(Err(e)),
            None => {}
        }
    }
    if st.stale && here.settled() {
        st.databases.request(here.conn, "librarian.databases", json!({}));
        st.libjects.expire();
        st.stale = false;
    }
    st.databases.keep_fresh(here.conn, "librarian.databases", json!({}), Duration::from_secs(10));
    let Some(databases) = st.databases.ok().cloned() else {
        frame::padded(ui, |ui| {
            st.databases.show(ui);
        });
        return;
    };
    here.status.push(t!("librarian-status", count = databases.len()));
    here.status.push(t!("librarian-status-out", count = databases.iter().map(|d| d.checked_out).sum::<u64>()));
    let mut rows: Vec<&LibDatabase> = databases.iter().collect();
    st.sort.apply(&mut rows, |d, col| match col {
        0 => kit::text_key(&d.name),
        1 => kit::SortKey::Number(d.checked_out as f64),
        2 => kit::SortKey::Number(d.bytes.unwrap_or(0) as f64),
        3 => kit::text_key(&d.authentication),
        4 => kit::text_key(&d.backup_path),
        5 => kit::SortKey::Number(f64::from(d.versions)),
        6 => kit::SortKey::Number(f64::from(u8::from(d.registered))),
        _ => kit::SortKey::Number(d.modified.unwrap_or(0) as f64),
    });
    if st.selected.as_ref().is_none_or(|n| !databases.iter().any(|d| d.name.eq_ignore_ascii_case(n))) && !st.stale {
        st.selected = rows.first().map(|d| d.name.clone());
    }
    let selected = rows.iter().position(|d| st.selected.as_ref().is_some_and(|n| d.name.eq_ignore_ascii_case(n)));
    let chosen = selected.and_then(|i| rows.get(i)).copied();
    let any_path = databases.iter().any(|d| !d.backup_path.is_empty());
    frame::bar(ui, |ui| toolbar(ui, here, st, chosen, any_path));
    if let Some(d) = chosen {
        let size = (ui.available_height() * 0.6).max(200.);
        frame::pane(ui, frame::At::Bottom, "database", size, |ui| database_pane(ui, here, st, d));
    }
    let columns = [
        Col::new(t!("librarian-col-database"), 160.),
        Col::new(t!("librarian-col-checked-out"), 88.).right(),
        Col::new(t!("librarian-col-size"), 76.).right(),
        Col::new(t!("librarian-col-authentication"), 104.),
        Col::rest(t!("librarian-col-backup")),
        Col::new(t!("librarian-col-versions"), 70.).right(),
        Col::new(t!("librarian-col-registered"), 84.),
        Col::new(t!("librarian-col-changed"), 80.).right(),
    ];
    let clicked = Grid::new("lib-databases", &columns).sort(&mut st.sort).selected(selected).show(ui, rows.len(), |r, col, ui| {
        let Some(d) = rows.get(r) else { return };
        let backed_up = !d.backup_path.is_empty();
        match col {
            0 => drop(ui.label(widgets::strong(ui, &d.name)).on_hover_text(&d.name)),
            1 => drop(ui.label(kit::count(d.checked_out as f64))),
            2 => drop(ui.label(d.bytes.map(|b| kit::bytes(b as f64)).unwrap_or_default())),
            3 => drop(ui.label(authentication_label(d.authentication == "strong"))),
            4 if backed_up => drop(ui.label(&d.backup_path).on_hover_text(&d.backup_path)),
            4 => drop(ui.label(egui::RichText::new(t!("librarian-no-backup")).color(style::warn(ui.visuals())))),
            5 if backed_up => drop(ui.label(d.versions.to_string())),
            5 => {}
            6 => drop(ui.label(if d.registered { t!("librarian-yes") } else { t!("librarian-no") })),
            _ => {
                if let Some(t) = d.modified {
                    ui.label(kit::when(t)).on_hover_text(kit::stamp(t));
                }
            }
        }
    });
    if let Some(d) = clicked.row.and_then(|r| rows.get(r)) {
        st.selected = Some(d.name.clone());
    }
    create(ui.ctx(), here, st);
}

/// Back up every database that has a path; register, unregister or
/// destroy the one chosen.
fn toolbar(ui: &mut egui::Ui, here: &mut Here, st: &mut State, chosen: Option<&LibDatabase>, any_path: bool) {
    if here.button_when(ui, any_path && !st.backup.loading(), "librarian.backup", &t!("librarian-back-up-now")) {
        st.backup.change(here.conn, t!("librarian-back-up-now"), "librarian.backup", json!({}));
    }
    frame::separator(ui);
    let registered = chosen.map(|d| d.registered);
    let register = here.button_when(ui, registered == Some(false), "librarian.database.register", &t!("librarian-register"));
    let unregister = here.button_when(ui, registered == Some(true), "librarian.database.unregister", &t!("librarian-unregister"));
    let started = here.snap.service("LS").is_some_and(|s| s.state == RunState::Started);
    let destroy = ui.add_enabled_ui(chosen.is_some() && !started, |ui| here.button(ui, "librarian.database.destroy", &t!("librarian-destroy-ask")));
    if started {
        destroy.response.on_hover_text(t!("librarian-stop-first"));
    }
    if st.backup.loading() {
        ui.spinner();
    }
    let Some(name) = chosen.map(|d| d.name.as_str()) else { return };
    if register {
        here.change(t!("librarian-registered", name = name), "librarian.database.register", json!({"name": name}));
        st.stale = true;
    }
    if unregister {
        here.change(t!("librarian-unregistered", name = name), "librarian.database.unregister", json!({"name": name}));
        st.stale = true;
    }
    if destroy.inner {
        here.confirm(&t!("librarian-destroy-title"), t!("librarian-destroy-text", name = name), &t!("librarian-destroy"), true, t!("librarian-destroyed", name = name), vec![("librarian.database.destroy", json!({"name": name}))]);
        st.stale = true;
    }
}

/// The chosen database: its libjects and its settings.
fn database_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, d: &LibDatabase) {
    if st.wanted.database != d.name {
        st.wanted = Wanted { database: d.name.clone(), ..Wanted::default() };
        st.libjects = Fetch::default();
        st.libject = None;
    }
    let listed = here.allowed("librarian.libjects");
    if listed == Allowed::Yes {
        if st.asked.as_ref() != Some(&st.wanted) {
            st.asked = Some(st.wanted.clone());
            st.libjects.expire();
        }
        let w = &st.wanted;
        let params = json!({"database": w.database, "match": w.matching.trim(), "checkedOut": w.checked_out, "offset": w.offset, "limit": PAGE});
        st.libjects.keep_fresh(here.conn, "librarian.libjects", params, Duration::from_secs(10));
    }
    let page = st.libjects.ok().cloned().unwrap_or_default();
    st.edit.follow(&d.name, Edit::of(d));
    frame::band(ui, &d.name, |_| {});
    let mut to = st.tab;
    let mut save = false;
    let tabs = [frame::Tab::new(Tab::Libjects, t!("librarian-tab-libjects")).count(page.total), frame::Tab::new(Tab::Settings, t!("librarian-tab-settings"))];
    frame::tabs_over(ui, &tabs, &mut to, |ui| match st.tab {
        Tab::Libjects => libject_tools(ui, here, st, &page),
        Tab::Settings => {
            let can = here.may("librarian.database.set") && st.edit.now.versions().is_some();
            save = st.edit.buttons(ui, can);
        }
    });
    if save {
        here.change(t!("librarian-saved", name = d.name.as_str()), "librarian.database.set", st.edit.now.json(&d.name));
        st.stale = true;
    }
    match st.tab {
        Tab::Libjects if listed != Allowed::Yes => frame::padded(ui, |ui| kit::unavailable(ui, listed)),
        Tab::Libjects => libjects(ui, st, &page.libjects),
        Tab::Settings => frame::padded(ui, |ui| settings(ui, here, &mut st.edit.now)),
    }
    st.tab = to;
}

fn settings(ui: &mut egui::Ui, here: &mut Here, e: &mut Edit) {
    const WIDE: f32 = 280.;
    ui.add_enabled_ui(here.may("librarian.database.set"), |ui| {
        widgets::form(ui, "lib-settings", |ui| {
            widgets::row(ui, &t!("librarian-row-readers"), |ui| entries::field(ui, here, &mut e.readers, WIDE, Takes::One(Entries::Groups)));
            widgets::row(ui, &t!("librarian-row-writers"), |ui| entries::field(ui, here, &mut e.writers, WIDE, Takes::One(Entries::Groups)));
            widgets::row(ui, &t!("librarian-row-authentication"), |ui| frame::choice(ui, "lib-auth", WIDE, &mut e.strong, &[true, false].map(|s| (s, authentication_label(s)))));
            widgets::row(ui, &t!("librarian-row-backup-path"), |ui| ui.add(widgets::text_edit(&mut e.backup_path).desired_width(WIDE)));
            widgets::row(ui, &t!("librarian-row-versions"), |ui| ui.add(widgets::text_edit(&mut e.versions).desired_width(60.)));
        });
    });
}

/// The filters over the libjects, their pages and Check In, right to left.
fn libject_tools(ui: &mut egui::Ui, here: &mut Here, st: &mut State, page: &Libjects) {
    let out = page.libjects.iter().find(|l| Some(&l.name) == st.libject.as_ref() && l.checked_out_by.is_some());
    let check_in = here.button_when(ui, out.is_some(), "librarian.libject.checkin", &t!("librarian-check-in"));
    if let Some(l) = out.filter(|_| check_in) {
        let by = l.checked_out_by.as_deref().unwrap_or_default();
        here.confirm(&t!("librarian-check-in-title"), t!("librarian-check-in-text", name = &l.name, user = by), &t!("librarian-check-in-button"), true, t!("librarian-checked-in", name = &l.name), vec![("librarian.libject.checkin", json!({"database": st.wanted.database, "name": l.name}))]);
        st.stale = true;
    }
    let before = (st.wanted.matching.clone(), st.wanted.checked_out);
    frame::choice(ui, "lib-which", 120., &mut st.wanted.checked_out, &[(false, t!("librarian-all-libjects")), (true, t!("librarian-only-checked-out"))]);
    kit::filter(ui, &mut st.wanted.matching, &t!("librarian-filter"), 170.);
    if before != (st.wanted.matching.clone(), st.wanted.checked_out) {
        st.wanted.offset = 0;
    }
    if page.total > PAGE {
        frame::pager(ui, &mut st.wanted.offset, page.libjects.len(), page.total, PAGE);
    }
}

fn libjects(ui: &mut egui::Ui, st: &mut State, rows: &[Libject]) {
    if st.libjects.ok().is_none() {
        frame::padded(ui, |ui| {
            st.libjects.show(ui);
        });
        return;
    }
    let selected = rows.iter().position(|l| Some(&l.name) == st.libject.as_ref());
    let columns = [Col::rest(t!("librarian-col-libject")), Col::new(t!("librarian-col-checked-out-by"), 300.), Col::new(t!("librarian-col-changed"), 100.).right()];
    let clicked = Grid::new("lib-libjects", &columns).selected(selected).show(ui, rows.len(), |r, col, ui| {
        let Some(l) = rows.get(r) else { return };
        match col {
            0 => drop(ui.label(widgets::strong(ui, &l.name)).on_hover_text(&l.name)),
            1 => drop(ui.label(widgets::strong(ui, l.checked_out_by.as_deref().unwrap_or_default()))),
            _ => {
                if let Some(t) = l.changed {
                    ui.label(kit::when(t)).on_hover_text(kit::stamp(t));
                }
            }
        }
    });
    if let Some(l) = clicked.row.and_then(|r| rows.get(r)) {
        st.libject = Some(l.name.clone());
    }
}

fn create(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(name) = &mut st.creating else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog(&t!("librarian-create-title"), &mut open).default_width(400.).show(ctx, |ui| {
        widgets::form(ui, "lib-create", |ui| widgets::row(ui, &t!("librarian-row-name"), |ui| ui.add(widgets::text_edit(name).desired_width(220.))));
        ui.add_space(8.);
        match widgets::dialog_buttons(ui, &t!("librarian-create-button"), !name.trim().is_empty(), false) {
            Some(true) => {
                let name = name.trim();
                here.change(t!("librarian-created", name = name), "librarian.database.create", json!({"name": name}));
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
