//! The Boot Service: File Service boot mappings (`[Volume]<Drawer>File`)
//! mapped to machine hardware, kind (Microcode, Germ, Boot), and boot file
//! number (48-bit XNS or 16-bit Pup octal).

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::{icons, style, widgets};
use crate::model::{BootEntry, BootFiles, FileEntry};
use eframe::egui::{self, RichText};
use serde_json::{json, Value};
use std::time::Duration;

/// Machines a profile entry can name: XNS machines, then Pup ones.
pub(super) const HARDWARE: &[&str] = &["DLion", "DLionTrident", "Dove", "DLight", "Duke", "Bounty", "Alto", "Dolphin", "Dorado"];
/// Kinds of boot file, in the order a machine asks for them.
pub(super) const KINDS: &[&str] = &["Microcode", "Germ", "Boot"];

pub(super) fn is_xns_hardware(hw: &str) -> bool {
    !matches!(hw, "Alto" | "Dolphin" | "Dorado")
}

/// A boot file kind's label; the kind sent to the server stays English.
pub(super) fn kind_label(kind: &str) -> String {
    match kind {
        "Boot" => t!("boot-kind-boot"),
        "Germ" => t!("boot-kind-germ"),
        "Microcode" => t!("boot-kind-microcode"),
        other => other.to_string(),
    }
}

/// A menu's text: what is chosen, or a prompt while nothing is.
pub(super) fn chosen_or_prompt(value: &str, label: String) -> String {
    if value.is_empty() { t!("boot-choose") } else { label }
}

/// A boot file number as the mapping shows it: XNS in hexadecimal and
/// octal, Pup in octal.
pub(super) fn number_text(e: &BootEntry) -> String {
    if e.xns { kit::boot_number(e.number) } else { format!("{:o}B", e.number) }
}

/// Format a File Service boot path: `[Cyan]<Top>AltoMesaDorado.eb`.
pub fn format_fs_path(volume: &str, drawer_and_path: &[String], file_name: &str) -> String {
    let short = volume.split(':').next().unwrap_or(volume);
    match drawer_and_path.split_first() {
        None => format!("[{short}]<{file_name}>"),
        Some((drawer, rest)) => {
            let mut out = format!("[{short}]<{drawer}>");
            for sub in rest {
                out.push_str(sub);
                out.push('>');
            }
            out.push_str(file_name);
            out
        }
    }
}

/// Where a machine or kind comes in its list, for sorting; unknown ones last.
fn rank(list: &[&str], x: &str) -> f64 {
    list.iter().position(|h| h.eq_ignore_ascii_case(x)).unwrap_or(list.len()) as f64
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ProtoFilter {
    #[default]
    All,
    Xns,
    Pup,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum StatusFilter {
    #[default]
    All,
    Ready,
    Missing,
}

/// A mapping being typed: a new one, or the selected one edited.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct MappingForm {
    pub(super) hardware: String,
    pub(super) kind: String,
    pub(super) number: String,
    pub(super) path: String,
}

impl MappingForm {
    fn from_entry(e: &BootEntry) -> MappingForm {
        MappingForm {
            hardware: e.hardware.clone(),
            kind: e.kind.clone(),
            number: if e.xns { format!("{:X}H", e.number) } else { format!("{:o}B", e.number) },
            path: e.name.clone(),
        }
    }

    /// The parameters of `boot.number.set`.
    pub(super) fn params(&self, number: u64) -> Value {
        json!({"hardware": self.hardware, "type": self.kind, "number": number, "file": self.path.trim()})
    }

    /// The largest number its machine can ask for.
    fn max(&self) -> u64 {
        if is_xns_hardware(&self.hardware) { 0xffff_ffff_ffff } else { 0xffff }
    }

    /// The number, once everything is chosen and fits.
    pub(super) fn ready(&self) -> Option<u64> {
        let number = kit::parse_boot_number(&self.number).ok().filter(|n| *n <= self.max())?;
        (!self.hardware.is_empty() && !self.kind.is_empty() && self.path.trim().starts_with('[')).then_some(number)
    }

    /// What is wrong with what is typed so far.
    pub(super) fn warnings(&self, ui: &mut egui::Ui) {
        if !self.number.trim().is_empty() {
            match kit::parse_boot_number(&self.number) {
                Ok(n) if n > self.max() => widgets::warning(ui, &t!("boot-number-range-pup")),
                Ok(_) => {}
                Err(e) => widgets::warning(ui, &e),
            }
        }
        if !self.path.trim().is_empty() && !self.path.trim().starts_with('[') {
            widgets::warning(ui, &t!("boot-path-format-hint"));
        }
    }
}

/// What a chosen file is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PickerTarget {
    /// New mappings, one for each file ticked.
    #[default]
    Add,
    /// The selected mapping, which takes one file.
    Inspector,
}

