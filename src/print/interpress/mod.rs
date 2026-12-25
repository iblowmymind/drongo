//! An Interpress printer: masters in the Xerox encoding (Interpress 2.1
//! and 3.0, XSIS 048404 and XNSS 048601) imaged onto black or full color
//! pages at the printer's resolution.
//!
//! The base language runs in full: literals, vectors and property
//! vectors, frames, composed operators, the stack and control operators,
//! arithmetic, and the skeleton (instructions body, blocks, preambles and
//! page bodies, each page executed with DOSAVEALL on a fresh sheet).
//! Printing instructions, the master's and the request's, say how often, on
//! what and in which order pages come out (`instructions`, `job`).  The
//! imager has the current transformation and position, constant and
//! sampled color, outlines and strokes (lines, cubic, conic and arc
//! curves), rectangles, trapezoids, underlines, pixel arrays (packed,
//! compressed and CCITT-4), spacing correction, clipping to any outline,
//! and characters from these kinds of font:
//!
//! * Interpress 3.0 FontDescriptions (characterMasks, characterMetrics,
//!   transformation, substituteIndex), made by MAKEFONT or installed;
//! * Interpress 2.1's, vectors of operators that move the position;
//! * Cedar's Interpress fonts (`.ipfont`, a master whose preamble leaves
//!   a property vector of character operators), installed as print fonts;
//! * a built-in face drawn from the Hershey fonts, when the printer has
//!   no font of the name a master asks for (an appearance warning).
//!
//! What the imager approximates is reported as a warning on the job;
//! what a master gets wrong ends that page with a master error, or goes on
//! at the UNMARK0 that answers its last mark.  Every
//! count a master can raise (steps, stack, vectors, pages, nesting) is
//! bounded.

pub(crate) mod accents;
mod ccitt;
pub mod color;
pub mod font;
pub mod insert;
pub mod instructions;
pub mod job;
pub mod kanji;
pub mod path;
pub mod pixels;
pub mod printer_font;
pub mod raster;
pub mod writer;

use font::{Face, FontLibrary, Way};
use color::{ColorOp, Constant};
use pixels::Decompressor;
use path::{End, Joint, Pen, Trajectory};
pub use instructions::{BreakPage, Request};
pub use job::{image, one_page, painted, print, print_page, render, texts, Imaged, Printed, Side};
use raster::{Clip, Colors, Paint, Pixel, Pixels, Raster};
use xerox_documents::reading;
use std::collections::HashMap;
use std::rc::Rc;

/// The printer's resolution, dots per inch.
pub const DPI: f64 = 300.0;
const METERS_PER_INCH: f64 = 0.0254;
/// The most dots a page has: an A2 sheet's at `DPI`.
const MAX_DOTS: f64 = 36e6;
/// What one master may cost.
const MAX_STEPS: u64 = 60_000_000;
const MAX_STACK: usize = 100_000;
const MAX_DEPTH: usize = 256;
const MAX_VECTOR: usize = 16 << 20;
const MAX_PAGES: usize = crate::print::MAX_JOB_PAGES;
const TOP_FRAME: usize = 50;

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// Not an Interpress master: no `Interpress/Xerox/` header.
    NotInterpress,
    /// The encoding or skeleton is broken.
    Malformed(String),
    /// A master error while executing.
    Master(Code, String),
    /// The same once it is reported, on its way to the mark that stops it
    /// (§5.2.1, mark recovery).
    Recovering(String),
    /// The master asked for more than a printer allows.
    Limit(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::NotInterpress => f.write_str("not an Interpress master"),
            Error::Malformed(s) => write!(f, "malformed master: {s}"),
            Error::Master(_, s) | Error::Recovering(s) => write!(f, "master error: {s}"),
            Error::Limit(s) => write!(f, "master too large: {s}"),
        }
    }
}

type Result<T> = std::result::Result<T, Error>;

/// The kinds of trouble an error page tells apart (XNSS 048601 §5.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    MasterError,
    MasterWarning,
    AppearanceError,
    AppearanceWarning,
    Comment,
}

impl Class {
    /// As the error page of GVX's printers abbreviates it.
    pub fn text(self) -> &'static str {
        match self {
            Class::MasterError => "ME",
            Class::MasterWarning => "MW",
            Class::AppearanceError => "AE",
            Class::AppearanceWarning => "AW",
            Class::Comment => "C",
        }
    }
}

impl Class {
    pub const ALL: [Class; 5] = [Class::MasterError, Class::MasterWarning, Class::AppearanceError, Class::AppearanceWarning, Class::Comment];

    /// How many are kept of one document, as SDS 14's
    /// (`IPBitmapDecomposerImpl.Prescan`); the rest are only counted.
    fn most(self) -> usize {
        match self {
            Class::MasterError | Class::MasterWarning => 100,
            Class::AppearanceError | Class::AppearanceWarning => 200,
            Class::Comment => 1000,
        }
    }
}

/// What a trouble is about: the Error-Code of GVX's error page
/// (`IPErrorPageImpl.KeyFromAtom`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    Font,
    Substitution,
    File,
    Image,
    Value,
    Function,
    Parse,
    /// The master says so itself, with ERROR.
    Said,
}

impl Code {
    pub fn text(self) -> &'static str {
        match self {
            Code::Font => "Font Problem",
            Code::Substitution => "Font Substitution",
            Code::File => "File Problem",
            Code::Image => "Image Problem",
            Code::Value => "Invalid Value",
            Code::Function => "Missing Function",
            Code::Parse => "Parse Failure",
            Code::Said => "ERROR",
        }
    }
}

/// Something a master got wrong, or the printer could not do as asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    /// The page it is on, counted from 1; 0 for a preamble.
    pub page: usize,
    pub class: Class,
    pub code: Code,
    pub text: String,
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match (self.class, self.page) {
            (Class::AppearanceWarning | Class::Comment, _) => f.write_str(&self.text),
            (_, 0) => write!(f, "before page 1: {}", self.text),
            (_, n) => write!(f, "page {n}: {}", self.text),
        }
    }
}

/// Which of the printer's operators asks: `[Xerox, GetInstructionValue]`
/// for what came with the job, `[Xerox, GetPrinterValue]` for what the
/// printer knows (GVX's break page is made with both).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Instruction,
    Printer,
}

/// A value the printer gives a master that asks for it.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Number(f64),
    Text(String),
    Identifier(&'static str),
}

/// What a master is imaged with: the sheet, the printer's fonts and
/// colors, how the master holds a color canvas, the files it may insert
/// and the values it may ask for.
pub struct Environment<'a> {
    pub fonts: &'a FontLibrary,
    pub medium: Medium,
    pub colors: Colors,
    pub canvas: CanvasPixels,
    pub files: insert::Files<'a>,
    pub values: Values<'a>,
}

pub type Values<'a> = &'a dyn Fn(Asked, &str) -> Option<Answer>;


fn master<T>(code: Code, s: impl Into<String>) -> Result<T> {
    Err(Error::Master(code, s.into()))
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

    /// The paper this large.
    fn paper(self) -> super::Paper {
        let points = |meters: f64| (meters / METERS_PER_INCH * 72.0) as f32;
        super::Paper { name: "", width: points(self.width), height: points(self.height) }
    }

    /// The dots an inch it is imaged at: `DPI`, less on a sheet so large
    /// that it would come to more than `MAX_DOTS`.
    pub fn dpi(self) -> f64 {
        let inches = self.width * self.height / (METERS_PER_INCH * METERS_PER_INCH);
        DPI.min((MAX_DOTS / inches).sqrt())
    }

    /// Its width and height in points.
    pub fn points(self) -> (f32, f32) {
        let points = |meters: f64| (meters / METERS_PER_INCH * 72.0) as f32;
        (points(self.width), points(self.height))
    }
}

impl From<super::Paper> for Medium {
    fn from(p: super::Paper) -> Medium {
        let meters = |points: f32| f64::from(points) / 72.0 * METERS_PER_INCH;
        Medium { width: meters(p.width), height: meters(p.height) }
    }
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
    /// Whether it can be a mask or a black pattern: one sample a pixel.
    fn black(&self) -> Result<()> {
        if self.per_pixel == 1 { Ok(()) } else { master(Code::Value, "a mask of more than one sample a pixel") }
    }

