//! Lines, curves and filled outlines the way the workstation's imager draws
//! them: places are kept to 1/65536 of a pixel, curves become short lines,
//! and what is filled is every pixel whose middle is inside.
use super::draw::{Paint, Picture, Turning};
use super::stroke::Area;
use super::text::Form;

pub(super) mod broad;

/// A pixel.
const ONE: i64 = 1 << 16;
/// No drawing on a page reaches farther than this many pixels.
const FARTHEST: f32 = 30_000.0;
/// What lies further from its frame is not drawn at all.
const FARTHEST_SHOWN: i64 = 28_000;
/// How far a line may stay away from the curve it stands for.
const CLOSE: i64 = 5 * ONE;
/// The most often a curve is halved.
const HALVINGS: usize = 12;
/// The most dashes in one line.
const DASHES: usize = 20_000;

/// A place, or the way from one to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Spot {
    x: i64,
    y: i64,
}

pub(super) fn fixed(v: f32) -> i64 {
    (f64::from(v.clamp(-FARTHEST, FARTHEST)) * ONE as f64) as i64
}

fn times(a: i64, b: i64) -> i64 {
    a * b / ONE
}

/// A quotient. The workstation divides words of 32 bits: it moves a large
/// number up as far as it goes, and gives up digits of the other instead.
fn ratio(a: i64, b: i64) -> i64 {
    let up = (a.unsigned_abs() as u32).leading_zeros().min(16);
    let quotient = (a.abs() << up).checked_div(b.abs() >> (16 - up)).unwrap_or(0);
    if (a < 0) == (b < 0) { quotient } else { -quotient }
}

/// The length of a way. Only the first 14 digits of its sides count.
fn length(way: Spot) -> i64 {
    let zeros = |v: i64| (v.unsigned_abs() as u32).leading_zeros();
    let down = 18u32.saturating_sub(zeros(way.x).min(zeros(way.y)));
    let [x, y] = [way.x.abs() >> down, way.y.abs() >> down];
    root(x * x + y * y) << down
}

/// A square root, found the way the workstation does.
fn root(v: i64) -> i64 {
    if v <= 3 {
        return v.min(1);
    }
    let mut root = v >> ((32 - (v as u32).leading_zeros()) / 2);
    for _ in 0..11 {
        let next = (root + v / root) >> 1;
        if next == root {
            break;
        }
        root = next;
    }
    root
}

/// The square root of a number with 16 digits behind the point. One of 1 or
/// more loses the last digits: the workstation has no room for them.
fn fixed_root(v: i64) -> i64 {
    let whole = (v >> 16) as u16;
    let lost = if whole == 0 { 0 } else { 8 - whole.leading_zeros() / 2 };
    root(v << (16 - 2 * lost)) << lost
}

/// A solid line up to this width is one pixel wide.
const THIN: i64 = ONE + ONE / 4;

/// A line narrower than this is as wide as it is along the rows or the columns.
const SQUARED: i64 = 4 * ONE;

/// What the imager has for the sharpness of a quarter of a circle.
const QUARTER: f32 = 27146.0 / ONE as f32;

/// The width a line is drawn with. A narrow one is a whole number of pixels wide.
fn whole(width: i64) -> i64 {
    const NARROW: i64 = 3 * ONE;
    if width < NARROW { (i64::from(round(width)) * ONE).max(ONE) } else { width }
}

/// Where a small picture is dark. It is as wide as it is high.
fn dark((left, top): (i32, i32), rows: &[u16]) -> impl Iterator<Item = (i32, i32)> + '_ {
    (top..).zip(rows).flat_map(move |(y, row)| (0..16).take(rows.len()).filter(move |x| row >> (15 - x) & 1 != 0).map(move |x| (left + x, y)))
}

/// The pixels from one on that are whole steps away from a place.
fn evenly(place: f32, step: f32, from: i32, len: i32) -> impl Iterator<Item = i32> {
    let place = place.clamp(-FARTHEST, FARTHEST);
    let first = ((from as f32 - place) / step).ceil() as i32;
    (first..).map(move |n| (place + n as f32 * step).floor() as i32).take_while(move |&at| at < from + len)
}

/// The nearest whole pixel.
fn round(v: i64) -> i32 {
    ((v + ONE / 2) >> 16) as i32
}

