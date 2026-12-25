use super::*;

use super::raster::{Colors, Raster};
use super::writer::Master;

/// What a master made: its pages and what the printer had to approximate.
#[derive(Debug)]
struct Rendered {
    pages: Vec<Raster>,
    warnings: Vec<String>,
}

fn render_in(colors: Colors, master: &[u8], fonts: &FontLibrary, medium: Medium) -> Result<Rendered> {
    render_canvas(colors, CanvasPixels::AsSent, master, fonts, medium)
}

fn render_canvas(colors: Colors, canvas: CanvasPixels, master: &[u8], fonts: &FontLibrary, medium: Medium) -> Result<Rendered> {
    let mut pages = Vec::new();
    super::render(master, fonts, medium, colors, canvas, &mut |p| pages.push(p)).map(|warnings| Rendered { pages, warnings: warnings.iter().map(Warning::to_string).collect() })
}

fn render(master: &[u8], fonts: &FontLibrary, medium: Medium) -> Result<Rendered> {
    render_in(Colors::Black, master, fonts, medium)
}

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

/// A master of a Star from before 1985 asks for XC82-0-0, which has Greek
/// and the letters with accents at other codes.
#[test]
fn a_master_in_the_character_codes_of_1982_prints_its_own_letters() {
    let shown = |name: &str, code: u16| {
        use op::*;
        let mut lib = FontLibrary::default();
        assert!(lib.add("Xerox/XC1-3-3/Optima", printer_font_of(0xF1B0, &[(423, 4)])));
        let master = page(|m| {
            let m = m.id("Xerox").id(name).id("Optima").n(3).op(MAKEVEC).op(FINDFONT);
            m.n(50).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT).n(100).n(100).op(SETXY).codes(&[code]).op(SHOW)
        });
        ink(&render(&master, &lib, Medium::LETTER).unwrap().pages[0], 102, 100, 4, 4)
    };
    assert_eq!(shown("XC82-0-0", 0xF151), 16, "e grave");
    assert_eq!(shown("XC1-1-1", 0xF1B0), 16);
    use font::CodeMap::Xc82ToXc1;
    assert_eq!([0x2621, 0x2638, 0x2650, 0xF1D3, 0xF3D4, 0x41, 0x2121].map(|c| Xc82ToXc1.code(c)), [0x2641, 0x265D, 0x2673, 0xF1E1, 0xF1CC, 0x41, 0x2121]);
}

/// A built-in face's hyphen is the one hyphen of every version.
#[test]
fn a_built_in_face_shows_the_hyphen_of_every_character_code_version() {
    for (name, code) in [("XC1-1-1", 0x2D), ("XC1-3-3", 0xEE2D)] {
        use op::*;
        let (r, warnings) = said(|m| {
            let m = m.id("Xerox").id(name).id("Optima").n(3).op(MAKEVEC).op(FINDFONT);
            m.n(50).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT).n(100).n(100).op(SETXY).codes(&[code]).op(SHOW)
        });
        assert!(ink(&r, 100, 100, 50, 50) > 0, "{name}");
        assert!(!warnings.iter().any(|w| w.contains("boxes")), "{name}: {warnings:?}");
    }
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
    assert!(font_vector(&enc).unwrap_err().to_string().contains("encrypted"));
    assert!(font::is_encrypted(&enc));
    let wrapped = crate::pcfa::write(&crate::pcfa::Item { name: b"Optima".to_vec(), file_type: 4499, data: enc.clone(), ..Default::default() }, 3_000_000_000);
    assert!(font::is_encrypted(&wrapped), "as copied from the CD");
    let mut lib = FontLibrary::default();
    assert!(lib.add("Xerox/XC1-3-3/Optima", enc));
    let r = render(&hyphen_in(&["Xerox", "XC1-3-3", "Optima"]), &lib, Medium::LETTER).unwrap();
    assert_eq!(r.warnings, ["font xerox/xc1-3-3/optima is installed, but Drongo cannot draw it yet: drawn with a built-in face"]);
}

/// A printer font as GlobalView's InterpressPrinterFonts carry them,
/// with one character, "A", in each of `sizes`: (size in micas, side of
/// its square bitmap in dots).  The square sits two dots right of the
/// origin with its bottom on the baseline, and the escapement is 20 dots.
fn printer_font(sizes: &[(u16, u16)]) -> Vec<u8> {
    printer_font_of(u16::from(b'A'), sizes)
}

