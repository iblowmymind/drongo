//! A document, a book or a text opened to be read: its pages one under
//! the other, small ones beside them to go by, and printing.

use super::{narrow, paint, Here, Page};
use crate::art::{self, Sent, Shown, Xerox};
use crate::link::{add, Ask};
use crate::model::{Opened, Sides};
use crate::transfers::What;
use drongo_manager::ui::icons::Icon;
use drongo_manager::ui::{frame, kit, style, widgets};
use drongo_manager::xerox_path;
use eframe::egui::{self, Align2, Key, Rect, Sense, Vec2};
use serde_json::{json, Value};

/// What is opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subject {
    pub what: What,
    pub name: String,
    pub file_type: u32,
    pub version: u16,
}

impl Subject {
    fn is_book(&self) -> bool {
        matches!(Xerox::of(self.file_type, false), Xerox::Book | Xerox::SharedBook)
    }

    fn picture(&self) -> art::FileIcon {
        art::FileIcon::of(self.file_type, false)
    }

    fn params(&self) -> Value {
        match &self.what {
            What::File(place) => json!({"place": place}),
            What::Attached { letter, part } => json!({"index": letter, "part": part}),
            What::Printed(id) => json!({"id": id}),
        }
    }
}

/// How large pages are shown.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Zoom {
    /// Of the workstation's own pixels.
    Percent(f32),
    Width,
    Whole,
    /// Two beside each other, as a book lies open.
    Two,
}

const STEPS: [f32; 9] = [25., 50., 75., 100., 125., 150., 200., 300., 400.];

pub struct State {
    subject: Option<Subject>,
    /// The page to go back to.
    pub from: Page,
    opened: Ask<Opened>,
    leaves: Vec<Leaf>,
    zoom: Option<Zoom>,
    /// How far down the first row in view is read: its page, and the part
    /// of its height that is past.
    at: (usize, f32),
    /// Go to `at` in this frame: it was chosen, or the size changed.
    turn: bool,
    drawn: (f32, Vec2),
    current: usize,
    printing: Option<Printing>,
}

impl Default for State {
    fn default() -> State {
        State { subject: None, from: Page::Files, opened: Ask::default(), leaves: Vec::new(), zoom: None, at: (0, 0.), turn: false, drawn: (0., Vec2::ZERO), current: 0, printing: None }
    }
}

/// A page to show.
#[derive(Clone, Debug)]
struct Leaf {
    what: What,
    version: u16,
    /// Counted from 1 in its own document.
    page: usize,
    size: Vec2,
    chapter: usize,
}

impl Leaf {
    fn sent(&self, small: bool) -> Sent {
        match &self.what {
            What::File(place) => Sent::Page { place: place.clone(), version: self.version, page: self.page, small },
            What::Attached { letter, part } => Sent::Attached { letter: *letter, part: *part, page: self.page, small },
            What::Printed(id) => Sent::Printed { id: *id, page: self.page },
        }
    }
}

struct Printing {
    printer: String,
    all: bool,
    first: String,
    last: String,
    copies: String,
    /// Empty is the document's own.
    paper: String,
    sides: Sides,
    sent: Ask<Value>,
}

const STRIP: f32 = 172.;
const THUMB: f32 = 118.;
const ENTRIES: f32 = 236.;
const GAP: f32 = 20.;
/// Between two pages lying open.
const FOLD: f32 = 2.;

impl State {
    fn open(&mut self, here: &mut Here, subject: &Subject) {
        let from = std::mem::replace(&mut self.from, Page::Files);
        // Its pages may have changed since they were last looked at.
        here.gallery.drop_if(|s| matches!((s, &subject.what), (Sent::Page { place, version: 0, .. }, What::File(p)) if place == p));
        *self = State { subject: Some(subject.clone()), from, ..State::default() };
        self.opened.method(here.link, "document.open", subject.params());
    }

