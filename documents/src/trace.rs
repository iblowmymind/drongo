//! The pixels of drawn shapes, found as the workstation finds them. It
//! works in eighths of a pixel, and with whole numbers only, so that every
//! rounding here is one of its own.
use super::beside::Edition;
use super::draw::{Paint, Picture};
use super::shape::{End, Fill, Head, Line, Mark, Point, Shape};
use super::stroke::{Area, Pattern};
use super::text::Form;

/// The numbers of two colors in every document.
const WHITE: u16 = 0;
const BLACK: u16 = 1;

/// More steps than a curve takes across the largest page.
const STEPS: usize = 20_000;

/// The widest line there is a brush for.
const WIDEST: i32 = 6;

/// What counts as well in the length of a whole line and of a dash, in eighths.
const WHOLE: i32 = 5;
const DASH: i32 = 4;
/// The same of a dashed line that ViewPoint draws whole.
const FULL: i32 = 8;

fn point(x: i32, y: i32) -> Point {
    Point { x, y }
}

/// Where a point of the page is, in eighths of a pixel.
fn eighths(p: Point) -> Point {
    point(p.x * 8 + 2, p.y * 8 + 1)
}

fn plus(a: Point, b: Point) -> Point {
    point(a.x + b.x, a.y + b.y)
}

fn minus(a: Point, b: Point) -> Point {
    point(a.x - b.x, a.y - b.y)
}

fn half(p: Point) -> Point {
    point(p.x / 2, p.y / 2)
}

/// The pixel an eighth is nearest to.
fn pixel(v: i32) -> i32 {
    (if v < 0 { v - 4 } else { v + 4 }) / 8
}

fn pixels(p: Point) -> Point {
    point(pixel(p.x), pixel(p.y))
}

/// The workstation's square root, which it improves eleven times.
fn root(n: i64) -> i64 {
    if n < 4 {
        return i64::from(n > 0);
    }
    let (mut left, mut root) = (n >> 2, 1);
    while left != 0 {
        left >>= 2;
        root *= 2;
    }
    for _ in 0..11 {
        root = (root + n / root) >> 1;
    }
    root
}

/// A direction, 1024 long.
fn unit(x: i64, y: i64) -> Option<Point> {
    let len = if x == 0 || y == 0 { (x + y).abs() } else { root(x * x + y * y) };
    let part = |v: i64| i32::try_from(v * 1024 / len).unwrap_or_default();
    (len != 0).then(|| point(part(x), part(y)))
}

fn toward(from: Point, to: Point) -> Option<Point> {
    unit(i64::from(to.x - from.x), i64::from(to.y - from.y))
}

/// A direction turned a quarter to the side.
fn aside(direction: Point) -> Point {
    point(-direction.y, direction.x)
}

/// A product with a number of 65536ths.
pub(super) fn times(a: i64, b: i64) -> i64 {
    let product = (i128::from(a.abs()) * i128::from(b.abs())) >> 16;
    let product = i64::try_from(product).unwrap_or(i64::MAX >> 16);
    if (a < 0) == (b < 0) { product } else { -product }
}

/// `a / b` in 65536ths. A large rest loses its last bits.
pub(super) fn ratio(a: i64, b: i64) -> i64 {
    let rest = a % b;
    let shift = [(0x8000, 16), (0x8_0000, 12), (0x80_0000, 8), (0x800_0000, 4)].iter().find(|(limit, _)| rest < *limit).map_or(0, |(_, shift)| *shift);
    let below = b >> (16 - shift);
    ((a / b) << 16) + if below == 0 { 0 } else { (rest << shift) / below }
}

/// The dots a line is drawn with: rows of bits, the first pixel highest.
fn brush(mark: Mark, hollow: bool, width: i32) -> &'static [u8] {
    match (mark, hollow, width) {
        (_, _, ..=0) => &[],
        (_, _, 1) => &[0x80],
        (_, _, 2) => &[0xC0; 2],
        (Mark::Round, false, 3) => &[0x40, 0xE0, 0x40],
        (Mark::Round, false, 4) => &[0x60, 0xF0, 0xF0, 0x60],
        (Mark::Round, false, 5) => &[0x70, 0xF8, 0xF8, 0xF8, 0x70],
        (Mark::Round, false, _) => &[0x78, 0xFC, 0xFC, 0xFC, 0xFC, 0x78],
        (Mark::Round, true, 3) => &[0x40, 0xA0, 0x40],
        (Mark::Round, true, 4) => &[0x60, 0x90, 0x90, 0x60],
        (Mark::Round, true, 5) => &[0x70, 0x88, 0x88, 0x88, 0x70],
        (Mark::Round, true, _) => &[0x78, 0x84, 0x84, 0x84, 0x84, 0x78],
        (Mark::Square, false, 3) => &[0xE0; 3],
        (Mark::Square, false, 4) => &[0xF0; 4],
        (Mark::Square, false, 5) => &[0xF8; 5],
        (Mark::Square, false, _) => &[0xFC; 6],
        (Mark::Square, true, 3) => &[0xE0, 0xA0, 0xE0],
        (Mark::Square, true, 4) => &[0xF0, 0x90, 0x90, 0xF0],
        (Mark::Square, true, 5) => &[0xF8, 0x88, 0x88, 0x88, 0xF8],
        (Mark::Square, true, _) => &[0xFC, 0x84, 0x84, 0x84, 0x84, 0xFC],
        (Mark::Triangle, false, 3) => &[0x40, 0xE0, 0xE0],
        (Mark::Triangle, false, 4) => &[0x60, 0x60, 0xF0, 0xF0],
        (Mark::Triangle, false, 5) => &[0x20, 0x70, 0x70, 0xF8, 0xF8],
        (Mark::Triangle, false, _) => &[0x30, 0x30, 0x78, 0x78, 0xFC, 0xFC],
        (Mark::Triangle, true, 3) => &[0x40, 0xA0, 0xA0],
        (Mark::Triangle, true, 4) => &[0x60, 0x60, 0x90, 0xF0],
        (Mark::Triangle, true, 5) => &[0x20, 0x70, 0x50, 0x88, 0xF8],
        (Mark::Triangle, true, _) => &[0x30, 0x30, 0x48, 0x48, 0x84, 0xFC],
        (Mark::Cross, _, 3) => &[0xA0, 0x40, 0xA0],
        (Mark::Cross, _, 4) => &[0x90, 0x60, 0x60, 0x90],
        (Mark::Cross, _, 5) => &[0x88, 0x50, 0x20, 0x50, 0x88],
        (Mark::Cross, _, _) => &[0x84, 0x48, 0x30, 0x30, 0x48, 0x84],
    }
}

/// How the dashes of a line repeat, in one unit: a dash, the space before
/// the next, with a dot in its middle or not, and the shortest dash at an end.
struct Dashes {
    dash: i32,
    space: i32,
    dotted: bool,
    shortest: i32,
}

