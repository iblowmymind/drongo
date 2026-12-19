//! The File Service: volumes, their state, the file drawers on each with
//! owner, size, limit and access list.

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{style, widgets};
use crate::fleet::Allowed;
use crate::model::{Drawer, FileEntry, Rights, Volume, VolumeState};
use eframe::egui;
use serde_json::json;

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    Volume { name: String },
    Drawer { name: String, owner: String, limit: u64 },
    Access { drawer: String, member: String, rights: u8 },
    Limit { drawer: String, name: String, owner: String, limit: u64 },
}

#[derive(Default)]
pub struct State {
    volume: Option<String>,
    drawer: Option<String>,
    filter: String,
    sort: Sort,
    dialog: Dialog,
    /// The folder shown in Files: the drawer, then folders in it.
    path: Vec<String>,
    files: Fetch<Vec<FileEntry>>,
    /// What `files` was asked for: volume and path.
    browsed: Option<(String, String)>,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let Some(volumes) = here.snap.volumes.clone() else {
        kit::header(ui, "File Service", "", |_| {});
        kit::unavailable(ui, "volumes", here.allowed("fs.volumes"));
        return;
    };
    if st.volume.as_ref().is_none_or(|v| !volumes.iter().any(|x| &x.name == v)) {
        st.volume = volumes.first().map(|v| v.name.clone());
    }
    let drawers: usize = volumes.iter().map(|v| v.drawers.len()).sum();
    let pages: u64 = volumes.iter().flat_map(|v| &v.drawers).map(|d| d.pages).sum();
    kit::header(ui, "File Service", &format!("{} volume{}, {drawers} drawer{}, {} pages", volumes.len(), kit::plural(volumes.len()), kit::plural(drawers), kit::count(pages as f64)), |ui| {
        if here.button(ui, "fs.drawer.add", "Add Drawer…") {
            st.dialog = Dialog::Drawer { name: String::new(), owner: String::new(), limit: 0 };
        }
        if here.button(ui, "fs.volume.create", "New Volume…") {
            st.dialog = Dialog::Volume { name: String::new() };
        }
    });
    let current = volumes.iter().find(|v| Some(&v.name) == st.volume.as_ref()).cloned();
    kit::split(ui, 0.26, |ui, side| match side {
        kit::Side::Left => {
            widgets::card(ui, "Volumes", |ui| {
                for v in &volumes {
                    let sel = Some(&v.name) == st.volume.as_ref();
                    let r = ui.add(egui::Button::selectable(sel, "").min_size(egui::vec2(ui.available_width(), 40.)));
                    let p = ui.painter();
                    let lamp = match v.state {
                        VolumeState::Online => Some(style::ok(ui.visuals())),
                        VolumeState::Open => Some(style::amber(ui.visuals())),
                        VolumeState::Closed => None,
                    };
                    widgets::lamp(p, r.rect.left_center() + egui::vec2(12., -7.), lamp, style::secondary(ui.visuals()));
                    p.text(r.rect.left_center() + egui::vec2(24., -7.), egui::Align2::LEFT_CENTER, v.name.split(':').next().unwrap_or(&v.name), egui::TextStyle::Body.resolve(ui.style()), ui.visuals().strong_text_color());
                    p.text(r.rect.left_center() + egui::vec2(24., 9.), egui::Align2::LEFT_CENTER, format!("{} · {} drawers", v.state.text(), v.drawers.len()), egui::FontId::proportional(11.), style::secondary(ui.visuals()));
                    if r.clicked() {
                        st.volume = Some(v.name.clone());
                        st.drawer = None;
                    }
                }
            });
            if let Some(v) = &current {
                widgets::card(ui, "Volume state", |ui| {
                    widgets::hint(ui, "Online: clients can use it. Open: only the server reaches it. Closed: nobody does.");
                    ui.horizontal(|ui| {
                        for s in VolumeState::ALL {
                            let sel = v.state == s;
                            let can = here.may("fs.volume.state");
                            if ui.add_enabled(can && !sel, egui::Button::selectable(sel, s.text())).clicked() {
                                here.change(format!("Set {} {}", v.name, s.text()), "fs.volume.state", json!({"name": v.name, "state": s.text()}));
                            }
                        }
                    });
                    if v.state != VolumeState::Online && here.button(ui, "fs.volume.delete", "Delete Volume…") {
                        here.confirm(
                            "Delete Volume",
                            format!("Delete the volume {} with its {} drawer{} and every file in them? This cannot be undone.", v.name, v.drawers.len(), kit::plural(v.drawers.len())),
                            "Delete",
                            true,
                            format!("Deleted volume {}", v.name),
                            vec![("fs.volume.delete", json!({"name": v.name, "force": true}))],
                        );
                    }
                    if v.state == VolumeState::Online && here.may("fs.volume.delete") {
                        widgets::hint(ui, "To delete the volume, take it offline (Open or Closed) first.");
                    }
                });
            }
        }
        kit::Side::Right => {
            if let Some(v) = &current {
                drawers_card(ui, here, st, v);
            }
        }
    });
    dialogs(ui.ctx(), here, st);
}

