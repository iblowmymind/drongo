//! The Boot Service: the files in its working directory, the boot file
//! numbers its profile maps to them, and how many it has served.

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::widgets;
use crate::model::BootFiles;
use eframe::egui::{self, RichText};
use std::time::Duration;

#[derive(Default)]
pub struct State {
    files: Fetch<BootFiles>,
    sort: Sort,
    filter: String,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    st.files.keep_fresh(here.conn, "boot.files", serde_json::json!({}), Duration::from_secs(30));
    let stats = here.snap.boot.unwrap_or_default();
    kit::header(ui, "Boot Service", "Network boot for diskless workstations", |ui| {
        if ui.button("Reload").clicked() {
            st.files.request(here.conn, "boot.files", serde_json::json!({}));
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
                kit::table(ui, "boot-files", &["File", "Size", "Modified"], Some(&mut st.sort), rows.len(), None, 320., |r, c, ui| {
                    let Some(f) = rows.get(r) else { return };
                    match c {
                        0 => drop(ui.label(&f.name)),
                        1 => drop(ui.label(kit::bytes(f.length as f64))),
                        _ => drop(ui.label(kit::stamp(f.modified))),
                    }
                });
                widgets::hint(ui, "Files live in the prefix's boot/ folder; copy them there, or install them from Standard Etherboot floppies with the Executive's Insert Floppy.");
            }),
        });
    });
}