impl Dashes {
    fn of(pattern: Pattern, unit: i32) -> Option<Dashes> {
        match pattern {
            Pattern::Solid | Pattern::Double => None,
            Pattern::Dashed => Some(Dashes { dash: 4 * unit, space: 2 * unit, dotted: false, shortest: 4 * unit }),
            Pattern::Dotted => Some(Dashes { dash: unit, space: 2 * unit, dotted: false, shortest: unit }),
            Pattern::Broken => Some(Dashes { dash: 4 * unit, space: 5 * unit, dotted: true, shortest: 3 * unit }),
        }
    }

    /// Where the dashes and dots of a straight line begin and end.
    /// What stands in for one that is too short for it is whole pixels, but
    /// not on Star.
    fn along(&self, len: i32, form: Form) -> Vec<(i32, i32)> {
        let half = |v: i32| if form == Form::Star { v / 2 } else { v / 16 * 8 };
        let Dashes { dash, space, dotted, shortest } = *self;
        let (first, last, between) = if 2 * shortest + space > len {
            let first = half(len);
            return vec![(0, first), (first, len)];
        } else if 2 * dash + space > len {
            let first = half(len - space);
            (first, len - space - first, 0)
        } else {
            let step = dash + space;
            let steps = (len - dash) / step;
            let ends = 2 * dash + (len - dash - steps * step);
            let first = ends / 16 * 8;
            (first, ends - first, steps - 1)
        };
        let mut dashes = vec![(0, first)];
        let mut at = first;
        for len in std::iter::repeat_n(dash, usize::try_from(between).unwrap_or(0)).chain([last]) {
            if dotted {
                let dot = at + space * 2 / 5;
                dashes.push((dot, dot + space / 5));
            }
            at += space;
            dashes.push((at, at + len));
            at += len;
        }
        dashes
    }
}

/// How the software divides: toward 0 or down.
pub(super) type Divide = fn(i64, i64) -> i64;

/// One side of a filled shape, followed down from row to row.
struct Edge {
    x: i32,
    step: i32,
    rest: i32,
    rows: i32,
    error: i32,
    right: bool,
    /// The row it ends at.
    end: i32,
}

impl Edge {
    fn carry(&mut self) {
        if (self.error > 0) == self.right {
            let side = if self.right { 1 } else { -1 };
            self.error -= side * self.rows;
            self.x += side;
        }
    }

    /// The side from one corner to another, as it is at a row.
    fn new(from: Point, to: Point, row: i32, divide: Divide) -> Edge {
        let rows = (to.y - from.y).max(1);
        let across = (to.x - from.x).abs();
        let right = to.x > from.x;
        let signed = |v: i32| if right { v } else { -v };
        let mut edge = Edge { x: from.x, step: signed(across / rows), rest: signed(across % rows), rows, error: -signed(rows / 2), right, end: pixel(to.y) };
        let down = i64::from(row * 8 - from.y + 4);
        if down > 0 {
            let wide = |v: i32| i64::from(v);
            let rest = wide(across % rows) * down;
            let moved = wide(across / rows) * down + rest / wide(rows);
            let narrow = |v: i64| i32::try_from(v).unwrap_or(0);
            edge.x += signed(narrow(moved));
            edge.error += signed(narrow(rest % wide(rows)));
            edge.carry();
        }
        let x = pixel(edge.x);
        let off = i64::from(edge.x - x * 8 + if right { -4 } else { 4 });
        edge.error = i32::try_from(divide(i64::from(rows) * off, 8)).unwrap_or(0);
        edge.x = x;
        edge
    }

    fn down(&mut self) {
        self.x += self.step;
        self.error += self.rest;
        self.carry();
    }
}

/// A conic followed pixel by pixel, after Pitteway: `a` and `b` say when to
/// turn into the next eighth of a circle, `d` which of two pixels is nearer.
#[derive(Clone)]
pub(super) struct Conic {
    /// Its equation, as sums that change by `k` with each step.
    a: i64,
    b: i64,
    d: i64,
    k: [i64; 3],
    octant: usize,
    pub turns: usize,
    /// Down on the screen, toward 0 in print.
    divide: Divide,
}

/// How a conic goes into another octant: into the one with the same straight
/// or slanting step.
#[derive(Clone, Copy)]
pub(super) enum Turn {
    Straight,
    Slanting,
}

/// The steps in each octant: straight and slanting.
const STRAIGHT: [Point; 8] = [UP, RIGHT, RIGHT, DOWN, DOWN, LEFT, LEFT, UP];
const SLANTING: [Point; 8] = [UP_RIGHT, UP_RIGHT, DOWN_RIGHT, DOWN_RIGHT, DOWN_LEFT, DOWN_LEFT, UP_LEFT, UP_LEFT];
const UP: Point = Point { x: 0, y: -1 };
const DOWN: Point = Point { x: 0, y: 1 };
const LEFT: Point = Point { x: -1, y: 0 };
const RIGHT: Point = Point { x: 1, y: 0 };
const UP_LEFT: Point = Point { x: -1, y: -1 };
const UP_RIGHT: Point = Point { x: 1, y: -1 };
const DOWN_LEFT: Point = Point { x: -1, y: 1 };
const DOWN_RIGHT: Point = Point { x: 1, y: 1 };

/// `A x² + 2B xy + C y²` with the slope `u`, `v` at its start.
#[derive(Clone, Copy)]
pub(super) struct Equation {
    pub a: i64,
    pub b: i64,
    pub c: i64,
    pub u: i64,
    pub v: i64,
}

/// The area that three points span.
fn around(points: [Point; 3]) -> Area {
    let [xs, ys] = [points.map(|p| p.x), points.map(|p| p.y)];
    let span = |v: [i32; 3]| (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]));
    let ((left, right), (top, bottom)) = (span(xs), span(ys));
    Area { x: left, y: top, width: right - left, height: bottom - top }
}

/// How a traced curve ends.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Finish {
    /// Back at its start.
    Closed,
    /// Near a point this far from the start, which is at `from`.
    At { end: Point, from: Point },
}

impl Equation {
    /// An ellipse as wide and high as a box, from the middle of its top.
    fn ellipse(width: i32, height: i32) -> Equation {
        if width == height {
            return Equation { a: -1, b: 0, c: -1, u: i64::from(height / 2), v: 0 };
        }
        let [across, down] = [i64::from(width / 2), i64::from(height / 2)];
        let square = |v: i64| v * (v + (v & 1));
        Equation { a: -square(down), b: 0, c: -square(across), u: square(across) * down, v: 0 }
    }

    /// A curve toward `control` that ends at `end`, both counted from its
    /// start, or nothing when that is a straight line.
    fn curve(control: Point, end: Point, sharpness: u16) -> Option<Equation> {
        let [cx, cy, ex, ey] = [control.x, control.y, end.x, end.y].map(i64::from);
        let turn = ex * cy - cx * ey;
        const FLAT: u16 = 512;
        if turn == 0 || sharpness < FLAT {
            return None;
        }
        let sharpness = i64::from(sharpness);
        let t = ratio(65536 - sharpness, sharpness);
        let t = times(t, t) >> 1;
        let sign = turn.signum();
        Some(Equation {
            a: sign * (times(t, ey * ey) + cy * 2 * (cy - ey)),
            b: sign * ((ey - cy * 2) * cx + ex * cy - times(t, ex * ey)),
            c: sign * (times(t, ex * ex) + cx * 2 * (cx - ex)),
            u: sign * cx * turn,
            v: sign * cy * turn,
        })
    }

