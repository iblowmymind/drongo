//! The Boot Service: the files in its working directory, the boot file
//! numbers its profile maps to them, and how many it has served.  Add
//! Boot Files takes files from the system's file picker: a
//! `BootService.profile` brings its entries and every file it names from
//! the same folder; any other file is added as it is, to be given a
//! number here.

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::widgets;
use crate::model::BootFiles;
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Machines a profile entry can name: XNS machines, then Pup ones.
const HARDWARE: &[&str] = &["DLion", "DLionTrident", "Dove", "DLight", "Duke", "Bounty", "Alto", "Dolphin", "Dorado"];
const KINDS: &[&str] = &["Boot", "Germ", "Microcode"];

/// A boot file waiting for its number.
#[derive(Clone, Debug, Default)]
struct Numbering {
    file: String,
    hardware: Option<&'static str>,
    kind: Option<&'static str>,
    number: String,
}

#[derive(Default)]
pub struct State {
    files: Fetch<BootFiles>,
    sort: Sort,
    filter: String,
    selected: Option<String>,
    adding: kit::Batch,
    /// Files added on their own, to be given numbers.
    numbering: Vec<Numbering>,
}

/// What a profile names: the file of each `Key:` line (its last word).
pub fn profile_files(text: &str) -> Vec<String> {
    let mut v: Vec<String> = text
        .lines()
        .map(|l| l.split("--").next().unwrap_or("").trim())
        .filter(|l| l.get(..4).is_some_and(|k| k.eq_ignore_ascii_case("key:")))
        .filter_map(|l| l.split_whitespace().nth(4).map(str::to_string))
        .filter(|n| !n.starts_with(['[', '<']))
        .collect();
    v.sort_by_key(|n| n.to_ascii_lowercase());
    v.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    v
}

/// A file in `dir` of this name, whatever its letters' case (floppies
/// and CDs change it).
fn find_in(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.is_file() {
        return Some(exact);
    }
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.is_file() && kit::file_name(p).eq_ignore_ascii_case(name))
}

