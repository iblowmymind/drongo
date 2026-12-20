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

/// A boot file kind's label; the kind sent to the server (and any the
/// server sends that isn't known here) stays as it is.
fn kind_label(kind: &str) -> String {
    match kind {
        "Boot" => t!("boot-kind-boot"),
        "Germ" => t!("boot-kind-germ"),
        "Microcode" => t!("boot-kind-microcode"),
        other => other.to_string(),
    }
}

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
    super::services::header(ui, here, "BS", &t!("boot-title"), "", |ui, here| {
        if !st.adding.running() && here.button(ui, "boot.file.put", &t!("boot-add-files")) {
            let picked = kit::pick_files(&t!("boot-add-files-title"));
            if !picked.is_empty() {
                let (jobs, alone) = plan(picked);
                st.numbering.extend(alone.into_iter().map(|file| Numbering { file, ..Numbering::default() }));
                st.adding = kit::Batch::new(&t!("boot-adding-files"), jobs);
            }
        }
        if ui.button(t!("boot-reload")).clicked() {
            st.files.request(here.conn, "boot.files", json!({}));
        }
    });
    if st.adding.pump(here.conn) {
        st.files.request(here.conn, "boot.files", json!({}));
    }
    widgets::page(ui, |ui| {
        let added = st.adding.answers().iter().filter(|(j, _)| j.method == "boot.file.put").count();
        let missing: Vec<String> = st.adding.answers().iter().flat_map(|(_, v)| v.get("missing").and_then(Value::as_array).cloned().unwrap_or_default()).filter_map(|m| m.as_str().map(str::to_string)).collect();
        let text = if missing.is_empty() { t!("boot-added-files", count = added) } else { t!("boot-added-files-missing", count = added, missing = missing.len(), names = missing.join(", ")) };
        if st.adding.show(ui, &text) {
            st.adding = kit::Batch::default();
        }
        numbering(ui, here, st);
        let tiles = [
            (t!("boot-tile-boot-requested"), stats.boot_requested),
            (t!("boot-tile-boot-sent"), stats.boot_sent),
            (t!("boot-tile-microcode-requested"), stats.microcode_requested),
            (t!("boot-tile-microcode-sent"), stats.microcode_sent),
        ];
        ui.columns(4, |c| {
            for (ui, (l, n)) in c.iter_mut().zip(tiles) {
                kit::tile(ui, &l, &kit::count(n as f64), "", None);
            }
        });
        ui.add_space(8.);
        let since = crate::fleet::now_unix() - 3600;
        widgets::card(ui, &t!("boot-sent-per-second"), |ui| {
            let s = here.conn.history(|h| h.rate("boot.sent", since));
            let series = t!("boot-graph-sent");
            kit::graph(ui, 70., &[(series.as_str(), s)], &|v| format!("{v:.2}"));
        });
        let Some(files) = st.files.show(ui).cloned() else { return };
        kit::split(ui, 0.55, |ui, side| match side {
            kit::Side::Left => widgets::card(ui, &t!("boot-mapping"), |ui| {
                if files.profile.is_empty() {
                    widgets::hint(ui, &t!("boot-mapping-empty"));
                    return;
                }
                let missing = ui.visuals().warn_fg_color;
                let headers = [t!("boot-col-number"), t!("boot-col-machine"), t!("boot-col-kind"), t!("boot-col-file")];
                let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
                kit::table(ui, "boot-profile", &headers, None, files.profile.len(), None, 320., |r, c, ui| {
                    let Some(e) = files.profile.get(r) else { return };
                    match c {
                        0 => drop(ui.label(RichText::new(if e.xns { kit::boot_number(e.number) } else { format!("{:o}B", e.number) }).monospace())),
                        1 => drop(ui.label(&e.hardware)),
                        2 => drop(ui.label(kind_label(&e.kind))),
                        _ if e.here => drop(ui.label(&e.name)),
                        _ => drop(ui.label(RichText::new(&e.name).color(missing)).on_hover_text(t!("boot-file-missing"))),
                    }
                });
            }),
            kit::Side::Right => widgets::card(ui, &t!("boot-files"), |ui| {
                kit::filter(ui, &mut st.filter, &t!("boot-filter-hint"), 220.);
                let mut rows: Vec<_> = files.files.iter().filter(|f| kit::matches(&st.filter, &f.name)).collect();
                st.sort.apply(&mut rows, |f, c| match c {
                    0 => kit::text_key(&f.name),
                    1 => kit::SortKey::Number(f.length as f64),
                    _ => kit::SortKey::Number(f.modified as f64),
                });
                let selected = rows.iter().position(|f| st.selected.as_ref() == Some(&f.name));
                let headers = [t!("boot-col-file"), t!("boot-col-size"), t!("boot-col-modified")];
                let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
                let clicked = kit::table(ui, "boot-files", &headers, Some(&mut st.sort), rows.len(), selected, 320., |r, c, ui| {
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
                        if here.button(ui, "boot.number.set", &t!("boot-give-number")) && !st.numbering.iter().any(|n| n.file == name) {
                            st.numbering.push(Numbering { file: name.clone(), ..Numbering::default() });
                        }
                        if here.primary(ui, "boot.file.delete", &t!("boot-delete-file", name = name.as_str()), true) {
                            here.confirm(&t!("boot-delete-file-title"), t!("boot-delete-file-text", name = name.as_str()), &t!("boot-delete-button"), true, t!("boot-deleted-file", name = name.as_str()), vec![("boot.file.delete", json!({"name": name}))]);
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
    widgets::card(ui, &t!("boot-numbering-title"), |ui| {
        widgets::hint(ui, &t!("boot-numbering-hint"));
        let (machine, kind) = (t!("boot-machine-placeholder"), t!("boot-kind-placeholder"));
        egui::Grid::new("boot-numbering").num_columns(6).spacing([10., 6.]).show(ui, |ui| {
            for (i, n) in st.numbering.iter_mut().enumerate() {
                ui.label(&n.file);
                // Machines are named as they are; kinds show their label.
                for (id, list, value, empty, label) in [("hw", HARDWARE, &mut n.hardware, &machine, str::to_string as fn(&str) -> String), ("kind", KINDS, &mut n.kind, &kind, kind_label as fn(&str) -> String)] {
                    egui::ComboBox::from_id_salt((id, i)).selected_text(value.map_or_else(|| empty.clone(), label)).show_ui(ui, |ui| {
                        for x in list {
                            ui.selectable_value(value, Some(*x), label(x));
                        }
                    });
                }
                ui.add(widgets::text_edit(&mut n.number).desired_width(150.).hint_text(t!("boot-number-hint")));
                let parsed = kit::parse_boot_number(&n.number);
                match &parsed {
                    _ if n.number.trim().is_empty() => drop(ui.label("")),
                    Ok(v) => drop(ui.label(RichText::new(kit::boot_number(*v)).monospace())),
                    Err(e) => drop(ui.colored_label(ui.visuals().warn_fg_color, e)),
                }
                ui.horizontal(|ui| {
                    let ready = n.hardware.is_some() && n.kind.is_some() && parsed.is_ok();
                    if ui.add_enabled(ready && here.may("boot.number.set"), egui::Button::new(t!("boot-set-number"))).clicked() {
                        if let (Some(h), Some(k), Ok(v)) = (n.hardware, n.kind, parsed) {
                            set = Some((i, json!({"hardware": h, "type": k, "number": v, "file": n.file})));
                        }
                    }
                    if ui.button(t!("boot-later")).on_hover_text(t!("boot-later-tip")).clicked() {
                        drop_at = Some(i);
                    }
                });
                ui.end_row();
            }
        });
    });
    if let Some((i, params)) = set {
        let file = st.numbering.get(i).map(|n| n.file.clone()).unwrap_or_default();
        here.change(t!("boot-gave-number", file = file), "boot.number.set", params);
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
