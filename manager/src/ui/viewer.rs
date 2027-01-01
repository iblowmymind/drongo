//! The reader of documents and pictures, one for everything that shows them:
//! pages one under the other at any size, small ones beside them to go by,
//! and plain text over the whole width.
//!
//! Where the pages come from is the caller's: [`Sheets`] draws one when it
//! is asked to, and says what is on it if it knows, which makes its text
//! one to find, select and copy.  Only the pages in view are asked for; the
//! text of all of them comes meanwhile.

use super::kit::Fetch;
use super::{frame, icons::Icon, paint, picture, style, widgets};
use crate::fleet::Connection;
use crate::model::{Picture, Texts};
use eframe::egui::{self, Align2, Key, Rect, Sense, Vec2};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
pub use plain::Plain;
use text::{Said, Text};

mod plain;
pub mod text;

/// Where the pages come from.
pub trait Sheets {
    /// Draw page `n`, from 0, at `rect`, or its `small` picture; white until
    /// it is here.  Why there is none, if so.
    fn sheet(&mut self, ui: &egui::Ui, n: usize, small: bool, rect: Rect) -> Option<String>;

    /// What is on the pages from `n` on, as many as have come.
    fn text(&mut self, _n: usize) -> Said {
        Said::Never
    }
}

/// Which picture of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Detail {
    Small,
    Page,
    /// Every dot of a printer's, for a page shown large.
    Fine,
}

/// Whether a picture has too few pixels to be sharp at `rect`.
pub fn is_coarse(ui: &egui::Ui, texture: &egui::TextureHandle, rect: Rect) -> bool {
    rect.width() * ui.ctx().pixels_per_point() > texture.size_vec2().x + 1.
}

/// The method and its parameters that ask a server for a picture of a page,
/// counted from 0; None if there is none of this detail.
pub type Asks<'a> = &'a dyn Fn(usize, Detail) -> Option<(&'static str, Value)>;

/// A page's picture or why there is none, once either is here.
type Drawn = Option<Result<egui::TextureHandle, String>>;

/// The pictures of pages a server draws, kept while there is room.
#[derive(Default)]
pub struct Served {
    all: HashMap<(usize, Detail), One>,
    frame: u64,
}

struct One {
    asked: Fetch<Picture>,
    /// The picture, or why there is none.
    shown: Drawn,
    /// The frame it was last shown in.
    used: u64,
}

impl One {
    fn pixels(&self) -> usize {
        self.shown.as_ref().and_then(|s| s.as_ref().ok()).map_or(0, |t| t.size().iter().product())
    }
}

impl Served {
    /// The pages for this frame.
    pub fn by<'a>(&'a mut self, ctx: &egui::Context, conn: &'a mut Connection, call: Asks<'a>) -> ServedNow<'a> {
        self.frame += 1;
        for ((n, detail), one) in &mut self.all {
            if one.asked.poll(conn) {
                one.shown = one.asked.value.take().map(|answer| {
                    let image = crate::base64::decode(&answer?.png).and_then(|b| picture::pixels(&b)).ok_or_else(|| t!("viewer-unreadable"))?;
                    // One that has no finer picture is the workstation's own pixels.
                    let own = *detail == Detail::Page && call(*n, Detail::Fine).is_none();
                    Ok(picture::texture(ctx, "page", if own { picture::doubled(image) } else { image }))
                });
            }
        }
        if let Some(oldest) = picture::spent(self.all.values().map(|one| (one.used, one.pixels())), self.frame) {
            self.all.retain(|_, one| one.used > oldest);
        }
        ServedNow { served: self, conn, call }
    }
}

pub struct ServedNow<'a> {
    served: &'a mut Served,
    pub conn: &'a mut Connection,
    call: Asks<'a>,
}

