//! The File Manager: one pane or two on the server's volumes, by what the
//! person's access lets them, with the Inspector and what is on its way
//! beside them.

mod inspector;
mod pane;

use super::{narrow, Here};
use crate::art::{FileIcon, Xerox};
use crate::model::{Drawer, Entry, EntryKind, Form, Place, Rights, Service};
use crate::transfers::{Stage, Work};
use crate::ui::paint;
use drongo_manager::host::{self, Pick, Picking};
use drongo_manager::ui::icons::{self, Icon};
use drongo_manager::ui::{frame, kit, style, widgets};
use eframe::egui::{self, Color32, Key, Modifiers, Rect, Sense};
use pane::Pane;
use serde_json::{json, Value};

/// A drawer, folder or file as a pane has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub entry: Entry,
    /// Of a drawer: its owner, its pages and what the person may do.
    pub drawer: Option<(String, u64, Rights)>,
}

impl Item {
    /// The name of its type; a plain folder has none of its own.
    pub fn type_name(&self) -> String {
        if self.is_folder() && self.entry.file_type <= 1 {
            t!("files-folder")
        } else if self.entry.file_type == 4 {
            // A letter from an in basket, which the workstation files as empty.
            t!("files-mail-note")
        } else {
            drongo_manager::file_types::name(u64::from(self.entry.file_type))
        }
    }

    /// The icon it is shown by.
    pub fn picture(&self) -> FileIcon {
        match self.entry.kind {
            EntryKind::Drawer => FileIcon::of(4098, true),
            EntryKind::Folder => FileIcon::of(self.entry.file_type, true),
            EntryKind::File => FileIcon::of(self.entry.file_type, false),
        }
    }

    /// What it is, by its icon.
    pub fn icon(&self) -> Xerox {
        match self.entry.kind {
            EntryKind::Drawer => Xerox::Drawer,
            EntryKind::Folder => Xerox::of(self.entry.file_type, true),
            EntryKind::File => Xerox::of(self.entry.file_type, false),
        }
    }

    /// Whether the person may see what is in it.
    pub fn open(&self) -> bool {
        self.drawer.as_ref().is_none_or(|(_, _, r)| r.may(Rights::READ))
    }

    /// Whether it opens as a list of what is in it, in the pane.
    pub fn is_folder(&self) -> bool {
        match self.entry.kind {
            EntryKind::Drawer => true,
            EntryKind::Folder => !matches!(self.icon(), Xerox::Book | Xerox::SharedBook | Xerox::Cards),
            EntryKind::File => false,
        }
    }
}

impl From<Entry> for Item {
    fn from(entry: Entry) -> Item {
        Item { entry, drawer: None }
    }
}

impl From<Drawer> for Item {
    fn from(d: Drawer) -> Item {
        Item { entry: d.entry, drawer: Some((d.owner, d.pages, d.rights)) }
    }
}

/// What was cut or copied.
struct Clip {
    items: Vec<(String, Place)>,
    cut: bool,
}

/// A question over the page.
enum Dialog {
    Rename { place: Place, name: String, version: u16, asked: bool },
    NewFolder { into: Place, name: String, asked: bool },
    Delete { items: Vec<(String, u16, Place)> },
}

/// What a menu, a button or a key asks for, of the pane it is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Do {
    Open,
    Print,
    Download,
    Upload,
    Cut,
    Copy,
    Paste,
    Rename,
    Delete,
    NewFolder,
    All,
    /// Copy to the other pane's folder.
    Across,
}

pub struct State {
    panes: [Pane; 2],
    /// The pane last used.
    active: usize,
    filter: String,
    inspector: bool,
    activity: bool,
    clip: Option<Clip>,
    dialog: Option<Dialog>,
    /// The picker that is open, and where what is picked goes.
    picking: Option<(Picking, Place)>,
    inspect: inspector::State,
    /// Changes asked for here, answered or not.
    calls: Vec<(crate::link::Ask<Value>, Done)>,
    /// The transfers' count of changes at the last look.
    seen: u64,
}

/// What follows once a change is made.
enum Done {
    Nothing,
    /// The dialog closes, and this name is selected.
    Select(String),
}