fn middle(a: Spot, b: Spot) -> Spot {
    Spot { x: a.x / 2 + b.x / 2, y: a.y / 2 + b.y / 2 }
}

/// How far apart two places are, across and down together.
fn apart(a: Spot, b: Spot) -> i64 {
    (a.x - b.x).abs() + (a.y - b.y).abs()
}

impl Spot {
    pub fn new(x: f32, y: f32) -> Spot {
        Spot { x: fixed(x), y: fixed(y) }
    }

    /// In 65536ths of the unit.
    pub fn parts(self) -> [i64; 2] {
        [self.x, self.y]
    }

    pub fn plus(self, way: Spot) -> Spot {
        Spot { x: self.x + way.x, y: self.y + way.y }
    }

    pub fn minus(self, way: Spot) -> Spot {
        Spot { x: self.x - way.x, y: self.y - way.y }
    }

    /// The same direction, a pixel long.
    pub fn unit(self) -> Spot {
        // One without a length goes down.
        if self.x == 0 {
            return Spot { x: 0, y: if self.y < 0 { -ONE } else { ONE } };
        }
        if self.y == 0 {
            return Spot { x: self.x.signum() * ONE, y: 0 };
        }
        let len = length(self);
        Spot { x: ratio(self.x, len), y: ratio(self.y, len) }
    }

    fn scaled(self, by: i64) -> Spot {
        Spot { x: times(self.x, by), y: times(self.y, by) }
    }

    fn across(self) -> Spot {
        Spot { x: -self.y, y: self.x }
    }
}

/// A part of an outline, from where the part before it ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Step<S = Spot> {
    Line(S),
    /// A conic section by its control point, its end and its sharpness.
    Conic(S, S, f32),
    Bezier(S, S, S),
}

/// Where a line or the edge of an area goes, in places of an imager's kind.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Path<S = Spot> {
    pub start: S,
    pub steps: Vec<Step<S>>,
    pub closed: bool,
}

/// How a line ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Cap {
    /// Half its width past its end.
    Square,
    Flat,
    Round,
}

/// What lines do where they meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Join {
    /// Their outer sides go on until they meet.
    Corner,
    /// A straight line goes from the end of one to that of the other.
    Cut,
}

/// How a line of some width is drawn.
#[derive(Debug, Clone, Copy)]
pub(super) struct Line<'a> {
    pub width: f32,
    pub cap: Cap,
    pub join: Join,
    /// The lengths of its dashes, each followed by its gap.
    pub dashes: &'a [f32],
}

/// How finely curves are cut into lines.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Grain {
    /// Until each line is so near its curve.
    Within(i64),
    /// The same in ViewPoint, which finds the middle of two places closer.
    Close(i64),
    /// For lines a pixel wide.
    Thin,
}

impl<S> Step<S> {
    pub fn end(self) -> S {
        match self {
            Step::Line(end) | Step::Conic(_, end, _) | Step::Bezier(_, _, end) => end,
        }
    }
}

impl Step {
    fn flatten(self, from: Spot, grain: Grain, out: &mut Vec<Spot>) {
        match self {
            Step::Line(end) => out.push(end),
            Step::Conic(control, end, sharpness) => conic(from, control, end, fixed(sharpness), grain, HALVINGS, out),
            Step::Bezier(first, second, end) => {
                let close = match grain {
                    Grain::Within(close) | Grain::Close(close) => close,
                    Grain::Thin => CLOSE,
                };
                bezier([from, first, second, end], close, grain, HALVINGS, out)
            }
        }
    }
}

impl Grain {
    fn middle(self, a: Spot, b: Spot) -> Spot {
        match self {
            Grain::Close(_) => Spot { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 },
            Grain::Within(_) | Grain::Thin => middle(a, b),
        }
    }
}