    fn leaves(subject: &Subject, opened: &Opened) -> Vec<Leaf> {
        let of = |what: &What, version, chapter, sizes: &[(f32, f32)]| -> Vec<Leaf> {
            sizes.iter().enumerate().map(|(n, (w, h))| Leaf { what: what.clone(), version, page: n + 1, size: egui::vec2(w.max(1.), h.max(1.)), chapter }).collect()
        };
        match (opened, &subject.what) {
            (Opened::Pages { pages, .. }, what) => of(what, subject.version, 0, pages),
            (Opened::Book { book }, What::File(place)) => book.iter().enumerate().flat_map(|(n, c)| of(&What::File(place.child(&c.entry.key)), c.entry.version, n, &c.pages)).collect(),
            (Opened::Book { .. }, What::Attached { .. } | What::Printed(_)) | (Opened::Text { .. }, _) => Vec::new(),
        }
    }

    fn go(&mut self, page: usize) {
        self.at = (page.min(self.leaves.len().saturating_sub(1)), 0.);
        self.current = self.at.0;
        self.turn = true;
    }

    /// The pages that stand beside each other.
    fn rows(&self, zoom: Zoom, book: bool) -> Vec<std::ops::Range<usize>> {
        let n = self.leaves.len();
        if zoom != Zoom::Two {
            return (0..n).map(|i| i..i + 1).collect();
        }
        // A book opens on a right-hand page.
        let first = usize::from(book).min(n);
        let mut rows: Vec<_> = (first > 0).then_some(0..first).into_iter().collect();
        rows.extend((first..n).step_by(2).map(|i| i..(i + 2).min(n)));
        rows
    }
}

pub fn show(ui: &mut egui::Ui, here: &mut Here, st: &mut State, subject: &Subject) {
    if st.subject.as_ref() != Some(subject) {
        st.open(here, subject);
        if here.print {
            st.printing = Some(Printing::new(here));
        }
    }
    if st.opened.poll(here.link) {
        st.leaves = st.opened.ok().map(|o| State::leaves(subject, o)).unwrap_or_default();
    }
    let phone = narrow(ui.ctx());
    if st.zoom.is_none() {
        st.zoom = Some(if phone { Zoom::Width } else { Zoom::Percent(100.) });
    }
    tools(ui, here, st, subject, phone);
    match st.opened.value.clone() {
        None => {
            let room = ui.available_rect_before_wrap();
            ui.painter().rect_filled(room, 0., here.look.desk);
            ui.put(Rect::from_center_size(room.center(), Vec2::splat(32.)), egui::Spinner::new().size(32.));
        }
        Some(Err(p)) => {
            let words = if p.is("damaged") { t!("document-damaged") } else { p.words() };
            cannot(ui, here, subject, &words);
        }
        Some(Ok(Opened::Text { text })) => plain(ui, here, &text),
        Some(Ok(o)) if st.leaves.is_empty() => {
            let empty = matches!(&o, Opened::Book { book } if book.is_empty());
            cannot(ui, here, subject, &if empty { t!("files-empty") } else { t!("problem-unknown-type") });
        }
        Some(Ok(o)) => {
            if !phone {
                match &o {
                    Opened::Book { book } => {
                        let names: Vec<(String, u32, bool)> = book.iter().map(|c| (c.entry.name.clone(), c.entry.file_type, !c.pages.is_empty())).collect();
                        entries(ui, here, st, &names);
                    }
                    Opened::Pages { pages, .. } if pages.len() > 1 => strip(ui, here, st),
                    Opened::Pages { .. } | Opened::Text { .. } => {}
                }
            }
            pages(ui, here, st, subject, phone);
            keys(ui, st);
        }
    }
    dialog(ui.ctx(), here, st, subject);
    status(here, st, subject, phone);
}

fn status(here: &mut Here, st: &State, subject: &Subject, phone: bool) {
    if phone {
        if !st.leaves.is_empty() {
            here.status.push((t!("document-page", page = st.current + 1, count = st.leaves.len()), None));
        }
        return;
    }
    here.status.push(match &subject.what {
        What::File(_) if st.from == Page::Desktop => (t!("page-desktop"), None),
        What::File(place) => {
            let mut up = place.clone();
            up.path.pop();
            (xerox_path::folder(xerox_path::short(&up.volume), &up.path), None)
        }
        What::Attached { .. } => (t!("page-mail"), None),
        What::Printed(_) => (t!("page-print"), None),
    });
    if let (Some(Opened::Book { book }), Some(leaf)) = (st.opened.ok(), st.leaves.get(st.current)) {
        here.status.extend(book.get(leaf.chapter).map(|c| (c.entry.name.clone(), None)));
    }
}