    /// The direction of the curve at a place counted from its start.
    fn direction(&self, at: Point) -> Option<Point> {
        let [x, y] = [at.x, at.y].map(|v| i64::from(v) << 16);
        let mut down = self.v - times(self.a, x) - times(self.b, y);
        let mut across = times(self.b, x) + self.u + times(self.c, y);
        let small = i64::from(i16::MIN)..=i64::from(i16::MAX);
        while !small.contains(&down) || !small.contains(&across) {
            down >>= 1;
            across >>= 1;
        }
        unit(across, down)
    }
}

/// A step along a curve.
#[derive(Clone, Copy)]
struct Step {
    by: Point,
    octant: usize,
    /// Whether it was taken back at a turn. Such a step still counts in the
    /// curve's length and in the area inside it.
    undone: bool,
}

/// What 32 bits hold of a number.
fn long(number: i64) -> i64 {
    i64::from(number as i32)
}

impl Conic {
    /// At its start, whatever its direction.
    pub fn start(e: Equation, divide: Divide) -> Conic {
        let e = Equation { a: long(e.a), b: long(e.b), c: long(e.c), u: long(e.u), v: long(e.v) };
        let k1 = e.a * 2;
        let k2 = e.b * 2 + k1;
        let k3 = e.c * 2 + k2 + e.b * 2;
        let b = e.v * 2 - e.a - e.b;
        let mut conic = Conic { b, d: b - e.u - divide(e.c, 4), a: e.u * 2 - b, k: [k1, k2, k3], octant: 2, turns: 0, divide };
        conic.wrap();
        conic
    }

    /// At its start, turned into the octant it goes to.
    pub fn new(e: Equation, divide: Divide) -> Conic {
        let mut conic = Conic::start(e, divide);
        let (mut u, mut v) = (e.u, e.v);
        let inside = |u: i64, v: i64| u >= 0 && u >= v && v >= 0;
        // Eight turns are a full circle.
        while !inside(u, v) && conic.turns < 16 {
            conic.slanting();
            (u, v) = (v, u);
            if !inside(u, v) {
                conic.straight();
                v = -v;
            }
        }
        conic.turns = 0;
        conic
    }

    /// A sum too large for the workstation's 32 bits loses its upper ones, and
    /// the curve goes another way.
    fn wrap(&mut self) {
        (self.a, self.b, self.d) = (long(self.a), long(self.b), long(self.d));
        self.k = self.k.map(long);
    }

    /// Turns into the octant that has the same slanting step.
    fn slanting(&mut self) {
        let divide = self.divide;
        let [k1, k2, k3] = self.k;
        let w = long(k2 * 2 - k3);
        self.k = [w - k1, k2 - k3, -k3].map(long);
        let [_, k2, k3] = self.k;
        self.b += self.a - k2 / 2;
        self.d = self.b - divide(self.a, 2) - self.d + divide(k3, 8);
        self.a = w / 2 - self.a;
        self.wrap();
        self.octant = [1, 0, 3, 2, 5, 4, 7, 6][self.octant];
        self.turns += 1;
    }

    /// Turns into the octant that has the same straight step.
    fn straight(&mut self) {
        let [k1, k2, k3] = self.k;
        let w = k2 - k1;
        self.k = [-k1, w - k1, w * 4 - k3];
        self.b = -self.b - w;
        self.d = self.b - self.a - self.d;
        self.a -= self.b * 2 + w;
        self.wrap();
        self.octant = [7, 2, 1, 4, 3, 6, 5, 0][self.octant];
        self.turns += 1;
    }

    /// The turn that is due before the next step.
    pub fn due(&self) -> Option<Turn> {
        if self.b < 0 {
            Some(Turn::Straight)
        } else {
            (self.a < 0).then_some(Turn::Slanting)
        }
    }

    pub fn turn(&mut self, turn: Turn) {
        match turn {
            Turn::Straight => self.straight(),
            Turn::Slanting => self.slanting(),
        }
    }

    pub fn next(&self) -> Point {
        if self.d >= 0 { SLANTING[self.octant] } else { STRAIGHT[self.octant] }
    }

    pub fn step(&mut self) {
        let [k1, k2, k3] = self.k;
        if self.d < 0 {
            self.a += k2;
            self.b -= k1;
            self.d += self.b;
        } else {
            self.b -= k2;
            self.a += k3;
            self.d -= self.a;
        }
        self.wrap();
    }

    /// The steps of a curve.
    fn steps(e: Equation, finish: Finish, bounds: Area, width: i32) -> Vec<Step> {
        const TURNS: usize = 100;
        let mut conic = Conic::new(e, i64::div_euclid);
        let mut steps = Vec::new();
        let (mut left, near) = match finish {
            Finish::Closed => (point(0, 0), 0),
            Finish::At { end, .. } => (end, 4),
        };
        // At first the workstation counts the start's place as well.
        let mut distance = match finish {
            Finish::Closed => 0,
            Finish::At { end, from } => (end.x - from.x).abs() + (end.y - from.y).abs(),
        };
        let mut away = finish == Finish::Closed;
        while conic.turns <= TURNS && steps.len() < STEPS {
            // It looks at three steps at a time; an ellipse takes back the
            // first when the turn was due before it.
            for step in 0.. {
                let turn_due = conic.due().is_some();
                let before = (conic.a, conic.b, conic.d, left, distance);
                let next = conic.next();
                left = minus(left, next);
                let now = left.x.abs() + left.y.abs();
                let leaving = if now == distance { away } else { now > distance };
                if distance <= near && leaving && !away {
                    return steps;
                }
                (distance, away) = (now, leaving);
                conic.step();
                steps.push(Step { by: next, octant: conic.octant, undone: false });
                if conic.due().is_some() {
                    if finish == Finish::Closed && step % 3 == 0 && turn_due {
                        (conic.a, conic.b, conic.d, left, distance) = before;
                        if let Some(step) = steps.last_mut() {
                            step.undone = true;
                        }
                    }
                    break;
                }
                if steps.len() >= STEPS {
                    break;
                }
                // It draws a group in a square of its own, and gives a curve
                // up that has missed its end once a square is past its area.
                if let (2, Finish::At { end, .. }) = (step % 3, finish) {
                    let first = minus(end, plus(left, plus(steps[steps.len() - 1].by, steps[steps.len() - 2].by)));
                    let corner = |at: i32, slanting: i32| at - width / 2 - if slanting == 1 { 0 } else { 2 };
                    let slanting = SLANTING[conic.octant];
                    let [x, y] = [corner(first.x, slanting.x), corner(first.y, slanting.y)];
                    let beside = (width + 1) / 2 + 2;
                    let past = |at: i32, from: i32, len: i32| at < from - beside || at + width + 2 > from + len + beside;
                    if past(x, bounds.x, bounds.width) || past(y, bounds.y, bounds.height) {
                        return steps;
                    }
                }
            }
            if let Some(turn) = conic.due() {
                conic.turn(turn);
            }
        }
        steps
    }
}