fn drawers_card(ui: &mut egui::Ui, here: &mut Here, st: &mut State, v: &Volume) {
    widgets::card(ui, &format!("Drawers on {}", v.name), |ui| {
        ui.horizontal(|ui| {
            kit::filter(ui, &mut st.filter, "Filter drawers or owners", 220.);
            if ui.button("Copy as CSV").clicked() {
                let rows: Vec<Vec<String>> = v.drawers.iter().map(|d| vec![d.name.clone(), d.owner.clone(), d.pages.to_string(), d.page_limit.to_string()]).collect();
                ui.ctx().copy_text(kit::csv(&["Drawer", "Owner", "Pages", "Page limit"], &rows));
            }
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
            widgets::hint(ui, "No drawers here yet.");
        }
        let selected = rows.iter().position(|d| Some(&d.name) == st.drawer.as_ref());
        let clicked = kit::table(ui, "drawers", &["Drawer", "Owner", "Pages", "Limit", "Used"], Some(&mut st.sort), rows.len(), selected, 300., |r, c, ui| {
            let Some(d) = rows.get(r) else { return };
            match c {
                0 => drop(ui.label(&d.name)),
                1 => drop(ui.label(d.owner.split(':').next().unwrap_or(&d.owner)).on_hover_text(&d.owner)),
                2 => drop(ui.label(kit::count(d.pages as f64))),
                3 => drop(ui.label(if d.page_limit == 0 { "None".into() } else { kit::count(d.page_limit as f64) })),
                _ => match d.fill() {
                    Some(f) => {
                        kit::meter(ui, 80., f);
                        ui.label(format!("{:.0}%", f * 100.));
                    }
                    None => drop(widgets::quiet(ui, "—").on_hover_text("No limit")),
                },
            }
        });
        if let Some(d) = clicked.and_then(|r| rows.get(r)) {
            st.drawer = Some(d.name.clone());
        }
        let Some(d) = v.drawers.iter().find(|d| Some(&d.name) == st.drawer.as_ref()).cloned() else { return };
        widgets::divider(ui, 8.);
        ui.horizontal(|ui| {
            widgets::title_label(ui, &d.name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if here.primary(ui, "fs.drawer.delete", "Delete Drawer", true) {
                    here.confirm(
                        "Delete Drawer",
                        format!("Delete the drawer {} on {} and every file in it? This cannot be undone.", d.name, v.name),
                        "Delete",
                        true,
                        format!("Deleted drawer {}", d.name),
                        vec![("fs.drawer.delete", json!({"volume": v.name, "name": d.name}))],
                    );
                }
                if here.button(ui, "fs.drawer.set", "Rename, Owner, Limit…") {
                    st.dialog = Dialog::Limit { drawer: d.name.clone(), name: d.name.clone(), owner: d.owner.clone(), limit: d.page_limit };
                }
                if here.button(ui, "fs.drawer.access.set", "Add Access…") {
                    st.dialog = Dialog::Access { drawer: d.name.clone(), member: String::new(), rights: 1 };
                }
            });
        });
        widgets::quiet(ui, "Access list");
        if d.access.is_empty() {
            widgets::hint(ui, "Only the owner.");
        }
        for a in &d.access {
            ui.horizontal(|ui| {
                ui.label(&a.member);
                widgets::quiet(ui, a.rights.text());
                if here.may("fs.drawer.access.set") && ui.small_button("Remove").clicked() {
                    here.change(format!("Removed {} from {}", a.member, d.name), "fs.drawer.access.set", json!({"volume": v.name, "drawer": d.name, "member": a.member, "rights": Rights(0).list()}));
                }
            });
        }
        if here.allowed("fs.drawer.access.set") == Allowed::Missing {
            widgets::hint(ui, "This server's Drongo cannot change access lists through the API yet; use the Executive.");
        }
        widgets::divider(ui, 8.);
        files(ui, here, st, v, &d);
    });
}