/// What stands instead of pages, with the way to have the file all the
/// same.
fn cannot(ui: &mut egui::Ui, here: &mut Here, subject: &Subject, words: &str) {
    let room = ui.available_rect_before_wrap();
    ui.painter().rect_filled(room, 0., here.look.desk);
    let below = paint::nothing(ui, here.look, paint::Mark::File(subject.picture()), words, room);
    let at = Rect::from_center_size(egui::pos2(room.center().x, below + 28.), egui::vec2(room.width(), 28.));
    ui.scope_builder(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)), |ui| {
        ui.set_max_width(110.);
        if widgets::icon_text_button(ui, Icon::Download, &t!("files-download"), true, false).clicked() {
            download(here, subject);
        }
    });
}

fn download(here: &mut Here, s: &Subject) {
    let form = here.set.form;
    here.transfers.save(&s.name, s.what.clone(), s.is_book(), form);
}

fn tools(ui: &mut egui::Ui, here: &mut Here, st: &mut State, subject: &Subject, phone: bool) {
    let many = st.leaves.len();
    let prints = matches!(st.opened.ok(), Some(Opened::Pages { prints: true, .. }));
    frame::bar(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        if widgets::icon_button(ui, Icon::ArrowLeft, false, &t!("document-back")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) && st.printing.is_none() && !egui::Popup::is_any_open(ui.ctx()) {
            here.go = Some(st.from.clone());
        }
        ui.add_space(4.);
        let (at, _) = ui.allocate_exact_size(Vec2::splat(18.), Sense::hover());
        art::small(ui, subject.picture(), at.center(), 18., ui.visuals().text_color(), here.look.paper);
        let title = widgets::strong(ui, &subject.name);
        frame::right(ui, |ui| {
            if phone {
                if ui.add_enabled_ui(prints, |ui| widgets::icon_button(ui, Icon::Printer, false, &t!("files-print"))).inner.clicked() {
                    st.printing = Some(Printing::new(here));
                }
                if widgets::icon_button(ui, Icon::Download, false, &t!("files-download")).clicked() {
                    download(here, subject);
                }
            } else {
                if ui.add_enabled(prints, egui::Button::new(t!("files-print"))).clicked() {
                    st.printing = Some(Printing::new(here));
                }
                if widgets::icon_text_button(ui, Icon::Download, &t!("files-download"), true, false).clicked() {
                    download(here, subject);
                }
                if many > 0 {
                    frame::separator(ui);
                    zooms(ui, st, many);
                    if many > 1 {
                        frame::separator(ui);
                        turns(ui, st, subject.is_book());
                    }
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(title).truncate()));
        });
    });
}

fn narrow_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(text.to_string()).min_size(Vec2::splat(style::CONTROL))
}

/// Which page, and the ways to the next and the one before; right to left.
fn turns(ui: &mut egui::Ui, st: &mut State, book: bool) {
    let rows = st.rows(st.zoom.unwrap_or(Zoom::Whole), book);
    let row = rows.iter().position(|r| r.contains(&st.current)).unwrap_or(0);
    let next = rows.get(row + 1).map(|r| r.start);
    let r = ui.add_enabled(next.is_some(), narrow_button("›"));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, next.is_some(), t!("document-next")));
    if let Some(to) = next.filter(|_| r.clicked()) {
        st.go(to);
    }
    let before = row.checked_sub(1).and_then(|n| rows.get(n)).map(|r| r.start);
    let r = ui.add_enabled(before.is_some(), narrow_button("‹"));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, before.is_some(), t!("document-before")));
    if let Some(to) = before.filter(|_| r.clicked()) {
        st.go(to);
    }
    let shown = rows.get(row).cloned().unwrap_or(0..1);
    let page = if shown.len() > 1 { format!("{}–{}", shown.start + 1, shown.end) } else { (shown.start + 1).to_string() };
    ui.label(t!("document-page", page = page, count = st.leaves.len()));
}

