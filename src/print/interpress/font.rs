//! Character faces: Interpress font descriptions (MAKEFONT, or installed
//! print fonts, such as Cedar's `.ipfont` masters), and built-in faces
//! drawn with the Hershey fonts for names the printer has no font for.
//!
//! A face's characters are in character coordinates, one unit an em, x
//! along the baseline and y up; the font's transformation takes them to
//! master coordinates at the current position.

use super::accents;
use super::kanji::{self, Absent, Japanese};
use super::printer_font::PrinterFont;
use super::{font_vector, master, prop, seq, tokens, Class, Code, Interp, Operator, PixelArray, Result, Save, Tf, Tok, Value, Vector};
use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

/// The most installed fonts a printer keeps, and bytes of one.
pub const MAX_FONTS: usize = 2000;
pub const MAX_FONT_BYTES: usize = 32 << 20;

/// A font's file without the NSInterop (PC File Access) wrapping that one
/// copied from the GlobalView CD as it is keeps; Install Font takes it off.
fn unwrapped(file: &[u8]) -> Cow<'_, [u8]> {
    match crate::pcfa::parse(file) {
        Ok(item) if !item.is_dir => Cow::Owned(item.data),
        _ => Cow::Borrowed(file),
    }
}

#[derive(Debug)]
pub enum Face {
    /// No characters (a font nothing could be found for).
    Empty,
    /// Character operators and metrics from a font description, and how
    /// the codes a master shows become the font's codes.
    Masks { masks: Rc<Codes>, metrics: Option<Rc<Codes>>, alternates: Option<Rc<Vector>>, t: Tf, substitute: i64, map: CodeMap },
    /// Character operators that move the position themselves, a font as
    /// Interpress 2.1 has it (XSIS 048404 §4.9.1).
    Operators(Rc<Vector>),
    /// A built-in stroke face, and how the codes a master shows become its
    /// own, those of `Version::Xc111`.
    Stroke(Builtin, CodeMap),
    /// A printer font's bitmaps, the size nearest the one shown, and how
    /// the codes a master shows become the font's codes.
    Printer { font: Rc<PrinterFont>, map: CodeMap },
    /// A face, and the Japanese characters it has not got itself.
    Joined { face: Rc<Face>, japanese: Rc<Japanese> },
}

/// Which way a string is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    Forward,
    /// Each character before the position, which then moves back over it
    /// (SHOWBACKWARD).
    Backward,
}

/// What a character leaves on the page, in its font's coordinates.
enum Mark {
    None,
    /// A font description's operator, its reference point.
    Operator(Rc<Operator>, (f64, f64)),
    Dots(PixelArray),
    Strokes(Builtin, &'static Glyph),
    /// For a character the font has not got: a box, `x` from the left.
    Box { x: f64 },
}

/// The character the Xerox printer fonts have for one that is missing,
/// 360B/312B.
const PRINTER_SUBSTITUTE: u16 = 0xF0CA;

impl Face {
    /// A face from a font description (a property vector).
    pub fn from_vector(fd: Rc<Vector>) -> Face {
        let get = |n: &str| prop(&fd, &Value::Id(n.into()));
        let masks = match (get("charactermasks"), get("operators")) {
            (Some(Value::Vec(v)), _) => Rc::new(Codes::new(v, |x| matches!(x, Value::Op(_)))),
            (_, Some(Value::Vec(v))) => return Face::Operators(v),
            _ => return Face::Empty,
        };
        let metrics = match get("charactermetrics") {
            Some(Value::Vec(v)) => Some(Rc::new(Codes::metrics(v))),
            _ => None,
        };
        let alternates = match get("alternatecharmetrics") {
            Some(Value::Vec(v)) => Some(v),
            _ => None,
        };
        let t = match get("transformation") {
            Some(Value::T(t)) => t,
            _ => Tf::IDENTITY,
        };
        // The character shown for one the font has not got.
        let substitute = match get("substituteindex") {
            Some(Value::Num(n)) => n as i64,
            _ => 0,
        };
        Face::Masks { masks, metrics, alternates, t, substitute, map: CodeMap::Same }
    }

    /// The same characters with the alternate metrics `name`, if the font
    /// has them.
    pub(super) fn with_metrics(&self, name: &Value) -> Option<Face> {
        if let Face::Joined { face, japanese } = self {
            return Some(Face::Joined { face: Rc::new(face.with_metrics(name)?), japanese: japanese.clone() });
        }
        let Face::Masks { masks, alternates: Some(alternates), t, substitute, map, .. } = self else { return None };
        let Some(Value::Vec(metrics)) = prop(alternates, name) else { return None };
        Some(Face::Masks { masks: masks.clone(), metrics: Some(Rc::new(Codes::metrics(metrics))), alternates: None, t: *t, substitute: *substitute, map: *map })
    }

    /// The face of an installed font's file; None if it is of a kind Drongo
    /// cannot draw.
    fn installed(file: &Rc<[u8]>) -> Option<Face> {
        let m: Rc<[u8]> = match unwrapped(file) {
            Cow::Owned(inside) => inside.into(),
            Cow::Borrowed(_) => file.clone(),
        };
        match PrinterFont::parse(m.clone()) {
            Some(p) => Some(Face::Printer { font: Rc::new(p), map: CodeMap::Same }),
            None => font_vector(&m).ok().map(Face::from_vector),
        }
    }

