//! An Interpress printer: masters in the Xerox encoding (Interpress 2.1
//! and 3.0, XSIS 048404 and XNSS 048601) imaged onto 1-bit pages at the
//! printer's resolution.
//!
//! The base language runs in full: literals, vectors and property
//! vectors, frames, composed operators, the stack and control operators,
//! arithmetic, and the skeleton (instructions body, blocks, preambles and
//! page bodies, each page executed with DOSAVEALL on a fresh sheet).  The
//! imager has the current transformation and position, constant and
//! sampled color, outlines and strokes (lines, cubic, conic and arc
//! curves), rectangles, trapezoids, underlines, pixel arrays (packed),
//! clipping to rectangles, and characters from three kinds of font:
//!
//! * Interpress 3.0 FontDescriptions (characterMasks, characterMetrics,
//!   transformation, substituteIndex), made by MAKEFONT or installed;
//! * Cedar's Interpress fonts (`.ipfont`, a master whose preamble leaves
//!   a property vector of character operators), installed as print fonts;
//! * a built-in face drawn from the Hershey fonts, when the printer has
//!   no font of the name a master asks for (an appearance warning).
//!
//! What the imager approximates is reported as a warning on the job;
//! what a master gets wrong ends that page with a master error.  Every
//! count a master can raise (steps, stack, vectors, pages, nesting) is
//! bounded.

pub mod color;
pub mod font;
pub mod printer_font;
pub mod raster;
pub mod writer;

use font::{Face, FontLibrary};
use color::{ColorOp, Constant, Ink};
use raster::{Clip, Paint, Pixels, Raster, TonerPixels};
use std::rc::Rc;

/// The printer's resolution, dots per inch.
pub const DPI: f64 = 300.0;
const METERS_PER_INCH: f64 = 0.0254;
/// What one master may cost.
const MAX_STEPS: u64 = 60_000_000;
const MAX_STACK: usize = 100_000;
const MAX_DEPTH: usize = 256;
const MAX_VECTOR: usize = 16 << 20;
const MAX_PAGES: usize = crate::print::MAX_JOB_PAGES;
const TOP_FRAME: usize = 50;
/// Segments a curve is drawn with.
const CURVE_STEPS: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// Not an Interpress master: no `Interpress/Xerox/` header.
    NotInterpress,
    /// The encoding or skeleton is broken.
    Malformed(String),
    /// A master error while executing.
    Master(String),
    /// The master asked for more than a printer allows.
    Limit(&'static str),
    /// A licensed font whose character masks are encrypted (a "Xerox/LCE"
    /// sequence, type 14): a Xerox printer holds the key, Drongo does not.
    Encrypted,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::NotInterpress => f.write_str("not an Interpress master"),
            Error::Malformed(s) => write!(f, "malformed master: {s}"),
            Error::Master(s) => write!(f, "master error: {s}"),
            Error::Encrypted => f.write_str("a licensed font with encrypted character masks, which Drongo cannot decrypt"),
            Error::Limit(s) => write!(f, "master too large: {s}"),
        }
    }
}

type Result<T> = std::result::Result<T, Error>;

fn master<T>(s: impl Into<String>) -> Result<T> {
    Err(Error::Master(s.into()))
}

/// The sheet a page is imaged on, in meters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medium {
    pub width: f64,
    pub height: f64,
}

impl Medium {
    pub const LETTER: Medium = Medium { width: 0.2159, height: 0.2794 };
    pub const LEGAL: Medium = Medium { width: 0.2159, height: 0.3556 };
    pub const A4: Medium = Medium { width: 0.210, height: 0.297 };
}

/// What a master made: its pages and what the printer had to approximate.
pub struct Rendered {
    pub pages: Vec<Raster>,
    pub warnings: Vec<String>,
}

/// A transformation: (x, y) goes to (a x + b y + c, d x + e y + f).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tf {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Tf {
    pub const IDENTITY: Tf = Tf { a: 1.0, b: 0.0, c: 0.0, d: 0.0, e: 1.0, f: 0.0 };

    pub fn translate(x: f64, y: f64) -> Tf {
        Tf { c: x, f: y, ..Tf::IDENTITY }
    }

    pub fn scale2(x: f64, y: f64) -> Tf {
        Tf { a: x, e: y, ..Tf::IDENTITY }
    }

    pub fn rotate(deg: f64) -> Tf {
        let (s, c) = deg.to_radians().sin_cos();
        Tf { a: c, b: -s, c: 0.0, d: s, e: c, f: 0.0 }
    }

    pub fn point(&self, x: f64, y: f64) -> (f64, f64) {
        (self.a * x + self.b * y + self.c, self.d * x + self.e * y + self.f)
    }

    pub fn vector(&self, x: f64, y: f64) -> (f64, f64) {
        (self.a * x + self.b * y, self.d * x + self.e * y)
    }

    /// `self` applied first, then `n` (Interpress's m n CONCAT).
    pub fn then(&self, n: &Tf) -> Tf {
        Tf {
            a: n.a * self.a + n.b * self.d,
            b: n.a * self.b + n.b * self.e,
            c: n.a * self.c + n.b * self.f + n.c,
            d: n.d * self.a + n.e * self.d,
            e: n.d * self.b + n.e * self.e,
            f: n.d * self.c + n.e * self.f + n.f,
        }
    }

    pub fn inverse(&self) -> Option<Tf> {
        let det = self.a * self.e - self.b * self.d;
        if det.abs() < 1e-12 || !det.is_finite() {
            return None;
        }
        let (a, b, d, e) = (self.e / det, -self.b / det, -self.d / det, self.a / det);
        Some(Tf { a, b, c: -(a * self.c + b * self.f), d, e, f: -(d * self.c + e * self.f) })
    }
}

/// A sampled pixel array.
#[derive(Debug)]
pub struct PixelArray {
    pub x_pixels: usize,
    pub y_pixels: usize,
    pub per_pixel: usize,
    pub max: Vec<f64>,
    pub interleaved: bool,
    pub m: Tf,
    pub samples: Rc<Vec<u16>>,
}

impl PixelArray {
    fn sample(&self, x: usize, y: usize, i: usize) -> u16 {
        let j = if self.interleaved { (x * self.y_pixels + y) * self.per_pixel + i } else { self.x_pixels * self.y_pixels * i + x * self.y_pixels + y };
        self.samples.get(j).copied().unwrap_or(0)
    }

    /// Each pixel as black and highlight toner, through `op`.
    fn toners(&self, op: &ColorOp, ink: &Ink) -> TonerPixels {
        let n = op.samples();
        let mut toners = Vec::with_capacity(self.x_pixels * self.y_pixels);
        let mut s = vec![0.0; n];
        for x in 0..self.x_pixels {
            for y in 0..self.y_pixels {
                for (i, v) in s.iter_mut().enumerate() {
                    *v = f64::from(self.sample(x, y, i.min(self.per_pixel.saturating_sub(1))));
                }
                let (k, h) = color::toners(&op.apply(&s), ink);
                toners.push([(k * 255.0).round() as u8, (h * 255.0).round() as u8]);
            }
        }
        TonerPixels { x_pixels: self.x_pixels, y_pixels: self.y_pixels, toners }
    }

    /// Its first sample of each pixel, for a mask or a black.
    fn plane(&self) -> Pixels {
        let mut samples = Vec::with_capacity(self.x_pixels * self.y_pixels);
        for x in 0..self.x_pixels {
            for y in 0..self.y_pixels {
                samples.push(self.sample(x, y, 0));
            }
        }
        Pixels { x_pixels: self.x_pixels, y_pixels: self.y_pixels, max: self.max.first().copied().unwrap_or(1.0), samples }
    }
}

#[derive(Clone, Debug)]
pub enum Color {
    Constant(Constant),
    /// MAKESAMPLEDBLACK: `um` takes the pixel array to device coordinates.
    SampledBlack { pa: Rc<PixelArray>, um: Tf, clear: bool },
    /// MAKESAMPLEDCOLOR with a color operator the printer has: each pixel
    /// is the color `op` makes of its samples.
    Sampled { pa: Rc<PixelArray>, um: Tf, op: Rc<ColorOp> },
}

impl Color {
    fn gray(f: f64) -> Color {
        Color::Constant(Constant::Gray(f))
    }
}

#[derive(Debug)]
pub enum Operator {
    Composed { body: Rc<Body>, frame: Rc<Vec<Value>> },
    Packed,
    /// A color model operator: parameters in, a color operator out.
    ColorModel(color::Model),
    /// A color operator: samples in, a constant color out.
    Color(Rc<ColorOp>),
}

/// A font: its face and the transformation from character coordinates
/// to master coordinates.
#[derive(Debug)]
pub struct Font {
    pub face: Rc<Face>,
    pub m: Tf,
}

#[derive(Clone, Debug)]
pub struct Vector {
    pub lower: i64,
    pub items: Vec<Value>,
}

/// A trajectory, in the coordinates it was made in.
pub type Traj = Vec<(f64, f64)>;

#[derive(Debug)]
pub struct Outline {
    pub trajs: Vec<Traj>,
    pub even_odd: bool,
}

#[derive(Clone, Debug)]
pub enum Value {
    Num(f64),
    /// Identifiers ignore case: kept in lower case.
    Id(Rc<str>),
    Vec(Rc<Vector>),
    Op(Rc<Operator>),
    T(Tf),
    Font(Rc<Font>),
    Color(Rc<Color>),
    Pixels(Rc<PixelArray>),
    Traj(Rc<Traj>),
    Outline(Rc<Outline>),
    Clipper(Clip),
}