/// The same with the character `code`.
fn printer_font_of(code: u16, sizes: &[(u16, u16)]) -> Vec<u8> {
    let [set, code] = code.to_be_bytes();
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
        d.extend([0x30, 0x0b, 0x01, 0x00, code, code]);
        d.extend(micas.to_be_bytes());
        d.extend(5400u16.to_be_bytes());
        d.extend((at as u32 / 2).to_be_bytes());
        d.extend((s.len() as u32 / 2).to_be_bytes());
        d.extend(3000u16.to_be_bytes());
        d.extend((u16::from(set) * 10).to_be_bytes());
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

/// A document names one font for its letters and its kanji; the kanji are
/// in the face's XC1K fonts, a file a size.
#[test]
fn a_faces_japanese_characters_come_from_its_xc1k_fonts() {
    use op::*;
    let shown = |code: u16, table: bool| {
        let mut lib = FontLibrary::default();
        assert!(lib.add("Xerox/XC1-3-3/Modern", square_font()));
        let mut install = |name: &str, code, side| assert!(lib.add(&format!("Xerox/XC1K/{name}"), printer_font_of(code, &[(423, side)])));
        install("Modern+Japanese/12Point", 0x2421, 4);
        install("Modern+Japanese/14Point", 0x3412, 6);
        install("Classic+Japanese/12Point", 0x2422, 8);
        if table {
            assert!(lib.add("Xerox/XC1K/Kanji", format!("XC1K kanji\n{}", "3412 ".repeat(2965)).into_bytes()));
        }
        let m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE);
        let m = m.id("Xerox").id("XC1-1-1").id("Modern-Bold").n(3).op(MAKEVEC).op(FINDFONT);
        let m = m.r(254 * 12, 720_000).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT);
        let m = m.r(254, 10000).r(254, 10000).op(SETXY).codes(&[code]).op(SHOW).op(RBRACE).op(END).0;
        let r = render(&m, &lib.with_substitution("Modern"), Medium::LETTER).unwrap();
        (black(&r.pages[0], 302, 2980, 310, 3000), r.warnings.into_iter().filter(|w| w.contains("kanji") || w.contains("character")).collect::<Vec<_>>())
    };
    assert_eq!(shown(0x2421, false), (16, vec![]), "a kana");
    assert_eq!(shown(0x3021, true), (36, vec![]), "a kanji");
    let (_, told) = shown(0x3021, false);
    assert!(told[0].contains("Xerox/XC1K/Kanji"), "{told:?}");
    assert!(shown(0x2422, true).1[0].contains("printed as boxes"), "Classic's are not Modern's");
}

/// Half an em, the width of a character the font has not got, is not the
/// width of the mark printed for it (`ImagerCDTypefaceImpl.CDEscapement`).
#[test]
fn a_character_a_printer_font_has_not_got_moves_half_an_em() {
    let mut lib = FontLibrary::default();
    assert!(lib.add("Xerox/XC1-3-3/Optima", printer_font_of(0xF0CA, &[(423, 4)])));
    let p = render(&optima_at(12), &lib, Medium::LETTER).unwrap().pages.remove(0);
    // The mark is 20 dots wide, half an em 25.
    assert_eq!((black(&p, 302, 2996, 306, 3000), black(&p, 327, 2996, 331, 3000), black(&p, 290, 2980, 340, 3010)), (16, 16, 32));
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

/// The color of the dot (`x`, `y`) dots from the bottom left corner.
fn color_at(r: &Raster, x: usize, y: usize) -> [u8; 3] {
    r.rgb(x, r.height - 1 - y)
}

/// One page of `body`, its coordinates in dots from the bottom left.
fn page(body: impl FnOnce(Master) -> Master) -> Vec<u8> {
    use op::*;
    let m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE);
    body(m.r(254, 3_000_000).op(SCALE).op(CONCATT)).op(RBRACE).op(END).0
}

fn printed(colors: Colors, master: &[u8]) -> Raster {
    let mut r = render_in(colors, master, &FontLibrary::default(), Medium::LETTER).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    r.pages.remove(0)
}

fn name(m: Master, parts: [&str; 2]) -> Master {
    m.id(parts[0]).id(parts[1]).n(2).op(op::MAKEVEC)
}

/// Leaves the `[Xerox, RGBLinear]` operator with sWhite 255, sBlack 0, no
/// map and no hints.
fn rgb_operator(m: Master) -> Master {
    use op::*;
    name(m.n(255).n(0).n(0).n(0).n(4).op(MAKEVEC), ["Xerox", "RGBLinear"]).op(FINDCOLORMODELOPERATOR).op(DO)
}

/// Sets the color to an RGB color, each 0 to 255.
fn rgb(m: Master, [r, g, b]: [i32; 3]) -> Master {
    use op::*;
    rgb_operator(m.n(r).n(g).n(b).n(3).op(MAKEVEC)).op(DO).n(13).op(ISET)
}

