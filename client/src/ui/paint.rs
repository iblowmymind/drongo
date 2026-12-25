//! What the pages draw by hand, the same everywhere.

use crate::art::{self, Gallery, Sent, Shown};
use crate::link::{BrandPicture, Link};
use crate::theme::{Brand, Look};
use drongo_manager::ui::{icons, style};
use eframe::egui::{self, epaint, Align2, Color32, FontId, Pos2, Rect, Stroke, TextureHandle, Vec2};

/// A picture whole in `rect`, in its own proportions.
pub fn contain(ui: &egui::Ui, texture: &TextureHandle, rect: Rect) {
    let size = texture.size_vec2();
    let k = (rect.width() / size.x).min(rect.height() / size.y);
    image(ui, texture, Rect::from_center_size(rect.center(), size * k));
}

pub fn image(ui: &egui::Ui, texture: &TextureHandle, rect: Rect) {
    ui.painter().image(texture.id(), rect, Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)), Color32::WHITE);
}

/// The triangle of what opens a menu.
pub fn triangle(ui: &egui::Ui, at: Pos2, color: Color32) {
    let points = [(-4., -2.5), (4., -2.5), (0., 2.5)].map(|(x, y)| at + egui::vec2(x, y)).to_vec();
    ui.painter().add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

/// Text on one line, cut with an ellipsis at `most` wide; where it is.
pub fn text(ui: &egui::Ui, at: Pos2, align: Align2, text: &str, font: FontId, color: Color32, most: f32) -> Rect {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(most.max(0.));
    let galley = ui.painter().layout_job(job);
    let rect = align.anchor_size(at, galley.size());
    ui.painter().galley(rect.min, galley, color);
    rect
}

/// A shadow below something of `radius`.
pub fn shadow(ui: &egui::Ui, rect: Rect, radius: u8, down: i8, blur: u8, dark: u8) {
    let s = epaint::Shadow { offset: [0, down], blur, spread: 0, color: Color32::from_black_alpha(dark) };
    ui.painter().add(s.as_shape(rect, radius));
}

/// The ground of the log on and the home page: the brand's picture, or its
/// colors from the top left out.
pub fn wallpaper(ui: &egui::Ui, link: &mut Link, gallery: &mut Gallery, look: &Look, brand: &Brand, rect: Rect) {
    let picture = brand.background.as_ref().map(|s| gallery.get(link, &Sent::Brand(BrandPicture::Background, s.clone())));
    if let Some(Shown::Here { texture, .. }) = picture {
        // It covers the ground; what does not fit is cut evenly.
        let size = texture.size_vec2();
        let k = (rect.width() / size.x).max(rect.height() / size.y);
        let part = Vec2::new(rect.width() / (size.x * k), rect.height() / (size.y * k));
        ui.painter().image(texture.id(), rect, Rect::from_center_size(egui::pos2(0.5, 0.5), part), Color32::WHITE);
        if look.dark {
            ui.painter().rect_filled(rect, 0., Color32::from_rgba_unmultiplied(8, 10, 20, 115));
        }
        return;
    }
    const COLUMNS: u32 = 32;
    const ROWS: u32 = 20;
    let [from, to] = look.ground;
    let mut mesh = egui::Mesh::default();
    for r in 0..=ROWS {
        for c in 0..=COLUMNS {
            let (x, y) = (c as f32 / COLUMNS as f32, r as f32 / ROWS as f32);
            let t = ((x - 0.12) / 1.2).hypot(y / 1.3).min(1.);
            mesh.colored_vertex(rect.min + egui::vec2(x * rect.width(), y * rect.height()), crate::theme::mix(from, to, t));
        }
    }
    let wide = COLUMNS + 1;
    for at in (0..ROWS).flat_map(|r| (0..COLUMNS).map(move |c| r * wide + c)) {
        mesh.add_triangle(at, at + 1, at + wide);
        mesh.add_triangle(at + 1, at + wide, at + wide + 1);
    }
    ui.painter().add(egui::Shape::mesh(mesh));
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
    File(art::Xerox),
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
