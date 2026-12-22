//! The Boot Service: File Service boot mappings (`[Volume]<Drawer>File`)
//! mapped to machine hardware, kind (Microcode, Germ, Boot), and boot file
//! number (48-bit XNS or 16-bit Pup octal).

use super::super::kit::{self, Fetch, Here, Sort};
use super::super::grid::{Col, Grid};
use super::super::{frame, icons, style, widgets};
use crate::model::{BootEntry, BootFiles, BootRequest, BootResult, FileEntry};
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

/// Which mappings are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum StateFilter {
    #[default]
    All,
    Ready,
    Missing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Mappings,
    Requests,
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
    Profile(Box<super::boot_profile::Form>),
}

#[derive(Default)]
pub struct State {
    files: Fetch<BootFiles>,
    tab: Tab,
    sort: Sort,
    filter: String,
    machine: String,
    state: StateFilter,
    request_sort: Option<Sort>,
    request_filter: String,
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

/// A mapping: its number, and whether that is an XNS or a Pup one.
type Key = (u64, bool);

fn key(e: &BootEntry) -> Key {
    (e.number, e.xns)
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    super::services::title(ui, here, "BS", &t!("boot-title"), |_, _| {});
    st.files.keep_fresh(here.conn, "boot.files", json!({}), Duration::from_secs(10));
    if st.reread && here.settled() {
        st.reread = false;
        st.files.request(here.conn, "boot.files", json!({}));
    }
    frame::tabs(ui, &[frame::Tab::new(Tab::Mappings, t!("boot-tab-mappings")), frame::Tab::new(Tab::Requests, t!("boot-tab-requests"))], &mut st.tab);
    let mapped = st.files.ok().map(|f| f.profile.clone());
    if let Some(all) = &mapped {
        let missing = all.iter().filter(|e| !e.here).count();
        here.status.push(t!("boot-status", count = all.len(), missing = missing));
    }
    match (st.tab, &mapped) {
        (Tab::Requests, _) => requests_tab(ui, here, st),
        (Tab::Mappings, Some(all)) => mappings_tab(ui, here, st, all),
        (Tab::Mappings, None) => drop(st.files.show(ui)),
    }
    add_dialog(ui.ctx(), here, st, &mapped.unwrap_or_default());
    fs_picker_dialog(ui.ctx(), here, st);
}

/// The newest request for a mapping's number.
fn last_request<'a>(requests: &'a [BootRequest], e: &BootEntry) -> Option<&'a BootRequest> {
    requests.iter().filter(|r| (r.number, r.xns) == key(e)).max_by_key(|r| r.last)
}