fn rectangle(m: Master, x: i32, y: i32, w: i32, h: i32) -> Master {
    m.n(x).n(y).n(w).n(h).op(op::MASKRECTANGLE)
}

#[test]
fn a_color_prints_as_itself_in_full_color_and_as_its_darkness_in_black() {
    let m = page(|m| rectangle(rgb(m, [255, 0, 0]), 30, 30, 240, 240));
    let full = printed(Colors::Full, &m);
    assert_eq!((color_at(&full, 40, 40), color_at(&full, 300, 300)), ([255, 0, 0], [255; 3]));
    let mono = printed(Colors::Black, &m);
    let k = black(&mono, 40, 3300 - 264, 264, 3300 - 40) as f64 / (224.0 * 224.0);
    assert!((k - 0.747).abs() < 0.02, "red as gray: {k}");
}

#[test]
fn what_is_printed_later_covers_what_is_under_it_whatever_the_colors() {
    let m = page(|m| {
        let m = rectangle(rgb(m, [0, 0, 255]), 0, 0, 100, 100);
        let m = rectangle(rgb(m, [255, 255, 0]), 50, 0, 100, 100);
        rectangle(m.n(0).op(op::SETGRAY), 70, 0, 10, 100)
    });
    let p = printed(Colors::Full, &m);
    assert_eq!([20, 60, 75, 120].map(|x| color_at(&p, x, 50)), [[0, 0, 255], [255, 255, 0], [255; 3], [255, 255, 0]]);
}

/// A 2 by 2 pixel array of RGB pixels, each 10 dots a side: from the
/// bottom, red and green, then blue and white.
fn four_colors(m: Master) -> Master {
    use op::*;
    let m = m.n(2).n(2).n(3).n(255).n(1).n(10).op(SCALE);
    let samples = [255, 0, 0, 0, 0, 255, 0, 255, 0, 255, 255, 255];
    let m = samples.iter().fold(m, |m, &s| m.n(s));
    m.n(12).op(MAKEVEC).op(MAKEPIXELARRAY)
}

#[test]
fn a_sampled_color_prints_each_pixel_and_repeats_over_the_page() {
    use op::*;
    let m = page(|m| rectangle(rgb_operator(four_colors(m).n(1).op(SCALE)).op(SETSAMPLEDCOLOR), 0, 0, 100, 100));
    let p = printed(Colors::Full, &m);
    let at = |x, y| color_at(&p, x, y);
    assert_eq!([at(5, 5), at(5, 15), at(15, 5), at(15, 15)], [[255, 0, 0], [0, 0, 255], [0, 255, 0], [255; 3]]);
    assert_eq!([at(45, 65), at(85, 95), at(105, 5)], [[255, 0, 0], [0, 0, 255], [255; 3]]);
}

#[test]
fn a_masters_own_color_operator_colors_a_sampled_color() {
    use op::*;
    // Blue and red changed over: [r, g, b] shown as [b, g, r].
    let m = page(|m| {
        let m = four_colors(m).n(1).op(SCALE).op(MAKESIMPLECO).op(LBRACE).n(5).op(FSET);
        let m = [2, 1, 0].iter().fold(m, |m, &i| m.n(5).op(FGET).n(i).op(GET)).n(3).op(MAKEVEC);
        rectangle(rgb_operator(m).op(DO).op(RBRACE).op(SETSAMPLEDCOLOR), 0, 0, 20, 20)
    });
    let p = printed(Colors::Full, &m);
    assert_eq!((color_at(&p, 5, 5), color_at(&p, 5, 15)), ([0, 0, 255], [255, 0, 0]));
}

#[test]
fn an_image_is_clipped_to_a_curved_outline() {
    use op::*;
    // A circle of radius 100 about (200, 200).
    let m = page(|m| {
        let m = m.n(300).n(200).op(MOVETO).n(100).n(200).n(300).n(200).op(ARCTO).n(1).op(MAKEOUTLINE).op(CLIPOUTLINE);
        rectangle(rgb(m, [0, 255, 0]), 0, 0, 400, 400)
    });
    let p = printed(Colors::Full, &m);
    let green = (0..400).flat_map(|y| (0..400).map(move |x| (x, y))).filter(|&(x, y)| color_at(&p, x, y) == [0, 255, 0]).count() as f64;
    assert!((green / (std::f64::consts::PI * 10_000.0) - 1.0).abs() < 0.005, "{green}");
    assert_eq!([(200, 200), (110, 110), (200, 299)].map(|(x, y)| color_at(&p, x, y)), [[0, 255, 0], [255; 3], [0, 255, 0]]);
}

