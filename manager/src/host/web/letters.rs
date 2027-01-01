//! The browser's own monospaced font.  A page cannot read a font's file
//! without asking the person, but it can have the browser draw letters.

use super::js;
use eframe::egui::{vec2, ColorImage, FontData, FontFamily, FontPriority, GlyphBitmap, GlyphRasterizer, GlyphRasterizerRequest, RasterizedGlyph, Vec2};

/// Only the browser has the file.
pub fn fixed_font() -> Option<FontData> {
    None
}

/// The browser draws every letter of text in `family`.
pub fn draws_letters(family: &'static str) -> Option<GlyphRasterizer> {
    let draw = move |r: &GlyphRasterizerRequest<'_>| if *r.family == FontFamily::Name(family.into()) { letter(r) } else { None };
    Some(GlyphRasterizer::new("drongo letters", draw).with_priority(FontPriority::Highest))
}

fn letter(r: &GlyphRasterizerRequest<'_>) -> Option<RasterizedGlyph> {
    let white = |spaces: f32| {
        let bitmap = GlyphBitmap { image: ColorImage::filled([1, 1], eframe::egui::Color32::TRANSPARENT), offset_px: Vec2::ZERO, is_color: false };
        Some(RasterizedGlyph { bitmap, advance_px: js::letter(" ", r.font_size_px)?.advance() * spaces })
    };
    match r.cluster {
        // As wide as egui makes it in any font.
        "\t" => white(4.),
        c if c.chars().all(char::is_whitespace) => white(1.),
        c if c.chars().any(char::is_control) || eframe::egui::has_emoji_presentation(c) => None,
        c => {
            let l = js::letter(c, r.font_size_px)?;
            let size = [l.width() as usize, l.height() as usize];
            let pixels = l.pixels();
            (pixels.len() == size[0] * size[1] * 4).then(|| RasterizedGlyph {
                bitmap: GlyphBitmap { image: ColorImage::from_rgba_unmultiplied(size, &pixels), offset_px: vec2(-l.left(), -l.above()), is_color: false },
                advance_px: l.advance(),
            })
        }
    }
}
