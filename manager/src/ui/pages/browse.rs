//! The File Service's Browse tab: the files of a volume, folder by
//! folder, with their attributes.  Files come in as they are or as PCFA
//! (GlobalView PC File Access, NSInterop) files that carry their
//! attributes and, for a folder, everything in it; they go out the same
//! two ways.  The server reads and writes PCFA, so a file's attributes
//! survive the trip.

use super::super::kit::{self, Fetch, FilePick, Here, Sort};
use super::super::{style, widgets};
use crate::fleet::Allowed;
use crate::model::{self, FileData, FileEntry, FileFormat, Volume};
use eframe::egui;
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Default)]
enum Dialog {
    #[default]
    None,
    Import { pick: FilePick, format: FileFormat, name: String, file_type: String, error: Option<String> },
    Folder { name: String },
    Attributes(Box<Attributes>),
}

/// The attributes dialog: the entry as it was, and the fields as edited.
pub struct Attributes {
    path: String,
    was: FileEntry,
    pub name: String,
    pub file_type: String,
    pub created_on: String,
    pub modified_on: String,
    pub created_by: String,
    pub modified_by: String,
    pub temporary: bool,
    error: Option<String>,
}

impl Attributes {
    pub fn new(path: String, e: &FileEntry) -> Attributes {
        let time = |t: Option<i64>| t.map(kit::stamp).unwrap_or_default();
        Attributes {
            path,
            was: e.clone(),
            name: e.name.clone(),
            file_type: e.file_type.map(|t| t.to_string()).unwrap_or_default(),
            created_on: time(e.created_on),
            modified_on: time(e.modified_on),
            created_by: e.created_by.clone().unwrap_or_default(),
            modified_by: e.modified_by.clone().unwrap_or_default(),
            temporary: e.temporary.unwrap_or(false),
            error: None,
        }
    }

    /// `fs.file.attributes.set`'s parameters: only what changed.  None
    /// when nothing did; Err names a field that does not read.
    pub fn params(&self, volume: &str) -> Result<Option<Value>, String> {
        let mut p = serde_json::Map::new();
        let e = &self.was;
        if self.name.trim() != e.name {
            if self.name.trim().is_empty() {
                return Err("A name is needed.".into());
            }
            p.insert("name".into(), json!(self.name.trim()));
        }
        let t = parse_type(&self.file_type)?;
        if t != e.file_type && t.is_some() {
            p.insert("type".into(), json!(t));
        }
        for (key, text, was) in [("createdOn", &self.created_on, e.created_on), ("modifiedOn", &self.modified_on, e.modified_on)] {
            if text.trim().is_empty() {
                continue;
            }
            let t = kit::parse_stamp(text).ok_or_else(|| format!("{text} is not a time like 2026-12-19 21:04:11 (UTC)."))?;
            if Some(t) != was {
                p.insert(key.into(), json!(t));
            }
        }
        for (key, text, was) in [("createdBy", &self.created_by, &e.created_by), ("modifiedBy", &self.modified_by, &e.modified_by)] {
            if !text.trim().is_empty() && Some(text.trim()) != was.as_deref() {
                p.insert(key.into(), json!(text.trim()));
            }
        }
        if Some(self.temporary) != e.temporary && (self.temporary || e.temporary.is_some()) {
            p.insert("temporary".into(), json!(self.temporary));
        }
        if p.is_empty() {
            return Ok(None);
        }
        p.insert("volume".into(), json!(volume));
        p.insert("path".into(), json!(self.path));
        Ok(Some(Value::Object(p)))
    }
}

/// An NSFile type as typed: a number (decimal, or octal with B, hex with
/// H) or one of `model::FILE_TYPES`' names; empty is no change.
pub fn parse_type(text: &str) -> Result<Option<u64>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if let Some((n, _)) = model::FILE_TYPES.iter().find(|(_, name)| name.eq_ignore_ascii_case(t)) {
        return Ok(Some(*n));
    }
    let n = if let Some(h) = t.strip_suffix(['h', 'H']) {
        u64::from_str_radix(h, 16).ok()
    } else if let Some(o) = t.strip_suffix(['b', 'B']) {
        u64::from_str_radix(o, 8).ok()
    } else {
        t.parse().ok()
    };
    n.filter(|&n| n <= u64::from(u32::MAX)).map(Some).ok_or_else(|| format!("{t} is not a file type (a number, 4353, 10401B or 1101H, or a name such as Text)."))
}