impl Value {
    fn type_code(&self) -> f64 {
        match self {
            Value::Num(_) => 1.0,
            Value::Id(_) => 2.0,
            Value::Vec(_) => 3.0,
            Value::Op(_) => 4.0,
            Value::T(_) => 5.0,
            Value::Pixels(_) => 6.0,
            Value::Color(_) => 7.0,
            Value::Traj(_) => 8.0,
            Value::Outline(_) => 9.0,
            Value::Clipper(_) => 10.0,
            Value::Font(_) => 4.0,
        }
    }

    fn eq(&self, o: &Value) -> bool {
        match (self, o) {
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Id(a), Value::Id(b)) => a == b,
            _ => false,
        }
    }
}

pub fn vector(items: Vec<Value>) -> Value {
    Value::Vec(Rc::new(Vector { lower: 0, items }))
}

/// One step of a body.
#[derive(Debug)]
pub enum Ins {
    Lit(Value),
    Op(u16),
    /// A body operator with the body that follows it.
    Body(u16, Rc<Body>),
    /// A packed pixel vector token: the vector, decompressed.
    Packed(Rc<Vector>),
}

pub type Body = Vec<Ins>;

/// The skeleton's nodes.
#[derive(Debug)]
pub enum Node {
    Page(Rc<Body>),
    Block(Block),
}

#[derive(Debug)]
pub struct Block {
    pub preamble: Rc<Body>,
    pub nodes: Vec<Node>,
}

#[derive(Debug)]
pub struct Skeleton {
    pub instructions: Option<Rc<Body>>,
    pub block: Block,
}

pub mod op {
    pub const NOP: u16 = 1;
    pub const SETXY: u16 = 10;
    pub const SETXYREL: u16 = 11;
    pub const SETXREL: u16 = 12;
    pub const SETYREL: u16 = 13;
    pub const LINETOX: u16 = 14;
    pub const LINETOY: u16 = 15;
    pub const SPACE: u16 = 16;
    pub const GET: u16 = 17;
    pub const IGET: u16 = 18;
    pub const ISET: u16 = 19;
    pub const FGET: u16 = 20;
    pub const FSET: u16 = 21;
    pub const SHOW: u16 = 22;
    pub const LINETO: u16 = 23;
    pub const MASKSTROKE: u16 = 24;
    pub const MOVETO: u16 = 25;
    pub const BEGIN: u16 = 102;
    pub const END: u16 = 103;
    pub const CONTENTINSTRUCTIONS: u16 = 105;
    pub const LBRACE: u16 = 106;
    pub const RBRACE: u16 = 107;
    pub const CORRECT: u16 = 110;
    pub const MAKESIMPLECO: u16 = 114;
    pub const FINDOPERATOR: u16 = 116;
    pub const DOSAVESIMPLEBODY: u16 = 120;
    pub const MASKCHAR: u16 = 140;
    pub const SHOWANDFIXEDXREL: u16 = 145;
    pub const SHOWANDXREL: u16 = 146;
    pub const FINDFONT: u16 = 147;
    pub const MODIFYFONT: u16 = 148;
    pub const FINDDECOMPRESSOR: u16 = 149;
    pub const MAKEFONT: u16 = 150;
    pub const SETFONT: u16 = 151;
    pub const SETCORRECTMEASURE: u16 = 154;
    pub const SETCORRECTTOLERANCE: u16 = 155;
    pub const CORRECTMASK: u16 = 156;
    pub const CORRECTSPACE: u16 = 157;
    pub const GETCP: u16 = 159;
    pub const MAKET: u16 = 160;
    pub const TRANSLATE: u16 = 162;
    pub const ROTATE: u16 = 163;
    pub const SCALE: u16 = 164;
    pub const CONCAT: u16 = 165;
    pub const SCALE2: u16 = 166;
    pub const CONCATT: u16 = 168;
    pub const MOVE: u16 = 169;
    pub const TRANS: u16 = 170;
    pub const POP: u16 = 180;
    pub const DUP: u16 = 181;
    pub const COPY: u16 = 183;
    pub const ROLL: u16 = 184;
    pub const EXCH: u16 = 185;
    pub const MARK: u16 = 186;
    pub const UNMARK: u16 = 187;
    pub const COUNT: u16 = 188;
    pub const UNMARK0: u16 = 192;
    pub const ABS: u16 = 200;
    pub const ADD: u16 = 201;
    pub const AND: u16 = 202;
    pub const CEILING: u16 = 203;
    pub const DIV: u16 = 204;
    pub const EQ: u16 = 205;
    pub const FLOOR: u16 = 206;
    pub const GE: u16 = 207;
    pub const GT: u16 = 208;
    pub const MOD: u16 = 209;
    pub const MUL: u16 = 210;
    pub const NEG: u16 = 211;
    pub const NOT: u16 = 212;
    pub const OR: u16 = 213;
    pub const SUB: u16 = 214;
    pub const TRUNC: u16 = 215;
    pub const REM: u16 = 216;
    pub const ROUND: u16 = 217;
    pub const TYPE: u16 = 220;
    pub const DO: u16 = 231;
    pub const DOSAVE: u16 = 232;
    pub const DOSAVEALL: u16 = 233;
    pub const IF: u16 = 239;
    pub const IFCOPY: u16 = 240;
    pub const IFELSE: u16 = 241;
    pub const MAKEVECLU: u16 = 282;
    pub const MAKEVEC: u16 = 283;
    pub const SHAPE: u16 = 285;
    pub const GETP: u16 = 286;
    pub const GETPROP: u16 = 287;
    pub const MERGEPROP: u16 = 288;
    pub const CURVETO: u16 = 402;
    pub const ARCTO: u16 = 403;
    pub const CONICTO: u16 = 404;
    pub const MASKFILL: u16 = 409;
    pub const MASKRECTANGLE: u16 = 410;
    pub const MASKTRAPEZOIDX: u16 = 411;
    pub const MASKTRAPEZOIDY: u16 = 412;
    pub const STARTUNDERLINE: u16 = 413;
    pub const MASKUNDERLINE: u16 = 414;
    pub const MAKEOUTLINEODD: u16 = 416;
    pub const MAKEOUTLINE: u16 = 417;
    pub const CLIPOUTLINE: u16 = 418;
    pub const CLIPRECTANGLE: u16 = 419;
    pub const FINDCOLOROPERATOR: u16 = 421;
    pub const FINDCOLORMODELOPERATOR: u16 = 422;
    pub const FINDCOLOR: u16 = 423;
    pub const SETGRAY: u16 = 424;
    pub const MAKEGRAY: u16 = 425;
    pub const MAKESAMPLEDBLACK: u16 = 426;
    pub const MAKESAMPLEDCOLOR: u16 = 427;
    pub const SETSAMPLEDBLACK: u16 = 428;
    pub const SETSAMPLEDCOLOR: u16 = 429;
    pub const MASKSTROKECLOSED: u16 = 440;
    pub const MASKVECTOR: u16 = 441;
    pub const MASKDASHEDSTROKE: u16 = 442;
    pub const MAKEPIXELARRAY: u16 = 450;
    pub const EXTRACTPIXELARRAY: u16 = 451;
    pub const MASKPIXEL: u16 = 452;
    pub const ERROR: u16 = 600;
}

const BODY_OPS: [u16; 6] = [op::MAKESIMPLECO, op::DOSAVESIMPLEBODY, op::IF, op::IFELSE, op::IFCOPY, op::CORRECT];

/// Sequence types (Table 2.2).
pub mod seq {
    pub const STRING: u8 = 1;
    pub const INTEGER: u8 = 2;
    pub const INSERT_MASTER: u8 = 3;
    pub const RATIONAL: u8 = 4;
    pub const IDENTIFIER: u8 = 5;
    pub const COMMENT: u8 = 6;
    pub const CONTINUED: u8 = 7;
    pub const LARGE_VECTOR: u8 = 8;
    pub const PACKED_PIXEL_VECTOR: u8 = 9;
    /// Encrypted licensed font data ("Xerox/LCE"), as the GlobalView CD's
    /// PostScript-compatible and other licensed printer fonts carry their
    /// character masks.
    pub const ENCRYPTED: u8 = 14;
}

#[derive(Debug)]
enum Tok {
    Num(f64),
    Op(u16),
    Seq(u8, Vec<u8>),
}

/// The master's header, `Interpress/Xerox/n.m `, and where its tokens start.
pub fn header(b: &[u8]) -> Option<(String, usize)> {
    let head = b.get(..b.len().min(64))?;
    if !head.starts_with(b"Interpress/") {
        return None;
    }
    let sp = head.iter().position(|&c| c == b' ')?;
    Some((String::from_utf8_lossy(&head[..sp]).into_owned(), sp + 1))
}

fn tokens(b: &[u8]) -> Result<Vec<Tok>> {
    let (_, mut i) = header(b).ok_or(Error::NotInterpress)?;
    let mut out: Vec<Tok> = Vec::new();
    let short = || Error::Malformed("token runs past the end".into());
    while i < b.len() {
        let t = b[i];
        match t >> 5 {
            0..=3 => {
                let n = (u16::from(t) << 8 | u16::from(*b.get(i + 1).ok_or_else(short)?)) as i32 - 4000;
                out.push(Tok::Num(f64::from(n)));
                i += 2;
            }
            4 => {
                out.push(Tok::Op(u16::from(t & 0x1f)));
                i += 1;
            }
            5 => {
                out.push(Tok::Op(u16::from(t & 0x1f) << 8 | u16::from(*b.get(i + 1).ok_or_else(short)?)));
                i += 2;
            }
            _ => {
                let kind = t & 0x1f;
                let (len, at) = if t >> 5 == 6 {
                    (usize::from(*b.get(i + 1).ok_or_else(short)?), i + 2)
                } else {
                    let l = b.get(i + 1..i + 4).ok_or_else(short)?;
                    (usize::from(l[0]) << 16 | usize::from(l[1]) << 8 | usize::from(l[2]), i + 4)
                };
                let data = b.get(at..at + len).ok_or_else(short)?;
                i = at + len;
                if kind == seq::CONTINUED {
                    match out.last_mut() {
                        Some(Tok::Seq(_, d)) if d.len() + data.len() <= MAX_VECTOR * 2 => d.extend_from_slice(data),
                        _ => return Err(Error::Malformed("sequenceContinued after no sequence".into())),
                    }
                } else if kind != seq::COMMENT {
                    out.push(Tok::Seq(kind, data.to_vec()));
                }
            }
        }
    }
    Ok(out)
}

