//! The Boot Service, laid out around setting it up: import a
//! `BootService.profile` (it brings the files it names from its folder),
//! or add boot files and map each to a machine, a kind and a boot file
//! number.  The Boot mapping lists every number the profile serves and
//! whether its file is here; Boot files lists the working directory and
//! what each file is mapped to.

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{style, widgets};
use crate::model::{BootEntry, BootFiles};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Machines a profile entry can name: XNS machines, then Pup ones.
const HARDWARE: &[&str] = &["DLion", "DLionTrident", "Dove", "DLight", "Duke", "Bounty", "Alto", "Dolphin", "Dorado"];
/// The profile in the working directory that holds the mapping.
const PROFILE: &str = "BootService.profile";
/// Kinds of boot file, in the order a machine asks for them.
const KINDS: &[&str] = &["Microcode", "Germ", "Boot"];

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

/// A boot file number as the mapping shows it: XNS in hexadecimal and
/// octal, Pup in octal.
fn number_text(e: &BootEntry) -> String {
    if e.xns { kit::boot_number(e.number) } else { format!("{:o}B", e.number) }
}

/// Where a machine or kind comes in its list, for sorting; unknown ones
/// last.
fn rank(list: &[&str], x: &str) -> f64 {
    list.iter().position(|h| h.eq_ignore_ascii_case(x)).unwrap_or(list.len()) as f64
}

/// The form that maps a boot file to a number.
#[derive(Clone, Debug, Default)]
struct Mapping {
    file: String,
    hardware: Option<&'static str>,
    kind: Option<&'static str>,
    number: String,
}

#[derive(Default)]
pub struct State {
    files: Fetch<BootFiles>,
    map_sort: Sort,
    file_sort: Sort,
    filter: String,
    /// The mapping entry chosen, by its number and whether it is XNS.
    entry: Option<(u64, bool)>,
    /// The boot file chosen.
    selected: Option<String>,
    adding: kit::Batch,
    form: Mapping,
    /// Files just added that the profile doesn't map yet, offered to the
    /// form one after another.
    unmapped: Vec<String>,
    /// Read the files again once the changes made here are answered.
    reread: bool,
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

/// Pick a `BootService.profile` and send it with the files it names.
fn import_profile(here: &mut Here, st: &mut State) {
    let picked = rfd::FileDialog::new().set_title(t!("boot-import-title")).add_filter(t!("boot-profile-filter"), &["profile"]).pick_file();
    if let Some(p) = picked {
        start(here, st, vec![p]);
    }
}

/// Pick boot files (a profile among them is imported) and send them.
fn add_files(here: &mut Here, st: &mut State) {
    let picked = kit::pick_files(&t!("boot-add-files-title"));
    if !picked.is_empty() {
        start(here, st, picked);
    }
}

fn start(_here: &mut Here, st: &mut State, picked: Vec<PathBuf>) {
    let (jobs, alone) = plan(picked);
    st.unmapped.extend(alone);
    st.adding = kit::Batch::new(&t!("boot-adding-files"), jobs);
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    st.files.keep_fresh(here.conn, "boot.files", json!({}), Duration::from_secs(10));
    let stats = here.snap.boot.unwrap_or_default();
    let idle = !st.adding.running();
    let mut import = false;
    let mut add = false;
    super::services::header(ui, here, "BS", &t!("boot-title"), "", |ui, here| {
        add |= idle && here.button(ui, "boot.file.put", &t!("boot-add-files"));
        import |= idle && here.button(ui, "boot.profile.import", &t!("boot-import-profile"));
    });
    if st.adding.pump(here.conn) {
        st.files.request(here.conn, "boot.files", json!({}));
    }
    if st.reread && here.settled() {
        st.reread = false;
        st.files.request(here.conn, "boot.files", json!({}));
    }
    widgets::page(ui, |ui| {
        let added = st.adding.answers().iter().filter(|(j, _)| j.method == "boot.file.put").count();
        let missing: Vec<String> = st.adding.answers().iter().flat_map(|(_, v)| v.get("missing").and_then(Value::as_array).cloned().unwrap_or_default()).filter_map(|m| m.as_str().map(str::to_string)).collect();
        let text = if missing.is_empty() { t!("boot-added-files", count = added) } else { t!("boot-added-files-missing", count = added, missing = missing.len(), names = missing.join(", ")) };
        if st.adding.show(ui, &text) {
            st.adding = kit::Batch::default();
        }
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
        let Some(files) = st.files.show(ui).cloned() else { return };
        if files.profile.is_empty() && files.files.is_empty() {
            widgets::card(ui, &t!("boot-get-started"), |ui| {
                widgets::quiet(ui, t!("boot-nothing-set-up"));
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    import |= idle && here.button(ui, "boot.profile.import", &t!("boot-import-profile"));
                    add |= idle && here.button(ui, "boot.file.put", &t!("boot-add-files"));
                });
            });
        } else {
            mapping(ui, here, st, &files, &mut add);
            boot_files(ui, here, st, &files);
        }
    });
    if import {
        import_profile(here, st);
    } else if add {
        add_files(here, st);
    }
}

