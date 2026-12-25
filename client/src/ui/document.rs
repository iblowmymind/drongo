//! A document, a book or a text opened to be read: its pages one under
//! the other, small ones beside them to go by, and printing.

use super::{narrow, paint, Here, Page};
use crate::art::{self, Gallery, Sent, Shown, Xerox};
use crate::link::{add, Ask, Link};
use crate::model::{Opened, Service, Sides};
use crate::transfers::What;
use drongo_manager::ui::icons::Icon;
use drongo_manager::model::Texts;
use drongo_manager::ui::viewer::text::Said;
use drongo_manager::ui::viewer::{Kind, Plain, Sheets, Viewer};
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
}

/// How a call names it.
fn params(what: &What) -> Value {
    match what {
        What::File(place) => json!({"place": place}),
        What::Attached { letter, part } => json!({"index": letter, "part": part}),
        What::Printed(id) => json!({"id": id}),
    }
}

pub struct State {
    subject: Option<Subject>,
    /// The page to go back to.
    pub from: Page,
    opened: Ask<Opened>,
    leaves: Vec<Leaf>,
    viewer: Viewer,
    /// The text of the pages from the one asked for on.
    texts: Ask<Texts>,
    /// What is shown if it is a plain text.
    plain: Option<Plain>,
    printing: Option<Printing>,
}

impl Default for State {
    fn default() -> State {
        State { subject: None, from: Page::Files, opened: Ask::default(), leaves: Vec::new(), viewer: Viewer::new(Kind::Pages, []), texts: Ask::default(), plain: None, printing: None }
    }
}

/// A page to show.
#[derive(Clone, Debug)]
struct Leaf {
    what: What,
    version: u16,
    /// Counted from 1 in its own document.
    page: usize,
    size: (f32, f32),
    chapter: usize,
}

impl Leaf {
    fn sent(&self, small: bool) -> Sent {
        match &self.what {
            What::File(place) => Sent::Page { place: place.clone(), version: self.version, page: self.page, small },
            What::Attached { letter, part } => Sent::Attached { letter: *letter, part: *part, page: self.page, small },
            What::Printed(id) => Sent::Printed { id: *id, page: self.page, fine: false },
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

impl State {
    fn open(&mut self, here: &mut Here, subject: &Subject) {
        let from = std::mem::replace(&mut self.from, Page::Files);
        // Its pages may have changed since they were last looked at.
        here.gallery.drop_if(|s| matches!((s, &subject.what), (Sent::Page { place, version: 0, .. }, What::File(p)) if place == p));
        *self = State { subject: Some(subject.clone()), from, ..State::default() };
        self.opened.method(here.link, "document.open", params(&subject.what));
    }

    fn leaves(subject: &Subject, opened: &Opened) -> Vec<Leaf> {
        let of = |what: &What, version, chapter, sizes: &[(f32, f32)]| -> Vec<Leaf> {
            sizes.iter().enumerate().map(|(n, size)| Leaf { what: what.clone(), version, page: n + 1, size: *size, chapter }).collect()
        };
        match (opened, &subject.what) {
            (Opened::Picture { picture }, what) => of(what, subject.version, 0, &[*picture]),
            (Opened::Pages { pages, .. }, what) => of(what, subject.version, 0, pages),
            (Opened::Book { book }, What::File(place)) => book.iter().enumerate().flat_map(|(n, c)| of(&What::File(place.child(&c.entry.key)), c.entry.version, n, &c.pages)).collect(),
            (Opened::Book { .. }, What::Attached { .. } | What::Printed(_)) | (Opened::Text { .. }, _) => Vec::new(),
        }
    }
}

/// The server's pictures of the pages.
struct Fetched<'a> {
    link: &'a mut Link,
    gallery: &'a mut Gallery,
    leaves: &'a [Leaf],
    texts: &'a mut Ask<Texts>,
}

impl Sheets for Fetched<'_> {
    fn sheet(&mut self, ui: &egui::Ui, n: usize, small: bool, rect: Rect) -> Option<String> {
        match paint::sheet(ui, self.link, self.gallery, &self.leaves.get(n)?.sent(small), rect) {
            Shown::None(p) => Some(p.words()),
            Shown::Waiting | Shown::Here { .. } => None,
        }
    }

    fn text(&mut self, n: usize) -> Said {
        let Some(leaf) = self.leaves.get(n) else { return Said::Never };
        self.texts.poll(self.link);
        // The documents of a book are asked one after the other.
        let left = self.leaves.iter().skip(n).take_while(|l| l.chapter == leaf.chapter).count();
        match self.texts.value.take() {
            Some(Ok(t)) if !t.texts.is_empty() => Said::Pages(t.texts.into_iter().take(left).collect()),
            Some(_) => Said::Pages(vec![Vec::new(); left]),
            None => {
                if !self.texts.waiting() {
                    let mut call = params(&leaf.what);
                    add(&mut call, "page", json!(leaf.page));
                    self.texts.method(self.link, "document.text", call);
                }
                Said::Waiting
            }
        }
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
        st.plain = if let Some(Opened::Text { text }) = st.opened.ok() { Some(Plain::new(text.clone())) } else { None };
        let sizes = st.leaves.iter().map(|l| l.size);
        st.viewer = match st.opened.ok() {
            Some(Opened::Book { .. }) => Viewer::book(sizes),
            Some(Opened::Picture { .. }) => Viewer::new(Kind::Picture, sizes),
            Some(Opened::Pages { .. } | Opened::Text { .. }) | None => Viewer::new(Kind::Pages, sizes),
        };
    }
    let phone = narrow(ui.ctx());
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
        Some(Ok(Opened::Text { .. })) => {
            if let Some(plain) = &mut st.plain {
                plain.show(ui);
            }
        }
        Some(Ok(o)) if st.leaves.is_empty() => {
            let empty = matches!(&o, Opened::Book { book } if book.is_empty());
            cannot(ui, here, subject, &if empty { t!("files-empty") } else { t!("problem-unknown-type") });
        }
        Some(Ok(o)) => {
            let book = if let Opened::Book { book } = &o { Some(book) } else { None };
            if let Some(book) = book.filter(|_| !phone) {
                let names: Vec<(String, u32, bool)> = book.iter().map(|c| (c.entry.name.clone(), c.entry.file_type, !c.pages.is_empty())).collect();
                entries(ui, here, st, &names);
            }
            st.viewer.show(ui, &mut Fetched { link: here.link, gallery: here.gallery, leaves: &st.leaves, texts: &mut st.texts }, !phone && book.is_none());
            if st.printing.is_none() {
                st.viewer.keys(ui);
            }
        }
    }
    dialog(ui.ctx(), here, st, subject);
    status(here, st, subject, phone);
}