fn int_be(b: &[u8]) -> f64 {
    let mut v: i64 = if b.first().is_some_and(|&x| x & 0x80 != 0) { -1 } else { 0 };
    for &x in b.iter().take(8) {
        v = v << 8 | i64::from(x);
    }
    v as f64
}

/// A sequenceString's character codes (Xerox Character Code Standard
/// run-length encoding).
pub fn decode_string(d: &[u8]) -> Result<Vec<f64>> {
    #[derive(Clone, Copy)]
    enum Mode {
        Run,
        Escape,
        Escape2,
        Extended,
        Extended2,
    }
    let (mut out, mut offset, mut mode) = (Vec::with_capacity(d.len()), 0u32, Mode::Run);
    for &b in d {
        mode = match (mode, b) {
            (Mode::Run, 255) => Mode::Escape,
            (Mode::Run, _) => {
                out.push(f64::from(offset * 256 + u32::from(b)));
                Mode::Run
            }
            (Mode::Escape, 255) => Mode::Escape2,
            (Mode::Escape, _) => {
                offset = u32::from(b);
                Mode::Run
            }
            (Mode::Escape2, 0) => Mode::Extended,
            (Mode::Escape2, _) => return Err(Error::Malformed("bad string escape".into())),
            (Mode::Extended, 255) => Mode::Escape,
            (Mode::Extended, _) => {
                offset = u32::from(b);
                Mode::Extended2
            }
            (Mode::Extended2, _) => {
                out.push(f64::from(offset * 256 + u32::from(b)));
                Mode::Extended
            }
        };
    }
    Ok(out)
}

fn literal(kind: u8, d: Vec<u8>) -> Result<Option<Ins>> {
    let nums = |v: Vec<f64>| Value::Vec(Rc::new(Vector { lower: 0, items: v.into_iter().map(Value::Num).collect() }));
    Ok(Some(match kind {
        seq::STRING => Ins::Lit(nums(decode_string(&d)?)),
        seq::INTEGER => Ins::Lit(Value::Num(int_be(&d))),
        seq::RATIONAL => {
            let h = d.len() / 2;
            let (n, q) = (int_be(&d[..h]), int_be(&d[h..]));
            if q == 0.0 {
                return Err(Error::Malformed("rational with zero denominator".into()));
            }
            Ins::Lit(Value::Num(n / q))
        }
        seq::IDENTIFIER => Ins::Lit(Value::Id(String::from_utf8_lossy(&d).to_ascii_lowercase().into())),
        seq::LARGE_VECTOR => {
            let w = usize::from(*d.first().unwrap_or(&1)).max(1);
            if (d.len().saturating_sub(1)) / w > MAX_VECTOR {
                return Err(Error::Limit("large vector"));
            }
            Ins::Lit(nums(d.get(1..).unwrap_or(&[]).chunks_exact(w).map(int_be).collect()))
        }
        seq::PACKED_PIXEL_VECTOR => {
            let v = d.chunks(2).map(|c| Value::Num(f64::from(u16::from(c[0]) << 8 | u16::from(*c.get(1).unwrap_or(&0))))).collect();
            Ins::Packed(Rc::new(Vector { lower: 0, items: v }))
        }
        seq::INSERT_MASTER | 11 => return Err(Error::Master("a master that inserts files from the printer's environment".into())),
        seq::ENCRYPTED => return Err(Error::Encrypted),
        10 | 12 | 13 => return Err(Error::Master("a compressed pixel vector the printer cannot decompress".into())),
        _ => return Ok(None),
    }))
}

struct Parser {
    toks: std::vec::IntoIter<Tok>,
    peeked: Option<Tok>,
}

impl Parser {
    fn next(&mut self) -> Option<Tok> {
        self.peeked.take().or_else(|| self.toks.next())
    }

    fn peek(&mut self) -> Option<&Tok> {
        if self.peeked.is_none() {
            self.peeked = self.toks.next();
        }
        self.peeked.as_ref()
    }

    fn expect(&mut self, want: u16) -> Result<()> {
        match self.next() {
            Some(Tok::Op(o)) if o == want => Ok(()),
            t => Err(Error::Malformed(format!("expected op {want}, found {t:?}"))),
        }
    }

    fn body(&mut self, depth: usize) -> Result<Rc<Body>> {
        if depth > MAX_DEPTH {
            return Err(Error::Limit("bodies nested too deeply"));
        }
        self.expect(op::LBRACE)?;
        let mut b = Vec::new();
        loop {
            match self.next() {
                None => return Err(Error::Malformed("body without its end".into())),
                Some(Tok::Op(op::RBRACE)) => return Ok(Rc::new(b)),
                Some(Tok::Op(o)) if BODY_OPS.contains(&o) => b.push(Ins::Body(o, self.body(depth + 1)?)),
                Some(Tok::Op(o)) => b.push(Ins::Op(o)),
                Some(Tok::Num(n)) => b.push(Ins::Lit(Value::Num(n))),
                Some(Tok::Seq(k, d)) => b.extend(literal(k, d)?),
            }
        }
    }

    fn block(&mut self, depth: usize) -> Result<Block> {
        if depth > 16 {
            return Err(Error::Limit("blocks nested too deeply"));
        }
        self.expect(op::BEGIN)?;
        let preamble = self.body(0)?;
        let mut nodes = Vec::new();
        loop {
            match self.peek() {
                Some(Tok::Op(op::END)) => {
                    self.next();
                    return Ok(Block { preamble, nodes });
                }
                Some(Tok::Op(op::CONTENTINSTRUCTIONS)) => {
                    self.next();
                    self.body(0)?;
                }
                Some(Tok::Op(op::BEGIN)) => nodes.push(Node::Block(self.block(depth + 1)?)),
                Some(Tok::Op(op::LBRACE)) => nodes.push(Node::Page(self.body(0)?)),
                t => return Err(Error::Malformed(format!("unexpected {t:?} in a block"))),
            }
        }
    }
}

/// A master's skeleton.
pub fn parse(b: &[u8]) -> Result<Skeleton> {
    let mut p = Parser { toks: tokens(b)?.into_iter(), peeked: None };
    let instructions = match p.peek() {
        Some(Tok::Op(op::LBRACE)) => Some(p.body(0)?),
        _ => None,
    };
    Ok(Skeleton { instructions, block: p.block(0)? })
}

/// The imager variables (Table 4.1).
#[derive(Clone)]
struct Imager {
    cpx: f64,
    cpy: f64,
    correct_mx: f64,
    correct_my: f64,
    t: Tf,
    priority: f64,
    medium: (f64, f64),
    field: (f64, f64, f64, f64),
    font: Option<Rc<Font>>,
    color: Rc<Color>,
    no_image: f64,
    stroke_width: f64,
    stroke_end: f64,
    stroke_joint: f64,
    underline_start: f64,
    amplify_space: f64,
    correct_pass: f64,
    correct_shrink: f64,
    correct_t: (f64, f64),
    clip: Clip,
}

impl Imager {
    fn new() -> Imager {
        Imager {
            cpx: 0.0,
            cpy: 0.0,
            correct_mx: 0.0,
            correct_my: 0.0,
            t: Tf::IDENTITY,
            priority: 0.0,
            medium: (0.0, 0.0),
            field: (0.0, 0.0, 0.0, 0.0),
            font: None,
            color: Rc::new(Color::gray(1.0)),
            no_image: 0.0,
            stroke_width: 0.0,
            stroke_end: 0.0,
            stroke_joint: 0.0,
            underline_start: 0.0,
            amplify_space: 1.0,
            correct_pass: 0.0,
            correct_shrink: 0.5,
            correct_t: (0.0, 0.0),
            clip: Clip { x0: f64::NEG_INFINITY, y0: f64::NEG_INFINITY, x1: f64::INFINITY, y1: f64::INFINITY },
        }
    }