impl Default for State {
    fn default() -> State {
        State { panes: Default::default(), active: 0, filter: String::new(), inspector: true, activity: false, clip: None, dialog: None, picking: None, inspect: inspector::State::default(), calls: Vec::new(), seen: 0 }
    }
}

const SIDE: f32 = 290.;

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let phone = narrow(ui.ctx());
    let two = here.set.two_panes && !phone;
    if !two {
        st.active = 0;
    }
    follow(here, st);
    if phone {
        phone_tools(ui, here, st);
    } else {
        tools(ui, here, st, two);
        beside(ui, here, st);
    }
    let room = ui.available_rect_before_wrap();
    let mut asked = None;
    if two {
        let half = (room.width() / 2.).round();
        for n in 0..2 {
            let part = Rect::from_min_size(room.min + egui::vec2(half * n as f32, 0.), egui::vec2(half, room.height()));
            let part = if n == 0 { part.with_max_x(part.right() - 1.) } else { part.with_max_x(room.right()) };
            asked = pane_at(ui, here, st, part, n, true).map(|a| (n, a)).or(asked);
        }
        ui.painter().vline(room.left() + half - 0.5, room.y_range(), style::line(ui.visuals()));
    } else {
        asked = pane_at(ui, here, st, room, 0, false).map(|a| (0, a));
    }
    let asked = asked.or_else(|| keys(ui, st).map(|a| (st.active, a)));
    if let Some((n, what)) = asked {
        st.active = n;
        act(ui.ctx(), here, st, what);
    }
    dropped(ui, here, st, two);
    dialogs(ui.ctx(), here, st);
    status(here, st);
}

/// Take answers, and list again what has changed.
fn follow(here: &mut Here, st: &mut State) {
    let mut stale = st.seen != here.transfers.changes;
    st.seen = here.transfers.changes;
    let mut calls = std::mem::take(&mut st.calls);
    calls.retain_mut(|(ask, done)| {
        if !ask.poll(here.link) {
            return true;
        }
        stale = true;
        match (ask.problem(), &done) {
            (Some(p), _) => {
                let words = p.words();
                here.failed(words);
                if let Some(Dialog::Rename { asked, .. } | Dialog::NewFolder { asked, .. }) = &mut st.dialog {
                    *asked = false;
                }
            }
            (None, Done::Select(name)) => {
                st.dialog = None;
                if let Some(p) = st.panes.get_mut(st.active) {
                    p.select_when_listed(name.clone());
                }
            }
            (None, Done::Nothing) => {}
        }
        false
    });
    st.calls.extend(calls);
    if stale {
        st.panes.iter_mut().for_each(Pane::expire);
    }
    if let Some((picking, into)) = &mut st.picking {
        if let Some(paths) = picking.take() {
            for p in paths {
                here.transfers.add(kit::file_name(&p), Work::Upload { from: p, into: into.clone() });
            }
            st.picking = None;
        }
    }
}

fn tools(ui: &mut egui::Ui, here: &mut Here, st: &mut State, two: bool) {
    frame::bar(ui, |ui| {
        if two {
            ui.spacing_mut().item_spacing.x = 2.;
            let (may_add, some) = st.panes.get(st.active).map_or((false, false), |p| (p.may_add(), p.any_selected()));
            let up = ui.add_enabled_ui(may_add, |ui| widgets::icon_text_button(ui, Icon::Upload, &t!("files-upload"), false, false)).inner.clicked();
            let down = ui.add_enabled_ui(some, |ui| widgets::icon_text_button(ui, Icon::Download, &t!("files-download"), false, false)).inner.clicked();
            if up || down {
                act(ui.ctx(), here, st, if up { Do::Upload } else { Do::Download });
            }
            frame::separator(ui);
            ui.spacing_mut().item_spacing.x = 6.;
        }
        ui.label(t!("files-download-as"));
        frame::choice(ui, "form", 150., &mut here.set.form, &forms());
        frame::right(ui, |ui| {
            if widgets::icon_button(ui, Icon::Info, st.inspector, &t!("files-inspector")).clicked() {
                st.inspector = !st.inspector;
            }
            if widgets::icon_button(ui, Icon::Activity, st.activity, &t!("files-activity")).clicked() {
                st.activity = !st.activity;
            }
            ui.add_space(4.);
            kit::filter(ui, &mut st.filter, &t!("files-filter"), 200.);
        });
    });
}