#[test]
fn a_conic_whose_shape_is_not_from_0_to_1_is_a_master_error() {
    use op::*;
    let told = |shape: i32| {
        let m = page(|m| m.n(0).n(0).op(MOVETO).n(100).n(100).n(200).n(0).n(shape).op(CONICTO).n(1).op(MAKEOUTLINE).op(MASKFILL));
        render_in(Colors::Full, &m, &FontLibrary::default(), Medium::LETTER).unwrap().warnings
    };
    for shape in [-1, 2] {
        let w = told(shape);
        assert!(w.iter().any(|w| format!("{w:?}").contains("shape is not from 0 to 1")), "{shape}: {w:?}");
    }
    assert!([0, 1].iter().all(|&shape| told(shape).is_empty()));
}

#[test]
fn a_rule_thinner_than_a_dot_prints_one_dot_thick() {
    use op::*;
    for tenths in 0..10 {
        let m = page(|m| m.n(10).r(1000 + tenths, 10).n(80).r(3, 10).op(MASKRECTANGLE));
        assert_eq!(black(&printed(Colors::Black, &m), 50, 0, 51, 3300), 1, "at 100.{tenths}");
    }
}

/// CORRECT's body: two squares 10 dots wide with `gap` between them that
/// the printer may adjust, then 10 more; the measure 100.
fn corrected(gap: i32) -> Raster {
    use op::*;
    let square = |m: Master| m.op(MAKESIMPLECO).op(LBRACE).op(TRANS).n(0).n(0).n(10).n(10).op(MASKRECTANGLE).op(RBRACE).op(DOSAVEALL).n(10).op(SETXREL).op(CORRECTMASK);
    let m = page(|m| {
        let m = m.n(100).n(100).op(SETXY).op(CORRECT).op(LBRACE);
        let m = square(square(m).n(gap).op(SPACE));
        m.n(100).n(0).op(SETCORRECTMEASURE).op(RBRACE).op(TRANS).n(0).n(20).n(5).n(5).op(MASKRECTANGLE)
    });
    printed(Colors::Black, &m)
}

#[test]
fn a_line_is_corrected_to_end_where_the_master_says() {
    let row = |r: &Raster, y: usize| (0..400).filter(|&x| r.get(x, r.height - 1 - y)).collect::<Vec<_>>();
    // Set as asked, 20 dots short, and too long (the space gives half,
    // then the squares close up).
    for gap in [80, 60, 100, 200] {
        let r = corrected(gap);
        assert_eq!(row(&r, 105), (100..110).chain(190..200).collect::<Vec<_>>(), "gap {gap}");
        assert_eq!(row(&r, 122), (200..205).collect::<Vec<_>>(), "what follows starts at the measure");
    }
}

/// Two characters `code` of a printer font 20 dots wide with a space 20
/// wide between them, on a line corrected to 100 dots: the columns their
/// 4-dot squares start in.
fn filled_line(code: u16) -> Vec<usize> {
    use op::*;
    let mut lib = FontLibrary::default();
    assert!(lib.add("Xerox/XC1-3-3/Optima", printer_font_of(code, &[(423, 4)])));
    let master = page(|m| {
        let m = m.id("Xerox").id("XC1-3-3").id("Optima").n(3).op(MAKEVEC).op(FINDFONT);
        let m = m.n(50).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT).n(98).n(100).op(SETXY).op(CORRECT).op(LBRACE);
        m.codes(&[code]).op(SHOW).n(20).op(SPACE).codes(&[code]).op(SHOW).n(100).n(0).op(SETCORRECTMEASURE).op(RBRACE)
    });
    let r = render(&master, &lib, Medium::LETTER).unwrap().pages.remove(0);
    let inked: Vec<usize> = (0..400).filter(|&x| r.get(x, r.height - 1 - 101)).collect();
    inked.iter().copied().filter(|x| !inked.contains(&(x - 1))).collect()
}

/// The 40 dots a line is short go to its one space between letters, but
/// to every character as well where a line is Japanese.
#[test]
fn kana_and_kanji_take_their_share_of_what_fills_a_line() {
    assert_eq!(filled_line(u16::from(b'A')), [100, 180]);
    for japanese in [0x2421, 0x3021, 0x2156] {
        let at = filled_line(japanese);
        assert_eq!(at[0], 100);
        assert!((160..175).contains(&at[1]), "{japanese:#x}: {at:?}");
    }
}

#[test]
fn a_black_and_white_page_prints_the_same_on_both_printers() {
    let page = |colors| match render_in(colors, &hello(), &FontLibrary::default(), Medium::LETTER).unwrap().pages.remove(0).into_page(300.0) {
        crate::print::Page::Raster { bits, .. } => bits,
        p => panic!("{p:?}"),
    };
    assert!(page(Colors::Black) == page(Colors::Full));
}