    /// Put back what DOSAVE saves: all but the persistent variables.
    fn restore_non_persistent(&mut self, saved: Imager) {
        let (cpx, cpy, mx, my) = (self.cpx, self.cpy, self.correct_mx, self.correct_my);
        *self = saved;
        (self.cpx, self.cpy, self.correct_mx, self.correct_my) = (cpx, cpy, mx, my);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Save {
    None,
    NonPersistent,
    All,
}

enum Item {
    V(Value),
    Mark,
}

struct Interp<'a> {
    stack: Vec<Item>,
    steps: u64,
    depth: usize,
    st: Imager,
    page: Option<Raster>,
    fonts: &'a FontLibrary,
    faces: font::Cache,
    warnings: Vec<String>,
    /// A highlight color printer's highlight toner; None on a black-only
    /// printer.
    ink: Option<Ink>,
    /// The last sampled color made into toner, kept for the masks that
    /// follow with it.
    sampled: std::cell::RefCell<Option<(Rc<Color>, Rc<TonerPixels>)>>,
}

impl<'a> Interp<'a> {
    fn new(fonts: &'a FontLibrary) -> Interp<'a> {
        Interp { stack: Vec::new(), steps: 0, depth: 0, st: Imager::new(), page: None, fonts, faces: font::Cache::default(), warnings: Vec::new(), ink: None, sampled: Default::default() }
    }

    fn warn(&mut self, w: String) {
        if !self.warnings.contains(&w) && self.warnings.len() < 50 {
            self.warnings.push(w);
        }
    }

    fn push(&mut self, v: Value) -> Result<()> {
        if self.stack.len() >= MAX_STACK {
            return Err(Error::Limit("stack"));
        }
        self.stack.push(Item::V(v));
        Ok(())
    }

    fn pop(&mut self) -> Result<Value> {
        match self.stack.pop() {
            Some(Item::V(v)) => Ok(v),
            Some(Item::Mark) => {
                self.stack.push(Item::Mark);
                master("stack underflow at a mark")
            }
            None => master("stack underflow"),
        }
    }

    fn num(&mut self) -> Result<f64> {
        match self.pop()? {
            Value::Num(n) => Ok(n),
            v => master(format!("expected a number, found {}", kind(&v))),
        }
    }

    fn card(&mut self) -> Result<usize> {
        let n = self.num()?;
        if n < 0.0 || n.fract() != 0.0 || n > 1e9 {
            return master(format!("expected a cardinal, found {n}"));
        }
        Ok(n as usize)
    }

    fn vec(&mut self) -> Result<Rc<Vector>> {
        match self.pop()? {
            Value::Vec(v) => Ok(v),
            v => master(format!("expected a vector, found {}", kind(&v))),
        }
    }

    fn tf(&mut self) -> Result<Tf> {
        match self.pop()? {
            Value::T(t) => Ok(t),
            v => master(format!("expected a transformation, found {}", kind(&v))),
        }
    }

    fn traj(&mut self) -> Result<Rc<Traj>> {
        match self.pop()? {
            Value::Traj(t) => Ok(t),
            v => master(format!("expected a trajectory, found {}", kind(&v))),
        }
    }

    fn outline(&mut self) -> Result<Rc<Outline>> {
        match self.pop()? {
            Value::Outline(o) => Ok(o),
            v => master(format!("expected an outline, found {}", kind(&v))),
        }
    }

    fn operator(&mut self) -> Result<Rc<Operator>> {
        match self.pop()? {
            Value::Op(o) => Ok(o),
            v => master(format!("expected an operator, found {}", kind(&v))),
        }
    }

    fn pixels(&mut self) -> Result<Rc<PixelArray>> {
        match self.pop()? {
            Value::Pixels(p) => Ok(p),
            v => master(format!("expected a pixel array, found {}", kind(&v))),
        }
    }

    fn step(&mut self) -> Result<()> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return Err(Error::Limit("execution steps"));
        }
        Ok(())
    }

    fn run(&mut self, body: &Body, frame: &mut Vec<Value>) -> Result<()> {
        for ins in body {
            self.step()?;
            match ins {
                Ins::Lit(v) => self.push(v.clone())?,
                Ins::Op(o) => self.op(*o, frame)?,
                Ins::Body(o, b) => self.body_op(*o, b, frame)?,
                Ins::Packed(v) => {
                    let s = unpack(v)?;
                    self.push(s)?;
                }
            }
        }
        Ok(())
    }

    fn body_op(&mut self, o: u16, b: &Rc<Body>, frame: &mut Vec<Value>) -> Result<()> {
        match o {
            op::MAKESIMPLECO => self.push(Value::Op(Rc::new(Operator::Composed { body: b.clone(), frame: Rc::new(frame.clone()) }))),
            op::DOSAVESIMPLEBODY => self.saved(Save::NonPersistent, |me| me.run(b, frame)),
            op::IF => {
                if self.num()? != 0.0 {
                    self.run(b, frame)?;
                }
                Ok(())
            }
            op::IFELSE => {
                if self.num()? != 0.0 {
                    self.run(b, frame)?;
                    self.push(Value::Num(0.0))
                } else {
                    self.push(Value::Num(1.0))
                }
            }
            op::IFCOPY => {
                // Every copy is the same copy here.
                self.pop()?;
                self.run(b, frame)
            }
            _ => self.run(b, frame), // CORRECT: the body, without correction.
        }
    }

    fn saved(&mut self, save: Save, f: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        if self.depth >= MAX_DEPTH {
            return Err(Error::Limit("calls nested too deeply"));
        }
        self.depth += 1;
        let before = (save != Save::None).then(|| self.st.clone());
        let r = f(self);
        match (save, before) {
            (Save::All, Some(b)) => self.st = b,
            (Save::NonPersistent, Some(b)) => self.st.restore_non_persistent(b),
            _ => {}
        }
        self.depth -= 1;
        r
    }

    fn call(&mut self, o: &Rc<Operator>, save: Save) -> Result<()> {
        match &**o {
            Operator::Composed { body, frame } => {
                let (body, mut frame) = (body.clone(), (**frame).clone());
                self.saved(save, |me| me.run(&body, &mut frame))
            }
            Operator::Packed => {
                let v = self.vec()?;
                let s = unpack(&v)?;
                self.push(s)
            }
            Operator::ColorModel(m) => {
                let params = self.vec()?;
                match color::make(*m, &params.items) {
                    Ok(op) => self.push(Value::Op(Rc::new(Operator::Color(Rc::new(op))))),
                    Err(e) => master(e),
                }
            }
            Operator::Color(op) => {
                let c = self.vec()?;
                let c: Vec<f64> = c.items.iter().map(|v| if let Value::Num(n) = v { *n } else { 0.0 }).collect();
                self.push(Value::Color(Rc::new(Color::Constant(op.apply(&c)))))
            }
        }
    }