impl ServedNow<'_> {
    /// The picture, or why there is none, asked for if it is not here.
    /// The small ones leave room for the page being read.
    fn picture(&mut self, n: usize, detail: Detail, small: bool) -> Drawn {
        let Served { all, frame } = &mut *self.served;
        if let Some(one) = all.get_mut(&(n, detail)) {
            one.used = *frame;
            return one.shown.clone();
        }
        let (method, params) = (self.call)(n, detail)?;
        let most = if small { picture::AT_ONCE / 2 } else { picture::AT_ONCE };
        if all.values().filter(|one| one.asked.loading()).count() < most {
            let mut asked = Fetch::default();
            asked.request(self.conn, method, params);
            all.insert((n, detail), One { asked, shown: None, used: *frame });
        }
        None
    }
}

impl Sheets for ServedNow<'_> {
    fn sheet(&mut self, ui: &egui::Ui, n: usize, small: bool, rect: Rect) -> Option<String> {
        ui.painter().rect_filled(rect, 0., egui::Color32::WHITE);
        let detail = if small && (self.call)(n, Detail::Small).is_some() { Detail::Small } else { Detail::Page };
        match self.picture(n, detail, small)? {
            Ok(texture) => {
                let finer = is_coarse(ui, &texture, rect).then(|| self.picture(n, Detail::Fine, small)).flatten();
                paint::contain(ui, finer.and_then(Result::ok).as_ref().unwrap_or(&texture), rect);
                None
            }
            Err(why) => Some(why),
        }
    }
}

/// Pages a server draws, with the text it has of them.
pub struct Worded<'a> {
    pub pages: ServedNow<'a>,
    pub texts: &'a mut Fetch<Texts>,
    /// The method and its parameters that ask for the text from a page on,
    /// counted from 0; None if there is none.
    pub call: &'a dyn Fn(usize) -> Option<(&'static str, Value)>,
}

impl Sheets for Worded<'_> {
    fn sheet(&mut self, ui: &egui::Ui, n: usize, small: bool, rect: Rect) -> Option<String> {
        self.pages.sheet(ui, n, small, rect)
    }

    fn text(&mut self, n: usize) -> Said {
        let Some((method, params)) = (self.call)(n) else { return Said::Never };
        self.texts.poll(self.pages.conn);
        let answer = self.texts.value.take();
        if answer.is_none() && !self.texts.loading() {
            self.texts.request(self.pages.conn, method, params);
        }
        Said::from(answer)
    }
}

/// What the pages are, which says how large they are at first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Of a document, at their own size.
    Pages,
    /// A picture, whole.
    Picture,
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

pub struct Viewer {
    sizes: Vec<Vec2>,
    kind: Kind,
    book: bool,
    zoom: Option<Zoom>,
    /// How far down the first row in view is read: its page, and the part
    /// of its height that is past.
    at: (usize, f32),
    /// Go to `at` in this frame: it was chosen, or the size changed.
    turn: bool,
    drawn: (f32, Vec2),
    current: usize,
    /// The part of all the pages in view.
    view: Rect,
    text: Text,
}

const STRIP: f32 = 172.;
const THUMB: f32 = 118.;
const GAP: f32 = 20.;
/// Between two pages lying open.
const FOLD: f32 = 2.;

impl Viewer {
    /// Of pages with these widths and heights, in points.
    pub fn new(kind: Kind, sizes: impl IntoIterator<Item = (f32, f32)>) -> Viewer {
        let sizes = sizes.into_iter().map(|(w, h)| egui::vec2(w.max(1.), h.max(1.))).collect();
        Viewer { sizes, kind, book: false, zoom: None, at: (0, 0.), turn: false, drawn: (0., Vec2::ZERO), current: 0, view: Rect::NOTHING, text: Text::default() }
    }

    /// The same, open at page `page`.
    pub fn at(kind: Kind, sizes: impl IntoIterator<Item = (f32, f32)>, page: usize) -> Viewer {
        let mut viewer = Viewer::new(kind, sizes);
        viewer.go(page);
        viewer
    }

    /// Of a book, whose first page is a right-hand one.
    pub fn book(sizes: impl IntoIterator<Item = (f32, f32)>) -> Viewer {
        Viewer { book: true, ..Viewer::new(Kind::Pages, sizes) }
    }

    pub fn count(&self) -> usize {
        self.sizes.len()
    }

