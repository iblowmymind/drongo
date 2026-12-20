//! Interpress color beyond gray: the color model operators and named
//! colors of the Xerox Color Encoding Standard, and how a highlight color
//! printer turns a color into black and highlight toner.
//!
//! The Interpress standard leaves colors to the printer's environment
//! (XNSS 048601 §4.7.1); the names and the meaning of each model's
//! parameters come from the Color Encoding Standard as Cedar 10's Imager
//! implements it (`ImagerColorImpl.mesa`, PARC archive
//! `[CDMiwok_01]<bonsai2.0>cedar>release>imager>`, 1993).  GlobalView 2.1
//! carries the same implementation under the same names (the GVX 2.1 CD's
//! `CESPackage`: `ImagerColorESImpl`, `ImagerColorES2Impl`).
//!
//! The highlight mapping is Cedar's `ImagerHighlightContextImpl.mesa`
//! (`<bonsai2.0>cedar>release>HighlightPrinting>`), written for the Xerox
//! 4850 ("Siena") page buffers: a color whose operator gives highlight
//! coordinates directly (`Xerox/HighlightLinear` on a white base) prints
//! them as they are; any other color goes through Harrington's pictorial
//! mapping on its YES coordinates; a gray is black toner alone.

use super::{Color, Value};
use std::rc::Rc;

/// A constant color.
#[derive(Clone, Debug, PartialEq)]
pub enum Constant {
    /// MAKEGRAY's f: 0 white .. 1 black.
    Gray(f64),
    /// Red, green and blue intensities, 0 .. 1; with, for a highlight
    /// color that may pass straight through to a highlight printer, its
    /// base (white) and highlight amounts.
    Chromatic { rgb: [f64; 3], highlight: Option<[f64; 2]> },
}

fn clip01(x: f64) -> f64 {
    if x.is_nan() {
        0.0
    } else {
        x.clamp(0.0, 1.0)
    }
}

/// Intensity from red, green and blue, with Cedar 10's coefficients
/// (`ApplyRGB`: before Cedar 10 it was 0.30, 0.59, 0.11).
pub fn intensity([r, g, b]: [f64; 3]) -> f64 {
    clip01(0.253 * r + 0.684 * g + 0.063 * b)
}

impl Constant {
    pub fn rgb(&self) -> [f64; 3] {
        match self {
            Constant::Gray(f) => {
                let y = 1.0 - clip01(*f);
                [y, y, y]
            }
            Constant::Chromatic { rgb, .. } => *rgb,
        }
    }

    /// The gray a black-only printer prints it as.
    pub fn gray(&self) -> f64 {
        match self {
            Constant::Gray(f) => *f,
            Constant::Chromatic { rgb, .. } => 1.0 - intensity(*rgb),
        }
    }
}

/// Black and highlight toner for a constant color, each 0 .. 1, adding
/// up to at most 1.
pub fn toners(c: &Constant, ink: &Ink) -> (f64, f64) {
    match c {
        Constant::Gray(f) => (clip01(*f), 0.0),
        // HighlightTransform: black is what neither base nor highlight
        // covers.
        Constant::Chromatic { highlight: Some([b, h]), .. } => {
            let k = clip01(1.0 - (b + h));
            (k, h.clamp(0.0, 1.0 - k))
        }
        // PictorialTransform.
        Constant::Chromatic { rgb, highlight: None } => {
            let (y, e, s) = yes(*rgb);
            let denom = (e * e + s * s) * ink.e2s2_squared;
            let h = if denom == 0.0 { 0.0 } else { (((ink.e * e) + (ink.s * s)).powi(3) / denom).max(0.0) };
            let w = (1.0 - h).min(y - h * ink.y);
            let k = clip01(1.0 - h - w);
            (k, h.clamp(0.0, 1.0 - k))
        }
    }
}