    fn op(&mut self, o: u16, frame: &mut [Value]) -> Result<()> {
        use op::*;
        match o {
            NOP => {}
            // Vectors.
            GET => {
                let j = self.num()?;
                let v = self.vec()?;
                let i = j - v.lower as f64;
                match (i >= 0.0 && i.fract() == 0.0).then(|| v.items.get(i as usize)).flatten() {
                    Some(x) => self.push(x.clone())?,
                    None => return master(format!("index {j} outside a vector")),
                }
            }
            MAKEVEC => {
                let n = self.card()?;
                let v = self.take(n)?;
                self.push(vector(v))?;
            }
            MAKEVECLU => {
                let u = self.num()?;
                let l = self.num()?;
                let n = u - l + 1.0;
                if n < 0.0 || n > MAX_VECTOR as f64 || l.fract() != 0.0 {
                    return master("bad vector bounds");
                }
                let v = self.take(n as usize)?;
                self.push(Value::Vec(Rc::new(Vector { lower: l as i64, items: v })))?;
            }
            SHAPE => {
                let v = self.vec()?;
                self.push(Value::Num(v.lower as f64))?;
                self.push(Value::Num(v.items.len() as f64))?;
            }
            GETPROP => {
                let name = self.pop()?;
                let v = self.vec()?;
                match prop(&v, &name) {
                    Some(x) => {
                        self.push(x)?;
                        self.push(Value::Num(1.0))?;
                    }
                    None => self.push(Value::Num(0.0))?,
                }
            }
            GETP => {
                let name = self.pop()?;
                let v = self.vec()?;
                match prop(&v, &name) {
                    Some(x) => self.push(x)?,
                    None => return master("no such property"),
                }
            }
            MERGEPROP => {
                let b = self.vec()?;
                let a = self.vec()?;
                let mut items = Vec::new();
                for pair in a.items.chunks(2).filter(|p| p.len() == 2) {
                    if prop(&b, &pair[0]).is_none() {
                        items.extend(pair.iter().cloned());
                    }
                }
                items.extend(b.items.iter().cloned());
                self.push(vector(items))?;
            }
            // Frames.
            FGET => {
                let j = self.card()?;
                match frame.get(j) {
                    Some(v) => self.push(v.clone())?,
                    None => return master(format!("frame index {j}")),
                }
            }
            FSET => {
                let j = self.card()?;
                let x = self.pop()?;
                match frame.get_mut(j) {
                    Some(v) => *v = x,
                    None => return master(format!("frame index {j}")),
                }
            }
            // Operators.
            DO | DOSAVE | DOSAVEALL => {
                let f = self.operator()?;
                self.call(&f, [Save::None, Save::NonPersistent, Save::All][usize::from(o - DO)])?;
            }
            FINDOPERATOR => {
                let v = self.vec()?;
                return master(format!("no operator {}", name_of(&v)));
            }
            FINDDECOMPRESSOR => {
                let v = self.vec()?;
                match name_of(&v).as_str() {
                    "xerox/packed" => self.push(Value::Op(Rc::new(Operator::Packed)))?,
                    n => return master(format!("no decompressor {n}")),
                }
            }
            // Stack.
            POP => {
                self.pop()?;
            }
            DUP => {
                let v = self.pop()?;
                self.push(v.clone())?;
                self.push(v)?;
            }
            EXCH => {
                let b = self.pop()?;
                let a = self.pop()?;
                self.push(b)?;
                self.push(a)?;
            }
            COPY => {
                let n = self.card()?;
                let v = self.take(n)?;
                for x in v.iter().chain(v.iter()) {
                    self.push(x.clone())?;
                }
            }
            ROLL => {
                let first = self.card()?;
                let depth = self.card()?;
                if first > depth {
                    return master("ROLL past its depth");
                }
                let mut v = self.take(depth)?;
                v.rotate_left(first);
                for x in v {
                    self.push(x)?;
                }
            }
            MARK => {
                let n = self.card()?;
                let v = self.take(n)?;
                self.stack.push(Item::Mark);
                for x in v {
                    self.push(x)?;
                }
            }
            UNMARK => {
                let n = self.card()?;
                let v = self.take(n)?;
                match self.stack.pop() {
                    Some(Item::Mark) => {}
                    _ => return master("UNMARK without its mark"),
                }
                for x in v {
                    self.push(x)?;
                }
            }
            UNMARK0 => match self.stack.pop() {
                Some(Item::Mark) => {}
                _ => return master("UNMARK0 without a mark"),
            },
            COUNT => {
                let n = self.stack.iter().rev().take_while(|i| matches!(i, Item::V(_))).count();
                self.push(Value::Num(n as f64))?;
            }
            ERROR => {
                let code = self.num()?;
                self.pop()?;
                self.warn(format!("the master reported error {code}"));
            }
            // Tests and arithmetic.
            EQ => {
                let b = self.pop()?;
                let a = self.pop()?;
                self.push(Value::Num(f64::from(u8::from(a.eq(&b)))))?;
            }
            TYPE => {
                let a = self.pop()?;
                self.push(Value::Num(a.type_code()))?;
            }
            NOT => {
                let a = self.num()?;
                self.push(Value::Num(f64::from(u8::from(a == 0.0))))?;
            }
            NEG | ABS | FLOOR | CEILING | TRUNC | ROUND => {
                let a = self.num()?;
                let r = match o {
                    NEG => -a,
                    ABS => a.abs(),
                    FLOOR => a.floor(),
                    CEILING => a.ceil(),
                    TRUNC => a.trunc(),
                    _ => (a + 0.5).floor(),
                };
                self.push(Value::Num(r))?;
            }
            ADD | SUB | MUL | DIV | MOD | REM | GT | GE | AND | OR => {
                let b = self.num()?;
                let a = self.num()?;
                let bool = |x: bool| f64::from(u8::from(x));
                let r = match o {
                    ADD => a + b,
                    SUB => a - b,
                    MUL => a * b,
                    DIV | MOD | REM if b == 0.0 => return master("division by zero"),
                    DIV => a / b,
                    MOD => a - b * (a / b).floor(),
                    REM => a - b * (a / b).trunc(),
                    GT => bool(a > b),
                    GE => bool(a >= b),
                    AND => bool(a != 0.0 && b != 0.0),
                    _ => bool(a != 0.0 || b != 0.0),
                };
                if !r.is_finite() {
                    return master("arithmetic overflow");
                }
                self.push(Value::Num(r))?;
            }
            // Imager state.
            IGET => {
                let j = self.card()?;
                let v = self.iget(j)?;
                self.push(v)?;
            }
            ISET => {
                let j = self.card()?;
                let v = self.pop()?;
                self.iset(j, v)?;
            }
            // Transformations.
            MAKET => {
                let f = self.num()?;
                let e = self.num()?;
                let d = self.num()?;
                let c = self.num()?;
                let b = self.num()?;
                let a = self.num()?;
                self.push(Value::T(Tf { a, b, c, d, e, f }))?;
            }
            TRANSLATE => {
                let y = self.num()?;
                let x = self.num()?;
                self.push(Value::T(Tf::translate(x, y)))?;
            }
            ROTATE => {
                let a = self.num()?;
                self.push(Value::T(Tf::rotate(a)))?;
            }
            SCALE => {
                let s = self.num()?;
                self.push(Value::T(Tf::scale2(s, s)))?;
            }
            SCALE2 => {
                let y = self.num()?;
                let x = self.num()?;
                self.push(Value::T(Tf::scale2(x, y)))?;
            }
            CONCAT => {
                let n = self.tf()?;
                let m = self.tf()?;
                self.push(Value::T(m.then(&n)))?;
            }
            CONCATT => {
                let m = self.tf()?;
                self.st.t = m.then(&self.st.t);
            }
            MOVE => {
                self.st.t.c = self.st.cpx;
                self.st.t.f = self.st.cpy;
            }
            TRANS => {
                self.st.t.c = self.st.cpx.round();
                self.st.t.f = self.st.cpy.round();
            }
            // Current position.
            SETXY => {
                let y = self.num()?;
                let x = self.num()?;
                (self.st.cpx, self.st.cpy) = self.st.t.point(x, y);
            }
            SETXYREL => {
                let y = self.num()?;
                let x = self.num()?;
                self.rel(x, y);
            }
            SETXREL => {
                let x = self.num()?;
                self.rel(x, 0.0);
            }
            SETYREL => {
                let y = self.num()?;
                self.rel(0.0, y);
            }
            GETCP => {
                let (x, y) = self.cp()?;
                self.push(Value::Num(x))?;
                self.push(Value::Num(y))?;
            }
            // Pixel arrays.
            MAKEPIXELARRAY => {
                let samples = self.vec()?;
                let m = self.tf()?;
                let interleaved = self.num()? != 0.0;
                let max = match self.pop()? {
                    Value::Num(n) => vec![n],
                    Value::Vec(v) => v.items.iter().map(|x| if let Value::Num(n) = x { *n } else { 1.0 }).collect(),
                    _ => return master("bad maxSampleValue"),
                };
                let per_pixel = self.card()?.max(1);
                let y_pixels = self.card()?;
                let x_pixels = self.card()?;
                let need = x_pixels.checked_mul(y_pixels).and_then(|n| n.checked_mul(per_pixel)).filter(|&n| n <= MAX_VECTOR).ok_or(Error::Limit("pixel array"))?;
                if samples.items.len() < need {
                    return master("a pixel array with too few samples");
                }
                let s: Vec<u16> = samples.items.iter().take(need).map(|v| if let Value::Num(n) = v { n.clamp(0.0, 65535.0) as u16 } else { 0 }).collect();
                self.push(Value::Pixels(Rc::new(PixelArray { x_pixels, y_pixels, per_pixel, max, interleaved, m, samples: Rc::new(s) })))?;
            }
            EXTRACTPIXELARRAY => {
                let select = self.vec()?;
                let p = self.pixels()?;
                let sel: Vec<usize> = select.items.iter().map(|v| if let Value::Num(n) = v { *n as usize } else { 0 }).collect();
                let mut s = Vec::with_capacity(p.x_pixels * p.y_pixels * sel.len());
                for &i in &sel {
                    for x in 0..p.x_pixels {
                        for y in 0..p.y_pixels {
                            s.push(p.sample(x, y, i.min(p.per_pixel - 1)));
                        }
                    }
                }
                let max = sel.iter().map(|&i| p.max.get(i).or(p.max.first()).copied().unwrap_or(1.0)).collect();
                self.push(Value::Pixels(Rc::new(PixelArray { x_pixels: p.x_pixels, y_pixels: p.y_pixels, per_pixel: sel.len().max(1), max, interleaved: false, m: p.m, samples: Rc::new(s) })))?;
            }
            // Color.
            MAKEGRAY | SETGRAY => {
                let f = self.num()?.clamp(0.0, 1.0);
                let c = Rc::new(Color::gray(f));
                if o == MAKEGRAY {
                    self.push(Value::Color(c))?;
                } else {
                    self.st.color = c;
                }
            }
            FINDCOLOR => {
                let v = self.vec()?;
                let n = name_of(&v);
                let c = match (color::named(&n), n.rsplit('/').next().unwrap_or("")) {
                    (Some(c), _) => c,
                    (None, "white") => Constant::Gray(0.0),
                    (None, "black") => Constant::Gray(1.0),
                    _ => {
                        self.warn(format!("color {n} printed as black"));
                        Constant::Gray(1.0)
                    }
                };
                self.push(Value::Color(Rc::new(Color::Constant(c))))?;
            }
            FINDCOLOROPERATOR | FINDCOLORMODELOPERATOR => {
                let v = self.vec()?;
                let n = name_of(&v);
                let o = if o == FINDCOLORMODELOPERATOR {
                    Operator::ColorModel(color::Model::by_name(&n).unwrap_or_else(|| {
                        let m = if n.contains("rgb") { color::Model::ResearchRgbLinear } else { color::Model::GrayLinear };
                        self.warn(format!("color model {n} taken as {m:?}"));
                        m
                    }))
                } else {
                    Operator::Color(Rc::new(color::found(&n)))
                };
                self.push(Value::Op(Rc::new(o)))?;
            }
            MAKESAMPLEDBLACK | SETSAMPLEDBLACK => {
                let clear = self.num()? != 0.0;
                let m = self.tf()?;
                let pa = self.pixels()?;
                let um = if o == SETSAMPLEDBLACK { m.then(&self.st.t) } else { m };
                let c = Rc::new(Color::SampledBlack { pa, um, clear });
                if o == MAKESAMPLEDBLACK {
                    self.push(Value::Color(c))?;
                } else {
                    self.st.color = c;
                }
            }
            MAKESAMPLEDCOLOR | SETSAMPLEDCOLOR => {
                let op = match self.pop()? {
                    Value::Op(o) => match &*o {
                        Operator::Color(c) => Some(c.clone()),
                        _ => None,
                    },
                    _ => None,
                };
                let m = self.tf()?;
                let pa = self.pixels()?;
                let um = if o == SETSAMPLEDCOLOR { m.then(&self.st.t) } else { m };
                let c = match op {
                    Some(op) if self.ink.is_some() => Rc::new(Color::Sampled { pa, um, op }),
                    _ => {
                        self.warn("sampled color printed as black where the samples are dark".into());
                        Rc::new(Color::SampledBlack { pa, um, clear: false })
                    }
                };
                if o == MAKESAMPLEDCOLOR {
                    self.push(Value::Color(c))?;
                } else {
                    self.st.color = c;
                }
            }
            // Trajectories and outlines.
            MOVETO => {
                let y = self.num()?;
                let x = self.num()?;
                self.push(Value::Traj(Rc::new(vec![(x, y)])))?;
            }
            LINETO | LINETOX | LINETOY => {
                let (x, y) = match o {
                    LINETO => {
                        let y = self.num()?;
                        (self.num()?, y)
                    }
                    LINETOX => (self.num()?, f64::NAN),
                    _ => (f64::NAN, self.num()?),
                };
                let t = self.traj()?;
                let last = *t.last().unwrap_or(&(0.0, 0.0));
                let p = (if x.is_nan() { last.0 } else { x }, if y.is_nan() { last.1 } else { y });
                self.extend(&t, std::iter::once(p))?;
            }
            CURVETO => {
                let y3 = self.num()?;
                let x3 = self.num()?;
                let y2 = self.num()?;
                let x2 = self.num()?;
                let y1 = self.num()?;
                let x1 = self.num()?;
                let t = self.traj()?;
                let p0 = *t.last().unwrap_or(&(0.0, 0.0));
                let pts = (1..=CURVE_STEPS).map(|i| {
                    let s = i as f64 / CURVE_STEPS as f64;
                    let u = 1.0 - s;
                    let (a, b, c, d) = (u * u * u, 3.0 * u * u * s, 3.0 * u * s * s, s * s * s);
                    (a * p0.0 + b * x1 + c * x2 + d * x3, a * p0.1 + b * y1 + c * y2 + d * y3)
                });
                self.extend(&t, pts)?;
            }
            CONICTO => {
                let s = self.num()?;
                let y2 = self.num()?;
                let x2 = self.num()?;
                let y1 = self.num()?;
                let x1 = self.num()?;
                let t = self.traj()?;
                let p0 = *t.last().unwrap_or(&(0.0, 0.0));
                // A rational quadratic whose middle weight w makes the
                // curve pass s of the way from the chord's middle to p1.
                let w = if s < 1.0 { s / (1.0 - s) } else { 1e6 };
                let pts = (1..=CURVE_STEPS).map(|i| {
                    let u = i as f64 / CURVE_STEPS as f64;
                    let (a, b, c) = ((1.0 - u) * (1.0 - u), 2.0 * u * (1.0 - u) * w, u * u);
                    let d = a + b + c;
                    ((a * p0.0 + b * x1 + c * x2) / d, (a * p0.1 + b * y1 + c * y2) / d)
                });
                self.extend(&t, pts)?;
            }
            ARCTO => {
                let y2 = self.num()?;
                let x2 = self.num()?;
                let y1 = self.num()?;
                let x1 = self.num()?;
                let t = self.traj()?;
                let p0 = *t.last().unwrap_or(&(0.0, 0.0));
                let pts = arc(p0, (x1, y1), (x2, y2));
                self.extend(&t, pts.into_iter())?;
            }
            MAKEOUTLINE | MAKEOUTLINEODD => {
                let n = self.card()?;
                let v = self.take(n)?;
                let trajs = v.into_iter().map(|t| if let Value::Traj(t) = t { Ok((*t).clone()) } else { master("an outline of non-trajectories") }).collect::<Result<_>>()?;
                self.push(Value::Outline(Rc::new(Outline { trajs, even_odd: o == MAKEOUTLINEODD })))?;
            }
            // Masks.
            MASKFILL => {
                let ol = self.outline()?;
                let polys: Vec<Vec<(f64, f64)>> = ol.trajs.iter().map(|t| t.iter().map(|&(x, y)| self.st.t.point(x, y)).collect()).collect();
                self.paint(&polys, ol.even_odd);
            }
            MASKRECTANGLE => {
                let h = self.num()?;
                let w = self.num()?;
                let y = self.num()?;
                let x = self.num()?;
                let p = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
                self.paint_master(&p);
            }
            MASKTRAPEZOIDX => {
                let x4 = self.num()?;
                let x3 = self.num()?;
                let y3 = self.num()?;
                let x2 = self.num()?;
                let y1 = self.num()?;
                let x1 = self.num()?;
                self.paint_master(&[(x1, y1), (x2, y1), (x3, y3), (x4, y3)]);
            }
            MASKTRAPEZOIDY => {
                let y4 = self.num()?;
                let y3 = self.num()?;
                let x3 = self.num()?;
                let y2 = self.num()?;
                let y1 = self.num()?;
                let x1 = self.num()?;
                self.paint_master(&[(x1, y1), (x1, y2), (x3, y4), (x3, y3)]);
            }
            STARTUNDERLINE => {
                let (x, _) = self.cp()?;
                self.st.underline_start = x;
            }
            MASKUNDERLINE => {
                let h = self.num()?;
                let dy = self.num()?;
                let (x, y) = self.cp()?;
                let x0 = self.st.underline_start;
                let p = [(x0, y - dy - h), (x, y - dy - h), (x, y - dy), (x0, y - dy)];
                self.paint_master(&p);
            }
            MASKSTROKE | MASKSTROKECLOSED => {
                let t = self.traj()?;
                self.stroke(&t, o == MASKSTROKECLOSED);
            }
            MASKVECTOR => {
                let y2 = self.num()?;
                let x2 = self.num()?;
                let y1 = self.num()?;
                let x1 = self.num()?;
                self.stroke(&[(x1, y1), (x2, y2)], false);
            }
            MASKDASHEDSTROKE => {
                let length = self.num()?;
                let offset = self.num()?;
                let pattern = self.vec()?;
                let t = self.traj()?;
                let pat: Vec<f64> = pattern.items.iter().map(|v| if let Value::Num(n) = v { n.abs() } else { 0.0 }).collect();
                for piece in dashes(&t, &pat, offset, length) {
                    self.stroke(&piece, false);
                }
            }
            MASKPIXEL => {
                let pa = self.pixels()?;
                self.mask_pixel(&pa);
            }
            CLIPRECTANGLE => {
                let h = self.num()?;
                let w = self.num()?;
                let y = self.num()?;
                let x = self.num()?;
                self.clip(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)]);
            }
            CLIPOUTLINE => {
                let ol = self.outline()?;
                let pts: Vec<(f64, f64)> = ol.trajs.iter().flatten().copied().collect();
                self.warn("clipping to an outline approximated by its bounds".into());
                self.clip(&pts);
            }
            // Fonts and characters.
            FINDFONT => {
                let v = self.vec()?;
                let name = name_of(&v);
                let (face, warning) = self.faces.find(self.fonts, &name);
                if let Some(w) = warning {
                    self.warn(w);
                }
                self.push(Value::Font(Rc::new(Font { face, m: Tf::IDENTITY })))?;
            }
            MAKEFONT => {
                let fd = self.vec()?;
                self.push(Value::Font(Rc::new(Font { face: Rc::new(Face::from_vector(fd)), m: Tf::IDENTITY })))?;
            }
            MODIFYFONT => {
                let m = self.tf()?;
                match self.pop()? {
                    Value::Font(f) => self.push(Value::Font(Rc::new(Font { face: f.face.clone(), m: f.m.then(&m) })))?,
                    v => return master(format!("MODIFYFONT of {}", kind(&v))),
                }
            }
            SETFONT => {
                let n = self.card()?;
                match frame.get(n) {
                    Some(Value::Font(f)) => self.st.font = Some(f.clone()),
                    _ => return master(format!("SETFONT {n}: no font there")),
                }
            }
            SHOW => {
                let v = self.vec()?;
                for c in v.items.clone() {
                    self.show_char(&c)?;
                }
            }
            SHOWANDXREL => {
                let v = self.vec()?;
                for (i, c) in v.items.clone().iter().enumerate() {
                    if i % 2 == 0 {
                        self.show_char(c)?;
                    } else if let Value::Num(n) = c {
                        self.rel(n.rem_euclid(256.0) - 128.0, 0.0);
                    }
                }
            }
            SHOWANDFIXEDXREL => {
                let x = self.num()?;
                let v = self.vec()?;
                let n = v.items.len();
                for (i, c) in v.items.clone().iter().enumerate() {
                    self.show_char(c)?;
                    if i + 1 < n {
                        self.rel(x, 0.0);
                    }
                }
            }
            MASKCHAR => {
                let i = self.pop()?;
                let fd = self.vec()?;
                if let Some(Value::Vec(masks)) = prop(&fd, &Value::Id("charactermasks".into())) {
                    if let Some(Value::Op(m)) = prop(&masks, &i) {
                        self.push(Value::Vec(fd.clone()))?;
                        self.call(&m, Save::All)?;
                        self.pop()?;
                    }
                }
                self.push(Value::Vec(fd))?;
            }
            // Spacing correction is not done: the master's positions stand.
            CORRECTMASK => {}
            CORRECTSPACE | SETCORRECTMEASURE | SETCORRECTTOLERANCE => {
                self.num()?;
                self.num()?;
            }
            SPACE => {
                let x = self.num()?;
                self.rel(x, 0.0);
            }
            _ => return master(format!("unknown operator {o}")),
        }
        Ok(())
    }

    /// The top `n` values, deepest first.
    fn take(&mut self, n: usize) -> Result<Vec<Value>> {
        if n > MAX_VECTOR {
            return Err(Error::Limit("vector"));
        }
        let mut v = Vec::with_capacity(n.min(4096));
        for _ in 0..n {
            v.push(self.pop()?);
        }
        v.reverse();
        Ok(v)
    }

    fn extend(&mut self, t: &Traj, pts: impl Iterator<Item = (f64, f64)>) -> Result<()> {
        let mut t = t.clone();
        t.extend(pts);
        if t.len() > raster::MAX_EDGES {
            return Err(Error::Limit("trajectory"));
        }
        self.push(Value::Traj(Rc::new(t)))
    }

    fn rel(&mut self, x: f64, y: f64) {
        let (dx, dy) = self.st.t.vector(x, y);
        self.st.cpx += dx;
        self.st.cpy += dy;
    }

    fn cp(&self) -> Result<(f64, f64)> {
        match self.st.t.inverse() {
            Some(i) => Ok(i.point(self.st.cpx, self.st.cpy)),
            None => master("the transformation cannot be inverted"),
        }
    }

    fn iget(&self, j: usize) -> Result<Value> {
        let s = &self.st;
        let n = Value::Num;
        Ok(match j {
            0 => n(s.cpx),
            1 => n(s.cpy),
            2 => n(s.correct_mx),
            3 => n(s.correct_my),
            4 => Value::T(s.t),
            5 => n(s.priority),
            6 => n(s.medium.0),
            7 => n(s.medium.1),
            8 => n(s.field.0),
            9 => n(s.field.1),
            10 => n(s.field.2),
            11 => n(s.field.3),
            12 => match &s.font {
                Some(f) => Value::Font(f.clone()),
                None => Value::Font(Rc::new(Font { face: Rc::new(Face::Empty), m: Tf::IDENTITY })),
            },
            13 => Value::Color(s.color.clone()),
            14 => n(s.no_image),
            15 => n(s.stroke_width),
            16 => n(s.stroke_end),
            17 => n(s.underline_start),
            18 => n(s.amplify_space),
            19 => n(s.correct_pass),
            20 => n(s.correct_shrink),
            21 => n(s.correct_t.0),
            22 => n(s.correct_t.1),
            23 => n(s.stroke_joint),
            24 => Value::Clipper(s.clip),
            _ => return master(format!("no imager variable {j}")),
        })
    }

    fn iset(&mut self, j: usize, v: Value) -> Result<()> {
        let num = |v: &Value| if let Value::Num(n) = v { Ok(*n) } else { master(format!("imager variable {j} takes a number")) };
        let s = &mut self.st;
        match j {
            0 => s.cpx = num(&v)?,
            1 => s.cpy = num(&v)?,
            2 => s.correct_mx = num(&v)?,
            3 => s.correct_my = num(&v)?,
            4 => match v {
                Value::T(t) => s.t = t,
                _ => return master("T takes a transformation"),
            },
            5 => s.priority = num(&v)?,
            6..=11 => return master("the medium and field are the printer's"),
            12 => match v {
                Value::Font(f) => s.font = Some(f),
                _ => return master("font takes a font"),
            },
            13 => match v {
                Value::Color(c) => s.color = c,
                _ => return master("color takes a color"),
            },
            14 => s.no_image = num(&v)?,
            15 => s.stroke_width = num(&v)?,
            16 => s.stroke_end = num(&v)?,
            17 => s.underline_start = num(&v)?,
            18 => s.amplify_space = num(&v)?,
            19 => s.correct_pass = num(&v)?,
            20 => s.correct_shrink = num(&v)?,
            21 => s.correct_t.0 = num(&v)?,
            22 => s.correct_t.1 = num(&v)?,
            23 => s.stroke_joint = num(&v)?,
            24 => match v {
                Value::Clipper(c) => s.clip = c,
                _ => return master("clipper takes a clipper"),
            },
            _ => return master(format!("no imager variable {j}")),
        }
        Ok(())
    }

    fn paint_now(&self) -> Option<Paint> {
        let inverse = |pa: &PixelArray, um: &Tf| {
            let t = pa.m.then(um).inverse().unwrap_or(Tf::IDENTITY);
            [t.a, t.b, t.c, t.d, t.e, t.f]
        };
        (self.st.no_image == 0.0 && self.page.is_some()).then(|| match (&*self.st.color, &self.ink) {
            (Color::Constant(Constant::Gray(g)), _) => Paint::Gray(*g),
            (Color::Constant(c), None) => Paint::Gray(c.gray()),
            (Color::Constant(c), Some(ink)) => {
                let (black, highlight) = color::toners(c, ink);
                Paint::Toners { black, highlight }
            }
            (Color::SampledBlack { pa, um, clear }, _) => Paint::Sampled { pixels: Rc::new(pa.plane()), inverse: inverse(pa, um), clear: *clear },
            (Color::Sampled { pa, um, .. }, None) => Paint::Sampled { pixels: Rc::new(pa.plane()), inverse: inverse(pa, um), clear: false },
            (Color::Sampled { pa, um, op }, Some(ink)) => {
                let mut cache = self.sampled.borrow_mut();
                let pixels = match &*cache {
                    Some((c, p)) if Rc::ptr_eq(c, &self.st.color) => p.clone(),
                    _ => {
                        let p = Rc::new(pa.toners(op, ink));
                        *cache = Some((self.st.color.clone(), p.clone()));
                        p
                    }
                };
                Paint::SampledToners { pixels, inverse: inverse(pa, um) }
            }
        })
    }

    fn paint(&mut self, polys: &[Vec<(f64, f64)>], even_odd: bool) {
        if let Some(p) = self.paint_now() {
            let clip = self.st.clip;
            if let Some(page) = self.page.as_mut() {
                page.fill(polys, even_odd, &p, clip);
            }
        }
    }

    fn paint_master(&mut self, pts: &[(f64, f64)]) {
        let poly: Vec<(f64, f64)> = pts.iter().map(|&(x, y)| self.st.t.point(x, y)).collect();
        self.paint(&[poly], false);
    }

    fn stroke(&mut self, t: &[(f64, f64)], closed: bool) {
        let w = self.st.stroke_width.max(0.0);
        let mut pts: Vec<(f64, f64)> = t.to_vec();
        if closed && pts.len() > 2 {
            pts.push(pts[0]);
        }
        let mut polys = Vec::new();
        let half = w / 2.0;
        let n = pts.len();
        for i in 0..n.saturating_sub(1) {
            let (a, b) = (pts[i], pts[i + 1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dy * dy).sqrt();
            if len == 0.0 {
                continue;
            }
            let (ux, uy) = (dx / len * half, dy / len * half);
            // Square ends (0) reach half the width past each end point.
            let ext = |first: bool| -> f64 { if (first && i == 0 || !first && i + 2 == n) && !closed && self.st.stroke_end == 0.0 { 1.0 } else { 0.0 } };
            let (a, b) = ((a.0 - ux * ext(true), a.1 - uy * ext(true)), (b.0 + ux * ext(false), b.1 + uy * ext(false)));
            let quad = [(a.0 - uy, a.1 + ux), (b.0 - uy, b.1 + ux), (b.0 + uy, b.1 - ux), (a.0 + uy, a.1 - ux)];
            polys.push(quad.iter().map(|&(x, y)| self.st.t.point(x, y)).collect::<Vec<_>>());
        }
        // Joints and round ends: a disc at each point the stroke turns.
        for (i, &(x, y)) in pts.iter().enumerate() {
            let end = !closed && (i == 0 || i + 1 == n);
            if (end && self.st.stroke_end == 2.0) || (!end && n > 2) {
                let disc: Vec<(f64, f64)> = (0..12).map(|k| {
                    let a = k as f64 * std::f64::consts::PI / 6.0;
                    self.st.t.point(x + half * a.cos(), y + half * a.sin())
                }).collect();
                polys.push(disc);
            }
        }
        // A hairline (width 0) is a line one dot wide.
        if w == 0.0 {
            for i in 0..n.saturating_sub(1) {
                let (a, b) = (self.st.t.point(pts[i].0, pts[i].1), self.st.t.point(pts[i + 1].0, pts[i + 1].1));
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len = (dx * dx + dy * dy).sqrt().max(1e-9);
                let (ux, uy) = (dx / len * 0.5, dy / len * 0.5);
                polys.push(vec![(a.0 - uy - ux, a.1 + ux - uy), (b.0 - uy + ux, b.1 + ux + uy), (b.0 + uy + ux, b.1 - ux + uy), (a.0 + uy - ux, a.1 - ux - uy)]);
            }
        }
        for p in polys {
            self.paint(&[p], false);
        }
    }

    fn mask_pixel(&mut self, pa: &PixelArray) {
        let Some(paint) = self.paint_now() else { return };
        let net = pa.m.then(&self.st.t);
        let Some(inv) = net.inverse() else { return };
        let corners = [(0.0, 0.0), (pa.x_pixels as f64, 0.0), (0.0, pa.y_pixels as f64), (pa.x_pixels as f64, pa.y_pixels as f64)].map(|(x, y)| net.point(x, y));
        let clip = self.st.clip;
        let Some(page) = self.page.as_mut() else { return };
        let x0 = corners.iter().map(|p| p.0).fold(f64::INFINITY, f64::min).max(clip.x0).max(0.0).floor() as usize;
        let x1 = corners.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max).min(clip.x1).min(page.width as f64).ceil().max(0.0) as usize;
        let y0 = corners.iter().map(|p| p.1).fold(f64::INFINITY, f64::min).max(clip.y0).max(0.0).floor() as usize;
        let y1 = corners.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max).min(clip.y1).min(page.height as f64).ceil().max(0.0) as usize;
        let plane = pa.plane();
        let mut polys = Vec::new();
        for y in y0..y1 {
            let mut run: Option<usize> = None;
            for x in x0..=x1 {
                let on = x < x1 && {
                    let (px, py) = inv.point(x as f64 + 0.5, y as f64 + 0.5);
                    plane.get(px, py).is_some_and(|s| s != 0)
                };
                match (on, run) {
                    (true, None) => run = Some(x),
                    (false, Some(s)) => {
                        let (a, b, yy) = (s as f64, x as f64, y as f64);
                        polys.push(vec![(a, yy), (b, yy), (b, yy + 1.0), (a, yy + 1.0)]);
                        run = None;
                    }
                    _ => {}
                }
            }
        }
        for p in polys.chunks(256) {
            page.fill(p, false, &paint, clip);
        }
    }

    fn clip(&mut self, pts: &[(f64, f64)]) {
        let d: Vec<(f64, f64)> = pts.iter().map(|&(x, y)| self.st.t.point(x, y)).collect();
        let c = &mut self.st.clip;
        c.x0 = c.x0.max(d.iter().map(|p| p.0).fold(f64::INFINITY, f64::min));
        c.x1 = c.x1.min(d.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max));
        c.y0 = c.y0.max(d.iter().map(|p| p.1).fold(f64::INFINITY, f64::min));
        c.y1 = c.y1.min(d.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max));
    }

    /// One character of the current font at the current position.
    fn show_char(&mut self, code: &Value) -> Result<()> {
        let Some(f) = self.st.font.clone() else { return master("SHOW without a font") };
        let face = f.face.clone();
        self.saved(Save::NonPersistent, |me| face.show(me, &f, code))
    }
}

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Num(_) => "a number",
        Value::Id(_) => "an identifier",
        Value::Vec(_) => "a vector",
        Value::Op(_) => "an operator",
        Value::T(_) => "a transformation",
        Value::Font(_) => "a font",
        Value::Color(_) => "a color",
        Value::Pixels(_) => "a pixel array",
        Value::Traj(_) => "a trajectory",
        Value::Outline(_) => "an outline",
        Value::Clipper(_) => "a clipper",
    }
}