fn conic(from: Spot, control: Spot, end: Spot, sharpness: i64, grain: Grain, halvings: usize, out: &mut Vec<Spot>) {
    let middle = |a, b| grain.middle(a, b);
    let half = middle(from, end);
    let near = match grain {
        Grain::Within(close) | Grain::Close(close) => apart(half, control) < close,
        Grain::Thin => ((control.x >> 16) - (half.x >> 16)).abs() + ((control.y >> 16) - (half.y >> 16)).abs() <= 2,
    };
    if near || halvings == 0 {
        if grain != Grain::Thin {
            out.push(middle(half, control));
        }
        return out.push(end);
    }
    if sharpness <= 0 && matches!(grain, Grain::Close(_)) {
        return out.extend([half, end]);
    }
    let between = |a: i64, b: i64| match grain {
        Grain::Close(_) if sharpness == ONE / 2 => (a + b) / 2,
        _ => times(a, ONE - sharpness) + times(b, sharpness),
    };
    let toward = |p: Spot| Spot { x: between(p.x, control.x), y: between(p.y, control.y) };
    let (first, second) = (toward(from), toward(end));
    let next = ratio(ONE, fixed_root(2 * (ONE - sharpness)) + ONE);
    let at = middle(first, second);
    conic(from, first, at, next, grain, halvings - 1, out);
    conic(at, second, end, next, grain, halvings - 1, out);
}

fn bezier([a, b, c, d]: [Spot; 4], close: i64, grain: Grain, halvings: usize, out: &mut Vec<Spot>) {
    let middle = |a, b| grain.middle(a, b);
    let [ab, bc, cd] = [middle(a, b), middle(b, c), middle(c, d)];
    let [abc, bcd] = [middle(ab, bc), middle(bc, cd)];
    let at = middle(abc, bcd);
    if halvings == 0 || (apart(middle(a, c), b) < close && apart(middle(b, d), c) < close) {
        return out.extend([at, d]);
    }
    bezier([a, ab, abc, at], close, grain, halvings - 1, out);
    bezier([at, bcd, cd, d], close, grain, halvings - 1, out);
}

impl<S: Copy> Path<S> {
    /// Moves its two ends.
    pub fn reach(&mut self, start: S, end: S) {
        self.start = start;
        if let Some(Step::Line(last) | Step::Conic(_, last, _) | Step::Bezier(.., last)) = self.steps.last_mut() {
            *last = end;
        }
    }

    pub fn closed(start: S, corners: &[S]) -> Path<S> {
        Path { start, steps: corners.iter().copied().chain([start]).map(Step::Line).collect(), closed: true }
    }
}

impl Path {
    /// Whether it leads to where the workstation has no numbers for. It
    /// then draws nothing of it.
    pub fn too_far(&self) -> bool {
        let far = |spot: Spot| spot.x.abs().max(spot.y.abs()) > FARTHEST_SHOWN * ONE;
        far(self.start)
            || self.steps.iter().any(|&step| match step {
                Step::Line(end) => far(end),
                Step::Conic(control, end, _) => far(control) || far(end),
                Step::Bezier(first, second, end) => far(first) || far(second) || far(end),
            })
    }

    /// The path once its curves are lines, each so near its curve.
    pub fn flat(&self, close: i64) -> Path {
        let corners = self.bends(Grain::Within(close));
        Path { start: self.start, steps: corners[1..].iter().copied().map(Step::Line).collect(), closed: self.closed }
    }

    /// The corners of the path once its curves are lines, back to the first if
    /// it is closed.
    fn corners(&self, grain: Grain) -> Vec<Spot> {
        let mut corners = self.bends(grain);
        if self.closed && corners.last() != Some(&self.start) {
            corners.push(self.start);
        }
        corners
    }

    fn bends(&self, grain: Grain) -> Vec<Spot> {
        let mut corners = self.places(grain);
        corners.dedup();
        corners
    }

    /// Where its lines begin and end, once its curves are lines too.
    fn places(&self, grain: Grain) -> Vec<Spot> {
        let mut corners = vec![self.start];
        let mut from = self.start;
        for &step in &self.steps {
            step.flatten(from, grain, &mut corners);
            from = step.end();
        }
        corners
    }
}

/// Draws in an area whose corner is `origin`.
pub(super) struct Pen<'a> {
    pub picture: &'a mut Picture,
    pub origin: (i32, i32),
    pub turning: Turning,
    /// Whose imager draws.
    pub form: Form,
}