    fn sample(&self, x: usize, y: usize, i: usize) -> u16 {
        let j = if self.interleaved { (x * self.y_pixels + y) * self.per_pixel + i } else { self.x_pixels * self.y_pixels * i + x * self.y_pixels + y };
        self.samples.get(j).copied().unwrap_or(0)
    }

    /// Each pixel as the color `ink` makes of its samples, asked once for
    /// each different pixel.
    fn colors(&self, mut ink: impl FnMut(&[u16]) -> Result<Pixel>) -> Result<Pixels> {
        let mut known: HashMap<Vec<u16>, Pixel> = HashMap::new();
        let mut pixels = Vec::with_capacity(self.x_pixels * self.y_pixels);
        let mut samples = vec![0; self.per_pixel];
        for x in 0..self.x_pixels {
            for y in 0..self.y_pixels {
                for (i, v) in samples.iter_mut().enumerate() {
                    *v = self.sample(x, y, i);
                }
                pixels.push(match known.get(&samples) {
                    Some(p) => *p,
                    None => {
                        let p = ink(&samples)?;
                        known.insert(samples.clone(), p);
                        p
                    }
                });
            }
        }
        Ok(Pixels { x_pixels: self.x_pixels, y_pixels: self.y_pixels, pixels })
    }
}

#[derive(Clone, Debug)]
pub enum Color {
    Constant(Constant),
    /// MAKESAMPLEDBLACK and MAKESAMPLEDCOLOR: the pixels, and what takes
    /// the pixel array's coordinates to the device's.
    Sampled { pixels: Rc<Pixels>, to_device: Tf },
}

impl Color {
    fn gray(f: f64) -> Color {
        Color::Constant(Constant::Gray(f))
    }
}

#[derive(Debug)]
pub enum Operator {
    /// A name in, the printer's value for it out.
    Ask(Asked),
    Composed { body: Rc<Body>, frame: Rc<Vec<Value>> },
    /// A pixel vector's words in, its samples out.
    Decompress(Decompressor),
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

#[derive(Debug)]
pub struct Outline {
    pub trajs: Vec<Trajectory>,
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
    Traj(Rc<Trajectory>),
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
            Value::Font(_) => 10.0,
            Value::Clipper(_) => 11.0,
        }
    }

    fn eq(&self, o: &Value) -> bool {
        match (self, o) {
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Id(a), Value::Id(b)) => a == b,
            _ => false,
        }
    }

    /// Whether two property names are the same (*EQN, §2.4.3): EQ, or two
    /// vectors alike element by element, as a universal name is.
    fn same_name(&self, o: &Value) -> bool {
        match (self, o) {
            (Value::Vec(a), Value::Vec(b)) => a.lower == b.lower && a.items.len() == b.items.len() && a.items.iter().zip(&b.items).all(|(a, b)| a.eq(b)),
            _ => self.eq(o),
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
    /// A compressed pixel vector token: what expands it, and its words.
    Pixels(Decompressor, Rc<[Value]>),
    /// A token that stands for no value: what went wrong, found when it is
    /// executed.
    Bad(Error),
    /// A token the printer passes over, with a master warning.
    Skipped(String),
    /// A value from a token that is not quite well formed, and what is
    /// wrong with it.
    Doubtful(Value, String),
}

pub type Body = Vec<Ins>;

/// The skeleton's nodes, each with the instructions given for it alone.
#[derive(Debug)]
pub struct Node {
    pub instructions: Option<Rc<Body>>,
    pub content: Content,
}

#[derive(Debug)]
pub enum Content {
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
    /// In neither standard; SDS 14's decomposer has it.
    pub const SHOWBACKWARD: u16 = 144;
    pub const SHOWANDFIXEDXREL: u16 = 145;
    pub const SHOWANDXREL: u16 = 146;
    pub const FINDFONT: u16 = 147;
    pub const MODIFYFONT: u16 = 148;
    pub const FINDDECOMPRESSOR: u16 = 149;
    pub const MAKEFONT: u16 = 150;
    pub const SETFONT: u16 = 151;
    /// In neither standard; SDS 14's decomposer has it.
    pub const ALTERNATEMETRICS: u16 = 152;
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
    /// In neither standard; SDS 14's decomposer has it.
    pub const MASKFILLPARITY: u16 = 408;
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
    pub const COMPRESSED_PIXEL_VECTOR: u8 = 10;
    pub const INSERT_FILE: u8 = 11;
    pub const ADAPTIVE_PIXEL_VECTOR: u8 = 12;
    pub const CCITT4_PIXEL_VECTOR: u8 = 13;
    /// Encrypted licensed font data ("Xerox/LCE"), as the GlobalView CD's
    /// PostScript-compatible and other licensed printer fonts carry their
    /// character masks.
    pub const ENCRYPTED: u8 = 14;
}

#[derive(Clone, Debug)]
enum Tok {
    Num(f64),
    Op(u16),
    Seq(u8, Vec<u8>),
    /// In place of an inserted file the printer has not got.
    Missing(String),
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
    // A comment is continued like any sequence, and stays a comment.
    let mut in_comment = false;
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
                if kind == seq::CONTINUED && in_comment {
                    continue;
                }
                in_comment = kind == seq::COMMENT;
                if kind == seq::CONTINUED {
                    match out.last_mut() {
                        Some(Tok::Seq(_, d)) if d.len() + data.len() <= MAX_VECTOR * 2 => d.extend_from_slice(data),
                        Some(Tok::Seq(..)) => return Err(Error::Limit("sequence")),
                        _ => out.push(Tok::Seq(kind, Vec::new())),
                    }
                } else if !in_comment {
                    out.push(Tok::Seq(kind, data.to_vec()));
                }
            }
        }
    }
    Ok(out)
}

/// A two's complement integer of any length.
fn int_be(b: &[u8]) -> f64 {
    let start = if b.first().is_some_and(|&x| x & 0x80 != 0) { -1 } else { 0 };
    if b.len() <= 8 {
        return b.iter().fold(start, |v: i64, &x| v << 8 | i64::from(x)) as f64;
    }
    b.iter().fold(start as f64, |v, &x| v * 256.0 + f64::from(x))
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
    // What ends inside an escape ends there: Xerox's own font samples show
    // code 255 alone.
    Ok(out)
}

/// Whether an identifier is spelled as one (§2.2.2): letters, digits and
/// hyphens, a letter first.
fn is_identifier(d: &[u8]) -> bool {
    d.first().is_some_and(u8::is_ascii_alphabetic) && d.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-')
}

/// A pixel vector token's words.
fn words(d: &[u8]) -> Rc<[Value]> {
    d.chunks(2).map(|c| Value::Num(f64::from(u16::from(c[0]) << 8 | u16::from(*c.get(1).unwrap_or(&0))))).collect()
}