/// A property vector's value for `name`.
pub fn prop(v: &Vector, name: &Value) -> Option<Value> {
    v.items.chunks(2).find(|p| p.len() == 2 && p[0].eq(name)).map(|p| p[1].clone())
}

/// A universal name, its identifiers joined with `/`.
pub fn name_of(v: &Vector) -> String {
    v.items.iter().map(|x| if let Value::Id(s) = x { s.to_string() } else { "?".into() }).collect::<Vec<_>>().join("/")
}

/// [Xerox, packed]: bits per sample, samples per scan line, then the scan
/// lines' bits in 16-bit words, each line padded to 32 bits.
fn unpack(v: &Vector) -> Result<Value> {
    let w: Vec<u16> = v.items.iter().map(|x| if let Value::Num(n) = x { *n as u16 } else { 0 }).collect();
    let (bits, per_line) = match w.as_slice() {
        [b, n, ..] if matches!(b, 1 | 2 | 4 | 8 | 16) && *n > 0 => (usize::from(*b), usize::from(*n)),
        _ => return master("a packed pixel vector without its bits per sample and line length"),
    };
    let data = &w[2..];
    let line_words = (per_line * bits).div_ceil(32) * 2;
    let lines = data.len() / line_words;
    if lines * per_line > MAX_VECTOR {
        return Err(Error::Limit("pixel vector"));
    }
    let mut out = Vec::with_capacity(lines * per_line);
    for l in 0..lines {
        let line = &data[l * line_words..(l + 1) * line_words];
        for i in 0..per_line {
            let bit = i * bits;
            let word = line[bit / 16];
            let shift = 16 - bits - bit % 16;
            out.push(Value::Num(f64::from((word >> shift) & ((1u32 << bits) - 1) as u16)));
        }
    }
    Ok(vector(out))
}