impl Pen<'_> {
    /// Pixels side by side.
    pub fn run(&mut self, from: i32, to: i32, y: i32, paint: Paint) {
        if to > from {
            self.picture.paint(Area { x: self.origin.0 + from, y: self.origin.1 + y, width: to - from, height: 1 }, paint);
        }
    }

    /// An upright rectangle by its corner and size.
    pub fn rectangle(&mut self, x: f32, y: f32, width: f32, height: f32, paint: Paint) {
        let [left, top] = [round(fixed(x)), round(fixed(y))];
        let [right, bottom] = [round(fixed(x) + fixed(width)), round(fixed(y) + fixed(height))];
        self.picture.paint(Area { x: self.origin.0 + left, y: self.origin.1 + top, width: right - left, height: bottom - top }, paint);
    }

    /// A small picture by its corner, the leftmost pixel in the highest bit.
    pub fn picture(&mut self, corner: (i32, i32), rows: &[u16], paint: Paint) {
        for (x, y) in dark(corner, rows) {
            self.picture.paint(Area { x, y, width: 1, height: 1 }, paint);
        }
    }

    /// Turns around the pixels where a small picture is dark. On the
    /// workstation it stands out of the frame on the left and above.
    pub fn turned(&mut self, corner: (i32, i32), rows: &[u16]) {
        let frame = self.picture.shown();
        if self.turning == Turning::Opposite {
            self.picture.cut(Area { x: 0, y: 0, width: frame.x + frame.width, height: frame.y + frame.height });
        }
        for (x, y) in dark(corner, rows) {
            self.picture.turn(x, y, self.turning);
        }
        self.picture.cut(frame);
    }

    /// Turns around the pixels of a grid that goes through a place, each
    /// the one its point is in.
    pub fn grid(&mut self, [x, y]: [f32; 2], step: [f32; 2]) {
        let shown = self.picture.shown();
        let [x, y] = [self.origin.0 as f32 + x, self.origin.1 as f32 + y];
        for y in evenly(y, step[1], shown.y, shown.height) {
            for x in evenly(x, step[0], shown.x, shown.width) {
                self.picture.turn(x, y, self.turning);
            }
        }
    }

    /// Turns around the pixels of the two lines of a grid that go through a
    /// place.
    pub fn axes(&mut self, [x, y]: [f32; 2], step: [f32; 2]) {
        if self.form.is_viewpoint() {
            return;
        }
        let shown = self.picture.shown();
        let [x, y] = [self.origin.0 as f32 + x, self.origin.1 as f32 + y];
        let row = y.floor() as i32;
        if (shown.y..shown.y + shown.height).contains(&row) {
            for at in evenly(x, step[0], shown.x, shown.width) {
                self.picture.turn(at, row, self.turning);
            }
        }
        let column = x.floor() as i32;
        if (shown.x..shown.x + shown.width).contains(&column) {
            for at in evenly(y, step[1], shown.y, shown.height).filter(|&at| at != row) {
                self.picture.turn(column, at, self.turning);
            }
        }
    }

    /// The pixel of the page nearest to a place. Halves go to the even
    /// pixels of the screen, where the page begins at odd ones.
    pub fn pixel(&self, x: f32, y: f32) -> (i32, i32) {
        let nearest = |corner: i32, v: f32| (corner as f32 + v.clamp(-FARTHEST, FARTHEST) + 1.0).round_ties_even() as i32 - 1;
        (nearest(self.origin.0, x), nearest(self.origin.1, y))
    }

    /// Fills everything the outlines go around.
    pub fn fill(&mut self, paths: &[Path], paint: Paint) {
        if paths.iter().any(Path::too_far) {
            return;
        }
        let grain = if self.form.is_viewpoint() { Grain::Close(CLOSE) } else { Grain::Within(CLOSE) };
        let outlines: Vec<_> = paths.iter().map(|p| p.corners(grain)).collect();
        self.outlines(&outlines, paint);
    }

    fn outlines(&mut self, outlines: &[Vec<Spot>], paint: Paint) {
        let edges = self.edges();
        let outlines: Vec<_> = outlines.iter().map(|outline| edges.around(outline)).collect();
        struct Edge {
            top: i32,
            bottom: i32,
            x: i64,
            slope: i64,
            winds: i32,
        }
        let mut edges = Vec::new();
        let falling = falls_once(&outlines);
        for outline in &outlines {
            for (i, &from) in outline.iter().enumerate() {
                let to = outline[(i + 1) % outline.len()];
                let (upper, lower, winds) = if from.y <= to.y { (from, to, 1) } else { (to, from, -1) };
                let (top, bottom) = (round(upper.y), round(lower.y));
                if top < bottom {
                    let known = if falling { upper } else { to };
                    let way = lower.minus(upper);
                    let slope = ratio(way.x, way.y);
                    let down = i64::from(top) * ONE + ONE / 2 - known.y;
                    let x = known.x + if bottom - top > 1 { times(slope, down) } else { ratio(times(down, way.x), way.y) };
                    edges.push(Edge { top, bottom, x, slope, winds });
                }
            }
        }
        let shown = self.picture.shown();
        let first = edges.iter().map(|e| e.top).min().unwrap_or(0).max(shown.y - self.origin.1);
        let last = edges.iter().map(|e| e.bottom).max().unwrap_or(0).min(shown.y + shown.height - self.origin.1);
        edges.sort_by_key(|e| e.top);
        let mut waiting = edges.into_iter().peekable();
        let mut active: Vec<Edge> = Vec::new();
        for y in first..last {
            while let Some(edge) = waiting.next_if(|e| e.top <= y) {
                active.push(edge);
            }
            active.retain(|e| e.bottom > y);
            let mut crossings: Vec<_> = active.iter().map(|e| (round(e.x + e.slope * i64::from(y - e.top)), e.winds)).collect();
            crossings.sort_unstable();
            let mut winding = 0;
            let mut from = 0;
            for (x, winds) in crossings {
                if winding == 0 {
                    from = x;
                }
                winding += winds;
                if winding == 0 {
                    self.run(from, x, y, paint);
                }
            }
        }
    }

    fn edges(&self) -> Edges {
        let shown = self.picture.shown();
        let [left, top] = [shown.x - self.origin.0, shown.y - self.origin.1].map(|v| i64::from(v) * ONE);
        Edges { left, right: left + i64::from(shown.width) * ONE, top, bottom: top + i64::from(shown.height) * ONE }
    }

    /// Draws along a path.
    pub fn stroke(&mut self, path: &Path, line: Line<'_>, paint: Paint) {
        if path.too_far() {
            return;
        }
        if self.form.is_viewpoint() {
            for area in broad::shown(path, line, self.edges()) {
                self.fill(&[area], paint);
            }
            return;
        }
        let width = fixed(line.width);
        if width <= THIN && line.dashes.is_empty() && matches!(paint, Paint::Solid(_)) {
            for ends in path.corners(Grain::Thin).windows(2) {
                self.thin(ends[0], ends[1], paint);
            }
            return;
        }
        let mut corners = path.corners(Grain::Within(CLOSE));
        // What a closed path goes on to at its end.
        let again = |corners: &[Spot]| corners.get(1).copied().filter(|_| path.closed);
        if path.closed && !line.dashes.is_empty() {
            corners = clockwise(corners);
        }
        if line.dashes.is_empty() {
            return self.wide(&corners, again(&corners), width, line, paint);
        }
        let dashes = dashes(&corners, line.dashes);
        for dash in &dashes {
            // The first dash begins where the path ends.
            let next = again(&dashes[0]).filter(|_| dash.last() == corners.last());
            self.wide(dash, next, width, Line { cap: Cap::Flat, ..line }, paint);
        }
    }

    /// The round end of a line whose other end is not round: a line that ends
    /// where it begins. Of a thin one nothing shows.
    pub fn end(&mut self, at: Spot, width: f32, paint: Paint) {
        let width = fixed(width);
        if width > THIN || !matches!(paint, Paint::Solid(_)) {
            let half = whole(width) / 2;
            let place = |x: i64, y: i64| Spot { x: at.x + x * half, y: at.y + y * half };
            let steps = [(1, 1, 1, 0), (1, -1, 0, -1), (-1, -1, -1, 0), (-1, 1, 0, 1)].map(|(a, b, x, y)| Step::Conic(place(a, b), place(x, y), QUARTER));
            self.fill(&[Path { start: place(0, 1), steps: steps.to_vec(), closed: true }], paint);
        }
    }

    /// A straight line of one pixel.
    fn thin(&mut self, from: Spot, to: Spot, paint: Paint) {
        let edges = self.edges();
        let (from, to) = if edges.holds(from) && edges.holds(to) { (from, to) } else { edges.cut(from, to) };
        if edges.beside(from, to) {
            return;
        }
        let (p, q) = if from.y > to.y { (to, from) } else { (from, to) };
        let y = (p.y >> 16) as i32;
        let rows = ((q.y - p.y) >> 16) as i32;
        if rows == 0 {
            let [a, b] = [round(p.x), round(q.x)];
            return self.run(a.min(b), a.max(b), y, paint);
        }
        let slope = ratio(q.x - p.x, q.y - p.y);
        let last = ((i64::from(rows) * slope + p.x) >> 16) as i32;
        let start = if slope >= 0 { p.x } else { p.x + slope };
        let steep = slope.abs() <= ONE;
        let width = if steep { ONE } else { slope.abs() };
        for row in 0..rows + i32::from(steep) {
            let x = start + i64::from(row) * slope;
            self.run((x >> 16) as i32, ((x + width) >> 16) as i32, y + row, paint);
        }
        if !steep {
            let end = round(q.x);
            self.run(last.min(end), last.max(end), y + rows, paint);
        }
    }

    /// Lines of some width through corners, one after another.
    fn wide(&mut self, corners: &[Spot], beyond: Option<Spot>, width: i64, Line { cap, join, .. }: Line<'_>, paint: Paint) {

        let width = whole(width);
        let beside = |direction: Spot| beside(direction, width, SQUARED);
        // A line without a length is a dot, if its ends have a shape.
        if let (&[at], Cap::Square | Cap::Round) = (corners, cap) {
            let along = Spot { x: ONE, y: 0 };
            let (mut around, last) = around([at; 2], beside(along), half(along, width), [cap; 2]);
            around.steps.push(last);
            return self.fill(&[around], paint);
        }
        for (i, ends) in corners.windows(2).enumerate() {
            let (ends, direction) = settled([ends[0], ends[1]]);
            let to = ends[1];
            let side = beside(direction);
            let next = corners.get(i + 2).or(beyond.as_ref());
            // Around the line from its left, and then what fills the notch
            // it leaves where the next one goes on.
            let caps = [beyond.is_none() && i == 0, next.is_none()].map(|end| if end { cap } else { Cap::Flat });
            let (mut around, last) = around(ends, side, half(direction, width), caps);
            if let Some(next) = next {
                let after = next.minus(to).unit();
                let other = beside(after);
                let turns = times(direction.x, after.y) - times(direction.y, after.x);
                let outside = |way: Spot| if turns > 0 { to.minus(way) } else { to.plus(way) };
                let corner = (join == Join::Corner && turns != 0).then(|| outside(corner([direction, after], [side, other], turns)));
                let swings = if side.x < 0 { other.x > 0 } else { other.x < 0 };
                if swings {
                    let notch: Vec<_> = [to, outside(side)].into_iter().chain(corner).chain([outside(other)]).collect();
                    self.outlines(&[notch], paint);
                } else if turns != 0 {
                    let mut notch: Vec<_> = corner.into_iter().chain([outside(other), to]).collect();
                    if turns < 0 {
                        notch.reverse();
                    }
                    around.steps.extend(notch.into_iter().map(Step::Line));
                }
            }
            around.steps.push(last);
            self.fill(&[around], paint);
        }
    }
}

