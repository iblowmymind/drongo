//! The Inspector: a page of what is selected, and its facts, to read or
//! to change.

use super::pane::access;
use super::Item;
use crate::art::{self, Sent, Shown};
use crate::link::Ask;
use crate::model::{Details, Entry, EntryKind, Place, Rights, Service};
use crate::ui::{paint, Here};
use drongo_manager::file_types;
use drongo_manager::ui::{kit, style, widgets};
use eframe::egui::{self, Rect, Sense, Vec2};
use serde_json::{json, Value};

#[derive(Default)]
pub struct State {
    /// What is shown, and its details.
    of: Option<(Place, Entry)>,
    details: Ask<Details>,
    form: Form,
    was: Form,
    saving: Ask<Entry>,
}

/// What can be changed, as it is typed.
#[derive(Clone, Default, PartialEq)]
struct Form {
    name: String,
    version: String,
    file_type: String,
    created: String,
}

impl Form {
    fn of(d: &Details) -> Form {
        let e = &d.entry;
        Form { name: e.name.clone(), version: e.version.to_string(), file_type: file_types::name(u64::from(e.file_type)), created: kit::stamp(d.created) }
    }

    /// What differs from `was`; None if something typed does not read.
    fn changes(&self, was: &Form) -> Option<serde_json::Map<String, Value>> {
        let mut m = serde_json::Map::new();
        if self.name.trim() != was.name {
            m.insert("name".into(), json!(Some(self.name.trim()).filter(|n| !n.is_empty())?));
        }
        if self.version != was.version {
            m.insert("version".into(), json!(self.version.trim().parse::<u16>().ok().filter(|v| (1..=65534).contains(v))?));
        }
        if self.file_type != was.file_type {
            let text = self.file_type.trim();
            m.insert("type".into(), json!(text.parse::<u32>().ok().map(u64::from).or_else(|| file_types::by_name(text))?));
        }
        if self.created != was.created {
            m.insert("created".into(), json!(kit::parse_stamp(&self.created).filter(|t| *t >= 0)?));
        }
        Some(m)
    }
}

pub enum Did {
    Open,
    Print,
    /// It has this name now.
    Changed(String),
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State, into: Option<&Place>, chosen: &[Item]) -> Option<Did> {
    let mut did = None;
    if st.saving.poll(here.link) {
        match st.saving.value.take() {
            Some(Ok(e)) => {
                did = Some(Did::Changed(e.name));
                st.of = None;
            }
            Some(Err(p)) => here.failed(p.words()),
            None => {}
        }
    }
    let (Some(into), [one]) = (into, chosen) else {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| match chosen {
            [] => {
                widgets::quiet(ui, t!("files-no-selection"));
            }
            many => {
                ui.label(widgets::strong(ui, t!("files-many", count = many.len())));
                ui.add_space(4.);
                let size: u64 = many.iter().map(|i| i.entry.size).sum();
                facts(ui, &[(t!("files-size"), kit::bytes(size as f64))]);
            }
        });
        return did;
    };
    let place = into.child(&one.entry.key);
    let now = Some((place.clone(), one.entry.clone()));
    if st.of != now {
        st.of = now;
        st.details = Ask::default();
        st.details.method(here.link, "files.details", json!({"place": place}));
        (st.form, st.was) = (Form::default(), Form::default());
    }
    if st.details.poll(here.link) {
        if let Some(d) = st.details.ok() {
            st.was = Form::of(d);
            st.form = st.was.clone();
        }
    }
    picture(ui, here, one, &place);
    egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.;
        ui.horizontal(|ui| {
            let (at, _) = ui.allocate_exact_size(Vec2::splat(18.), Sense::hover());
            art::small(ui, one.picture(), at.center(), 18., ui.visuals().text_color(), here.look.paper);
            ui.add(egui::Label::new(widgets::strong(ui, &one.entry.name)).wrap());
        });
        if let Some((owner, pages, rights)) = &one.drawer {
            facts(ui, &[(t!("files-size"), super::pages(*pages)), (t!("files-owner"), owner.clone()), (t!("files-access"), access(*rights))]);
        }
        if let Some(d) = st.details.ok().cloned() {
            did = did.take().or(known(ui, here, st, one, &d, &place));
        }
        ui.horizontal(|ui| {
            if ui.button(t!("files-open")).clicked() {
                did = Some(Did::Open);
            }
            if !one.is_folder() && here.has(Service::Print) && ui.button(t!("files-print")).clicked() {
                did = Some(Did::Print);
            }
        });
    });
    did
}