/// GlobalView for UNIX keeps its patterns in the frame of the body that uses
/// them, over the fonts that the page goes on to use.
#[test]
fn what_a_body_stores_in_its_frame_does_not_change_its_callers() {
    use op::*;
    let bodies: [fn(Master) -> Master; 4] =
        [|m| m.op(DOSAVESIMPLEBODY), |m| m.n(1).op(IF), |m| m.n(1).op(IFELSE), |m| m.op(CORRECT)];
    for (i, operator) in bodies.into_iter().enumerate() {
        let m = page(|m| {
            let m = operator(m.n(100).n(0).op(FSET)).op(LBRACE).n(10).n(0).op(FSET).op(RBRACE);
            // IFELSE leaves a value for the next one.
            let m = if i == 2 { m.op(POP) } else { m };
            m.n(0).n(0).n(0).op(FGET).n(100).op(MASKRECTANGLE)
        });
        assert_eq!(color_at(&printed(Colors::Full, &m), 50, 50), [0; 3], "operator {i}");
    }
}

/// Three lines of a picture 5 pixels across, 10 dots a pixel, in samples of
/// `bits` bits, placed by a transformation as wide as `mirror`.
fn small_picture(bits: u8, interleaved: i32, mirror: i32) -> Vec<u8> {
    use op::*;
    page(|m| {
        let m = m.n(3).n(5).n(1).n(1).n(interleaved);
        // Placed as GlobalView for Windows places a canvas or, mirrored, a
        // picture in a document.
        let m = m.n(10 * mirror).n(10).op(SCALE2);
        let m = if mirror < 0 { m.n(30).n(0).op(TRANSLATE).op(CONCAT) } else { m };
        let line: &[u8] = if bits == 8 { &[1, 0, 0, 0, 1, 0, 0, 0] } else { &[0b1000_1000, 0, 0, 0] };
        let samples: Vec<u8> = [0, bits, 0, 5].into_iter().chain(line.repeat(3)).collect();
        rectangle(m.seq(seq::PACKED_PIXEL_VECTOR, &samples).op(MAKEPIXELARRAY).n(1).op(SCALE).n(0).op(SETSAMPLEDBLACK), 0, 0, 30, 50)
    })
}

/// Which of the 5 pixels up a column of `small_picture` are black.
fn column(canvas: CanvasPixels, master: &[u8]) -> [bool; 5] {
    let r = render_canvas(Colors::Full, canvas, master, &FontLibrary::default(), Medium::LETTER).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    [5, 15, 25, 35, 45].map(|y| color_at(&r.pages[0], 15, y) == [0; 3])
}

#[test]
fn a_canvas_sent_with_its_neighbours_exchanged_prints_in_order_and_nothing_else_changes() {
    let sent = [true, false, false, false, true];
    let canvas = small_picture(8, 0, 1);
    assert_eq!(column(CanvasPixels::AsSent, &canvas), sent);
    // The fifth pixel changes places with the line's padding.
    assert_eq!(column(CanvasPixels::Exchanged, &canvas), [false, true, false, false, false]);
    for (other, what) in [(small_picture(1, 0, 1), "black and white"), (small_picture(8, 1, 1), "a canvas of GlobalView for UNIX"), (small_picture(8, 0, -1), "a picture in a document")] {
        assert_eq!(column(CanvasPixels::Exchanged, &other), sent, "{what}");
    }
}

/// `master` imaged on a printer that has `files`.
fn with_files(master: &[u8], files: &[(&str, Vec<u8>)]) -> Result<Rendered> {
    let find = |name: &str| files.iter().find(|f| f.0 == name).map(|f| f.1.clone());
    let env = Environment { fonts: &FontLibrary::default(), medium: Medium::LETTER, colors: Colors::Black, canvas: CanvasPixels::AsSent, files: &find, values: &|_, _| None };
    let mut pages = Vec::new();
    image(master, &env, &mut |p| pages.push(p)).map(|w| Rendered { pages, warnings: w.iter().map(Warning::to_string).collect() })
}

fn one_page(body: impl FnOnce(Master) -> Master) -> Vec<u8> {
    use op::*;
    body(Master::new().op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE)).op(RBRACE).op(END).0
}

/// A square inch at (`x`, 1) inches.
fn inch(m: Master, x: i32) -> Master {
    m.r(254 * x, 10000).r(254, 10000).r(254, 10000).r(254, 10000).op(op::MASKRECTANGLE)
}

