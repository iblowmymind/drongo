//! The File Service: volumes, their state, the file drawers on each with
//! owner, size, limit and access list.

use super::super::kit::{self, Here, Sort};
use super::browse;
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
    Limit { drawer: String, name: String, owner: String, limit: u64 },
}

#[derive(Default)]
pub struct State {
    volume: Option<String>,
    drawer: Option<String>,
    filter: String,
    sort: Sort,
    dialog: Dialog,
    tab: Tab,
    browse: browse::State,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Drawers,
    Browse,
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
    let drawers: usize = volumes.iter().map(|v| v.drawers.len()).sum();
    let pages: u64 = volumes.iter().flat_map(|v| &v.drawers).map(|d| d.pages).sum();
    let note = t!("files-header-note", volumes = volumes.len(), drawers = drawers, pages = pages, shown = kit::count(pages as f64));
    super::services::header(ui, here, "FS", &t!("files-title"), &note, |ui, here| {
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
    let (drawers_tab, browse_tab) = (t!("files-tab-drawers"), t!("files-tab-browse"));
    kit::tabs(ui, &[(Tab::Drawers, drawers_tab.as_str()), (Tab::Browse, browse_tab.as_str())], &mut st.tab);
    ui.add_space(4.);
    if st.tab == Tab::Browse {
        browse::show(ui, here, &mut st.browse, &volumes);
        dialogs(ui.ctx(), here, st);
        return;
    }
    let current = volumes.iter().find(|v| Some(&v.name) == st.volume.as_ref()).cloned();
    kit::split(ui, 0.26, |ui, side| match side {
        kit::Side::Left => {
            widgets::card(ui, &t!("files-volumes"), |ui| {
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
                    p.text(r.rect.left_center() + egui::vec2(24., 9.), egui::Align2::LEFT_CENTER, t!("files-volume-line", state = v.state.text(), drawers = v.drawers.len()), egui::FontId::proportional(11.), style::secondary(ui.visuals()));
                    if r.clicked() {
                        st.volume = Some(v.name.clone());
                        st.drawer = None;
                    }
                }
            });
            if let Some(v) = &current {
                widgets::card(ui, &t!("files-volume-state"), |ui| {
                    ui.horizontal(|ui| {
                        for s in VolumeState::ALL {
                            let sel = v.state == s;
                            let can = here.may("fs.volume.state");
                            if ui.add_enabled(can && !sel, egui::Button::selectable(sel, s.text())).clicked() {
                                // The state's word is also what the server takes.
                                here.change(t!("files-set-volume-state", name = v.name, state = s.text()), "fs.volume.state", json!({"name": v.name, "state": s.api()}));
                            }
                        }
                    });
                    if v.state != VolumeState::Online && here.button(ui, "fs.volume.delete", &t!("files-delete-volume")) {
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
    widgets::card(ui, &t!("files-drawers-on", volume = v.name), |ui| {
        ui.horizontal(|ui| {
            kit::filter(ui, &mut st.filter, &t!("files-filter-hint"), 220.);
            if ui.button(t!("files-copy-csv")).clicked() {
                let rows: Vec<Vec<String>> = v.drawers.iter().map(|d| vec![d.name.clone(), d.owner.clone(), d.pages.to_string(), d.page_limit.to_string()]).collect();
                let headers = [t!("files-col-drawer"), t!("files-col-owner"), t!("files-col-pages"), t!("files-csv-page-limit")];
                let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
                ui.ctx().copy_text(kit::csv(&headers, &rows));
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
            widgets::hint(ui, &t!("files-no-drawers"));
        }
        let selected = rows.iter().position(|d| Some(&d.name) == st.drawer.as_ref());
        let headers = [t!("files-col-drawer"), t!("files-col-owner"), t!("files-col-pages"), t!("files-col-limit"), t!("files-col-used")];
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        let clicked = kit::table(ui, "drawers", &headers, Some(&mut st.sort), rows.len(), selected, 300., |r, c, ui| {
            let Some(d) = rows.get(r) else { return };
            match c {
                0 => drop(ui.label(&d.name)),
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
        let Some(d) = v.drawers.iter().find(|d| Some(&d.name) == st.drawer.as_ref()).cloned() else { return };
        widgets::divider(ui, 8.);
        ui.horizontal(|ui| {
            widgets::title_label(ui, &d.name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if here.primary(ui, "fs.drawer.delete", &t!("files-delete-drawer"), true) {
                    here.confirm(
                        &t!("files-delete-drawer"),
                        t!("files-delete-drawer-text", name = d.name, volume = v.name),
                        &t!("files-delete-button"),
                        true,
                        t!("files-deleted-drawer", name = d.name),
                        vec![("fs.drawer.delete", json!({"volume": v.name, "name": d.name}))],
                    );
                }
                if here.button(ui, "fs.drawer.set", &t!("files-properties")) {
                    st.dialog = Dialog::Limit { drawer: d.name.clone(), name: d.name.clone(), owner: d.owner.clone(), limit: d.page_limit };
                }
                if here.button(ui, "fs.drawer.access.set", &t!("files-add-access")) {
                    st.dialog = Dialog::Access { drawer: d.name.clone(), member: String::new(), rights: 1 };
                }
            });
        });
        widgets::quiet(ui, t!("files-access-list"));
        if d.access.is_empty() {
            widgets::hint(ui, &t!("files-access-only-owner"));
        }
        for a in &d.access {
            ui.horizontal(|ui| {
                ui.label(&a.member);
                widgets::quiet(ui, a.rights.text());
                if here.may("fs.drawer.access.set") && ui.small_button(t!("files-access-remove")).clicked() {
                    here.change(t!("files-access-removed", member = a.member, drawer = d.name), "fs.drawer.access.set", json!({"volume": v.name, "drawer": d.name, "member": a.member, "rights": Rights(0).list()}));
                }
            });
        }
        if here.allowed("fs.drawer.access.set") == Allowed::Missing {
            widgets::hint(ui, &t!("files-access-too-old"));
        }
        widgets::divider(ui, 8.);
        if ui.button(t!("files-browse")).clicked() {
            st.browse.open(&v.name, &d.name);
            st.tab = Tab::Browse;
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
        Dialog::Limit { drawer, name, owner, limit } => {
            let title = t!("files-change-drawer-title");
            widgets::dialog(&title, &mut open).show(ctx, |ui| {
                widgets::form(ui, "limit", |ui| {
                    widgets::row(ui, &t!("files-row-name"), |ui| ui.add(widgets::text_edit(name).desired_width(240.)));
                    widgets::row(ui, &t!("files-row-owner"), |ui| ui.add(widgets::text_edit(owner).desired_width(240.)));
                    widgets::row(ui, &t!("files-row-page-limit"), |ui| ui.add(egui::DragValue::new(limit).range(0..=u32::MAX)));
                });
                match widgets::dialog_buttons(ui, &t!("files-save-button"), !owner.trim().is_empty() && !name.trim().is_empty(), false) {
                    Some(true) => {
                        here.change(t!("files-changed-drawer", drawer = drawer.as_str()), "fs.drawer.set", json!({"volume": volume, "drawer": drawer, "name": name.trim(), "owner": owner.trim(), "pageLimit": limit}));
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
