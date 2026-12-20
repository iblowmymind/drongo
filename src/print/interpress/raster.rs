//! The page a print server images on: a 1-bit raster at the printer's
//! resolution, painted through polygons in device coordinates; a
//! highlight color printer's page has a second plane, the dots of
//! highlight toner, and each dot is white, black or highlight.
//!
//! Device coordinates have their origin at the sheet's top-left corner,
//! x to the right and y down, one unit per dot.  A mask paints its color
//! wherever a polygon covers a dot's centre (non-zero or even-odd winding),
//! inside the clip rectangle.

/// The most edges one polygon may have (a guest outline is bounded).
pub const MAX_EDGES: usize = 200_000;

/// How a color comes out on a page.
#[derive(Clone, Debug)]
pub enum Paint {
    /// 0 white .. 1 black, halftoned.
    Gray(f64),
    /// Black and highlight toner, each 0 .. 1 of the area, halftoned on
    /// screens that put highlight dots where black ones are not, so up to
    /// a full dot between them neither overlaps the other.
    Toners { black: f64, highlight: f64 },
    /// A sampled color on a highlight page: each pixel's black and
    /// highlight toner (0 .. 255), looked up as for `Sampled`.
    SampledToners { pixels: std::rc::Rc<TonerPixels>, inverse: [f64; 6] },
    /// A sampled color: a dot's sample is looked up through `inverse`,
    /// device to pixel-array coordinates; a sample at or above half the
    /// maximum is black, the others white or, if `clear`, untouched.
    Sampled { pixels: std::rc::Rc<Pixels>, inverse: [f64; 6], clear: bool },
}

/// A pixel array's samples, one per pixel, `x * y_pixels + y` order.
#[derive(Debug)]
pub struct Pixels {
    pub x_pixels: usize,
    pub y_pixels: usize,
    pub max: f64,
    pub samples: Vec<u16>,
}

impl Pixels {
    pub fn get(&self, x: f64, y: f64) -> Option<u16> {
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let (x, y) = (x as usize, y as usize);
        (x < self.x_pixels && y < self.y_pixels).then(|| self.samples.get(x * self.y_pixels + y).copied().unwrap_or(0))
    }
}

/// A sampled color's pixels as toner amounts, `x * y_pixels + y` order.
#[derive(Debug)]
pub struct TonerPixels {
    pub x_pixels: usize,
    pub y_pixels: usize,
    /// Black and highlight, each 0 .. 255.
    pub toners: Vec<[u8; 2]>,
}

impl TonerPixels {
    fn get(&self, x: f64, y: f64) -> Option<[u8; 2]> {
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let (x, y) = (x as usize, y as usize);
        (x < self.x_pixels && y < self.y_pixels).then(|| self.toners.get(x * self.y_pixels + y).copied().unwrap_or([0, 0]))
    }
}

/// What one dot of a page holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    White,
    Black,
    Highlight,
}

/// An 8x8 ordered-dither threshold, 0..64.
const BAYER: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

/// Whether `level` (0 .. 1) of toner covers the dot at (x, y): black
/// on the threshold matrix, highlight on its complement, so that black
/// and highlight levels adding up to at most 1 never share a dot.
fn covered(level: f64, x: usize, y: usize, highlight: bool) -> bool {
    let t = BAYER[y % 8][x % 8];
    let t = if highlight { 63 - t } else { t };
    level * 64.0 > f64::from(t) + 0.5
}

fn toners(black: f64, highlight: f64, x: usize, y: usize) -> Dot {
    if covered(black, x, y, false) {
        Dot::Black
    } else if covered(highlight, x, y, true) {
        Dot::Highlight
    } else {
        Dot::White
    }
}

/// What a dot of `paint` at (x, y) becomes, or None to leave it alone.
pub fn dot(paint: &Paint, x: usize, y: usize) -> Option<Dot> {
    let at = |m: &[f64; 6]| {
        let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
        (m[0] * cx + m[1] * cy + m[2], m[3] * cx + m[4] * cy + m[5])
    };
    match paint {
        Paint::Gray(g) => Some(if covered(*g, x, y, false) { Dot::Black } else { Dot::White }),
        Paint::Toners { black, highlight } => Some(toners(*black, *highlight, x, y)),
        Paint::Sampled { pixels, inverse: m, clear } => {
            let (px, py) = at(m);
            match pixels.get(px, py) {
                Some(s) if f64::from(s) * 2.0 >= pixels.max && pixels.max > 0.0 => Some(Dot::Black),
                Some(_) if !clear => Some(Dot::White),
                _ => None,
            }
        }
        Paint::SampledToners { pixels, inverse: m } => {
            let (px, py) = at(m);
            pixels.get(px, py).map(|[k, h]| toners(f64::from(k) / 255.0, f64::from(h) / 255.0, x, y))
        }
    }
}