fn zooms(ui: &mut egui::Ui, st: &mut State, many: usize) {
    let now = (st.drawn.0 * 100.).round();
    let step = |up: bool| if up { STEPS.iter().find(|s| **s > now + 0.5) } else { STEPS.iter().rev().find(|s| **s < now - 0.5) };
    let mut to = None;
    if ui.add_enabled(step(true).is_some(), narrow_button("+")).clicked() {
        to = step(true).copied().map(Zoom::Percent);
    }
    let zoom = st.zoom.unwrap_or(Zoom::Whole);
    let mut all = vec![(Zoom::Width, t!("document-fit-width")), (Zoom::Whole, t!("document-fit-page"))];
    if many > 1 {
        all.push((Zoom::Two, t!("document-two-pages")));
    }
    all.extend(STEPS.map(|p| (Zoom::Percent(p), format!("{p}%"))));
    if let Zoom::Percent(p) = zoom {
        if !STEPS.contains(&p) {
            all.push((zoom, format!("{p:.0}%")));
        }
    }
    let mut picked = zoom;
    if frame::choice(ui, "zoom", 96., &mut picked, &all) {
        to = Some(picked);
    }
    if ui.add_enabled(step(false).is_some(), narrow_button("−")).clicked() {
        to = step(false).copied().map(Zoom::Percent);
    }
    if to.is_some() {
        st.zoom = to;
        st.turn = true;
    }
}

fn keys(ui: &egui::Ui, st: &mut State) {
    if st.printing.is_some() || ui.ctx().memory(|m| m.focused().is_some()) {
        return;
    }
    let last = st.leaves.len().saturating_sub(1);
    let pressed = |k| ui.input(|i| i.key_pressed(k) && i.modifiers.is_none());
    if pressed(Key::ArrowRight) || pressed(Key::PageDown) || pressed(Key::Space) {
        st.go((st.current + 1).min(last));
    } else if pressed(Key::ArrowLeft) || pressed(Key::PageUp) {
        st.go(st.current.saturating_sub(1));
    } else if pressed(Key::Home) {
        st.go(0);
    } else if pressed(Key::End) {
        st.go(last);
    }
}

/// The pages, small, down the left.
fn strip(ui: &mut egui::Ui, here: &mut Here, st: &mut State) {
    let fill = style::chrome_fill(ui.visuals());
    egui::Panel::left("strip").exact_size(STRIP).resizable(false).frame(egui::Frame::new().fill(fill)).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            ui.add_space(14.);
            let mut to = None;
            for (n, leaf) in st.leaves.iter().enumerate() {
                let high = (THUMB * leaf.size.y / leaf.size.x).round();
                let (slot, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), high + 36.), Sense::click());
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, n == st.current, (n + 1).to_string()));
                if n == st.current && st.turn && !ui.is_rect_visible(slot) {
                    ui.scroll_to_rect(slot, None);
                }
                if !ui.is_rect_visible(slot) {
                    continue;
                }
                let page = Rect::from_min_size(egui::pos2(slot.center().x - THUMB / 2., slot.top()), egui::vec2(THUMB, high));
                paint::shadow(ui, page, 0, 1, 5, 89);
                paint::sheet(ui, here.link, here.gallery, &leaf.sent(true), page);
                let on = n == st.current;
                if on {
                    ui.painter().rect_stroke(page, 0., egui::Stroke::new(3.0_f32, style::accent(ui.visuals())), egui::StrokeKind::Outside);
                }
                paint::text(ui, egui::pos2(slot.center().x, page.bottom() + 5.), Align2::CENTER_TOP, &(n + 1).to_string(), style::text_font(style::BODY, on), ui.visuals().text_color(), THUMB);
                if r.clicked() {
                    to = Some(n);
                }
            }
            if let Some(n) = to {
                st.go(n);
            }
        });
    });
}

