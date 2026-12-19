use super::*;

/// A master's tokens, written as the Xerox encoding writes them.
#[derive(Default)]
struct Master(Vec<u8>);

impl Master {
    fn new() -> Master {
        Master(b"Interpress/Xerox/3.0 ".to_vec())
    }
    fn n(mut self, v: i32) -> Self {
        let x = (v + 4000) as u16;
        self.0.extend([(x >> 8) as u8, x as u8]);
        self
    }
    /// A rational a/b.
    fn r(mut self, a: i32, b: i32) -> Self {
        self.0.extend([0xC0 | seq::RATIONAL, 8]);
        self.0.extend(a.to_be_bytes());
        self.0.extend(b.to_be_bytes());
        self
    }
    fn op(mut self, o: u16) -> Self {
        if o < 32 {
            self.0.push(0x80 | o as u8);
        } else {
            self.0.extend([0xA0 | (o >> 8) as u8, o as u8]);
        }
        self
    }
    fn seq(mut self, kind: u8, d: &[u8]) -> Self {
        self.0.extend([0xC0 | kind, d.len() as u8]);
        self.0.extend(d);
        self
    }
    fn id(self, s: &str) -> Self {
        self.seq(seq::IDENTIFIER, s.as_bytes())
    }
    fn string(self, s: &str) -> Self {
        self.seq(seq::STRING, s.as_bytes())
    }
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