/// A clip rectangle in device dots, [x0, x1) x [y0, y1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

pub struct Raster {
    pub width: usize,
    pub height: usize,
    /// Rows of `(width + 7) / 8` bytes, most significant bit leftmost:
    /// the black dots.
    pub bits: Vec<u8>,
    /// A highlight color page's highlight dots, laid out as `bits`; a dot
    /// is never both.  None on a black-only page, where highlight toner
    /// prints black.
    pub highlight: Option<Vec<u8>>,
}

impl Raster {
    pub fn new(width: usize, height: usize) -> Raster {
        Raster { width, height, bits: vec![0; width.div_ceil(8) * height], highlight: None }
    }

    /// A page with a plane of highlight dots as well.
    pub fn with_highlight(width: usize, height: usize) -> Raster {
        Raster { highlight: Some(vec![0; width.div_ceil(8) * height]), ..Raster::new(width, height) }
    }

    pub fn row_bytes(&self) -> usize {
        self.width.div_ceil(8)
    }

    fn set(&mut self, x: usize, y: usize, d: Dot) {
        let i = y * self.row_bytes() + x / 8;
        let bit = 0x80 >> (x % 8);
        let (black, highlight) = match (d, &self.highlight) {
            (Dot::White, _) => (false, false),
            (Dot::Black, _) | (Dot::Highlight, None) => (true, false),
            (Dot::Highlight, Some(_)) => (false, true),
        };
        if black {
            self.bits[i] |= bit;
        } else {
            self.bits[i] &= !bit;
        }
        if let Some(h) = self.highlight.as_mut() {
            if highlight {
                h[i] |= bit;
            } else {
                h[i] &= !bit;
            }
        }
    }

    /// Whether the dot at (x, y) is black.
    pub fn get(&self, x: usize, y: usize) -> bool {
        self.bits[y * self.row_bytes() + x / 8] & (0x80 >> (x % 8)) != 0
    }

    /// What the dot at (x, y) holds.
    pub fn at(&self, x: usize, y: usize) -> Dot {
        let i = y * self.row_bytes() + x / 8;
        let bit = 0x80 >> (x % 8);
        if self.bits[i] & bit != 0 {
            Dot::Black
        } else if self.highlight.as_ref().is_some_and(|h| h[i] & bit != 0) {
            Dot::Highlight
        } else {
            Dot::White
        }
    }