    /// The same characters, shown through `map`.
    fn mapped(&self, map: CodeMap) -> Face {
        match self {
            Face::Masks { masks, metrics, alternates, t, substitute, .. } => Face::Masks { masks: masks.clone(), metrics: metrics.clone(), alternates: alternates.clone(), t: *t, substitute: *substitute, map },
            Face::Empty => Face::Empty,
            Face::Operators(v) => Face::Operators(v.clone()),
            Face::Stroke(b, _) => Face::Stroke(*b, map),
            Face::Printer { font, .. } => Face::Printer { font: font.clone(), map },
            Face::Joined { face, japanese } => Face::Joined { face: Rc::new(face.mapped(map)), japanese: japanese.clone() },
        }
    }

    /// The code since XC1 of the character a master shows as `c`; 0 if it
    /// can be none.
    pub(super) fn standard(&self, c: i64) -> u16 {
        let c = match self {
            Face::Masks { map: map @ CodeMap::Xc82ToXc1, .. } | Face::Stroke(_, map @ CodeMap::Xc82ToXc1) | Face::Printer { map: map @ CodeMap::Xc82ToXc1, .. } => map.code(c),
            Face::Joined { face, .. } => return face.standard(c),
            Face::Empty | Face::Operators(_) | Face::Masks { .. } | Face::Stroke(..) | Face::Printer { .. } => c,
        };
        u16::try_from(c).unwrap_or(0)
    }

    /// Whether the face itself has the character `c`.
    fn has(&self, c: i64) -> bool {
        match self {
            Face::Empty => false,
            Face::Operators(v) => usize::try_from(c - v.lower).ok().is_some_and(|i| matches!(v.items.get(i), Some(Value::Op(_)))),
            Face::Masks { masks, metrics, map, .. } => match metrics {
                Some(m) => matches!(m.get(map.code(c)), Some(Value::Vec(_))),
                None => matches!(masks.get(map.code(c)), Some(Value::Op(_))),
            },
            Face::Stroke(b, map) => stroke(*b, map.code(c)).is_some(),
            Face::Printer { font, map } => u16::try_from(map.code(c)).is_ok_and(|c| font.glyph(c, 1.0).is_some()),
            Face::Joined { face, .. } => face.has(c),
        }
    }

    /// Show the character `code` with `f` at the current position, then
    /// move the position by its escapement, amplified and corrected as its
    /// metrics say (*DOCHAR, §4.9.3).
    pub(super) fn show(&self, me: &mut Interp, f: &super::Font, code: &Value, way: Way) -> Result<()> {
        let Value::Num(c) = code else { return master(Code::Parse, "SHOW of a character code that is not a number") };
        let c = *c as i64;
        let em = {
            let to_device = f.m.then(&me.st.t);
            (to_device.a * to_device.e - to_device.b * to_device.d).abs().sqrt()
        };
        let dots = |(g, em): (Rc<super::printer_font::Glyph>, f64)| (f.m, g.pixel_array(em).map_or(Mark::None, Mark::Dots), Metrics::plain(c, (g.escapement.0 / em, -g.escapement.1 / em)));
        let (to_master, mark, metrics) = match self {
            Face::Joined { face, japanese } => match u16::try_from(c).ok().filter(|_| !face.has(c)).map(|c| japanese.glyph(c, em)) {
                Some(Ok(found)) => dots(found),
                Some(Err(Absent::Uncoded)) => {
                    me.report(Class::AppearanceWarning, Code::Font, "kanji are missing: the printer has Japanese fonts, but not Xerox/XC1K/Kanji, which says where in them each kanji is".into());
                    return face.show(me, f, code, way);
                }
                Some(Err(Absent::Missing)) | None => return face.show(me, f, code, way),
            },
            Face::Empty => return Ok(()),
            // Its characters say themselves where they go.
            Face::Operators(v) => {
                let Some(Value::Op(op)) = usize::try_from(c - v.lower).ok().and_then(|i| v.items.get(i)) else {
                    me.report(Class::AppearanceWarning, Code::Font, "characters that a font has not got are left out".into());
                    return Ok(());
                };
                me.st.t = f.m.then(&me.position());
                return me.call(op, Save::None);
            }
            Face::Masks { masks, metrics, t, substitute, map, .. } => {
                let has = |c: i64| match metrics {
                    Some(m) => matches!(m.get(c), Some(Value::Vec(_))),
                    None => matches!(masks.get(c), Some(Value::Op(_))),
                };
                let own = map.code(c);
                let to_master = t.then(&f.m);
                match [own, *substitute].into_iter().find(|c| has(*c)) {
                    Some(c) => {
                        if c != own {
                            substituted(me);
                        }
                        let (metrics, reference) = Metrics::of(metrics.as_deref(), c);
                        let mark = if let Some(Value::Op(op)) = masks.get(c) { Mark::Operator(op.clone(), reference) } else { Mark::None };
                        (to_master, mark, metrics)
                    }
                    None => (to_master, missing(me, 0.1), Metrics::missing(Correction::None)),
                }
            }
            Face::Printer { font, map } => match u16::try_from(map.code(c)).ok().and_then(|c| font.glyph(c, em)) {
                Some(found) => dots(found),
                None => match font.glyph(PRINTER_SUBSTITUTE, em) {
                    Some(found) => {
                        substituted(me);
                        let (to_master, mark, _) = dots(found);
                        (to_master, mark, Metrics::missing(Correction::None))
                    }
                    None => (f.m, missing(me, 0.05), Metrics::missing(Correction::None)),
                },
            },
            Face::Stroke(b, map) => match stroke(*b, map.code(c)) {
                Some(g) => (f.m, Mark::Strokes(*b, g), Metrics::plain(c, (g.advance, 0.0))),
                None => (f.m, missing(me, 0.05), Metrics::missing(Correction::Mask)),
            },
        };
        let to_device = to_master.then(&me.st.t);
        let back = match way {
            Way::Forward => (0.0, 0.0),
            Way::Backward => to_device.vector(-metrics.escapement.0, -metrics.escapement.1),
        };
        let here = me.position();
        me.st.t = to_master.then(&Tf { c: (here.c + back.0).round(), f: (here.f + back.1).round(), ..here });
        match mark {
            Mark::None => {}
            Mark::Operator(op, (x, y)) => {
                me.st.t = Tf::translate(-x, -y).then(&me.st.t);
                me.call(&op, Save::None)?;
            }
            Mark::Dots(pa) => me.mask_pixel(&pa),
            Mark::Strokes(b, g) => {
                me.st.stroke_width = b.weight();
                me.st.stroke_end = 2.0;
                for s in &g.strokes {
                    me.stroke(s, false);
                }
            }
            Mark::Box { x } => me.rectangle((x, 0.0), 0.4, 0.6),
        }
        me.st.t = to_device;
        let k = if metrics.amplified { me.st.amplify_space } else { 1.0 } * if way == Way::Backward { -1.0 } else { 1.0 };
        let (x, y) = (metrics.escapement.0 * k, metrics.escapement.1 * k);
        // Positions are persistent: they outlive the save around SHOW.
        me.rel(x, y);
        match metrics.correction {
            Correction::Mask => me.correct_mask(),
            Correction::Space => me.correct_space(x, y),
            Correction::None => {}
        }
        Ok(())
    }
}

/// A built-in face's character.
fn stroke(b: Builtin, c: i64) -> Option<&'static Glyph> {
    let c = u16::try_from(c).ok()?;
    let c = accents::letter(c).or(u8::try_from(c).ok())?;
    b.glyphs().get(usize::from(c.wrapping_sub(32)))
}

