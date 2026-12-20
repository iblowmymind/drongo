//! Character faces: Interpress font descriptions (MAKEFONT, or installed
//! print fonts, such as Cedar's `.ipfont` masters), and built-in faces
//! drawn with the Hershey fonts for names the printer has no font for.
//!
//! A face's characters are in character coordinates, one unit an em, x
//! along the baseline and y up; the font's transformation takes them to
//! master coordinates at the current position.

use super::{font_vector, master, prop, Interp, Result, Save, Tf, Value, Vector};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

/// The most installed fonts a printer keeps, and bytes of one.
pub const MAX_FONTS: usize = 2000;
pub const MAX_FONT_BYTES: usize = 8 << 20;

#[derive(Debug)]
pub enum Face {
    /// No characters (a font nothing could be found for).
    Empty,
    /// Character operators and metrics from a font description.
    Masks { masks: Rc<Vector>, metrics: Option<Rc<Vector>>, t: Tf },
    /// A built-in stroke face.
    Stroke(Builtin),
}

impl Face {
    /// A face from a font description (a property vector).
    pub fn from_vector(fd: Rc<Vector>) -> Face {
        let get = |n: &str| prop(&fd, &Value::Id(n.into()));
        let masks = match get("charactermasks") {
            Some(Value::Vec(v)) => v,
            _ => return Face::Empty,
        };
        let metrics = match get("charactermetrics") {
            Some(Value::Vec(v)) => Some(v),
            _ => None,
        };
        let t = match get("transformation") {
            Some(Value::T(t)) => t,
            _ => Tf::IDENTITY,
        };
        Face::Masks { masks, metrics, t }
    }

    /// Show the character `code` with `f` at the current position, then
    /// move the position by its escapement.
    pub(super) fn show(&self, me: &mut Interp, f: &super::Font, code: &Value) -> Result<()> {
        let Value::Num(c) = code else { return master("SHOW of a character code that is not a number") };
        let c = *c as i64;
        let at = Tf { c: me.st.cpx.round(), f: me.st.cpy.round(), ..me.st.t };
        let (to_master, escapement) = match self {
            Face::Empty => return Ok(()),
            Face::Masks { masks, metrics, t } => {
                let to_master = t.then(&f.m);
                let op = usize::try_from(c - masks.lower).ok().and_then(|i| masks.items.get(i)).cloned();
                if let Some(Value::Op(op)) = op {
                    me.st.t = to_master.then(&at);
                    me.call(&op, Save::None)?;
                }
                (to_master, escapement_of(metrics.as_deref(), c))
            }
            Face::Stroke(b) => {
                let Some(g) = u8::try_from(c).ok().and_then(|c| b.glyphs().get(usize::from(c.wrapping_sub(32)))) else {
                    return Ok(());
                };
                me.st.t = f.m.then(&at);
                me.st.stroke_width = b.weight();
                me.st.stroke_end = 2.0;
                for s in &g.strokes {
                    me.stroke(s, false);
                }
                (f.m, (g.advance, 0.0))
            }
        };
        let (dx, dy) = to_master.then(&Tf { c: 0.0, f: 0.0, ..at }).vector(escapement.0, escapement.1);
        // Positions are persistent: they outlive the save around SHOW.
        me.st.cpx += dx;
        me.st.cpy += dy;
        Ok(())
    }
}

/// A character's escapement from its metrics (escapementX, escapementY).
fn escapement_of(metrics: Option<&Vector>, c: i64) -> (f64, f64) {
    let m = metrics.and_then(|m| usize::try_from(c - m.lower).ok().and_then(|i| m.items.get(i)));
    let Some(Value::Vec(m)) = m else { return (0.0, 0.0) };
    let num = |n: &str| match prop(m, &Value::Id(n.into())) {
        Some(Value::Num(x)) => x,
        _ => 0.0,
    };
    (num("escapementx"), num("escapementy"))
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
            for p in b[10..].chunks_exact(2) {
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

// --- The printer's fonts ---

/// The print fonts installed on a printer: Interpress masters that leave a
/// font description, by universal name ("xerox/xc1-1-1/modern").
#[derive(Clone, Debug, Default)]
pub struct FontLibrary {
    fonts: HashMap<String, Rc<[u8]>>,
    /// The face for families the printer has no font of (Modern or Classic).
    substitution: Option<Builtin>,
}

impl FontLibrary {
    /// Install a font master as `name`; false if the library is full or the
    /// master too large.
    pub fn add(&mut self, name: &str, master: Vec<u8>) -> bool {
        if master.len() > MAX_FONT_BYTES || (self.fonts.len() >= MAX_FONTS && !self.fonts.contains_key(&name.to_ascii_lowercase())) {
            return false;
        }
        self.fonts.insert(name.to_ascii_lowercase(), master.into());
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
        self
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

/// The faces a job has found, so each font master runs once.
#[derive(Default)]
pub struct Cache {
    faces: HashMap<String, Rc<Face>>,
}

impl Cache {
    /// The face for a universal name, and a warning if it is not the
    /// printer's own font.
    pub fn find(&mut self, lib: &FontLibrary, name: &str) -> (Rc<Face>, Option<String>) {
        let key = name.to_ascii_lowercase();
        if let Some(f) = self.faces.get(&key) {
            return (f.clone(), None);
        }
        if let Some(m) = lib.fonts.get(&key) {
            if let Ok(fd) = font_vector(m) {
                let f = Rc::new(Face::from_vector(fd));
                self.faces.insert(key, f.clone());
                return (f, None);
            }
        }
        let b = Builtin::for_name(name, lib.substitution.unwrap_or(Builtin::Sans));
        let f = Rc::new(Face::Stroke(b));
        self.faces.insert(key, f.clone());
        (f, Some(format!("font {name} is not installed: drawn with a built-in face")))
    }
}
