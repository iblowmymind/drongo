//! The page a print server images on: a 1-bit raster at the printer's
//! resolution, painted through polygons in device coordinates.
//!
//! Device coordinates have their origin at the sheet's top-left corner,
//! x to the right and y down, one unit per dot.  A mask paints its color
//! wherever a polygon covers a dot's centre (non-zero or even-odd winding),
//! inside the clip rectangle.

/// The most edges one polygon may have (a guest outline is bounded).
pub const MAX_EDGES: usize = 200_000;

/// How a color comes out on a 1-bit page.
#[derive(Clone, Debug)]
pub enum Paint {
    /// 0 white .. 1 black, halftoned.
    Gray(f64),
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

/// Whether a dot of `paint` at (x, y) is black (Some(true)), white
/// (Some(false)) or left alone (None).
pub fn dot(paint: &Paint, x: usize, y: usize) -> Option<bool> {
    match paint {
        Paint::Gray(g) => Some(*g * 64.0 > f64::from(BAYER[y % 8][x % 8]) + 0.5),
        Paint::Sampled { pixels, inverse: m, clear } => {
            let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
            let (px, py) = (m[0] * cx + m[1] * cy + m[2], m[3] * cx + m[4] * cy + m[5]);
            match pixels.get(px, py) {
                Some(s) if f64::from(s) * 2.0 >= pixels.max && pixels.max > 0.0 => Some(true),
                Some(_) if !clear => Some(false),
                _ => None,
            }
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
    /// Rows of `(width + 7) / 8` bytes, most significant bit leftmost.
    pub bits: Vec<u8>,
}

impl Raster {
    pub fn new(width: usize, height: usize) -> Raster {
        Raster { width, height, bits: vec![0; width.div_ceil(8) * height] }
    }

    pub fn row_bytes(&self) -> usize {
        self.width.div_ceil(8)
    }

    fn set(&mut self, x: usize, y: usize, black: bool) {
        let i = y * self.row_bytes() + x / 8;
        let bit = 0x80 >> (x % 8);
        if black {
            self.bits[i] |= bit;
        } else {
            self.bits[i] &= !bit;
        }
    }

    pub fn get(&self, x: usize, y: usize) -> bool {
        self.bits[y * self.row_bytes() + x / 8] & (0x80 >> (x % 8)) != 0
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
                        if let Some(b) = dot(paint, x, y) {
                            self.set(x, y, b);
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
}
