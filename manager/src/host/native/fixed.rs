//! The system's monospaced font.

use eframe::egui::{epaint::text::VariationCoords, FontData, FontTweak, GlyphRasterizer};
use skrifa::FontRef;
use std::path::PathBuf;
use std::sync::OnceLock;

/// The font terminals have here: SF Mono or Menlo on macOS, Consolas on
/// Windows, what fontconfig calls monospace elsewhere.
pub fn fixed_font() -> Option<FontData> {
    static FOUND: OnceLock<Option<FontData>> = OnceLock::new();
    FOUND.get_or_init(|| places().into_iter().find_map(|(file, index)| read(file, index))).clone()
}

/// The files it may be in, and which of the fonts in each.
fn places() -> Vec<(PathBuf, u32)> {
    if cfg!(target_os = "macos") {
        ["SFNSMono.ttf", "Menlo.ttc"].map(|f| (PathBuf::from("/System/Library/Fonts").join(f), 0)).into()
    } else if cfg!(windows) {
        let windows = std::env::var_os("WINDIR").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        ["consola.ttf", "cour.ttf"].map(|f| (windows.join("Fonts").join(f), 0)).into()
    } else {
        let asked = std::process::Command::new("fc-match").args(["--format", "%{index} %{file}", "monospace"]).output();
        asked.ok().and_then(|o| matched(&String::from_utf8_lossy(&o.stdout))).into_iter().collect()
    }
}

/// What fc-match says: the index, which has the instance of a variable
/// font in its upper half, and the file.
fn matched(said: &str) -> Option<(PathBuf, u32)> {
    let (index, file) = said.split_once(' ')?;
    Some((file.into(), index.parse::<u32>().ok()? & 0xFFFF))
}

/// The font, if it is one egui can draw: it stops the program at any other.
fn read(file: PathBuf, index: u32) -> Option<FontData> {
    let bytes = std::fs::read(file).ok()?;
    FontRef::from_index(&bytes, index).ok()?;
    // A variable font's own weight may be another: SF Mono's is light.
    let tweak = FontTweak { coords: VariationCoords::new([(b"wght", 400.)]), ..FontTweak::default() };
    Some(FontData { index, ..FontData::from_owned(bytes).tweak(tweak) })
}

/// The font's file is there, so egui draws it.
pub fn draws_letters(_family: &'static str) -> Option<GlyphRasterizer> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_fontconfig_says_is_read_and_nothing_else() {
        assert_eq!(matched("65538 /usr/share/fonts/My Mono.ttc"), Some((PathBuf::from("/usr/share/fonts/My Mono.ttc"), 2)));
        for other in ["", "/usr/share/fonts/a.ttf", "x y"] {
            assert_eq!(matched(other), None);
        }
    }

    #[test]
    fn a_file_that_is_no_font_egui_draws_is_not_taken() {
        assert!(read(PathBuf::from(file!()).with_file_name("fixed.rs"), 0).is_none());
        assert!(read(PathBuf::from("Cargo.toml"), 0).is_none());
    }
}