/// YES from red, green and blue (Cedar's `matYESFromRGB`).
fn yes([r, g, b]: [f64; 3]) -> (f64, f64, f64) {
    (0.253 * r + 0.684 * g + 0.063 * b, (r - g) / 2.0, (r + g) / 4.0 - b / 2.0)
}

/// The highlight toner a highlight color printer has loaded.
#[derive(Clone, Debug, PartialEq)]
pub struct Ink {
    pub rgb: [f64; 3],
    y: f64,
    e: f64,
    s: f64,
    e2s2_squared: f64,
}

impl Ink {
    pub fn new(rgb: [f64; 3]) -> Ink {
        let (y, e, s) = yes(rgb);
        Ink { rgb, y, e, s, e2s2_squared: (e * e + s * s).powi(2) }
    }
}

/// The color model operators the printer has
/// (FINDCOLORMODELOPERATOR).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    GrayLinear,
    GrayDensity,
    GrayVisual,
    Map,
    BuildMap,
    RgbLinear,
    /// `Xerox/Research/RGBLinear`: one parameter, sWhite, black at 0.
    ResearchRgbLinear,
    YesLinear,
    Cielab,
    HighlightLinear,
    Process,
}

impl Model {
    /// The model a universal name (lower case, `/` between identifiers)
    /// names.
    pub fn by_name(name: &str) -> Option<Model> {
        Some(match name {
            "xerox/graylinear" => Model::GrayLinear,
            "xerox/graydensity" => Model::GrayDensity,
            "xerox/grayvisual" => Model::GrayVisual,
            "xerox/map" => Model::Map,
            "xerox/buildmap" => Model::BuildMap,
            "xerox/rgblinear" => Model::RgbLinear,
            "xerox/research/rgblinear" => Model::ResearchRgbLinear,
            "xerox/yeslinear" => Model::YesLinear,
            "xerox/cielab" => Model::Cielab,
            "xerox/highlightlinear" => Model::HighlightLinear,
            "xerox/process" => Model::Process,
            _ => return None,
        })
    }
}

/// The highlight color the standard names: all highlight, no base
/// (`ColorFromHighlight[[0, 1]]`), red to a printer that shows it.
fn highlight() -> Constant {
    Constant::Chromatic { rgb: [1.0, 0.0, 0.0], highlight: Some([0.0, 1.0]) }
}

/// The constant colors FINDCOLOR finds by name: Cedar's solid colors
/// (`Xerox/Solid/…`), the same under `Xerox/Simple/` (GlobalView's
/// Remote Printing names its colorants so) and `Xerox/Highlight`.
pub fn named(name: &str) -> Option<Constant> {
    let solid = |rgb: [f64; 3]| match rgb {
        [0.0, 0.0, 0.0] => Constant::Gray(1.0),
        [1.0, 1.0, 1.0] => Constant::Gray(0.0),
        rgb => Constant::Chromatic { rgb, highlight: None },
    };
    if name == "xerox/highlight" {
        return Some(highlight());
    }
    let leaf = name.strip_prefix("xerox/solid/").or_else(|| name.strip_prefix("xerox/simple/"))?;
    Some(solid(match leaf {
        "black" => [0.0, 0.0, 0.0],
        "red" => [1.0, 0.0, 0.0],
        "green" => [0.0, 1.0, 0.0],
        "blue" => [0.0, 0.0, 1.0],
        "cyan" => [0.0, 1.0, 1.0],
        "magenta" => [1.0, 0.0, 1.0],
        "yellow" => [1.0, 1.0, 0.0],
        "white" => [1.0, 1.0, 1.0],
        _ => return None,
    }))
}

/// A sample table for each sample of a pixel (the standard's pixel
/// encoding); a sample with no table is used as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Encoding(Vec<Vec<f64>>);

impl Encoding {
    fn fetch(table: &[f64], s: f64) -> f64 {
        if table.is_empty() {
            return s;
        }
        let i = if s.is_finite() { s.round().clamp(0.0, (table.len() - 1) as f64) as usize } else { 0 };
        table[i]
    }