/// A character is printed as its font's own mark for a missing one; the
/// source warns before it draws that (ImagerFDTypefaceImpl.FDMask).
fn substituted(me: &mut Interp) {
    me.report(Class::AppearanceWarning, Code::Font, "characters that a font has not got are printed as its mark for a missing one".into());
}

/// A character neither its font nor the font's substitute has: a box, as
/// SDS 14 prints it.
fn missing(me: &mut Interp, x: f64) -> Mark {
    me.report(Class::AppearanceWarning, Code::Font, "characters that a font has not got are printed as boxes".into());
    Mark::Box { x }
}

/// A font description's characters by code: a vector indexed by code
/// from its lower bound, or a property vector of code and value pairs, as
/// the Xerox print fonts have them (characterMasks and characterMetrics
/// in Xerox.XC1-3-3.Modern: [41B, mask, 42B, mask, ...]).
#[derive(Debug)]
pub enum Codes {
    Indexed(Rc<Vector>),
    Pairs(HashMap<i64, Value>),
}

impl Codes {
    /// `entry` tells a character's value from a code: a vector whose
    /// items go number, value, number, value is a property vector.
    fn new(v: Rc<Vector>, entry: impl Fn(&Value) -> bool) -> Codes {
        let pairs = v.items.len() >= 2
            && v.items.len().is_multiple_of(2)
            && v.items.chunks(2).all(|p| matches!(p[0], Value::Num(_)) && entry(&p[1]));
        if !pairs {
            return Codes::Indexed(v);
        }
        Codes::Pairs(v.items.chunks(2).filter_map(|p| if let Value::Num(c) = p[0] { Some((c as i64, p[1].clone())) } else { None }).collect())
    }

    /// A font description's characterMetrics.
    fn metrics(v: Rc<Vector>) -> Codes {
        Codes::new(v, |x| matches!(x, Value::Vec(_)))
    }

    /// The codes it holds anything for, lowest first.
    fn codes(&self) -> Vec<i64> {
        match self {
            Codes::Indexed(v) => (0..v.items.len()).filter_map(|i| Some(v.lower + i64::try_from(i).ok()?)).collect(),
            Codes::Pairs(m) => {
                let mut codes: Vec<i64> = m.keys().copied().collect();
                codes.sort_unstable();
                codes
            }
        }
    }

    fn get(&self, c: i64) -> Option<&Value> {
        match self {
            Codes::Indexed(v) => usize::try_from(c - v.lower).ok().and_then(|i| v.items.get(i)),
            Codes::Pairs(m) => m.get(&c),
        }
    }
}