pub fn forms() -> [(Form, String); 2] {
    [(Form::Pcfa, t!("form-pcfa")), (Form::Raw, t!("form-raw"))]
}

fn phone_tools(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let mut what = None;
    frame::bar(ui, |ui| {
        let Some(p) = st.panes.first() else { return };
        ui.spacing_mut().item_spacing.x = 4.;
        for (icon, name, may, asks) in [(Icon::Upload, t!("files-upload"), p.may_add(), Do::Upload), (Icon::Download, t!("files-download"), p.any_selected(), Do::Download)] {
            if ui.add_enabled_ui(may, |ui| widgets::icon_text_button(ui, icon, &name, false, false)).inner.clicked() {
                what = Some(asks);
            }
        }
        frame::right(ui, |ui| {
            kit::filter(ui, &mut st.filter, &t!("files-filter"), (ui.available_width() - 40.).max(60.));
        });
    });
    if let Some(w) = what {
        act(ui.ctx(), here, st, w);
    }
}

/// The Inspector and the Activity, right of the panes.
fn beside(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    // What failed is not missed.
    if here.transfers.busy() && !st.activity && here.transfers.failures() > 0 {
        st.activity = true;
    }
    if !st.inspector && !st.activity {
        return;
    }
    egui::Panel::right("beside").exact_size(SIDE).resizable(false).frame(egui::Frame::new().fill(style::page_fill(ui.visuals()))).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        if st.inspector {
            let room = ui.available_rect_before_wrap();
            let part = if st.activity { room.with_max_y(room.top() + (room.height() * 0.5).round()) } else { room };
            let mut top = ui.new_child(egui::UiBuilder::new().id_salt("inspector").max_rect(part));
            top.set_clip_rect(part.intersect(ui.clip_rect()));
            frame::band(&mut top, &t!("files-inspector"), |_| {});
            egui::ScrollArea::vertical().id_salt("inspector").auto_shrink(false).show(&mut top, |ui| {
                let chosen = st.panes.get(st.active).map(Pane::chosen).unwrap_or_default();
                let into = st.panes.get(st.active).and_then(|p| p.place.clone());
                match inspector::show(ui, here, &mut st.inspect, into.as_ref(), &chosen) {
                    Some(inspector::Did::Open) => act(ui.ctx(), here, st, Do::Open),
                    Some(inspector::Did::Print) => act(ui.ctx(), here, st, Do::Print),
                    Some(inspector::Did::Changed(name)) => {
                        st.panes.iter_mut().for_each(Pane::expire);
                        if let Some(p) = st.panes.get_mut(st.active) {
                            p.select_when_listed(name);
                        }
                    }
                    None => {}
                }
            });
            ui.advance_cursor_after_rect(part);
        }
        if st.activity {
            if st.inspector {
                let y = ui.cursor().top();
                ui.painter().hline(ui.max_rect().x_range(), y, style::line(ui.visuals()));
                ui.add_space(1.);
            }
            activity(ui, here);
        }
    });
}