/// What a sequence token does when it is executed.
fn literal(kind: u8, d: &[u8]) -> Result<Ins> {
    let nums = |v: Vec<f64>| Ins::Lit(vector(v.into_iter().map(Value::Num).collect()));
    let bad = |why: &str| Ins::Bad(Error::Master(Code::Value, why.into()));
    Ok(match kind {
        seq::STRING => match decode_string(d) {
            Ok(codes) => nums(codes),
            Err(_) => bad("a string whose encoding is broken"),
        },
        seq::INTEGER => Ins::Lit(Value::Num(int_be(d))),
        seq::RATIONAL => {
            let half = d.len() / 2;
            let value = Value::Num(int_be(&d[..half]) / int_be(&d[half..2 * half]));
            match value {
                Value::Num(n) if !n.is_finite() => bad("a rational with a zero denominator"),
                value if d.len().is_multiple_of(2) => Ins::Lit(value),
                value => Ins::Doubtful(value, "a rational of an odd length".into()),
            }
        }
        seq::IDENTIFIER => {
            let id = Value::Id(String::from_utf8_lossy(d).to_ascii_lowercase().into());
            if is_identifier(d) { Ins::Lit(id) } else { Ins::Doubtful(id, "an identifier that is not spelled as one".into()) }
        }
        seq::LARGE_VECTOR => match d.split_first() {
            Some((&w, d)) if w > 0 && d.len().is_multiple_of(usize::from(w)) => {
                if d.len() / usize::from(w) > MAX_VECTOR {
                    return Err(Error::Limit("large vector"));
                }
                nums(d.chunks_exact(usize::from(w)).map(int_be).collect())
            }
            _ => bad("a large vector whose length does not fit its elements"),
        },
        seq::PACKED_PIXEL_VECTOR => Ins::Pixels(Decompressor::Packed, words(d)),
        seq::COMPRESSED_PIXEL_VECTOR => Ins::Pixels(Decompressor::Compressed, words(d)),
        seq::CCITT4_PIXEL_VECTOR => Ins::Pixels(Decompressor::Ccitt4, words(d)),
        // Its coding was published in no document that is left, and SDS
        // 14's decomposer and Cedar's do not expand it either.
        seq::ADAPTIVE_PIXEL_VECTOR => Ins::Bad(Error::Master(Code::Function, pixels::ADAPTIVE.into())),
        seq::INSERT_MASTER | seq::INSERT_FILE => Ins::Bad(Error::Master(Code::File, "a file is inserted where the printer has none".into())),
        seq::ENCRYPTED => Ins::Bad(Error::Master(Code::Font, "a licensed font with encrypted character masks, which Drongo cannot decrypt".into())),
        seq::CONTINUED => Ins::Skipped("sequenceContinued after no sequence".into()),
        kind => Ins::Skipped(format!("a sequence of unknown type {kind}")),
    })
}

struct Parser {
    toks: std::vec::IntoIter<Tok>,
    peeked: Option<Tok>,
}

impl Parser {
    fn new(toks: Vec<Tok>) -> Parser {
        Parser { toks: toks.into_iter(), peeked: None }
    }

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
                Some(Tok::Seq(k, d)) => b.push(literal(k, &d)?),
                Some(Tok::Missing(name)) => b.push(Ins::Bad(Error::Master(Code::File, format!("file {name} is not on the printer")))),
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
            let instructions = match self.peek() {
                Some(Tok::Op(op::CONTENTINSTRUCTIONS)) => {
                    self.next();
                    Some(self.body(0)?)
                }
                _ => None,
            };
            let content = match self.peek() {
                Some(Tok::Op(op::END)) if instructions.is_none() => {
                    self.next();
                    return Ok(Block { preamble, nodes });
                }
                Some(Tok::Op(op::BEGIN)) => Content::Block(self.block(depth + 1)?),
                Some(Tok::Op(op::LBRACE)) => Content::Page(self.body(0)?),
                t => return Err(Error::Malformed(format!("unexpected {t:?} in a block"))),
            };
            nodes.push(Node { instructions, content });
        }
    }
}

/// A master's skeleton, no file in place.
pub fn parse(b: &[u8]) -> Result<Skeleton> {
    let mut p = Parser::new(tokens(b)?);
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
            correct_t: (0.5, 0.5),
            clip: Clip::NONE,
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
    /// A mark, and the call that placed it.
    Mark(Call),
}

/// A body being executed, told from every other: a mark is the call's that
/// placed it (§2.4.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Call(u64);

impl Call {
    /// The printer itself, which marks the stack around what it calls.
    const PRINTER: Call = Call(0);
}

/// Which operators a body may use (§3.1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// An instructions body: the base language alone.
    Instructions,
    /// A preamble: no operator that leaves an image.
    Preamble,
    Page,
}

/// What CORRECT, CORRECTMASK and CORRECTSPACE share (Table 4.2), in device
/// coordinates.
#[derive(Clone, Copy, Debug, Default)]
struct Correct {
    /// CORRECTMASK calls still to come (counted up in the first pass).
    masks: f64,
    /// Adjustable space still to come, the same way.
    sum: (f64, f64),
    /// What is still to be taken up between masks, and in spaces.
    mask: (f64, f64),
    space: (f64, f64),
}

/// How the pixels of a color canvas come in a master.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CanvasPixels {
    #[default]
    AsSent,
    /// Every two neighbours exchanged, as GlobalView for Windows sends a
    /// canvas printed by itself: it keeps color pictures in Windows' byte
    /// order and does not turn them back.  A picture in a document it does.
    Exchanged,
}

struct Interp<'a> {
    stack: Vec<Item>,
    steps: u64,
    depth: usize,
    /// The bodies being executed, the innermost last, and how many there
    /// have been.
    calls: Vec<Call>,
    called: u64,
    part: Part,
    /// The copy being made, counted from 1, and its name, for IFCOPY.
    copy: (usize, Value),
    st: Imager,
    page: Option<Raster>,
    fonts: &'a FontLibrary,
    faces: font::Cache,
    warnings: Vec<Warning>,
    /// How many more there were of each class than are kept.
    unreported: [usize; Class::ALL.len()],
    /// The page being imaged, counted from 1; 0 for a preamble.
    at: usize,
    values: Option<Values<'a>>,
    colors: Colors,
    canvas: CanvasPixels,
    correct: Correct,
    /// The characters shown on the page so far.
    marks: Vec<reading::Mark>,
}

