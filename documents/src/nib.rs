//! Lines and areas the way GlobalView for X draws them. A line is what a nib
//! leaves where it is led along: a small polygon whose corners lie on halves
//! of pixels, chosen so that a line is equally wide wherever it runs (Hobby's
//! nibs, in part 25 of Knuth's "Metafont: The Program"). Everything is
//! reckoned in single precision, and the digits lost by it show.
use super::pen::{self, Cap, Join, Line};

/// A place or a way in pixels, the row first: the digits lost depend on it.
pub(super) type Spot = [f32; 2];
type Path = pen::Path<Spot>;
type Step = pen::Step<Spot>;
/// The corners of an area.
pub(super) type Outline = Vec<Spot>;
/// The pixels of a row from one on, up to another.
pub(super) struct Run {
    pub y: i32,
    pub from: i32,
    pub to: i32,
}

/// Corners where almost parallel lines meet are not taken for any farther.
const FARTHEST: f32 = 1.0e6;
/// The widest nib.
const WIDEST: f32 = 4000.0;
/// The most often a curve is halved.
const HALVINGS: usize = 15;
/// How far the parabola that stands for a part of a curve may be from it.
const NEAR_LINE: f32 = 0.5;
const NEAR_AREA: f32 = 1.0;
const PIXEL: f32 = 65536.0;

fn plus(a: Spot, b: Spot) -> Spot {
    [a[0] + b[0], a[1] + b[1]]
}

fn minus(a: Spot, b: Spot) -> Spot {
    [a[0] - b[0], a[1] - b[1]]
}

fn times(a: Spot, by: f32) -> Spot {
    [a[0] * by, a[1] * by]
}

/// The nearest whole number. Halves go up.
pub(super) fn nearest(v: f32) -> f32 {
    (v + 0.5).floor()
}

fn middle(a: Spot, b: Spot) -> Spot {
    times(plus(a, b), 0.5)
}

/// Positive if b turns from a toward the second axis.
fn cross(a: Spot, b: Spot) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

fn dot(a: Spot, b: Spot) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

/// Half a way more, in the same direction.
fn beyond(from: Spot, to: Spot) -> Spot {
    plus(to, times(minus(to, from), 0.5))
}

fn apart(a: Spot, b: Spot) -> f32 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs()
}

/// A corner of half a nib as it is cut. The line to it and the line from it
/// are square to the directions (u of the corner before, v) and (u, v of the
/// corner after).
struct Corner {
    x: i32,
    y: i32,
    u: i32,
    v: i32,
    /// How far out the line from here lies, times the length of its direction.
    reach: i32,
    /// How many steps long the line to here is.
    length: i32,
}

/// What a line is drawn with.
struct Nib(Vec<Spot>);

impl Nib {
    /// A round one of this many pixels.
    fn round(width: f32) -> Nib {
        let width = width.clamp(0.0, WIDEST);
        let whole = ((width + 0.5).floor() as i32).max(1);
        // Begins as a square and has its corners cut off as long as the
        // circle lies further in.
        let mut half = vec![
            Corner { x: 0, y: -whole, u: 0, v: 0, reach: whole, length: 0 },
            Corner { x: whole, y: -whole, u: 1, v: -1, reach: whole, length: whole },
            Corner { x: whole, y: whole, u: 0, v: 0, reach: whole, length: 2 * whole },
            Corner { x: 0, y: whole, u: 0, v: 1, reach: 0, length: whole },
        ];
        let mut at = 0;
        while Self::tidy(&mut half, &mut at) {
            let [before, here, after] = [0, 1, 2].map(|i| &half[at + i]);
            let (u, v) = (before.u + here.u, here.v + after.v);
            let [a, b] = [width * u as f32, width * v as f32];
            let out = ((a * a + b * b).sqrt().max(u as f32).max(v as f32) + 0.5).floor() as i32;
            let cut = (before.reach + here.reach - out).min(after.length);
            if cut <= 0 {
                at += 1;
                continue;
            }
            let steps = cut.min(here.length);
            let reach = before.reach + here.reach - steps;
            let moved = (here.x - steps * after.v, here.y + steps * here.u);
            let new = Corner { x: here.x + steps * here.v, y: here.y - steps * before.u, u, v: here.v, reach, length: here.length - steps };
            let here = if new.length == 0 {
                (half[at].u, half[at].reach) = (u, reach);
                at + 1
            } else {
                half.insert(at + 1, new);
                at + 2
            };
            (half[here].x, half[here].y) = moved;
            half[here].v = v;
            half[here].length = steps;
            half[here + 1].length -= steps;
        }
        // The last line of this half goes on in the first one of the other.
        if at + 1 < half.len() && half[0].u == 0 {
            half.remove(0);
        }
        half.pop();
        let corners = half.iter().map(|c| [c.x as f32 / 2.0, c.y as f32 / 2.0]);
        Nib(corners.clone().chain(corners.map(|[x, y]| [-x, -y])).collect())
    }