#[test]
fn an_inserted_file_stands_for_its_tokens_and_a_whole_master_for_its_first_page() {
    use op::*;
    let fragment = inch(Master::new().op(BEGIN), 2).op(END).0;
    // Its preamble sets the frame its page uses.
    let whole = Master::new().op(BEGIN).op(LBRACE).r(254 * 5, 10000).n(1).op(FSET).op(RBRACE).op(LBRACE).n(1).op(FGET).r(254, 10000).r(254, 10000).r(254, 10000).op(MASKRECTANGLE).op(RBRACE).op(LBRACE);
    let whole = inch(whole, 7).op(RBRACE).op(END).0;
    let r = with_files(&one_page(|m| m.seq(seq::INSERT_FILE, b"FRM>A").seq(seq::INSERT_FILE, b"XCS>B")), &[("FRM>A", fragment), ("XCS>B", whole)]).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let y = (3300 - 600, 3300 - 300);
    let at = |x: usize| black(&r.pages[0], x * 300, y.0, x * 300 + 300, y.1);
    assert_eq!((r.pages.len(), at(2), at(5), at(7)), (1, 90_000, 90_000, 0));
}

#[test]
fn an_inserted_master_adds_its_pages_and_one_not_there_is_a_master_error() {
    use op::*;
    let around = |name: &[u8]| Master::new().op(BEGIN).op(LBRACE).op(RBRACE).seq(seq::INSERT_MASTER, name).op(LBRACE).op(RBRACE).op(END).0;
    let files = [("XCS>Cover", one_page(|m| inch(m, 1)))];
    assert_eq!(with_files(&around(b"XCS>Cover"), &files).unwrap().pages.len(), 2);
    assert!(matches!(with_files(&around(b"XCS>None"), &files), Err(Error::Master(Code::File, _))));
    assert!(matches!(with_files(&one_page(|m| m.seq(seq::INSERT_MASTER, b"XCS>Cover")), &files), Err(Error::Master(Code::File, _))));
}

#[test]
fn a_file_that_inserts_itself_or_ends_the_page_it_is_in_is_refused() {
    use op::*;
    let page = one_page(|m| m.seq(seq::INSERT_FILE, b"A"));
    let itself = Master::new().op(BEGIN).seq(seq::INSERT_FILE, b"A").op(END).0;
    assert!(matches!(with_files(&page, &[("A", itself)]), Err(Error::Limit(_))));
    let ends = Master::new().op(BEGIN).op(RBRACE).op(LBRACE).op(END).0;
    assert!(matches!(with_files(&page, &[("A", ends)]), Err(Error::Malformed(_))));
}

#[test]
fn an_image_file_is_imaged_by_the_printing_utility_that_follows_it() {
    use op::*;
    // A picture 32 by 32, all black, an inch square two inches in: what an
    // IMG file leaves on the stack, then LIB>ILF.
    let img = |m: Master| {
        let m = m.r(254, 10000).op(SCALE).r(508, 10000).r(254, 10000).op(TRANSLATE).op(CONCAT);
        let m = m.n(32).n(32).n(0).n(0).n(0).n(300).n(1);
        let mut packed = vec![0, 1, 0, 32];
        packed.extend([0xff; 128]);
        m.seq(seq::PACKED_PIXEL_VECTOR, &packed).n(4837)
    };
    let img = img(Master::new().op(BEGIN)).op(END).0;
    let master = one_page(|m| m.seq(seq::INSERT_FILE, b"IMG>P").seq(seq::INSERT_FILE, b"LIB>ILF"));
    let r = with_files(&master, &[("IMG>P", img), ("LIB>ILF", crate::print::pages::image_utility())]).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert!(black(&r.pages[0], 600, 2700, 900, 3000) > 89_000, "{}", black(&r.pages[0], 0, 0, 2550, 3300));
    // After a form, only the transformation is there to drop.
    let form = one_page(|m| m.n(1).seq(seq::INSERT_FILE, b"LIB>ILF"));
    assert!(with_files(&form, &[("LIB>ILF", crate::print::pages::image_utility())]).unwrap().warnings.is_empty());
}

#[test]
fn a_sheet_too_large_for_300_dots_an_inch_is_imaged_at_fewer() {
    let dpi = |name| Medium::from(crate::print::Paper::parse(name).unwrap()).dpi();
    assert_eq!((dpi("Letter"), dpi("A2")), (DPI, DPI));
    let a0 = Medium::from(crate::print::Paper::parse("A0").unwrap());
    let dots = a0.width * a0.height / (METERS_PER_INCH * METERS_PER_INCH) * a0.dpi() * a0.dpi();
    assert!(a0.dpi() < DPI && dots <= MAX_DOTS * 1.001);
}