#[derive(Default)]
struct FsPicker {
    target: PickerTarget,
    volume: String,
    path: Vec<String>,
    list: Fetch<Vec<FileEntry>>,
    asked: Option<(String, Vec<String>)>,
    /// The files ticked, by path, in any folder.
    ticked: Vec<String>,
}

/// The dialog open for new mappings.
enum Adding {
    Files(super::boot_add::Form),
    Preset(Box<super::boot_presets::Form>),
}

#[derive(Default)]
pub struct State {
    files: Fetch<BootFiles>,
    map_sort: Sort,
    filter: String,
    hw_filter: String,
    proto_filter: ProtoFilter,
    status_filter: StatusFilter,
    /// Selected mapping key: (number, xns).
    entry: Option<(u64, bool)>,
    /// The selected mapping as it was taken for editing, and as edited.
    edit_of: Option<MappingForm>,
    edit: MappingForm,
    /// What is being added.
    adding: Option<Adding>,
    /// File Service picker modal state.
    picker: Option<FsPicker>,
    /// Re-read `boot.files` once pending changes settle.
    reread: bool,
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    st.files.keep_fresh(here.conn, "boot.files", json!({}), Duration::from_secs(10));
    if st.reread && here.settled() {
        st.reread = false;
        st.files.request(here.conn, "boot.files", json!({}));
    }
    let profile_opt = st.files.ok().map(|f| &f.profile);
    let note = match profile_opt {
        Some(list) if !list.is_empty() => {
            let missing = list.iter().filter(|e| !e.here).count();
            if missing > 0 {
                t!("boot-header-note-missing", count = list.len(), missing = missing)
            } else {
                t!("boot-header-note", count = list.len())
            }
        }
        Some(_) | None => String::new(),
    };
    let mut add = None;
    super::services::header(ui, here, "BS", &t!("boot-title"), &note, |ui, here| {
        add = add_menu(ui, here);
    });
    match add {
        // The files are chosen first; the dialog shows once some are.
        Some(Add::Files) => open_fs_picker(here, st, PickerTarget::Add),
        Some(Add::Preset) => st.adding = Some(Adding::Preset(Box::default())),
        None => {}
    }
    let Some(files) = st.files.show(ui).cloned() else { return };
    if files.profile.is_empty() {
        widgets::page(ui, |ui| {
            widgets::card(ui, "", |ui| widgets::quiet(ui, t!("boot-empty-title")));
        });
    } else {
        let mut rows: Vec<&BootEntry> = files
            .profile
            .iter()
            .filter(|e| {
                if !st.hw_filter.is_empty() && !e.hardware.eq_ignore_ascii_case(&st.hw_filter) {
                    return false;
                }
                match st.proto_filter {
                    ProtoFilter::All => {}
                    ProtoFilter::Xns if !e.xns => return false,
                    ProtoFilter::Pup if e.xns => return false,
                    ProtoFilter::Xns | ProtoFilter::Pup => {}
                }
                match st.status_filter {
                    StatusFilter::All => {}
                    StatusFilter::Ready if !e.here => return false,
                    StatusFilter::Missing if e.here => return false,
                    StatusFilter::Ready | StatusFilter::Missing => {}
                }
                kit::matches(&st.filter, &format!("{} {} {} {}", e.hardware, e.kind, number_text(e), e.name))
            })
            .collect();
        st.map_sort.apply(&mut rows, |e, c| match c {
            0 => kit::SortKey::Number(rank(HARDWARE, &e.hardware) * 10. + rank(KINDS, &e.kind)),
            1 => kit::SortKey::Number(rank(KINDS, &e.kind)),
            2 => kit::SortKey::Number(e.number as f64),
            3 => kit::SortKey::Number(if e.here { 0. } else { 1. }),
            _ => kit::text_key(&e.name),
        });
        if st.entry.is_none_or(|k| !rows.iter().any(|e| (e.number, e.xns) == k)) {
            st.entry = rows.first().map(|e| (e.number, e.xns));
        }
        let chosen = st.entry.and_then(|k| rows.iter().find(|e| (e.number, e.xns) == k).copied()).cloned();
        // Another mapping chosen, or this one changed on the server.
        let now = chosen.as_ref().map(MappingForm::from_entry);
        if st.edit_of != now {
            st.edit = now.clone().unwrap_or_default();
            st.edit_of = now;
        }
        kit::split(ui, 0.65, |ui, side| match side {
            kit::Side::Left => mappings_table(ui, st, &rows),
            kit::Side::Right => mapping_inspector(ui, here, st, chosen.as_ref()),
        });
    }
    add_dialog(ui.ctx(), here, st, &files.profile);
    fs_picker_dialog(ui.ctx(), here, st);
}