    /// Leaves out lines without a length after a corner. Whether two more
    /// corners follow it then.
    fn tidy(half: &mut Vec<Corner>, at: &mut usize) -> bool {
        loop {
            if half.get(*at + 1).is_some_and(|c| c.length == 0) {
                let gone = half.remove(*at + 1);
                (half[*at].u, half[*at].reach) = (gone.u, gone.reach);
            } else if half.get(*at + 2).is_some_and(|c| c.length == 0) {
                half.remove(*at + 1);
                *at += 1;
            } else {
                return *at + 2 < half.len();
            }
        }
    }

    fn next(&self, at: usize) -> usize {
        (at + 1) % self.0.len()
    }

    fn before(&self, at: usize) -> usize {
        at.checked_sub(1).unwrap_or(self.0.len() - 1)
    }

    /// The corner that is farthest in a direction.
    fn farthest(&self, way: Spot, from: usize) -> usize {
        let further = |to: usize, at: usize| dot(way, minus(self.0[to], self.0[at])) > 0.0;
        let mut at = from;
        for _ in 0..self.0.len() {
            if !further(self.before(at), at) {
                break;
            }
            at = self.before(at);
        }
        for _ in 0..self.0.len() {
            if !further(self.next(at), at) {
                break;
            }
            at = self.next(at);
        }
        at
    }
}

/// Where the nib is, where it goes, and its outermost corners on both sides.
#[derive(Clone, Copy)]
struct State {
    at: Spot,
    way: Spot,
    left: usize,
    right: usize,
}

impl State {
    fn back(self) -> State {
        State { at: self.at, way: times(self.way, -1.0), left: self.right, right: self.left }
    }
}

/// A line as it is drawn: an outline for each of its parts.
struct Stroke<'a> {
    nib: &'a Nib,
    cap: Cap,
    join: Join,
    closed: bool,
    first: Option<State>,
    last: Option<State>,
    at: Spot,
    /// Inside of a curve the parts are joined by the nib itself.
    curve: bool,
    outlines: Vec<Outline>,
}

/// The outlines of what a round nib leaves along a path.
pub(super) fn stroke(path: &Path, line: Line<'_>) -> Vec<Outline> {
    let nib = Nib::round(line.width);
    if let Some(pieces) = dashes(path, line) {
        return pieces.iter().flat_map(|piece| along(piece, &nib, line)).collect();
    }
    match path.steps[..] {
        [Step::Line(end)] if !path.closed => vec![straight([path.start, end], line)],
        _ => along(path, &nib, line),
    }
}

/// The dashes of a line that has any, as paths of their own.
pub(super) fn dashes(path: &Path, line: Line<'_>) -> Option<Vec<Path>> {
    (line.dashes.iter().sum::<f32>() > 0.0).then(|| Dasher::pieces(path, line.dashes))
}

fn along(path: &Path, nib: &Nib, Line { cap, join, .. }: Line<'_>) -> Vec<Outline> {
    let mut stroke = Stroke { nib, cap, join, closed: path.closed, first: None, last: None, at: path.start, curve: false, outlines: Vec::new() };
    for step in &path.steps {
        match *step {
            Step::Line(end) => stroke.line(end),
            Step::Conic(control, end, sharpness) => stroke.conic(control, end, sharpness, HALVINGS),
            Step::Bezier(b, c, d) => stroke.bezier([b, c, d], None, HALVINGS),
        }
        stroke.curve = false;
    }
    stroke.finish(path.start);
    stroke.outlines
}

/// A turn, as the numbers it multiplies places by.
struct Matrix {
    a: f32,
    b: f32,
    d: f32,
    e: f32,
}

impl Matrix {
    fn inverse(&self) -> Matrix {
        let size = self.a * self.e - self.d * self.b;
        Matrix { a: self.e / size, b: -self.b / size, d: -self.d / size, e: self.a / size }
    }