/// What a book holds, down the left.
fn entries(ui: &mut egui::Ui, here: &mut Here, st: &mut State, names: &[(String, u32, bool)]) {
    let fill = style::page_fill(ui.visuals());
    let now = st.leaves.get(st.current).map(|l| l.chapter);
    egui::Panel::left("entries").exact_size(ENTRIES).resizable(false).frame(egui::Frame::new().fill(fill)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        frame::band(ui, &t!("document-entries"), |ui| {
            frame::right(ui, |ui| widgets::quiet(ui, names.len().to_string()));
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (n, (name, kind, shown)) in names.iter().enumerate() {
                let (row, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 23.), if *shown { Sense::click() } else { Sense::hover() });
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, *shown, now == Some(n), name));
                let v = ui.visuals();
                if now == Some(n) {
                    ui.painter().rect_filled(row, 0., v.selection.bg_fill);
                } else if r.hovered() && *shown {
                    ui.painter().rect_filled(row, 0., v.selection.bg_fill.gamma_multiply(0.35));
                }
                let color = if *shown { v.text_color() } else { style::secondary(v) };
                art::small(ui, art::FileIcon::of(*kind, false), egui::pos2(row.left() + 19., row.center().y), 18., color, here.look.paper);
                paint::text(ui, egui::pos2(row.left() + 35., row.center().y), Align2::LEFT_CENTER, name, style::text_font(style::BODY, false), color, row.width() - 45.);
                if r.clicked() {
                    if let Some(page) = st.leaves.iter().position(|l| l.chapter == n) {
                        st.go(page);
                    }
                }
            }
        });
    });
}

fn pages(ui: &mut egui::Ui, here: &mut Here, st: &mut State, subject: &Subject, phone: bool) {
    let room = ui.available_rect_before_wrap();
    ui.painter().rect_filled(room, 0., here.look.desk);
    let edge = if phone { 8. } else { GAP };
    let zoom = st.zoom.unwrap_or(Zoom::Whole);
    let widest = st.leaves.iter().map(|l| l.size.x).fold(1., f32::max);
    let highest = st.leaves.iter().map(|l| l.size.y).fold(1., f32::max);
    // The bar at the right takes its room.
    let free = room.size() - Vec2::new(2. * edge + if phone { 0. } else { 8. }, 2. * edge);
    let scale = match zoom {
        Zoom::Percent(p) => p / 100.,
        Zoom::Width => free.x / widest,
        Zoom::Whole => (free.x / widest).min(free.y / highest),
        Zoom::Two => (free.x - FOLD) / (2. * widest),
    }
    .clamp(0.1, 8.);
    if st.drawn != (scale, room.size()) {
        st.turn |= st.drawn.0 > 0.;
        st.drawn = (scale, room.size());
    }
    let rows = st.rows(zoom, subject.is_book());
    let mut top = edge;
    let mut placed = Vec::with_capacity(rows.len());
    for r in rows {
        let of = st.leaves.get(r.clone()).unwrap_or_default();
        let high = of.iter().map(|l| l.size.y).fold(0., f32::max) * scale;
        let wide = of.iter().map(|l| l.size.x).sum::<f32>() * scale + if zoom == Zoom::Two { FOLD } else { 0. };
        // The other half of the first opening is the inside of the cover.
        let lone = zoom == Zoom::Two && r.len() == 1;
        placed.push((r, top, high, if lone { 2. * wide - FOLD } else { wide }, lone));
        top += high + edge;
    }
    let all = egui::vec2(placed.iter().map(|p| p.3).fold(0., f32::max) + 2. * edge, top);
    let mut area = egui::ScrollArea::both().id_salt("pages").auto_shrink(false);
    if std::mem::take(&mut st.turn) {
        if let Some((_, y, high, ..)) = placed.iter().find(|p| p.0.contains(&st.at.0)) {
            let past = if st.at.1 > 0. { st.at.1 * high } else { -edge };
            area = area.vertical_scroll_offset((y + past).max(0.)).horizontal_scroll_offset(((all.x - room.width()) / 2.).max(0.));
        }
    }
    area.show_viewport(ui, |ui, view| {
        let size = all.max(view.size());
        let (field, _) = ui.allocate_exact_size(size, Sense::hover());
        for (r, y, high, wide, lone) in &placed {
            if y + high < view.top() || *y > view.bottom() {
                continue;
            }
            let mut x = field.left() + (size.x - wide) / 2.;
            if *lone && r.start == 0 && subject.is_book() {
                x += wide / 2.;
            }
            for leaf in st.leaves.get(r.clone()).unwrap_or_default() {
                // On whole pixels, or the page's own would blur.
                let k = ui.ctx().pixels_per_point();
                let at = egui::pos2((x * k).round() / k, ((field.top() + y) * k).round() / k);
                let page = Rect::from_min_size(at, leaf.size * scale);
                paint::shadow(ui, page, 0, 2, 10, 89);
                if let Shown::None(p) = paint::sheet(ui, here.link, here.gallery, &leaf.sent(false), page) {
                    paint::text(ui, page.center(), Align2::CENTER_CENTER, &p.words(), style::text_font(15., false), egui::Color32::DARK_GRAY, page.width() - 24.);
                }
                x += page.width() + FOLD;
            }
        }
        let read = view.top() + view.height() / 3.;
        if let Some((r, ..)) = placed.iter().take_while(|p| p.1 <= read).last() {
            if !st.turn {
                st.current = if r.contains(&st.current) { st.current } else { r.start };
            }
        }
        if let Some((r, y, high, ..)) = placed.iter().find(|p| p.1 + p.2 > view.top()) {
            st.at = (r.start, ((view.top() - y) / high).max(0.));
        }
    });
    let pinch = ui.input(|i| i.zoom_delta());
    if pinch != 1. && ui.rect_contains_pointer(room) {
        st.zoom = Some(Zoom::Percent((scale * pinch * 100.).clamp(25., 400.)));
        st.turn = true;
    }
}