/// What Add Mapping's menu offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Add {
    Files,
    Preset,
}

fn add_menu(ui: &mut egui::Ui, here: &Here) -> Option<Add> {
    let why = kit::why_not(here.allowed("boot.numbers.add"));
    let button = widgets::primary_button(ui, &t!("boot-add-mapping"), false);
    let r = ui.add_enabled(why.is_none(), button);
    let r = match why {
        Some(why) => r.on_disabled_hover_text(why),
        None => r,
    };
    let mut chosen = None;
    egui::Popup::menu(&r).show(|ui| {
        ui.spacing_mut().item_spacing.y = 2.;
        if widgets::menu_item(ui, t!("boot-add-files"), true).clicked() {
            chosen = Some(Add::Files);
        }
        if widgets::menu_item(ui, t!("boot-add-preset"), here.may("boot.preset.add")).clicked() {
            chosen = Some(Add::Preset);
        }
    });
    chosen
}

fn mappings_table(ui: &mut egui::Ui, st: &mut State, rows: &[&BootEntry]) {
    widgets::card(ui, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            kit::filter(ui, &mut st.filter, &t!("boot-filter-hint"), 200.);
            let hw_label = if st.hw_filter.is_empty() { t!("boot-filter-all-machines") } else { st.hw_filter.clone() };
            egui::ComboBox::from_id_salt("boot-filter-hw").width(120.).selected_text(hw_label).show_ui(ui, |ui| {
                ui.selectable_value(&mut st.hw_filter, String::new(), t!("boot-filter-all-machines"));
                for h in HARDWARE {
                    ui.selectable_value(&mut st.hw_filter, (*h).to_string(), *h);
                }
            });
            let proto_label = match st.proto_filter {
                ProtoFilter::All => t!("boot-filter-all-protocols"),
                ProtoFilter::Xns => "XNS".into(),
                ProtoFilter::Pup => "Pup".into(),
            };
            egui::ComboBox::from_id_salt("boot-filter-proto").width(96.).selected_text(proto_label).show_ui(ui, |ui| {
                ui.selectable_value(&mut st.proto_filter, ProtoFilter::All, t!("boot-filter-all-protocols"));
                ui.selectable_value(&mut st.proto_filter, ProtoFilter::Xns, "XNS");
                ui.selectable_value(&mut st.proto_filter, ProtoFilter::Pup, "Pup");
            });
            let status_label = match st.status_filter {
                StatusFilter::All => t!("boot-filter-all-status"),
                StatusFilter::Ready => t!("boot-status-ready"),
                StatusFilter::Missing => t!("boot-status-missing"),
            };
            egui::ComboBox::from_id_salt("boot-filter-status").width(100.).selected_text(status_label).show_ui(ui, |ui| {
                ui.selectable_value(&mut st.status_filter, StatusFilter::All, t!("boot-filter-all-status"));
                ui.selectable_value(&mut st.status_filter, StatusFilter::Ready, t!("boot-status-ready"));
                ui.selectable_value(&mut st.status_filter, StatusFilter::Missing, t!("boot-status-missing"));
            });
        });
        ui.add_space(4.);
        let selected = rows.iter().position(|e| st.entry == Some((e.number, e.xns)));
        let headers = [t!("boot-col-machine"), t!("boot-col-kind"), t!("boot-col-number"), t!("boot-col-status"), t!("boot-col-file")];
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        let height = (ui.available_height() - 16.).max(200.);
        let clicked = kit::table(ui, "boot-profile", &headers, Some(&mut st.map_sort), rows.len(), selected, height, |r, c, ui| {
            let Some(e) = rows.get(r) else { return };
            match c {
                0 => drop(ui.label(widgets::strong(ui, &e.hardware))),
                1 => drop(ui.label(kind_label(&e.kind))),
                2 => drop(ui.label(RichText::new(number_text(e)).monospace())),
                3 if e.here => kit::state(ui, Some(style::ok(ui.visuals())), &t!("boot-status-ready")),
                3 => kit::state(ui, Some(style::error(ui.visuals())), &t!("boot-status-missing")),
                _ => drop(ui.add(egui::Label::new(RichText::new(&e.name).monospace()).truncate())),
            }
        });
        if let Some(e) = clicked.and_then(|r| rows.get(r)) {
            st.entry = Some((e.number, e.xns));
        }
    });
}

