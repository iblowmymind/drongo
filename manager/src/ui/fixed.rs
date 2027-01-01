//! The computer's own monospaced font, which plain text is read in.  It is
//! looked for when a text is first shown.

use super::style;
use crate::host;
use eframe::egui::epaint::text::{FontFamily, FontInsert, FontProvider};
use eframe::egui::{Context, FontDefinitions, FontId};
use std::sync::Arc;

const FACE: &str = "computer's monospace";

pub fn font(size: f32) -> FontId {
    FontId::new(size, style::family(FACE))
}

/// Let text be in it.  Call once for a window.
pub fn install(ctx: &Context) {
    ctx.add_font_provider(Arc::new(Computers));
    if let Some(draws) = host::draws_letters(FACE) {
        ctx.add_glyph_rasterizer(draws);
    }
}

struct Computers;

impl FontProvider for Computers {
    /// The computer's, then egui's for what it lacks or if there is none.
    fn fonts_for_family(&self, family: &FontFamily) -> Vec<FontInsert> {
        if *family != style::family(FACE) {
            return Vec::new();
        }
        let own = host::fixed_font().map(|data| FontInsert::new(FACE, data, Vec::new()));
        own.into_iter().chain(FontDefinitions::default().fonts_for_family(&FontFamily::Monospace)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_of_the_computers_monospace_are_as_wide_as_each_other_with_or_without_such_a_font() {
        let ctx = Context::default();
        style::install(&ctx);
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
        let widths: Vec<f32> = "iMW.0 é".chars().map(|c| ctx.fonts_mut(|f| f.glyph_width(&font(13.), c))).collect();
        assert!(widths[0] > 5. && widths.iter().all(|w| (w - widths[0]).abs() < 0.01), "{widths:?}");
    }
}
