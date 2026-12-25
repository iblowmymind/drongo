//! What the pages draw by hand, the same everywhere.

use crate::art::{self, Gallery, Sent, Shown};
use crate::link::{BrandPicture, Link};
use crate::theme::{self, Brand, Look};
pub use drongo_manager::ui::paint::{contain, image, shadow, text};
use drongo_manager::ui::{icons, style};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

/// The triangle of what opens a menu.
pub fn triangle(ui: &egui::Ui, at: Pos2, color: Color32) {
    let points = [(-4., -2.5), (4., -2.5), (0., 2.5)].map(|(x, y)| at + egui::vec2(x, y)).to_vec();
    ui.painter().add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

/// The ground of the log on and the home page: the brand's picture, or its
/// colors from the top left out.
pub fn wallpaper(ui: &egui::Ui, link: &mut Link, gallery: &mut Gallery, look: &Look, brand: &Brand, rect: Rect) {
    let picture = brand.background.as_ref().map(|s| gallery.get(link, &Sent::Brand(BrandPicture::Background, s.clone())));
    if let Some(Shown::Here { texture, .. }) = picture {
        theme::cover(ui.painter(), look, &texture, rect);
    } else {
        theme::ground(ui.painter(), look, rect);
    }
}

/// A card over the ground.
pub fn card(ui: &egui::Ui, rect: Rect, radius: u8) {
    shadow(ui, rect, radius, 10, 28, 66);
    ui.painter().rect_filled(rect, radius, style::page_fill(ui.visuals()));
}

/// How far something is, as a bar.
pub fn progress(ui: &egui::Ui, rect: Rect, done: f32) {
    ui.painter().rect_filled(rect, 3., style::line(ui.visuals()).color);
    ui.painter().rect_filled(rect.with_max_x(rect.left() + rect.width() * done.clamp(0., 1.)), 3., style::accent_fill(ui.visuals()));
}

/// What stands above the words where there is nothing else.
#[derive(Clone, Copy)]
pub enum Mark {
    File(art::FileIcon),
    App(art::App),
}

/// Nothing to show in `room`: an icon and a few words in its middle.  The
/// bottom of the words.
pub fn nothing(ui: &egui::Ui, look: &Look, mark: Mark, words: &str, room: Rect) -> f32 {
    let size = match mark {
        Mark::File(_) => 168.,
        Mark::App(_) => 96.,
    };
    let mut job = egui::text::LayoutJob::simple(words.to_string(), style::text_font(18., false), style::secondary(ui.visuals()), room.width() - 40.);
    job.halign = egui::Align::Center;
    let g = ui.painter().layout_job(job);
    let top = room.center().y - (size + 16. + g.size().y) / 2.;
    let at = Rect::from_min_size(egui::pos2(room.center().x - size / 2., top), Vec2::splat(size));
    match mark {
        Mark::File(icon) => art::xerox(ui, look, icon, "", at, art::State::Resting),
        Mark::App(icon) => art::app(ui, look, icon, at),
    }
    let bottom = at.bottom() + 16. + g.size().y;
    ui.painter().galley(egui::pos2(room.center().x, at.bottom() + 16.), g, Color32::PLACEHOLDER);
    bottom
}

/// A button with an icon that is as wide as it is told.
pub fn wide_button(ui: &mut egui::Ui, icon: icons::Icon, words: &str, size: Vec2) -> egui::Response {
    let r = ui.add(egui::Button::new("").min_size(size));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    let color = ui.style().interact(&r).text_color();
    let g = ui.painter().layout_no_wrap(words.to_string(), style::text_font(style::BODY, false), color);
    let left = r.rect.center().x - (g.size().x + 20.) / 2.;
    icons::paint(ui.painter(), icon, egui::pos2(left + 7., r.rect.center().y), 14., color);
    ui.painter().galley(egui::pos2(left + 20., r.rect.center().y - g.size().y / 2.), g, color);
    r
}

/// The width to height of a page on paper, until its picture is here.
pub const SHEET: f32 = 22. / 17.;

/// A page at `rect`, white until it comes.
pub fn sheet(ui: &egui::Ui, link: &mut Link, gallery: &mut Gallery, which: &Sent, rect: Rect) -> Shown {
    let shown = gallery.get(link, which);
    ui.painter().rect_filled(rect, 0., Color32::WHITE);
    if let Shown::Here { texture, .. } = &shown {
        contain(ui, texture, rect);
    }
    shown
}