/// Where the dashes of a curve are, handed out one by one.
struct CurveDashes(std::vec::IntoIter<(i32, i32)>);

impl CurveDashes {
    /// Shares a length out among dashes, spaces and dots in proportion,
    /// with half a dash at each end.
    fn new(line: Line, len: i32) -> Option<CurveDashes> {
        let width = line.width;
        let (dash, space, dot) = match line.pattern {
            Pattern::Solid => return None,
            Pattern::Double => return Some(CurveDashes(vec![(0, len / 2), (len / 2, len)].into_iter())),
            Pattern::Dashed => (4 * width, 2 * width, None),
            Pattern::Dotted => (width, 2 * width, None),
            Pattern::Broken => (4 * width, 5 * width, Some(2 * width)),
        };
        let count = len / (dash + space);
        if count == 0 {
            return Some(CurveDashes(vec![(0, len / 2), (len / 2, len)].into_iter()));
        }
        let total = count * (space + dash);
        let share = |part: i32| (part * len + total / 2) / total;
        let [first, last] = [share(dash / 2), share(dash - dash / 2)];
        let [dash, space] = [share(dash), share(space)];
        // A space with a dot in it counts as two.
        let (spaces, gap, dot) = match dot {
            Some(side) => (count * 2, share(side), Some((space - share(side) * 2).max(0))),
            None => (count, space, None),
        };
        // What the rounding left over goes to the spaces.
        let spare = len - ((count - 1) * dash + first + last + count * space);
        let (each, rest) = (spare.div_euclid(spaces), spare.rem_euclid(spaces));
        let (gap, rest) = if gap == 0 && each < 0 { (0, 0) } else { (gap + each, rest) };
        let mut error = -spaces / 2;
        let mut skip = |at: i32| {
            error += rest;
            let more = i32::from(error > 0);
            error -= more * spaces;
            at + gap + more
        };
        let mut parts = vec![(0, first)];
        let mut at = first;
        for n in 1..=count {
            at = skip(at);
            if let Some(dot) = dot {
                parts.push((at, at + dot));
                at = skip(at + dot);
            }
            let end = if n < count { at + dash } else { len };
            parts.push((at, end));
            at = end;
        }
        Some(CurveDashes(parts.into_iter()))
    }
}

/// Draws shapes on a picture.
pub(super) struct Tracer<'a> {
    pub picture: &'a mut Picture,
    /// Where the corner of the shape's box is. All other places are from
    /// there, as they are in the workstation: what lies just between two
    /// pixels goes to the one farther from that corner.
    pub origin: Point,
    pub color: &'a dyn Fn(u16) -> [u8; 3],
    pub form: Form,
    pub edition: Edition,
}