#[test]
fn rolling_none_does_nothing_and_rolling_past_the_depth_is_an_error() {
    // Xerox's LIB>ILF rolls `count - 10` things by one, none under an old picture.
    let with = |depth| with_files(&one_page(|m| m.n(7).n(depth).n(1).op(op::ROLL).op(op::POP)), &[]).unwrap().warnings;
    assert!(with(0).is_empty(), "{:?}", with(0));
    assert!(with(1).is_empty());
    let two = with_files(&one_page(|m| m.n(7).n(1).n(2).op(op::ROLL).op(op::POP)), &[]).unwrap().warnings;
    assert_eq!(two, ["page 1: master error: ROLL past its depth"]);
}

/// What `body` prints and what is said of it, its coordinates in dots from
/// the bottom left.
fn said(body: impl FnOnce(Master) -> Master) -> (Raster, Vec<String>) {
    let mut r = render(&page(body), &FontLibrary::default(), Medium::LETTER).unwrap();
    (r.pages.remove(0), r.warnings)
}

/// The dots in the box from (`x`, `y`), `w` by `h`, from the bottom left.
fn ink(r: &Raster, x: usize, y: usize, w: usize, h: usize) -> usize {
    black(r, x, r.height - y - h, x + w, r.height - y)
}

#[test]
fn a_trapezoid_takes_its_corners_in_the_standards_order_and_is_not_twisted() {
    // 100 wide at the bottom, 300 at the top, 200 high; then on its side.
    let (upright, _) = said(|m| [200, 100, 300, 400, 300, 100].iter().fold(m, |m, &v| m.n(v)).op(op::MASKTRAPEZOIDX));
    let (sideways, _) = said(|m| [100, 200, 300, 300, 400, 100].iter().fold(m, |m, &v| m.n(v)).op(op::MASKTRAPEZOIDY));
    for (r, what) in [(upright, "X"), (sideways, "Y")] {
        let all = ink(&r, 0, 0, 600, 600);
        assert!(all.abs_diff(40_000) < 500, "MASKTRAPEZOID{what}: {all} dots");
        assert_eq!(ink(&r, 210, 210, 80, 80), 6400, "MASKTRAPEZOID{what} is whole in its middle");
    }
}

#[test]
fn a_token_not_quite_well_formed_is_taken_with_a_warning() {
    let (r, said_so) = said(|m| rectangle(m.id("no such").op(op::POP), 100, 100, 50, 50));
    assert_eq!((ink(&r, 100, 100, 50, 50), said_so.as_slice()), (2500, &["page 1: an identifier that is not spelled as one".to_string()][..]));
    // 100/2 and a byte over.
    let (r, said_so) = said(|m| m.n(100).n(100).seq(seq::RATIONAL, &[100, 2, 9]).n(50).op(op::MASKRECTANGLE));
    assert_eq!((ink(&r, 0, 0, 600, 600), said_so.as_slice()), (2500, &["page 1: a rational of an odd length".to_string()][..]));
}

#[test]
fn a_comments_continuation_is_part_of_the_comment() {
    let master = page(|m| rectangle(m.id("name").seq(seq::COMMENT, b"a note").seq(seq::CONTINUED, b" going on").id("name").op(op::EQ).n(100).op(op::MUL).n(0).op(op::EXCH).n(50).n(50).op(op::MASKRECTANGLE), 0, 0, 1, 1));
    let r = render(&master, &FontLibrary::default(), Medium::LETTER).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    // At (0, 100): the two names are the same.
    assert_eq!(ink(&r.pages[0], 0, 100, 50, 50), 2500);
}

#[test]
fn a_pixel_array_short_of_samples_is_imaged_without_them() {
    use op::*;
    let (r, said_so) = said(|m| {
        let m = m.n(100).op(SCALE).op(CONCATT);
        // Two by two, three samples of ones.
        m.n(2).n(2).n(1).n(1).n(1).n(1).op(SCALE).n(1).n(1).n(1).n(3).op(MAKEVEC).op(MAKEPIXELARRAY).op(MASKPIXEL)
    });
    assert_eq!((ink(&r, 0, 0, 200, 200), said_so.as_slice()), (30_000, &["page 1: a pixel array of 4 samples is given 3".to_string()][..]));
}

#[test]
fn an_outline_can_be_filled_by_parity_whatever_it_says_itself() {
    use op::*;
    let ring = |fill| {
        said(|m| {
            let square = |m: Master, at: i32, to: i32| m.n(at).n(at).op(MOVETO).n(to).op(LINETOX).n(to).op(LINETOY).n(at).op(LINETOX);
            square(square(m, 100, 400), 200, 300).n(2).op(MAKEOUTLINE).op(fill)
        })
    };
    let (whole, _) = ring(MASKFILL);
    let (parity, warnings) = ring(MASKFILLPARITY);
    assert_eq!((ink(&whole, 0, 0, 600, 600), ink(&parity, 0, 0, 600, 600), warnings.len()), (90_000, 80_000, 0));
}

