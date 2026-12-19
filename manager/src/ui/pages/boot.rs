//! The Boot Service: the files in its working directory, the boot file
//! numbers its profile maps to them, and how many it has served.

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::widgets;
use crate::model::BootFiles;
use eframe::egui::{self, RichText};
use serde_json::json;
use std::time::Duration;

#[derive(Default)]
pub struct State {
    files: Fetch<BootFiles>,
    sort: Sort,
    filter: String,
    selected: Option<String>,
    /// The Add Boot File dialog: the file and the name to store it as.
    adding: Option<(kit::FilePick, String, Option<String>)>,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    st.files.keep_fresh(here.conn, "boot.files", json!({}), Duration::from_secs(10));
    let stats = here.snap.boot.unwrap_or_default();
    kit::header(ui, "Boot Service", "Network boot for diskless workstations", |ui| {
        if here.button(ui, "boot.file.put", "Add Boot File…") {
            st.adding = Some((kit::FilePick::default(), String::new(), None));
        }
        if ui.button("Reload").clicked() {
            st.files.request(here.conn, "boot.files", json!({}));
        }
    });
    widgets::page(ui, |ui| {
        let tiles = [
            ("Boot files asked for", stats.boot_requested),
            ("Boot files sent", stats.boot_sent),
            ("Microcode asked for", stats.microcode_requested),
            ("Microcode sent", stats.microcode_sent),
        ];
        ui.columns(4, |c| {
            for (ui, (l, n)) in c.iter_mut().zip(tiles) {
                kit::tile(ui, l, &kit::count(n as f64), "since the server started", None);
            }
        });
        ui.add_space(8.);
        let since = crate::fleet::now_unix() - 3600;
        widgets::card(ui, "Boot files sent per second", |ui| {
            let s = here.conn.history(|h| h.rate("boot.sent", since));
            kit::graph(ui, 70., &[("sent/s", s)], &|v| format!("{v:.2}"));
        });
        let Some(files) = st.files.show(ui).cloned() else { return };
        kit::split(ui, 0.5, |ui, side| match side {
            kit::Side::Left => widgets::card(ui, "Boot file numbers", |ui| {
                widgets::hint(ui, "From the profile file (BootService.profile): what each boot file number a workstation asks for is answered with.");
                if files.profile.is_empty() {
                    widgets::hint(ui, "The profile maps no numbers yet.");
                    return;
                }
                kit::table(ui, "boot-profile", &["Number", "Kind", "File"], None, files.profile.len(), None, 320., |r, c, ui| {
                    let Some(e) = files.profile.get(r) else { return };
                    match c {
                        0 => drop(ui.label(RichText::new(if e.xns { format!("{:012X}", e.number) } else { format!("{:o}", e.number) }).monospace())),
                        1 => drop(ui.label(if e.xns { "XNS" } else { "Pup (EFTP)" })),
                        _ => drop(ui.label(&e.name)),
                    }
                });
            }),
            kit::Side::Right => widgets::card(ui, "Working directory", |ui| {
                kit::filter(ui, &mut st.filter, "Filter files", 220.);
                let mut rows: Vec<_> = files.files.iter().filter(|f| kit::matches(&st.filter, &f.name)).collect();
                st.sort.apply(&mut rows, |f, c| match c {
                    0 => kit::text_key(&f.name),
                    1 => kit::SortKey::Number(f.length as f64),
                    _ => kit::SortKey::Number(f.modified as f64),
                });
                let selected = rows.iter().position(|f| st.selected.as_ref() == Some(&f.name));
                let clicked = kit::table(ui, "boot-files", &["File", "Size", "Modified"], Some(&mut st.sort), rows.len(), selected, 320., |r, c, ui| {
                    let Some(f) = rows.get(r) else { return };
                    match c {
                        0 => drop(ui.label(&f.name)),
                        1 => drop(ui.label(kit::bytes(f.length as f64))),
                        _ => drop(ui.label(kit::stamp(f.modified))),
                    }
                });
                if let Some(f) = clicked.and_then(|r| rows.get(r)) {
                    st.selected = Some(f.name.clone());
                }
                if let Some(name) = st.selected.clone().filter(|n| rows.iter().any(|f| &f.name == n)) {
                    if here.primary(ui, "boot.file.delete", &format!("Delete {name}"), true) {
                        here.confirm("Delete Boot File", format!("Delete {name} from the working directory? Workstations booting from it will fail."), "Delete", true, format!("Deleted boot file {name}"), vec![("boot.file.delete", json!({"name": name}))]);
                        st.files = Fetch::default();
                    }
                }
                widgets::hint(ui, "Files live in the prefix's boot/ folder. Add them here, copy them there, or install them from Standard Etherboot floppies with the Executive's Insert Floppy.");
            }),
        });
    });
    add_dialog(ui.ctx(), here, st);
}

fn add_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some((pick, name, error)) = &mut st.adding else { return };
    let mut open = true;
    let mut close = false;
    widgets::dialog("Add Boot File", &mut open).default_width(460.).show(ctx, |ui| {
        widgets::hint(ui, "Stored in the working directory under the name given. Map a boot file number to it in BootService.profile.");
        widgets::form(ui, "boot-put", |ui| {
            let before = pick.name();
            pick.row(ui, "File");
            if name.is_empty() || *name == before {
                *name = pick.name();
            }
            widgets::row(ui, "Store as", |ui| ui.add(widgets::text_edit(name).desired_width(300.)));
        });
        if let Some(e) = error {
            widgets::warning(ui, e);
        }
        match widgets::dialog_buttons(ui, "Add", !pick.path.trim().is_empty() && !name.trim().is_empty(), false) {
            Some(true) => match pick.read() {
                Ok(data) => {
                    here.change(format!("Added boot file {}", name.trim()), "boot.file.put", json!({"name": name.trim(), "data": data}));
                    st.files = Fetch::default();
                    close = true;
                }
                Err(e) => *error = Some(e),
            },
            Some(false) => close = true,
            None => {}
        }
    });
    if close || !open {
        st.adding = None;
    }
}