impl Tracer<'_> {
    /// What a curve with round ends has at them: a round dot, but a square
    /// one on GlobalView for X.
    fn tips(&self) -> Mark {
        match self.form {
            Form::Bytes => Mark::Square,
            Form::Star | Form::Short | Form::Words => Mark::Round,
        }
    }

    /// Toward 0 on Star and on GlobalView for X, down elsewhere.
    fn divide(&self) -> Divide {
        match self.form {
            Form::Star | Form::Bytes => |a, b| a / b,
            Form::Short | Form::Words => i64::div_euclid,
        }
    }

    /// So many eighths in a direction.
    fn along(&self, direction: Point, len: i32) -> Point {
        let part = |v: i32| if self.form == Form::Star { v * len / 1024 } else { (v * len) >> 10 };
        point(part(direction.x), part(direction.y))
    }

    fn fill(&mut self, area: Area, paint: Paint) {
        self.picture.paint(Area { x: area.x + self.origin.x, y: area.y + self.origin.y, ..area }, paint);
    }

    /// How an area is filled. The workstation draws grays, and textures on
    /// them, in black whatever their color.
    fn paint(&self, fill: Fill) -> Paint {
        self.pattern(Fill { color: if fill.gray { BLACK } else { fill.color }, ..fill })
    }

    /// A fill in its own color. Its pattern starts where it does on a page that
    /// has just been opened: the workstation lays patterns from the corner of
    /// its screen.
    fn pattern(&self, fill: Fill) -> Paint {
        // The white between the dots of a gray lets what is below it through in
        // the first GlobalViews.
        let covers = !matches!(self.edition, Edition::Windows1 | Edition::X1) || fill.pattern == [0; 4];
        let ground = fill.ground.filter(|&ground| covers || ground != WHITE).map(self.color);
        Paint::Pattern { bits: fill.pattern, color: (self.color)(fill.color), ground, origin: if self.form == Form::Star { (1, 0) } else { (3, 3) } }
    }

    fn solid(&self, color: u16) -> Paint {
        // XWS has a screen without colors, and every line on it is black.
        Paint::Solid((self.color)(if self.edition == Edition::Xws && color == WHITE { BLACK } else { color }))
    }

    fn stamp(&mut self, at: Point, rows: &[u8], paint: Paint) {
        for (y, row) in (at.y..).zip(rows) {
            for (x, _) in (at.x..).zip(0..8).filter(|(_, bit)| row << bit & 0x80 != 0) {
                self.fill(Area { x, y, width: 1, height: 1 }, paint);
            }
        }
    }

    /// The dot a line of a width is drawn with, around a pixel.
    fn dot(&mut self, at: Point, width: i32, paint: Paint) {
        let middle = (width / 2).min(3);
        self.stamp(point(at.x - middle, at.y - middle), brush(Mark::Round, false, width), paint);
    }

    /// Fills between the two sides of a shape that has no dents, unless all
    /// its corners are in one column.
    fn polygon(&mut self, corners: &[Point], paint: Paint) {
        let Some((top, &highest)) = corners.iter().enumerate().min_by_key(|(_, p)| p.y) else { return };
        let columns = || corners.iter().map(|p| pixel(p.x));
        if columns().min() == columns().max() {
            return;
        }
        let bottom = pixel(corners.iter().map(|p| p.y).max().unwrap_or(highest.y));
        let count = corners.len();
        // Down each side, past the corners a row has already passed.
        let first = pixel(highest.y);
        let mut corner = [top; 2];
        let divide = self.divide();
        let mut next = |side: usize, row: i32| {
            for _ in 0..count {
                let from = corners[corner[side]];
                corner[side] = (corner[side] + if side == 0 { count - 1 } else { 1 }) % count;
                let to = corners[corner[side]];
                if row < pixel(to.y) {
                    return Edge::new(from, to, row, divide);
                }
            }
            Edge::new(highest, highest, row, divide)
        };
        let mut edges = [next(0, first), next(1, first)];
        for row in first..bottom.min(self.picture.bottom() - self.origin.y) {
            if row > first {
                for (side, edge) in edges.iter_mut().enumerate() {
                    if edge.end > row {
                        edge.down();
                    } else {
                        *edge = next(side, row);
                    }
                }
            }
            let [a, b] = [edges[0].x, edges[1].x];
            self.fill(Area { x: a.min(b), y: row, width: (a - b).abs(), height: 1 }, paint);
        }
    }

    /// A stretch of a line, `extra` eighths of its length counted as well.
    fn stretch(&mut self, from: Point, to: Point, side: Point, width: i32, extra: i32, paint: Paint) {
        let thick = width * 8;
        if from.y == to.y {
            let area = Area { x: pixel(from.x.min(to.x)), y: pixel(from.y - thick / 2), width: ((from.x - to.x).abs() + extra) / 8, height: width };
            self.fill(area, paint);
        } else if from.x == to.x {
            let area = Area { x: pixel(from.x - thick / 2), y: pixel(from.y.min(to.y)), width, height: ((from.y - to.y).abs() + extra) / 8 };
            self.fill(area, paint);
        } else {
            let [a, b] = [plus(to, half(side)), plus(from, half(side))];
            self.polygon(&[a, b, minus(b, side), minus(a, side)], paint);
        }
    }

    /// A straight line between two points in eighths.
    fn straight(&mut self, from: Point, to: Point, direction: Point, line: Line) {
        let paint = self.solid(line.color);
        let width = brush_width(line);
        let side = self.along(aside(direction), width * 8);
        let level = from.x == to.x || from.y == to.y;
        match line.pattern {
            Pattern::Solid => self.stretch(from, to, side, width, WHOLE, paint),
            Pattern::Double => {
                self.stretch(plus(from, side), plus(to, side), side, width, WHOLE, paint);
                self.stretch(minus(from, side), minus(to, side), side, width, WHOLE, paint);
            }
            Pattern::Dotted if line.width == 1 && level => {
                let dots = Fill { pattern: [0xAAAA, 0x5555, 0xAAAA, 0x5555], gray: false, color: line.color, ground: None, shade: 0, textures: [false; 5] };
                self.stretch(from, to, side, width, DASH, self.paint(dots));
            }
            Pattern::Dashed | Pattern::Dotted | Pattern::Broken => {
                let len = (to.x - from.x).abs().max((to.y - from.y).abs());
                let unit = (width * 8 * direction.x.abs().max(direction.y.abs())) >> 10;
                let dashes = Dashes::of(line.pattern, unit).map(|d| d.along(len, self.form)).unwrap_or_default();
                let part = |whole: i32, at: i32| i32::try_from(i64::from(whole) * i64::from(at) / i64::from(len)).unwrap_or(0);
                let place = |at: i32| point(from.x + part(to.x - from.x, at), from.y + part(to.y - from.y, at));
                if matches!(dashes[..], [(_, end), (start, _)] if start == end) && self.form == Form::Short {
                    // Too short for a gap.
                    return self.stretch(from, to, side, width, FULL, paint);
                }
                for (start, end) in dashes.into_iter().filter(|_| len != 0) {
                    let [start, end] = [place(start), place(end)];
                    if start != end {
                        self.stretch(start, end, side, width, DASH, paint);
                    }
                }
            }
        }
    }

    /// An arrow head at the end of a line that goes on in a direction.
    /// Says where the line begins.
    fn head(&mut self, tip: Point, head: Head, direction: Point, width: i32, paint: Option<Paint>) -> Point {
        const HALF: [[i32; 3]; 6] = [[16, 14, 10], [22, 20, 16], [26, 24, 20], [30, 28, 24], [34, 32, 28], [38, 36, 32]];
        const LEN: [[i32; 3]; 6] = [[16, 28, 35], [22, 40, 56], [26, 48, 70], [30, 56, 84], [34, 64, 98], [38, 72, 112]];
        const NOTCH: [i32; 6] = [25, 40, 50, 60, 70, 80];
        let row = usize::try_from(width.clamp(1, WIDEST) - 1).unwrap_or(0);
        let column = match head {
            Head::Wide => 0,
            Head::Pointed => 1,
            Head::Notched => 2,
        };
        let side = self.along(aside(direction), HALF[row][column] * 2);
        let tip = plus(tip, self.along(direction, 4 * width));
        let back = plus(tip, self.along(direction, LEN[row][column] * 2));
        let (triangles, start) = match head {
            Head::Notched => {
                let notch = plus(tip, self.along(direction, NOTCH[row] * 2));
                (vec![[tip, plus(back, side), notch], [tip, notch, minus(back, side)]], notch)
            }
            Head::Wide | Head::Pointed => (vec![[tip, plus(back, side), minus(back, side)]], back),
        };
        for triangle in paint.iter().flat_map(|_| &triangles) {
            if let Some(paint) = paint {
                self.polygon(triangle, paint);
            }
        }
        start
    }

    /// A line between two pixels, with its ends.
    fn line(&mut self, from: Point, to: Point, line: Line, ends: [End; 2]) {
        let paint = self.solid(line.color);
        let width = brush_width(line);
        let Some(direction) = toward(from, to) else {
            if ends.contains(&End::Round) {
                self.dot(from, width, paint);
            }
            return;
        };
        let back = point(-direction.x, -direction.y);
        let mut places = [eighths(from), eighths(to)];
        for ((place, end), (pixel, inward)) in places.iter_mut().zip(ends).zip([(from, direction), (to, back)]) {
            match end {
                End::Flush => {}
                End::Round => self.dot(pixel, width, paint),
                End::Arrow(head) => *place = self.head(*place, head, inward, width, Some(paint)),
                End::Square => {
                    let thick = if line.pattern == Pattern::Double { 24 * width } else { 8 * width };
                    let more = self.along(direction, thick / 2);
                    *place = if inward == direction { minus(*place, more) } else { plus(*place, more) };
                }
            }
        }
        self.straight(places[0], places[1], direction, line);
    }

    fn rectangle(&mut self, area: Area, line: Option<Line>, fill: Option<Fill>) {
        if let Some(fill) = fill {
            self.fill(area, self.paint(fill));
        }
        let Some(line) = line else { return };
        let width = brush_width(line);
        let more = if line.pattern == Pattern::Double { width * 8 * 3 / 2 } else { width * 8 / 2 };
        let a = eighths(point(area.x, area.y));
        let b = eighths(point(area.x + area.width, area.y + area.height));
        let across = point(1024, 0);
        let down = point(0, 1024);
        self.straight(point(a.x - more, a.y), point(b.x + more, a.y), across, line);
        self.straight(point(b.x, a.y - more), point(b.x, b.y + more), down, line);
        self.straight(point(b.x + more, b.y), point(a.x - more, b.y), across, line);
        self.straight(point(a.x, b.y + more), point(a.x, a.y - more), down, line);
    }

    /// `corners` are in eighths, `dots` the pixels they are at.
    fn triangle(&mut self, corners: [Point; 3], dots: [Point; 3], line: Option<Line>, fill: Option<Fill>) {
        if let Some(fill) = fill {
            self.polygon(&corners, self.paint(fill));
        }
        let Some(line) = line else { return };
        for at in dots {
            self.dot(at, brush_width(line), self.solid(line.color));
        }
        for i in 0..3 {
            let next = (i + 1) % 3;
            if let Some(direction) = toward(dots[i], dots[next]) {
                self.straight(corners[i], corners[next], direction, line);
            }
        }
    }

    fn ellipse(&mut self, area: Area, line: Option<Line>, fill: Option<Fill>) {
        let Area { x, y, width, height } = area;
        if width <= 1 || height <= 1 {
            // One a pixel wide or high is only seen if it has no outline. On a
            // Xerox workstation it is a rectangle.
            return if self.form.is_viewpoint() || self.edition == Edition::Xws { self.rectangle(area, line, fill) } else { self.rectangle(area, None, fill.filter(|_| line.is_none())) };
        }
        let steps = Conic::steps(Equation::ellipse(width, height), Finish::Closed, area, 0);
        let top = point(x + width / 2, y);
        if let Some(fill) = fill {
            // Its gray covers what is below it, but not on a Xerox workstation.
            // Other shapes' grays, and all textures, let it show through.
            let covers = fill.gray && !self.form.is_viewpoint() && self.edition != Edition::Xws;
            let ground = fill.ground.or(covers.then_some(WHITE));
            self.inside(top, height, &steps, self.paint(Fill { ground, ..fill }));
        }
        let Some(line) = line else { return };
        let len = i32::try_from(steps.len()).unwrap_or(0);
        let mut ink = Ink::new(line, CurveDashes::new(line, len), 0, None);
        self.dot(top, ink.width, self.solid(line.color));
        for at in walk(top, &steps) {
            if ink.next().dot {
                self.dot(at, ink.width, self.solid(line.color));
            }
        }
    }

    /// The rows within an ellipse, both halves at once.
    fn inside(&mut self, top: Point, height: i32, steps: &[Step], paint: Paint) {
        let mut upper = Area { x: top.x, y: top.y, width: 0, height: 1 };
        let mut lower = Area { x: top.x, y: top.y + height, width: 0, height: 1 };
        for &Step { by: step, octant, .. } in steps {
            const BOTTOM: usize = 5;
            let last = octant == BOTTOM || step.x == -1 || step.y == -1;
            if last || step.x != 0 {
                self.fill(lower, paint);
                self.fill(upper, paint);
            }
            if last {
                return;
            }
            if step.x != 0 {
                upper = Area { x: upper.x - 1, y: upper.y + upper.height, width: upper.width + 2, height: 0 };
                lower = Area { x: upper.x, y: lower.y, width: upper.width, height: 0 };
            }
            if step.y != 0 {
                upper.height += 1;
                lower.height += 1;
                lower.y -= 1;
            }
        }
    }

    /// The square end of a curve, away from its control point.
    fn square_end(&mut self, control: Point, tip: Point, line: Line) {
        if let Some(direction) = toward(control, tip) {
            let width = line.width.min(WIDEST) * 8;
            let side = self.along(aside(direction), width);
            let near = eighths(tip);
            let far = plus(near, half(self.along(direction, width)));
            self.quad(near, side, far, side, self.solid(line.color));
        }
    }

    fn curve(&mut self, places: [Point; 3], sharpness: u16, line: Line, ends: [End; 2]) {
        let [from, control, to] = places;
        let Some(equation) = Equation::curve(minus(control, from), minus(to, from), sharpness) else {
            // It draws the square ends before it finds the curve straight.
            for (tip, end) in [from, to].into_iter().zip(ends) {
                if end == End::Square {
                    self.square_end(control, tip, line);
                }
            }
            if from == to {
                self.dot(from, brush_width(line), self.solid(line.color));
            } else {
                self.line(from, to, line, ends);
            }
            return;
        };
        let bounds = around([point(0, 0), minus(control, from), minus(to, from)]);
        let steps = Conic::steps(equation, Finish::At { end: minus(to, from), from }, bounds, line.width.min(WIDEST));
        let paint = self.solid(line.color);
        let width = line.width.min(WIDEST);
        let middle = (width / 2).min(3);
        // How much of each end is something else than dots along the curve.
        let mut len = i32::try_from(steps.len()).unwrap_or(0);
        let mut taken = [0; 2];
        for (i, (end, tip)) in ends.into_iter().zip([from, to]).enumerate() {
            let direction = toward(tip, control);
            match end {
                End::Arrow(head) => {
                    let Some(direction) = direction else { continue };
                    let back = minus(pixels(self.head(eighths(tip), head, direction, width, None)), tip);
                    let [x, y] = [back.x, back.y].map(i64::from);
                    taken[i] = i32::try_from(if x == 0 || y == 0 { (x + y).abs() } else { root(x * x + y * y) }).unwrap_or(0);
                }
                End::Flush if middle >= 2 => taken[i] = middle,
                End::Flush => {}
                End::Square => self.square_end(control, tip, line),
                End::Round => self.stamp(point(tip.x - middle, tip.y - middle), brush(self.tips(), false, width), paint),
            }
            len -= taken[i];
        }
        let last = (taken[1] > 0).then_some(len + taken[0]);
        let mut ink = Ink::new(line, CurveDashes::new(line, len), taken[0], last);
        for at in walk(from, &steps) {
            let here = ink.next();
            for (i, end, tip) in [(0, here.first, from), (1, here.last, to)].into_iter().filter(|(_, due, _)| *due).map(|(i, _, tip)| (i, ends[i], tip)) {
                match end {
                    End::Arrow(head) => {
                        if let Some(direction) = toward(tip, at) {
                            self.head(eighths(tip), head, direction, width, Some(paint));
                        }
                    }
                    End::Flush => {
                        let outer = if i == 0 { toward(from, control) } else { toward(control, to) };
                        if let (Some(outer), Some(here)) = (outer, equation.direction(minus(at, from))) {
                            let [outer, here] = [outer, here].map(|d| self.along(aside(d), width * 8));
                            self.quad(eighths(tip), outer, eighths(at), here, paint);
                        }
                    }
                    End::Square | End::Round => {}
                }
            }
            if here.dot {
                self.dot(at, width, paint);
            }
        }
    }

    /// The area between two places a line is as wide as `a` and `b` at.
    fn quad(&mut self, from: Point, a: Point, to: Point, b: Point, paint: Paint) {
        // XWS has it in white on its screen.
        let paint = if self.edition == Edition::Xws { Paint::Solid((self.color)(WHITE)) } else { paint };
        let [near, far] = [plus(from, half(a)), plus(to, half(b))];
        self.polygon(&[far, near, minus(near, a), minus(far, b)], paint);
    }

    pub fn draw(&mut self, shape: &Shape) {
        match *shape {
            Shape::Line { from, to, line, ends } => self.line(from, to, line, ends),
            Shape::Curve { from, control, to, sharpness, line, ends } => self.curve([from, control, to], sharpness, line, ends),
            Shape::Rectangle { area, line, fill, .. } => self.rectangle(area, line, fill),
            Shape::Ellipse { area, line, fill, .. } => self.ellipse(area, line, fill),
            Shape::Triangle { corners, line, fill, .. } => {
                self.triangle(corners.map(eighths), corners, line, fill);
            }
            Shape::Slice { center, from, middle, to, radius, line, fill } => {
                let slice = Slice { center, from, middle, to, radius, line, fill };
                self.slice(&slice, 0);
                if radius >= 4 || from == to {
                    for corner in [slice.from, slice.to].iter().take(if from == to { 1 } else { 2 }) {
                        self.edge(slice.center, *corner, line, End::Square);
                    }
                }
            }
            Shape::Mark { at, size, mark, hollow, color } => {
                let size = size.min(WIDEST);
                self.stamp(point(at.x - size / 2, at.y - size / 2), brush(mark, hollow, size), self.solid(color));
            }
        }
    }
}