/// How CORRECT may adjust the position after a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Correction {
    Mask,
    Space,
    None,
}

/// A character's metrics.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Metrics {
    escapement: (f64, f64),
    /// A space whose width amplifySpace multiplies.
    amplified: bool,
    correction: Correction,
}

impl Metrics {
    /// From a font description's characterMetrics, each property by its
    /// default if it is not there, and the point its mask is placed by.
    fn of(metrics: Option<&Codes>, c: i64) -> (Metrics, (f64, f64)) {
        let m = metrics.and_then(|m| m.get(c));
        let get = |n: &str| match m {
            Some(Value::Vec(m)) => match prop(m, &Value::Id(n.into())) {
                Some(Value::Num(x)) => Some(x),
                _ => None,
            },
            _ => None,
        };
        let num = |n: &str| get(n).unwrap_or(0.0);
        // Interpress 2.1 has other names and other numbers for the same.
        let old = get("widthx").or(get("widthy")).is_some();
        let metrics = Metrics {
            escapement: if old { (num("widthx"), num("widthy")) } else { (num("escapementx"), num("escapementy")) },
            amplified: num("amplified") != 0.0,
            correction: match (old, num("correction") as i64) {
                (false, 0) | (true, 2) => Correction::Mask,
                (_, 1) => Correction::Space,
                _ => Correction::None,
            },
        };
        (metrics, (num("referencex"), num("referencey")))
    }

    /// For a character the font has not got: half an em.
    fn missing(correction: Correction) -> Metrics {
        Metrics { escapement: (0.5, 0.0), amplified: false, correction }
    }

    /// For a face with widths alone.  The space is its one amplifying
    /// character; Japanese and Chinese ones take up a line's correction as
    /// a space does (`ImagerCDTypefaceImpl.CDAmplified`, `CDCorrection`).
    fn plain(c: i64, escapement: (f64, f64)) -> Metrics {
        let space = c == 0x20;
        Metrics { escapement, amplified: space, correction: if space || is_ideographic(c) { Correction::Space } else { Correction::Mask } }
    }
}

/// Whether a character stands in a square of its own, by its character set:
/// kana, kanji, Chinese, and some of the punctuation between them.
fn is_ideographic(c: i64) -> bool {
    match (c >> 8, c & 0xff) {
        (0x24 | 0x25 | 0x30..=0x7e | 0xa1..=0xd4, _) => true,
        (0x21, c) => matches!(c, 0x21..=0x3c | 0x56..=0x59),
        _ => false,
    }
}

// --- Built-in faces ---

/// A Hershey font, drawn with round-ended strokes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    /// Sans serif (Modern, Helvetica, Gacha, Terminal).
    Sans,
    SansBold,
    /// Serif (Classic, Times, Century).
    Serif,
    SerifItalic,
}

pub struct Glyph {
    /// Em units.
    pub advance: f64,
    pub strokes: Vec<Vec<(f64, f64)>>,
}

/// Hershey units an em has; the baseline is at Hershey y 9 (y grows down).
const HERSHEY_EM: f64 = 32.0;
const HERSHEY_BASELINE: f64 = 9.0;

impl Builtin {
    fn source(self) -> &'static str {
        match self {
            Builtin::Sans => include_str!("hershey/futural.jhf"),
            Builtin::SansBold => include_str!("hershey/futuram.jhf"),
            Builtin::Serif => include_str!("hershey/timesr.jhf"),
            Builtin::SerifItalic => include_str!("hershey/timesi.jhf"),
        }
    }

    /// The stroke width, in ems.
    fn weight(self) -> f64 {
        match self {
            Builtin::SansBold => 0.09,
            _ => 0.06,
        }
    }

    /// The glyphs of codes 32 to 127.
    pub fn glyphs(self) -> &'static [Glyph] {
        static CELLS: [OnceLock<Vec<Glyph>>; 4] = [OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new()];
        CELLS[self as usize].get_or_init(|| parse_hershey(self.source()))
    }

    /// The face for a font's name: its family (or, for a family it does
    /// not know, the printer's substitution face) and weight or slant.
    pub fn for_name(name: &str, substitution: Builtin) -> Builtin {
        let n = name.to_ascii_lowercase();
        let last = n.rsplit('/').next().unwrap_or("");
        let has = |fs: &[&str]| fs.iter().any(|f| n.contains(f));
        let serif = if has(&["helvetica", "modern", "gacha", "terminal", "titan", "futura", "logo", "vintage"]) {
            false
        } else if has(&["times", "classic", "century", "roman", "bodoni", "optima", "palatino", "elite", "pica"]) {
            true
        } else {
            matches!(substitution, Builtin::Serif | Builtin::SerifItalic)
        };
        // Press font faces end in weight, slant, width: "-mir" is italic, "-brr" bold.
        let suffix = last.rsplit('-').next().filter(|s| s.len() == 3 && last.contains('-')).unwrap_or("");
        let bold = n.contains("bold") || suffix.starts_with('b');
        let italic = n.contains("italic") || suffix.as_bytes().get(1) == Some(&b'i');
        match (serif, bold, italic) {
            (true, _, true) => Builtin::SerifItalic,
            (true, _, false) => Builtin::Serif,
            (false, true, _) => Builtin::SansBold,
            (false, false, _) => Builtin::Sans,
        }
    }
}