    /// The page being read, from 0.
    pub fn current(&self) -> usize {
        self.current
    }

    pub fn go(&mut self, page: usize) {
        self.at = (page.min(self.sizes.len().saturating_sub(1)), 0.);
        self.current = self.at.0;
        self.turn = true;
    }

    /// The pages that stand beside each other.
    fn rows(&self, zoom: Zoom) -> Vec<std::ops::Range<usize>> {
        let n = self.sizes.len();
        if zoom != Zoom::Two {
            return (0..n).map(|i| i..i + 1).collect();
        }
        // A book opens on a right-hand page.
        let first = usize::from(self.book).min(n);
        let mut rows: Vec<_> = (first > 0).then_some(0..first).into_iter().collect();
        rows.extend((first..n).step_by(2).map(|i| i..(i + 2).min(n)));
        rows
    }

    /// The sizes and the turning of pages, for a bar; right to left.
    pub fn controls(&mut self, ui: &mut egui::Ui) {
        self.zooms(ui);
        if self.sizes.len() > 1 {
            frame::separator(ui);
            self.turns(ui);
        }
        self.text.button(ui);
    }

    /// The button that opens the find field, where there is no room for the
    /// other controls.
    pub fn finds(&mut self, ui: &mut egui::Ui) {
        self.text.button(ui);
    }

    /// Whether the find field is open, which Escape closes first.
    pub fn is_finding(&self) -> bool {
        self.text.is_finding()
    }

    /// The pages, in all the room there is, with the small ones at their
    /// left if they are to be there.
    pub fn show(&mut self, ui: &mut egui::Ui, sheets: &mut dyn Sheets, small: bool) {
        if self.kind == Kind::Pages {
            self.text.take(ui.ctx(), sheets, self.sizes.len());
        }
        self.text.bar(ui, self.current, self.sizes.len());
        self.current = self.text.goes().unwrap_or(self.current);
        if !small || self.sizes.len() < 2 {
            self.pages(ui, sheets);
            return;
        }
        let moved = self.turn || self.text.goes().is_some();
        let (strip, pages) = ui.available_rect_before_wrap().split_left_right_at_x(ui.available_rect_before_wrap().left() + STRIP);
        // The pages first: what is drawn first is asked for first.
        ui.scope_builder(egui::UiBuilder::new().max_rect(pages), |ui| self.pages(ui, sheets));
        ui.scope_builder(egui::UiBuilder::new().max_rect(strip), |ui| self.strip(ui, sheets, moved));
    }