    fn of(&self, [x, y]: Spot) -> Spot {
        [x * self.a + y * self.b, x * self.d + y * self.e]
    }
}

/// The outline of a line from one place to another. Unlike one that is part
/// of a path it is a rectangle, and an upright one covers whole pixels.
fn straight([from, to]: [Spot; 2], line: Line<'_>) -> Outline {
    let nib = Nib::round(line.width);
    let way = minus(to, from);
    if line.cap == Cap::Round {
        let half = nib.0.len() / 2;
        let left = nib.farthest([-way[1], way[0]], 0);
        let right = nib.farthest([way[1], -way[0]], (left + half) % nib.0.len());
        let around = |at: Spot, from: usize, to: usize| {
            let count = (to + nib.0.len() - from) % nib.0.len();
            let nib = &nib;
            (0..=count).map(move |i| plus(at, nib.0[(from + i) % nib.0.len()]))
        };
        return around(from, left, right).chain(around(to, right, left)).collect();
    }
    let sum = way[0].abs() + way[1].abs();
    if sum == 0.0 {
        return Vec::new();
    }
    let far = |sides: &dyn Fn(Spot) -> Spot| {
        nib.0.iter().map(|&corner| sides(corner)).fold([[f32::MAX; 2], [f32::MIN; 2]], |[low, high], side| [[0, 1].map(|i| low[i].min(side[i])), [0, 1].map(|i| high[i].max(side[i]))])
    };
    if way.contains(&0.0) {
        let [_, reach] = far(&|corner| corner);
        let reach = [0, 1].map(|i| if line.cap == Cap::Square || way[i] == 0.0 { reach[i] } else { 0.0 });
        let [top, left] = [0, 1].map(|i| nearest(from[i].min(to[i]) - reach[i]));
        let [bottom, right] = [0, 1].map(|i| nearest(from[i].max(to[i]) + reach[i]));
        return vec![[top, left], [bottom, left], [bottom, right], [top, right]];
    }
    let [a, d] = way.map(|side| side / sum);
    let there = Matrix { a, b: -d, d, e: a };
    let back = there.inverse();
    let [mut low, mut high] = far(&|corner| back.of(corner));
    if line.cap == Cap::Flat {
        (low[0], high[0]) = (0.0, 0.0);
    }
    // Turned around twice it has lost digits, which decide a pixel here and there.
    let there = back.inverse();
    vec![plus(from, there.of([low[0], high[1]])), plus(from, there.of([low[0], low[1]])), plus(to, there.of([high[0], low[1]])), plus(to, there.of([high[0], high[1]]))]
}