fn mappings_tab(ui: &mut egui::Ui, here: &mut Here, st: &mut State, all: &[BootEntry]) {
    let requests = here.snap.boot_requests.clone().unwrap_or_default();
    let mut rows: Vec<&BootEntry> = all
        .iter()
        .filter(|e| st.machine.is_empty() || e.hardware.eq_ignore_ascii_case(&st.machine))
        .filter(|e| match st.state {
            StateFilter::All => true,
            StateFilter::Ready => e.here,
            StateFilter::Missing => !e.here,
        })
        .filter(|e| kit::matches(&st.filter, &format!("{} {}", number_text(e), e.name)))
        .collect();
    // Alike ones by number, so what is missing comes first in order.
    rows.sort_by_key(|e| (!e.xns, e.number));
    let asked = |e: &BootEntry| last_request(&requests, e);
    st.sort.apply(&mut rows, |e, c| match c {
        0 => kit::SortKey::Number(f64::from(u8::from(e.here))),
        1 => kit::SortKey::Number(e.number as f64),
        2 => kit::SortKey::Number(rank(HARDWARE, &e.hardware) * 10. + rank(KINDS, &e.kind)),
        3 => kit::SortKey::Number(rank(KINDS, &e.kind)),
        4 => kit::text_key(&e.name),
        5 => kit::SortKey::Number(e.size.map_or(-1., |s| s as f64)),
        6 => kit::SortKey::Number(asked(e).map_or(0., |r| r.last as f64)),
        _ => kit::text_key(&asked(e).map(BootRequest::who).unwrap_or_default()),
    });
    let chosen = st.entry.and_then(|k| all.iter().find(|e| key(e) == k)).cloned();
    // Another mapping chosen, or this one changed on the server.
    let now = chosen.as_ref().map(MappingForm::from_entry);
    if st.edit_of != now {
        st.edit = now.clone().unwrap_or_default();
        st.edit_of = now;
    }
    let mut add = None;
    frame::bar(ui, |ui| {
        add = add_menu(ui, here);
        ui.add_enabled_ui(chosen.is_some(), |ui| {
            if here.button(ui, "boot.number.delete", &t!("boot-remove-button")) {
                if let Some(e) = &chosen {
                    remove(here, st, e);
                }
            }
        });
        frame::separator(ui);
        if ui.button(t!("boot-copy-csv")).clicked() {
            let lines: Vec<Vec<String>> = rows.iter().map(|e| vec![number_text(e), e.hardware.clone(), kind_label(&e.kind), e.name.clone(), e.size.map(|s| s.to_string()).unwrap_or_default()]).collect();
            let headers = [t!("boot-col-number"), t!("boot-col-machine"), t!("boot-col-type"), t!("boot-col-file"), t!("boot-col-size")];
            let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
            ui.ctx().copy_text(kit::csv(&headers, &lines));
        }
        frame::right(ui, |ui| {
            let states = [(StateFilter::All, t!("boot-all-states")), (StateFilter::Ready, t!("boot-state-ready")), (StateFilter::Missing, t!("boot-state-missing"))];
            frame::choice(ui, "boot-state", 90., &mut st.state, &states);
            frame::choice(ui, "boot-machine", 110., &mut st.machine, &machines());
            kit::filter(ui, &mut st.filter, &t!("boot-filter-hint"), 180.);
        });
    });
    match add {
        // The files are chosen first; the dialog shows once some are.
        Some(Add::Files) => open_fs_picker(here, st, PickerTarget::Add),
        Some(Add::Preset) => st.adding = Some(Adding::Preset(Box::default())),
        Some(Add::Profile) => st.adding = Some(Adding::Profile(Box::default())),
        None => {}
    }
    if let Some(e) = &chosen {
        frame::pane(ui, frame::At::Bottom, "boot-mapping", 210., |ui| mapping_pane(ui, here, st, e, &requests));
    }
    let columns = [
        Col::new(t!("boot-col-state"), 90.),
        Col::new(t!("boot-col-number"), 130.),
        Col::new(t!("boot-col-machine"), 100.),
        Col::new(t!("boot-col-type"), 90.),
        Col::rest(t!("boot-col-file")),
        Col::new(t!("boot-col-size"), 80.).right(),
        Col::new(t!("boot-col-last"), 100.),
        Col::new(t!("boot-col-by"), 180.),
    ];
    let selected = rows.iter().position(|e| Some(key(e)) == st.entry);
    let clicked = Grid::new("boot-mappings", &columns).sort(&mut st.sort).selected(selected).show(ui, rows.len(), |r, c, ui| {
        let Some(e) = rows.get(r) else { return };
        match c {
            0 => state_cell(ui, e.here),
            1 => drop(ui.label(widgets::strong(ui, number_text(e)))),
            2 => drop(ui.label(&e.hardware)),
            3 => drop(ui.label(kind_label(&e.kind))),
            4 => drop(ui.label(&e.name)),
            5 => drop(ui.label(e.size.map(|s| kit::bytes(s as f64)).unwrap_or_default())),
            6 => drop(ui.label(asked(e).map(|r| kit::when(r.last)).unwrap_or_default())),
            _ => drop(ui.label(asked(e).map(BootRequest::who).unwrap_or_default())),
        }
    });
    if let Some(e) = clicked.row.and_then(|r| rows.get(r)) {
        st.entry = Some(key(e));
    }
}

/// The machines to choose from, every one first.
fn machines() -> Vec<(String, String)> {
    let mut all = vec![(String::new(), t!("boot-all-machines"))];
    all.extend(HARDWARE.iter().map(|h| ((*h).to_string(), (*h).to_string())));
    all
}