    /// Which page, and the ways to the next and the one before; right to left.
    fn turns(&mut self, ui: &mut egui::Ui) {
        let rows = self.rows(self.zoom.unwrap_or(Zoom::Whole));
        let row = rows.iter().position(|r| r.contains(&self.current)).unwrap_or(0);
        let next = rows.get(row + 1).map(|r| r.start);
        let r = ui.add_enabled(next.is_some(), narrow_button("›"));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, next.is_some(), t!("viewer-next")));
        if let Some(to) = next.filter(|_| r.clicked()) {
            self.go(to);
        }
        let before = row.checked_sub(1).and_then(|n| rows.get(n)).map(|r| r.start);
        let r = ui.add_enabled(before.is_some(), narrow_button("‹"));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, before.is_some(), t!("viewer-before")));
        if let Some(to) = before.filter(|_| r.clicked()) {
            self.go(to);
        }
        let shown = rows.get(row).cloned().unwrap_or(0..1);
        let page = if shown.len() > 1 { format!("{}–{}", shown.start + 1, shown.end) } else { (shown.start + 1).to_string() };
        ui.label(t!("viewer-page", page = page, count = self.sizes.len()));
    }

    fn zooms(&mut self, ui: &mut egui::Ui) {
        let now = (self.drawn.0 * 100.).round();
        let step = |up: bool| if up { STEPS.iter().find(|s| **s > now + 0.5) } else { STEPS.iter().rev().find(|s| **s < now - 0.5) };
        let mut to = None;
        if ui.add_enabled(step(true).is_some(), narrow_button("+")).clicked() {
            to = step(true).copied().map(Zoom::Percent);
        }
        let zoom = self.zoom.unwrap_or(Zoom::Whole);
        let mut all = vec![(Zoom::Width, t!("viewer-fit-width")), (Zoom::Whole, t!("viewer-fit-page"))];
        if self.sizes.len() > 1 {
            all.push((Zoom::Two, t!("viewer-two-pages")));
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
            self.zoom = to;
            self.turn = true;
        }
    }

    /// Turn the pages by the keys pressed, or copy and find.
    pub fn keys(&mut self, ui: &egui::Ui) {
        self.text.keys(ui);
        if ui.ctx().memory(|m| m.focused().is_some()) {
            return;
        }
        let last = self.sizes.len().saturating_sub(1);
        let pressed = |k| ui.input(|i| i.key_pressed(k) && i.modifiers.is_none());
        if pressed(Key::ArrowRight) || pressed(Key::PageDown) || pressed(Key::Space) {
            self.go((self.current + 1).min(last));
        } else if pressed(Key::ArrowLeft) || pressed(Key::PageUp) {
            self.go(self.current.saturating_sub(1));
        } else if pressed(Key::Home) {
            self.go(0);
        } else if pressed(Key::End) {
            self.go(last);
        }
    }

    /// The pages, small, down the left; the one being read comes in view
    /// when it was `moved` to.
    fn strip(&mut self, ui: &mut egui::Ui, sheets: &mut dyn Sheets, moved: bool) {
        let fill = style::chrome_fill(ui.visuals());
        let room = ui.max_rect();
        ui.painter().rect_filled(room, 0., fill);
        ui.painter().vline(room.right() - 0.5, room.y_range(), style::line(ui.visuals()));
        egui::ScrollArea::vertical().id_salt("strip").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            ui.add_space(14.);
            let mut to = None;
            for (n, size) in self.sizes.iter().enumerate() {
                let high = (THUMB * size.y / size.x).round();
                let (slot, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), high + 36.), Sense::click());
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, n == self.current, (n + 1).to_string()));
                if n == self.current && moved && !ui.is_rect_visible(slot) {
                    ui.scroll_to_rect(slot, None);
                }
                if !ui.is_rect_visible(slot) {
                    continue;
                }
                let page = Rect::from_min_size(egui::pos2(slot.center().x - THUMB / 2., slot.top()), egui::vec2(THUMB, high));
                paint::shadow(ui, page, 0, 1, 5, 89);
                sheets.sheet(ui, n, true, page);
                let on = n == self.current;
                if on {
                    ui.painter().rect_stroke(page, 0., egui::Stroke::new(3.0_f32, style::accent(ui.visuals())), egui::StrokeKind::Outside);
                }
                paint::text(ui, egui::pos2(slot.center().x, page.bottom() + 5.), Align2::CENTER_TOP, &(n + 1).to_string(), style::text_font(style::BODY, on), ui.visuals().text_color(), THUMB);
                if r.clicked() {
                    to = Some(n);
                }
            }
            if let Some(n) = to {
                self.go(n);
                ui.ctx().request_repaint();
            }
        });
    }

    fn pages(&mut self, ui: &mut egui::Ui, sheets: &mut dyn Sheets) {
        let room = ui.available_rect_before_wrap();
        ui.painter().rect_filled(room, 0., super::theme::desk(ui.visuals()));
        let phone = super::narrow(ui.ctx());
        let edge = if phone { 8. } else { GAP };
        let widest = self.sizes.iter().map(|s| s.x).fold(1., f32::max);
        let highest = self.sizes.iter().map(|s| s.y).fold(1., f32::max);
        // The bar at the right takes its room.
        let free = room.size() - Vec2::new(2. * edge + if phone { 0. } else { 8. }, 2. * edge);
        let zoom = *self.zoom.get_or_insert(match self.kind {
            _ if phone => Zoom::Width,
            // Whole, but no larger than it is.
            Kind::Picture if widest > free.x || highest > free.y => Zoom::Whole,
            Kind::Picture | Kind::Pages => Zoom::Percent(100.),
        });
        let scale = match zoom {
            Zoom::Percent(p) => p / 100.,
            Zoom::Width => free.x / widest,
            Zoom::Whole => (free.x / widest).min(free.y / highest),
            Zoom::Two => (free.x - FOLD) / (2. * widest),
        }
        .clamp(0.1, 8.);
        if self.drawn != (scale, room.size()) {
            self.turn |= self.drawn.0 > 0.;
            self.drawn = (scale, room.size());
        }
        let rows = self.rows(zoom);
        let mut top = edge;
        let mut placed = Vec::with_capacity(rows.len());
        for r in rows {
            let of = self.sizes.get(r.clone()).unwrap_or_default();
            let high = of.iter().map(|s| s.y).fold(0., f32::max) * scale;
            let wide = of.iter().map(|s| s.x).sum::<f32>() * scale + if zoom == Zoom::Two { FOLD } else { 0. };
            // The other half of the first opening is the inside of the cover.
            let lone = zoom == Zoom::Two && r.len() == 1;
            placed.push((r, top, high, if lone { 2. * wide - FOLD } else { wide }, lone));
            top += high + edge;
        }
        let all = egui::vec2(placed.iter().map(|p| p.3).fold(0., f32::max) + 2. * edge, top);
        let mut area = egui::ScrollArea::both().id_salt("pages").auto_shrink(false);
        let wide = all.x.max(room.width());
        let left = |page: f32| (wide - page) / 2.;
        if let Some((n, at)) = self.text.go() {
            // Found: in the upper half, unless it is in view already.
            if let Some((r, y, _, w, _)) = placed.iter().find(|p| p.0.contains(&n)) {
                let before: f32 = self.sizes.get(r.start..n).unwrap_or_default().iter().map(|s| s.x * scale + FOLD).sum();
                let at = egui::pos2(left(*w) + before + at.x * scale, y + at.y * scale);
                self.turn = false;
                if !self.view.shrink2(egui::vec2(20., 40.).min(room.size() / 4.)).contains(at) {
                    area = area.vertical_scroll_offset((at.y - 0.4 * room.height()).max(0.)).horizontal_scroll_offset((at.x - room.width() / 2.).clamp(0., wide - room.width()));
                }
            }
        }
        if std::mem::take(&mut self.turn) {
            if let Some((_, y, high, ..)) = placed.iter().find(|p| p.0.contains(&self.at.0)) {
                let past = if self.at.1 > 0. { self.at.1 * high } else { -edge };
                area = area.vertical_scroll_offset((y + past).max(0.)).horizontal_scroll_offset(((all.x - room.width()) / 2.).max(0.));
            }
        }
        area.show_viewport(ui, |ui, view| {
            let size = all.max(view.size());
            self.view = view;
            let (field, over) = ui.allocate_exact_size(size, self.text.sense(ui));
            let mut drawn = Vec::new();
            for (r, y, high, wide, lone) in &placed {
                if y + high < view.top() || *y > view.bottom() {
                    continue;
                }
                let mut x = field.left() + (size.x - wide) / 2.;
                if *lone && r.start == 0 && self.book {
                    x += wide / 2.;
                }
                for (n, own) in r.clone().zip(self.sizes.get(r.clone()).unwrap_or_default()) {
                    // On whole pixels, or the page's own would blur.
                    let k = ui.ctx().pixels_per_point();
                    let at = egui::pos2((x * k).round() / k, ((field.top() + y) * k).round() / k);
                    let page = Rect::from_min_size(at, *own * scale);
                    paint::shadow(ui, page, 0, 2, 10, 89);
                    if let Some(why) = sheets.sheet(ui, n, false, page) {
                        paint::text(ui, page.center(), Align2::CENTER_CENTER, &why, style::text_font(15., false), egui::Color32::DARK_GRAY, page.width() - 24.);
                    }
                    self.text.paint(ui, n, page, scale);
                    drawn.push((n, page));
                    x += page.width() + FOLD;
                }
            }
            self.text.point(ui, &over, &drawn, scale);
            let read = view.top() + view.height() / 3.;
            if let Some((r, ..)) = placed.iter().take_while(|p| p.1 <= read).last() {
                if !self.turn {
                    self.current = if r.contains(&self.current) { self.current } else { r.start };
                }
            }
            if let Some((r, y, high, ..)) = placed.iter().find(|p| p.1 + p.2 > view.top()) {
                self.at = (r.start, ((view.top() - y) / high).max(0.));
            }
        });
        let pinch = ui.input(|i| i.zoom_delta());
        if pinch != 1. && ui.rect_contains_pointer(room) {
            self.zoom = Some(Zoom::Percent((scale * pinch * 100.).clamp(25., 400.)));
            self.turn = true;
        }
    }
}