/// The frame that is drawn in.
#[derive(Clone, Copy)]
struct Edges {
    left: i64,
    right: i64,
    top: i64,
    bottom: i64,
}

impl Edges {
    fn holds(self, at: Spot) -> bool {
        (self.left..self.right).contains(&at.x) && (self.top..self.bottom).contains(&at.y)
    }

    /// Whether a line that was cut lies along an edge, so that none of it was inside.
    fn beside(self, from: Spot, to: Spot) -> bool {
        from.x == to.x && (from.x == self.left || from.x == self.right) || from.y == to.y && (from.y == self.top || from.y == self.bottom)
    }

    /// The nearest place in the frame.
    fn nearest(self, at: Spot) -> Spot {
        Spot { x: at.x.max(self.left).min(self.right), y: at.y.max(self.top).min(self.bottom) }
    }

    /// An outline whose every part outside is moved to the frame's edge.
    fn around(self, outline: &[Spot]) -> Vec<Spot> {
        if outline.iter().all(|&at| self.holds(at)) {
            return outline.to_vec();
        }
        let mut inside = Vec::new();
        for (i, &to) in outline.iter().enumerate() {
            let from = if i == 0 { outline[outline.len() - 1] } else { outline[i - 1] };
            let (begin, end) = self.cut(from, to);
            if !self.holds(from) {
                inside.push(begin);
            }
            if !self.holds(to) {
                inside.push(end);
            }
            inside.push(self.nearest(to));
        }
        inside
    }

