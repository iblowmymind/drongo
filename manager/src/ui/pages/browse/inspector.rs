//! The Inspector: the facts of what is selected in the active pane, and
//! the attributes of a server file, to change.

use super::*;

/// The type typed for several files, and the calls that set it.
#[derive(Default)]
pub struct Types {
    /// The files' paths the text is for.
    files: Vec<Vec<String>>,
    text: String,
    error: Option<String>,
    batch: kit::Batch,
}

/// The files among entries selected; folders keep their types.
fn files(chosen: &[Item]) -> Vec<(&Item, Option<u64>)> {
    chosen.iter().filter_map(|i| if let Source::Server(e) = &i.source { (!e.is_directory && e.incomplete.is_none()).then_some((i, e.file_type)) } else { None }).collect()
}

impl Types {
    /// Give the files among `chosen`, in `folder` of a volume, one type.
    pub fn set(&mut self, volume: &str, folder: &[String], chosen: &[Item], file_type: u64) {
        let job = |(item, _): &(&Item, Option<u64>)| kit::Job { label: item.name.clone(), method: "fs.file.attributes.set", params: json!({"volume": volume, "path": server_path(folder, &item.key), "type": file_type}), file: None, parts: false };
        self.batch = kit::Batch::new(&t!("file-manager-setting-types"), files(chosen).iter().map(job).collect());
    }

    pub fn busy(&self) -> bool {
        self.batch.running()
    }
}

/// Move the setting of types on, whether or not the Inspector shows.
pub fn pump(here: &mut Here, st: &mut State) {
    st.reread |= st.types.batch.pump(here.conn);
}