impl Stroke<'_> {
    fn corner(&self, at: Spot, corner: usize) -> Spot {
        plus(at, self.nib.0[corner])
    }

    /// Around the nib from one corner to another.
    fn around(&self, at: Spot, mut from: usize, to: usize, out: &mut Outline) {
        while from != to {
            from = self.nib.next(from);
            out.push(self.corner(at, from));
        }
    }

    /// Lets the sides of two ways go on until they meet.
    fn meet(&self, at: Spot, ways: [Spot; 2], corners: [usize; 2], out: &mut Outline) {
        const LEAST: f32 = 1.0 / 1_048_576.0;
        let [from, to] = corners.map(|c| self.nib.0[c]);
        let along = cross(minus(to, from), ways[1]) / cross(ways[0], ways[1]).max(LEAST);
        out.push(plus(at, plus(from, times(ways[0], along))));
        out.push(plus(at, to));
    }

    /// From the end of one line to the beginning of the next.
    fn joint(&self, at: Spot, ways: [Spot; 2], corners: [usize; 2], out: &mut Outline) {
        match self.join {
            _ if self.curve => self.around(at, corners[0], corners[1], out),
            Join::Corner => self.meet(at, ways, corners, out),
            Join::Cut => {
                let [a, b] = [0, 1].map(|i| self.beam(ways[i], corners[i]));
                let [from, to] = corners.map(|c| self.nib.0[c]);
                let none = [0.0; 2];
                for way in [a, minus(none, a), minus(none, from), none, b, to, minus(none, to), minus(none, b), none, a, b, none, to] {
                    out.push(plus(at, way));
                }
            }
        }
    }

    /// How far a line reaches to its side, square to its direction.
    fn beam(&self, way: Spot, corner: usize) -> Spot {
        let side = [-way[1], way[0]];
        times(side, cross(self.nib.0[corner], way) / cross(side, way))
    }

    fn end(&self, at: Spot, way: Spot, [from, to]: [usize; 2], out: &mut Outline) {
        match self.cap {
            Cap::Round => self.around(at, from, to, out),
            _ if way == [0.0; 2] => out.push(self.corner(at, to)),
            Cap::Flat => {
                let side = self.beam(way, from);
                out.extend([plus(at, side), minus(at, side), self.corner(at, to)]);
            }
            Cap::Square => {
                let half = self.nib.farthest(way, from);
                let side = [-way[1], way[0]];
                let side = if cross(side, way) > 0.0 { times(side, -1.0) } else { side };
                self.meet(at, [way, side], [from, half], out);
                self.meet(at, [side, times(way, -1.0)], [half, to], out);
            }
        }
    }

    fn line(&mut self, to: Spot) {
        if to != self.at {
            self.part(to, to);
        }
    }

    /// A straight line, or a parabola by its control point.
    fn part(&mut self, control: Spot, to: Spot) {
        let from = self.at;
        let straight = control == to || control == from;
        let way = minus(if straight { to } else { control }, from);
        let out = if straight { way } else { minus(to, control) };
        if straight && from == to {
            return;
        }
        let guess = self.last.map_or([0, self.nib.0.len() / 2], |last| [last.left, last.right]);
        let left = self.nib.farthest([-way[1], way[0]], guess[0]);
        let right = self.nib.farthest([way[1], -way[0]], guess[1]);
        let [new_left, new_right] = if straight { [left, right] } else { [self.nib.farthest([-out[1], out[0]], left), self.nib.farthest([out[1], -out[0]], right)] };
        let mut outline = Vec::new();
        let turns = self.last.is_some_and(|last| cross(last.way, way) > 0.0);
        match self.last {
            Some(last) if turns => {
                outline.push(self.corner(from, last.right));
                if last.right != right {
                    self.joint(from, [last.way, way], [last.right, right], &mut outline);
                }
            }
            Some(_) => outline.extend([from, self.corner(from, right)]),
            None => outline.push(self.corner(from, right)),
        }
        if straight {
            outline.push(self.corner(to, new_right));
        } else {
            self.beside([from, control, to], right, new_right, &mut outline);
        }
        outline.push(self.corner(to, new_left));
        if straight {
            outline.push(self.corner(from, left));
        } else {
            self.beside([to, control, from], new_left, left, &mut outline);
        }
        match self.last {
            Some(_) if turns => outline.push(from),
            Some(last) => self.joint(from, [times(way, -1.0), times(last.way, -1.0)], [left, last.left], &mut outline),
            None if self.closed => self.first = Some(State { at: from, way, left, right }),
            None => self.end(from, times(way, -1.0), [left, right], &mut outline),
        }
        self.outlines.push(outline);
        self.last = Some(State { at: to, way: out, left: new_left, right: new_right });
        self.at = to;
    }

    /// One side of a parabola. Where the nib's outermost corner changes, a
    /// side of the nib comes between.
    fn beside(&self, [a, b, c]: [Spot; 3], mut corner: usize, last: usize, out: &mut Outline) {
        let (begin, end) = (minus(b, a), minus(c, b));
        let right = cross(begin, end) < 0.0;
        let mut rest = [a, b, c];
        let mut done = 0.0;
        let aside = |spot: Spot, corner: usize| plus(spot, self.nib.0[corner]);
        for _ in 0..self.nib.0.len() {
            if corner == last {
                break;
            }
            let next = if right { self.nib.before(corner) } else { self.nib.next(corner) };
            let side = minus(self.nib.0[next], self.nib.0[corner]);
            let (x, y) = (cross(begin, side), cross(end, side));
            let at = if x == y { 1.0 } else { x / (x - y) };
            let at = if at < done || at > 1.0 { 1.0 } else { at };
            let part = if done == 1.0 { 1.0 } else { (at - done) / (1.0 - done) };
            let between = |a: Spot, b: Spot| plus(times(a, 1.0 - part), times(b, part));
            let (p, q) = (between(rest[0], rest[1]), between(rest[1], rest[2]));
            let cut = between(p, q);
            parabola(aside(rest[0], corner), aside(p, corner), aside(cut, corner), out);
            out.push(aside(cut, next));
            rest = [cut, q, rest[2]];
            corner = next;
            done = at;
        }
        if rest[0] != rest[1] || rest[1] != rest[2] {
            let [a, b, c] = rest.map(|spot| aside(spot, corner));
            parabola(a, b, c, out);
        }
    }

    fn conic(&mut self, control: Spot, to: Spot, sharpness: f32, halvings: usize) {
        match Conic::new(self.at, control, to, sharpness, NEAR_LINE, halvings) {
            Conic::Corner => {
                self.line(control);
                self.line(to);
            }
            Conic::Straight => self.line(to),
            Conic::Parabola => {
                self.part(control, to);
                self.curve = true;
            }
            Conic::Halves { first, middle, second, sharpness } => {
                self.conic(first, middle, sharpness, halvings - 1);
                self.conic(second, to, sharpness, halvings - 1);
            }
        }
    }

    /// A Bezier curve, which is halved at least once. Its parts become
    /// parabolas by the control point of the end of the whole curve that is
    /// nearer.
    fn bezier(&mut self, [b, c, d]: [Spot; 3], half: Option<bool>, halvings: usize) {
        let a = self.at;
        let ends = [beyond(a, b), beyond(d, c)];
        let far = apart(ends[0], ends[1]);
        let near = if half.is_some() { far < NEAR_LINE } else { far == 0.0 };
        if near || halvings == 0 {
            self.part(if half.unwrap_or(true) { ends[0] } else { ends[1] }, d);
            self.curve = true;
            return;
        }
        let (first, second) = halves([a, b, c, d]);
        self.bezier([first[1], first[2], first[3]], Some(half.unwrap_or(true)), halvings - 1);
        self.bezier([second[1], second[2], second[3]], Some(half.unwrap_or(false)), halvings - 1);
    }

    fn finish(&mut self, start: Spot) {
        if self.closed && self.last.is_some() {
            self.line(start);
        }
        let mut outline = Vec::new();
        match (self.last, self.first) {
            (Some(last), Some(first)) => {
                let turn = cross(last.way, first.way);
                if turn == 0.0 {
                    outline.extend((0..self.nib.0.len()).map(|corner| self.corner(last.at, corner)));
                } else {
                    let [from, to] = if turn > 0.0 { [last, first] } else { [first.back(), last.back()] };
                    outline.push(self.corner(last.at, from.right));
                    self.joint(from.at, [from.way, to.way], [from.right, to.right], &mut outline);
                    outline.push(self.corner(last.at, from.left));
                }
            }
            (Some(last), None) => {
                outline.push(self.corner(last.at, last.right));
                self.end(last.at, last.way, [last.right, last.left], &mut outline);
            }
            (None, _) => {
                let half = self.nib.0.len() / 2;
                outline.push(self.corner(start, half));
                self.end(start, [0.0; 2], [half, 0], &mut outline);
                self.end(start, [0.0; 2], [0, half], &mut outline);
            }
        }
        self.outlines.push(outline);
    }
}