fn known(ui: &mut egui::Ui, here: &mut Here, st: &mut State, one: &Item, d: &Details, place: &Place) -> Option<Did> {
    let mut rows = Vec::new();
    if one.drawer.is_none() {
        if d.rights.may(Rights::WRITE) {
            egui::Grid::new("form").num_columns(2).spacing([8., 4.]).show(ui, |ui| {
                for (label, text) in [(t!("files-name"), &mut st.form.name), (t!("files-version-long"), &mut st.form.version), (t!("files-type"), &mut st.form.file_type), (t!("files-created"), &mut st.form.created)] {
                    let l = ui.scope(|ui| {
                        ui.set_min_width(60.);
                        widgets::quiet(ui, label)
                    });
                    ui.add(widgets::text_edit(text).desired_width(f32::INFINITY)).labelled_by(l.inner.id);
                    ui.end_row();
                }
            });
            let changes = st.form.changes(&st.was);
            let changed = st.form != st.was;
            ui.horizontal(|ui| {
                let ready = changes.as_ref().is_some_and(|c| !c.is_empty()) && !st.saving.waiting();
                if ui.add_enabled(ready, egui::Button::new(t!("files-save"))).clicked() {
                    let mut call = changes.unwrap_or_default();
                    call.insert("place".into(), json!(place));
                    st.saving.method(here.link, "files.change", Value::Object(call));
                }
                if ui.add_enabled(changed, egui::Button::new(t!("files-revert"))).clicked() {
                    st.form = st.was.clone();
                }
            });
        } else {
            rows.extend([(t!("files-version-long"), d.entry.version.to_string()), (t!("files-type"), Item::from(d.entry.clone()).type_name()), (t!("files-created"), moment(d.created))]);
        }
        if one.entry.kind == EntryKind::File {
            rows.push((t!("files-size"), kit::bytes(d.entry.size as f64)));
        }
    }
    rows.push((t!("files-modified"), moment(d.entry.modified)));
    for (label, by) in [(t!("files-created-by"), &d.created_by), (t!("files-modified-by"), &d.modified_by)] {
        rows.extend(by.clone().map(|b| (label, b)));
    }
    if let Some(at) = d.read {
        rows.push((t!("files-read"), d.read_by.as_ref().map_or_else(|| moment(at), |by| t!("files-read-by", when = moment(at), who = by))));
    }
    facts(ui, &rows);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        widgets::quiet(ui, t!("files-where"));
        let mut up = place.clone();
        up.path.pop();
        ui.add(egui::Label::new(drongo_manager::xerox_path::folder(drongo_manager::xerox_path::short(&up.volume), &up.path)).wrap());
    });
    None
}

fn moment(t: i64) -> String {
    kit::stamp(t).chars().take(16).collect()
}

/// Names and values under each other.
pub fn facts(ui: &mut egui::Ui, rows: &[(String, String)]) {
    let wide = ui.available_width();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8., 5.);
        for (name, value) in rows {
            ui.horizontal_top(|ui| {
                ui.allocate_ui(egui::vec2(80., 19.), |ui| {
                    ui.set_min_width(80.);
                    widgets::quiet(ui, name);
                });
                ui.allocate_ui(egui::vec2(wide - 88., 19.), |ui| ui.add(egui::Label::new(value).wrap().selectable(true)));
            });
        }
    });
}

/// Its first page, or its icon.
fn picture(ui: &mut egui::Ui, here: &mut Here, one: &Item, place: &Place) {
    let (band, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 173.), Sense::hover());
    ui.painter().rect_filled(band, 0., here.look.desk);
    ui.painter().hline(band.x_range(), band.bottom() - 0.5, style::line(ui.visuals()));
    if !one.is_folder() {
        let which = Sent::Page { place: place.clone(), version: one.entry.version, page: 1, small: true };
        match here.gallery.get(here.link, &which) {
            Shown::Here { texture, .. } => {
                let size = texture.size_vec2();
                let k = (118. / size.x).min(153. / size.y);
                let page = Rect::from_center_size(band.center(), size * k);
                paint::shadow(ui, page, 0, 1, 5, 89);
                paint::image(ui, &texture, page);
                return;
            }
            Shown::Waiting => return,
            Shown::None(_) => {}
        }
    }
    art::xerox(ui, here.look, one.picture(), &one.entry.name, Rect::from_center_size(band.center(), Vec2::splat(120.)), art::State::Resting);
}
