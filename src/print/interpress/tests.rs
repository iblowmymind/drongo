use super::*;

use super::writer::Master;

fn black(r: &raster::Raster, x0: usize, y0: usize, x1: usize, y1: usize) -> usize {
    (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| r.get(x, y)).count()
}

/// One page: "Hi" in Xerox/XC1-1-1/Modern at 24 points, an inch in and
/// an inch up, and a quarter-inch square below it.
fn hello() -> Vec<u8> {
    use op::*;
    let m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE);
    let m = m.id("Xerox").id("XC1-1-1").id("Modern").n(3).op(MAKEVEC).op(FINDFONT);
    // 24 points in meters: 24 * 0.0254 / 72.
    let m = m.r(254, 30000).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT);
    let m = m.r(254, 10000).r(254, 10000).op(SETXY).string("Hi").op(SHOW);
    let m = m.r(254, 10000).r(127, 10000).r(635, 100000).r(635, 100000).op(MASKRECTANGLE);
    m.op(RBRACE).op(END).0
}

#[test]
fn a_master_with_text_and_a_rectangle_images_both_and_warns_of_the_built_in_face() {
    let r = render(&hello(), &FontLibrary::default(), Medium::LETTER).unwrap();
    assert_eq!(r.pages.len(), 1);
    let p = &r.pages[0];
    assert_eq!((p.width, p.height), (2550, 3300));
    // Device y grows down from the top: an inch up is 3000 dots down.
    // "Hi" at 24 points is about 100 dots wide and 70 tall above the baseline.
    assert!(black(p, 300, 2920, 420, 3000) > 300, "no text");
    assert!(black(p, 300, 2600, 420, 2900) == 0, "text where there is none");
    // The square: an inch in, half an inch up, 75 dots a side.
    assert!(black(p, 302, 3077, 373, 3148) > 70 * 70 - 10, "no rectangle");
    assert!(r.warnings.iter().any(|w| w.contains("xerox/xc1-1-1/modern") && w.contains("built-in face")), "{:?}", r.warnings);
}

#[test]
fn a_font_name_picks_a_built_in_face_by_family_weight_and_slant() {
    use font::Builtin;
    assert_eq!(Builtin::for_name("Xerox/XC1-1-1/Classic", Builtin::Sans), Builtin::Serif);
    assert_eq!(Builtin::for_name("Xerox/XC1-1-1/Classic-Italic", Builtin::Sans), Builtin::SerifItalic);
    assert_eq!(Builtin::for_name("Xerox/PressFonts/TimesRoman-mir", Builtin::Sans), Builtin::SerifItalic);
    assert_eq!(Builtin::for_name("Xerox/PressFonts/Helvetica-brr", Builtin::Serif), Builtin::SansBold);
    assert_eq!(Builtin::for_name("Xerox/XC1-1-1/Modern", Builtin::Serif), Builtin::Sans);
    // A family it does not know is the printer's substitution face.
    assert_eq!(Builtin::for_name("Xerox/XC1-1-1/Unheard", Builtin::Serif), Builtin::Serif);
    // Every printable ASCII character has a glyph.
    assert_eq!(Builtin::Sans.glyphs().len(), 96);
}

#[test]
fn bytes_that_are_not_interpress_are_refused_and_broken_masters_do_not_panic() {
    assert_eq!(render(b"%!PS-Adobe", &FontLibrary::default(), Medium::LETTER).err(), Some(Error::NotInterpress));
    let good = hello();
    let mut seed = 0x1234_5678u32;
    for _ in 0..300 {
        let mut b = good.clone();
        for _ in 0..4 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let i = 21 + (seed as usize >> 8) % (b.len() - 21);
            b[i] = (seed >> 16) as u8;
        }
        let _ = render(&b, &FontLibrary::default(), Medium::LETTER);
        let _ = render(&b[..(seed as usize) % b.len()], &FontLibrary::default(), Medium::LETTER);
    }
}


