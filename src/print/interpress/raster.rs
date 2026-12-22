//! The page a print server images on, at the printer's resolution: a dot
//! black or white on a black printer, any color on a true color one.
//!
//! Device coordinates have their origin at the sheet's top-left corner,
//! x to the right and y down, one unit per dot.  A mask paints its color
//! wherever a polygon covers a dot's centre (non-zero or even-odd winding),
//! inside the clipping region.  Paint is opaque: what is laid down last
//! shows.

use super::color::{srgb, Constant};
use crate::print::Page;
use std::rc::Rc;

/// The most edges one polygon may have (a guest outline is bounded).
pub const MAX_EDGES: usize = 200_000;

/// How a color comes out on a page.
#[derive(Clone, Debug)]
pub enum Paint {
    Constant(Pixel),
    /// A sampled color: the pixels tile the page (XNSS 048601 §4.7.2), and
    /// a dot's is looked up through `inverse`, device to pixel-array
    /// coordinates.
    Sampled { pixels: Rc<Pixels>, inverse: [f64; 6] },
}

/// One pixel of a sampled color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pixel {
    /// No ink: what is under it shows (MAKESAMPLEDBLACK with `clear`).
    Clear,
    /// Its black on a black printer, 0 white .. 255 black, and its color as
    /// a page keeps it.
    Ink { black: u8, rgb: [u8; 3] },
}

impl Pixel {
    pub const BLACK: Pixel = Pixel::Ink { black: 255, rgb: BLACK };

    pub fn of(c: &Constant) -> Pixel {
        Pixel::Ink { black: (c.gray().clamp(0.0, 1.0) * 255.0).round() as u8, rgb: srgb(c.rgb()) }
    }
}

/// A pixel array's colors, `x * y_pixels + y` order.
#[derive(Debug)]
pub struct Pixels {
    pub x_pixels: usize,
    pub y_pixels: usize,
    pub pixels: Vec<Pixel>,
}

impl Pixels {
    /// The pixel over (x, y), the array repeated in both directions.
    fn tiled(&self, x: f64, y: f64) -> Pixel {
        let wrap = |v: f64, n: usize| ((v.floor() as i64).rem_euclid(n as i64)) as usize;
        if self.x_pixels == 0 || self.y_pixels == 0 {
            return Pixel::Clear;
        }
        self.pixels[wrap(x, self.x_pixels) * self.y_pixels + wrap(y, self.y_pixels)]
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

/// Whether `black` (0 .. 255) halftoned covers the dot at (x, y).
fn covered(black: u8, x: usize, y: usize) -> bool {
    f64::from(black) / 255.0 * 64.0 > f64::from(BAYER[y % 8][x % 8]) + 0.5
}

/// Where masks may alter the page, in device dots: [x0, x1) x [y0, y1),
/// and the black dots of `shape` if it is not a rectangle.
#[derive(Clone, Debug)]
pub struct Clip {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub shape: Option<Rc<Raster>>,
}

impl Clip {
    pub const NONE: Clip = Clip { x0: f64::NEG_INFINITY, y0: f64::NEG_INFINITY, x1: f64::INFINITY, y1: f64::INFINITY, shape: None };

    pub fn page(width: usize, height: usize) -> Clip {
        Clip { x0: 0.0, y0: 0.0, x1: width as f64, y1: height as f64, shape: None }
    }

    pub fn allows(&self, x: usize, y: usize) -> bool {
        self.shape.as_ref().is_none_or(|s| x < s.width && y < s.height && s.get(x, y))
    }

    /// The part of this region in the upright rectangle around `points`.
    fn bounded(&self, points: &[(f64, f64)]) -> Clip {
        Clip {
            x0: points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min).max(self.x0),
            y0: points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min).max(self.y0),
            x1: points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max).min(self.x1),
            y1: points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max).min(self.y1),
            shape: self.shape.clone(),
        }
    }

    /// The part of this region inside an outline, on a page of `width` x
    /// `height` dots.
    pub fn within(&self, polys: &[Vec<(f64, f64)>], even_odd: bool, width: usize, height: usize) -> Clip {
        let mut c = self.bounded(polys.concat().as_slice());
        if !matches!(polys, [p] if is_upright_rectangle(p)) {
            let mut shape = Raster::new(width, height, Colors::Black);
            shape.fill(polys, even_odd, &Paint::Constant(Pixel::BLACK), self);
            c.shape = Some(Rc::new(shape));
        }
        c
    }
}