/// How many lines of a text are laid out together.
const BLOCK: usize = 60;

/// A text, on a sheet.
fn plain(ui: &mut egui::Ui, here: &Here, text: &str) {
    let room = ui.available_rect_before_wrap();
    ui.painter().rect_filled(room, 0., here.look.desk);
    let wide = 680_f32.min(room.width() - 16.);
    let pad = if room.width() < 700. { 18. } else { 48. };
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.add_space(20.);
        ui.vertical_centered(|ui| {
            let sheet = egui::Frame::new().fill(style::page_fill(ui.visuals())).inner_margin(egui::Margin::same(pad as i8)).shadow(eframe::egui::epaint::Shadow { offset: [0, 2], blur: 10, spread: 0, color: egui::Color32::from_black_alpha(76) });
            sheet.show(ui, |ui| {
                ui.set_width(wide - 2. * pad);
                ui.set_min_height(room.height() - 40. - 2. * pad);
                ui.spacing_mut().item_spacing.y = 0.;
                let lines: Vec<&str> = text.split('\n').collect();
                for block in lines.chunks(BLOCK) {
                    let words = egui::RichText::new(block.join("\n")).font(style::text_font(15., false)).line_height(Some(23.));
                    ui.add(egui::Label::new(words).wrap().selectable(true).halign(egui::Align::Min));
                }
            });
        });
        ui.add_space(20.);
    });
}

impl Printing {
    fn new(here: &Here) -> Printing {
        let set = &here.set;
        let printers = here.feeds.printers.ok();
        let known = |name: &String| printers.is_some_and(|l| l.iter().any(|p| p.name == *name));
        let printer = set.printer.clone().filter(known).or_else(|| printers.and_then(|l| l.first()).map(|p| p.name.clone())).unwrap_or_default();
        Printing { printer, all: true, first: "1".into(), last: String::new(), copies: "1".into(), paper: set.paper.clone().unwrap_or_default(), sides: set.sides, sent: Ask::default() }
    }

    /// The call, if what is typed reads.
    fn call(&self, subject: &Subject, pages: usize) -> Option<Value> {
        let number = |t: &str, most: usize| t.trim().parse::<usize>().ok().filter(|n| (1..=most).contains(n));
        let mut call = subject.params();
        add(&mut call, "name", json!(subject.name));
        add(&mut call, "printer", json!(Some(&self.printer).filter(|p| !p.is_empty())?));
        add(&mut call, "copies", json!(number(&self.copies, 999)?));
        add(&mut call, "sides", json!(self.sides));
        if !self.paper.is_empty() {
            add(&mut call, "paper", json!(self.paper));
        }
        if !self.all {
            let (first, last) = (number(&self.first, pages)?, number(&self.last, pages)?);
            if first > last {
                return None;
            }
            add(&mut call, "first", json!(first));
            add(&mut call, "last", json!(last));
        }
        Some(call)
    }
}

pub fn papers(have: &[String]) -> Vec<(String, String)> {
    let named = have.iter().map(|p| (p.clone(), p.replace('x', " × ")));
    std::iter::once((String::new(), t!("document-own-paper"))).chain(named).collect()
}