fn activity(ui: &mut egui::Ui, here: &mut Here) {
    frame::band(ui, &t!("files-activity"), |ui| {
        frame::right(ui, |ui| {
            if ui.add_enabled(here.transfers.jobs.iter().any(|j| matches!(j.stage, Stage::Done(_) | Stage::Failed(_))), egui::Button::new(t!("files-clear"))).clicked() {
                here.transfers.clear();
            }
        });
    });
    egui::ScrollArea::vertical().id_salt("activity").auto_shrink(false).show(ui, |ui| {
        let (second, wide) = (style::secondary(ui.visuals()), ui.available_width());
        for j in here.transfers.jobs.iter().rev() {
            let v = ui.visuals();
            let (icon, color, said) = match &j.stage {
                Stage::Waiting => (Icon::Clock, second, t!("files-waiting")),
                Stage::Running { size: 0, .. } => (Icon::Clock, v.text_color(), t!("files-under-way")),
                Stage::Running { done, size } => (Icon::Clock, v.text_color(), t!("files-so-far", done = kit::bytes(*done as f64), size = kit::bytes(*size as f64))),
                Stage::Done(said) => (Icon::Check, style::ok(v), said.clone()),
                Stage::Failed(why) => (Icon::Cross, style::error(v), why.clone()),
            };
            egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 12, top: 7, bottom: 7 }).show(ui, |ui| {
                ui.set_width(wide - 24.);
                ui.horizontal_top(|ui| {
                    let (at, _) = ui.allocate_exact_size(egui::vec2(13., 19.), Sense::hover());
                    icons::paint(ui.painter(), icon, at.center(), 13., color);
                    ui.vertical(|ui| {
                        ui.add(egui::Label::new(j.title()).wrap());
                        if let Stage::Running { done, size } = j.stage {
                            if size > 0 {
                                let (bar, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 11.), Sense::hover());
                                paint::progress(ui, bar.shrink2(egui::vec2(0., 3.5)), done as f32 / size as f32);
                            }
                        }
                        widgets::caption(ui, &said);
                    });
                });
            });
            let y = ui.cursor().top();
            ui.painter().hline(ui.max_rect().left() + 12.0..=ui.max_rect().right() - 12.0, y, style::hairline(ui.visuals()));
        }
    });
}

fn pane_at(ui: &mut egui::Ui, here: &mut Here, st: &mut State, rect: Rect, n: usize, two: bool) -> Option<Do> {
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("pane", n)).max_rect(rect));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing.y = 0.;
    let clip = st.clip.is_some();
    let across = two && st.panes.get(1 - n).is_some_and(Pane::may_add);
    let cut: Vec<Place> = st.clip.iter().filter(|c| c.cut).flat_map(|c| c.items.iter().map(|(_, p)| p.clone())).collect();
    let more = pane::Around { n, two, across, clip, prints: here.has(Service::Print), filter: &st.filter, cut: &cut };
    let asked = st.panes.get_mut(n).and_then(|p| p.show(&mut child, here, &more));
    if ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(rect) && st.dialog.is_none() {
        st.active = n;
    }
    asked
}

/// The keys the page itself hears.
fn keys(ui: &egui::Ui, st: &mut State) -> Option<Do> {
    if st.dialog.is_some() || ui.ctx().memory(|m| m.focused().is_some()) || egui::Popup::is_any_open(ui.ctx()) {
        return None;
    }
    let pane = st.panes.get_mut(st.active)?;
    let pressed = |k: Key| ui.input(|i| i.key_pressed(k) && i.modifiers == Modifiers::NONE);
    let up = pressed(Key::Backspace) || ui.input(|i| i.modifiers.command_only() && i.key_pressed(Key::ArrowUp));
    if up {
        pane.up();
        return None;
    }
    // The system's own keys for these come as events of their own.
    let came = |is: fn(&egui::Event) -> bool| ui.input(|i| i.events.iter().any(is));
    let copy = came(|e| matches!(e, egui::Event::Copy)).then_some(Do::Copy);
    copy.or_else(|| came(|e| matches!(e, egui::Event::Cut)).then_some(Do::Cut))
        .or_else(|| came(|e| matches!(e, egui::Event::Paste(_))).then_some(Do::Paste))
        .or_else(|| pressed(Key::Enter).then_some(Do::Open))
        .or_else(|| (pressed(Key::Delete)).then_some(Do::Delete))
        .or_else(|| pressed(Key::F2).then_some(Do::Rename))
        .or_else(|| ui.input(|i| i.modifiers.command_only() && i.key_pressed(Key::A)).then_some(Do::All))
}