/// How wide a line's own brush is; a double line has two.
fn brush_width(line: Line) -> i32 {
    let width = if line.pattern == Pattern::Double { line.width / 3 } else { line.width };
    width.min(WIDEST)
}

/// Where along a curve its dots are drawn.
struct Ink {
    dashes: Option<CurveDashes>,
    width: i32,
    middle: i32,
    /// How many places were passed.
    at: i32,
    on: bool,
    /// Where the present dash begins and ends.
    dash: (i32, i32),
    /// Where the first end is finished and the last begins, until drawn.
    first: Option<i32>,
    last: Option<i32>,
    start: i32,
}

/// What is drawn at a place of a curve.
struct Drawn {
    first: bool,
    dot: bool,
    last: bool,
}

impl Ink {
    fn new(line: Line, mut dashes: Option<CurveDashes>, start: i32, last: Option<i32>) -> Ink {
        let width = line.width.min(WIDEST);
        let dash = match &mut dashes {
            Some(dashes) => (start, dashes.0.next().map_or(start, |(_, end)| end + start)),
            None => (if start == 0 { i32::MAX } else { start }, last.unwrap_or(i32::MAX)),
        };
        Ink { dashes, width, middle: (width / 2).min(3), at: 0, on: start == 0, dash, first: (start > 0).then_some(start), last, start }
    }