pub fn sides() -> [(Sides, String); 2] {
    [(Sides::One, t!("document-one-side")), (Sides::Two, t!("document-both-sides"))]
}

fn dialog(ctx: &egui::Context, here: &mut Here, st: &mut State, subject: &Subject) {
    let pages = st.leaves.len();
    if st.opened.value.is_some() && !matches!(st.opened.ok(), Some(Opened::Pages { prints: true, .. })) {
        st.printing = None;
    }
    let Some(p) = &mut st.printing else { return };
    if p.sent.poll(here.link) {
        match p.sent.problem() {
            None => {
                here.feeds.jobs.expire();
                here.go = Some(Page::Print);
                st.printing = None;
                return;
            }
            Some(why) => {
                let words = why.words();
                here.failed(words);
            }
        }
    }
    if pages == 0 {
        return;
    }
    if p.last.is_empty() && p.all {
        p.last = pages.to_string();
    }
    let printers = here.feeds.printers.ok().cloned().unwrap_or_default();
    let mut open = true;
    let mut said = None;
    let call = p.call(subject, pages).filter(|_| !p.sent.waiting());
    let wide = 340_f32.min(ctx.content_rect().width() - 48.);
    widgets::dialog(&t!("document-print-title", name = &subject.name), &mut open).show(ctx, |ui| {
        ui.set_width(wide);
        let field = (wide - 82.).min(250.);
        egui::Grid::new("print").num_columns(2).spacing([12., 8.]).min_row_height(style::CONTROL).show(ui, |ui| {
            let label = |ui: &mut egui::Ui, text: String| {
                ui.scope(|ui| {
                    ui.set_min_width(70.);
                    widgets::quiet(ui, text);
                });
            };
            label(ui, t!("print-printer"));
            let all: Vec<(String, String)> = printers.iter().map(|p| (p.name.clone(), xerox_path::short(&p.name).to_string())).collect();
            frame::choice(ui, "printer", field, &mut p.printer, &all);
            ui.end_row();
            label(ui, t!("print-pages"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut p.all, true, t!("document-all-pages"));
                ui.radio_value(&mut p.all, false, t!("document-from"));
                let a = ui.add(widgets::text_edit(&mut p.first).desired_width(30.));
                widgets::quiet(ui, t!("document-to"));
                let b = ui.add(widgets::text_edit(&mut p.last).desired_width(30.));
                if a.changed() || b.changed() || a.gained_focus() || b.gained_focus() {
                    p.all = false;
                }
            });
            ui.end_row();
            label(ui, t!("print-copies"));
            ui.add(widgets::text_edit(&mut p.copies).desired_width(46.));
            ui.end_row();
            label(ui, t!("document-paper"));
            let have = printers.iter().find(|x| x.name == p.printer).map(|x| x.papers.clone()).unwrap_or_default();
            if !p.paper.is_empty() && !have.contains(&p.paper) {
                p.paper.clear();
            }
            frame::choice(ui, "paper", field, &mut p.paper, &papers(&have));
            ui.end_row();
            label(ui, t!("document-sides"));
            frame::choice(ui, "sides", field, &mut p.sides, &sides());
            ui.end_row();
        });
        ui.add_space(12.);
        said = widgets::dialog_buttons(ui, &t!("document-print-button"), call.is_some(), false);
    });
    let key = |k| ctx.input(|i| i.key_pressed(k));
    if !open || key(Key::Escape) {
        said = Some(false);
    }
    match (said.or_else(|| key(Key::Enter).then_some(true)), call) {
        (Some(true), Some(call)) => p.sent.method(here.link, "document.print", call),
        (Some(false), _) => st.printing = None,
        (Some(true), None) | (None, _) => {}
    }
}

/// A file of the server's, as what is opened.
pub fn file(place: crate::model::Place, e: &crate::model::Entry) -> Subject {
    Subject { what: What::File(place), name: e.name.clone(), file_type: e.file_type, version: e.version }
}

/// The type and the size of something, "Document, 52.0 KB".
pub fn kind(file_type: u32, size: u64) -> String {
    format!("{}, {}", drongo_manager::file_types::name(u64::from(file_type)), kit::bytes(size as f64))
}