    fn apply(&self, i: usize, s: f64) -> f64 {
        self.0.get(i).map_or(s, |t| Encoding::fetch(t, s))
    }
}

/// A color operator: samples in, a constant color out.
#[derive(Clone, Debug, PartialEq)]
pub enum ColorOp {
    GrayLinear { white: f64, black: f64, map: Vec<f64> },
    GrayDensity { white: f64, black: f64, d_black: f64, map: Vec<f64> },
    GrayVisual { white: f64, black: f64, map: Vec<f64> },
    Map(Vec<Constant>),
    BuildMap { map: Vec<f64>, op: Rc<ColorOp> },
    Rgb { white: f64, black: f64, map: Encoding },
    Yes { white: f64, black: f64, neutral: f64, range: f64, map: Encoding },
    Cielab { white: f64, black: f64, neutral: f64, range: f64, map: Encoding },
    Highlight { white: f64, black: f64, map: Encoding, base: [f64; 3], highlight: [f64; 3], pass: bool },
    /// Inks laid down by reflectance (the only signal type Cedar prints).
    Process { su: f64, sz: f64, map: Encoding, inks: Vec<[f64; 3]> },
}

fn num(v: Option<&Value>) -> Result<f64, String> {
    match v {
        Some(Value::Num(n)) => Ok(*n),
        _ => Err("a color model parameter that should be a number is not".into()),
    }
}

fn numbers(v: &Value) -> Result<Vec<f64>, String> {
    match v {
        Value::Vec(v) => v.items.iter().map(|x| num(Some(x))).collect(),
        Value::Num(n) if *n == 0.0 => Ok(Vec::new()),
        _ => Err("a sample table that is not a vector of numbers".into()),
    }
}

/// A pixel encoding: a vector of sample tables, or 0 for none
/// (`SGetOptionalStructure`).
fn encoding(v: Option<&Value>, samples: usize) -> Result<Encoding, String> {
    match v {
        None => Ok(Encoding::default()),
        Some(Value::Num(n)) if *n == 0.0 => Ok(Encoding::default()),
        Some(Value::Vec(v)) if v.items.len() == samples => Ok(Encoding(v.items.iter().map(numbers).collect::<Result<_, _>>()?)),
        Some(_) => Err(format!("a pixel encoding that is not 0 or a vector of {samples} sample tables")),
    }
}

fn constant(v: Option<&Value>) -> Result<Constant, String> {
    match v {
        Some(Value::Color(c)) => match &**c {
            Color::Constant(k) => Ok(k.clone()),
            _ => Err("a color model parameter that should be a constant color is sampled".into()),
        },
        _ => Err("a color model parameter that should be a color is not".into()),
    }
}