/// A font master as the Xerox print fonts are made: characterMasks a
/// property vector of code and mask, here one character, the XC1-3-3
/// hyphen (167055B), a one-em square.
fn square_font() -> Vec<u8> {
    use op::*;
    let m = Master::new().op(BEGIN).op(LBRACE).id("characterMasks").r(0xEE2D, 1);
    let m = m.op(MAKESIMPLECO).op(LBRACE).n(0).n(0).n(1).n(1).op(MASKRECTANGLE).op(RBRACE);
    m.n(2).op(MAKEVEC).n(2).op(MAKEVEC).op(RBRACE).op(END).0
}

/// A page showing a hyphen (55B) in `font` at 24 points, an inch in and up.
fn hyphen_in(font: &[&str]) -> Vec<u8> {
    use op::*;
    let mut m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE);
    for part in font {
        m = m.id(part);
    }
    let m = m.n(font.len() as i32).op(MAKEVEC).op(FINDFONT);
    let m = m.r(254, 30000).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT);
    let m = m.r(254, 10000).r(254, 10000).op(SETXY).string("-").op(SHOW);
    m.op(RBRACE).op(END).0
}

/// SDS 14 Imaging Basics: a name in XC1-1-1 prints with the same face in
/// XC1-3-3 when only that is installed, with the hyphen's code mapped
/// (MapXC111ToXC133), and no warning: it is the same typeface.
#[test]
fn a_name_in_one_character_code_version_prints_with_the_installed_one() {
    let mut lib = FontLibrary::default();
    assert!(lib.add("Xerox/XC1-3-3/Modern", square_font()));
    let lib = lib.with_substitution("Modern");
    let r = render(&hyphen_in(&["Xerox", "XC1-1-1", "Modern"]), &lib, Medium::LETTER).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert!(black(&r.pages[0], 300, 2900, 400, 3000) > 90 * 90, "the square is the hyphen");
}

/// The lookup order of SDS 14 Imaging Basics (ImagerTypefaceImpl.Create):
/// the name; its face in another character code version, XC1-3-3 first;
/// a PostScript-compatible face of the same design; the substitution
/// font in the weight and slant asked for; nothing past that.
#[test]
fn a_font_name_is_looked_for_in_the_order_sds_looks() {
    use font::Found;
    let lib = |names: &[&str]| {
        let mut l = FontLibrary::default();
        for n in names {
            l.add(n, vec![0]);
        }
        l.with_substitution("Modern")
    };
    let l = lib(&["Xerox/XC1-1-1/Modern-Bold", "Xerox/XC1-2-2/Modern-Bold", "Xerox/XC1-3-3/Modern-Bold", "Xerox/XC1K/Classic"]);
    assert_eq!(l.resolve("xerox/xc1-1-1/modern-bold"), Some(Found::Font("xerox/xc1-1-1/modern-bold".into())));
    assert_eq!(l.resolve("Xerox/XC2/Modern-Bold"), Some(Found::Font("xerox/xc1-3-3/modern-bold".into())), "XC1-3-3 before XC1-2-2");
    assert_eq!(l.resolve("xerox/xc1-1-1/classic"), None, "a Kanji set is not taken for a name that is not Kanji");
    let l = lib(&["Xerox/XC1-3-3/BS-Dutch801-PS", "Xerox/XC2/LT-Times-Roman-PS"]);
    assert_eq!(l.resolve("xerox/xc2/cg-cstimes-roman-ps"), Some(Found::Comparable("xerox/xc1-3-3/bs-dutch801-ps".into())), "the table's last first");
    let l = lib(&["Xerox/XC1-3-3/Modern", "Xerox/XC1-3-3/Modern-Bold-Italic"]);
    assert_eq!(l.resolve("xerox/xc1-1-1/classic-bold-italic"), Some(Found::Substitute("xerox/xc1-3-3/modern-bold-italic".into())));
    assert_eq!(l.resolve("xerox/xc1-1-1/classic"), Some(Found::Substitute("xerox/xc1-3-3/modern".into())));
    assert_eq!(l.resolve("xerox/xc1-1-1/classic-bold"), None, "no Modern-Bold to substitute");
    assert_eq!(FontLibrary::default().resolve("xerox/xc1-1-1/modern"), None);
}