fn state_cell(ui: &mut egui::Ui, ready: bool) {
    if ready {
        widgets::quiet(ui, t!("boot-state-ready"));
    } else {
        let color = style::error(ui.visuals());
        kit::lamp(ui, Some(color));
        ui.label(widgets::strong(ui, t!("boot-state-missing")).color(color));
    }
}

fn result_cell(ui: &mut egui::Ui, r: &BootRequest) {
    match r.result {
        BootResult::Sent => drop(ui.label(r.result.text())),
        BootResult::NoMapping | BootResult::FileMissing | BootResult::ServiceOff | BootResult::Failed => drop(ui.label(widgets::strong(ui, r.result.text()).color(style::error(ui.visuals())))),
    }
}

fn request_number(r: &BootRequest) -> String {
    if r.xns { kit::boot_number(r.number) } else { format!("{:o}B", r.number) }
}

fn requests_tab(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let Some(all) = here.snap.boot_requests.clone() else {
        frame::padded(ui, |ui| kit::unavailable(ui, kit::Subject::BootRequests, here.allowed("boot.requests")));
        return;
    };
    frame::bar(ui, |ui| frame::right(ui, |ui| kit::filter(ui, &mut st.request_filter, &t!("boot-request-filter"), 220.)));
    let file = |r: &BootRequest| r.file.clone().unwrap_or_default();
    let mut rows: Vec<&BootRequest> = all.iter().filter(|r| kit::matches(&st.request_filter, &format!("{} {} {}", request_number(r), r.who(), file(r)))).collect();
    // The newest first until a heading is clicked.
    let mut sort = st.request_sort.unwrap_or(Sort { column: 0, descending: true });
    sort.apply(&mut rows, |r, c| match c {
        0 => kit::SortKey::Number(r.last as f64),
        1 => kit::text_key(&r.who()),
        2 => kit::SortKey::Number(r.number as f64),
        3 => kit::text_key(&file(r)),
        4 => kit::text_key(&r.result.text()),
        _ => kit::SortKey::Number(r.count as f64),
    });
    let columns = [
        Col::new(t!("boot-col-time"), 150.),
        Col::new(t!("boot-col-from"), 220.),
        Col::new(t!("boot-col-number"), 200.),
        Col::rest(t!("boot-col-file")),
        Col::new(t!("boot-col-result"), 130.),
        Col::new(t!("boot-col-count"), 60.).right(),
    ];
    let clicked = Grid::new("boot-requests", &columns).sort(&mut sort).show(ui, rows.len(), |r, c, ui| {
        let Some(r) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(kit::stamp(r.last))),
            1 => drop(ui.label(widgets::strong(ui, r.who()))),
            2 => drop(ui.label(request_number(r))),
            3 => drop(ui.label(file(r))),
            4 => result_cell(ui, r),
            _ => drop(ui.label(kit::count(r.count as f64))),
        }
    });
    if clicked.heading.is_some() {
        st.request_sort = Some(sort);
    }
    // To the mapping of the number asked for.
    if let Some(r) = clicked.row.filter(|_| clicked.double).and_then(|r| rows.get(r)) {
        st.entry = Some((r.number, r.xns));
        st.tab = Tab::Mappings;
    }
}

/// What Add Mapping's menu offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Add {
    Files,
    Preset,
    Profile,
}

fn add_menu(ui: &mut egui::Ui, here: &Here) -> Option<Add> {
    let why = kit::why_not(here.allowed("boot.numbers.add"));
    let r = frame::menu_button(ui, why.is_none(), &t!("boot-add-mapping"));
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
        if widgets::menu_item(ui, t!("boot-add-profile"), here.may("boot.profile.add")).clicked() {
            chosen = Some(Add::Profile);
        }
    });
    chosen
}

fn remove(here: &mut Here, st: &mut State, e: &BootEntry) {
    let what = t!("boot-entry-name", machine = e.hardware.as_str(), kind = kind_label(&e.kind), number = number_text(e));
    here.confirm(
        &t!("boot-remove-entry-title"),
        t!("boot-remove-entry-text", entry = what.as_str()),
        &t!("boot-remove-button"),
        true,
        t!("boot-removed-entry", entry = what.as_str()),
        vec![("boot.number.delete", json!({"number": e.number, "xns": e.xns}))],
    );
    st.reread = true;
}