/// What stands for a part of a conic section.
enum Conic {
    Corner,
    Straight,
    Parabola,
    Halves { first: Spot, middle: Spot, second: Spot, sharpness: f32 },
}

impl Conic {
    fn new(from: Spot, control: Spot, to: Spot, sharpness: f32, near: f32, halvings: usize) -> Conic {
        if sharpness > 0.9999 {
            return Conic::Corner;
        }
        if sharpness <= 0.0 {
            return Conic::Straight;
        }
        let half = middle(from, to);
        let up = minus(control, half);
        if (up[0].abs() + up[1].abs()) * (sharpness - 0.5).abs() < near || halvings == 0 {
            return Conic::Parabola;
        }
        Conic::Halves {
            first: plus(times(minus(control, from), sharpness), from),
            middle: plus(times(up, sharpness), half),
            second: plus(times(minus(control, to), sharpness), to),
            sharpness: 1.0 / (1.0 + (2.0 * (1.0 - sharpness)).sqrt()),
        }
    }
}

fn halves([a, b, c, d]: [Spot; 4]) -> ([Spot; 4], [Spot; 4]) {
    let [ab, bc, cd] = [middle(a, b), middle(b, c), middle(c, d)];
    let [abc, bcd] = [middle(ab, bc), middle(bc, cd)];
    let at = middle(abc, bcd);
    ([a, ab, abc, at], [at, bcd, cd, d])
}