fn mapping_inspector(ui: &mut egui::Ui, here: &mut Here, st: &mut State, chosen: Option<&BootEntry>) {
    let Some(e) = chosen.cloned() else {
        widgets::card(ui, "", |ui| widgets::quiet(ui, t!("boot-no-selection")));
        return;
    };
    let mut open_picker = false;
    widgets::card(ui, "", |ui| {
        ui.horizontal(|ui| {
            widgets::title_label(ui, &format!("{} · {}", e.hardware, kind_label(&e.kind)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::quiet(ui, if e.xns { "XNS" } else { "Pup" });
            });
        });
        ui.add_space(4.);
        let may = here.may("boot.number.set");
        widgets::form(ui, "boot-inspector-form", |ui| {
            widgets::row(ui, &t!("boot-col-machine"), |ui| {
                ui.add_enabled_ui(may, |ui| {
                    egui::ComboBox::from_id_salt("boot-edit-hw").selected_text(&st.edit.hardware).show_ui(ui, |ui| {
                        for h in HARDWARE {
                            ui.selectable_value(&mut st.edit.hardware, (*h).to_string(), *h);
                        }
                    });
                });
            });
            widgets::row(ui, &t!("boot-col-kind"), |ui| {
                ui.add_enabled_ui(may, |ui| {
                    egui::ComboBox::from_id_salt("boot-edit-kind").selected_text(kind_label(&st.edit.kind)).show_ui(ui, |ui| {
                        for k in KINDS {
                            ui.selectable_value(&mut st.edit.kind, (*k).to_string(), kind_label(k));
                        }
                    });
                });
            });
            widgets::row(ui, &t!("boot-col-number"), |ui| {
                ui.add_enabled(may, widgets::text_edit(&mut st.edit.number).desired_width(150.));
            });
            widgets::row(ui, &t!("boot-col-file"), |ui| {
                let w = (ui.available_width() - 40.).max(100.);
                ui.add_enabled(may, widgets::text_edit(&mut st.edit.path).desired_width(w));
                if ui.add_enabled(may, egui::Button::new("…")).on_hover_text(t!("boot-browse-fs")).clicked() {
                    open_picker = true;
                }
            });
            widgets::row(ui, &t!("boot-col-status"), |ui| {
                if e.here {
                    let label = match e.size {
                        Some(sz) => t!("boot-file-found-size", size = kit::bytes(sz as f64)),
                        None => t!("boot-status-ready"),
                    };
                    kit::state(ui, Some(style::ok(ui.visuals())), &label);
                } else {
                    kit::state(ui, Some(style::error(ui.visuals())), &t!("boot-status-missing-fs"));
                }
            });
        });
        st.edit.warnings(ui);
        widgets::divider(ui, 8.);
        ui.horizontal(|ui| {
            let number = st.edit.ready().filter(|_| may && st.edit != MappingForm::from_entry(&e));
            let save = ui.add_enabled(number.is_some(), widgets::primary_button(ui, &t!("boot-save-button"), false)).clicked();
            if let Some(number) = number.filter(|_| save) {
                let mut params = st.edit.params(number);
                if let Some(p) = params.as_object_mut() {
                    p.insert("replaces".into(), json!({"number": e.number, "xns": e.xns}));
                }
                here.change(t!("boot-mapped-file", file = st.edit.path.trim()), "boot.number.set", params);
                st.entry = Some((number, is_xns_hardware(&st.edit.hardware)));
                st.edit_of = None;
                st.reread = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let what = t!("boot-entry-name", machine = e.hardware.as_str(), kind = kind_label(&e.kind), number = number_text(&e));
                if here.primary(ui, "boot.number.delete", &t!("boot-remove-button"), true) {
                    here.confirm(
                        &t!("boot-remove-entry-title"),
                        t!("boot-remove-entry-text", entry = what.as_str()),
                        &t!("boot-remove-button"),
                        true,
                        t!("boot-removed-entry", entry = what.as_str()),
                        vec![("boot.number.delete", json!({"number": e.number, "xns": e.xns}))],
                    );
                    st.entry = None;
                    st.edit_of = None;
                    st.reread = true;
                }
            });
        });
    });
    if open_picker {
        open_fs_picker(here, st, PickerTarget::Inspector);
    }
}

