//! The File Service: volumes, their state, the file drawers on each with
//! owner, size, limit and access list.

use super::super::kit::{self, Here, Sort};
use super::{backup, browse};
use super::super::{style, widgets};
use crate::fleet::Allowed;
use crate::model::{Drawer, Rights, Volume, VolumeState};
use eframe::egui;
use serde_json::json;

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    Volume { name: String },
    Drawer { name: String, owner: String, limit: u64 },
    Access { drawer: String, member: String, rights: u8 },
}

/// What a drawer's details hold before Save, and the drawer they were
/// taken from: its volume, and itself as the server had it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Edit {
    of: (String, String, String, u64),
    name: String,
    owner: String,
    limit: u64,
}

impl Edit {
    fn new(v: &Volume, d: &Drawer) -> Edit {
        Edit { of: Edit::key(v, d), name: d.name.clone(), owner: d.owner.clone(), limit: d.page_limit }
    }

    fn key(v: &Volume, d: &Drawer) -> (String, String, String, u64) {
        (v.name.clone(), d.name.clone(), d.owner.clone(), d.page_limit)
    }

    fn changed(&self) -> bool {
        let (_, name, owner, limit) = &self.of;
        (self.name.trim(), self.owner.trim(), self.limit) != (name, owner, *limit)
    }

    fn can_save(&self) -> bool {
        self.changed() && !self.name.trim().is_empty() && !self.owner.trim().is_empty()
    }
}

#[derive(Default)]
pub struct State {
    volume: Option<String>,
    drawer: Option<String>,
    filter: String,
    sort: Sort,
    /// The member chosen on the chosen drawer's access list.
    member: Option<String>,
    dialog: Dialog,
    edit: Option<Edit>,
    /// The chosen drawer's new name, until the server has it.
    renamed: Option<String>,
    /// The height the chosen drawer's card needed last frame, which the
    /// table above it leaves free.
    details: f32,
    tab: Tab,
    browse: browse::State,
    backup: backup::State,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Drawers,
    Browse,
    Backup,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let Some(volumes) = here.snap.volumes.clone() else {
        super::services::header(ui, here, "FS", &t!("files-title"), "", |_, _| {});
        kit::unavailable(ui, kit::Subject::Volumes, here.allowed("fs.volumes"));
        return;
    };
    if st.volume.as_ref().is_none_or(|v| !volumes.iter().any(|x| &x.name == v)) {
        st.volume = volumes.first().map(|v| v.name.clone());
    }
    super::services::header(ui, here, "FS", &t!("files-title"), "", |ui, here| {
        if !volumes.is_empty() && here.button(ui, "fs.drawer.add", &t!("files-add-drawer")) {
            st.dialog = Dialog::Drawer { name: String::new(), owner: String::new(), limit: 0 };
        }
        if here.button(ui, "fs.volume.create", &t!("files-new-volume")) {
            st.dialog = Dialog::Volume { name: String::new() };
        }
    });
    if volumes.is_empty() {
        widgets::page(ui, |ui| {
            widgets::card(ui, &t!("files-no-volumes"), |ui| {
                widgets::hint(ui, &t!("files-no-volumes-hint"));
            });
        });
        dialogs(ui.ctx(), here, st);
        return;
    }
    let (drawers_tab, browse_tab, backup_tab) = (t!("files-tab-drawers"), t!("files-tab-browse"), t!("files-tab-backup"));
    kit::tabs(ui, &[(Tab::Drawers, drawers_tab.as_str()), (Tab::Browse, browse_tab.as_str()), (Tab::Backup, backup_tab.as_str())], &mut st.tab);
    ui.add_space(4.);
    match st.tab {
        Tab::Drawers => drawers(ui, here, st, &volumes),
        Tab::Browse => browse::show(ui, here, &mut st.browse, &volumes),
        Tab::Backup => backup::show(ui, here, &mut st.backup, &volumes),
    }
    dialogs(ui.ctx(), here, st);
}

/// The Volumes and Drawers tab.
fn drawers(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume]) {
    figures(ui, volumes);
    let current = volumes.iter().find(|v| Some(&v.name) == st.volume.as_ref()).cloned();
    kit::split(ui, 0.26, |ui, side| match (side, &current) {
        (kit::Side::Left, _) => volumes_card(ui, here, st, volumes, current.as_ref()),
        (kit::Side::Right, Some(v)) => {
            if let Some(name) = st.renamed.take_if(|n| v.drawers.iter().any(|d| d.name == *n)) {
                st.drawer = Some(name);
            }
            let drawer = v.drawers.iter().find(|d| Some(&d.name) == st.drawer.as_ref()).cloned();
            drawers_card(ui, here, st, v, drawer.is_some());
            if let Some(d) = drawer {
                let top = ui.cursor().top();
                drawer_card(ui, here, st, v, &d);
                st.details = ui.cursor().top() - top;
            }
        }
        (kit::Side::Right, None) => {}
    });
}

