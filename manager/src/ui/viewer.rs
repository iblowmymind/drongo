//! The reader of documents and pictures, one for everything that shows them:
//! pages one under the other at any size, small ones beside them to go by,
//! and plain text on a sheet.
//!
//! Where the pages come from is the caller's: [`Sheets`] draws one when it
//! is asked to.  Only the pages in view are asked for.

use super::kit::Fetch;
use super::{frame, icons::Icon, paint, picture, style, widgets};
use crate::fleet::Connection;
use crate::model::Picture;
use eframe::egui::{self, Align2, Key, Rect, Sense, Vec2};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;

/// Where the pages come from.
pub trait Sheets {
    /// Draw page `n`, from 0, at `rect`, or its `small` picture; white until
    /// it is here.  Why there is none, if so.
    fn sheet(&mut self, ui: &egui::Ui, n: usize, small: bool, rect: Rect) -> Option<String>;
}

/// The pictures of pages a server draws, kept while there is room.
#[derive(Default)]
pub struct Served {
    /// By the page and whether it is the small one.
    all: HashMap<(usize, bool), One>,
    frame: u64,
}

struct One {
    asked: Fetch<Picture>,
    /// The picture, or why there is none.
    shown: Option<Result<egui::TextureHandle, String>>,
    /// The frame it was last shown in.
    used: u64,
}

impl One {
    fn pixels(&self) -> usize {
        self.shown.as_ref().and_then(|s| s.as_ref().ok()).map_or(0, |t| t.size().iter().product())
    }
}

impl Served {
    /// The pages for this frame; `call` is what asks for one, counted from 0.
    pub fn by<'a>(&'a mut self, ctx: &egui::Context, conn: &'a mut Connection, call: &'a dyn Fn(usize, bool) -> (&'static str, Value)) -> impl Sheets + 'a {
        self.frame += 1;
        for ((_, small), one) in &mut self.all {
            if one.asked.poll(conn) {
                one.shown = one.asked.value.take().map(|answer| {
                    let image = crate::base64::decode(&answer?.png).and_then(|b| picture::pixels(&b)).ok_or_else(|| t!("viewer-unreadable"))?;
                    Ok(picture::texture(ctx, "page", if *small { image } else { picture::doubled(image) }))
                });
            }
        }
        if let Some(oldest) = picture::spent(self.all.values().map(|one| (one.used, one.pixels())), self.frame) {
            self.all.retain(|_, one| one.used > oldest);
        }
        ServedNow { served: self, conn, call }
    }
}

struct ServedNow<'a> {
    served: &'a mut Served,
    conn: &'a mut Connection,
    call: &'a dyn Fn(usize, bool) -> (&'static str, Value),
}

impl Sheets for ServedNow<'_> {
    fn sheet(&mut self, ui: &egui::Ui, n: usize, small: bool, rect: Rect) -> Option<String> {
        ui.painter().rect_filled(rect, 0., egui::Color32::WHITE);
        let Served { all, frame } = &mut *self.served;
        let Some(one) = all.get_mut(&(n, small)) else {
            if all.values().filter(|one| one.asked.loading()).count() < picture::AT_ONCE {
                let mut asked = Fetch::default();
                let (method, params) = (self.call)(n, small);
                asked.request(self.conn, method, params);
                all.insert((n, small), One { asked, shown: None, used: *frame });
            }
            return None;
        };
        one.used = *frame;
        match &one.shown {
            Some(Ok(texture)) => {
                paint::contain(ui, texture, rect);
                None
            }
            Some(Err(why)) => Some(why.clone()),
            None => None,
        }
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
        Viewer { sizes, kind, book: false, zoom: None, at: (0, 0.), turn: false, drawn: (0., Vec2::ZERO), current: 0 }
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
    }

    /// The pages, in all the room there is, with the small ones at their
    /// left if they are to be there.
    pub fn show(&mut self, ui: &mut egui::Ui, sheets: &mut dyn Sheets, small: bool) {
        if small && self.sizes.len() > 1 {
            self.strip(ui, sheets);
        }
        self.pages(ui, sheets);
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

    /// Turn the pages by the keys pressed.
    pub fn keys(&mut self, ui: &egui::Ui) {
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

    /// The pages, small, down the left.
    fn strip(&mut self, ui: &mut egui::Ui, sheets: &mut dyn Sheets) {
        let fill = style::chrome_fill(ui.visuals());
        egui::Panel::left("strip").exact_size(STRIP).resizable(false).frame(egui::Frame::new().fill(fill)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                ui.add_space(14.);
                let mut to = None;
                for (n, size) in self.sizes.iter().enumerate() {
                    let high = (THUMB * size.y / size.x).round();
                    let (slot, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), high + 36.), Sense::click());
                    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, n == self.current, (n + 1).to_string()));
                    if n == self.current && self.turn && !ui.is_rect_visible(slot) {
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
                }
            });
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
        if std::mem::take(&mut self.turn) {
            if let Some((_, y, high, ..)) = placed.iter().find(|p| p.0.contains(&self.at.0)) {
                let past = if self.at.1 > 0. { self.at.1 * high } else { -edge };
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
                    x += page.width() + FOLD;
                }
            }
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

/// How many lines of a text are laid out together.
const BLOCK: usize = 60;

/// A text, on a sheet.
pub fn plain(ui: &mut egui::Ui, text: &str) {
    let room = ui.available_rect_before_wrap();
    ui.painter().rect_filled(room, 0., super::theme::desk(ui.visuals()));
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
                ui.vertical(|ui| {
                    for block in lines.chunks(BLOCK) {
                        let words = egui::RichText::new(block.join("\n")).font(style::text_font(15., false)).line_height(Some(23.));
                        ui.add(egui::Label::new(words).wrap().selectable(true));
                    }
                });
            });
        });
        ui.add_space(20.);
    });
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
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(title).truncate()));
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