fn narrow_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(text.to_string()).min_size(Vec2::splat(style::CONTROL))
}

/// A large window over everything, to read in: its title, the reader's
/// controls and what is read.  False once the person closes it.
pub fn window(ctx: &egui::Context, title: &str, controls: impl FnOnce(&mut egui::Ui), content: impl FnOnce(&mut egui::Ui)) -> bool {
    let room = ctx.content_rect().size();
    let size = if super::narrow(ctx) { room } else { (room - egui::vec2(96., 64.)).max(egui::vec2(480., 320.)).min(room) };
    let mut open = true;
    let look = ctx.global_style();
    let around = egui::Frame::new().fill(style::page_fill(&look.visuals)).stroke(style::line(&look.visuals)).shadow(look.visuals.window_shadow);
    let shown = egui::Modal::new(egui::Id::unique("viewer")).frame(around).show(ctx, |ui| {
        ui.set_min_size(size);
        ui.set_max_size(size);
        ui.spacing_mut().item_spacing.y = 0.;
        frame::bar(ui, |ui| {
            let title = widgets::strong(ui, title);
            frame::right(ui, |ui| {
                open &= !widgets::icon_button(ui, Icon::Cross, false, &t!("viewer-close")).clicked();
                controls(ui);
                // A phone has no room for a part of it that says anything.
                if ui.available_width() > 60. {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(title).truncate()));
                }
            });
        });
        content(ui);
    });
    open && !shown.should_close()
}