/// The files in the chosen drawer, a folder at a time.
fn files(ui: &mut egui::Ui, here: &mut Here, st: &mut State, v: &Volume, d: &Drawer) {
    if st.path.first() != Some(&d.name) {
        st.path = vec![d.name.clone()];
    }
    let path = st.path.join("/");
    ui.horizontal(|ui| {
        widgets::quiet(ui, "Files in");
        let mut back = None;
        for (i, part) in st.path.iter().enumerate() {
            if i > 0 {
                widgets::quiet(ui, "›");
            }
            if ui.link(part).clicked() {
                back = Some(i + 1);
            }
        }
        if let Some(n) = back {
            st.path.truncate(n);
        }
    });
    match here.allowed("fs.browse") {
        Allowed::Yes => {}
        other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => return kit::unavailable(ui, "files", other),
    }
    let key = (v.name.clone(), path.clone());
    if st.browsed.as_ref() != Some(&key) {
        st.files = Fetch::default();
        st.browsed = Some(key);
    }
    st.files.keep_fresh(here.conn, "fs.browse", json!({"volume": v.name, "path": path}), std::time::Duration::from_secs(10));
    let Some(list) = st.files.show(ui) else { return };
    if list.is_empty() {
        widgets::hint(ui, "Empty.");
        return;
    }
    let now = here.snap.info.now;
    let mut open = None;
    kit::table(ui, "files", &["Name", "Version", "Size", "Modified", "By"], None, list.len(), None, 260., |r, c, ui| {
        let Some(f) = list.get(r) else { return };
        match c {
            0 if f.is_directory => {
                if ui.link(format!("{}/", f.name)).clicked() {
                    open = Some(f.name.clone());
                }
            }
            0 => drop(ui.label(&f.name)),
            1 => drop(ui.label(f.version.map_or_else(String::new, |v| format!("!{v}")))),
            2 => drop(ui.label(f.size.map_or_else(String::new, |b| kit::bytes(b as f64)))),
            3 => drop(ui.label(f.modified_on.map_or_else(String::new, |t| kit::ago(t, now)))),
            _ => drop(ui.label(f.modified_by.clone().unwrap_or_default())),
        }
    });
    if let Some(name) = open {
        st.path.push(name);
    }
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let volume = st.volume.clone().unwrap_or_default();
    let mut open = true;
    let mut close = false;
    match &mut st.dialog {
        Dialog::None => return,
        Dialog::Volume { name } => {
            widgets::dialog("New Volume", &mut open).show(ctx, |ui| {
                widgets::hint(ui, "A volume is a folder of drawers in the prefix's fs/ folder, named as a Clearinghouse file service.");
                widgets::form(ui, "vol", |ui| widgets::row(ui, "Name", |ui| ui.add(widgets::text_edit(name).hint_text("Archive").desired_width(240.))));
                match widgets::dialog_buttons(ui, "Create", !name.trim().is_empty(), false) {
                    Some(true) => {
                        here.change(format!("Created volume {}", name.trim()), "fs.volume.create", json!({"name": name.trim()}));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Drawer { name, owner, limit } => {
            widgets::dialog("Add Drawer", &mut open).show(ctx, |ui| {
                widgets::form(ui, "drawer", |ui| {
                    widgets::row(ui, "Volume", |ui| ui.label(&volume));
                    widgets::row(ui, "Drawer", |ui| ui.add(widgets::text_edit(name).desired_width(240.)));
                    widgets::row(ui, "Owner", |ui| ui.add(widgets::text_edit(owner).hint_text("a user").desired_width(240.)));
                    widgets::row(ui, "Page limit", |ui| {
                        ui.add(egui::DragValue::new(limit).range(0..=u32::MAX));
                        widgets::quiet(ui, "0 is no limit")
                    });
                });
                match widgets::dialog_buttons(ui, "Add", !name.trim().is_empty() && !owner.trim().is_empty(), false) {
                    Some(true) => {
                        here.change(format!("Added drawer {}", name.trim()), "fs.drawer.add", json!({"volume": volume, "name": name.trim(), "owner": owner.trim(), "pageLimit": limit}));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Access { drawer, member, rights } => {
            widgets::dialog("Add Access", &mut open).show(ctx, |ui| {
                widgets::form(ui, "access", |ui| {
                    widgets::row(ui, "Drawer", |ui| ui.label(drawer.as_str()));
                    widgets::row(ui, "Member", |ui| ui.add(widgets::text_edit(member).hint_text("a user or group, or *:domain:org").desired_width(240.)));
                    widgets::row(ui, "Rights", |ui| {
                        for (bit, n) in Rights::NAMES {
                            let mut on = *rights & bit != 0;
                            if ui.checkbox(&mut on, n).changed() {
                                *rights ^= bit;
                            }
                        }
                    });
                });
                match widgets::dialog_buttons(ui, "Add", !member.trim().is_empty() && *rights != 0, false) {
                    Some(true) => {
                        here.change(format!("Gave {} {} on {drawer}", member.trim(), Rights(*rights).text()), "fs.drawer.access.set", json!({"volume": volume, "drawer": drawer, "member": member.trim(), "rights": Rights(*rights).list()}));
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Limit { drawer, name, owner, limit } => {
            widgets::dialog("Change Drawer", &mut open).show(ctx, |ui| {
                widgets::form(ui, "limit", |ui| {
                    widgets::row(ui, "Name", |ui| ui.add(widgets::text_edit(name).desired_width(240.)));
                    widgets::row(ui, "Owner", |ui| ui.add(widgets::text_edit(owner).desired_width(240.)));
                    widgets::row(ui, "Page limit", |ui| ui.add(egui::DragValue::new(limit).range(0..=u32::MAX)));
                });
                match widgets::dialog_buttons(ui, "Save", !owner.trim().is_empty() && !name.trim().is_empty(), false) {
                    Some(true) => {
                        here.change(format!("Changed drawer {drawer}"), "fs.drawer.set", json!({"volume": volume, "drawer": drawer, "name": name.trim(), "owner": owner.trim(), "pageLimit": limit}));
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