fn figures(ui: &mut egui::Ui, volumes: &[Volume]) {
    let drawers = || volumes.iter().flat_map(|v| &v.drawers);
    let offline = volumes.iter().filter(|v| v.state != VolumeState::Online).count();
    let full = drawers().filter(|d| d.fill().is_some_and(|f| f >= 0.9)).count();
    let pages: u64 = drawers().map(|d| d.pages).sum();
    let items = [
        kit::Figure::new(t!("files-volumes"), volumes.len().to_string()).note(if offline > 0 { t!("files-volumes-offline", count = offline) } else { String::new() }),
        kit::Figure::new(t!("files-drawers"), kit::count(drawers().count() as f64)).note(if full > 0 { t!("files-drawers-full", count = full) } else { String::new() }),
        // A page is 512 bytes.
        kit::Figure::new(t!("files-storage"), kit::bytes((pages * 512) as f64)).note(t!("files-storage-pages", count = pages, shown = kit::count(pages as f64))),
    ];
    kit::figures(ui, &items);
}

fn volume_lamp(v: &egui::Visuals, s: VolumeState) -> Option<egui::Color32> {
    match s {
        VolumeState::Online => Some(style::ok(v)),
        VolumeState::Open => Some(style::amber(v)),
        VolumeState::Closed => None,
    }
}

fn volumes_card(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume], current: Option<&Volume>) {
    widgets::card(ui, &t!("files-volumes"), |ui| {
        let room = (ui.available_height() - 110.).max(120.);
        egui::ScrollArea::vertical().max_height(room).auto_shrink([false, true]).show(ui, |ui| {
            for v in volumes {
                let sel = Some(&v.name) == st.volume.as_ref();
                let pages: u64 = v.drawers.iter().map(|d| d.pages).sum();
                let line = t!("files-volume-line", drawers = v.drawers.len(), size = kit::bytes((pages * 512) as f64));
                let r = kit::two_line_row(ui, sel, volume_lamp(ui.visuals(), v.state), v.name.split(':').next().unwrap_or(&v.name), &line);
                if r.clicked() {
                    st.volume = Some(v.name.clone());
                    st.drawer = None;
                }
            }
        });
        let Some(v) = current else { return };
        widgets::divider(ui, style::GAP);
        ui.horizontal(|ui| {
            ui.label(t!("files-volume-state"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut state = v.state;
                if kit::segmented(ui, &VolumeState::ALL.map(|s| (s, s.text())), &mut state, here.may("fs.volume.state")) {
                    here.change(t!("files-set-volume-state", name = v.name, state = state.text()), "fs.volume.state", json!({"name": v.name, "state": state.api()}));
                }
            });
        });
        let online = v.state == VolumeState::Online;
        let delete = ui.add_enabled_ui(!online, |ui| here.button(ui, "fs.volume.delete", &t!("files-delete-volume")));
        if online {
            delete.response.on_hover_text(t!("files-delete-volume-online"));
        }
        if delete.inner {
            here.confirm(
                &t!("files-delete-volume-title"),
                t!("files-delete-volume-text", name = v.name, count = v.drawers.len()),
                &t!("files-delete-button"),
                true,
                t!("files-deleted-volume", name = v.name),
                vec![("fs.volume.delete", json!({"name": v.name, "force": true}))],
            );
        }
    });
}