/// The chosen mapping to change, beside the requests for its number.
fn mapping_pane(ui: &mut egui::Ui, here: &mut Here, st: &mut State, e: &BootEntry, requests: &[BootRequest]) {
    let may = here.may("boot.number.set");
    let changed = st.edit != MappingForm::from_entry(e);
    let ready = st.edit.ready().filter(|_| may && changed);
    let title = t!("boot-pane-title", number = number_text(e), machine = e.hardware.as_str());
    match frame::band(ui, &title, |ui| frame::revert_save(ui, changed, ready.is_some())) {
        Some(frame::Edited::Revert) => st.edit = MappingForm::from_entry(e),
        Some(frame::Edited::Save) => {
            if let Some(number) = ready {
                let mut params = st.edit.params(number);
                if let Some(p) = params.as_object_mut() {
                    p.insert("replaces".into(), json!({"number": e.number, "xns": e.xns}));
                }
                here.change(t!("boot-mapped-file", file = st.edit.path.trim()), "boot.number.set", params);
                st.entry = Some((number, is_xns_hardware(&st.edit.hardware)));
                st.edit_of = None;
                st.reread = true;
            }
        }
        None => {}
    }
    let half = ui.available_width() * 0.5;
    frame::pane(ui, frame::At::Left, "boot-mapping-form", half, |ui| {
        egui::ScrollArea::vertical().id_salt("boot-form").auto_shrink([false, false]).show(ui, |ui| {
            frame::padded(ui, |ui| {
                ui.add_enabled_ui(may, |ui| {
                    if mapping_form(ui, &mut st.edit) {
                        open_fs_picker(here, st, PickerTarget::Inspector);
                    }
                });
                st.edit.warnings(ui);
            });
        });
    });
    let mut rows: Vec<&BootRequest> = requests.iter().filter(|r| (r.number, r.xns) == key(e)).collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.last));
    let columns = [Col::new(t!("boot-col-request"), 150.), Col::rest(t!("boot-col-from")), Col::new(t!("boot-col-result"), 120.)];
    Grid::new("boot-mapping-requests", &columns).show(ui, rows.len(), |r, c, ui| {
        let Some(r) = rows.get(r) else { return };
        match c {
            0 => drop(ui.label(kit::stamp(r.last))),
            1 => drop(ui.label(r.who())),
            _ => result_cell(ui, r),
        }
    });
}

/// A mapping's fields; true when a file is to be chosen from the File
/// Service.
fn mapping_form(ui: &mut egui::Ui, f: &mut MappingForm) -> bool {
    let mut browse = false;
    widgets::form(ui, "boot-mapping-form", |ui| {
        widgets::row(ui, &t!("boot-col-machine"), |ui| {
            let all: Vec<(String, String)> = HARDWARE.iter().map(|h| ((*h).to_string(), (*h).to_string())).collect();
            frame::choice(ui, "boot-edit-hw", 150., &mut f.hardware, &all);
        });
        widgets::row(ui, &t!("boot-col-type"), |ui| {
            let all: Vec<(String, String)> = KINDS.iter().map(|k| ((*k).to_string(), kind_label(k))).collect();
            frame::choice(ui, "boot-edit-kind", 150., &mut f.kind, &all);
        });
        widgets::row(ui, &t!("boot-col-number"), |ui| ui.add(widgets::text_edit(&mut f.number).desired_width(150.)));
        widgets::row(ui, &t!("boot-col-file"), |ui| {
            let w = (ui.available_width() - 90.).max(100.);
            ui.add(widgets::text_edit(&mut f.path).desired_width(w));
            browse = ui.button(t!("boot-browse-fs")).clicked();
        });
    });
    browse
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
        Adding::Profile(_) => t!("boot-add-profile-title"),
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
            Adding::Profile(form) => {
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
            Adding::Profile(form) => {
                if let Some((name, params)) = form.ready() {
                    here.change(t!("boot-preset-added", preset = name), "boot.profile.add", params);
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