fn act(ctx: &egui::Context, here: &mut Here, st: &mut State, what: Do) {
    let other = st.panes.get(1 - st.active).and_then(|p| p.place.clone());
    let Some(pane) = st.panes.get_mut(st.active) else { return };
    let Some(place) = pane.place.clone() else { return };
    let chosen = pane.chosen();
    let in_drawer = !place.path.is_empty();
    let places = || chosen.iter().map(|i| (i.entry.name.clone(), place.child(&i.entry.key)));
    match what {
        Do::Open => {
            let [one] = chosen.as_slice() else { return };
            let to = place.child(&one.entry.key);
            if one.is_folder() {
                pane.go(to);
            } else {
                here.open(to, &one.entry);
            }
        }
        Do::Print => {
            if let [one] = chosen.as_slice() {
                here.print = true;
                here.open(place.child(&one.entry.key), &one.entry);
            }
        }
        Do::Download => {
            for i in chosen.iter().filter(|i| i.open()) {
                here.transfers.download(&place, &i.entry, here.set.form);
            }
            if !narrow(ctx) {
                st.activity = true;
            }
        }
        Do::Upload => {
            if in_drawer && st.picking.is_none() {
                st.picking = Some((host::pick(&t!("files-upload"), Pick::Files), place));
            }
        }
        Do::Cut | Do::Copy => {
            if in_drawer && !chosen.is_empty() {
                st.clip = Some(Clip { items: places().collect(), cut: what == Do::Cut });
            }
        }
        Do::Paste => {
            let Some(clip) = st.clip.as_ref().filter(|_| in_drawer) else { return };
            for (name, from) in &clip.items {
                let (from, into) = (from.clone(), place.clone());
                here.transfers.add(name.clone(), if clip.cut { Work::Move { from, into } } else { Work::Copy { from, into } });
            }
            if clip.cut {
                st.clip = None;
            }
        }
        Do::Across => {
            let Some(into) = other else { return };
            for (name, from) in places() {
                here.transfers.add(name, Work::Copy { from, into: into.clone() });
            }
            st.activity = true;
        }
        Do::Rename => {
            if let ([one], true) = (chosen.as_slice(), in_drawer) {
                st.dialog = Some(Dialog::Rename { place: place.child(&one.entry.key), name: one.entry.name.clone(), version: one.entry.version, asked: false });
            }
        }
        Do::Delete => {
            if in_drawer && !chosen.is_empty() {
                st.dialog = Some(Dialog::Delete { items: chosen.iter().map(|i| (i.entry.name.clone(), i.entry.version, place.child(&i.entry.key))).collect() });
            }
        }
        Do::NewFolder => {
            if in_drawer {
                st.dialog = Some(Dialog::NewFolder { into: place, name: String::new(), asked: false });
            }
        }
        Do::All => pane.select_all(&st.filter),
    }
}

/// Files dropped from another program go into the pane under them.
fn dropped(ui: &egui::Ui, here: &mut Here, st: &mut State, two: bool) {
    let ctx = ui.ctx();
    let count = if two { 2 } else { 1 };
    let at = host::dragged_at(ctx).or_else(|| ctx.input(|i| i.pointer.latest_pos()));
    let over = st.panes.iter().take(count).position(|p| at.is_some_and(|at| p.rect.contains(at))).unwrap_or(st.active);
    let Some(pane) = st.panes.get(over) else { return };
    let may = pane.may_add();
    if may && ctx.input(|i| !i.raw.hovered_files.is_empty()) {
        ui.painter().rect_stroke(pane.body, 0., egui::Stroke::new(2.0_f32, style::accent(ui.visuals())), egui::StrokeKind::Inside);
        ctx.request_repaint();
    }
    let drop = host::take_dropped(ctx);
    if drop.paths.is_empty() && drop.unread.is_empty() {
        return;
    }
    let Some(into) = pane.place.clone().filter(|_| may) else {
        here.failed(t!("problem-not-allowed"));
        return;
    };
    for p in drop.paths {
        here.transfers.add(kit::file_name(&p), Work::Upload { from: p, into: into.clone() });
    }
    for (name, why) in drop.unread {
        here.transfers.failed(name, why);
    }
    st.active = over;
    st.activity = true;
}