fn drawers_card(ui: &mut egui::Ui, here: &Here, st: &mut State, v: &Volume, chosen: bool) {
    widgets::card(ui, &t!("files-drawers-on", volume = v.name), |ui| {
        ui.horizontal(|ui| {
            kit::filter(ui, &mut st.filter, &t!("files-filter-hint"), 220.);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(t!("files-copy-csv")).clicked() {
                    let rows: Vec<Vec<String>> = v.drawers.iter().map(|d| vec![d.name.clone(), d.owner.clone(), d.pages.to_string(), d.page_limit.to_string()]).collect();
                    let headers = [t!("files-col-drawer"), t!("files-col-owner"), t!("files-col-pages"), t!("files-csv-page-limit")];
                    let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
                    ui.ctx().copy_text(kit::csv(&headers, &rows));
                }
                let drawer = st.drawer.clone().filter(|_| chosen && here.may("fs.browse"));
                if ui.add_enabled(drawer.is_some(), egui::Button::new(t!("files-browse"))).clicked() {
                    if let Some(d) = drawer {
                        st.browse.open(&v.name, &d);
                        st.tab = Tab::Browse;
                    }
                }
            });
        });
        ui.add_space(4.);
        let mut rows: Vec<&Drawer> = v.drawers.iter().filter(|d| kit::matches(&st.filter, &format!("{} {}", d.name, d.owner))).collect();
        st.sort.apply(&mut rows, |d, c| match c {
            0 => kit::text_key(&d.name),
            1 => kit::text_key(&d.owner),
            2 => kit::SortKey::Number(d.pages as f64),
            3 => kit::SortKey::Number(d.page_limit as f64),
            _ => kit::SortKey::Number(f64::from(d.fill().unwrap_or(0.))),
        });
        if rows.is_empty() {
            widgets::hint(ui, &t!("files-no-drawers"));
            return;
        }
        let selected = rows.iter().position(|d| Some(&d.name) == st.drawer.as_ref());
        let headers = [t!("files-col-drawer"), t!("files-col-owner"), t!("files-col-pages"), t!("files-col-limit"), t!("files-col-used")];
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        let below = if chosen { st.details } else { 0. };
        let height = (ui.available_height() - 56. - below).max(120.);
        let clicked = kit::table(ui, "drawers", &headers, Some(&mut st.sort), rows.len(), selected, height, |r, c, ui| {
            let Some(d) = rows.get(r) else { return };
            match c {
                0 => drop(ui.label(widgets::strong(ui, &d.name))),
                1 => drop(ui.label(d.owner.split(':').next().unwrap_or(&d.owner)).on_hover_text(&d.owner)),
                2 => drop(ui.label(kit::count(d.pages as f64))),
                3 => drop(ui.label(if d.page_limit == 0 { t!("files-limit-none") } else { kit::count(d.page_limit as f64) })),
                _ => match d.fill() {
                    Some(f) => {
                        kit::meter(ui, 80., f);
                        ui.label(t!("files-used-percent", percent = format!("{:.0}", f * 100.)));
                    }
                    None => drop(widgets::quiet(ui, "—").on_hover_text(t!("files-no-limit"))),
                },
            }
        });
        if let Some(d) = clicked.and_then(|r| rows.get(r)) {
            st.drawer = Some(d.name.clone());
        }
    });
}