impl<'a> Interp<'a> {
    fn new(fonts: &'a FontLibrary) -> Interp<'a> {
        Interp { stack: Vec::new(), steps: 0, depth: 0, calls: Vec::new(), called: 0, part: Part::Page, copy: (1, Value::Id("null".into())), st: Imager::new(), page: None, fonts, faces: font::Cache::default(), warnings: Vec::new(), unreported: [0; Class::ALL.len()], at: 0, values: None, colors: Colors::Black, canvas: CanvasPixels::AsSent, correct: Correct::default(), marks: Vec::new() }
    }

    /// The printer could not do as asked, and did the nearest thing.
    fn warn(&mut self, code: Code, text: String) {
        self.report(Class::AppearanceWarning, code, text);
    }

    /// Keep a warning, once a page however often it comes; one about what
    /// the printer lacks, once.
    fn report(&mut self, class: Class, code: Code, text: String) {
        let w = Warning { page: self.at, class, code, text };
        let known = |k: &Warning| k.class == w.class && k.text == w.text && (k.page == w.page || matches!(class, Class::AppearanceWarning | Class::AppearanceError));
        if self.warnings.iter().any(known) {
            return;
        }
        if self.warnings.iter().filter(|k| k.class == class).count() < class.most() {
            self.warnings.push(w);
        } else {
            self.unreported[class as usize] += 1;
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
            Some(mark) => {
                self.stack.push(mark);
                master(Code::Parse, "stack underflow at a mark")
            }
            None => master(Code::Parse, "stack underflow"),
        }
    }

    fn num(&mut self) -> Result<f64> {
        match self.pop()? {
            Value::Num(n) => Ok(n),
            v => master(Code::Parse, format!("expected a number, found {}", kind(&v))),
        }
    }

    fn card(&mut self) -> Result<usize> {
        let n = self.num()?;
        if n < 0.0 || n.fract() != 0.0 || n > 1e9 {
            return master(Code::Value, format!("expected a cardinal, found {n}"));
        }
        Ok(n as usize)
    }

    fn vec(&mut self) -> Result<Rc<Vector>> {
        match self.pop()? {
            Value::Vec(v) => Ok(v),
            v => master(Code::Parse, format!("expected a vector, found {}", kind(&v))),
        }
    }

    fn tf(&mut self) -> Result<Tf> {
        match self.pop()? {
            Value::T(t) => Ok(t),
            v => master(Code::Parse, format!("expected a transformation, found {}", kind(&v))),
        }
    }

    fn traj(&mut self) -> Result<Rc<Trajectory>> {
        match self.pop()? {
            Value::Traj(t) => Ok(t),
            v => master(Code::Parse, format!("expected a trajectory, found {}", kind(&v))),
        }
    }

    fn outline(&mut self) -> Result<Rc<Outline>> {
        match self.pop()? {
            Value::Outline(o) => Ok(o),
            v => master(Code::Parse, format!("expected an outline, found {}", kind(&v))),
        }
    }

    fn operator(&mut self) -> Result<Rc<Operator>> {
        match self.pop()? {
            Value::Op(o) => Ok(o),
            v => master(Code::Parse, format!("expected an operator, found {}", kind(&v))),
        }
    }

    fn pixels(&mut self) -> Result<Rc<PixelArray>> {
        match self.pop()? {
            Value::Pixels(p) => Ok(p),
            v => master(Code::Parse, format!("expected a pixel array, found {}", kind(&v))),
        }
    }

    /// Whether the samples about to be pushed are those of a canvas printed
    /// by itself: one sample a pixel, not interleaved, and not mirrored.  A
    /// document's pictures are mirrored, since its pages count y downward.
    fn canvas_next(&self) -> bool {
        matches!(self.stack.as_slice(), [.., Item::V(Value::Num(per_pixel)), Item::V(_), Item::V(Value::Num(interleaved)), Item::V(Value::T(m))]
            if *per_pixel == 1.0 && *interleaved == 0.0 && m.a * m.e - m.b * m.d > 0.0)
    }

    fn step(&mut self) -> Result<()> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return Err(Error::Limit("execution steps"));
        }
        Ok(())
    }

    /// Execute a body.  A master error in it is reported, and execution
    /// goes on at the UNMARK0 that answers this body's own mark; without
    /// one the error goes to whoever called it (§5.2.1).
    fn run(&mut self, body: &Body, frame: &mut [Value]) -> Result<()> {
        self.called += 1;
        let call = Call(self.called);
        self.calls.push(call);
        let r = self.execute(call, body, frame);
        self.calls.pop();
        r
    }

    fn execute(&mut self, call: Call, body: &Body, frame: &mut [Value]) -> Result<()> {
        let mut at = 0;
        while let Some(ins) = body.get(at) {
            at += 1;
            let Err(e) = self.instruction(ins, frame) else { continue };
            let e = self.reported(e)?;
            if self.unwind() != Some(call) {
                return Err(e);
            }
            match body[at..].iter().position(|i| matches!(i, Ins::Op(op::UNMARK0))) {
                Some(n) => at += n,
                None => return Err(e),
            }
        }
        Ok(())
    }

    /// A master error, reported once; any other ends the printing.
    fn reported(&mut self, e: Error) -> Result<Error> {
        match e {
            Error::Master(code, ref why) => {
                self.report(Class::MasterError, code, e.to_string());
                Ok(Error::Recovering(why.clone()))
            }
            Error::Recovering(_) => Ok(e),
            Error::NotInterpress | Error::Malformed(_) | Error::Limit(_) => Err(e),
        }
    }

    /// Drop what is above the topmost mark of a call still under way, and
    /// say whose it is.
    fn unwind(&mut self) -> Option<Call> {
        while let Some(i) = self.stack.last() {
            match i {
                Item::Mark(c) if *c == Call::PRINTER || self.calls.contains(c) => return Some(*c),
                _ => self.stack.pop(),
            };
        }
        None
    }

    /// `f` between MARK and UNMARK0: a master error in it ends it alone.
    /// Whether it came to its end.
    fn guarded(&mut self, f: impl FnOnce(&mut Self) -> Result<()>) -> Result<bool> {
        self.stack.push(Item::Mark(Call::PRINTER));
        let mut r = f(self);
        if r.is_ok() && !matches!(self.stack.last(), Some(Item::Mark(Call::PRINTER))) {
            r = master(Code::Parse, "values are left on the stack");
        }
        let r = r.map_or_else(|e| self.reported(e).map(|_| false), |()| Ok(true));
        while !matches!(self.stack.pop(), None | Some(Item::Mark(Call::PRINTER))) {}
        r
    }

    /// Execute a preamble's body with DOSAVEALL, leaving its frame in
    /// `frame`.  It may leave a frame of its own making instead and, under
    /// it, an environment, which nothing uses: SDS 14's CallPreamble.
    fn preamble(&mut self, b: &Body, frame: &mut Vec<Value>) -> Result<()> {
        self.saved(Save::All, |me| me.run(b, frame))?;
        let left = self.stack.iter().rev().take_while(|i| matches!(i, Item::V(_))).count();
        if left == 2 {
            let made = self.vec()?;
            if made.lower != 0 {
                return master(Code::Value, "a preamble's frame that does not start at 0");
            }
            frame.clone_from(&made.items);
        }
        if matches!(left, 1 | 2) {
            self.vec()?;
        }
        Ok(())
    }

    /// The call whose body is being executed.
    fn call_now(&self) -> Call {
        self.calls.last().copied().unwrap_or(Call::PRINTER)
    }

    fn instruction(&mut self, ins: &Ins, frame: &mut [Value]) -> Result<()> {
        self.step()?;
        match ins {
            Ins::Lit(v) => self.push(v.clone()),
            Ins::Op(o) => self.op(*o, frame),
            Ins::Body(o, b) => self.body_op(*o, b, frame),
            Ins::Pixels(Decompressor::Packed, v) if self.canvas == CanvasPixels::Exchanged && self.canvas_next() => {
                let ordered = pixels::neighbours_exchanged(v);
                self.push(Decompressor::Packed.apply(ordered.as_deref().unwrap_or(v))?)
            }
            Ins::Pixels(d, v) => self.push(d.apply(v)?),
            Ins::Bad(e) => Err(e.clone()),
            Ins::Skipped(why) => {
                self.report(Class::MasterWarning, Code::Parse, why.clone());
                Ok(())
            }
            Ins::Doubtful(v, why) => {
                self.report(Class::MasterWarning, Code::Value, why.clone());
                self.push(v.clone())
            }
        }
    }

    /// A body operator's body: `b MAKESIMPLECO DO` (§2.4.5), so what it
    /// stores in its frame is its own.
    fn nested(&mut self, b: &Body, frame: &[Value]) -> Result<()> {
        self.run(b, &mut frame.to_vec())
    }

    fn body_op(&mut self, o: u16, b: &Rc<Body>, frame: &[Value]) -> Result<()> {
        match o {
            op::MAKESIMPLECO => self.push(Value::Op(Rc::new(Operator::Composed { body: b.clone(), frame: Rc::new(frame.to_vec()) }))),
            op::DOSAVESIMPLEBODY => self.saved(Save::NonPersistent, |me| me.nested(b, frame)),
            op::IF => {
                if self.num()? != 0.0 {
                    self.nested(b, frame)?;
                }
                Ok(())
            }
            op::IFELSE => {
                if self.num()? != 0.0 {
                    self.nested(b, frame)?;
                    self.push(Value::Num(0.0))
                } else {
                    self.push(Value::Num(1.0))
                }
            }
            // The operator tells from the copy's number and name whether
            // this copy has the body.
            op::IFCOPY => {
                let test = self.operator()?;
                self.guarded(|me| {
                    let (number, name) = me.copy.clone();
                    me.push(Value::Num(number as f64))?;
                    me.push(name)?;
                    me.call(&test, Save::All)?;
                    if me.num()? != 0.0 {
                        me.saved(Save::All, |me| me.nested(b, frame))?;
                    }
                    Ok(())
                })?;
                Ok(())
            }
            _ => self.correct(b, frame),
        }
    }

    /// CORRECT: the body once without its image, to see where it ends, then
    /// again with its spaces, and if they do not suffice the gaps between
    /// its masks, adjusted to end at the measure (§4.10.1).
    fn correct(&mut self, b: &Rc<Body>, frame: &[Value]) -> Result<()> {
        let length = |p: (f64, f64)| p.0.hypot(p.1);
        let start = (self.st.cpx, self.st.cpy);
        let no_image = self.st.no_image;
        self.st.no_image = 1.0;
        self.correct = Correct::default();
        self.pass(1.0, b, frame)?;
        self.st.no_image = no_image;
        let measure = (self.st.correct_mx, self.st.correct_my);
        let target = (start.0 + measure.0, start.1 + measure.1);
        let end = (self.st.cpx, self.st.cpy);
        let short = (target.0 - end.0, target.1 - end.1);
        (self.st.cpx, self.st.cpy) = start;
        // A measure never set is no measure to correct to.
        if measure == (0.0, 0.0) {
            return self.pass(0.0, b, frame);
        }
        if length(short) <= length(self.st.correct_t) {
            self.pass(0.0, b, frame)?;
            (self.st.cpx, self.st.cpy) = target;
            return Ok(());
        }
        let c = &mut self.correct;
        c.masks -= 1.0;
        c.space = short;
        let shrink = self.st.correct_shrink;
        if length(short) > shrink * length(c.sum) && length(measure) < length((end.0 - start.0, end.1 - start.1)) {
            // The spaces give all they may; the gaps between masks the rest.
            c.mask = (short.0 + shrink * c.sum.0, short.1 + shrink * c.sum.1);
            c.space = (short.0 - c.mask.0, short.1 - c.mask.1);
            if c.sum.0 == 0.0 && c.space.0 != 0.0 {
                (c.mask.0, c.space.0) = (c.space.0, 0.0);
            }
            if c.sum.1 == 0.0 && c.space.1 != 0.0 {
                (c.mask.1, c.space.1) = (c.space.1, 0.0);
            }
        }
        self.pass(2.0, b, frame)?;
        // A single mask without spaces stays where it is.
        (self.st.cpx, self.st.cpy) = target;
        Ok(())
    }

    /// One pass over CORRECT's body, the stack below it protected.
    fn pass(&mut self, pass: f64, b: &Rc<Body>, frame: &[Value]) -> Result<()> {
        let before = std::mem::replace(&mut self.st.correct_pass, pass);
        let r = self.guarded(|me| me.saved(Save::NonPersistent, |me| me.nested(b, frame)));
        self.st.correct_pass = before;
        r.map(|_| ())
    }

    fn correct_mask(&mut self) {
        let c = &mut self.correct;
        if self.st.correct_pass == 1.0 {
            c.masks += 1.0;
        } else if self.st.correct_pass == 2.0 && c.masks > 0.0 {
            let by = (c.mask.0 / c.masks, c.mask.1 / c.masks);
            c.mask = (c.mask.0 - by.0, c.mask.1 - by.1);
            c.masks -= 1.0;
            self.st.cpx += by.0;
            self.st.cpy += by.1;
        }
    }

    /// A space of (`x`, `y`) in the coordinates of `t` that may be adjusted.
    fn correct_space(&mut self, x: f64, y: f64) {
        let d = self.st.t.vector(x, y);
        let c = &mut self.correct;
        if self.st.correct_pass == 1.0 {
            c.sum = (c.sum.0 + d.0, c.sum.1 + d.1);
        } else if self.st.correct_pass == 2.0 {
            let part = |d: f64, space: f64, sum: f64| if sum == 0.0 { 0.0 } else { d * space / sum };
            let by = (part(d.0, c.space.0, c.sum.0), part(d.1, c.space.1, c.sum.1));
            c.sum = (c.sum.0 - d.0, c.sum.1 - d.1);
            c.space = (c.space.0 - by.0, c.space.1 - by.1);
            self.st.cpx += by.0;
            self.st.cpy += by.1;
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
            Operator::Ask(asked) => {
                let name = match self.pop()? {
                    Value::Id(name) => name,
                    v => return master(Code::Parse, format!("expected an identifier, found {}", kind(&v))),
                };
                let answer = self.values.and_then(|v| v(*asked, &name)).map(|a| match a {
                    Answer::Number(n) => Value::Num(n),
                    Answer::Text(s) => vector(crate::xns::xchar::codes(&s).map(|c| Value::Num(f64::from(c))).collect()),
                    Answer::Identifier(s) => Value::Id(s.into()),
                });
                // An instruction's value comes with 1 on top, or only 0.
                match (asked, answer) {
                    (Asked::Printer, a) => self.push(a.unwrap_or(Value::Num(0.0))),
                    (Asked::Instruction, None) => self.push(Value::Num(0.0)),
                    (Asked::Instruction, Some(a)) => {
                        self.push(a)?;
                        self.push(Value::Num(1.0))
                    }
                }
            }
            Operator::Composed { body, frame } => {
                let (body, mut frame) = (body.clone(), (**frame).clone());
                self.saved(save, |me| me.run(&body, &mut frame))
            }
            Operator::Decompress(d) => {
                let v = self.vec()?;
                self.push(d.apply(&v.items)?)
            }
            Operator::ColorModel(m) => {
                let params = self.vec()?;
                match color::make(*m, &params.items) {
                    Ok(op) => self.push(Value::Op(Rc::new(Operator::Color(Rc::new(op))))),
                    Err(e) => master(Code::Value, e),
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
        match self.part {
            Part::Instructions if imaging(o) => return master(Code::Parse, format!("operator {o} may not be used in printing instructions")),
            Part::Preamble if masking(o) => self.report(Class::MasterWarning, Code::Parse, format!("operator {o} makes no image in a preamble")),
            Part::Instructions | Part::Preamble | Part::Page => {}
        }
        match o {
            NOP => {}
            // Vectors.
            GET => {
                let j = self.num()?;
                let v = self.vec()?;
                let i = j - v.lower as f64;
                match (i >= 0.0 && i.fract() == 0.0).then(|| v.items.get(i as usize)).flatten() {
                    Some(x) => self.push(x.clone())?,
                    None => return master(Code::Value, format!("index {j} outside a vector")),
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
                    return master(Code::Value, "bad vector bounds");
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
                let v = self.properties()?;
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
                let v = self.properties()?;
                match prop(&v, &name) {
                    Some(x) => self.push(x)?,
                    None => return master(Code::Function, "no such property"),
                }
            }
            MERGEPROP => {
                let b = self.properties()?;
                let a = self.properties()?;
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
                    None => return master(Code::Value, format!("frame index {j}")),
                }
            }
            FSET => {
                let j = self.card()?;
                let x = self.pop()?;
                match frame.get_mut(j) {
                    Some(v) => *v = x,
                    None => return master(Code::Value, format!("frame index {j}")),
                }
            }
            // Operators.
            DO | DOSAVE | DOSAVEALL => {
                let f = self.operator()?;
                self.call(&f, [Save::None, Save::NonPersistent, Save::All][usize::from(o - DO)])?;
            }
            FINDOPERATOR => {
                let v = self.vec()?;
                let asked = match name_of(&v).as_str() {
                    "xerox/getinstructionvalue" => Asked::Instruction,
                    "xerox/getprintervalue" => Asked::Printer,
                    name => return master(Code::Function, format!("no operator {name}")),
                };
                self.push(Value::Op(Rc::new(Operator::Ask(asked))))?;
            }
            FINDDECOMPRESSOR => {
                let v = self.vec()?;
                let name = name_of(&v);
                match Decompressor::named(&name) {
                    Some(d) => self.push(Value::Op(Rc::new(Operator::Decompress(d))))?,
                    None if name == "xerox/adaptive" => return master(Code::Function, pixels::ADAPTIVE),
                    None => return master(Code::Function, format!("no decompressor {name}")),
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
                // Xerox's own LIB>ILF rolls one of none under an old picture.
                if depth == 0 {
                    return Ok(());
                }
                if first > depth {
                    return master(Code::Value, "ROLL past its depth");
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
                self.stack.push(Item::Mark(self.call_now()));
                for x in v {
                    self.push(x)?;
                }
            }
            UNMARK => {
                let n = self.card()?;
                let v = self.take(n)?;
                self.unmark()?;
                for x in v {
                    self.push(x)?;
                }
            }
            UNMARK0 => self.unmark()?,
            COUNT => {
                let n = self.stack.iter().rev().take_while(|i| matches!(i, Item::V(_))).count();
                self.push(Value::Num(n as f64))?;
            }
            ERROR => {
                let code = self.num()?;
                let message = self.vec()?;
                let text = crate::xns::xchar::text(message.items.iter().filter_map(|v| if let Value::Num(n) = v { Some(*n as u16) } else { None }));
                let class = match code as i64 {
                    0 => Class::MasterError,
                    10 => Class::MasterWarning,
                    50 => Class::AppearanceError,
                    60 => Class::AppearanceWarning,
                    100 => Class::Comment,
                    _ => {
                        self.report(Class::MasterWarning, Code::Said, format!("the master reported an error of no class, {code}: {text}"));
                        return Ok(());
                    }
                };
                self.report(class, Code::Said, text.clone());
                if class == Class::MasterError {
                    return Err(Error::Recovering(text));
                }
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
                    DIV | MOD | REM if b == 0.0 => return master(Code::Value, "division by zero"),
                    DIV => a / b,
                    MOD => a - b * (a / b).floor(),
                    REM => a - b * (a / b).trunc(),
                    GT => bool(a > b),
                    GE => bool(a >= b),
                    AND => bool(a != 0.0 && b != 0.0),
                    _ => bool(a != 0.0 || b != 0.0),
                };
                if !r.is_finite() {
                    self.report(Class::MasterWarning, Code::Value, "a number too large".into());
                }
                self.push(Value::Num(if r.is_nan() { 0.0 } else { r.clamp(f64::MIN, f64::MAX) }))?;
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
                    Value::Vec(v) if v.lower == 0 => v.items.iter().map(|x| if let Value::Num(n) = x { Ok(*n) } else { master(Code::Value, "a maxSampleValue that is not a number") }).collect::<Result<Vec<f64>>>()?,
                    _ => return master(Code::Value, "a maxSampleValue that is neither a number nor a vector from 0"),
                };
                let per_pixel = self.card()?;
                if per_pixel == 0 || (max.len() != 1 && max.len() != per_pixel) {
                    return master(Code::Value, "a pixel array whose maxSampleValue does not fit its samples per pixel");
                }
                let y_pixels = self.card()?;
                let x_pixels = self.card()?;
                let need = x_pixels.checked_mul(y_pixels).and_then(|n| n.checked_mul(per_pixel)).filter(|&n| n <= MAX_VECTOR).ok_or(Error::Limit("pixel array"))?;
                if samples.items.len() != need {
                    self.report(Class::MasterWarning, Code::Value, format!("a pixel array of {need} samples is given {}", samples.items.len()));
                }
                let mut s: Vec<u16> = samples.items.iter().take(need).map(|v| if let Value::Num(n) = v { n.clamp(0.0, 65535.0) as u16 } else { 0 }).collect();
                s.resize(need, 0);
                self.push(Value::Pixels(Rc::new(PixelArray { x_pixels, y_pixels, per_pixel, max, interleaved, m, samples: Rc::new(s) })))?;
            }
            EXTRACTPIXELARRAY => {
                let select = self.vec()?;
                let p = self.pixels()?;
                let sel: Vec<usize> = select.items.iter().filter_map(|v| if let Value::Num(n) = v { Some(*n as usize) } else { None }).filter(|&i| i < p.per_pixel).collect();
                if sel.is_empty() || sel.len() != select.items.len() {
                    return master(Code::Value, "EXTRACTPIXELARRAY of samples the pixel array has not got");
                }
                if sel.len().checked_mul(p.x_pixels * p.y_pixels).is_none_or(|n| n > MAX_VECTOR) {
                    return Err(Error::Limit("pixel array"));
                }
                let mut s = Vec::with_capacity(p.x_pixels * p.y_pixels * sel.len());
                for &i in &sel {
                    for x in 0..p.x_pixels {
                        for y in 0..p.y_pixels {
                            s.push(p.sample(x, y, i));
                        }
                    }
                }
                let max = sel.iter().map(|&i| p.max.get(i).or(p.max.first()).copied().unwrap_or(1.0)).collect();
                self.push(Value::Pixels(Rc::new(PixelArray { x_pixels: p.x_pixels, y_pixels: p.y_pixels, per_pixel: sel.len(), max, interleaved: false, m: p.m, samples: Rc::new(s) })))?;
            }
            // Color.
            MAKEGRAY | SETGRAY => {
                let f = self.num()?.clamp(0.0, 1.0);
                self.color(o == SETGRAY, Color::gray(f))?;
            }
            FINDCOLOR => {
                let v = self.vec()?;
                let n = name_of(&v);
                let c = match (color::named(&n), n.rsplit('/').next().unwrap_or("")) {
                    (Some(c), _) => c,
                    (None, "white") => Constant::Gray(0.0),
                    (None, "black") => Constant::Gray(1.0),
                    _ => {
                        self.report(Class::AppearanceError, Code::Function, format!("color {n} printed as black"));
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
                        self.warn(Code::Function, format!("color model {n} taken as {m:?}"));
                        m
                    }))
                } else {
                    Operator::Color(Rc::new(color::found(&n)))
                };
                self.push(Value::Op(Rc::new(o)))?;
            }
            MAKESAMPLEDBLACK | SETSAMPLEDBLACK => {
                let clear = self.num()? != 0.0;
                let (pa, to_device) = self.placed(o == SETSAMPLEDBLACK)?;
                pa.black()?;
                let half = pa.max.first().map_or(1.0, |m| m / 2.0);
                let white = if clear { Pixel::Clear } else { Pixel::of(&Constant::Gray(0.0)) };
                let pixels = pa.colors(|s| Ok(if f64::from(s[0]) >= half && s[0] != 0 { Pixel::BLACK } else { white }))?;
                self.color(o == SETSAMPLEDBLACK, Color::Sampled { pixels: Rc::new(pixels), to_device })?;
            }
            MAKESAMPLEDCOLOR | SETSAMPLEDCOLOR => {
                let color = self.operator()?;
                let (pa, to_device) = self.placed(o == SETSAMPLEDCOLOR)?;
                let pixels = pa.colors(|s| {
                    self.step()?;
                    self.push(vector(s.iter().map(|&n| Value::Num(f64::from(n))).collect()))?;
                    self.call(&color, Save::All)?;
                    match self.pop()? {
                        Value::Color(c) => match &*c {
                            Color::Constant(c) => Ok(Pixel::of(c)),
                            Color::Sampled { .. } => master(Code::Parse, "a color operator that makes a sampled color"),
                        },
                        v => master(Code::Parse, format!("a color operator that makes {}", kind(&v))),
                    }
                })?;
                self.color(o == SETSAMPLEDCOLOR, Color::Sampled { pixels: Rc::new(pixels), to_device })?;
            }
            // Trajectories and outlines.
            MOVETO => {
                let y = self.num()?;
                let x = self.num()?;
                self.push(Value::Traj(Rc::new(Trajectory::at((x, y)))))?;
            }
            LINETO => {
                let y = self.num()?;
                let x = self.num()?;
                self.extend(|t| t.line_to((x, y)))?;
            }
            LINETOX => {
                let x = self.num()?;
                self.extend(|t| t.line_to((x, t.last().1)))?;
            }
            LINETOY => {
                let y = self.num()?;
                self.extend(|t| t.line_to((t.last().0, y)))?;
            }
            CURVETO => {
                let y3 = self.num()?;
                let x3 = self.num()?;
                let y2 = self.num()?;
                let x2 = self.num()?;
                let y1 = self.num()?;
                let x1 = self.num()?;
                self.extend(|t| t.curve_to((x1, y1), (x2, y2), (x3, y3)))?;
            }
            CONICTO => {
                let s = self.num()?;
                if !(0.0..=1.0).contains(&s) {
                    return master(Code::Value, "a conic whose shape is not from 0 to 1");
                }
                let y2 = self.num()?;
                let x2 = self.num()?;
                let y1 = self.num()?;
                let x1 = self.num()?;
                self.extend(|t| t.conic_to((x1, y1), (x2, y2), s))?;
            }
            ARCTO => {
                let y2 = self.num()?;
                let x2 = self.num()?;
                let y1 = self.num()?;
                let x1 = self.num()?;
                self.extend(|t| t.arc_to((x1, y1), (x2, y2)))?;
            }
            MAKEOUTLINE | MAKEOUTLINEODD => {
                let n = self.card()?;
                let v = self.take(n)?;
                let trajs = v.into_iter().map(|t| if let Value::Traj(t) = t { Ok((*t).clone()) } else { master(Code::Parse, "an outline of non-trajectories") }).collect::<Result<_>>()?;
                self.push(Value::Outline(Rc::new(Outline { trajs, even_odd: o == MAKEOUTLINEODD })))?;
            }
            // Masks.
            MASKFILL | MASKFILLPARITY => {
                let ol = self.outline()?;
                self.paint(&self.on_page(&ol), ol.even_odd || o == MASKFILLPARITY);
            }
            MASKRECTANGLE => {
                let h = self.num()?;
                let w = self.num()?;
                let y = self.num()?;
                let x = self.num()?;
                self.rectangle((x, y), w, h);
            }
            MASKTRAPEZOIDX => {
                let x4 = self.num()?;
                let y3 = self.num()?;
                let x3 = self.num()?;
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
                self.paint_master(&[(x1, y1), (x1, y2), (x3, y3), (x3, y4)]);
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
                // Its corner on a whole dot, as TRANS puts it.
                let corner = self.st.t.point(x0, y - dy - h);
                self.saved(Save::NonPersistent, |me| {
                    (me.st.t.c, me.st.t.f) = (corner.0.round(), corner.1.round());
                    me.rectangle((0.0, 0.0), x - x0, h);
                    Ok(())
                })?;
            }
            MASKSTROKE | MASKSTROKECLOSED => {
                let t = self.traj()?;
                self.stroke(&t.flat(&self.st.t), o == MASKSTROKECLOSED);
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
                let pat: Vec<f64> = pattern.items.iter().map(|v| if let Value::Num(n) = v { *n } else { -1.0 }).collect();
                if pat.iter().any(|&q| q < 0.0) || pat.iter().sum::<f64>() <= 0.0 {
                    return master(Code::Value, "a dash pattern without lengths");
                }
                for piece in path::dashes(&t.flat(&self.st.t), &pat, offset, length) {
                    self.stroke(&piece, false);
                }
            }
            MASKPIXEL => {
                let pa = self.pixels()?;
                pa.black()?;
                self.mask_pixel(&pa);
            }
            CLIPRECTANGLE => {
                let h = self.num()?;
                let w = self.num()?;
                let y = self.num()?;
                let x = self.num()?;
                self.clip(&Outline { trajs: vec![Trajectory::lines(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)])], even_odd: false });
            }
            CLIPOUTLINE => {
                let ol = self.outline()?;
                self.clip(&ol);
            }
            // Fonts and characters.
            FINDFONT => {
                let v = self.vec()?;
                let name = name_of(&v);
                let (face, warning) = self.faces.find(self.fonts, &name);
                if let Some(w) = warning {
                    self.warn(Code::Substitution, w);
                }
                self.push(Value::Font(Rc::new(Font { face, m: Tf::IDENTITY })))?;
            }
            MAKEFONT => {
                let fd = self.vec()?;
                self.push(Value::Font(Rc::new(Font { face: Rc::new(Face::from_vector(fd)), m: Tf::IDENTITY })))?;
            }
            MODIFYFONT => {
                let m = self.tf()?;
                let f = font_of(&self.pop()?)?;
                self.push(Value::Font(Rc::new(Font { face: f.face.clone(), m: f.m.then(&m) })))?;
            }
            ALTERNATEMETRICS => {
                let name = self.pop()?;
                let f = font_of(&self.pop()?)?;
                let Some(face) = f.face.with_metrics(&name) else {
                    return master(Code::Font, "the font has no alternate metrics of that name");
                };
                self.push(Value::Font(Rc::new(Font { face: Rc::new(face), m: f.m })))?;
            }
            SETFONT => {
                let n = self.card()?;
                match frame.get(n).map(font_of) {
                    Some(Ok(f)) => self.st.font = Some(f),
                    _ => return master(Code::Font, format!("SETFONT {n}: no font there")),
                }
            }
            SHOW | SHOWBACKWARD => {
                let way = if o == SHOW { Way::Forward } else { Way::Backward };
                let v = self.vec()?;
                for c in v.items.clone() {
                    self.show_char(&c, way)?;
                }
            }
            SHOWANDXREL => {
                let v = self.vec()?;
                for (i, c) in v.items.clone().iter().enumerate() {
                    if i % 2 == 0 {
                        self.show_char(c, Way::Forward)?;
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
                    self.show_char(c, Way::Forward)?;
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
            CORRECTMASK => self.correct_mask(),
            CORRECTSPACE => {
                let y = self.num()?;
                let x = self.num()?;
                self.correct_space(x, y);
            }
            SETCORRECTMEASURE => {
                let y = self.num()?;
                let x = self.num()?;
                (self.st.correct_mx, self.st.correct_my) = self.st.t.vector(x, y);
            }
            SETCORRECTTOLERANCE => {
                let y = self.num()?;
                let x = self.num()?;
                self.st.correct_t = self.st.t.vector(x, y);
            }
            SPACE => {
                let x = self.num()?;
                self.rel(x, 0.0);
                self.correct_space(x, 0.0);
            }
            _ => return master(Code::Function, format!("unknown operator {o}")),
        }
        Ok(())
    }

    /// Take off a mark of this call's own.
    fn unmark(&mut self) -> Result<()> {
        match self.stack.last() {
            Some(Item::Mark(c)) if *c == self.call_now() => {
                self.stack.pop();
                Ok(())
            }
            Some(Item::Mark(_)) => master(Code::Parse, "the mark on the stack is another body's"),
            _ => master(Code::Parse, "no mark where UNMARK looks for one"),
        }
    }

    /// A property vector: names and values in turn.
    fn properties(&mut self) -> Result<Rc<Vector>> {
        let v = self.vec()?;
        if v.items.len().is_multiple_of(2) { Ok(v) } else { master(Code::Parse, "a property vector with a name and no value") }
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

    /// Add to the trajectory on the stack.
    fn extend(&mut self, add: impl FnOnce(&mut Trajectory)) -> Result<()> {
        let mut t = Rc::unwrap_or_clone(self.traj()?);
        add(&mut t);
        if t.segment_count() > raster::MAX_EDGES {
            return Err(Error::Limit("trajectory"));
        }
        self.push(Value::Traj(Rc::new(t)))
    }

    /// A pixel array and where its color lies: the transformation on the
    /// stack, followed by the current one for SETSAMPLED.
    fn placed(&mut self, set: bool) -> Result<(Rc<PixelArray>, Tf)> {
        let m = self.tf()?;
        let pa = self.pixels()?;
        let um = if set { m.then(&self.st.t) } else { m };
        let to_device = pa.m.then(&um);
        Ok((pa, to_device))
    }

    /// Make `c` the current color, or leave it on the stack.
    fn color(&mut self, set: bool, c: Color) -> Result<()> {
        if set {
            self.st.color = Rc::new(c);
            return Ok(());
        }
        self.push(Value::Color(Rc::new(c)))
    }

    fn rel(&mut self, x: f64, y: f64) {
        let (dx, dy) = self.st.t.vector(x, y);
        self.st.cpx += dx;
        self.st.cpy += dy;
    }

    /// The transformation with the current position as its origin, on a
    /// whole dot.
    fn position(&self) -> Tf {
        Tf { c: self.st.cpx.round(), f: self.st.cpy.round(), ..self.st.t }
    }

    fn cp(&self) -> Result<(f64, f64)> {
        match self.st.t.inverse() {
            Some(i) => Ok(i.point(self.st.cpx, self.st.cpy)),
            None => master(Code::Value, "the transformation cannot be inverted"),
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
            24 => Value::Clipper(s.clip.clone()),
            _ => return master(Code::Value, format!("no imager variable {j}")),
        })
    }

    fn iset(&mut self, j: usize, v: Value) -> Result<()> {
        let num = |v: &Value| if let Value::Num(n) = v { Ok(*n) } else { master(Code::Parse, format!("imager variable {j} takes a number")) };
        let s = &mut self.st;
        match j {
            0 => s.cpx = num(&v)?,
            1 => s.cpy = num(&v)?,
            2 => s.correct_mx = num(&v)?,
            3 => s.correct_my = num(&v)?,
            4 => match v {
                Value::T(t) => s.t = t,
                _ => return master(Code::Parse, "T takes a transformation"),
            },
            5 => s.priority = num(&v)?,
            6..=11 => return master(Code::Value, "the medium and field are the printer's"),
            12 => s.font = Some(font_of(&v)?),
            13 => match v {
                Value::Color(c) => s.color = c,
                _ => return master(Code::Parse, "color takes a color"),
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
                _ => return master(Code::Parse, "clipper takes a clipper"),
            },
            _ => return master(Code::Value, format!("no imager variable {j}")),
        }
        Ok(())
    }

    fn paint_now(&self) -> Option<Paint> {
        if self.st.no_image != 0.0 || self.page.is_none() {
            return None;
        }
        match &*self.st.color {
            Color::Constant(c) => Some(Paint::Constant(Pixel::of(c))),
            Color::Sampled { pixels, to_device } => {
                let t = to_device.inverse()?;
                Some(Paint::Sampled { pixels: pixels.clone(), inverse: [t.a, t.b, t.c, t.d, t.e, t.f] })
            }
        }
    }

    fn paint(&mut self, polys: &[Vec<(f64, f64)>], even_odd: bool) {
        if let (Some(paint), Some(page)) = (self.paint_now(), self.page.as_mut()) {
            page.fill(polys, even_odd, &paint, &self.st.clip);
        }
    }

    fn paint_master(&mut self, pts: &[(f64, f64)]) {
        let poly: Vec<(f64, f64)> = pts.iter().map(|&(x, y)| self.st.t.point(x, y)).collect();
        self.paint(&[poly], false);
    }

    /// An upright rectangle has at least a dot each way, wherever it falls:
    /// a rule thinner than a dot must not vanish between two rows.
    fn rectangle(&mut self, (x, y): (f64, f64), w: f64, h: f64) {
        let mut p = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)].map(|(x, y)| self.st.t.point(x, y)).to_vec();
        if w != 0.0 && h != 0.0 && raster::is_upright_rectangle(&p) {
            let a_dot = |a: f64, b: f64| {
                let (lo, hi) = (a.min(b), a.max(b));
                if (lo - 0.5).ceil() + 0.5 < hi {
                    return (lo, hi);
                }
                let at = f64::midpoint(lo, hi).floor();
                (at, at + 1.0)
            };
            let ((x0, x1), (y0, y1)) = (a_dot(p[0].0, p[2].0), a_dot(p[0].1, p[2].1));
            p = vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        }
        self.paint(&[p], false);
    }

    /// An outline's polygons in device coordinates.
    fn on_page(&self, ol: &Outline) -> Vec<Vec<(f64, f64)>> {
        let t = &self.st.t;
        ol.trajs.iter().map(|j| j.flat(t).into_iter().map(|(x, y)| t.point(x, y)).collect()).collect()
    }

    fn stroke(&mut self, points: &[(f64, f64)], closed: bool) {
        if !closed && self.st.stroke_end == 0.0 && self.st.no_image == 0.0 && points.windows(2).all(|w| w[0] == w[1]) {
            self.report(Class::AppearanceError, Code::Value, "a square-ended stroke of a single point has no direction".into());
        }
        let pen = Pen { width: self.st.stroke_width, end: End::of(self.st.stroke_end), joint: Joint::of(self.st.stroke_joint) };
        self.paint(&pen.stroke(points, closed, &self.st.t), false);
    }

    fn mask_pixel(&mut self, pa: &PixelArray) {
        let net = pa.m.then(&self.st.t);
        let (Some(paint), Some(inv), Some(page)) = (self.paint_now(), net.inverse(), self.page.as_mut()) else { return };
        let (w, h) = (pa.x_pixels as f64, pa.y_pixels as f64);
        let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].map(|(x, y)| net.point(x, y));
        page.stamp(&corners, &paint, &self.st.clip, |x, y| {
            let (px, py) = inv.point(x, y);
            px >= 0.0 && py >= 0.0 && px < w && py < h && pa.sample(px as usize, py as usize, 0) != 0
        });
    }

    fn clip(&mut self, ol: &Outline) {
        let polys = self.on_page(ol);
        if let Some(page) = &self.page {
            self.st.clip = self.st.clip.within(&polys, ol.even_odd, page.width, page.height);
        }
    }

    /// One character of the current font at the current position.
    fn show_char(&mut self, code: &Value, way: Way) -> Result<()> {
        let Some(f) = self.st.font.clone() else { return master(Code::Font, "SHOW without a font") };
        let face = f.face.clone();
        let (from, marks) = ((self.st.cpx, self.st.cpy), self.marks.len());
        let up = f.m.then(&self.st.t).vector(0.0, 1.0);
        self.saved(Save::NonPersistent, |me| face.show(me, &f, code, way))?;
        // A character that a font makes of others is one all the same.
        self.marks.truncate(marks);
        if let (Value::Num(c), Some(_)) = (code, &self.page) {
            if marks < reading::MOST {
                let here = (self.st.cpx, self.st.cpy);
                let (from, to) = if way == Way::Backward { (here, from) } else { (from, here) };
                self.marks.push(reading::Mark { code: face.standard(*c as i64), from, to, up });
            }
        }
        Ok(())
    }
}

