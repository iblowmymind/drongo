//! The names printers know the typefaces by.
use super::super::screen_font::Face;
use super::super::store::FontStyle;

/// The names of the families by their numbers, before those that came with
/// GlobalView's own fonts. Of most no font was ever sold.
#[rustfmt::skip]
const NAMES: [&str; 206] = [
    "Classic", "Modern", "Titan-Printwheel", "Pica-Printwheel", "Trojan-Printwheel", "Vintage-Printwheel", "Elite-Printwheel",
    "LetterGothic-Printwheel", "Master-Printwheel", "CubicPS-Printwheel", "RomanPS-Printwheel", "Scientific-Printwheel",
    "GothicPS-Printwheel", "BoldPS-Printwheel", "OcrB-Printwheel", "Spokesman-Printwheel", "Logotypes-Xerox", "Classic-Thin",
    "Scientific-Thin-Printwheel", "Helvetica", "Helvetica-Condensed", "Optima", "Times", "Baskerville", "Spartan", "Bodoni", "Palatino",
    "Caledonia", "Memphis", "Excelsior", "Olympian", "Univers", "Univers-Condensed", "Trend-Printwheel", "BoxPS-Printwheel", "Terminal",
    "OcrA-Printwheel", "Logo1", "Logo2", "Logo3", "Geneva2", "Times2", "Square3", "Courier", "Futura", "Prestige", "ALLetterGothic",
    "CenturySchoolBook", "font1", "font2", "font3", "font4", "RadioModern", "Melior", "PCTerminal", "ITCAmericanTypewriter",
    "ITCAvantGardeGothic", "ITCAvantGardeGothicCondensed", "ITCBauhaus", "ITCBarcelona", "ITCBenguiat", "ITCBenguiatCondensed",
    "ITCBenguiatGothic", "ITCBerkeleyOldStyle", "ITCBookman", "ITCCaslonNo224", "ITCCentury", "ITCCheltenham", "ITCClearface",
    "ITCCushing", "ITCEras", "ITCFenice", "ITCFranklinGothic", "ITCFrizQuadrata", "ITCGalliard", "ITCGaramond", "ITCIsbell", "ITCItalia",
    "ITCKabel", "ITCKorinna", "ITCLubalinGraph", "ITCModernNo216", "ITCNewBaskerville", "ITCNewtext", "ITCNovarese", "ITCQuorum",
    "ITCSerifGothic", "ITCSouvenir", "ITCSymbol", "ITCTiffany", "ITCUsherwood", "ITCWeidemann", "ITCVeljovic", "ITCZapfBook",
    "ITCZapfChancery", "ITCZapfDingbats", "ITCZapfInternational", "Cipher", "FlemishScriptII", "Quartz", "QuartzA", "QuartzT", "Souvenir",
    "Shimmer", "APL", "Arrows", "BravoX", "ClassicPiOne", "ClassicPiTwo", "Cream", "Cyrillic", "Dots", "Gacha", "Gates", "HelveticaD",
    "Hippo", "Keyhole", "Laurel", "LogoOutline", "LSIGates", "MarqHippo", "MarqRoman", "Math", "Mathology", "OldEnglish", "RomanPS",
    "Sigma", "Splunk", "Template", "Testfont", "TimesRoman", "TimesRomanD", "TitanLegal", "WSSA", "XeroxBook", "LucidaRoman", "MonoSpace",
    "font6", "font7", "font8", "font9", "font10", "font11", "TimesNewRoman", "Fiona", "Helena", "Susan", "Sherman", "Timothy",
    "CharacterID", "Script1", "Script2", "Script3", "Symbols", "Music", "Pi", "Pi1", "Pi2", "Pi3", "Math1", "Math2", "Math3", "Poly",
    "Logo", "Signature", "Signature1", "Signature2", "Clearstream", "ClearstreamFP", "Jetsans", "QuartzL", "QuartzOutline",
    "QuartzShadow", "QuartzShadowOutline", "QuartzSecurity", "Rifka", "Certificate", "MLRyuMincho", "MLMediumGothic", "MLCenturyBold",
    "MLHelveticaMedium", "MLHelvetica", "MLOptima", "PWSClassic", "PWSModern", "ClassicR90", "ClassicR270", "ModernR90", "ModernR270",
    "Gaiji1", "Gaiji2", "NewClassic", "NewModern", "ClassicMedium", "ClassicHeavy", "ModernMedium", "ModernHeavy", "NewFX1", "NewFX2",
    "T-Sym", "MonotypeArial", "MonotypeBodoni", "MonotypeRockwell", "MonotypeBaskerville", "MonotypeNewBerolina", "MonotypeGaramond",
];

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
    let roman = ["-Roman", "-Italic", "-Bold", "-Bold-Italic"];
    let regular = ["-Regular", "-Italic", "-Bold", "-Bold-Italic"];
    let medium = ["-Medium", "-Oblique", "-Bold", "-Bold-Oblique"];
    let light = ["-Light", "-Light-Italic", "-Demi", "-Demi-Italic"];
    match face.number() {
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
        other => (OLDER, plain(NAMES.get(usize::from(other)).unwrap_or(&"UnknownFont"))),
    }
}