/// Glyphs in James Hurt's format: per line, a number, a vertex count,
/// the left and right bounds and the vertices as pairs of letters (offset
/// from 'R'), " R" lifting the pen.
fn parse_hershey(src: &str) -> Vec<Glyph> {
    src.lines()
        .filter(|l| l.len() >= 10)
        .map(|l| {
            let b = l.as_bytes();
            let v = |c: u8| f64::from(i32::from(c) - i32::from(b'R'));
            let (left, right) = (v(b[8]), v(b[9]));
            let mut strokes = Vec::new();
            let mut cur: Vec<(f64, f64)> = Vec::new();
            for p in b[10..].as_chunks::<2>().0 {
                if p == b" R" {
                    strokes.push(std::mem::take(&mut cur));
                } else {
                    cur.push(((v(p[0]) - left) / HERSHEY_EM, (HERSHEY_BASELINE - v(p[1])) / HERSHEY_EM));
                }
            }
            strokes.push(cur);
            strokes.retain(|s| !s.is_empty());
            Glyph { advance: (right - left) / HERSHEY_EM, strokes }
        })
        .collect()
}

/// How a code a master shows becomes a code of the font found for it,
/// when the font is of another version of the Xerox Character Code
/// Standard than the name asked for (SDS 14 Imaging Basics,
/// ImagerTypefaceImpl.GetCharMappingProc and ImagerTypefaceJDExtras
/// SetMappingProc).  Between XC1-1-1 and XC1-3-3 one code changes, the
/// hyphen's, 55B in the first and 167055B in the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeMap {
    Same,
    Xc111ToXc133,
    Xc133ToXc111,
    /// From the standard of 1982, by `FROM_XC82`.
    Xc82ToXc1,
}

const XC111_HYPHEN: i64 = 0x2D;
const XC133_HYPHEN: i64 = 0xEE2D;

/// The characters the standard of 1982 has at other codes: the first and
/// last code of a run, and the first's code since (SDS 14 Imaging Basics,
/// XC82ToStandardImpl): Greek, the telephone, and the letters that carry
/// an accent.
const FROM_XC82: [(i64, i64, i64); 37] = [
    (0x2621, 0x2622, 0x2641),
    (0x2623, 0x2625, 0x2644),
    (0x2626, 0x2630, 0x2649),
    (0x2631, 0x2632, 0x2655),
    (0x2633, 0x2638, 0x2658),
    (0x2641, 0x2642, 0x2661),
    (0x2643, 0x2645, 0x2664),
    (0x2646, 0x2650, 0x2669),
    (0x2651, 0x2652, 0x2675),
    (0x2653, 0x2658, 0x2678),
    (0x2660, 0x2660, 0x2626),
    (0x2661, 0x2661, 0x2625),
    (0x2662, 0x2662, 0x2627),
    (0xF07E, 0xF07E, 0x2677),
    (0xF128, 0xF129, 0xF127),
    (0xF131, 0xF134, 0xF1A1),
    (0xF138, 0xF139, 0xF1A7),
    (0xF141, 0xF143, 0xF130),
    (0xF148, 0xF148, 0xF135),
    (0xF151, 0xF153, 0xF1B0),
    (0xF158, 0xF158, 0xF1B5),
    (0xF161, 0xF163, 0xF13E),
    (0xF168, 0xF168, 0xF144),
    (0xF171, 0xF173, 0xF1BE),
    (0xF178, 0xF178, 0xF1C4),
    (0xF1A1, 0xF1A4, 0xF14F),
    (0xF1A8, 0xF1A8, 0xF154),
    (0xF1B1, 0xF1B4, 0xF1CF),
    (0xF1B8, 0xF1B8, 0xF1D4),
    (0xF1C1, 0xF1C3, 0xF15F),
    (0xF1C8, 0xF1C8, 0xF165),
    (0xF1D1, 0xF1D3, 0xF1DF),
    (0xF1D8, 0xF1D8, 0xF1E5),
    (0xF24A, 0xF24A, 0xF12D),
    (0xF25A, 0xF25A, 0xF1AD),
    (0xF3C4, 0xF3C4, 0xF14C),
    (0xF3D4, 0xF3D4, 0xF1CC),
];

impl CodeMap {
    pub fn code(self, c: i64) -> i64 {
        match self {
            CodeMap::Xc111ToXc133 if c == XC111_HYPHEN => XC133_HYPHEN,
            CodeMap::Xc133ToXc111 if c == XC133_HYPHEN => XC111_HYPHEN,
            CodeMap::Xc82ToXc1 => FROM_XC82.iter().find(|(first, last, _)| (*first..=*last).contains(&c)).map_or(c, |(first, _, since)| since + c - first),
            _ => c,
        }
    }

