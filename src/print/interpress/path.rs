//! Trajectories, and the strokes drawn along them (XNSS 048601 §4.8.1 and
//! §4.8.3).
//!
//! A trajectory keeps its curves as curves; they become straight pieces
//! only when a mask is made, short enough for the size it prints at.

use super::Tf;

pub type Point = (f64, f64);

/// How far a straight piece may stray from its curve, in dots.
const FLATNESS: f64 = 0.05;
const MAX_PIECES: f64 = 512.0;

/// A segment from the last point of what is before it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Segment {
    Line(Point),
    /// CURVETO: a Bezier cubic's two control points and its end.
    Cubic(Point, Point, Point),
    /// CONICTO: where the tangents meet, the end, and the shape s.
    Conic(Point, Point, f64),
}

/// A trajectory, in the coordinates it was made in.
#[derive(Clone, Debug, PartialEq)]
pub struct Trajectory {
    start: Point,
    segments: Vec<Segment>,
}

fn distance(a: Point, b: Point) -> f64 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

impl Trajectory {
    pub fn at(start: Point) -> Trajectory {
        Trajectory { start, segments: Vec::new() }
    }

    pub fn lines(points: &[Point]) -> Trajectory {
        let mut t = Trajectory::at(points.first().copied().unwrap_or_default());
        t.segments.extend(points.iter().skip(1).map(|&p| Segment::Line(p)));
        t
    }

    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    pub fn last(&self) -> Point {
        match self.segments.last() {
            None => self.start,
            Some(Segment::Line(p) | Segment::Cubic(_, _, p) | Segment::Conic(_, p, _)) => *p,
        }
    }

    pub fn line_to(&mut self, p: Point) {
        self.segments.push(Segment::Line(p));
    }

    pub fn curve_to(&mut self, p1: Point, p2: Point, p3: Point) {
        self.segments.push(Segment::Cubic(p1, p2, p3));
    }

    pub fn conic_to(&mut self, p1: Point, p2: Point, s: f64) {
        self.segments.push(Segment::Conic(p1, p2, s.clamp(0.0, 1.0)));
    }

    /// A circular arc through `p1` to `p2`; the whole circle on the
    /// diameter to `p1` if `p2` is where it starts, and two lines if the
    /// points are in line.
    pub fn arc_to(&mut self, p1: Point, p2: Point) {
        let p0 = self.last();
        let tau = std::f64::consts::TAU;
        let (centre, sweep) = if p0 == p2 {
            (((p0.0 + p1.0) / 2.0, (p0.1 + p1.1) / 2.0), tau)
        } else {
            // From p0, which keeps the sums small.
            let (a, b) = ((p1.0 - p0.0, p1.1 - p0.1), (p2.0 - p0.0, p2.1 - p0.1));
            let d = 2.0 * (a.0 * b.1 - a.1 * b.0);
            if d.abs() <= 1e-9 * (a.0.hypot(a.1) * b.0.hypot(b.1)) {
                self.line_to(p1);
                self.line_to(p2);
                return;
            }
            let (aa, bb) = (a.0 * a.0 + a.1 * a.1, b.0 * b.0 + b.1 * b.1);
            let c = (p0.0 + (b.1 * aa - a.1 * bb) / d, p0.1 + (a.0 * bb - b.0 * aa) / d);
            let angle = |p: Point| (p.1 - c.1).atan2(p.0 - c.0);
            let ccw = (angle(p2) - angle(p0)).rem_euclid(tau);
            // p1 is on the right of the chord when the arc turns left.
            (c, if d > 0.0 { ccw } else { ccw - tau })
        };
        let radius = distance(p0, centre);
        let from = (p0.1 - centre.1).atan2(p0.0 - centre.0);
        let pieces = (sweep.abs() / std::f64::consts::FRAC_PI_2).ceil().max(1.0) as usize;
        let half = sweep / pieces as f64 / 2.0;
        // A conic is a circle's arc when s = cos / (1 + cos) of half its
        // angle.
        let s = half.cos() / (1.0 + half.cos());
        for i in 0..pieces {
            let end = from + half * 2.0 * (i + 1) as f64;
            let tangents = end - half;
            let reach = radius / half.cos();
            let to = if i + 1 == pieces { p2 } else { (centre.0 + radius * end.cos(), centre.1 + radius * end.sin()) };
            self.conic_to((centre.0 + reach * tangents.cos(), centre.1 + reach * tangents.sin()), to, s);
        }
    }