/// The calls that add picked files: for a profile, the files it names
/// that are beside it and then its entries; any other file as it is.
/// Returns them and the files added on their own.
fn plan(picked: Vec<PathBuf>) -> (Vec<kit::Job>, Vec<String>) {
    let (mut jobs, mut alone, mut profiles) = (Vec::new(), Vec::new(), Vec::new());
    let put = |p: &Path| {
        let name = kit::file_name(p);
        kit::Job { label: name.clone(), method: "boot.file.put", params: json!({"name": name}), file: Some(p.to_path_buf()) }
    };
    for p in picked {
        if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("profile")) {
            profiles.push(p);
        } else {
            alone.push(kit::file_name(&p));
            jobs.push(put(&p));
        }
    }
    for p in profiles {
        let from = kit::file_name(&p);
        let Ok(text) = kit::read_file(&p).map(|b| String::from_utf8_lossy(&b).into_owned()) else {
            // Read again when it is sent, which says why it can't be.
            jobs.push(kit::Job { label: from, method: "boot.profile.import", params: json!({}), file: Some(p) });
            continue;
        };
        let dir = p.parent().unwrap_or(Path::new("."));
        for name in profile_files(&text) {
            if let Some(f) = find_in(dir, &name) {
                alone.retain(|a| !a.eq_ignore_ascii_case(&kit::file_name(&f)));
                if !jobs.iter().any(|j| j.file.as_ref() == Some(&f)) {
                    jobs.push(put(&f));
                }
            }
        }
        jobs.push(kit::Job { label: from.clone(), method: "boot.profile.import", params: json!({"text": text, "from": from}), file: None });
    }
    (jobs, alone)
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    st.files.keep_fresh(here.conn, "boot.files", json!({}), Duration::from_secs(10));
    let stats = here.snap.boot.unwrap_or_default();
    super::services::header(ui, here, "BS", "Boot Service", "", |ui, here| {
        if !st.adding.running() && here.button(ui, "boot.file.put", "Add Boot Files…") {
            let picked = kit::pick_files("Add Boot Files");
            if !picked.is_empty() {
                let (jobs, alone) = plan(picked);
                st.numbering.extend(alone.into_iter().map(|file| Numbering { file, ..Numbering::default() }));
                st.adding = kit::Batch::new("Adding boot files", jobs);
            }
        }
        if ui.button("Reload").clicked() {
            st.files.request(here.conn, "boot.files", json!({}));
        }
    });
    if st.adding.pump(here.conn) {
        st.files.request(here.conn, "boot.files", json!({}));
    }
    widgets::page(ui, |ui| {
        let added = st.adding.answers().iter().filter(|(j, _)| j.method == "boot.file.put").count();
        let missing: Vec<String> = st.adding.answers().iter().flat_map(|(_, v)| v.get("missing").and_then(Value::as_array).cloned().unwrap_or_default()).filter_map(|m| m.as_str().map(str::to_string)).collect();
        let mut text = format!("Added {added} boot file{}.", kit::plural(added));
        if !missing.is_empty() {
            text.push_str(&format!(" The profile also names {} that weren't beside it: {}.", missing.len(), missing.join(", ")));
        }
        if st.adding.show(ui, &text) {
            st.adding = kit::Batch::default();
        }
        numbering(ui, here, st);
        let tiles = [
            ("Boot files asked for", stats.boot_requested),
            ("Boot files sent", stats.boot_sent),
            ("Microcode asked for", stats.microcode_requested),
            ("Microcode sent", stats.microcode_sent),
        ];
        ui.columns(4, |c| {
            for (ui, (l, n)) in c.iter_mut().zip(tiles) {
                kit::tile(ui, l, &kit::count(n as f64), "", None);
            }
        });
        ui.add_space(8.);
        let since = crate::fleet::now_unix() - 3600;
        widgets::card(ui, "Boot files sent per second", |ui| {
            let s = here.conn.history(|h| h.rate("boot.sent", since));
            kit::graph(ui, 70., &[("sent/s", s)], &|v| format!("{v:.2}"));
        });
        let Some(files) = st.files.show(ui).cloned() else { return };
        kit::split(ui, 0.55, |ui, side| match side {
            kit::Side::Left => widgets::card(ui, "Boot mapping", |ui| {
                if files.profile.is_empty() {
                    widgets::hint(ui, "No boot numbers are set up yet. Add a BootService.profile, or give a boot file a number.");
                    return;
                }
                let missing = ui.visuals().warn_fg_color;
                kit::table(ui, "boot-profile", &["Number", "Machine", "Kind", "File"], None, files.profile.len(), None, 320., |r, c, ui| {
                    let Some(e) = files.profile.get(r) else { return };
                    match c {
                        0 => drop(ui.label(RichText::new(if e.xns { kit::boot_number(e.number) } else { format!("{:o}B", e.number) }).monospace())),
                        1 => drop(ui.label(&e.hardware)),
                        2 => drop(ui.label(&e.kind)),
                        _ if e.here => drop(ui.label(&e.name)),
                        _ => drop(ui.label(RichText::new(&e.name).color(missing)).on_hover_text("Not in the working directory: add it with Add Boot Files.")),
                    }
                });
            }),
            kit::Side::Right => widgets::card(ui, "Boot files", |ui| {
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
                    ui.horizontal(|ui| {
                        if here.button(ui, "boot.number.set", "Give a Number…") && !st.numbering.iter().any(|n| n.file == name) {
                            st.numbering.push(Numbering { file: name.clone(), ..Numbering::default() });
                        }
                        if here.primary(ui, "boot.file.delete", &format!("Delete {name}"), true) {
                            here.confirm("Delete Boot File", format!("Delete {name}? Workstations that start from it won't start."), "Delete", true, format!("Deleted boot file {name}"), vec![("boot.file.delete", json!({"name": name}))]);
                            st.files = Fetch::default();
                        }
                    });
                }
            }),
        });
    });
}