/// Whether a closed polygon is a rectangle with its sides along the axes.
pub fn is_upright_rectangle(p: &[(f64, f64)]) -> bool {
    let p = if p.len() == 5 && p.first() == p.last() { &p[..4] } else { p };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let [a, b, c, d] = p else { return false };
    (near(a.0, b.0) && near(b.1, c.1) && near(c.0, d.0) && near(d.1, a.1)) || (near(a.1, b.1) && near(b.0, c.0) && near(c.1, d.1) && near(d.0, a.0))
}

/// What a printer's page can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colors {
    /// Black dots; every other color is a halftone of its darkness.
    Black,
    /// Each dot any color.
    Full,
}

#[derive(Clone, Debug)]
enum Dots {
    /// Rows of `(width + 7) / 8` bytes, most significant bit leftmost, 1
    /// black.
    Black(Vec<u8>),
    /// Rows of red, green and blue bytes (sRGB).
    Full(Vec<u8>),
    /// Nothing is painted; only the bounds of what would be are kept.
    Bounds(Option<Bounds>),
}

/// An upright rectangle, in device dots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Bounds {
    /// The least rectangle around both.
    fn with(self, o: Bounds) -> Bounds {
        Bounds { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
}

#[derive(Clone, Debug)]
pub struct Raster {
    pub width: usize,
    pub height: usize,
    dots: Dots,
}

const WHITE: [u8; 3] = [255; 3];
const BLACK: [u8; 3] = [0; 3];

impl Raster {
    /// A blank sheet.
    pub fn new(width: usize, height: usize, colors: Colors) -> Raster {
        let dots = match colors {
            Colors::Black => Dots::Black(vec![0; width.div_ceil(8) * height]),
            Colors::Full => Dots::Full(vec![255; width * height * 3]),
        };
        Raster { width, height, dots }
    }

    /// A sheet without edges that keeps only where it is painted.
    pub fn measuring() -> Raster {
        Raster { width: 1, height: 1, dots: Dots::Bounds(None) }
    }

    /// Where a measuring sheet was painted, if anywhere.
    pub fn bounds(&self) -> Option<Bounds> {
        match self.dots {
            Dots::Bounds(b) => b,
            Dots::Black(_) | Dots::Full(_) => None,
        }
    }

    /// Add the part of `points`' bounds inside `clip` on a measuring
    /// sheet; false on any other.
    fn measured(&mut self, points: &[(f64, f64)], clip: &Clip) -> bool {
        let Dots::Bounds(all) = &mut self.dots else { return false };
        let c = clip.bounded(points);
        let new = Bounds { x0: c.x0, y0: c.y0, x1: c.x1, y1: c.y1 };
        if [new.x0, new.y0, new.x1, new.y1].iter().all(|v| v.is_finite()) && new.x0 <= new.x1 && new.y0 <= new.y1 {
            *all = Some(all.map_or(new, |old| old.with(new)));
        }
        true
    }

    /// Whether nothing on the page is other than white.
    pub fn is_blank(&self) -> bool {
        match &self.dots {
            Dots::Black(bits) => bits.iter().all(|b| *b == 0),
            Dots::Full(rgb) => rgb.iter().all(|b| *b == 255),
            Dots::Bounds(b) => b.is_none(),
        }
    }

    fn paint_dot(&mut self, x: usize, y: usize, paint: &Paint) {
        let pixel = match paint {
            Paint::Constant(p) => *p,
            Paint::Sampled { pixels, inverse: m } => {
                let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
                pixels.tiled(m[0] * cx + m[1] * cy + m[2], m[3] * cx + m[4] * cy + m[5])
            }
        };
        let Pixel::Ink { black, rgb } = pixel else { return };
        match &mut self.dots {
            Dots::Black(bits) => {
                let (i, bit) = (y * self.width.div_ceil(8) + x / 8, 0x80 >> (x % 8));
                if covered(black, x, y) {
                    bits[i] |= bit;
                } else {
                    bits[i] &= !bit;
                }
            }
            Dots::Full(dots) => {
                let i = (y * self.width + x) * 3;
                dots[i..i + 3].copy_from_slice(&rgb);
            }
            Dots::Bounds(_) => {}
        }
    }

    /// The dot at (x, y) as red, green and blue.
    pub fn rgb(&self, x: usize, y: usize) -> [u8; 3] {
        match &self.dots {
            Dots::Black(bits) => {
                if bits[y * self.width.div_ceil(8) + x / 8] & (0x80 >> (x % 8)) != 0 {
                    BLACK
                } else {
                    WHITE
                }
            }
            Dots::Full(rgb) => {
                let i = (y * self.width + x) * 3;
                [rgb[i], rgb[i + 1], rgb[i + 2]]
            }
            Dots::Bounds(_) => WHITE,
        }
    }

    /// Whether the dot at (x, y) is black.
    pub fn get(&self, x: usize, y: usize) -> bool {
        self.rgb(x, y) == BLACK
    }

    /// The printed page.  A page with nothing but black on it is the black
    /// printer's page, whichever printer imaged it.
    pub fn into_page(self, dpi: f32) -> Page {
        let (width, height) = (self.width as u32, self.height as u32);
        match self.dots {
            Dots::Black(bits) => Page::Raster { width, height, dpi, bits },
            Dots::Full(rgb) => {
                let mut bits = vec![0u8; self.width.div_ceil(8) * self.height];
                for (i, c) in rgb.as_chunks::<3>().0.iter().enumerate() {
                    match *c {
                        WHITE => {}
                        BLACK => bits[i / self.width * self.width.div_ceil(8) + i % self.width / 8] |= 0x80 >> (i % self.width % 8),
                        _ => return Page::Color { width, height, dpi, rgb: crate::print::pdf::deflate(&rgb) },
                    }
                }
                Page::Raster { width, height, dpi, bits }
            }
            Dots::Bounds(_) => Page::Raster { width, height, dpi, bits: vec![0] },
        }
    }

    /// Paint the dots whose centres `on` says are, among those `corners`
    /// bound.
    pub fn stamp(&mut self, corners: &[(f64, f64)], paint: &Paint, clip: &Clip, on: impl Fn(f64, f64) -> bool) {
        if self.measured(corners, clip) {
            return;
        }
        let bounds = clip.bounded(corners);
        let range = |a: f64, b: f64, n: usize| (a - 0.5).ceil().max(0.0) as usize..((b - 0.5).ceil().max(0.0) as usize).min(n);
        for y in range(bounds.y0, bounds.y1, self.height) {
            for x in range(bounds.x0, bounds.x1, self.width) {
                if clip.allows(x, y) && on(x as f64 + 0.5, y as f64 + 0.5) {
                    self.paint_dot(x, y, paint);
                }
            }
        }
    }

    /// Paint the dots inside `polys` (closed polygons in device
    /// coordinates) with `paint`.
    pub fn fill(&mut self, polys: &[Vec<(f64, f64)>], even_odd: bool, paint: &Paint, clip: &Clip) {
        if matches!(self.dots, Dots::Bounds(_)) {
            for p in polys.iter().filter(|p| !p.is_empty()) {
                self.measured(p, clip);
            }
            return;
        }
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
        edges.sort_by(|a, b| a.1.total_cmp(&b.1));
        let ymin = edges[0].1.max(clip.y0).max(0.0);
        let ymax = edges.iter().map(|e| e.3).fold(f64::NEG_INFINITY, f64::max).min(clip.y1).min(self.height as f64);
        let xlo = clip.x0.max(0.0);
        let xhi = clip.x1.min(self.width as f64);
        let mut waiting = edges.iter().peekable();
        let mut active: Vec<&(f64, f64, f64, f64, i32)> = Vec::new();
        let mut xs: Vec<(f64, i32)> = Vec::new();
        let mut y = (ymin - 0.5).ceil().max(0.0) as usize;
        while (y as f64) + 0.5 < ymax {
            let sy = y as f64 + 0.5;
            while let Some(e) = waiting.next_if(|e| e.1 <= sy) {
                active.push(e);
            }
            active.retain(|e| sy < e.3);
            xs.clear();
            xs.extend(active.iter().map(|&&(x0, y0, x1, y1, dir)| (x0 + (sy - y0) * (x1 - x0) / (y1 - y0), dir)));
            xs.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut wind = 0;
            for k in 0..xs.len().saturating_sub(1) {
                wind += xs[k].1;
                let inside = if even_odd { k % 2 == 0 } else { wind != 0 };
                if !inside {
                    continue;
                }
                let from = (xs[k].0.max(xlo) - 0.5).ceil().max(0.0) as usize;
                let to = xs[k + 1].0.min(xhi);
                let mut x = from;
                while (x as f64) + 0.5 < to {
                    if clip.allows(x, y) {
                        self.paint_dot(x, y, paint);
                    }
                    x += 1;
                }
            }
            y += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: Paint = Paint::Constant(Pixel::BLACK);

    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<(f64, f64)> {
        vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    }

    fn count(r: &Raster) -> usize {
        (0..r.height).flat_map(|y| (0..r.width).map(move |x| (x, y))).filter(|&(x, y)| r.get(x, y)).count()
    }

    #[test]
    fn a_square_fills_the_dots_whose_centres_it_covers() {
        let mut r = Raster::new(16, 16, Colors::Black);
        r.fill(&[square(2.0, 2.0, 6.0, 5.0)], false, &INK, &Clip::NONE);
        assert_eq!(count(&r), 4 * 3);
        assert!(r.get(2, 2) && r.get(5, 4) && !r.get(6, 2) && !r.get(2, 5));
    }

    #[test]
    fn white_paint_clears_and_even_odd_leaves_a_hole() {
        let mut r = Raster::new(20, 20, Colors::Black);
        r.fill(&[square(0.0, 0.0, 20.0, 20.0), square(5.0, 5.0, 15.0, 15.0)], true, &INK, &Clip::NONE);
        assert!(r.get(1, 1) && !r.get(10, 10));
        r.fill(&[square(0.0, 0.0, 20.0, 20.0)], false, &Paint::Constant(Pixel::of(&Constant::Gray(0.0))), &Clip::NONE);
        assert!(!r.get(1, 1));
    }

    #[test]
    fn overlapping_polygons_of_one_outline_are_painted_whole() {
        let mut r = Raster::new(20, 20, Colors::Black);
        r.fill(&[square(0.0, 0.0, 12.0, 20.0), square(8.0, 0.0, 20.0, 20.0)], false, &INK, &Clip::NONE);
        assert_eq!(count(&r), 400);
    }

    #[test]
    fn a_rectangle_and_an_outline_each_bound_what_is_painted() {
        let clip = Clip::NONE.within(&[square(2.0, 3.0, 4.0, 5.0)], false, 10, 10);
        assert!(clip.shape.is_none());
        let mut r = Raster::new(10, 10, Colors::Black);
        r.fill(&[square(0.0, 0.0, 10.0, 10.0)], false, &INK, &clip);
        assert_eq!(count(&r), 4);
        // A triangle, then a rectangle over its left half.
        let clip = Clip::page(20, 20).within(&[vec![(0.0, 0.0), (20.0, 0.0), (0.0, 20.0)]], false, 20, 20);
        let clip = clip.within(&[square(0.0, 0.0, 10.0, 20.0)], false, 20, 20);
        let mut r = Raster::new(20, 20, Colors::Black);
        r.fill(&[square(0.0, 0.0, 20.0, 20.0)], false, &INK, &clip);
        assert!(r.get(1, 1) && r.get(9, 9) && !r.get(9, 12) && !r.get(11, 1));
    }

    #[test]
    fn a_full_color_page_keeps_every_color_and_a_black_one_halftones_it() {
        let red = Paint::Constant(Pixel::of(&Constant::Rgb([1.0, 0.0, 0.0])));
        let mut full = Raster::new(64, 64, Colors::Full);
        full.fill(&[square(0.0, 0.0, 32.0, 64.0)], false, &red, &Clip::NONE);
        assert_eq!((full.rgb(5, 5), full.rgb(40, 5)), ([255, 0, 0], [255; 3]));
        let mut black = Raster::new(64, 64, Colors::Black);
        black.fill(&[square(0.0, 0.0, 64.0, 64.0)], false, &red, &Clip::NONE);
        let share = count(&black) as f64 / 4096.0;
        assert!((share - 0.747).abs() < 0.02, "{share}");
    }

    #[test]
    fn a_sampled_color_tiles_the_page_and_its_clear_pixels_leave_it_alone() {
        let green = Pixel::of(&Constant::Rgb([0.0, 1.0, 0.0]));
        let pixels = Rc::new(Pixels { x_pixels: 2, y_pixels: 1, pixels: vec![green, Pixel::Clear] });
        let mut r = Raster::new(8, 2, Colors::Full);
        r.fill(&[square(0.0, 0.0, 8.0, 2.0)], false, &Paint::Sampled { pixels, inverse: [1.0, 0.0, -20.0, 0.0, 1.0, 0.0] }, &Clip::NONE);
        assert_eq!((0..8).map(|x| r.rgb(x, 1)).collect::<Vec<_>>(), [[0, 255, 0], [255; 3]].repeat(4));
    }

    #[test]
    fn a_full_color_page_with_only_black_on_it_is_the_black_printers_page() {
        let page = |colors, paint: &Paint| {
            let mut r = Raster::new(20, 9, colors);
            r.fill(&[square(3.0, 1.0, 13.0, 8.0)], false, paint, &Clip::NONE);
            r.into_page(300.0)
        };
        match (page(Colors::Black, &INK), page(Colors::Full, &INK)) {
            (Page::Raster { bits: a, .. }, Page::Raster { bits: b, .. }) => assert_eq!(a, b),
            other => panic!("{other:?}"),
        }
        assert!(matches!(page(Colors::Full, &Paint::Constant(Pixel::of(&Constant::Rgb([0.0, 0.0, 1.0])))), Page::Color { .. }));
    }
}