fn open_fs_picker(here: &Here, st: &mut State, target: PickerTarget) {
    let default_vol = here.snap.volumes.as_ref().and_then(|v| v.first()).map(|v| v.name.clone()).unwrap_or_default();
    st.picker = Some(FsPicker {
        target,
        volume: default_vol,
        ..FsPicker::default()
    });
}

fn add_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State, mapped: &[BootEntry]) {
    let Some(adding) = &mut st.adding else { return };
    let mut open = true;
    let mut more = false;
    let mut decision = None;
    let title = match adding {
        Adding::Files(_) => t!("boot-add-files-title"),
        Adding::Preset(_) => t!("boot-add-preset-title"),
    };
    widgets::dialog(&title, &mut open).default_width(760.).show(ctx, |ui| {
        let ready = match adding {
            Adding::Files(form) => {
                more = form.show(ui, mapped);
                form.ready().is_some()
            }
            Adding::Preset(form) => {
                form.show(ui, here);
                form.ready().is_some()
            }
        };
        ui.add_space(style::GAP);
        decision = widgets::dialog_buttons(ui, &t!("boot-add-button"), ready, false);
    });
    if decision == Some(true) {
        match adding {
            Adding::Files(form) => {
                let mappings = form.ready().unwrap_or_default();
                st.entry = mappings.first().map(|(m, n)| (*n, is_xns_hardware(&m.hardware)));
                let done = match mappings.as_slice() {
                    [(m, _)] => t!("boot-mapped-file", file = m.path.trim()),
                    all => t!("boot-mapped-files", count = all.len()),
                };
                let mappings: Vec<Value> = mappings.iter().map(|(m, n)| m.params(*n)).collect();
                here.change(done, "boot.numbers.add", json!({"mappings": mappings}));
            }
            Adding::Preset(form) => {
                if let Some((name, params)) = form.ready() {
                    here.change(t!("boot-preset-added", preset = name), "boot.preset.add", params);
                }
            }
        }
        st.edit_of = None;
        st.reread = true;
    }
    if decision.is_some() || !open {
        st.adding = None;
    } else if more {
        open_fs_picker(here, st, PickerTarget::Add);
    }
}

/// The files of a folder, each once: a boot path means the newest version.
fn newest(list: &[FileEntry]) -> Vec<FileEntry> {
    list.iter().filter(|e| e.is_directory || !list.iter().any(|x| !x.is_directory && x.name == e.name && x.version > e.version)).cloned().collect()
}