/// The Boot mapping: every number the profile serves, its machine, kind
/// and file, and whether the file is here; then the form that adds one.
fn mapping(ui: &mut egui::Ui, here: &mut Here, st: &mut State, files: &BootFiles, add: &mut bool) {
    widgets::card(ui, &t!("boot-mapping"), |ui| {
        let mut rows: Vec<&BootEntry> = files.profile.iter().collect();
        st.map_sort.apply(&mut rows, |e, c| match c {
            0 => kit::SortKey::Number(rank(HARDWARE, &e.hardware) * 10. + rank(KINDS, &e.kind)),
            1 => kit::SortKey::Number(rank(KINDS, &e.kind)),
            2 => kit::SortKey::Number(e.number as f64),
            3 => kit::text_key(&e.name),
            _ => kit::SortKey::Number(if e.here { 0. } else { 1. }),
        });
        if !rows.is_empty() {
            let selected = rows.iter().position(|e| st.entry == Some((e.number, e.xns)));
            let headers = [t!("boot-col-machine"), t!("boot-col-kind"), t!("boot-col-number"), t!("boot-col-file"), t!("boot-col-status")];
            let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
            let clicked = kit::table(ui, "boot-profile", &headers, Some(&mut st.map_sort), rows.len(), selected, 280., |r, c, ui| {
                let Some(e) = rows.get(r) else { return };
                match c {
                    0 => drop(ui.label(&e.hardware)),
                    1 => drop(ui.label(kind_label(&e.kind))),
                    2 => drop(ui.label(RichText::new(number_text(e)).monospace())),
                    3 => drop(ui.label(&e.name)),
                    _ if e.here => kit::state(ui, Some(style::ok(ui.visuals())), &t!("boot-status-ready")),
                    _ => kit::state(ui, Some(ui.visuals().warn_fg_color), &t!("boot-status-missing")),
                }
            });
            if let Some(e) = clicked.and_then(|r| rows.get(r)) {
                st.entry = Some((e.number, e.xns));
            }
            let missing = rows.iter().filter(|e| !e.here).count();
            let chosen = st.entry.and_then(|k| rows.iter().find(|e| (e.number, e.xns) == k).copied());
            ui.horizontal(|ui| {
                if let Some(e) = chosen {
                    let what = t!("boot-entry-name", machine = e.hardware.as_str(), kind = kind_label(&e.kind), number = number_text(e));
                    if here.button(ui, "boot.number.delete", &t!("boot-remove-entry")) {
                        here.confirm(&t!("boot-remove-entry-title"), t!("boot-remove-entry-text", entry = what.as_str()), &t!("boot-remove-button"), true, t!("boot-removed-entry", entry = what.as_str()), vec![("boot.number.delete", json!({"number": e.number, "xns": e.xns}))]);
                        st.entry = None;
                        st.reread = true;
                    }
                }
                if missing > 0 {
                    widgets::quiet(ui, t!("boot-missing-count", count = missing));
                    *add |= !st.adding.running() && here.button(ui, "boot.file.put", &t!("boot-add-missing"));
                }
            });
            ui.add_space(6.);
        }
        map_form(ui, here, st, files);
    });
}