/// MapXC111ToXC133 and MapXC133ToXC111 change the hyphen and nothing else.
#[test]
fn the_character_code_versions_differ_in_the_hyphen() {
    use font::CodeMap;
    assert_eq!(CodeMap::Xc111ToXc133.code(0x2D), 0xEE2D);
    assert_eq!(CodeMap::Xc133ToXc111.code(0xEE2D), 0x2D);
    assert_eq!(CodeMap::Xc111ToXc133.code(0x41), 0x41);
    assert_eq!(CodeMap::Same.code(0x2D), 0x2D);
}


/// The GlobalView CD names its font files three ways (Xerox.XC1-3-3.Modern-
/// Bold-Italic, Xerox.XC1-3-3.Optima.Bold.Italic, Xerox.XC2.LT-Univers-55);
/// each is known by the name a master asks for, the face's parts joined
/// with hyphens as the fonts' own names have them.
#[test]
fn every_font_files_naming_is_found_by_the_name_a_master_asks_for() {
    use font::{key, Found};
    assert_eq!(key("Xerox/XC1-3-3/Optima/Bold/Italic"), "xerox/xc1-3-3/optima-bold-italic");
    assert_eq!(key("Xerox/XC1-3-3/Modern-Bold-Italic"), "xerox/xc1-3-3/modern-bold-italic");
    assert_eq!(key("Xerox/XC1-1-1/Titan/Printwheel/Bold"), "xerox/xc1-1-1/titan-printwheel-bold");
    assert_eq!(key("Xerox/XC2/LT-Univers-55"), "xerox/xc2/lt-univers-55");
    let dir = std::env::temp_dir().join(format!("drongo-fontnames-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["Xerox.XC1-3-3.Optima", "Xerox.XC1-3-3.Optima.Bold", "Xerox.XC1-3-3.Optima.Bold.Italic", "Xerox.XC1-3-3.Modern-Bold", "Xerox.XC2.LT-Univers-55"] {
        std::fs::write(dir.join(f), b"font").unwrap();
    }
    let lib = FontLibrary::load_dir(&dir).with_substitution("Modern");
    let _ = std::fs::remove_dir_all(&dir);
    let found = |n: &str| lib.resolve(n);
    assert_eq!(found("xerox/xc1-1-1/optima"), Some(Found::Font("xerox/xc1-3-3/optima".into())));
    assert_eq!(found("xerox/xc1-1-1/optima-bold"), Some(Found::Font("xerox/xc1-3-3/optima-bold".into())));
    assert_eq!(found("Xerox/XC1-1-1/Optima-Bold-Italic"), Some(Found::Font("xerox/xc1-3-3/optima-bold-italic".into())));
    assert_eq!(found("xerox/xc1-1-1/modern-bold"), Some(Found::Font("xerox/xc1-3-3/modern-bold".into())));
    assert_eq!(found("xerox/xc2/lt-univers-55"), Some(Found::Font("xerox/xc2/lt-univers-55".into())));
}

/// An installed font Drongo cannot draw (neither an Interpress master
/// with character masks nor a printer font of bitmaps) is passed over for the next font SDS would take,
/// here the substitution font, and the job says why.
#[test]
fn a_font_that_cannot_be_drawn_falls_back_like_one_not_installed() {
    let mut lib = FontLibrary::default();
    assert!(lib.add("Xerox/XC1-3-3/Optima", b"not an Interpress master".to_vec()));
    assert!(lib.add("Xerox/XC1-3-3/Modern", square_font()));
    let lib = lib.with_substitution("Modern");
    let r = render(&hyphen_in(&["Xerox", "XC1-1-1", "Optima"]), &lib, Medium::LETTER).unwrap();
    assert!(black(&r.pages[0], 300, 2900, 400, 3000) > 90 * 90, "printed with Modern");
    assert_eq!(
        r.warnings,
        ["font xerox/xc1-1-1/optima is installed as xerox/xc1-3-3/optima, which Drongo cannot draw yet: printed with the substitution font xerox/xc1-3-3/modern"]
    );
}


/// 47 of the GlobalView CD's InterpressPrinterFonts (the PostScript
/// compatible and other licensed faces) carry their character masks as one
/// encrypted sequence of type 14 ("Xerox/LCE"). Such a master is named for
/// what it is, not run short of a value, and prints as a font Drongo cannot
/// draw.
#[test]
fn a_font_with_encrypted_masks_is_named_as_such_and_falls_back() {
    use op::*;
    let enc = Master::new().op(BEGIN).op(LBRACE).id("characterMasks").seq(seq::ENCRYPTED, b"Xerox/LCE \x01\x02");
    let enc = enc.n(2).op(MAKEVEC).op(RBRACE).op(END).0;
    assert!(matches!(font_vector(&enc), Err(Error::Encrypted)));
    let mut lib = FontLibrary::default();
    assert!(lib.add("Xerox/XC1-3-3/Optima", enc));
    let r = render(&hyphen_in(&["Xerox", "XC1-3-3", "Optima"]), &lib, Medium::LETTER).unwrap();
    assert_eq!(r.warnings, ["font xerox/xc1-3-3/optima is installed as xerox/xc1-3-3/optima, which Drongo cannot draw yet: drawn with a built-in face"]);
}

/// A printer font as GlobalView's InterpressPrinterFonts carry them,
/// with one character, "A", in each of `sizes`: (size in micas, side of
/// its square bitmap in dots).  The square sits two dots right of the
/// origin with its bottom on the baseline, and the escapement is 20 dots.
fn printer_font(sizes: &[(u16, u16)]) -> Vec<u8> {
    let mut d = vec![0x00, 0x0c, 0x00, 0x01, 6];
    d.extend(b"OPTIMA");
    d.resize(24, 0);
    let table = 24 + sizes.len() * 22 + 2;
    let mut segments = Vec::new();
    for &(_, side) in sizes {
        let mut s = Vec::new();
        for w in [0, 0, 20, 0, (-i32::from(side)) as u16, 2, side, side] {
            s.extend(w.to_be_bytes());
        }
        // Its bitmap's offset in words from the offsets, just past them.
        s.extend(2u32.to_be_bytes());
        s.extend(((side.div_ceil(16) * 4) << 8 | side).to_be_bytes());
        let row = if side <= 16 { (u16::MAX << (16 - side)).to_be_bytes().to_vec() } else { vec![0xff; usize::from(side.div_ceil(16)) * 2] };
        for _ in 0..side {
            s.extend(&row);
        }
        segments.push(s);
    }
    let mut at = table;
    for (s, &(micas, _)) in segments.iter().zip(sizes) {
        d.extend([0x30, 0x0b, 0x01, 0x00, b'A', b'A']);
        d.extend(micas.to_be_bytes());
        d.extend(5400u16.to_be_bytes());
        d.extend((at as u32 / 2).to_be_bytes());
        d.extend((s.len() as u32 / 2).to_be_bytes());
        d.extend(3000u16.to_be_bytes());
        d.extend(0u16.to_be_bytes());
        at += s.len();
    }
    d.extend([0, 0]);
    for s in segments {
        d.extend(s);
    }
    d
}

/// A page showing "A" in Xerox/XC1-1-1/Optima at `points`, an inch in
/// and up, then "A" again.
fn optima_at(points: i32) -> Vec<u8> {
    use op::*;
    let m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE);
    let m = m.id("Xerox").id("XC1-1-1").id("Optima").n(3).op(MAKEVEC).op(FINDFONT);
    let m = m.r(254 * points, 720_000).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT);
    let m = m.r(254, 10000).r(254, 10000).op(SETXY).string("AA").op(SHOW);
    m.op(RBRACE).op(END).0
}