/// Two lines for each part of a parabola, as many parts as its bend asks for.
fn parabola(a: Spot, b: Spot, c: Spot, out: &mut Outline) {
    const FLAT: f32 = 0.5;
    const BENT: f32 = 50.0;
    let (back, on) = (minus(a, b), minus(c, b));
    let mut bend = cross(back, on).abs();
    let mut parts = usize::from(bend > FLAT);
    while bend > BENT && parts < 16 {
        bend *= 0.125;
        parts += 1;
    }
    if parts < 4 && back[0] * on[0] + back[1] * on[1] > 0.0 {
        parts = 4;
    }
    cut(a, b, c, parts, out);
}

fn cut(a: Spot, b: Spot, c: Spot, parts: usize, out: &mut Outline) {
    const ENDS: f32 = 0.176_776_69;
    const CONTROL: f32 = 0.646_446_6;
    match parts {
        0 => out.push(c),
        1 => out.extend([plus(times(plus(a, c), ENDS), times(b, CONTROL)), c]),
        _ => {
            let (ab, bc) = (middle(a, b), middle(b, c));
            let at = middle(ab, bc);
            cut(a, ab, at, parts - 1, out);
            cut(at, bc, c, parts - 1, out);
        }
    }
}

/// The outline of an area.
pub(super) fn area(path: &Path) -> Outline {
    let mut out = vec![path.start];
    for step in &path.steps {
        let from = out[out.len() - 1];
        match *step {
            Step::Line(end) => out.push(end),
            Step::Conic(control, end, sharpness) => conic([from, control, end], sharpness, HALVINGS, &mut out),
            Step::Bezier(a, b, end) => bezier([from, a, b, end], HALVINGS, &mut out),
        }
    }
    out
}

fn conic([a, b, c]: [Spot; 3], sharpness: f32, halvings: usize, out: &mut Outline) {
    match Conic::new(a, b, c, sharpness, NEAR_AREA, halvings) {
        Conic::Corner => out.extend([b, c]),
        Conic::Straight => out.push(c),
        Conic::Parabola => parabola(a, b, c, out),
        Conic::Halves { first, middle, second, sharpness } => {
            conic([a, first, middle], sharpness, halvings - 1, out);
            conic([middle, second, c], sharpness, halvings - 1, out);
        }
    }
}

fn bezier(curve: [Spot; 4], halvings: usize, out: &mut Outline) {
    let [a, b, c, d] = curve;
    let ends = [beyond(a, b), beyond(d, c)];
    if apart(ends[0], ends[1]) < NEAR_AREA || halvings == 0 {
        return parabola(a, middle(ends[0], ends[1]), d, out);
    }
    let (first, second) = halves(curve);
    bezier(first, halvings - 1, out);
    bezier(second, halvings - 1, out);
}

/// The pixels whose middle outlines go around, in the rows from one on up to
/// another.
pub(super) fn runs(outlines: &[Outline], rows: std::ops::Range<i32>) -> Vec<Run> {
    let mut crossings = Vec::new();
    for outline in outlines {
        for (i, &a) in outline.iter().enumerate() {
            let [a, b] = [a, outline[(i + 1) % outline.len()]].map(|corner| corner.map(|v| v.clamp(-FARTHEST, FARTHEST)));
            let ([y, x], [low, end], winds) = if a[0] <= b[0] { (a, b, 1) } else { (b, a, -1) };
            let (top, bottom) = (nearest(y), nearest(low));
            if top == bottom {
                continue;
            }
            let slope = (end - x) / (low - y);
            let step = if bottom - top > 1.0 { nearest(slope * PIXEL) as i64 } else { 0 };
            let first = nearest((x + (top + 0.5 - y) * slope + 0.5) * PIXEL) as i64;
            for y in (top as i32).max(rows.start)..(bottom as i32).min(rows.end) {
                crossings.push((y, (first + i64::from(y - top as i32) * step) >> 16, winds));
            }
        }
    }
    crossings.sort_unstable_by_key(|&(y, x, _)| (y, x));
    let mut runs = Vec::new();
    let (mut winding, mut from) = (0, 0);
    for (y, x, winds) in crossings {
        if winding == 0 {
            from = x;
        }
        winding += winds;
        if winding == 0 && x > from {
            runs.push(Run { y, from: from as i32, to: x as i32 });
        }
    }
    runs
}