    fn next(&mut self) -> Drawn {
        let first = self.first.take_if(|at| self.at >= *at).is_some();
        self.on |= first;
        let mut dot = false;
        if self.at == self.dash.0 {
            self.on = self.middle == 0;
            if self.dash.0 == self.dash.1 {
                self.dash.1 += 1;
            }
        } else if self.at == self.dash.1 - self.middle {
            dot = self.on;
            self.on = false;
        }
        dot |= self.on;
        self.at += 1;
        if self.at == self.dash.1 {
            match &mut self.dashes {
                Some(dashes) => {
                    if let Some((from, to)) = dashes.0.next() {
                        self.dash = (from + self.start, to + self.start);
                    }
                }
                None => self.dash.1 = 0,
            }
            self.on = false;
        } else if self.at == self.dash.0.saturating_add(self.middle) {
            self.on = true;
            dot = true;
        }
        let last = self.last.take_if(|at| self.at >= *at).is_some();
        self.on &= !last;
        Drawn { first, dot, last }
    }
}

/// The places a curve goes through.
fn walk(from: Point, steps: &[Step]) -> impl Iterator<Item = Point> + '_ {
    std::iter::once(from).chain(steps.iter().filter(|step| !step.undone).scan(from, |at, step| {
        *at = plus(*at, step.by);
        Some(*at)
    }))
}

/// A slice of a pie, or of a slice.
#[derive(Clone, Copy)]
pub(super) struct Slice {
    pub center: Point,
    pub from: Point,
    pub middle: Point,
    pub to: Point,
    pub radius: i32,
    pub line: Option<Line>,
    pub fill: Option<Fill>,
}

/// What angles of slices are counted in, and half a turn.
const UNIT: f64 = 1e15;
const HALF: i64 = 3_141_592_653_590_000;

/// The quarter of a circle a place is in, clockwise from the top.
/// Upward counts as more here and below.
fn quarter(p: Point) -> i32 {
    match (p.x, p.y) {
        (0.., 1..) => 0,
        (..=0, ..=-1) => 2,
        (1.., ..=0) => 1,
        (..=-1, 0..) => 3,
        _ => 0,
    }
}

/// Whether one place comes after another clockwise, both in one quarter.
fn onward(quarter: i32, a: Point, b: Point) -> bool {
    match quarter {
        0 => a.x <= b.x && a.y >= b.y,
        1 => a.x >= b.x && a.y >= b.y,
        2 => a.x >= b.x && a.y <= b.y,
        _ => a.x <= b.x && a.y <= b.y,
    }
}

/// `a / b`, rounded.
fn rounded(a: i64, b: i64) -> Option<i32> {
    let more = b.abs() >> 1;
    i32::try_from((if a >= 0 { a + more } else { a - more }).checked_div(b)?).ok()
}

fn square(p: Point) -> i64 {
    i64::from(p.x) * i64::from(p.x) + i64::from(p.y) * i64::from(p.y)
}

impl Slice {
    /// A place counted from the center, upward.
    fn arm(&self, p: Point) -> Point {
        point(p.x - self.center.x, self.center.y - p.y)
    }

    fn at(&self, p: Point) -> Point {
        point(self.center.x + p.x, self.center.y - p.y)
    }

    /// Whether the arc is drawn as one curve, being a quarter or less.
    fn whole(&self) -> bool {
        let [a, b] = [self.from, self.to].map(|p| self.arm(p));
        let [first, last] = [a, b].map(quarter);
        let radius = i64::from(self.radius);
        let most = radius * radius * 2 + if radius > 20 { radius / 4 } else { 0 };
        square(minus(a, b)) <= most && if first == last { onward(first, a, b) } else { (first + 1) % 4 == last }
    }

    /// How far its arc goes round, in units of which there are `UNIT` in one.
    /// GVWin reckons it in decimal numbers and rounds angles to 11 digits, so
    /// that some half circles are less than a half and others are not.
    fn sweep(&self) -> i64 {
        const DIGITS: u32 = 11;
        let rounded = |v: i64| {
            let last = 10i64.pow((v.unsigned_abs().checked_ilog10().unwrap_or(0) + 1).saturating_sub(DIGITS));
            v.signum() * ((v.abs() + last / 2) / last * last)
        };
        let radius = f64::from(self.radius.max(1));
        let [from, to] = [self.from, self.to].map(|p| self.arm(p)).map(|p| {
            let sine = (f64::from(p.x) / radius).clamp(-1.0, 1.0).asin();
            #[expect(clippy::cast_possible_truncation, reason = "no more than a quarter turn")]
            let angle = rounded(HALF / 2 - rounded((sine * UNIT).round() as i64));
            if p.y < 0 { 2 * HALF - angle } else { angle }
        });
        if from < to { from - to + 2 * HALF } else { from - to }
    }

    /// Where its arc is parted when it is printed, clockwise and with its ends:
    /// into one part below a quarter of a circle, two below its half, or four.
    pub fn parts(&self) -> Vec<Point> {
        let Slice { from, middle, to, .. } = *self;
        let sweep = self.sweep();
        if sweep < HALF / 2 {
            vec![from, to]
        } else if sweep < HALF {
            vec![from, middle, to]
        } else {
            vec![from, self.between(from, middle), middle, self.between(middle, to), to]
        }
    }