#[derive(Default)]
pub struct State {
    volume: Option<String>,
    /// The folders below the volume: the drawer first.
    path: Vec<String>,
    list: Fetch<Vec<FileEntry>>,
    asked: Option<(String, String)>,
    selected: Option<String>,
    filter: String,
    sort: Sort,
    dialog: Dialog,
    export: Fetch<FileData>,
    /// Where the last export was saved, or why it was not.
    saved: Option<Result<String, String>>,
}

impl State {
    /// Show a drawer's files.
    pub fn open(&mut self, volume: &str, drawer: &str) {
        self.volume = Some(volume.to_string());
        self.path = vec![drawer.to_string()];
    }
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume]) {
    if st.volume.as_ref().is_none_or(|v| !volumes.iter().any(|x| &x.name == v)) {
        st.volume = volumes.first().map(|v| v.name.clone());
        st.path.clear();
    }
    let Some(volume) = st.volume.clone() else {
        widgets::hint(ui, "There are no volumes to browse.");
        return;
    };
    match here.allowed("fs.browse") {
        Allowed::Yes => {}
        other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => return kit::unavailable(ui, "files", other),
    }
    let folder = st.path.join("/");
    let key = (volume.clone(), folder.clone());
    if st.asked.as_ref() != Some(&key) {
        st.list = Fetch::default();
        st.asked = Some(key);
        st.selected = None;
    }
    st.list.keep_fresh(here.conn, "fs.browse", json!({"volume": volume, "path": folder}), Duration::from_secs(10));
    take_export(here, st);
    widgets::card(ui, "", |ui| {
        bar(ui, here, st, volumes, &volume);
        ui.add_space(4.);
        let Some(list) = st.list.show(ui).cloned() else { return };
        table(ui, here, st, &list);
        actions(ui, here, st, &volume, &list);
    });
    // A file dropped on the window while browsing a drawer comes in.
    if !st.path.is_empty() && matches!(st.dialog, Dialog::None) && here.may("fs.file.put") {
        if let Some(p) = ui.ctx().input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf())) {
            st.dialog = import_dialog(FilePick { path: p.display().to_string() });
        }
    }
    dialogs(ui.ctx(), here, st, &volume);
}

fn import_dialog(pick: FilePick) -> Dialog {
    let format = std::fs::File::open(pick.path.trim())
        .ok()
        .and_then(|mut f| {
            let mut head = [0u8; 2];
            std::io::Read::read_exact(&mut f, &mut head).ok().map(|()| FileFormat::sniff(&head))
        })
        .unwrap_or_default();
    let name = pick.name();
    Dialog::Import { pick, format, name, file_type: String::new(), error: None }
}

/// The volume, where in it, and Up.
fn bar(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume], volume: &str) {
    ui.horizontal(|ui| {
        let mut v = volume.to_string();
        egui::ComboBox::from_id_salt("browse-volume").selected_text(v.split(':').next().unwrap_or(&v).to_string()).show_ui(ui, |ui| {
            for x in volumes {
                ui.selectable_value(&mut v, x.name.clone(), &x.name);
            }
        });
        if v != volume {
            st.volume = Some(v);
            st.path.clear();
        }
        if ui.add_enabled(!st.path.is_empty(), egui::Button::new("Up")).clicked() {
            st.path.pop();
        }
        widgets::quiet(ui, "›");
        let mut back = None;
        if ui.link(volume.split(':').next().unwrap_or(volume)).clicked() {
            back = Some(0);
        }
        for (i, part) in st.path.iter().enumerate() {
            widgets::quiet(ui, "›");
            if ui.link(part).clicked() {
                back = Some(i + 1);
            }
        }
        if let Some(n) = back {
            st.path.truncate(n);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Reload").clicked() {
                let folder = st.path.join("/");
                st.list.request(here.conn, "fs.browse", json!({"volume": volume, "path": folder}));
            }
            kit::filter(ui, &mut st.filter, "Filter names", 180.);
        });
    });
}