/// The licensed faces, Printwheel, Terminal and the other printer fonts
/// on the GlobalView CD are character bitmaps, not Interpress masters:
/// they print with their own bitmaps, not a substitute.
#[test]
fn a_printer_font_prints_with_its_own_bitmaps() {
    let mut lib = FontLibrary::default();
    assert!(lib.add("Xerox/XC1-3-3/Optima", printer_font(&[(423, 4)])));
    assert!(lib.add("Xerox/XC1-3-3/Modern", square_font()));
    let lib = lib.with_substitution("Modern");
    let r = render(&optima_at(12), &lib, Medium::LETTER).unwrap();
    assert_eq!(r.warnings, Vec::<String>::new());
    let p = &r.pages[0];
    // Each "A" is a 4-dot square two dots in, on the baseline; the second
    // is 20 dots on.
    assert_eq!(black(p, 290, 2980, 340, 3010), 32);
    assert_eq!(black(p, 302, 2996, 306, 3000), 16);
    assert_eq!(black(p, 322, 2996, 326, 3000), 16);
}

/// A printer font holds several sizes; a character prints with the
/// bitmap of the size nearest the one shown, scaled to it.
#[test]
fn a_printer_font_prints_with_the_size_nearest_the_one_shown() {
    let mut lib = FontLibrary::default();
    assert!(lib.add("Xerox/XC1-3-3/Optima", printer_font(&[(423, 4), (847, 20)])));
    let at = |points| {
        let r = render(&optima_at(points), &lib, Medium::LETTER).unwrap();
        black(&r.pages[0], 290, 2900, 400, 3010)
    };
    assert_eq!(at(12), 2 * 16);
    assert_eq!(at(24), 2 * 400);
    // 22 points is nearest the 24-point bitmaps, drawn a little smaller.
    let n = at(22);
    assert!((2 * 300..2 * 400).contains(&n), "{n}");
}