    /// Where the lines that touch the arc at its ends meet. Nothing if the
    /// arc is no more than a straight line.
    fn meeting(&self) -> Option<Point> {
        let [a, b] = [self.from, self.to].map(|p| self.arm(p));
        let zero = point(0, 0);
        let level = self.from.y == self.to.y && (self.from.x - self.to.x).abs() <= self.every();
        if a == zero || b == zero || (a.x == 0 && b.x == 0) || (a.y == 0 && b.y == 0) || a == point(-b.x, -b.y) || level {
            return None;
        }
        // The middle of the chord, halved as the page counts.
        let chord = self.arm(point((self.from.x + self.to.x) / 2, -((-self.from.y - self.to.y) / 2)));
        if self.at(chord) == self.middle {
            return Some(self.middle);
        }
        let [ax, ay, cx, cy] = [a.x, a.y, chord.x, chord.y].map(i64::from);
        let reach = square(a);
        let place = match (cx, cy) {
            (_, 0) => point(if ay == 0 { a.x } else { rounded(reach, ax)? }, 0),
            (0, _) => point(0, if ax == 0 { a.y } else { rounded(reach, ay)? }),
            _ if ax == 0 => point(rounded(cx * ay, cy)?, a.y),
            _ if ay == 0 => point(a.x, rounded(cy * ax, cx)?),
            _ => {
                let toward = cx * ax + ay * cy;
                point(rounded(cx * reach, toward)?, rounded(cy * reach, toward)?)
            }
        };
        Some(self.at(place))
    }

    /// Every how many places of the arc the filled shape has a corner.
    fn every(&self) -> i32 {
        self.radius * 628 / 7600 + 1
    }

    /// The place in the middle of the arc between two others.
    fn between(&self, from: Point, to: Point) -> Point {
        if from == to {
            return from;
        }
        let [a, b] = [from, to].map(|p| self.arm(p));
        let radius = i64::from(self.radius);
        // Across the chord if it is long, else through its middle.
        let through = if square(minus(b, a)) >= radius * radius * 2 {
            point(-(b.y - a.y), b.x - a.x)
        } else {
            self.arm(point((from.x + to.x) / 2, -((-from.y - to.y) / 2)))
        };
        let near = match (through.x, through.y) {
            (_, 0) => point(self.radius, (a.y + b.y) / 2),
            (0, _) => point((a.x + b.x) / 2, self.radius),
            (x, y) => {
                #[expect(clippy::cast_precision_loss, reason = "coordinates are far below 2^52")]
                let scale = self.radius as f64 / (square(through) as f64).sqrt();
                #[expect(clippy::cast_possible_truncation, reason = "no more than the radius")]
                let part = |v: i32| (f64::from(v) * scale).round() as i32;
                point(part(x), part(y))
            }
        };
        let [first, last, middle] = [a, b, near].map(quarter);
        let flip = match (last - first).rem_euclid(4) {
            0 if onward(first, a, b) => middle != first,
            0 => middle == first,
            1 => middle != first && middle != last,
            3 => middle == first || middle == last,
            _ => middle != (first + 1) % 4,
        };
        self.at(if flip { point(-near.x, -near.y) } else { near })
    }

    /// How sharp the curve through the arc's middle is: how far that is
    /// from the chord, against how far the meeting place is.
    fn sharpness(&self, from: Point, meeting: Point, to: Point) -> u16 {
        const LEAST: i64 = 0o3776;
        const MOST: i64 = 0o160_000;
        let chord = minus(to, from);
        let off = |p: Point| {
            let p = minus(p, from);
            i64::from(p.x) * i64::from(chord.y) - i64::from(p.y) * i64::from(chord.x)
        };
        let [meeting, middle] = [off(meeting), off(self.middle)];
        let sharpness = if meeting * middle < 0 {
            LEAST
        } else if middle.abs() < meeting.abs() {
            ratio(middle.abs(), meeting.abs()).clamp(LEAST, MOST)
        } else {
            MOST
        };
        u16::try_from(sharpness).unwrap_or(u16::MAX)
    }
}

/// Two places from left to right, or down.
fn sorted(a: Point, b: Point) -> [Point; 2] {
    if (a.x, a.y) > (b.x, b.y) { [b, a] } else { [a, b] }
}

impl Tracer<'_> {
    /// A straight side of a slice.
    fn edge(&mut self, a: Point, b: Point, line: Option<Line>, end: End) {
        let [a, b] = sorted(a, b);
        if let Some(line) = line {
            self.line(a, b, line, [end; 2]);
        }
    }

    /// The area and arc of a slice, but not its straight sides.
    fn slice(&mut self, slice: &Slice, depth: usize) {
        /// Quarters of quarters need no more.
        const DEEPEST: usize = 6;
        let Slice { center, from, middle, to, radius, line, fill } = *slice;
        const TINY: i32 = 4;
        if from == to {
            return;
        }
        if radius < TINY {
            return self.triangle([center, from, to].map(eighths), [center, from, to], line, fill);
        }
        if !slice.whole() {
            if depth < DEEPEST {
                self.slice(&Slice { middle: slice.between(from, middle), to: middle, ..*slice }, depth + 1);
                self.slice(&Slice { from: middle, middle: slice.between(middle, to), ..*slice }, depth + 1);
            }
            return;
        }
        let Some(meeting) = slice.meeting() else {
            return self.wedge(slice, from, to);
        };
        if (middle.x - meeting.x).abs() <= 1 && (middle.y - meeting.y).abs() <= 1 {
            self.wedge(slice, from, middle);
            return self.wedge(slice, middle, to);
        }
        let [start, end] = sorted(from, to);
        let sharpness = slice.sharpness(start, meeting, end);
        if let Some(fill) = fill {
            const MOST: usize = 22;
            let mut corners = vec![eighths(center), eighths(start)];
            let mut passed = 0;
            let steps = Equation::curve(minus(meeting, start), minus(end, start), sharpness).map(|e| Conic::steps(e, Finish::At { end: minus(end, start), from: start }, around([point(0, 0), minus(meeting, start), minus(end, start)]), 1));
            for at in walk(start, &steps.unwrap_or_default()).skip(1).map(eighths) {
                passed += 1;
                if passed >= slice.every() && corners.last().is_some_and(|last| last.y != at.y) {
                    passed = 0;
                    if corners.len() < MOST {
                        corners.push(at);
                    }
                }
            }
            let end = eighths(end);
            match corners.last_mut() {
                Some(last) if last.y == end.y => *last = end,
                _ => corners.push(end),
            }
            corners.truncate(MOST);
            // Here the workstation does keep the color of a gray.
            self.polygon(&corners, self.pattern(fill));
        }
        if let Some(line) = line {
            self.curve([start, meeting, end], sharpness, line, [End::Round; 2]);
        }
    }

    /// A slice too thin for an arc.
    fn wedge(&mut self, slice: &Slice, from: Point, to: Point) {
        self.triangle([slice.center, from, to].map(eighths), [slice.center, from, to], None, slice.fill);
        self.edge(from, to, slice.line, End::Square);
    }
}