/// The field and button that give the files selected one type.
fn types(ui: &mut egui::Ui, here: &mut Here, st: &mut State, chosen: &[Item]) {
    if st.types.batch.show(ui, &t!("file-manager-types-set")) {
        st.types.batch = kit::Batch::default();
    }
    let Some((volume, folder)) = st.pane(st.focus).place.drop_folder() else { return };
    let files = files(chosen);
    let Some((_, first)) = files.first() else { return };
    let paths: Vec<Vec<String>> = files.iter().map(|(i, _)| server_path(&folder, &i.key)).collect();
    let t = &mut st.types;
    if t.files != paths {
        // The type they share, or none when they differ.
        t.text = first.filter(|_| files.iter().all(|(_, t)| t == first)).map(file_types::name).unwrap_or_default();
        t.files = paths;
        t.error = None;
    }
    let may = here.may("fs.file.attributes.set") && !t.busy();
    ui.add_space(4.);
    ui.add_enabled_ui(may, |ui| {
        ui.horizontal(|ui| {
            widgets::quiet(ui, t!("file-manager-attr-type"));
            ui.add(widgets::text_edit(&mut t.text).hint_text(t!("file-manager-attr-type-hint")).desired_width(f32::INFINITY));
        });
        ui.add_space(4.);
        let ready = !t.text.trim().is_empty();
        if ui.add_enabled(ready, egui::Button::new(t!("file-manager-set-type", count = t.files.len()))).clicked() {
            match parse_type(&t.text) {
                Ok(Some(number)) => {
                    t.set(&volume, &folder, chosen, number);
                    t.error = None;
                }
                Ok(None) => {}
                Err(why) => t.error = Some(why),
            }
        }
    });
    if let Some(why) = &t.error {
        widgets::warning(ui, why);
    }
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State, volumes: &[Volume]) {
    let chosen = st.selected_items(st.focus);
    let item = match chosen.as_slice() {
        [] => {
            st.inspecting = None;
            widgets::quiet(ui, t!("file-manager-no-selection"));
            return;
        }
        [one] => one.clone(),
        many => {
            st.inspecting = None;
            ui.add(egui::Label::new(widgets::strong(ui, selection_name(many))).wrap());
            ui.add_space(4.);
            let bytes: Option<u64> = many.iter().map(|i| if let Size::Bytes(b) = i.size { Some(b) } else { None }).sum();
            grid(ui, |row| row(&t!("file-manager-fact-size"), bytes.map_or_else(|| "—".into(), |b| kit::bytes(b as f64))));
            types(ui, here, st, many);
            return;
        }
    };
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(20., 20.), egui::Sense::hover());
        icons::paint(ui.painter(), item_icon(&item), rect.center(), 16., ui.visuals().text_color());
        ui.add(egui::Label::new(widgets::strong(ui, item.shown_name())).wrap());
    });
    ui.add_space(4.);
    match (&item.source, st.pane(st.focus).place.clone()) {
        (Source::Server(e) | Source::Floppy(e, _), place) if item.pages.is_some() || matches!(place, Place::Floppy { .. }) => {
            st.inspecting = None;
            fixed_facts(ui, &item, Some(e), &place.folder_text());
        }
        (Source::Host(path), _) if item.pages.is_some() => fixed_facts(ui, &item, None, &path.display().to_string()),
        (Source::Host(path), _) => {
            grid(ui, |row| {
                row(&t!("file-manager-fact-kind"), item.kind.clone());
                row(&t!("file-manager-fact-size"), item.size.text());
                row(&t!("file-manager-fact-modified"), date_text(item.modified));
            });
            ui.add_space(4.);
            widgets::quiet(ui, t!("file-manager-fact-where"));
            ui.add(egui::Label::new(path.display().to_string()).wrap());
        }
        (Source::Server(e), Place::Server { volume, path }) => {
            let at = server_path(&path, &item.key);
            if path.is_empty() {
                grid(ui, |row| {
                    row(&t!("file-manager-fact-kind"), item.kind.clone());
                    row(&t!("file-manager-fact-size"), item.size.text());
                });
                return;
            }
            if st.inspecting.as_ref().is_none_or(|a| a.path != at || a.was != **e) {
                st.inspecting = Some(Attributes::new(at, e));
            }
            let Some(a) = &mut st.inspecting else { return };
            let may = here.may("fs.file.attributes.set");
            ui.add_enabled_ui(may, |ui| {
                let wide = (ui.available_width() - 80.).max(80.);
                egui::Grid::new("browse-attrs").num_columns(2).spacing([style::GAP, 4.]).show(ui, |ui| {
                    let edit = |ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str| {
                        widgets::quiet(ui, label);
                        ui.add(widgets::text_edit(text).hint_text(hint).desired_width(wide));
                        ui.end_row();
                    };
                    edit(ui, &t!("file-manager-attr-name"), &mut a.name, "");
                    edit(ui, &t!("file-manager-attr-version"), &mut a.version, "");
                    widgets::quiet(ui, t!("file-manager-attr-type"));
                    ui.horizontal(|ui| {
                        let num_text = parse_type(&a.file_type).ok().flatten().map(|t| format!("[{t}]"));
                        let box_w = if num_text.is_some() { (wide - 56.).max(60.) } else { wide };
                        ui.add(widgets::text_edit(&mut a.file_type).hint_text(t!("file-manager-attr-type-hint")).desired_width(box_w));
                        if let Some(num) = num_text {
                            widgets::quiet(ui, egui::RichText::new(num).monospace());
                        }
                    });
                    ui.end_row();
                    edit(ui, &t!("file-manager-attr-created"), &mut a.created_on, &t!("file-manager-attr-time-hint"));
                    edit(ui, &t!("file-manager-attr-modified"), &mut a.modified_on, &t!("file-manager-attr-time-hint"));
                });
            });
            if let Some(err) = &a.error {
                widgets::warning(ui, err);
            }
            let changed = matches!(a.params(&volume), Ok(Some(_)) | Err(_));
            ui.horizontal(|ui| {
                let save_label = t!("file-manager-save");
                let save = if may && changed { widgets::primary_button(ui, &save_label, false) } else { egui::Button::new(save_label) };
                if ui.add_enabled(may && changed, save).clicked() {
                    match a.params(&volume) {
                        Ok(Some(p)) => {
                            here.change(t!("file-manager-changed", name = a.was.name), "fs.file.attributes.set", p);
                            st.reread = true;
                            a.error = None;
                        }
                        Ok(None) => {}
                        Err(err) => a.error = Some(err),
                    }
                }
                if ui.add_enabled(changed, egui::Button::new(t!("file-manager-revert"))).clicked() {
                    *a = Attributes::new(a.path.clone(), &a.was);
                }
            });
            if !may {
                widgets::hint(ui, &t!("file-manager-attrs-not-allowed"));
            }
            ui.add_space(4.);
            grid(ui, |row| {
                row(&t!("file-manager-fact-size"), item.size.text());
                row(&t!("file-manager-fact-created-by"), e.created_by.clone().unwrap_or_else(|| "—".into()));
                row(&t!("file-manager-fact-modified-by"), e.modified_by.clone().unwrap_or_else(|| "—".into()));
                let read = match (e.read_on, e.read_by.as_deref()) {
                    (None, _) => t!("file-manager-read-never"),
                    (Some(t), None) => date_text(Some(t)),
                    (Some(t), Some(b)) => t!("file-manager-read-on-by", date = date_text(Some(t)), who = b),
                };
                row(&t!("file-manager-fact-read"), read);
            });
            ui.add_space(4.);
            widgets::quiet(ui, t!("file-manager-fact-where"));
            ui.add(egui::Label::new(xerox_path::folder(volume_name(&volume, volumes), &path)).wrap());
        }
        (Source::Server(_), Place::Host(_) | Place::Floppy { .. }) | (Source::Floppy(..), _) => {}
    }
}