/// Dots of `d` in a region counted up from the bottom of a Letter page,
/// as the master's coordinates count.
fn dots(r: &raster::Raster, d: raster::Dot, x0: usize, y0: usize, x1: usize, y1: usize) -> usize {
    (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| r.at(x, r.height - 1 - y) == d).count()
}

/// One page: a 240-dot square from (30, 30) dots, in the color `color`
/// leaves on the stack.
fn square_in(color: impl FnOnce(Master) -> Master) -> Vec<u8> {
    use op::*;
    let m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE);
    let m = color(m).n(13).op(ISET);
    // 0.1 inch in, 0.8 inch a side.
    let m = m.r(254, 100000).r(254, 100000).r(2032, 100000).r(2032, 100000).op(MASKRECTANGLE);
    m.op(RBRACE).op(END).0
}

/// `[Xerox, RGBLinear]` with sWhite 255, sBlack 0, no map and no hints,
/// applied to `rgb`.
fn rgb(m: Master, [r, g, b]: [i32; 3]) -> Master {
    use op::*;
    let m = m.n(r).n(g).n(b).n(3).op(MAKEVEC);
    let m = m.n(255).n(0).n(0).n(0).n(4).op(MAKEVEC).id("Xerox").id("RGBLinear").n(2).op(MAKEVEC).op(FINDCOLORMODELOPERATOR).op(DO);
    m.op(DO)
}

fn on(master: &[u8], c: Option<crate::print::highlight4850::HighlightColor>) -> raster::Raster {
    let mut r = render_on(master, &FontLibrary::default(), Medium::LETTER, c.map(|c| c.ink())).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    r.pages.remove(0)
}

#[test]
fn a_red_square_prints_in_highlight_toner_on_a_red_4850_in_black_on_a_blue_one_and_gray_on_the_4045() {
    use crate::print::highlight4850::HighlightColor;
    use raster::Dot;
    let m = square_in(|m| rgb(m, [255, 0, 0]));
    let red = on(&m, Some(HighlightColor::Red));
    assert!(dots(&red, Dot::Highlight, 40, 40, 260, 260) > 220 * 220 * 95 / 100);
    assert_eq!(dots(&red, Dot::Highlight, 300, 300, 400, 400), 0);
    // Red has no blue in it: on blue toner it is its darkness in black,
    // as on a black-only printer.
    let blue = on(&m, Some(HighlightColor::Blue));
    assert_eq!(dots(&blue, Dot::Highlight, 40, 40, 260, 260), 0);
    let mono = on(&m, None);
    assert_eq!(dots(&blue, Dot::Black, 40, 40, 260, 260), dots(&mono, Dot::Black, 40, 40, 260, 260));
    let k = dots(&mono, Dot::Black, 40, 40, 264, 264) as f64 / (224.0 * 224.0);
    assert!((k - 0.747).abs() < 0.02, "red as gray: {k}");
}