    /// The points of straight pieces along it, close enough to its curves
    /// for what `t` takes to dots.  A point is not repeated.
    pub fn flat(&self, t: &Tf) -> Vec<Point> {
        let bend = |a: Point, b: Point, c: Point| {
            let (x, y) = t.vector(a.0 - 2.0 * b.0 + c.0, a.1 - 2.0 * b.1 + c.1);
            x.hypot(y)
        };
        let pieces = |bend: f64, by: f64| (by * bend / FLATNESS).sqrt().ceil().clamp(1.0, MAX_PIECES) as usize;
        let mut out = vec![self.start];
        let mut add = |p: Point| {
            if out.last() != Some(&p) {
                out.push(p);
            }
        };
        let mut p0 = self.start;
        for s in &self.segments {
            match *s {
                Segment::Line(p) => add(p),
                Segment::Cubic(p1, p2, p3) => {
                    let n = pieces(bend(p0, p1, p2).max(bend(p1, p2, p3)), 0.75);
                    for i in 1..n {
                        let s = i as f64 / n as f64;
                        let u = 1.0 - s;
                        let (a, b, c, d) = (u * u * u, 3.0 * u * u * s, 3.0 * u * s * s, s * s * s);
                        add((a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0, a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1));
                    }
                    add(p3);
                }
                Segment::Conic(p1, p2, shape) => {
                    let n = pieces(bend(p0, p1, p2), 1.0);
                    for i in 1..n {
                        let u = i as f64 / n as f64;
                        let (a, b, c) = ((1.0 - u) * (1.0 - u) * (1.0 - shape), 2.0 * u * (1.0 - u) * shape, u * u * (1.0 - shape));
                        let d = a + b + c;
                        add(((a * p0.0 + b * p1.0 + c * p2.0) / d, (a * p0.1 + b * p1.1 + c * p2.1) / d));
                    }
                    add(p2);
                }
            }
            p0 = match *s {
                Segment::Line(p) | Segment::Cubic(_, _, p) | Segment::Conic(_, p, _) => p,
            };
        }
        out
    }
}

/// strokeEnd.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Square,
    Butt,
    Round,
}

impl End {
    pub fn of(n: f64) -> End {
        match n as i64 {
            1 => End::Butt,
            2 => End::Round,
            _ => End::Square,
        }
    }
}

/// strokeJoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    Miter,
    Bevel,
    Round,
}

impl Joint {
    pub fn of(n: f64) -> Joint {
        match n as i64 {
            1 => Joint::Bevel,
            2 => Joint::Round,
            _ => Joint::Miter,
        }
    }
}

/// The shape of a stroke, in the coordinates its width is given in.
#[derive(Clone, Copy, Debug)]
pub struct Pen {
    pub width: f64,
    pub end: End,
    pub joint: Joint,
}