    /// From the version a name asks for to the version of the font found.
    fn between(asked: Version, found: Version) -> CodeMap {
        match (asked, found) {
            (Version::Xc111, Version::Xc133) => CodeMap::Xc111ToXc133,
            (Version::Xc133, Version::Xc111) => CodeMap::Xc133ToXc111,
            (Version::Xc82, Version::Xc111 | Version::Xc133) => CodeMap::Xc82ToXc1,
            _ => CodeMap::Same,
        }
    }
}

/// The character code versions GetCharMappingProc tells apart: XC1-1-1,
/// XC1-3-3 with XC1-2-2, XC1 and XC2 (the same codes), and XC82-0-0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Version {
    Xc82,
    Xc111,
    Xc133,
    Other,
}

impl Version {
    fn of(name: &str) -> Version {
        match name.split('/').nth(1).unwrap_or("") {
            v if v.eq_ignore_ascii_case("xc82-0-0") => Version::Xc82,
            v if v.eq_ignore_ascii_case("xc1-1-1") => Version::Xc111,
            v if ["xc1-3-3", "xc1-2-2", "xc1", "xc2"].iter().any(|x| v.eq_ignore_ascii_case(x)) => Version::Xc133,
            _ => Version::Other,
        }
    }
}

/// The key a font is known by: lower case, and the face's own parts
/// joined with hyphens, so "Xerox/XC1-3-3/Optima/Bold" (a font file named
/// Xerox.XC1-3-3.Optima.Bold, as the GlobalView CD's licensed fonts are)
/// is the "xerox/xc1-3-3/optima-bold" a master asks for, the form the
/// Xerox fonts' own names take ("modern-bold-italic").
pub fn key(name: &str) -> String {
    let n = name.to_ascii_lowercase();
    let mut it = n.splitn(3, '/');
    match (it.next(), it.next(), it.next()) {
        (Some(a), Some(b), Some(c)) => format!("{a}/{b}/{}", c.replace(['/', '.'], "-")),
        _ => n,
    }
}

/// A universal name's three parts: "xerox", the character code version
/// ("xc1-1-1") and the face ("modern-bold"), lower case.
fn parts(name: &str) -> Option<(String, String, String)> {
    let n = key(name);
    let mut it = n.splitn(3, '/');
    let (a, b, c) = (it.next()?, it.next()?, it.next()?);
    (!a.is_empty() && !b.is_empty() && !c.is_empty()).then(|| (a.to_string(), b.to_string(), c.to_string()))
}

/// The PostScript-compatible faces SDS 14 takes for one it has not got
/// (ImagerTypefaceJDExtras.GetComparableFont: its table, each list tried
/// from its last entry).
const COMPARABLE: [(&str, &[&str]); 16] = [
    ("cg-cscourier-medium-ps", &["bs-monospace850-ps", "ad-courier-ps"]),
    ("cg-cscourier-oblique-ps", &["ad-courier-oblique-ps"]),
    ("cg-cscourier-bold-ps", &["bs-monospace850-bold-ps", "ad-courier-bold-ps"]),
    ("cg-cscourier-bold-oblique-ps", &["ad-courier-bold-oblique-ps"]),
    ("cg-cstimes-roman-ps", &["bs-dutch801-ps", "lt-times-roman-ps"]),
    ("cg-cstimes-italic-ps", &["bs-dutch801-italic-ps", "lt-times-italic-ps"]),
    ("cg-cstimes-bold-ps", &["bs-dutch801-bold-ps", "lt-times-bold-ps"]),
    ("cg-cstimes-bold-italic-ps", &["bs-dutch801-bold-italic-ps", "lt-times-bold-italic-ps"]),
    ("cg-cstriumvirate-regular-ps", &["bs-swiss721-ps", "lt-helvetica-ps"]),
    ("cg-cstriumvirate-italic-ps", &["lt-helvetica-oblique-ps"]),
    ("cg-cstriumvirate-bold-ps", &["bs-swiss721-bold-ps", "lt-helvetica-bold-ps"]),
    ("cg-cstriumvirate-bold-italic-ps", &["lt-helvetica-bold-italic-ps"]),
    ("cg-cstriumvirate-condensed-regular-ps", &["lt-helvetica-condensed-ps"]),
    ("cg-cstriumvirate-condensed-italic-ps", &["lt-helvetica-condensed-oblique-ps"]),
    ("cg-cstriumvirate-condensed-bold-ps", &["lt-helvetica-condensed-bold-ps"]),
    ("cg-cstriumvirate-condensed-bold-italic-ps", &["lt-helvetica-condensed-bold-oblique-ps"]),
];

/// How a name came to the font that prints it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// The font of that name, or of that face in another character code
    /// version (the same typeface).
    Font(String),
    /// A PostScript-compatible face of the same design.
    Comparable(String),
    /// The printer's substitution font, in the weight and slant asked for.
    Substitute(String),
}

impl Found {
    fn name(&self) -> &str {
        match self {
            Found::Font(n) | Found::Comparable(n) | Found::Substitute(n) => n,
        }
    }
}

// --- The printer's fonts ---

/// The print fonts installed on a printer: Interpress masters that leave a
/// font description, by universal name ("xerox/xc1-1-1/modern").
#[derive(Clone, Debug, Default)]
pub struct FontLibrary {
    fonts: HashMap<String, Rc<[u8]>>,
    /// The face for families the printer has no font of (Modern or Classic).
    substitution: Option<Builtin>,
    /// The substitution font's family ("Modern"), as Set Default
    /// Substitution Font chose it.
    family: Option<String>,
}