    /// Paint the dots inside `polys` (closed polygons in device
    /// coordinates) with `paint`.
    pub fn fill(&mut self, polys: &[Vec<(f64, f64)>], even_odd: bool, paint: &Paint, clip: Clip) {
        let mut edges: Vec<(f64, f64, f64, f64, i32)> = Vec::new();
        for p in polys {
            for i in 0..p.len() {
                if edges.len() >= MAX_EDGES {
                    break;
                }
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                if !(a.0.is_finite() && a.1.is_finite() && b.0.is_finite() && b.1.is_finite()) || a.1 == b.1 {
                    continue;
                }
                let (top, bottom, dir) = if a.1 < b.1 { (a, b, 1) } else { (b, a, -1) };
                edges.push((top.0, top.1, bottom.0, bottom.1, dir));
            }
        }
        if edges.is_empty() {
            return;
        }
        let ymin = edges.iter().map(|e| e.1).fold(f64::INFINITY, f64::min).max(clip.y0).max(0.0);
        let ymax = edges.iter().map(|e| e.3).fold(f64::NEG_INFINITY, f64::max).min(clip.y1).min(self.height as f64);
        if ymin >= ymax {
            return;
        }
        let xlo = clip.x0.max(0.0);
        let xhi = clip.x1.min(self.width as f64);
        let mut xs: Vec<(f64, i32)> = Vec::new();
        let mut y = (ymin - 0.5).ceil().max(0.0) as usize;
        while (y as f64) + 0.5 < ymax {
            let sy = y as f64 + 0.5;
            xs.clear();
            for &(x0, y0, x1, y1, dir) in &edges {
                if sy >= y0 && sy < y1 {
                    xs.push((x0 + (sy - y0) * (x1 - x0) / (y1 - y0), dir));
                }
            }
            xs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let mut wind = 0;
            for k in 0..xs.len() {
                let before = wind;
                wind = if even_odd { wind ^ 1 } else { wind + xs[k].1 };
                if before == 0 && wind != 0 {
                    // A span opens at xs[k]; it closes where the winding
                    // returns to zero.
                    let mut w = wind;
                    let mut end = xs.len() - 1;
                    for (j, x) in xs.iter().enumerate().skip(k + 1) {
                        w = if even_odd { w ^ 1 } else { w + x.1 };
                        if w == 0 {
                            end = j;
                            break;
                        }
                    }
                    let from = (xs[k].0.max(xlo) - 0.5).ceil().max(0.0);
                    let to = xs[end].0.min(xhi);
                    let mut x = from as usize;
                    while (x as f64) + 0.5 < to && x < self.width {
                        if let Some(d) = dot(paint, x, y) {
                            self.set(x, y, d);
                        }
                        x += 1;
                    }
                }
            }
            y += 1;
            if y >= self.height {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Clip {
        Clip { x0: 0.0, y0: 0.0, x1: 1e9, y1: 1e9 }
    }

    #[test]
    fn a_square_fills_the_dots_whose_centres_it_covers() {
        let mut r = Raster::new(16, 16);
        r.fill(&[vec![(2.0, 2.0), (6.0, 2.0), (6.0, 5.0), (2.0, 5.0)]], false, &Paint::Gray(1.0), all());
        let n = (0..16).flat_map(|y| (0..16).map(move |x| (x, y))).filter(|&(x, y)| r.get(x, y)).count();
        assert_eq!(n, 4 * 3);
        assert!(r.get(2, 2) && r.get(5, 4) && !r.get(6, 2) && !r.get(2, 5));
    }

    #[test]
    fn white_paint_clears_and_even_odd_leaves_a_hole() {
        let mut r = Raster::new(20, 20);
        let outer = vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
        let inner = vec![(5.0, 5.0), (15.0, 5.0), (15.0, 15.0), (5.0, 15.0)];
        r.fill(&[outer.clone(), inner.clone()], true, &Paint::Gray(1.0), all());
        assert!(r.get(1, 1) && !r.get(10, 10));
        r.fill(&[outer], false, &Paint::Gray(0.0), all());
        assert!(!r.get(1, 1));
    }

    #[test]
    fn the_clip_bounds_what_is_painted() {
        let mut r = Raster::new(10, 10);
        r.fill(&[vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)]], false, &Paint::Gray(1.0), Clip { x0: 2.0, y0: 3.0, x1: 4.0, y1: 5.0 });
        let n = (0..10).flat_map(|y| (0..10).map(move |x| (x, y))).filter(|&(x, y)| r.get(x, y)).count();
        assert_eq!(n, 4);
    }

    #[test]
    fn black_and_highlight_toner_cover_their_shares_of_the_area_and_never_the_same_dot() {
        let mut r = Raster::with_highlight(64, 64);
        r.fill(&[vec![(0.0, 0.0), (64.0, 0.0), (64.0, 64.0), (0.0, 64.0)]], false, &Paint::Toners { black: 0.25, highlight: 0.5 }, all());
        let count = |d| (0..64).flat_map(|y| (0..64).map(move |x| (x, y))).filter(|&(x, y)| r.at(x, y) == d).count();
        assert_eq!((count(Dot::Black), count(Dot::Highlight), count(Dot::White)), (1024, 2048, 1024));
        assert!(r.bits.iter().zip(r.highlight.as_ref().unwrap()).all(|(b, h)| b & h == 0));
    }

    #[test]
    fn on_a_black_only_page_highlight_toner_prints_black() {
        let mut r = Raster::new(8, 8);
        r.fill(&[vec![(0.0, 0.0), (8.0, 0.0), (8.0, 8.0), (0.0, 8.0)]], false, &Paint::Toners { black: 0.0, highlight: 1.0 }, all());
        assert!(r.bits.iter().all(|&b| b == 0xff) && r.highlight.is_none());
    }
}
