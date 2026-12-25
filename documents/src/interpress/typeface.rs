//! The names printers know the typefaces by.
use super::super::family;
use super::super::screen_font::Face;
use super::super::store::FontStyle;

/// The name of a font's typeface, as `Modern-Bold`.
pub(super) fn name(face: Face) -> String {
    let family = match face.number() {
        // Those of typewriters.
        2 => "Titan-Printwheel".to_string(),
        3 => "Pica-Printwheel".to_string(),
        5 => "Vintage-Printwheel".to_string(),
        6 => "Elite-Printwheel".to_string(),
        7 => "LetterGothic-Printwheel".to_string(),
        8 => "Master-Printwheel".to_string(),
        16 => "Logotypes-Xerox".to_string(),
        other => family::name(other).replace(' ', ""),
    };
    family + match face.style() {
        FontStyle::Light | FontStyle::Regular => "",
        FontStyle::LightItalic | FontStyle::Italic => "-Italic",
        FontStyle::Bold => "-Bold",
        FontStyle::BoldItalic => "-Bold-Italic",
    }
}