/// The [`window`] with a viewer's pages in it; false once it is closed.
pub fn reader(ctx: &egui::Context, title: &str, viewer: &mut Viewer, sheets: &mut dyn Sheets) -> bool {
    // The bar and the pages are drawn one after the other.
    let viewer = RefCell::new(viewer);
    window(ctx, title, |ui| {
        frame::separator(ui);
        viewer.borrow_mut().controls(ui);
    }, |ui| {
        let mut viewer = viewer.borrow_mut();
        viewer.show(ui, sheets, !super::narrow(ui.ctx()));
        viewer.keys(ui);
    })
}

/// The [`window`] with a plain text in it; false once it is closed.
pub fn plain_reader(ctx: &egui::Context, title: &str, text: &mut Plain) -> bool {
    let text = RefCell::new(text);
    window(ctx, title, |ui| text.borrow_mut().finds(ui), |ui| text.borrow_mut().show(ui))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Line;
    use egui::{Event, Modifiers, Pos2};

    /// Ten letters, each page one line: its number, then some words.
    #[derive(Default)]
    struct Ten {
        /// The pages drawn, and whether small.
        drawn: Vec<(usize, bool)>,
    }

    impl Sheets for Ten {
        fn sheet(&mut self, _: &egui::Ui, n: usize, small: bool, _: Rect) -> Option<String> {
            self.drawn.push((n, small));
            None
        }

        fn text(&mut self, n: usize) -> Said {
            let text = format!("{n} plain words");
            let ends = (1..=text.len()).map(|n| n as f32 * 10.).collect();
            Said::Pages(vec![vec![Line { at: [100., 100.], toward: [1., 0.], size: 20., text, ends }]])
        }
    }

    struct Screen {
        ctx: egui::Context,
        viewer: Viewer,
        ten: Ten,
        copied: Vec<String>,
    }

    impl Screen {
        fn new() -> Screen {
            let ctx = egui::Context::default();
            style::install(&ctx);
            let mut s = Screen { ctx, viewer: Viewer::new(Kind::Pages, [(612., 792.); 10]), ten: Ten::default(), copied: Vec::new() };
            // A page's text comes in each frame.
            (0..12).for_each(|_| s.frame(Vec::new()));
            s
        }

        fn frame(&mut self, events: Vec<Event>) {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1000., 700.))), events, ..Default::default() };
            self.ten.drawn.clear();
            let (viewer, ten) = (&mut self.viewer, &mut self.ten);
            let mut out = self.ctx.run_ui(input, |ui| {
                viewer.show(ui, ten, true);
                viewer.keys(ui);
            });
            out.textures_delta.clear();
            self.copied.extend(out.platform_output.commands.into_iter().filter_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t) } else { None }));
        }

        fn key(&mut self, key: Key, modifiers: Modifiers) {
            self.frame([true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }).into());
            self.frame(Vec::new());
        }

        /// Where a place on the first page is on the screen, at 100%.
        fn at(&self, x: f32, y: f32) -> Pos2 {
            let field = 1000. - STRIP;
            egui::pos2(STRIP + (field - 612.) / 2. + x, GAP + y)
        }
    }

    #[test]
    fn text_is_dragged_over_and_copied() {
        let mut s = Screen::new();
        let (from, to) = (s.at(121., 95.), s.at(169., 96.));
        let button = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        s.frame(vec![Event::PointerMoved(from), button(from, true)]);
        s.frame(vec![Event::PointerMoved(to)]);
        s.frame(vec![button(to, false)]);
        s.frame(vec![Event::Copy]);
        assert_eq!(s.copied, ["plain"]);
    }

    #[test]
    fn a_finger_moves_the_pages_and_selects_nothing() {
        let mut s = Screen::new();
        let touch = |phase, y: f32| {
            let pos = egui::pos2(500., y);
            let mut events = vec![Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(1), phase, pos, force: None }];
            events.push(if phase == egui::TouchPhase::Move { Event::PointerMoved(pos) } else { Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: phase == egui::TouchPhase::Start, modifiers: Modifiers::NONE } });
            if phase == egui::TouchPhase::End {
                events.push(Event::PointerGone);
            }
            events
        };
        // The tap that opened the reader, and then a drag.
        s.frame(touch(egui::TouchPhase::Start, 400.));
        s.frame(touch(egui::TouchPhase::End, 400.));
        s.frame(touch(egui::TouchPhase::Start, 400.));
        (1..9).for_each(|n| s.frame(touch(egui::TouchPhase::Move, 400. - 30. * n as f32)));
        s.frame(touch(egui::TouchPhase::End, 160.));
        assert!(s.viewer.view.top() > 150., "{:?}", s.viewer.view);
        s.frame(vec![Event::Copy]);
        assert!(s.copied.is_empty());
    }

    #[test]
    fn a_word_is_found_from_the_page_read_on_and_its_page_comes_in_view() {
        let mut s = Screen::new();
        s.key(Key::F, Modifiers::COMMAND);
        s.frame(vec![Event::Text("7 PLAIN".into())]);
        (0..3).for_each(|_| s.frame(Vec::new()));
        assert_eq!(s.viewer.current(), 7);
        // Escape closes the field, and then the keys turn the pages again.
        s.key(Key::Escape, Modifiers::NONE);
        s.key(Key::Home, Modifiers::NONE);
        s.frame(Vec::new());
        assert_eq!(s.viewer.current(), 0);
    }

    #[test]
    fn the_page_being_read_is_drawn_and_so_asked_for_before_the_small_ones() {
        let mut s = Screen::new();
        s.key(Key::End, Modifiers::NONE);
        assert_eq!(s.viewer.current(), 9);
        assert_eq!(s.ten.drawn.iter().position(|d| d.1), Some(2), "both pages in view come first: {:?}", s.ten.drawn);
        // The small ones glide there.
        (0..60).for_each(|_| s.frame(Vec::new()));
        assert!(s.ten.drawn.contains(&(9, true)), "{:?}", s.ten.drawn);
    }
}