    /// The part of a line that is in the frame. Whole lines are not drawn
    /// and then cut, so what is left can lean a little differently.
    fn cut(self, from: Spot, to: Spot) -> (Spot, Spot) {
        let turned = |at: Spot| Spot { x: at.y, y: at.x };
        let (from, to) = between(from, to, self.left, self.right);
        let (from, to) = between(turned(from), turned(to), self.top, self.bottom);
        (turned(from), turned(to))
    }
}

/// The part of a line from one column to another. Each place is reckoned
/// from the nearer end.
fn between(from: Spot, to: Spot, least: i64, most: i64) -> (Spot, Spot) {
    let turned = from.x > to.x;
    let (mut a, mut b) = if turned { (to, from) } else { (from, to) };
    if a.x < least || b.x > most {
        if a.x >= most || b.x <= least {
            let x = if a.x >= most { most } else { least };
            (a.x, b.x) = (x, x);
        } else {
            let slope = ratio(b.y - a.y, b.x - a.x);
            let at = |a: Spot, x: i64| {
                let (before, after) = (x - a.x, b.x - x);
                Spot { x, y: if before < after { times(slope, before) + a.y } else { b.y - times(slope, after) } }
            };
            if a.x < least {
                a = at(a, least);
            }
            if b.x > most {
                b = at(a, most);
            }
        }
    }
    if turned { (b, a) } else { (a, b) }
}

