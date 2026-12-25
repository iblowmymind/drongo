//! What pages draw by hand, the same everywhere.

use eframe::egui::{self, epaint, Align2, Color32, FontId, Pos2, Rect, TextureHandle};

/// A picture whole in `rect`, in its own proportions.
pub fn contain(ui: &egui::Ui, texture: &TextureHandle, rect: Rect) {
    let size = texture.size_vec2();
    let k = (rect.width() / size.x).min(rect.height() / size.y);
    image(ui, texture, Rect::from_center_size(rect.center(), size * k));
}

pub fn image(ui: &egui::Ui, texture: &TextureHandle, rect: Rect) {
    ui.painter().image(texture.id(), rect, Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)), Color32::WHITE);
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
