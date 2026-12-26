//! The names printers know the typefaces by.
use super::super::family;
use super::super::screen_font::Face;
use super::super::store::FontStyle;

/// Where a printer finds a font: its library, and its typeface in it, as
/// `Modern-Bold`.
pub(super) fn name(face: Face) -> (&'static str, String) {
    const OLDER: &str = "XC1-1-1";
    const NEWER: &str = "XC2";
    let style = match face.style() {
        FontStyle::Light | FontStyle::Regular => 0,
        FontStyle::LightItalic | FontStyle::Italic => 1,
        FontStyle::Bold => 2 * usize::from(!face.is_heaviest()),
        FontStyle::BoldItalic => 1 + 2 * usize::from(!face.is_heaviest()),
    };
    let width = match face.width() {
        1 => "-Qtr",
        2 => "-Third",
        3 => "-Half",
        4 => "-3Qtrs",
        5 => "-Full",
        _ => "",
    };
    let of = |styles: [&str; 4], family: &str, end: &str| format!("{family}{width}{}{end}", styles[style]);
    let plain = |family: &str| of(["", "-Italic", "-Bold", "-Bold-Italic"], family, "");
    let wheel = |family: &str| plain(&format!("{family}-Printwheel"));
    let roman = ["-Roman", "-Italic", "-Bold", "-Bold-Italic"];
    let regular = ["-Regular", "-Italic", "-Bold", "-Bold-Italic"];
    let medium = ["-Medium", "-Oblique", "-Bold", "-Bold-Oblique"];
    let light = ["-Light", "-Light-Italic", "-Demi", "-Demi-Italic"];
    match face.number() {
        // Those of typewriters.
        2 => (OLDER, wheel("Titan")),
        3 => (OLDER, wheel("Pica")),
        4 => (OLDER, wheel("Trojan")),
        5 => (OLDER, wheel("Vintage")),
        6 => (OLDER, wheel("Elite")),
        7 => (OLDER, wheel("LetterGothic")),
        8 => (OLDER, wheel("Master")),
        11 => (OLDER, wheel("Scientific")),
        14 => (OLDER, wheel("OcrB")),
        15 => (OLDER, wheel("Spokesman")),
        // The larger signs of ViewPoint 1's equations.
        17 => (OLDER, plain("Classic-Thin")),
        18 => (OLDER, wheel("Scientific-Thin")),
        33 => (OLDER, wheel("Trend")),
        36 => (OLDER, wheel("OcrA")),
        16 => (OLDER, plain("Logotypes-Xerox")),
        206 => (OLDER, of(regular, "CG-CSTriumvirate", "-PS")),
        207 => (OLDER, of(regular, "CG-CSTriumvirate-Condensed", "-PS")),
        208 => (OLDER, of(roman, "CG-CSTimes", "-PS")),
        209 => (OLDER, of(medium, "CG-CSCourier", "-PS")),
        210 => (OLDER, of(light, "URW-ITCSouvenir", "-PS")),
        212 => (OLDER, "EquationBracket-12pt".into()),
        213 => (OLDER, "EquationBracket-20pt".into()),
        214 => (OLDER, "EquationBracket-28pt".into()),
        215 => (OLDER, "EquationBracket-36pt".into()),
        216 => (OLDER, "EquationLarge".into()),
        217 => (OLDER, "EquationLarger".into()),
        218 => (NEWER, of(regular, "CG-CSCenturySchoolbook", "-PS")),
        219 => (NEWER, of(regular, "CG-CSOmega", "-PS")),
        220 => (NEWER, of(roman, "CG-CSPalacio", "-PS")),
        222 => (NEWER, "URW-ITCZapfDingbats-PS".into()),
        223 => (NEWER, "URW-ITCZapfChancery-Medium-Italic-PS".into()),
        225 => (NEWER, of(["-Light", "-Light-Italic", "-Bold", "-Bold-Italic"], "URW-ITCGaramond", "-PS")),
        226 => (NEWER, of(["-Book", "-Book-Oblique", "-Demi", "-Demi-Oblique"], "URW-ITCAvantGardeGothic", "-PS")),
        227 => (NEWER, of(light, "URW-ITCBookman", "-PS")),
        228 => (NEWER, "CG-CSSymbol-PS".into()),
        229 => (NEWER, of(["-Medium", "-Medium-Oblique", "-Bold", "-Bold-Oblique"], "CG-CSLetterGothic", "-PS")),
        230 => (NEWER, of(["", "-Oblique", "-Bold", "-Bold-Oblique"], "LT-Helvetica", "-PS")),
        231 => (NEWER, of(["-55", "-56", "-65", "-66"], "LT-Univers", "")),
        232 => (NEWER, of(roman, "URW-ITCNewBaskerville", "")),
        235 => (NEWER, of(roman, "MT-MonotypeBodoni", "")),
        other => (OLDER, plain(&family::name(other).replace(' ', ""))),
    }
}