/// Whether an outline goes down on one side and up on the other, and nowhere
/// else. The workstation then draws it from its top, and otherwise reckons
/// each edge from where it ends.
fn falls_once(outlines: &[Vec<Spot>]) -> bool {
    let [outline] = outlines else { return false };
    let rows: Vec<_> = outline.iter().map(|at| round(at.y)).collect();
    let (Some(top), Some(bottom)) = (rows.iter().min(), rows.iter().max()) else { return true };
    let along: i32 = rows.iter().zip(rows.iter().cycle().skip(1)).map(|(a, b)| (a - b).abs()).sum();
    along == 2 * (bottom - top)
}

/// Where the sides of two lines meet, from where the lines do.
fn corner([before, after]: [Spot; 2], [side, other]: [Spot; 2], turns: i64) -> Spot {
    let past = |direction: Spot, side: Spot| times(direction.y, side.x) - times(direction.x, side.y);
    let [a, b] = [past(before, side), past(after, other)];
    let part = |x: i64, y: i64| ratio(times(b, x) - times(a, y), turns);
    Spot { x: part(before.x, after.x), y: part(before.y, after.y) }
}

/// The ends of a line and its direction. One that leans by next to nothing
/// stays where it begins.
fn settled([from, mut to]: [Spot; 2]) -> ([Spot; 2], Spot) {
    let direction = to.minus(from).unit();
    if direction.x == 0 {
        to.x = from.x;
    }
    if direction.y == 0 {
        to.y = from.y;
    }
    ([from, to], direction)
}

/// Half of a line's width, along it.
fn half(way: Spot, width: i64) -> Spot {
    Spot { x: times(way.x / 2, width), y: times(way.y / 2, width) }
}

/// From the middle of a line to its side. One narrower than `squared` is
/// counted along the rows or the columns.
fn beside(direction: Spot, width: i64, squared: i64) -> Spot {
    let mut side = direction.across().scaled(width);
    if width < squared {
        let most = side.x.abs().max(side.y.abs());
        side = Spot { x: ratio(times(most, side.x), width), y: ratio(times(most, side.y), width) };
    }
    Spot { x: side.x / 2, y: side.y / 2 }
}