fn table(ui: &mut egui::Ui, here: &mut Here, st: &mut State, list: &[FileEntry]) {
    let at_top = st.path.is_empty();
    let mut rows: Vec<&FileEntry> = list.iter().filter(|e| kit::matches(&st.filter, &e.name)).collect();
    st.sort.apply(&mut rows, |e, c| match c {
        0 => kit::text_key(&format!("{}{}", u8::from(!e.is_directory), e.name)),
        1 => kit::SortKey::Number(f64::from(e.version.unwrap_or(0))),
        2 => kit::text_key(&e.file_type.map(model::file_type_name).unwrap_or_default()),
        3 => kit::SortKey::Number(e.size.or(e.pages).unwrap_or(0) as f64),
        4 => kit::SortKey::Number(e.created_on.unwrap_or(0) as f64),
        5 => kit::SortKey::Number(e.modified_on.unwrap_or(0) as f64),
        _ => kit::text_key(e.modified_by.as_deref().unwrap_or("")),
    });
    if rows.is_empty() {
        widgets::hint(ui, if at_top { "This volume has no drawers." } else { "This folder is empty." });
        return;
    }
    let now = here.snap.info.now;
    let selected = rows.iter().position(|e| st.selected.as_deref() == Some(e.path_name().as_str()));
    let mut open = None;
    let time = |t: Option<i64>| t.map_or_else(String::new, |t| kit::ago(t, now));
    let clicked = kit::table(ui, "browse", &["Name", "Version", "Type", "Size", "Created", "Modified", "By"], Some(&mut st.sort), rows.len(), selected, 380., |r, c, ui| {
        let Some(e) = rows.get(r) else { return };
        match c {
            0 if e.is_directory => {
                if ui.link(format!("{}/", e.name)).clicked() {
                    open = Some(e.name.clone());
                }
            }
            0 => drop(ui.label(&e.name)),
            1 => drop(ui.label(e.version.map_or_else(String::new, |v| v.to_string()))),
            2 => drop(ui.label(e.file_type.map(model::file_type_name).unwrap_or_default())),
            3 => drop(ui.label(match (e.size, e.pages, e.number_of_children) {
                (_, _, Some(n)) if e.is_directory => format!("{n} item{}", kit::plural(usize::try_from(n).unwrap_or(0))),
                (Some(b), _, _) => kit::bytes(b as f64),
                (None, Some(p), _) => format!("{} pages", kit::count(p as f64)),
                (None, None, _) => String::new(),
            })),
            4 => drop(ui.label(time(e.created_on)).on_hover_text(e.created_on.map(kit::stamp).unwrap_or_default())),
            5 => drop(ui.label(time(e.modified_on)).on_hover_text(e.modified_on.map(kit::stamp).unwrap_or_default())),
            _ => {
                let by = e.modified_by.as_deref().unwrap_or("");
                ui.label(by.split(':').next().unwrap_or(by)).on_hover_text(by);
            }
        }
    });
    if let Some(e) = clicked.and_then(|r| rows.get(r)) {
        st.selected = Some(e.path_name());
    }
    if let Some(name) = open {
        st.path.push(name);
    }
}

/// What can be done here, and with the chosen entry.
fn actions(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volume: &str, list: &[FileEntry]) {
    let at_top = st.path.is_empty();
    let folder = st.path.join("/");
    let chosen = list.iter().find(|e| st.selected.as_deref() == Some(e.path_name().as_str())).cloned();
    ui.add_space(4.);
    ui.horizontal_wrapped(|ui| {
        if !at_top {
            if here.primary(ui, "fs.file.put", "Import…", false) {
                st.dialog = Dialog::Import { pick: FilePick::default(), format: FileFormat::Raw, name: String::new(), file_type: String::new(), error: None };
            }
            if here.button(ui, "fs.folder.add", "New Folder…") {
                st.dialog = Dialog::Folder { name: String::new() };
            }
        }
        let Some(e) = chosen else {
            widgets::quiet(ui, if at_top { "Open a drawer to see its files." } else { "Choose a file to export it or change it; drop a file on the window to import it here." });
            return;
        };
        if at_top {
            return;
        }
        let path = if folder.is_empty() { e.path_name() } else { format!("{folder}/{}", e.path_name()) };
        ui.separator();
        if !e.is_directory && here.button(ui, "fs.file.get", "Export File") {
            st.export.request(here.conn, "fs.file.get", json!({"volume": volume, "path": path, "format": FileFormat::Raw.api()}));
            st.saved = None;
        }
        if here.button(ui, "fs.file.get", "Export as PCFA") {
            st.export.request(here.conn, "fs.file.get", json!({"volume": volume, "path": path, "format": FileFormat::Pcfa.api()}));
            st.saved = None;
        }
        if here.button(ui, "fs.file.attributes.set", "Attributes…") {
            st.dialog = Dialog::Attributes(Box::new(Attributes::new(path.clone(), &e)));
        }
        if here.primary(ui, "fs.file.delete", "Delete", true) {
            let what = if e.is_directory { format!("the folder {} and everything in it", e.name) } else { format!("{} (version {})", e.name, e.version.unwrap_or(0)) };
            here.confirm("Delete", format!("Delete {what}? This cannot be undone."), "Delete", true, format!("Deleted {}", e.name), vec![("fs.file.delete", json!({"volume": volume, "path": path}))]);
            st.selected = None;
            st.list = Fetch::default();
        }
    });
    if st.export.loading() {
        ui.horizontal(|ui| {
            ui.spinner();
            widgets::quiet(ui, "Exporting…");
        });
    }
    match &st.saved {
        Some(Ok(path)) => drop(ui.label(egui::RichText::new(format!("Saved {path}")).color(style::ok(ui.visuals())))),
        Some(Err(e)) => widgets::warning(ui, e),
        None => {}
    }
}