/// One line that maps a boot file in the working directory to a machine,
/// a kind and a number.
fn map_form(ui: &mut egui::Ui, here: &mut Here, st: &mut State, files: &BootFiles) {
    if !here.may("boot.number.set") || files.files.is_empty() {
        return;
    }
    // A file just added and not mapped yet comes to the form first.
    let mapped = |n: &str| n.eq_ignore_ascii_case(PROFILE) || files.profile.iter().any(|e| e.name.eq_ignore_ascii_case(n));
    st.unmapped.retain(|n| !mapped(n) && files.files.iter().any(|f| f.name.eq_ignore_ascii_case(n)));
    if st.form.file.is_empty() {
        if let Some(n) = st.unmapped.first() {
            st.form.file = n.clone();
        }
    }
    let f = &mut st.form;
    let (file_ph, machine_ph, kind_ph) = (t!("boot-file-placeholder"), t!("boot-machine-placeholder"), t!("boot-kind-placeholder"));
    let mut send = None;
    ui.horizontal_wrapped(|ui| {
        widgets::quiet(ui, t!("boot-map-label"));
        egui::ComboBox::from_id_salt("boot-map-file").width(200.).selected_text(if f.file.is_empty() { file_ph.clone() } else { f.file.clone() }).show_ui(ui, |ui| {
            for b in files.files.iter().filter(|b| !b.name.eq_ignore_ascii_case(PROFILE)) {
                ui.selectable_value(&mut f.file, b.name.clone(), &b.name);
            }
        });
        // Machines are named as they are; kinds show their label.
        egui::ComboBox::from_id_salt("boot-map-hw").selected_text(f.hardware.map_or_else(|| machine_ph.clone(), str::to_string)).show_ui(ui, |ui| {
            for x in HARDWARE {
                ui.selectable_value(&mut f.hardware, Some(*x), *x);
            }
        });
        egui::ComboBox::from_id_salt("boot-map-kind").selected_text(f.kind.map_or_else(|| kind_ph.clone(), kind_label)).show_ui(ui, |ui| {
            for x in KINDS {
                ui.selectable_value(&mut f.kind, Some(*x), kind_label(x));
            }
        });
        ui.add(widgets::text_edit(&mut f.number).desired_width(130.).hint_text(t!("boot-number-hint")));
        let parsed = kit::parse_boot_number(&f.number);
        let ready = !f.file.is_empty() && f.hardware.is_some() && f.kind.is_some() && parsed.is_ok();
        if ui.add_enabled(ready, egui::Button::new(t!("boot-map-button"))).clicked() {
            if let (Some(h), Some(k), Ok(v)) = (f.hardware, f.kind, &parsed) {
                send = Some(json!({"hardware": h, "type": k, "number": v, "file": f.file}));
            }
        }
        match &parsed {
            _ if f.number.trim().is_empty() => {}
            Ok(v) => drop(widgets::quiet(ui, RichText::new(kit::boot_number(*v)).monospace())),
            Err(e) => drop(ui.colored_label(ui.visuals().warn_fg_color, e)),
        }
    });
    if let Some(params) = send {
        here.change(t!("boot-mapped-file", file = st.form.file.as_str()), "boot.number.set", params);
        st.unmapped.retain(|n| n != &st.form.file);
        st.form = Mapping::default();
        st.reread = true;
    }
}

/// The working directory's files and what each is mapped to.
fn boot_files(ui: &mut egui::Ui, here: &mut Here, st: &mut State, files: &BootFiles) {
    widgets::card(ui, &t!("boot-files"), |ui| {
        kit::filter(ui, &mut st.filter, &t!("boot-filter-hint"), 220.);
        let used = |name: &str| -> Vec<&BootEntry> { files.profile.iter().filter(|e| e.name.eq_ignore_ascii_case(name)).collect() };
        let mut rows: Vec<_> = files.files.iter().filter(|f| kit::matches(&st.filter, &f.name)).collect();
        st.file_sort.apply(&mut rows, |f, c| match c {
            0 => kit::text_key(&f.name),
            1 => kit::SortKey::Number(f.length as f64),
            2 => kit::SortKey::Number(f.modified as f64),
            _ => kit::text_key(&used(&f.name).iter().map(|e| e.hardware.as_str()).collect::<Vec<_>>().join(" ")),
        });
        let selected = rows.iter().position(|f| st.selected.as_ref() == Some(&f.name));
        let headers = [t!("boot-col-file"), t!("boot-col-size"), t!("boot-col-modified"), t!("boot-col-used-by")];
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        let clicked = kit::table(ui, "boot-files", &headers, Some(&mut st.file_sort), rows.len(), selected, 320., |r, c, ui| {
            let Some(f) = rows.get(r) else { return };
            match c {
                0 => drop(ui.label(&f.name)),
                1 => drop(ui.label(kit::bytes(f.length as f64))),
                2 => drop(ui.label(kit::stamp(f.modified))),
                _ => {
                    let by = used(&f.name);
                    if f.name.eq_ignore_ascii_case(PROFILE) {
                        widgets::quiet(ui, t!("boot-the-profile"));
                    } else if by.is_empty() {
                        widgets::quiet(ui, t!("boot-not-mapped"));
                    } else {
                        ui.label(by.iter().map(|e| t!("boot-used-by", machine = e.hardware.as_str(), kind = kind_label(&e.kind))).collect::<Vec<_>>().join(", "));
                    }
                }
            }
        });
        if let Some(f) = clicked.and_then(|r| rows.get(r)) {
            st.selected = Some(f.name.clone());
        }
        if let Some(name) = st.selected.clone().filter(|n| rows.iter().any(|f| &f.name == n)) {
            ui.horizontal(|ui| {
                if here.button(ui, "boot.number.set", &t!("boot-map-file")) {
                    st.form = Mapping { file: name.clone(), ..Mapping::default() };
                }
                if here.primary(ui, "boot.file.delete", &t!("boot-delete-file", name = name.as_str()), true) {
                    here.confirm(&t!("boot-delete-file-title"), t!("boot-delete-file-text", name = name.as_str()), &t!("boot-delete-button"), true, t!("boot-deleted-file", name = name.as_str()), vec![("boot.file.delete", json!({"name": name}))]);
                    st.reread = true;
                }
            });
        }
    });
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