fn status(here: &mut Here, st: &State, subject: &Subject, phone: bool) {
    if phone {
        if !st.leaves.is_empty() {
            here.status.push((t!("viewer-page", page = st.viewer.current() + 1, count = st.leaves.len()), None));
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
    if let (Some(Opened::Book { book }), Some(leaf)) = (st.opened.ok(), st.leaves.get(st.viewer.current())) {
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
    let finding = st.viewer.is_finding() || st.plain.as_ref().is_some_and(Plain::is_finding);
    let prints = matches!(st.opened.ok(), Some(Opened::Pages { prints: true, .. }));
    frame::bar(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        if widgets::icon_button(ui, Icon::ArrowLeft, false, &t!("document-back")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) && st.printing.is_none() && !finding && !egui::Popup::is_any_open(ui.ctx()) {
            here.go = Some(st.from.clone());
        }
        ui.add_space(4.);
        let (at, _) = ui.allocate_exact_size(Vec2::splat(18.), Sense::hover());
        art::small(ui, subject.picture(), at.center(), 18., ui.visuals().text_color(), here.look.paper);
        let title = widgets::strong(ui, &subject.name);
        frame::right(ui, |ui| {
            if phone {
                if here.has(Service::Print) && ui.add_enabled_ui(prints, |ui| widgets::icon_button(ui, Icon::Printer, false, &t!("files-print"))).inner.clicked() {
                    st.printing = Some(Printing::new(here));
                }
                if widgets::icon_button(ui, Icon::Download, false, &t!("files-download")).clicked() {
                    download(here, subject);
                }
                if many > 0 {
                    st.viewer.finds(ui);
                }
            } else {
                if here.has(Service::Print) && ui.add_enabled(prints, egui::Button::new(t!("files-print"))).clicked() {
                    st.printing = Some(Printing::new(here));
                }
                if widgets::icon_text_button(ui, Icon::Download, &t!("files-download"), true, false).clicked() {
                    download(here, subject);
                }
                if many > 0 {
                    frame::separator(ui);
                    st.viewer.controls(ui);
                }
            }
            if let Some(plain) = &mut st.plain {
                plain.finds(ui);
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(title).truncate()));
        });
    });
}

const ENTRIES: f32 = 236.;

/// What a book holds, down the left.
fn entries(ui: &mut egui::Ui, here: &mut Here, st: &mut State, names: &[(String, u32, bool)]) {
    let fill = style::page_fill(ui.visuals());
    let now = st.leaves.get(st.viewer.current()).map(|l| l.chapter);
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
                        st.viewer.go(page);
                    }
                }
            }
        });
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
        let mut call = params(&subject.what);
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
    if !here.has(Service::Print) || st.opened.value.is_some() && !matches!(st.opened.ok(), Some(Opened::Pages { prints: true, .. })) {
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