impl FontLibrary {
    /// Install a font master as `name`; false if the library is full or the
    /// master too large.
    pub fn add(&mut self, name: &str, master: Vec<u8>) -> bool {
        if master.len() > MAX_FONT_BYTES || (self.fonts.len() >= MAX_FONTS && !self.fonts.contains_key(&key(name))) {
            return false;
        }
        self.fonts.insert(key(name), master.into());
        true
    }

    /// The fonts in a folder (`print/<printer>/fnt/`): each file a font
    /// whose universal name is its file name with `.` between the name's
    /// parts, as the Print Service lists them ("Xerox.XC1-1-1.Modern"),
    /// less an extension `.ip`, `.ipfont` or `.interpress`.
    pub fn load_dir(dir: &std::path::Path) -> FontLibrary {
        let mut lib = FontLibrary::default();
        for (name, p) in font_files(dir) {
            if let Ok(b) = std::fs::read(&p) {
                lib.add(&name, b);
            }
        }
        lib
    }

    /// The default substitution font: "Classic" (serif) or "Modern".
    pub fn with_substitution(mut self, face: &str) -> FontLibrary {
        self.substitution = Some(if face.eq_ignore_ascii_case("classic") { Builtin::Serif } else { Builtin::Sans });
        self.family = Some(face.to_string());
        self
    }

    /// The installed font a name prints with, looked for as SDS 14's
    /// Imaging Basics looks (ImagerTypefaceImpl.Create, FindTypeface):
    ///
    /// 1. the font of that name;
    /// 2. the same face in another character code version (the raster
    ///    font creator's second pass matches `xerox/xc*/<face>`: a name
    ///    in XC1-1-1 prints with the XC1-3-3 font, its codes mapped);
    /// 3. a PostScript-compatible face of the same design, in either way
    ///    (GetComparableFont);
    /// 4. the substitution font: "Xerox/XC1-3-3/" and the family chosen
    ///    for the printer, with "-Bold" if the name has "-Bold" and
    ///    "-Italic" if it has "-Italic" (SetSubstitutionFont, Create).
    ///
    /// None when not even the substitution font is installed (SDS: "Unable
    /// to find substitute for font").
    pub fn resolve(&self, name: &str) -> Option<Found> {
        self.candidates(name).into_iter().next()
    }

    /// Every installed font a name could print with, in the order above:
    /// a font Drongo cannot draw is passed over for the next.
    pub fn candidates(&self, name: &str) -> Vec<Found> {
        let mut out: Vec<Found> = self.same_faces(name).into_iter().map(Found::Font).collect();
        if let Some((x, v, face)) = parts(name) {
            if let Some((_, alike)) = COMPARABLE.iter().find(|(k, _)| *k == face) {
                for a in alike.iter() {
                    out.extend(self.same_faces(&format!("{x}/{v}/{a}")).into_iter().map(Found::Comparable));
                }
            }
        }
        if let Some(family) = self.family.as_deref() {
            let n = name.to_ascii_lowercase();
            let mut sub = format!("xerox/xc1-3-3/{}", family.to_ascii_lowercase());
            for style in ["-bold", "-italic"] {
                if n.contains(style) {
                    sub.push_str(style);
                }
            }
            out.extend(self.same_faces(&sub).into_iter().map(Found::Substitute));
        }
        out
    }

    /// The installed fonts of this name and of its face in other
    /// character code versions: the name first, then XC1-3-3, XC1-2-2,
    /// XC1-1-1 and any other XC version (the Kanji sets only for a Kanji
    /// name).
    fn same_faces(&self, name: &str) -> Vec<String> {
        let key = key(name);
        let mut out: Vec<String> = self.fonts.contains_key(&key).then(|| key.clone()).into_iter().collect();
        let Some((x, v, face)) = parts(&key) else { return out };
        if !v.starts_with("xc") {
            return out;
        }
        let kanji = v.ends_with('k');
        let rank = |cs: &str| ["xc1-3-3", "xc1-2-2", "xc1-1-1"].iter().position(|r| *r == cs).unwrap_or(3);
        let mut alike: Vec<(usize, String)> = self
            .fonts
            .keys()
            .filter_map(|k| parts(k).filter(|(kx, kv, kf)| *kx == x && *kf == face && *kv != v && kv.starts_with("xc") && kv.ends_with('k') == kanji).map(|(_, kv, _)| (rank(&kv), k.clone())))
            .collect();
        alike.sort();
        out.extend(alike.into_iter().map(|(_, k)| k));
        out
    }

    pub fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.fonts.keys().cloned().collect();
        v.sort();
        v
    }
}

