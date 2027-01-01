//! The About window of the manager and of the programs it runs inside: the
//! logo, small and centered, above the name and the version.

use super::{picture, style, widgets};
use eframe::egui;

/// The side of the logo.
const LOGO: f32 = 64.;

/// What the window says.
pub struct Product<'a> {
    pub title: &'a str,
    /// The name and the version, on one line.
    pub version: &'a str,
    /// A PNG.
    pub logo: &'a [u8],
}

#[derive(Default)]
pub struct About {
    open: bool,
    /// The logo, once the window was open.
    logo: Option<egui::TextureHandle>,
}

impl About {
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Draws the window while it is open.
    pub fn show(&mut self, ctx: &egui::Context, product: &Product) {
        if !self.open {
            return;
        }
        if self.logo.is_none() {
            self.logo = picture::pixels(product.logo).map(|image| picture::texture(ctx, "logo", image));
        }
        widgets::dialog(product.title, &mut self.open).show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                if let Some(logo) = &self.logo {
                    ui.add(egui::Image::new((logo.id(), egui::Vec2::splat(LOGO))));
                    ui.add_space(style::GAP);
                }
                ui.label(widgets::strong(ui, product.version));
            });
        });
    }

    /// Where the logo and the line `version` were drawn in `shapes`.
    #[cfg(test)]
    pub fn drawn(&self, shapes: &[egui::epaint::ClippedShape], version: &str) -> Option<(egui::Rect, egui::Rect)> {
        let logo = self.logo.as_ref()?.id();
        let picture = shapes.iter().find(|s| s.shape.texture_id() == logo)?.shape.visual_bounding_rect();
        let words = shapes.iter().find(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == version))?;
        Some((picture, words.shape.visual_bounding_rect()))
    }
}