/// Around a line from its left, and the step that closes it after what
/// else belongs to its end.
fn around([from, to]: [Spot; 2], side: Spot, reach: Spot, [begin, end]: [Cap; 2]) -> (Path, Step) {
    let from = if begin == Cap::Square { from.minus(reach) } else { from };
    let to = if end == Cap::Square { to.plus(reach) } else { to };
    let mut steps = match begin {
        Cap::Round => half_round(from, side, Spot { x: -reach.x, y: -reach.y }).to_vec(),
        Cap::Square | Cap::Flat => vec![Step::Line(from.minus(side))],
    };
    steps.push(Step::Line(to.minus(side)));
    if end == Cap::Round {
        steps.extend(half_round(to, Spot { x: -side.x, y: -side.y }, reach));
    }
    (Path { start: from.plus(side), steps, closed: true }, Step::Line(to.plus(side)))
}

/// What a line that is not whole on its paper is printed as: the shape it
/// has, and the notch where another line could go on from its end.
pub(super) fn cut_line(ends: [Spot; 2], line: Line<'_>) -> [Path; 2] {
    let width = fixed(line.width);
    let (ends, direction) = settled(ends);
    let side = beside(direction, width, ONE);
    let (mut shape, last) = around(ends, side, half(direction, width), [line.cap; 2]);
    shape.steps.push(last);
    let corners = shape.bends(Grain::Within(CLOSE));
    [Path::closed(corners[0], &corners[1..]), Path::closed(ends[1], &[ends[1].minus(side)])]
}

/// The round end of a line, from one side of it to the other.
fn half_round(at: Spot, side: Spot, reach: Spot) -> [Step; 2] {
    let tip = at.plus(reach);
    [Step::Conic(tip.plus(side), tip, QUARTER), Step::Conic(tip.minus(side), at.minus(side), QUARTER)]
}

/// The way along which dashes go around a shape: clockwise, from the highest
/// corner. Of corners in one row of pixels, it is the one furthest left.
fn clockwise(mut corners: Vec<Spot>) -> Vec<Spot> {
    let part = |v: i64| v >> 8;
    let area: i64 = corners.windows(2).map(|ends| part(ends[0].x) * part(ends[1].y) - part(ends[1].x) * part(ends[0].y)).sum();
    if area < 0 {
        corners.reverse();
    }
    if corners.first() == corners.last() {
        corners.pop();
    }
    let first = (0..corners.len()).min_by_key(|&i| (round(corners[i].y), corners[i].x));
    corners.rotate_left(first.unwrap_or(0));
    corners.extend(corners.first().copied());
    corners
}

/// The pieces of a line that dashes leave.
fn dashes(corners: &[Spot], lengths: &[f32]) -> Vec<Vec<Spot>> {
    let lengths: Vec<i64> = lengths.iter().map(|&len| fixed(len)).collect();
    if lengths.iter().any(|&len| len < 0) || lengths.iter().sum::<i64>() < ONE / 8 {
        return vec![corners.to_vec()];
    }
    let mut pieces = Vec::new();
    let mut piece = Vec::from_iter(corners.first().copied());
    let (mut which, mut left) = (0, lengths[0]);
    for ends in corners.windows(2) {
        let (mut at, end) = (ends[0], ends[1]);
        let mut rest = length(end.minus(at));
        loop {
            let way = end.minus(at);
            let gap = which % 2 != 0;
            if gap {
                // What is left is measured again before each gap.
                rest = length(way);
            }
            if rest < left {
                left -= rest;
                if !gap {
                    piece.push(end);
                }
                break;
            }
            let direction = if gap { Spot { x: ratio(way.x, rest), y: ratio(way.y, rest) } } else { way.unit() };
            at = at.plus(direction.scaled(left));
            if gap {
                piece = vec![at];
            } else {
                piece.push(at);
                pieces.push(std::mem::take(&mut piece));
                if pieces.len() > DASHES {
                    return pieces;
                }
            }
            rest -= left;
            which = (which + 1) % lengths.len();
            left = lengths[which];
        }
    }
    if piece.len() > 1 {
        pieces.push(piece);
    }
    pieces
}