/// Leaves a font of one character, "A", a one-em square `metrics` say more
/// of, scaled to 100 dots.
fn block_font(m: Master, metrics: &[(&str, i32)], more: impl FnOnce(Master) -> Master) -> Master {
    use op::*;
    let m = m.id("characterMasks").n(65).op(MAKESIMPLECO).op(LBRACE).n(0).n(0).n(1).n(1).op(MASKRECTANGLE).op(RBRACE).n(2).op(MAKEVEC);
    let m = widths(m.id("characterMetrics"), metrics);
    let m = more(m).op(COUNT).op(MAKEVEC);
    m.op(MAKEFONT)
}

fn widths(m: Master, metrics: &[(&str, i32)]) -> Master {
    let each = metrics.iter().fold(m.n(65), |m, (name, v)| m.id(name).n(*v));
    each.n(metrics.len() as i32 * 2).op(op::MAKEVEC).n(2).op(op::MAKEVEC)
}

/// Sets the font on the stack, at 100 dots to the em.
fn set_font(m: Master) -> Master {
    use op::*;
    m.n(100).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT)
}

#[test]
fn a_string_shown_backward_goes_left_from_where_it_starts() {
    let (r, warnings) = said(|m| set_font(block_font(m, &[("escapementX", 2)], |m| m)).n(900).n(100).op(op::SETXY).string("AA").op(op::SHOWBACKWARD));
    assert_eq!(warnings, [""; 0]);
    assert_eq!((ink(&r, 700, 100, 100, 100), ink(&r, 500, 100, 100, 100), ink(&r, 0, 0, 1200, 600)), (10_000, 10_000, 20_000));
}

#[test]
fn a_characters_reference_point_is_put_at_the_position() {
    let (r, _) = said(|m| set_font(block_font(m, &[("escapementX", 2), ("referenceX", 1), ("referenceY", -1)], |m| m)).n(500).n(100).op(op::SETXY).string("AA").op(op::SHOW));
    assert_eq!((ink(&r, 400, 200, 100, 100), ink(&r, 600, 200, 100, 100), ink(&r, 0, 0, 1200, 600)), (10_000, 10_000, 20_000));
}

#[test]
fn a_font_is_shown_with_the_alternate_metrics_a_master_picks() {
    let shown = |name: &'static str| {
        said(move |m| {
            let m = block_font(m, &[("escapementX", 1)], |m| widths(m.id("alternateCharMetrics").id("wide"), &[("escapementX", 4)]).n(2).op(op::MAKEVEC));
            set_font(m.id(name).op(op::ALTERNATEMETRICS)).n(100).n(100).op(op::SETXY).string("AA").op(op::SHOW)
        })
    };
    let (r, warnings) = shown("wide");
    assert_eq!((ink(&r, 100, 100, 100, 100), ink(&r, 500, 100, 100, 100), warnings.len()), (10_000, 10_000, 0));
    assert_eq!(shown("narrow").1, ["page 1: master error: the font has no alternate metrics of that name"]);
}

#[test]
fn a_character_printed_as_its_fonts_mark_for_a_missing_one_is_told() {
    const TOLD: &str = "characters that a font has not got are printed as its mark for a missing one";
    let shown = |text: &'static str| said(move |m| set_font(block_font(m, &[("escapementX", 1)], |m| m.id("substituteIndex").n(65))).n(100).n(100).op(op::SETXY).string(text).op(op::SHOW));
    let (r, warnings) = shown("BA");
    assert_eq!((ink(&r, 100, 100, 200, 100), warnings), (20_000, vec![TOLD.to_string()]));
    assert_eq!(shown("AA").1, [""; 0]);
}

#[test]
fn a_font_of_a_kanji_set_is_not_too_large_to_install() {
    let mut lib = FontLibrary::default();
    assert!(lib.add("Xerox/XC1K/Classic", vec![0; 17 << 20]));
    assert!(!lib.add("Xerox/XC1K/Modern", vec![0; (32 << 20) + 1]));
}

#[test]
fn a_character_the_font_has_not_got_is_a_box_half_an_em_wide() {
    let (r, warnings) = said(|m| set_font(block_font(m, &[("escapementX", 1)], |m| m)).n(100).n(100).op(op::SETXY).string("BA").op(op::SHOW));
    assert_eq!(warnings, ["characters that a font has not got are printed as boxes"]);
    assert_eq!((ink(&r, 110, 100, 40, 60), ink(&r, 150, 100, 100, 100), ink(&r, 0, 0, 600, 600)), (2400, 10_000, 12_400));
}