/// Goes along a path and leaves its dashes.
struct Dasher<'a> {
    lengths: &'a [f32],
    index: usize,
    /// What is left of the dash or gap.
    left: f32,
    used: f32,
    on: bool,
    at: Spot,
    /// The first dash of a closed path. It is drawn again at the end, on from
    /// where the path closes.
    first: First,
    pieces: Vec<Path>,
}

enum First {
    None,
    Begun(Spot),
    Kept(Spot, Step),
}

/// Where a dash begins or ends, by how far along it is.
#[derive(Clone, Copy)]
enum Turn {
    Begin(f32),
    End(f32),
}

impl Dasher<'_> {
    /// The dashes of a path as paths of their own.
    fn pieces(path: &Path, lengths: &[f32]) -> Vec<Path> {
        let first = if path.closed { First::Begun(path.start) } else { First::None };
        let mut dasher = Dasher { lengths, index: 0, left: lengths[0], used: 0.0, on: true, at: path.start, first, pieces: Vec::new() };
        dasher.begin(path.start);
        for step in &path.steps {
            match *step {
                Step::Line(to) => dasher.line(to),
                Step::Conic(control, to, sharpness) => dasher.conic(control, to, sharpness, HALVINGS),
                Step::Bezier(b, c, d) => dasher.bezier([dasher.at, b, c, d]),
            }
        }
        if path.closed {
            let (start, step) = match std::mem::replace(&mut dasher.first, First::None) {
                First::Kept(start, step) => (start, step),
                First::Begun(start) => (start, Step::Line(start)),
                First::None => (path.start, Step::Line(path.start)),
            };
            dasher.line(path.start);
            if !dasher.on || dasher.at != start {
                dasher.begin(start);
            }
            dasher.add(step);
        }
        dasher.pieces
    }

    /// Goes on so far.
    fn go(&mut self, to: f32, mut turn: impl FnMut(&mut Self, Turn)) {
        const MOST: usize = 10_000;
        while self.used < to && self.pieces.len() < MOST {
            if self.left > 0.0 {
                let end = self.used + self.left;
                (self.used, self.left) = if end <= to { (end, 0.0) } else { (to, end - to) };
            } else {
                let used = self.used;
                if self.on {
                    turn(self, Turn::End(used));
                }
                self.index = (self.index + 1) % self.lengths.len();
                self.left = self.lengths[self.index];
                self.on = !self.on;
                if self.on {
                    turn(self, Turn::Begin(used));
                }
            }
        }
    }

    fn begin(&mut self, start: Spot) {
        self.pieces.push(Path { start, steps: Vec::new(), closed: false });
    }

    fn add(&mut self, step: Step) {
        if let Some(piece) = self.pieces.last_mut() {
            piece.steps.push(step);
        }
    }

    fn line(&mut self, to: Spot) {
        let from = self.at;
        let way = minus(to, from);
        let length = root(dot(way, way));
        let begun = self.used;
        let spot = |used: f32| plus(from, times(way, (used - begun) / length));
        self.go(begun + length, |dasher, turn| match turn {
            Turn::Begin(used) => {
                dasher.begin(spot(used));
                if let First::Begun(start) = &mut dasher.first {
                    *start = spot(used);
                }
            }
            Turn::End(used) => {
                let step = Step::Line(spot(used));
                if let First::Begun(start) = dasher.first {
                    dasher.first = First::Kept(start, step);
                } else {
                    dasher.add(step);
                }
            }
        });
        if self.on {
            self.add(Step::Line(to));
        }
        self.at = to;
    }

    fn conic(&mut self, control: Spot, to: Spot, sharpness: f32, halvings: usize) {
        const NEAR: f32 = 0.02;
        const PART: f32 = 1.333_333;
        let from = self.at;
        let toward = |a: Spot, part: f32| plus(a, times(minus(control, a), part));
        if (sharpness - 0.5).abs() <= NEAR || halvings == 0 {
            return self.bezier([from, toward(from, PART * sharpness), toward(to, PART * sharpness), to]);
        }
        let next = (1.0 / (1.0 + root(2.0 * (1.0 - sharpness)))).min(0.99999);
        self.conic(toward(from, sharpness), toward(middle(from, to), sharpness), next, halvings - 1);
        self.conic(toward(to, sharpness), to, next, halvings - 1);
    }

    fn bezier(&mut self, curve: [Spot; 4]) {
        let [scale, _] = speed(curve);
        if scale > 0.0 {
            self.smooth(curve, scale, HALVINGS);
        }
        self.at = curve[3];
    }

    /// Halves a curve until each part goes on evenly.
    fn smooth(&mut self, curve: [Spot; 4], scale: f32, halvings: usize) {
        const EVEN: f32 = 1024.0;
        let [length, uneven] = speed(curve);
        if uneven * EVEN > scale && halvings > 0 {
            let (first, second) = halves(curve);
            self.smooth(first, scale, halvings - 1);
            return self.smooth(second, scale, halvings - 1);
        }
        let begun = self.used;
        let (mut from, mut moves) = (0.0, false);
        let end = |dasher: &mut Self, from: f32, moves: &mut bool| {
            let [a, b, c, d] = part(curve, from, (dasher.used - begun) / length);
            if let First::Begun(_) = dasher.first {
                dasher.first = First::Kept(a, Step::Bezier(b, c, d));
                return;
            }
            if std::mem::take(moves) {
                dasher.begin(a);
            }
            dasher.add(Step::Bezier(b, c, d));
        };
        self.go(begun + length, |dasher, turn| match turn {
            Turn::Begin(used) => (from, moves) = ((used - begun) / length, true),
            Turn::End(_) => end(dasher, from, &mut moves),
        });
        if self.on {
            end(self, from, &mut moves);
        }
    }
}