impl Pen {
    /// The polygons, in dots, whose union is the stroke along the straight
    /// pieces between `points`: each piece broadened, the gap at each
    /// corner filled, and the ends capped.  A stroke thinner than a dot is
    /// a dot wide.
    pub fn stroke(&self, points: &[Point], closed: bool, t: &Tf) -> Vec<Vec<Point>> {
        let scale = (t.a * t.e - t.b * t.d).abs().sqrt();
        if scale == 0.0 || !scale.is_finite() {
            return Vec::new();
        }
        let half = self.width.max(1.0 / scale) / 2.0;
        let mut points = points.to_vec();
        if closed && points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        let disc = |c: Point| {
            let n = (half * scale * 2.0).sqrt().mul_add(6.0, 8.0).min(MAX_PIECES) as usize;
            (0..n).map(|k| std::f64::consts::TAU * k as f64 / n as f64).map(|a| (c.0 + half * a.cos(), c.1 + half * a.sin())).collect::<Vec<_>>()
        };
        let n = points.len();
        let mut polys = Vec::new();
        if n < 2 {
            if self.end == End::Round {
                polys.extend(points.first().map(|&p| disc(p)));
            }
        } else {
            let pieces = if closed && n > 2 { n } else { n - 1 };
            let along: Vec<Point> = (0..pieces)
                .map(|i| {
                    let (a, b) = (points[i], points[(i + 1) % n]);
                    let len = distance(a, b);
                    ((b.0 - a.0) / len * half, (b.1 - a.1) / len * half)
                })
                .collect();
            let open = pieces < n;
            for (i, &(ux, uy)) in along.iter().enumerate() {
                let (mut a, mut b) = (points[i], points[(i + 1) % n]);
                if open && self.end == End::Square {
                    if i == 0 {
                        a = (a.0 - ux, a.1 - uy);
                    }
                    if i + 1 == pieces {
                        b = (b.0 + ux, b.1 + uy);
                    }
                }
                polys.push(vec![(a.0 - uy, a.1 + ux), (b.0 - uy, b.1 + ux), (b.0 + uy, b.1 - ux), (a.0 + uy, a.1 - ux)]);
            }
            for i in usize::from(open)..pieces {
                self.corner(points[i], along[(i + pieces - 1) % pieces], along[i], half, disc, &mut polys);
            }
            if open && self.end == End::Round {
                polys.push(disc(points[0]));
                polys.push(disc(points[n - 1]));
            }
        }
        for p in &mut polys {
            for q in p.iter_mut() {
                *q = t.point(q.0, q.1);
            }
            // All wound one way, so that where they overlap they add.
            let area: f64 = (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
            if area < 0.0 {
                p.reverse();
            }
        }
        polys
    }

    /// The gap on the convex side of the corner at `p`, where a piece along
    /// `u` meets one along `v` (each half the width long).
    fn corner(&self, p: Point, u: Point, v: Point, half: f64, disc: impl Fn(Point) -> Vec<Point>, polys: &mut Vec<Vec<Point>>) {
        let square = half * half;
        let (cross, dot) = ((u.0 * v.1 - u.1 * v.0) / square, (u.0 * v.0 + u.1 * v.1) / square);
        let side = if cross > 0.0 { 1.0 } else { -1.0 };
        let (a, b) = ((u.1 * side, -u.0 * side), (v.1 * side, -v.0 * side));
        let (from, to) = ((p.0 + a.0, p.1 + a.1), (p.0 + b.0, p.1 + b.1));
        // A bend this slight, as between a curve's pieces, is the same in
        // every style.
        let slight = dot > 0.99;
        match self.joint {
            Joint::Round if !slight => polys.push(disc(p)),
            Joint::Miter if !slight && 1.0 + dot > 1e-6 => {
                let k = 1.0 / (1.0 + dot);
                polys.push(vec![p, from, (p.0 + (a.0 + b.0) * k, p.1 + (a.1 + b.1) * k), to]);
            }
            _ => polys.push(vec![p, from, to]),
        }
    }
}

/// The dashes along `points`: `pattern`'s elements are dash, gap, dash and
/// so on in turn, used over and over, starting `offset` into them; if
/// `length` is positive that much of the pattern is laid on the whole
/// trajectory (MASKDASHEDSTROKE).
pub fn dashes(points: &[Point], pattern: &[f64], offset: f64, length: f64) -> Vec<Vec<Point>> {
    const MOST: usize = 100_000;
    let total: f64 = points.windows(2).map(|w| distance(w[0], w[1])).sum();
    let period: f64 = pattern.iter().sum();
    if period <= 0.0 || total <= 0.0 || pattern.iter().any(|&q| q < 0.0) {
        return vec![points.to_vec()];
    }
    let stretch = if length > 0.0 { total / length } else { 1.0 };
    if total / (period * stretch) * pattern.len() as f64 > MOST as f64 {
        return vec![points.to_vec()];
    }
    // Which element of the pattern, counted on past its end (an odd
    // pattern's dashes are gaps the second time), and what is left of it.
    let (mut k, mut into) = (0usize, offset.rem_euclid(2.0 * period));
    while into >= pattern[k % pattern.len()] && k < 2 * pattern.len() {
        into -= pattern[k % pattern.len()];
        k += 1;
    }
    let mut left = (pattern[k % pattern.len()] - into) * stretch;
    let mut out = Vec::new();
    let mut dash = vec![points[0]];
    for w in points.windows(2) {
        let (a, b, len) = (w[0], w[1], distance(w[0], w[1]));
        let mut at = 0.0;
        while len > 0.0 && len - at > left && out.len() < MOST {
            at += left;
            let p = (a.0 + (b.0 - a.0) * at / len, a.1 + (b.1 - a.1) * at / len);
            dash.push(p);
            let done = std::mem::replace(&mut dash, vec![p]);
            if k.is_multiple_of(2) {
                out.push(done);
            }
            k += 1;
            left = pattern[k % pattern.len()] * stretch;
        }
        left -= len - at;
        dash.push(b);
    }
    if k.is_multiple_of(2) {
        out.push(dash);
    }
    for d in &mut out {
        d.dedup();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::raster::{Clip, Colors, Paint, Pixel, Raster};
    use super::*;

    const DOTS: Tf = Tf::IDENTITY;

    fn drawn(polys: &[Vec<Point>]) -> Raster {
        let mut r = Raster::new(200, 200, Colors::Black);
        r.fill(polys, false, &Paint::Constant(Pixel::BLACK), &Clip::NONE);
        r
    }

    fn corner(joint: Joint) -> Raster {
        // Right along y = 100, then up the page: the convex corner is at
        // (100 to 110, 100 to 110).
        let pen = Pen { width: 20.0, end: End::Butt, joint };
        drawn(&pen.stroke(&[(20.0, 100.0), (100.0, 100.0), (100.0, 20.0)], false, &DOTS))
    }

    #[test]
    fn each_joint_fills_its_part_of_the_corner() {
        let miter = corner(Joint::Miter);
        let bevel = corner(Joint::Bevel);
        let round = corner(Joint::Round);
        assert!(miter.get(109, 109));
        assert!(!bevel.get(107, 107) && bevel.get(103, 103));
        assert!(!round.get(109, 109) && round.get(106, 106));
        for r in [&miter, &bevel, &round] {
            assert!(r.get(50, 91) && r.get(50, 109) && !r.get(50, 111) && !r.get(18, 100));
        }
    }

    #[test]
    fn each_end_finishes_a_stroke_its_way() {
        let end = |end| drawn(&Pen { width: 20.0, end, joint: Joint::Miter }.stroke(&[(50.0, 100.0), (100.0, 100.0)], false, &DOTS));
        assert!(end(End::Square).get(41, 91) && !end(End::Square).get(39, 100));
        assert!(!end(End::Butt).get(49, 100) && end(End::Butt).get(50, 91));
        assert!(end(End::Round).get(41, 100) && !end(End::Round).get(42, 92));
    }

    #[test]
    fn a_closed_stroke_joins_its_last_piece_to_its_first() {
        let pen = Pen { width: 10.0, end: End::Butt, joint: Joint::Miter };
        let r = drawn(&pen.stroke(&[(50.0, 50.0), (100.0, 50.0), (100.0, 100.0), (50.0, 100.0)], true, &DOTS));
        assert!(r.get(46, 46) && r.get(50, 75) && r.get(103, 103) && !r.get(75, 75));
    }

    #[test]
    fn a_hairline_is_a_dot_wide_wherever_it_falls() {
        let pen = Pen { width: 0.0, end: End::Butt, joint: Joint::Miter };
        for y in [50.0, 50.2, 50.5, 50.9] {
            let r = drawn(&pen.stroke(&[(10.0, y), (60.0, y)], false, &DOTS));
            assert_eq!((40..60).filter(|&y| r.get(30, y)).count(), 1, "at {y}");
        }
    }

    #[test]
    fn an_arc_is_round_to_the_dot_and_a_closed_one_is_a_whole_circle() {
        let mut t = Trajectory::at((1000.0, 0.0));
        t.arc_to((0.0, 1000.0), (-1000.0, 0.0));
        assert!(t.flat(&DOTS).iter().all(|p| (p.0.hypot(p.1) - 1000.0).abs() < 1e-6 && p.1 > -1e-6));
        let mid = |a: Point, b: Point| (f64::midpoint(a.0, b.0)).hypot(f64::midpoint(a.1, b.1));
        assert!(t.flat(&DOTS).windows(2).all(|w| (mid(w[0], w[1]) - 1000.0).abs() < 0.1));
        let mut t = Trajectory::at((1000.0, 0.0));
        t.arc_to((0.0, -1000.0), (-1000.0, 0.0));
        assert!(t.flat(&DOTS).iter().all(|p| p.1 < 1e-6), "the other way round");
        let mut t = Trajectory::at((10.0, 0.0));
        t.arc_to((-10.0, 0.0), (10.0, 0.0));
        let f = t.flat(&DOTS);
        assert!(f.iter().any(|p| p.1 > 9.0) && f.iter().any(|p| p.1 < -9.0));
    }

    #[test]
    fn a_pattern_of_one_length_makes_equal_dashes_and_gaps() {
        let line = [(0.0, 0.0), (60.0, 0.0)];
        let ends = |d: Vec<Vec<Point>>| d.iter().map(|d| (d[0].0, d[d.len() - 1].0)).collect::<Vec<_>>();
        assert_eq!(ends(dashes(&line, &[10.0], 0.0, 0.0)), [(0.0, 10.0), (20.0, 30.0), (40.0, 50.0)]);
        // The standard's own examples: offset 6, then offset 12.
        assert_eq!(ends(dashes(&line, &[10.0], 6.0, 0.0))[..2], [(0.0, 4.0), (14.0, 24.0)]);
        assert_eq!(ends(dashes(&line, &[10.0], 12.0, 0.0))[0], (8.0, 18.0));
        assert_eq!(ends(dashes(&line, &[10.0], 0.0, 30.0)), [(0.0, 20.0), (40.0, 60.0)], "stretched to fit");
    }
}