/// The color operator a color model operator makes from its parameters.
pub fn make(model: Model, p: &[Value]) -> Result<ColorOp, String> {
    let map1 = |i: usize| p.get(i).map_or(Ok(Vec::new()), numbers);
    Ok(match model {
        // [sWhite, sBlack, map]; Drongo took [sWhite, sBlack] before, so
        // the map may be left out.
        Model::GrayLinear => ColorOp::GrayLinear { white: num(p.first())?, black: num(p.get(1))?, map: map1(2)? },
        Model::GrayDensity => ColorOp::GrayDensity { white: num(p.first())?, black: num(p.get(1))?, d_black: num(p.get(2))?, map: map1(3)? },
        Model::GrayVisual => ColorOp::GrayVisual { white: num(p.first())?, black: num(p.get(1))?, map: map1(2)? },
        Model::Map => {
            if p.is_empty() {
                return Err("an empty Xerox/Map".into());
            }
            ColorOp::Map(p.iter().map(|v| constant(Some(v))).collect::<Result<_, _>>()?)
        }
        Model::BuildMap => {
            let op = match p.get(1) {
                Some(Value::Op(o)) => match &**o {
                    super::Operator::Color(c) => c.clone(),
                    _ => return Err("Xerox/BuildMap takes a color operator".into()),
                },
                _ => return Err("Xerox/BuildMap takes a color operator".into()),
            };
            ColorOp::BuildMap { map: numbers(p.first().ok_or("Xerox/BuildMap without its map")?)?, op }
        }
        // [sWhite, sBlack, map, appearanceHints].
        Model::RgbLinear => ColorOp::Rgb { white: num(p.first())?, black: num(p.get(1))?, map: encoding(p.get(2), 3)? },
        Model::ResearchRgbLinear => ColorOp::Rgb { white: num(p.first())?, black: 0.0, map: Encoding::default() },
        // [sWhite, sBlack, sneutral, srange, map, appearanceHints].
        Model::YesLinear => ColorOp::Yes { white: num(p.first())?, black: num(p.get(1))?, neutral: num(p.get(2))?, range: num(p.get(3))?, map: encoding(p.get(4), 3)? },
        Model::Cielab => ColorOp::Cielab { white: num(p.first())?, black: num(p.get(1))?, neutral: num(p.get(2))?, range: num(p.get(3))?, map: encoding(p.get(4), 3)? },
        // [sWhite, sBlack, map, baseColor, highlightColor, appearanceHints].
        Model::HighlightLinear => {
            let base = constant(p.get(3))?.rgb();
            let hl = constant(p.get(4))?.rgb();
            // ExtraNewColorOperatorHighlight: highlight coordinates pass
            // through only on a near-white base with a highlight that is
            // neither near white nor near black.
            let pass = base.iter().all(|&c| c >= 0.9) && (0.05..=0.95).contains(&intensity(hl));
            ColorOp::Highlight { white: num(p.first())?, black: num(p.get(1))?, map: encoding(p.get(2), 2)?, base, highlight: hl, pass }
        }
        // [su, sz, map, signalType, signalNames, deviceProps].
        Model::Process => {
            let kind = match p.get(3) {
                Some(Value::Id(s)) => s.to_string(),
                _ => return Err("Xerox/Process without its signal type".into()),
            };
            if kind != "reflectance" {
                return Err(format!("Xerox/Process signal type {kind} is not printed (only reflectance)"));
            }
            let inks = match p.get(4) {
                Some(Value::Vec(v)) if !v.items.is_empty() => v.items.iter().map(|c| constant(Some(c)).map(|c| c.rgb())).collect::<Result<Vec<_>, _>>()?,
                _ => return Err("Xerox/Process without its signal names".into()),
            };
            ColorOp::Process { su: num(p.first())?, sz: num(p.get(1))?, map: encoding(p.get(2), inks.len())?, inks }
        }
    })
}

/// A color operator found by name (FINDCOLOROPERATOR), as Drongo had it:
/// a gray from 0 white to 1 black, or red, green and blue from 0 to 1.
pub fn found(name: &str) -> ColorOp {
    if name.contains("rgb") {
        ColorOp::Rgb { white: 1.0, black: 0.0, map: Encoding::default() }
    } else {
        ColorOp::GrayLinear { white: 0.0, black: 1.0, map: Vec::new() }
    }
}

fn ratio(s: f64, from: f64, to: f64) -> f64 {
    if to == from {
        1.0
    } else {
        (s - from) / (to - from)
    }
}

fn mul3(m: &[[f64; 3]; 3], u: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| m[i][0] * u[0] + m[i][1] * u[1] + m[i][2] * u[2])
}

/// Cedar's `matRGBFromYES`, the inverse of `matYESFromRGB`.
const RGB_FROM_YES: [[f64; 3]; 3] = [[1.0, 1.431, 0.126], [1.0, -0.569, 0.126], [1.0, 0.431, -1.874]];
/// Cedar's `matRGBFromXYZ`, and its white point.
const RGB_FROM_XYZ: [[f64; 3]; 3] = [[2.944, -1.461, -0.457], [-1.095, 2.026, 0.036], [0.078, -0.272, 1.452]];
const XN: f64 = 0.964;
const ZN: f64 = 0.824;