fn fs_picker_dialog(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let volumes = here.snap.volumes.clone().unwrap_or_default();
    let Some(picker) = &mut st.picker else { return };
    if picker.volume.is_empty() {
        if let Some(v) = volumes.first() {
            picker.volume = v.name.clone();
        }
    }
    let key = (picker.volume.clone(), picker.path.clone());
    if picker.asked.as_ref() != Some(&key) && !picker.volume.is_empty() {
        picker.list = Fetch::default();
        picker.asked = Some(key);
    }
    if !picker.volume.is_empty() {
        picker.list.keep_fresh(here.conn, "fs.browse", json!({"volume": picker.volume, "path": picker.path.join("/")}), Duration::from_secs(30));
    }
    let mut open = true;
    let mut cancelled = false;
    let mut picked: Option<Vec<String>> = None;
    let several = picker.target == PickerTarget::Add;
    widgets::dialog(&if several { t!("boot-picker-title-files") } else { t!("boot-picker-title") }, &mut open).default_width(520.).show(ctx, |ui| {
        ui.horizontal(|ui| {
            let short = picker.volume.split(':').next().unwrap_or(&picker.volume).to_string();
            egui::ComboBox::from_id_salt("boot-picker-vol").width(140.).selected_text(short).show_ui(ui, |ui| {
                for v in &volumes {
                    let s = v.name.split(':').next().unwrap_or(&v.name);
                    if ui.selectable_value(&mut picker.volume, v.name.clone(), s).clicked() {
                        picker.path.clear();
                    }
                }
            });
            ui.add_enabled_ui(!picker.path.is_empty(), |ui| {
                if widgets::icon_button(ui, icons::Icon::Up, false, &t!("boot-picker-up")).clicked() {
                    picker.path.pop();
                }
            });
            let crumb = if picker.path.is_empty() { "/".to_string() } else { format!("/{}", picker.path.join("/")) };
            widgets::quiet(ui, RichText::new(crumb).monospace());
        });
        ui.add_space(4.);
        let Some(entries) = picker.list.show(ui).map(|l| newest(l.as_slice())) else { return };
        let headers = [t!("boot-picker-col-name"), t!("boot-picker-col-size")];
        let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
        // Each folder's columns fit its own names.
        let folder = (picker.volume.clone(), picker.path.clone());
        let clicked = ui.push_id(folder, |ui| kit::table(ui, "boot-fs-picker", &headers, None, entries.len(), None, 260., |r, c, ui| {
            let Some(e) = entries.get(r) else { return };
            match c {
                0 => {
                    if several && !e.is_directory {
                        let mut on = picker.ticked.contains(&format_fs_path(&picker.volume, &picker.path, &e.name));
                        // The click anywhere in the row ticks it.
                        ui.add(egui::Checkbox::without_text(&mut on));
                    }
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(14., 14.), egui::Sense::hover());
                    let icon = if e.is_directory { icons::Icon::Folder } else { icons::Icon::File };
                    icons::paint(ui.painter(), icon, rect.center(), 14., ui.visuals().text_color());
                    ui.label(&e.name);
                }
                _ => {
                    let sz = if e.is_directory { "—".into() } else { e.size.map_or_else(|| "—".into(), |s| kit::bytes(s as f64)) };
                    widgets::quiet(ui, sz);
                }
            }
        })).inner;
        if let Some(e) = clicked.and_then(|r| entries.get(r)) {
            if e.is_directory {
                picker.path.push(e.name.clone());
            } else {
                let path = format_fs_path(&picker.volume, &picker.path, &e.name);
                if !several {
                    picked = Some(vec![path]);
                } else if picker.ticked.contains(&path) {
                    picker.ticked.retain(|p| *p != path);
                } else {
                    picker.ticked.push(path);
                }
            }
        }
        ui.add_space(8.);
        if several {
            let choose = t!("boot-picker-choose", count = picker.ticked.len());
            match widgets::dialog_buttons(ui, &choose, !picker.ticked.is_empty(), false) {
                Some(true) => picked = Some(std::mem::take(&mut picker.ticked)),
                Some(false) => cancelled = true,
                None => {}
            }
            return;
        }
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), style::CONTROL), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(t!("widgets-cancel")).clicked() {
                cancelled = true;
            }
        });
    });
    let target = picker.target;
    if let Some(paths) = picked {
        match (target, &mut st.adding) {
            (PickerTarget::Add, Some(Adding::Files(form))) => form.add(paths),
            (PickerTarget::Add, adding) => {
                let mut form = super::boot_add::Form::default();
                form.add(paths);
                *adding = Some(Adding::Files(form));
            }
            (PickerTarget::Inspector, _) => st.edit.path = paths.into_iter().next().unwrap_or_default(),
        }
        st.picker = None;
    } else if cancelled || !open {
        st.picker = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fs_path_formats_volume_drawer_subfolders_and_file() {
        assert_eq!(format_fs_path("Cyan:Xerox:Xerox", &["Top".into()], "AltoMesaDorado.eb"), "[Cyan]<Top>AltoMesaDorado.eb");
        assert_eq!(format_fs_path("Cyan", &["Cedar6.1".into(), "Top".into()], "DLion.germ"), "[Cyan]<Cedar6.1>Top>DLion.germ");
    }

    #[test]
    fn a_file_with_versions_is_offered_once() {
        let file = |name: &str, version: u32, directory: bool| json!({"name": name, "version": version, "isDirectory": directory});
        let list: Vec<FileEntry> = crate::model::parse("fs.browse", json!([file("a", 1, false), file("a", 2, false), file("b", 1, false), file("a", 1, true)])).unwrap_or_default();
        let shown: Vec<(String, bool)> = newest(&list).into_iter().map(|e| (e.name, e.is_directory)).collect();
        assert_eq!(shown, [("a".into(), false), ("b".into(), false), ("a".into(), true)]);
    }

    #[test]
    fn hardware_distinguishes_xns_and_pup() {
        assert!(!is_xns_hardware("Alto"));
        assert!(!is_xns_hardware("Dolphin"));
        assert!(!is_xns_hardware("Dorado"));
        assert!(is_xns_hardware("DLion"));
        assert!(is_xns_hardware("Dove"));
    }
}