/// The chosen drawer: its name, owner and limit to change, and who else
/// may use it.
fn drawer_card(ui: &mut egui::Ui, here: &mut Here, st: &mut State, v: &Volume, d: &Drawer) {
    widgets::card(ui, "", |ui| {
        kit::card_title(ui, &d.name, |ui| {
            if here.primary(ui, "fs.drawer.delete", &t!("files-delete-drawer"), true) {
                here.confirm(
                    &t!("files-delete-drawer-title"),
                    t!("files-delete-drawer-text", name = d.name, volume = v.name),
                    &t!("files-delete-button"),
                    true,
                    t!("files-deleted-drawer", name = d.name),
                    vec![("fs.drawer.delete", json!({"volume": v.name, "name": d.name}))],
                );
            }
        });
        let key = Edit::key(v, d);
        let edit = match &mut st.edit {
            Some(e) if e.of == key => e,
            other => other.insert(Edit::new(v, d)),
        };
        let mut renamed = None;
        kit::split(ui, 0.5, |ui, side| match side {
            kit::Side::Left => {
                let can = here.may("fs.drawer.set");
                ui.add_enabled_ui(can, |ui| {
                    widgets::form(ui, "drawer-edit", |ui| {
                        widgets::row(ui, &t!("files-row-name"), |ui| ui.add(widgets::text_edit(&mut edit.name).desired_width(200.)));
                        widgets::row(ui, &t!("files-row-owner"), |ui| ui.add(widgets::text_edit(&mut edit.owner).desired_width(200.)));
                        widgets::row(ui, &t!("files-row-page-limit"), |ui| {
                            ui.add(egui::DragValue::new(&mut edit.limit).range(0..=u32::MAX));
                            widgets::quiet(ui, t!("files-page-limit-zero"))
                        });
                    });
                });
                ui.add_space(4.);
                ui.add_enabled_ui(edit.can_save(), |ui| {
                    if here.primary(ui, "fs.drawer.set", &t!("files-save-button"), false) {
                        let name = edit.name.trim().to_string();
                        here.change(t!("files-changed-drawer", drawer = d.name), "fs.drawer.set", json!({"volume": v.name, "drawer": d.name, "name": name, "owner": edit.owner.trim(), "pageLimit": edit.limit}));
                        renamed = Some(name);
                    }
                });
            }
            kit::Side::Right => {
                ui.horizontal(|ui| {
                    ui.label(t!("files-access-list"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if here.button(ui, "fs.drawer.access.set", &t!("files-add-access")) {
                            st.dialog = Dialog::Access { drawer: d.name.clone(), member: String::new(), rights: 1 };
                        }
                        let member = st.member.clone().filter(|m| d.access.iter().any(|a| a.member == *m));
                        ui.add_enabled_ui(member.is_some(), |ui| {
                            if here.button(ui, "fs.drawer.access.set", &t!("files-access-remove")) {
                                if let Some(m) = &member {
                                    here.change(t!("files-access-removed", member = m, drawer = d.name), "fs.drawer.access.set", json!({"volume": v.name, "drawer": d.name, "member": m, "rights": Rights(0).list()}));
                                }
                            }
                        });
                    });
                });
                if d.access.is_empty() {
                    widgets::hint(ui, &t!("files-access-only-owner"));
                } else {
                    let headers = [t!("files-col-member"), t!("files-col-rights")];
                    let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
                    let selected = d.access.iter().position(|a| st.member.as_ref() == Some(&a.member));
                    let clicked = kit::table(ui, "drawer-access", &headers, None, d.access.len(), selected, 110., |r, c, ui| {
                        let Some(a) = d.access.get(r) else { return };
                        ui.label(if c == 0 { a.member.clone() } else { a.rights.text() });
                    });
                    if let Some(a) = clicked.and_then(|r| d.access.get(r)) {
                        st.member = Some(a.member.clone());
                    }
                }
                if here.allowed("fs.drawer.access.set") == Allowed::Missing {
                    widgets::hint(ui, &t!("files-access-too-old"));
                }
            }
        });
        // Keep it chosen under its new name.
        if renamed.is_some() {
            st.renamed = renamed;
        }
    });
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let volume = st.volume.clone().unwrap_or_default();
    let mut open = true;
    let mut close = false;
    match &mut st.dialog {
        Dialog::None => return,
        Dialog::Volume { name } => {
            let title = t!("files-new-volume-title");
            widgets::dialog(&title, &mut open).show(ctx, |ui| {
                widgets::form(ui, "vol", |ui| widgets::row(ui, &t!("files-row-name"), |ui| ui.add(widgets::text_edit(name).hint_text(t!("files-new-volume-name-hint")).desired_width(240.))));
                match widgets::dialog_buttons(ui, &t!("files-create-button"), !name.trim().is_empty(), false) {
                    Some(true) => {
                        here.change(t!("files-created-volume", name = name.trim()), "fs.volume.create", json!({"name": name.trim()}));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Drawer { name, owner, limit } => {
            let title = t!("files-add-drawer-title");
            widgets::dialog(&title, &mut open).show(ctx, |ui| {
                widgets::form(ui, "drawer", |ui| {
                    widgets::row(ui, &t!("files-row-volume"), |ui| ui.label(&volume));
                    widgets::row(ui, &t!("files-row-drawer"), |ui| ui.add(widgets::text_edit(name).desired_width(240.)));
                    widgets::row(ui, &t!("files-row-owner"), |ui| ui.add(widgets::text_edit(owner).hint_text(t!("files-owner-hint")).desired_width(240.)));
                    widgets::row(ui, &t!("files-row-page-limit"), |ui| {
                        ui.add(egui::DragValue::new(limit).range(0..=u32::MAX));
                        widgets::quiet(ui, t!("files-page-limit-zero"))
                    });
                });
                match widgets::dialog_buttons(ui, &t!("files-add-button"), !name.trim().is_empty() && !owner.trim().is_empty(), false) {
                    Some(true) => {
                        here.change(t!("files-added-drawer", name = name.trim()), "fs.drawer.add", json!({"volume": volume, "name": name.trim(), "owner": owner.trim(), "pageLimit": limit}));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Access { drawer, member, rights } => {
            let title = t!("files-add-access-title");
            widgets::dialog(&title, &mut open).show(ctx, |ui| {
                widgets::form(ui, "access", |ui| {
                    widgets::row(ui, &t!("files-row-drawer"), |ui| ui.label(drawer.as_str()));
                    widgets::row(ui, &t!("files-row-member"), |ui| ui.add(widgets::text_edit(member).hint_text(t!("files-member-hint")).desired_width(240.)));
                    widgets::row(ui, &t!("files-row-rights"), |ui| {
                        for (bit, _) in Rights::NAMES {
                            let mut on = *rights & bit != 0;
                            if ui.checkbox(&mut on, Rights::label(bit)).changed() {
                                *rights ^= bit;
                            }
                        }
                    });
                });
                match widgets::dialog_buttons(ui, &t!("files-add-button"), !member.trim().is_empty() && *rights != 0, false) {
                    Some(true) => {
                        here.change(t!("files-gave-access", member = member.trim(), rights = Rights(*rights).text(), drawer = drawer.as_str()), "fs.drawer.access.set", json!({"volume": volume, "drawer": drawer, "member": member.trim(), "rights": Rights(*rights).list()}));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
    }
    if close || !open {
        st.dialog = Dialog::None;
    }
}