/// The facts of what cannot be changed: an incomplete file, or a file on
/// a floppy.
fn fixed_facts(ui: &mut egui::Ui, item: &Item, e: Option<&FileEntry>, place: &str) {
    if item.incomplete() {
        ui.label(widgets::strong(ui, t!("file-manager-floppy-incomplete")));
        ui.add_space(4.);
    }
    grid(ui, |row| {
        if let Some(pages) = &item.pages {
            row(&t!("file-manager-floppy-fact-pages"), pages.of_text());
        } else {
            row(&t!("file-manager-fact-size"), item.size.text());
        }
        match e {
            Some(e) => {
                let mut known = |label: &str, text: Option<String>| {
                    if let Some(text) = text {
                        row(label, text);
                    }
                };
                known(&t!("file-manager-attr-type"), e.file_type.map(file_types::name));
                known(&t!("file-manager-attr-created"), e.created_on.map(|t| date_text(Some(t))));
                known(&t!("file-manager-fact-created-by"), e.created_by.clone());
                known(&t!("file-manager-attr-modified"), e.modified_on.map(|t| date_text(Some(t))));
                known(&t!("file-manager-fact-modified-by"), e.modified_by.clone());
            }
            None => row(&t!("file-manager-fact-modified"), date_text(item.modified)),
        }
    });
    ui.add_space(4.);
    widgets::quiet(ui, t!("file-manager-fact-where"));
    ui.add(egui::Label::new(place).wrap());
}

/// Label and value rows, as the Inspector shows them.
fn grid(ui: &mut egui::Ui, rows: impl FnOnce(&mut dyn FnMut(&str, String))) {
    egui::Grid::new("browse-facts").num_columns(2).spacing([style::GAP, 4.]).show(ui, |ui| {
        rows(&mut |label, value| {
            widgets::quiet(ui, label);
            ui.add(egui::Label::new(value).wrap());
            ui.end_row();
        });
    });
}

/// A server entry's attributes: as they were, and as edited.
#[derive(Clone, Debug, PartialEq)]
pub struct Attributes {
    path: Vec<String>,
    was: FileEntry,
    pub name: String,
    pub version: String,
    pub file_type: String,
    pub created_on: String,
    pub modified_on: String,
    error: Option<String>,
}

impl Attributes {
    pub fn new(path: Vec<String>, e: &FileEntry) -> Attributes {
        let time = |t: Option<i64>| t.map(kit::stamp).unwrap_or_default();
        Attributes { path, was: e.clone(), name: e.name.clone(), version: e.version.map(|v| v.to_string()).unwrap_or_default(), file_type: e.file_type.map(file_types::name).unwrap_or_default(), created_on: time(e.created_on), modified_on: time(e.modified_on), error: None }
    }

    /// `fs.file.attributes.set`'s parameters: only what changed.  None
    /// when nothing did; Err names a field that does not read.
    pub fn params(&self, volume: &str) -> Result<Option<Value>, String> {
        let mut p = serde_json::Map::new();
        let e = &self.was;
        if self.name != e.name {
            if self.name.trim().is_empty() {
                return Err(t!("file-manager-name-needed"));
            }
            p.insert("name".into(), json!(self.name));
        }
        let version = self.version.trim();
        if !version.is_empty() {
            let v = version.parse::<u32>().ok().filter(|v| (1..=65534).contains(v)).ok_or_else(|| t!("file-manager-not-a-version", text = version))?;
            if Some(v) != e.version {
                p.insert("version".into(), json!(v));
            }
        }
        let t = parse_type(&self.file_type)?;
        if t != e.file_type && t.is_some() {
            p.insert("type".into(), json!(t));
        }
        for (key, text, was) in [("createdOn", &self.created_on, e.created_on), ("modifiedOn", &self.modified_on, e.modified_on)] {
            if text.trim().is_empty() {
                continue;
            }
            let t = kit::parse_stamp(text).ok_or_else(|| t!("file-manager-not-a-time", text = text))?;
            if Some(t) != was {
                p.insert(key.into(), json!(t));
            }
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
/// H) or one of `file_types::NAMES`; empty is no change.
pub fn parse_type(text: &str) -> Result<Option<u64>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if let Some(n) = file_types::by_name(t) {
        return Ok(Some(n));
    }
    let n = if let Some(h) = t.strip_suffix(['h', 'H']) {
        u64::from_str_radix(h, 16).ok()
    } else if let Some(o) = t.strip_suffix(['b', 'B']) {
        u64::from_str_radix(o, 8).ok()
    } else {
        t.parse().ok()
    };
    n.filter(|&n| n <= u64::from(u32::MAX)).map(Some).ok_or_else(|| t!("file-manager-not-a-type", text = t))
}