/// Whether an operator is one of the imager's (IMAGE, §3.1.1), not of the
/// base language.
fn imaging(o: u16) -> bool {
    use op::*;
    matches!(o, SETXY..=SPACE | IGET | ISET | SHOW..=MOVETO | CORRECT | MASKCHAR..=TRANS | CURVETO..=MASKPIXEL)
}

/// Whether it leaves an image: one with MASK in its name, or made of one.
fn masking(o: u16) -> bool {
    use op::*;
    matches!(o, SHOW | MASKSTROKE | MASKCHAR..=SHOWANDXREL | MASKFILLPARITY..=MASKTRAPEZOIDY | MASKUNDERLINE | MASKSTROKECLOSED..=MASKDASHEDSTROKE | MASKPIXEL)
}

/// A font, or Interpress 2.1's: a vector of character operators.
fn font_of(v: &Value) -> Result<Rc<Font>> {
    match v {
        Value::Font(f) => Ok(f.clone()),
        Value::Vec(v) => Ok(Rc::new(Font { face: Rc::new(Face::Operators(v.clone())), m: Tf::IDENTITY })),
        v => master(Code::Parse, format!("expected a font, found {}", kind(v))),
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
    v.items.chunks(2).find(|p| p.len() == 2 && p[0].same_name(name)).map(|p| p[1].clone())
}

/// A universal name, its identifiers joined with `/`.
pub fn name_of(v: &Vector) -> String {
    v.items.iter().map(|x| if let Value::Id(s) = x { s.to_string() } else { "?".into() }).collect::<Vec<_>>().join("/")
}

/// Whether a file is what a page body takes in rather than a master of its
/// own: its first BEGIN is not followed by a preamble.
pub fn is_fragment(file: &[u8]) -> bool {
    let Ok(toks) = tokens(file) else { return false };
    let mut rest = toks.iter().skip_while(|t| !matches!(t, Tok::Op(op::BEGIN)));
    rest.next().is_some() && !matches!(rest.next(), Some(Tok::Op(op::LBRACE)))
}

/// Run a font master's preamble and take the property vector it leaves.
pub fn font_vector(bytes: &[u8]) -> Result<Rc<Vector>> {
    let sk = parse(bytes)?;
    let lib = FontLibrary::default();
    let mut ip = Interp::new(&lib);
    let mut frame = job::top_frame();
    let bodies = std::iter::once(&sk.block.preamble).chain(sk.block.nodes.iter().filter_map(|n| if let Content::Page(b) = &n.content { Some(b) } else { None }));
    for b in bodies {
        ip.run(b, &mut frame)?;
        if let Some(Item::V(Value::Vec(v))) = ip.stack.last() {
            return Ok(v.clone());
        }
    }
    master(Code::Font, "the font master leaves no font")
}

#[cfg(test)]
mod tests;