/// A circular arc from p0 through p1 to p2, as points after p0.
fn arc(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64)) -> Vec<(f64, f64)> {
    let d = 2.0 * (p0.0 * (p1.1 - p2.1) + p1.0 * (p2.1 - p0.1) + p2.0 * (p0.1 - p1.1));
    if d.abs() < 1e-12 {
        return vec![p1, p2];
    }
    let sq = |p: (f64, f64)| p.0 * p.0 + p.1 * p.1;
    let cx = (sq(p0) * (p1.1 - p2.1) + sq(p1) * (p2.1 - p0.1) + sq(p2) * (p0.1 - p1.1)) / d;
    let cy = (sq(p0) * (p2.0 - p1.0) + sq(p1) * (p0.0 - p2.0) + sq(p2) * (p1.0 - p0.0)) / d;
    let r = ((p0.0 - cx).powi(2) + (p0.1 - cy).powi(2)).sqrt();
    let ang = |p: (f64, f64)| (p.1 - cy).atan2(p.0 - cx);
    let (a0, a1, a2) = (ang(p0), ang(p1), ang(p2));
    let tau = std::f64::consts::TAU;
    // Go the way round that passes through p1.
    let ccw = |from: f64, to: f64| (to - from).rem_euclid(tau);
    let sweep = if ccw(a0, a1) <= ccw(a0, a2) { ccw(a0, a2) } else { ccw(a0, a2) - tau };
    (1..=CURVE_STEPS * 2).map(|i| {
        let a = a0 + sweep * i as f64 / (CURVE_STEPS * 2) as f64;
        (cx + r * a.cos(), cy + r * a.sin())
    }).collect()
}