/// Save an export when it comes.
fn take_export(here: &mut Here, st: &mut State) {
    if st.export.poll(here.conn) {
        st.saved = st.export.value.take().map(|r| r.and_then(|f| kit::save_file(&f.name, &f.data)).map(|p| p.display().to_string()));
    }
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State, volume: &str) {
    let folder = st.path.join("/");
    let mut open = true;
    let mut close = false;
    match &mut st.dialog {
        Dialog::None => return,
        Dialog::Import { pick, format, name, file_type, error } => {
            widgets::dialog("Import", &mut open).default_width(480.).show(ctx, |ui| {
                widgets::hint(ui, &format!("Into {volume} › {}.", folder.replace('/', " › ")));
                widgets::form(ui, "import", |ui| {
                    let before = pick.path.clone();
                    pick.row(ui, "File");
                    if pick.path != before {
                        if let Dialog::Import { format: f, name: n, .. } = import_dialog(pick.clone()) {
                            *format = f;
                            *name = n;
                        }
                    }
                    widgets::row(ui, "Format", |ui| {
                        ui.radio_value(format, FileFormat::Raw, "Plain file");
                        ui.radio_value(format, FileFormat::Pcfa, "PCFA (NSInterop)");
                    });
                    if *format == FileFormat::Raw {
                        widgets::row(ui, "Name", |ui| ui.add(widgets::text_edit(name).desired_width(300.)));
                        widgets::row(ui, "File type", |ui| ui.add(widgets::text_edit(file_type).hint_text("0 (Unspecified), Text, or a number").desired_width(300.)));
                    }
                });
                widgets::hint(ui, match format {
                    FileFormat::Raw => "The file's bytes become a new version of a file of this name, with you as its creator.",
                    FileFormat::Pcfa => "The PCFA file brings its own name, type, times and users, and a folder brings everything in it.",
                });
                if let Some(e) = error {
                    widgets::warning(ui, e);
                }
                let ready = !pick.path.trim().is_empty() && (*format == FileFormat::Pcfa || !name.trim().is_empty());
                match widgets::dialog_buttons(ui, "Import", ready, false) {
                    Some(true) => match (pick.read(), parse_type(file_type)) {
                        (Ok(data), Ok(t)) => {
                            let mut p = json!({"volume": volume, "folder": folder, "format": format.api(), "data": data});
                            if let Some(o) = p.as_object_mut().filter(|_| *format == FileFormat::Raw) {
                                o.insert("name".into(), json!(name.trim()));
                                if let Some(t) = t {
                                    o.insert("type".into(), json!(t));
                                }
                            }
                            let what = if *format == FileFormat::Pcfa { pick.name() } else { name.trim().to_string() };
                            here.change(format!("Imported {what}"), "fs.file.put", p);
                            st.list = Fetch::default();
                            close = true;
                        }
                        (Err(e), _) | (_, Err(e)) => *error = Some(e),
                    },
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Folder { name } => {
            widgets::dialog("New Folder", &mut open).show(ctx, |ui| {
                widgets::form(ui, "folder", |ui| widgets::row(ui, "Name", |ui| ui.add(widgets::text_edit(name).desired_width(260.))));
                match widgets::dialog_buttons(ui, "Make", !name.trim().is_empty(), false) {
                    Some(true) => {
                        here.change(format!("Made folder {}", name.trim()), "fs.folder.add", json!({"volume": volume, "folder": folder, "name": name.trim()}));
                        st.list = Fetch::default();
                        close = true;
                    }
                    Some(false) => close = true,
                    None => {}
                }
            });
        }
        Dialog::Attributes(a) => {
            widgets::dialog("Attributes", &mut open).default_width(460.).show(ctx, |ui| {
                widgets::form(ui, "attrs", |ui| {
                    widgets::row(ui, "Name", |ui| ui.add(widgets::text_edit(&mut a.name).desired_width(280.)));
                    widgets::row(ui, "File ID", |ui| ui.label(a.was.id.clone().unwrap_or_else(|| "—".into())));
                    widgets::row(ui, "Version", |ui| ui.label(a.was.version.map_or_else(|| "—".into(), |v| v.to_string())));
                    widgets::row(ui, "Type", |ui| {
                        ui.add(widgets::text_edit(&mut a.file_type).desired_width(140.));
                        if let Ok(Some(t)) = parse_type(&a.file_type) {
                            widgets::quiet(ui, format!("{} · {t:o}B · {t:X}H", model::file_type_name(t)));
                        }
                    });
                    widgets::row(ui, "Created", |ui| ui.add(widgets::text_edit(&mut a.created_on).hint_text("YYYY-MM-DD HH:MM:SS (UTC)").desired_width(200.)));
                    widgets::row(ui, "Created by", |ui| ui.add(widgets::text_edit(&mut a.created_by).desired_width(280.)));
                    widgets::row(ui, "Modified", |ui| ui.add(widgets::text_edit(&mut a.modified_on).hint_text("YYYY-MM-DD HH:MM:SS (UTC)").desired_width(200.)));
                    widgets::row(ui, "Modified by", |ui| ui.add(widgets::text_edit(&mut a.modified_by).desired_width(280.)));
                    widgets::row(ui, "Read", |ui| ui.label(format!("{} {}", a.was.read_on.map(kit::stamp).unwrap_or_else(|| "never".into()), a.was.read_by.as_deref().map(|b| format!("by {b}")).unwrap_or_default())));
                    widgets::row(ui, "Size", |ui| ui.label(a.was.size.map_or_else(|| "—".into(), |b| format!("{} ({b} bytes)", kit::bytes(b as f64)))));
                    widgets::row(ui, "Temporary", |ui| ui.checkbox(&mut a.temporary, "deleted when the session that made it ends"));
                });
                if let Some(e) = &a.error {
                    widgets::warning(ui, e);
                }
                match widgets::dialog_buttons(ui, "Save", true, false) {
                    Some(true) => match a.params(volume) {
                        Ok(Some(p)) => {
                            here.change(format!("Changed {}", a.was.name), "fs.file.attributes.set", p);
                            st.list = Fetch::default();
                            close = true;
                        }
                        Ok(None) => close = true,
                        Err(e) => a.error = Some(e),
                    },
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

#[cfg(test)]
mod tests {
    use super::*;

    fn entry() -> FileEntry {
        FileEntry {
            name: "Report".into(),
            version: Some(3),
            file_type: Some(2),
            created_on: Some(1_000_000_000),
            modified_on: Some(1_000_000_500),
            created_by: Some("Alice Ames:Engineering:Xerox".into()),
            temporary: Some(false),
            ..FileEntry::default()
        }
    }

    #[test]
    fn a_file_type_is_read_as_a_number_in_any_xerox_base_or_by_name() {
        assert_eq!(parse_type("4353"), Ok(Some(4353)));
        assert_eq!(parse_type("10401B"), Ok(Some(4353)));
        assert_eq!(parse_type("1101H"), Ok(Some(4353)));
        assert_eq!(parse_type("text"), Ok(Some(2)));
        assert_eq!(parse_type(""), Ok(None));
        assert!(parse_type("9B").is_err());
    }

    #[test]
    fn saving_attributes_sends_only_what_changed() {
        let mut a = Attributes::new("Plans/Report!3".into(), &entry());
        assert_eq!(a.params("Vol"), Ok(None), "nothing changed, nothing sent");
        a.name = "Final Report".into();
        a.modified_on = kit::stamp(1_100_000_000);
        a.file_type = "Unspecified".into();
        let p = a.params("Vol").unwrap().unwrap();
        assert_eq!(p, json!({"volume": "Vol", "path": "Plans/Report!3", "name": "Final Report", "modifiedOn": 1_100_000_000, "type": 0}));
        a.created_on = "last week".into();
        assert!(a.params("Vol").is_err(), "a time that does not read is refused, not sent");
    }

    #[test]
    fn a_pcfa_file_is_told_from_a_plain_one_by_its_seal() {
        assert_eq!(FileFormat::sniff(&[0x17, 0xEE]), FileFormat::Pcfa);
        assert_eq!(FileFormat::sniff(b"%!PS"), FileFormat::Raw);
        assert_eq!(entry().path_name(), "Report!3");
    }
}