/// The inverse of the standard's f(t) (section 3.1.3).
fn cie_g(ft: f64) -> f64 {
    if ft > 0.206_892_9 {
        ft * ft * ft
    } else {
        (ft - 16.0 / 116.0) / 7.787
    }
}

fn chromatic(rgb: [f64; 3]) -> Constant {
    Constant::Chromatic { rgb: rgb.map(clip01), highlight: None }
}

impl ColorOp {
    /// Samples per pixel the operator takes.
    pub fn samples(&self) -> usize {
        match self {
            ColorOp::GrayLinear { .. } | ColorOp::GrayDensity { .. } | ColorOp::GrayVisual { .. } | ColorOp::Map(_) | ColorOp::BuildMap { .. } => 1,
            ColorOp::Rgb { .. } | ColorOp::Yes { .. } | ColorOp::Cielab { .. } => 3,
            ColorOp::Highlight { .. } => 2,
            ColorOp::Process { inks, .. } => inks.len(),
        }
    }

    /// The constant color of a pixel's samples (missing samples are 0).
    pub fn apply(&self, s: &[f64]) -> Constant {
        let at = |i: usize| s.get(i).copied().unwrap_or(0.0);
        let gray_table = |map: &Vec<f64>| Encoding::fetch(map, at(0));
        match self {
            ColorOp::GrayLinear { white, black, map } => Constant::Gray(if white == black { 1.0 } else { clip01(ratio(gray_table(map), *white, *black)) }),
            ColorOp::GrayDensity { white, black, d_black, map } => {
                let d = ratio(gray_table(map), *white, *black) * d_black;
                Constant::Gray(clip01(1.0 - 10f64.powf(-d)))
            }
            ColorOp::GrayVisual { white, black, map } => {
                let l = ratio(gray_table(map), *black, *white);
                let y = if l <= 0.08 { l / 9.033 } else { ((l + 0.16) / 1.16).powi(3) };
                Constant::Gray(1.0 - clip01(y))
            }
            ColorOp::Map(colors) => {
                let i = if at(0).is_finite() { at(0).round().clamp(0.0, (colors.len() - 1) as f64) as usize } else { 0 };
                colors[i].clone()
            }
            ColorOp::BuildMap { map, op } => op.apply(&[Encoding::fetch(map, at(0))]),
            ColorOp::Rgb { white, black, map } => chromatic([0, 1, 2].map(|i| ratio(map.apply(i, at(i)), *black, *white))),
            ColorOp::Yes { white, black, neutral, range, map } => {
                let y = ratio(map.apply(0, at(0)), *black, *white);
                let e = (map.apply(1, at(1)) - neutral) / range;
                let sv = (map.apply(2, at(2)) - neutral) / range;
                chromatic(mul3(&RGB_FROM_YES, [y, e, sv]))
            }
            ColorOp::Cielab { white, black, neutral, range, map } => {
                let l = clip01(ratio(map.apply(0, at(0)), *black, *white));
                let a = (map.apply(1, at(1)) - neutral) / range;
                let b = (map.apply(2, at(2)) - neutral) / range;
                let fy = (l + 0.16) / 1.16;
                let xyz = [cie_g(a / 500.0 + fy) * XN, cie_g(fy), cie_g(fy - b / 200.0) * ZN];
                chromatic(mul3(&RGB_FROM_XYZ, xyz))
            }
            ColorOp::Highlight { white, black, map, base, highlight, pass } => {
                let b = ratio(map.apply(0, at(0)), *black, *white);
                let h = ratio(map.apply(1, at(1)), *black, *white);
                let rgb = [0, 1, 2].map(|i| clip01(b * base[i] + h * highlight[i]));
                Constant::Chromatic { rgb, highlight: pass.then_some([b, h]) }
            }
            ColorOp::Process { su, sz, map, inks } => {
                let mut rgb = [1.0; 3];
                for (i, ink) in inks.iter().enumerate() {
                    let reflectance = ratio(map.apply(i, at(i)), *sz, *su);
                    for c in 0..3 {
                        rgb[c] *= 1.0 - (1.0 - reflectance) * (1.0 - ink[c]);
                    }
                }
                chromatic(rgb)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn red() -> Ink {
        Ink::new([1.0, 0.0, 0.0])
    }

    #[test]
    fn a_gray_is_black_toner_alone() {
        assert_eq!(toners(&Constant::Gray(0.4), &red()), (0.4, 0.0));
    }

    #[test]
    fn a_color_of_the_highlight_hue_prints_in_highlight_toner_and_its_complement_in_black() {
        let (k, h) = toners(&chromatic([1.0, 0.0, 0.0]), &red());
        assert!(h > 0.95 && k < 0.05, "red on red toner: {k} {h}");
        let (k, h) = toners(&chromatic([0.0, 1.0, 1.0]), &red());
        assert!(h == 0.0 && k > 0.2, "cyan on red toner: {k} {h}");
    }

    #[test]
    fn highlight_coordinates_on_a_white_base_pass_straight_through() {
        let op = ColorOp::Highlight { white: 100.0, black: 0.0, map: Encoding::default(), base: [1.0; 3], highlight: [1.0, 0.0, 0.0], pass: true };
        let c = op.apply(&[20.0, 30.0]);
        let (k, h) = toners(&c, &Ink::new([0.0, 0.0, 1.0]));
        assert!((k - 0.5).abs() < 1e-9 && (h - 0.3).abs() < 1e-9, "{k} {h}");
    }

    #[test]
    fn each_model_maps_its_samples_as_cedar_does() {
        let gray = ColorOp::GrayLinear { white: 0.0, black: 255.0, map: Vec::new() };
        assert_eq!(gray.apply(&[51.0]), Constant::Gray(0.2));
        let rgb = ColorOp::Rgb { white: 255.0, black: 0.0, map: Encoding::default() };
        assert_eq!(rgb.apply(&[255.0, 0.0, 0.0]).rgb(), [1.0, 0.0, 0.0]);
        let yes = ColorOp::Yes { white: 1.0, black: 0.0, neutral: 0.0, range: 1.0, map: Encoding::default() };
        let back = yes.apply(&[0.253, 0.5, 0.25]).rgb();
        assert!(back.iter().zip([1.0, 0.0, 0.0]).all(|(a, b)| (a - b).abs() < 1e-3), "{back:?}");
        let lab = ColorOp::Cielab { white: 100.0, black: 0.0, neutral: 0.0, range: 1.0, map: Encoding::default() };
        assert!(lab.apply(&[100.0, 0.0, 0.0]).rgb().iter().all(|&c| c > 0.95));
        let cmyk = ColorOp::Process { su: 0.0, sz: 255.0, map: Encoding::default(), inks: vec![[0.0, 1.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 0.0], [0.0; 3]] };
        // Full magenta and yellow are red.
        assert_eq!(cmyk.apply(&[0.0, 255.0, 255.0, 0.0]).rgb(), [1.0, 0.0, 0.0]);
    }

    #[test]
    fn named_colors_are_found_and_black_and_white_stay_gray() {
        assert_eq!(named("xerox/solid/black"), Some(Constant::Gray(1.0)));
        assert_eq!(named("xerox/simple/red").map(|c| c.rgb()), Some([1.0, 0.0, 0.0]));
        assert!(matches!(named("xerox/highlight"), Some(Constant::Chromatic { highlight: Some(_), .. })));
        assert_eq!(named("xerox/solid/mauve"), None);
    }
}