/// The dashes of a trajectory: `pattern` alternates on and off lengths,
/// starting `offset` into it, the pattern stretched so that the whole
/// trajectory is `length` long (0: not stretched).
fn dashes(t: &[(f64, f64)], pattern: &[f64], offset: f64, length: f64) -> Vec<Vec<(f64, f64)>> {
    let total: f64 = t.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).sum();
    let period: f64 = pattern.iter().sum();
    if period <= 0.0 || total <= 0.0 || pattern.len() > 1000 {
        return vec![t.to_vec()];
    }
    let stretch = if length > 0.0 { total / length } else { 1.0 };
    let mut out = Vec::new();
    let (mut k, mut left) = (0usize, 0.0);
    // Find where in the pattern `offset` falls.
    let mut o = offset.rem_euclid(period);
    while o >= pattern[k] {
        o -= pattern[k];
        k = (k + 1) % pattern.len();
    }
    left += (pattern[k] - o) * stretch;
    let mut cur: Vec<(f64, f64)> = if k % 2 == 0 { vec![t[0]] } else { Vec::new() };
    for w in t.windows(2) {
        let (a, b) = (w[0], w[1]);
        let seg = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let mut at = 0.0;
        while seg - at > left && out.len() < 100_000 {
            at += left;
            let p = (a.0 + (b.0 - a.0) * at / seg, a.1 + (b.1 - a.1) * at / seg);
            if k % 2 == 0 {
                cur.push(p);
                out.push(std::mem::take(&mut cur));
            } else {
                cur = vec![p];
            }
            k = (k + 1) % pattern.len();
            left = pattern[k] * stretch;
            if left <= 0.0 {
                left = 1e-9;
            }
        }
        left -= seg - at;
        if k % 2 == 0 {
            cur.push(b);
        }
    }
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

/// Image a master's pages on `medium`, black only.
pub fn render(master: &[u8], fonts: &FontLibrary, medium: Medium) -> Result<Rendered> {
    render_on(master, fonts, medium, None)
}

/// Image a master's pages on `medium`, on a highlight color printer if
/// `ink` names its highlight toner: each page then has highlight dots as
/// well as black ones.
pub fn render_on(master: &[u8], fonts: &FontLibrary, medium: Medium, ink: Option<Ink>) -> Result<Rendered> {
    let sk = parse(master)?;
    let mut ip = Interp::new(fonts);
    ip.ink = ink;
    let mut pages = Vec::new();
    if let Some(b) = &sk.instructions {
        // Printing instructions: run for their errors, the results unused.
        let mut frame = vec![Value::Num(0.0); TOP_FRAME];
        ip.stack.push(Item::Mark);
        let _ = ip.run(b, &mut frame);
        while let Some(i) = ip.stack.pop() {
            if matches!(i, Item::Mark) {
                break;
            }
        }
    }
    block(&mut ip, &sk.block, vec![Value::Num(0.0); TOP_FRAME], medium, &mut pages)?;
    Ok(Rendered { pages, warnings: ip.warnings })
}

/// Execute a body on a clean stack with DOSAVEALL, a mark protecting the
/// stack below; what it leaves is dropped.
fn protected(ip: &mut Interp, b: &Body, frame: &mut Vec<Value>) -> Result<()> {
    ip.stack.push(Item::Mark);
    let r = ip.saved(Save::All, |me| me.run(b, frame));
    while let Some(i) = ip.stack.pop() {
        if matches!(i, Item::Mark) {
            break;
        }
    }
    r
}

fn block(ip: &mut Interp, b: &Block, initial: Vec<Value>, medium: Medium, pages: &mut Vec<Raster>) -> Result<()> {
    let mut frame = initial;
    if let Err(e) = protected(ip, &b.preamble, &mut frame) {
        ip.warn(format!("preamble: {e}"));
        if matches!(e, Error::Limit(_)) {
            return Err(e);
        }
    }
    for n in &b.nodes {
        if pages.len() >= MAX_PAGES {
            return Err(Error::Limit("pages"));
        }
        match n {
            Node::Block(inner) => block(ip, inner, frame.clone(), medium, pages)?,
            Node::Page(body) => {
                let k = DPI / METERS_PER_INCH;
                let (w, h) = ((medium.width * k).round() as usize, (medium.height * k).round() as usize);
                ip.page = Some(if ip.ink.is_some() { Raster::with_highlight(w, h) } else { Raster::new(w, h) });
                let start = ip.st.clone();
                ip.st.t = Tf { a: k, b: 0.0, c: 0.0, d: 0.0, e: -k, f: h as f64 };
                ip.st.medium = (medium.width, medium.height);
                ip.st.field = (0.0, 0.0, medium.width, medium.height);
                ip.st.clip = Clip { x0: 0.0, y0: 0.0, x1: w as f64, y1: h as f64 };
                let mut f = frame.clone();
                let r = protected(ip, body, &mut f);
                ip.st = start;
                if let Some(page) = ip.page.take() {
                    pages.push(page);
                }
                match r {
                    Ok(()) => {}
                    Err(e @ Error::Limit(_)) => return Err(e),
                    Err(e) => ip.warn(format!("page {}: {e}", pages.len())),
                }
            }
        }
    }
    Ok(())
}

/// Run a font master's preamble and take the property vector it leaves.
pub fn font_vector(bytes: &[u8]) -> Result<Rc<Vector>> {
    let sk = parse(bytes)?;
    let lib = FontLibrary::default();
    let mut ip = Interp::new(&lib);
    let mut frame = vec![Value::Num(0.0); TOP_FRAME];
    let bodies = std::iter::once(&sk.block.preamble).chain(sk.block.nodes.iter().filter_map(|n| if let Node::Page(b) = n { Some(b) } else { None }));
    for b in bodies {
        ip.run(b, &mut frame)?;
        if let Some(Item::V(Value::Vec(v))) = ip.stack.last() {
            return Ok(v.clone());
        }
    }
    master("the font master leaves no font")
}

#[cfg(test)]
mod tests;