/// The square root as GlobalView for X works it out: a first guess by the number's
/// highest bits, made better twice. It is off in the last places, and long dashed
/// lines show it.
pub(super) fn root(x: f32) -> f32 {
    const GUESSES: [u32; 32] = [
        0x3f37_c320, 0x3f3d_41c0, 0x3f42_9860, 0x3f47_ca60, 0x3f4c_da80, 0x3f51_cc00, 0x3f56_9f40, 0x3f5b_5800,
        0x3f5f_f700, 0x3f64_7e40, 0x3f68_eec0, 0x3f6d_4a00, 0x3f71_9100, 0x3f75_c540, 0x3f79_e700, 0x3f7d_f7c0,
        0x3f81_f0a0, 0x3f85_d320, 0x3f89_9960, 0x3f8d_4600, 0x3f90_da80, 0x3f94_5900, 0x3f97_c2c0, 0x3f9b_1980,
        0x3f9e_5e20, 0x3fa1_91a0, 0x3fa4_b540, 0x3fa7_ca00, 0x3faa_d040, 0x3fad_c900, 0x3fb0_b580, 0x3fb3_9540,
    ];
    if x < f32::MIN_POSITIVE {
        return 0.0;
    }
    let bits = x.to_bits();
    // Half the exponent goes on top of the guess for the rest.
    let guess = f32::from_bits(GUESSES[(bits >> 19 & 31) as usize] + (bits >> 24 << 23) - (63 << 23));
    let better = (x / guess + guess) / 2.0;
    (x / better + better) / 2.0
}

/// How long a curve is, about, and how unevenly it goes on.
fn speed([a, b, c, d]: [Spot; 4]) -> [f32; 2] {
    const PLACES: u8 = 6;
    let [ab, bc, cd] = [minus(b, a), minus(c, b), minus(d, c)];
    let (mut least, mut most) = (f32::MAX, 0.0_f32);
    for i in 0..=PLACES {
        let t = f32::from(i) / f32::from(PLACES);
        let between = |a: Spot, b: Spot| plus(times(a, t), times(b, 1.0 - t));
        let way = between(between(ab, bc), between(bc, cd));
        let square = dot(way, way);
        (least, most) = (least.min(square), most.max(square));
    }
    let (least, most) = (root(least), root(most));
    [(most + least) * 1.5, (most - least) * 1.5]
}

fn part(mut curve: [Spot; 4], mut from: f32, to: f32) -> [Spot; 4] {
    if to != 1.0 {
        curve = parted(curve, to).0;
        if to != 0.0 {
            from /= to;
        }
    }
    if from != 0.0 { parted(curve, from).1 } else { curve }
}

fn parted([a, b, c, d]: [Spot; 4], at: f32) -> ([Spot; 4], [Spot; 4]) {
    let between = |a: Spot, b: Spot| plus(times(a, 1.0 - at), times(b, at));
    let [ab, bc, cd] = [between(a, b), between(b, c), between(c, d)];
    let [abc, bcd] = [between(ab, bc), between(bc, cd)];
    let middle = between(abc, bcd);
    ([a, ab, abc, middle], [middle, bcd, cd, d])
}