#[test]
fn a_highlight_linear_color_prints_its_black_and_highlight_amounts_in_any_highlight_toner() {
    use crate::print::highlight4850::HighlightColor;
    use op::*;
    use raster::Dot;
    // [sWhite 100, sBlack 0, no map, base white, highlight red, no hints]
    // at [base 25, highlight 50]: a quarter white, half highlight, a
    // quarter black.
    let m = square_in(|m| {
        let m = m.n(25).n(50).n(2).op(MAKEVEC).n(100).n(0).n(0);
        let m = m.id("Xerox").id("Solid").id("White").n(3).op(MAKEVEC).op(FINDCOLOR).id("Xerox").id("Solid").id("Red").n(3).op(MAKEVEC).op(FINDCOLOR);
        m.n(0).n(6).op(MAKEVEC).id("Xerox").id("HighlightLinear").n(2).op(MAKEVEC).op(FINDCOLORMODELOPERATOR).op(DO).op(DO)
    });
    let p = on(&m, Some(HighlightColor::Green));
    let n = 224.0 * 224.0;
    let (k, h) = (dots(&p, Dot::Black, 40, 40, 264, 264) as f64 / n, dots(&p, Dot::Highlight, 40, 40, 264, 264) as f64 / n);
    assert!((k - 0.25).abs() < 0.02 && (h - 0.5).abs() < 0.02, "{k} {h}");
}

#[test]
fn the_named_highlight_color_is_all_highlight_toner() {
    use crate::print::highlight4850::HighlightColor;
    use op::*;
    use raster::Dot;
    let m = square_in(|m| m.id("Xerox").id("Highlight").n(2).op(MAKEVEC).op(FINDCOLOR));
    let p = on(&m, Some(HighlightColor::Blue));
    assert_eq!(dots(&p, Dot::Highlight, 40, 40, 264, 264), 224 * 224);
}

#[test]
fn a_sampled_color_prints_each_pixel_through_its_color_operator_on_a_highlight_printer() {
    use crate::print::highlight4850::HighlightColor;
    use op::*;
    use raster::Dot;
    // One red pixel an inch square, laid on the page from its corner.
    let m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE);
    let m = m.n(1).n(1).n(3).n(255).n(1).r(254, 10000).op(SCALE).n(255).n(0).n(0).n(3).op(MAKEVEC).op(MAKEPIXELARRAY);
    let m = m.n(1).op(SCALE);
    let m = m.n(255).n(0).n(0).n(0).n(4).op(MAKEVEC).id("Xerox").id("RGBLinear").n(2).op(MAKEVEC).op(FINDCOLORMODELOPERATOR).op(DO);
    let m = m.op(SETSAMPLEDCOLOR);
    let m = m.r(254, 100000).r(254, 100000).r(2032, 100000).r(2032, 100000).op(MASKRECTANGLE).op(RBRACE).op(END).0;
    let p = on(&m, Some(HighlightColor::Red));
    assert!(dots(&p, Dot::Highlight, 40, 40, 260, 260) > 220 * 220 * 95 / 100);
}

#[test]
fn a_black_and_white_page_prints_the_same_on_the_4850_as_on_the_4045() {
    use crate::print::highlight4850::HighlightColor;
    let mono = render(&hello(), &FontLibrary::default(), Medium::LETTER).unwrap();
    let hl = render_on(&hello(), &FontLibrary::default(), Medium::LETTER, Some(HighlightColor::Red.ink())).unwrap();
    assert_eq!(mono.pages[0].bits, hl.pages[0].bits);
    assert!(hl.pages[0].highlight.as_ref().unwrap().iter().all(|&b| b == 0));
}