fn dialogs(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let mut calls = Vec::new();
    let mut close = false;
    let mut ask = |here: &mut Here, method, params: Value, done| {
        let mut a = crate::link::Ask::default();
        a.method(here.link, method, params);
        calls.push((a, done));
    };
    match &mut st.dialog {
        None => return,
        Some(Dialog::Rename { place, name, version, asked }) => match naming(ctx, &t!("files-rename-title"), &t!("files-rename"), name, *asked) {
            Some(true) => {
                *asked = true;
                ask(here, "files.change", json!({"place": place, "name": name.trim(), "version": version}), Done::Select(name.trim().to_string()));
            }
            Some(false) => close = true,
            None => {}
        },
        Some(Dialog::NewFolder { into, name, asked }) => match naming(ctx, &t!("files-new-folder-title"), &t!("files-create"), name, *asked) {
            Some(true) => {
                *asked = true;
                ask(here, "files.addFolder", json!({"place": into, "name": name.trim()}), Done::Select(name.trim().to_string()));
            }
            Some(false) => close = true,
            None => {}
        },
        Some(Dialog::Delete { items }) => {
            let words = match items.as_slice() {
                [(name, version, _)] => t!("files-delete-one", name = name, version = version.to_string()),
                many => t!("files-delete-many", count = many.len()),
            };
            match question(ctx, &t!("files-delete-title"), &words, &t!("files-delete"), true) {
                Some(true) => {
                    for (_, _, place) in items {
                        ask(here, "files.delete", json!({"place": place}), Done::Nothing);
                    }
                    close = true;
                }
                Some(false) => close = true,
                None => {}
            }
        }
    }
    st.calls.extend(calls);
    if close {
        st.dialog = None;
    }
}

/// "1,933 pages".
pub(super) fn pages(count: u64) -> String {
    t!("files-pages", count = count, shown = kit::count(count as f64))
}

/// A question with two answers; Escape is no, Enter yes.
pub fn question(ctx: &egui::Context, title: &str, words: &str, yes: &str, destroys: bool) -> Option<bool> {
    let mut open = true;
    let mut said = None;
    widgets::dialog(title, &mut open).show(ctx, |ui| {
        ui.set_width(340_f32.min(ctx.content_rect().width() - 48.));
        ui.add(egui::Label::new(words).wrap());
        ui.add_space(12.);
        said = widgets::dialog_buttons(ui, yes, true, destroys);
    });
    let key = |k| ctx.input(|i| i.key_pressed(k));
    said.or_else(|| (!open || key(Key::Escape)).then_some(false)).or_else(|| key(Key::Enter).then_some(true))
}

fn naming(ctx: &egui::Context, title: &str, yes: &str, name: &mut String, asked: bool) -> Option<bool> {
    let mut open = true;
    let mut said = None;
    let ready = !name.trim().is_empty() && !asked;
    widgets::dialog(title, &mut open).show(ctx, |ui| {
        ui.set_width(340_f32.min(ctx.content_rect().width() - 48.));
        let id = ui.scope_id().with("name");
        let r = ui.add(widgets::text_edit(name).id(id).char_limit(100).desired_width(f32::INFINITY));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, t!("files-name")));
        if !r.has_focus() && !asked {
            r.request_focus();
        }
        ui.add_space(12.);
        said = widgets::dialog_buttons(ui, yes, ready, false);
    });
    let key = |k| ctx.input(|i| i.key_pressed(k));
    said.or_else(|| (!open || key(Key::Escape)).then_some(false)).or_else(|| (ready && key(Key::Enter)).then_some(true))
}

fn status(here: &mut Here, st: &State) {
    if let Some(words) = st.panes.get(st.active).and_then(|p| p.count(&st.filter)) {
        here.status.push((words, None));
    }
    let failed = here.transfers.failures();
    if failed > 0 {
        here.status.push((t!("files-failed", count = failed), Some(style::DESTRUCTIVE)));
    }
}

/// What the middle of a pane says instead of a list.
fn calm(ui: &mut egui::Ui, words: &str) {
    let color: Color32 = style::secondary(ui.visuals());
    let room = ui.available_rect_before_wrap();
    paint::text(ui, room.center() - egui::vec2(0., 12.), egui::Align2::CENTER_CENTER, words, style::text_font(15., false), color, room.width() - 24.);
}