/// The font files in a folder and their universal names ("Xerox/XC1-1-1/Modern").
pub fn font_files(dir: &std::path::Path) -> Vec<(String, std::path::PathBuf)> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<(String, std::path::PathBuf)> = rd
        .flatten()
        .take(MAX_FONTS)
        .filter(|e| e.metadata().is_ok_and(|m| m.is_file() && m.len() <= MAX_FONT_BYTES as u64))
        .filter_map(|e| {
            let file = e.file_name().to_str()?.to_string();
            let lower = file.to_ascii_lowercase();
            let stem = [".ipfont", ".interpress", ".ip", ".font"].iter().find_map(|x| lower.ends_with(x).then(|| &file[..file.len() - x.len()])).unwrap_or(&file);
            Some((stem.replace('.', "/"), e.path()))
        })
        .collect();
    v.sort();
    v
}

/// Whether a font's file holds its characters encrypted, which only a Xerox
/// printer can undo.
pub fn is_encrypted(file: &[u8]) -> bool {
    matches!(tokens(&unwrapped(file)), Ok(t) if t.iter().any(|t| matches!(t, Tok::Seq(seq::ENCRYPTED, _))))
}

/// The codes a font's file has characters for, lowest first; None if
/// Drongo cannot draw the font.
pub fn characters(file: &[u8]) -> Option<Vec<u16>> {
    match Face::installed(&Rc::from(file))? {
        Face::Masks { masks, .. } => Some(masks.codes().into_iter().filter(|c| matches!(masks.get(*c), Some(Value::Op(_)))).filter_map(|c| u16::try_from(c).ok()).collect()),
        Face::Operators(v) => Some((v.lower..).zip(&v.items).filter(|(_, x)| matches!(x, Value::Op(_))).filter_map(|(c, _)| u16::try_from(c).ok()).collect()),
        Face::Printer { font, .. } => Some(font.codes()),
        Face::Empty | Face::Stroke(..) | Face::Joined { .. } => None,
    }
}

/// The faces a job has found, so each font master runs once.
#[derive(Default)]
pub struct Cache {
    faces: HashMap<String, Rc<Face>>,
    /// Installed masters already run, by their own names (None: the
    /// master leaves no font).
    masters: HashMap<String, Option<Rc<Face>>>,
}

/// Why a font is printed with another: it is not installed, or the one that
/// is, `undrawable`, can't be drawn.
fn not_drawn(name: &str, undrawable: Option<&str>) -> String {
    match undrawable {
        None => format!("font {name} is not installed"),
        Some(u) if key(u) == key(name) => format!("font {name} is installed, but Drongo cannot draw it yet"),
        Some(u) => format!("font {name} is installed as {u}, which Drongo cannot draw yet"),
    }
}

impl Cache {
    /// The face for a universal name, and a warning if it is not the
    /// printer's own font.
    pub fn find(&mut self, lib: &FontLibrary, name: &str) -> (Rc<Face>, Option<String>) {
        let key = key(name);
        if let Some(f) = self.faces.get(&key) {
            return (f.clone(), None);
        }
        // Installed fonts Drongo cannot draw (a file neither an Interpress
        // master nor a printer font) are passed over, and said so.
        let mut undrawable: Vec<String> = Vec::new();
        for found in lib.candidates(name) {
            let Some(face) = self.master(lib, found.name()) else {
                undrawable.push(found.name().to_string());
                continue;
            };
            let face = face.mapped(CodeMap::between(Version::of(&key), Version::of(found.name())));
            let f = Rc::new(self.joined(lib, face, found.name()));
            self.faces.insert(key, f.clone());
            let why = not_drawn(name, undrawable.first().map(String::as_str));
            let warning = match &found {
                Found::Font(_) if undrawable.is_empty() => None,
                Found::Font(n) | Found::Comparable(n) => Some(format!("{why}: printed with {n}")),
                Found::Substitute(n) => Some(format!("{why}: printed with the substitution font {n}")),
            };
            return (f, warning);
        }
        let b = Builtin::for_name(name, lib.substitution.unwrap_or(Builtin::Sans));
        let f = Rc::new(self.joined(lib, Face::Stroke(b, CodeMap::between(Version::of(&key), Version::Xc111)), &key));
        self.faces.insert(key, f.clone());
        let why = not_drawn(name, undrawable.first().map(String::as_str));
        (f, Some(format!("{why}: drawn with a built-in face")))
    }

    /// `face`, found as `name`, with the Japanese characters installed for it.
    fn joined(&mut self, lib: &FontLibrary, face: Face, name: &str) -> Face {
        let fonts = lib.fonts.keys().filter(|k| *k != name && kanji::extends(k, name));
        let japanese: Vec<_> = fonts.filter_map(|k| if let Face::Printer { font, .. } = &*self.master(lib, k)? { Some(font.clone()) } else { None }).collect();
        if japanese.is_empty() {
            return face;
        }
        Face::Joined { face: Rc::new(face), japanese: Rc::new(Japanese { fonts: japanese, level_1: lib.fonts.get(kanji::TABLE).and_then(|t| kanji::level_1(t)) }) }
    }

    /// The face an installed master leaves, run once a job.
    fn master(&mut self, lib: &FontLibrary, found: &str) -> Option<Rc<Face>> {
        if let Some(f) = self.masters.get(found) {
            return f.clone();
        }
        let f = lib.fonts.get(found).and_then(Face::installed).map(Rc::new);
        self.masters.insert(found.to_string(), f.clone());
        f
    }
}