/// Boot files added on their own, each given a machine, a kind and a
/// number here.
fn numbering(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    if st.numbering.is_empty() {
        return;
    }
    let mut set = None;
    let mut drop_at = None;
    widgets::card(ui, "Give boot file numbers", |ui| {
        widgets::hint(ui, "Type a number in hexadecimal, ending in H or starting with 0x (AA000200H), or in octal, ending in B (25200001000B).");
        egui::Grid::new("boot-numbering").num_columns(6).spacing([10., 6.]).show(ui, |ui| {
            for (i, n) in st.numbering.iter_mut().enumerate() {
                ui.label(&n.file);
                for (id, list, value, empty) in [("hw", HARDWARE, &mut n.hardware, "Machine"), ("kind", KINDS, &mut n.kind, "Kind")] {
                    egui::ComboBox::from_id_salt((id, i)).selected_text(value.unwrap_or(empty)).show_ui(ui, |ui| {
                        for x in list {
                            ui.selectable_value(value, Some(*x), *x);
                        }
                    });
                }
                ui.add(widgets::text_edit(&mut n.number).desired_width(150.).hint_text("AA000200H"));
                let parsed = kit::parse_boot_number(&n.number);
                match &parsed {
                    _ if n.number.trim().is_empty() => drop(ui.label("")),
                    Ok(v) => drop(ui.label(RichText::new(kit::boot_number(*v)).monospace())),
                    Err(e) => drop(ui.colored_label(ui.visuals().warn_fg_color, e)),
                }
                ui.horizontal(|ui| {
                    let ready = n.hardware.is_some() && n.kind.is_some() && parsed.is_ok();
                    if ui.add_enabled(ready && here.may("boot.number.set"), egui::Button::new("Set")).clicked() {
                        if let (Some(h), Some(k), Ok(v)) = (n.hardware, n.kind, parsed) {
                            set = Some((i, json!({"hardware": h, "type": k, "number": v, "file": n.file})));
                        }
                    }
                    if ui.button("Later").on_hover_text("Leave it without a number").clicked() {
                        drop_at = Some(i);
                    }
                });
                ui.end_row();
            }
        });
    });
    if let Some((i, params)) = set {
        let file = st.numbering.get(i).map(|n| n.file.clone()).unwrap_or_default();
        here.change(format!("Gave {file} a boot file number"), "boot.number.set", params);
        st.numbering.remove(i);
        st.files = Fetch::default();
    } else if let Some(i) = drop_at {
        st.numbering.remove(i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_names_the_files_of_its_key_lines_once_each() {
        let text = "[Boot Service]\n-- 8010\nKey: DLion Microcode 25200000000 EtherInitial.db\nKey: DLion Boot 25200001000 EIDiskDLion.boot\nKey: DLionTrident Microcode 25200000000 etherinitial.db  -- again\nKey: Dove Boot 25200004040 [Server:Dom:Org]<Boot>X.boot\n";
        assert_eq!(profile_files(text), ["EIDiskDLion.boot", "EtherInitial.db"]);
    }

    #[test]
    fn a_profile_brings_the_files_beside_it_and_other_files_wait_for_numbers() {
        let dir = std::env::temp_dir().join(format!("manager-boot-plan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("BootService.profile"), "Key: Dove Germ 25200004030 Dove.germ\nKey: Dove Boot 25200004040 Gone.boot\n").unwrap();
        std::fs::write(dir.join("DOVE.GERM"), b"g").unwrap();
        std::fs::write(dir.join("Mine.boot"), b"m").unwrap();
        let (jobs, alone) = plan(vec![dir.join("Mine.boot"), dir.join("BootService.profile")]);
        let what: Vec<(&str, &str)> = jobs.iter().map(|j| (j.method, j.label.as_str())).collect();
        assert_eq!(what, [("boot.file.put", "Mine.boot"), ("boot.file.put", "DOVE.GERM"), ("boot.profile.import", "BootService.profile")]);
        assert_eq!(alone, ["Mine.boot"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
