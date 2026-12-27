//! Curves and ellipses as they are printed: followed step by step in 300ths
//! of an inch, then drawn with straight lines between a few of the steps.
use super::super::shape::{End, Line, Point};
use super::super::stroke::{Area, Pattern, BLACK};
use super::super::trace::{ratio, times, Conic, Equation, Turn};
use super::dashes::Dashes;
use super::figure::{Pen, length, Arrow, Window};
use super::press::{Between, Ends, Press};
use super::real;
use super::shape::Paint;

type Place = (i32, i32);

/// Points in 300ths of an inch.
pub(super) fn units(points: i32) -> i32 {
    points * 300 / 72
}

/// What a point does in a line of dashes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Part {
    Within,
    Gap,
    Begins,
    Ends,
}

/// Points that are joined by straight lines.
pub(super) type Piece = Vec<(Place, Part)>;

/// A place on the way along a conic.
#[derive(Clone)]
struct Walk {
    conic: Conic,
    /// How far it still is to the end.
    left: Place,
    /// Steps since the last point, and how many of them slant.
    run: i32,
    slanting: i32,
    /// How long the way was, with 5 for a straight step and 7 for a slanting one.
    len: i32,
    distance: i32,
    away: bool,
    gap: bool,
}

/// A whole way to be followed.
pub(super) struct Way {
    pub conic: Conic,
    /// Where it starts, seen from its end, and what is added to all places.
    pub start: Place,
    pub origin: Place,
    /// How long it is before its end is looked for.
    pub least: i64,
    /// How long it is followed at most.
    pub most: i64,
    /// What is seen of it, from its end.
    pub window: Window,
}

/// How long a straight way is, about.
pub(super) fn far((x, y): Place) -> i64 {
    let [x, y] = [x, y].map(|v| i64::from(v.abs()));
    5 * (x.max(y) - x.min(y)) + 7 * x.min(y)
}

enum After {
    Going,
    /// There is no room for more points.
    Full,
    Done,
}

/// The points that are kept. The next one is taken twice as far away as long
/// as the steps go on in the same way.
struct Points {
    kept: Piece,
    last: Option<Walk>,
    /// Whether there were steps after `last`.
    more: bool,
    stride: i32,
}

const FIRST: i32 = 2;
const LONGEST: i32 = 16;
const MOST: usize = 82;

impl Points {
    fn keep(&mut self, walk: &Walk, origin: Place) {
        let part = if walk.gap { Part::Gap } else { Part::Within };
        self.kept.push(((walk.left.0 + origin.0, walk.left.1 + origin.1), part));
    }

    /// Whether another point has room.
    fn room(&self) -> bool {
        self.kept.len() <= MOST
    }

    /// Keeps the place that was reached.
    fn corner(&mut self, walk: &mut Walk, origin: Place) {
        self.stride = FIRST;
        (walk.run, walk.slanting) = (0, 0);
        if let Some(last) = self.last.take() {
            self.keep(&last, origin);
        }
        if std::mem::take(&mut self.more) {
            self.keep(walk, origin);
        }
    }

    /// Looks whether the way went on straight since the last look.
    fn look(&mut self, walk: &mut Walk, origin: Place) {
        self.more = false;
        if let Some(last) = self.last.take() {
            let straight = if last.run < LONGEST { (last.slanting * 2 - walk.slanting).abs() <= 1 } else { last.slanting == walk.slanting };
            if !straight {
                self.keep(&last, origin);
                *walk = last;
                self.stride = walk.run / 2;
                (walk.run, walk.slanting) = (0, 0);
                return;
            }
            if last.run >= LONGEST {
                self.last = Some(walk.clone());
                self.stride += LONGEST;
                walk.slanting = 0;
                return;
            }
        }
        self.stride *= 2;
        self.last = Some(walk.clone());
    }
}

impl Way {
    fn walk(&self) -> Walk {
        let distance = self.start.0.abs() + self.start.1.abs();
        Walk { conic: self.conic.clone(), left: self.start, run: 0, slanting: 0, len: 0, distance, away: false, gap: false }
    }

    /// Takes a step, unless that leads away from the end.
    fn step(&self, walk: &mut Walk) -> bool {
        const NEAR: i32 = 4;
        let next = walk.conic.next();
        let slants = next.x != 0 && next.y != 0;
        walk.conic.step();
        walk.left = (walk.left.0 + next.x, walk.left.1 + next.y);
        walk.len += if slants { 7 } else { 5 };
        walk.slanting += i32::from(slants);
        let distance = walk.left.0.abs() + walk.left.1.abs();
        let away = if distance == walk.distance { walk.away } else { distance > walk.distance };
        if away && !walk.away && (i64::from(walk.len) > self.least || walk.distance <= NEAR) {
            return false;
        }
        (walk.distance, walk.away) = (distance, away);
        walk.run += 1;
        true
    }

    /// Whether it still goes on after a turn.
    fn turn(walk: &mut Walk, turn: Turn) -> bool {
        const TURNS: usize = 15;
        walk.conic.turn(turn);
        walk.conic.turns <= TURNS
    }

    /// Whether it went too far or cannot be seen.
    fn lost(&self, walk: &Walk) -> bool {
        i64::from(walk.len) > self.most || !self.window.holds(walk.left, 0)
    }

    /// How many steps there are, and how long they are together.
    pub fn len(&self) -> (i32, i32) {
        let mut walk = self.walk();
        loop {
            let on = self.step(&mut walk);
            let mut lost = on && self.lost(&walk);
            if let Some(turn) = walk.conic.due() {
                lost = !Self::turn(&mut walk, turn);
            }
            if !on || lost {
                return (walk.run, walk.len);
            }
        }
    }

    /// Follows the way and gives the points that are printed. `dashes` are
    /// where each dash begins and ends.
    pub fn pieces(&self, dashes: Option<Vec<(i32, i32)>>) -> Vec<Piece> {
        let mut dashes = dashes.unwrap_or_else(|| vec![(0, i32::from(i16::MAX))]).into_iter();
        let mut change = dashes.next().map_or(i32::MAX, |(_, end)| end);
        // Where the dash after the gap ends.
        let mut end = 0;
        let mut walk = self.walk();
        let mut pieces = Vec::new();
        loop {
            let mut points = Points { kept: Vec::new(), last: None, more: false, stride: FIRST };
            points.keep(&walk, self.origin);
            let after = loop {
                let mut after = After::Going;
                let on = self.step(&mut walk);
                points.more = true;
                // It turns even when it was taken back to its last point.
                let due = walk.conic.due();
                if on && (walk.run == points.stride || walk.len >= change) {
                    if self.lost(&walk) {
                        after = After::Done;
                    }
                    if walk.run == points.stride {
                        points.look(&mut walk, self.origin);
                    }
                    if walk.len >= change {
                        points.corner(&mut walk, self.origin);
                        let part = if walk.gap { Part::Begins } else { Part::Ends };
                        if let Some(point) = points.kept.last_mut() {
                            point.1 = part;
                        }
                        walk.gap = !walk.gap;
                        if !walk.gap {
                            change = end;
                        } else if let Some(dash) = dashes.next() {
                            (change, end) = dash;
                        }
                    }
                }
                if let Some(turn) = due {
                    after = if Self::turn(&mut walk, turn) { After::Going } else { After::Done };
                    points.corner(&mut walk, self.origin);
                }
                match after {
                    _ if !on => break After::Done,
                    After::Going if !points.room() => break After::Full,
                    After::Going => {}
                    After::Full | After::Done => break after,
                }
            };
            points.corner(&mut walk, self.origin);
            pieces.push(points.kept);
            if let After::Done = after {
                return pieces;
            }
        }
    }
}

/// The widest line that prints is 6 points.
pub(super) fn wide(points: i32) -> i32 {
    const WIDEST: i32 = 6;
    units(points.min(WIDEST))
}

fn is_dashed(line: Line) -> bool {
    matches!(line.pattern, Pattern::Dashed | Pattern::Dotted | Pattern::Broken)
}

impl Way {
    /// Where the dashes of a line are.
    fn dashes(&self, line: Line) -> Option<Vec<(i32, i32)>> {
        let (steps, len) = self.len();
        Some(Dashes::new(line.pattern, steps, wide(line.width), true)?.share(len, false))
    }
}

/// A clip area seen from a point.
fn window(clip: Area, (x, y): Place) -> Window {
    let first = (clip.x - x, clip.y - y);
    Window { first: (units(first.0), units(first.1)), last: (units(first.0 + clip.width), units(first.1 + clip.height)) }
}

/// Numbers in an equation stay below this.
const LARGE: i64 = 1 << 29;

/// A quarter of an ellipse from its lowest point to its rightmost one.
fn quarter(half: Place, window: Window) -> Way {
    const MOST: i64 = 1 << 17;
    const WHOLE: i64 = 1 << 26;
    let [across, down] = [half.0, half.1].map(i64::from);
    let [mut a, mut c] = [down * down, across * across];
    let less = (c / MOST.min(WHOLE / down)).max(a / MOST);
    if less > 1 {
        (a, c) = (a / less, c / less);
    }
    let conic = Conic::start(Equation { a, b: 0, c, u: down * c, v: a }, |a, b| a / b);
    Way { conic, start: (-half.0, half.1), origin: (half.0, 0), least: far(half) * 2, most: far(half) * 4, window }
}

/// A curve never leaves its start or reaches its end quite straight.
fn aside(from: Place, control: Place) -> Place {
    let beyond = |at: i32, from: i32| if at > 0 { at >= from } else { at <= from };
    let aside = |from: i32| if from < 0 { -2 } else { 2 };
    match control {
        (x, 0) if x != 0 && beyond(x, from.0) => (x, aside(from.1)),
        (0, y) if y != 0 && beyond(y, from.1) => (aside(from.0), y),
        control => control,
    }
}

/// A curve that starts at `from` and ends where all is counted from, or
/// nothing when it is a straight line.
fn curve(from: Place, control: Place, sharpness: u16, window: Window) -> Option<Way> {
    let [fx, fy, cx, cy] = [from.0, from.1, control.0, control.1].map(i64::from);
    let [mut cx, mut cy, mut ex, mut ey] = [cx - fx, cy - fy, -fx, -fy];
    let mut turn = ex * cy - cx * ey;
    if turn == 0 {
        return None;
    }
    let sharpness = i64::from(sharpness);
    let bend = far((control.0 - from.0, control.1 - from.1)) + far(control);
    let least = far(from).max((bend * sharpness) >> 16);
    let t = ratio((1 << 16) - sharpness, sharpness);
    let t = times(t, t) / 2;
    let square = (ex * ex).max(ey * ey);
    let less = if t > 1 << 16 { square / ratio(LARGE, t).max(1) } else { times(square, t) / LARGE };
    let less = less.max(cx.abs().max(cy.abs()) / (LARGE / turn.abs()).clamp(1, 1 << 14));
    if less > 1 {
        for v in [&mut cx, &mut cy, &mut ex, &mut ey, &mut turn] {
            *v /= less;
        }
    }
    let sign = if turn < 0 { -1 } else { 1 };
    let equation = Equation {
        a: sign * (times(t, ey * ey) + cy * 2 * (cy - ey)),
        b: sign * ((ey - cy * 2) * cx + ex * cy - times(t, ex * ey)),
        c: sign * (times(t, ex * ex) + cx * 2 * (cx - ex)),
        u: sign * cx * turn,
        v: sign * cy * turn,
    };
    let conic = Conic::new(equation, |a, b| a / b);
    Some(Way { conic, start: from, origin: (0, 0), least, most: bend, window })
}

/// The places that lines go to one after another along a part of a circle. It
/// begins on the way to `toward`.
pub(super) fn arc(from: Place, toward: Place, to: Place) -> Vec<Place> {
    let window = Window { first: (i32::MIN, i32::MIN), last: (i32::MAX, i32::MAX) };
    let from_end = |at: Place| (at.0 - to.0, at.1 - to.1);
    let start = from_end(from);
    let way = bend(from, toward, to).and_then(|(control, sharpness)| curve(start, from_end(control), sharpness, window));
    let Some(way) = way else { return vec![to] };
    let least = far(start).max(way.least - far(start));
    let way = Way { origin: to, least, ..way };
    way.pieces(None).concat().into_iter().map(|(place, _)| place).skip(1).collect()
}

/// Where the lines meet that touch an arc at its ends, and how sharp it is.
fn bend(from: Place, toward: Place, to: Place) -> Option<(Place, u16)> {
    use std::f32::consts::{FRAC_PI_2, PI};
    const LEAST: u16 = 512;
    let exact = |at: Place| (at.0 as f32, at.1 as f32);
    let less = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0, a.1 - b.1);
    let (start, middle) = (exact(from), exact(((from.0 + to.0) / 2, (from.1 + to.1) / 2)));
    let (tangent, chord) = (less(exact(toward), start), less(exact(to), start));
    let angle = (real::angle(tangent.1, tangent.0) - real::angle(chord.1, chord.0)).abs() % PI;
    let angle = if angle <= FRAC_PI_2 { angle } else { PI - angle };
    let across = (chord.1, -chord.0);
    let turn = across.0 * tangent.1 - tangent.0 * across.1;
    if angle == 0.0 || turn == 0.0 {
        return None;
    }
    let (ahead, behind) = (across.0 * tangent.1, across.1 * tangent.0);
    let x = ((middle.1 - start.1) * (across.0 * tangent.0) + ahead * start.0 - behind * middle.0) / turn;
    let y = ((start.0 - middle.0) * (across.1 * tangent.1) + ahead * middle.1 - behind * start.1) / turn;
    let (sine, cosine) = real::sine_cosine(angle);
    let sharpness = ((1.0 - cosine) / (sine / cosine * sine) * 65536.0) as u16;
    (sharpness >= LEAST).then_some(((x as i32, y as i32), sharpness))
}

/// A curve as a document has it.
pub(super) struct Curve {
    /// Where its frame is.
    pub offset: Place,
    /// Its start, what it is drawn to, and its end.
    pub points: [Point; 3],
    pub sharpness: u16,
    pub line: Line,
    pub ends: [End; 2],
}

pub(super) struct Ellipse {
    pub area: Area,
    /// Its line is set as wide even when there is none.
    pub width: i32,
    pub line: Option<Line>,
}

impl Press {
    pub fn ellipse(&mut self, Ellipse { area, width, line }: Ellipse, clip: Area, paint: Option<Paint>) {
        let Area { x, y, width: across, height } = area;
        let half = (units(across) / 2, units(height) / 2);
        if half.0 < 2 || half.1 < 2 {
            // Star prints one that small as a rectangle.
            if let (true, Some(line)) = (self.is_star(), line) {
                self.rectangle_line(area, line, clip);
            }
            return;
        }
        let center = (units(x) + half.0, units(y) + half.1);
        let way = quarter(half, window(clip, (x + across, y + height / 2)));
        let paint = match paint {
            // GlobalView for X fills with a pattern that has no dots.
            None | Some(Paint { ground: None, tile: None }) => self.is_x().then_some(Paint { ground: None, tile: Some(([0; 16], Between::Clear)) }),
            _ => paint,
        };
        if let Some(paint) = paint {
            self.prepare(paint);
        }
        let pieces = way.pieces(line.and_then(|line| way.dashes(line)));
        self.aside(|press| {
            press.ends(if line.is_some_and(is_dashed) { Ends::Flat } else { Ends::Round });
            press.fine();
            press.shift(center);
            press.width(wide(width));
            for piece in pieces {
                let Some(paint) = paint else {
                    press.ink(line.map_or(BLACK, |line| line.color));
                    press.quarter_line(&piece);
                    continue;
                };
                let parts = press.quarter_outline(&piece, line.map_or(0, |line| line.width / 2 + 1));
                press.outline(parts);
                if let Paint { ground: Some(_), tile: Some(tile) } = paint {
                    press.ground(tile);
                }
                press.quarters(1, Press::fill);
                press.aside(|press| {
                    press.black();
                    if let Some(line) = line {
                        press.ink(line.color);
                        press.quarter_line(&piece);
                    }
                });
            }
        });
        self.black();
    }

    /// The area between a piece and the line down the middle. Between two of
    /// its points `skip` others are left out.
    fn quarter_outline(&mut self, piece: &Piece, skip: i32) -> i32 {
        const MOST: i32 = 20;
        let last = piece.len() - 1;
        let first = piece[0].0;
        self.move_to((0, first.1));
        let (mut lines, mut parts) = (2, 1);
        if first.0 != 0 {
            self.line_to(first);
            lines = 3;
        }
        let mut at = 1;
        while at <= last {
            for _ in 0..skip {
                if at == last || piece[at].1 != Part::Within {
                    break;
                }
                at += 1;
            }
            let point = piece[at].0;
            self.line_to(point);
            lines += 1;
            if lines == MOST {
                lines = 3;
                self.line_to((0, point.1));
                parts += 1;
                self.move_to((0, point.1));
                self.line_to(point);
            }
            at += 1;
        }
        self.line_to((0, piece[last].0 .1));
        parts
    }

    /// Lines along a piece, but not in its gaps. Gives how many there are.
    fn dashes(&mut self, piece: &Piece, each: impl Fn(&mut Press)) -> i32 {
        let mut parts = 0;
        for dash in piece.split(|(_, part)| *part == Part::Gap).filter(|dash| !dash.is_empty()) {
            for dash in dash.split_inclusive(|(_, part)| *part == Part::Ends) {
                self.move_to(dash[0].0);
                dash[1..].iter().for_each(|(at, _)| self.line_to(*at));
                each(self);
                parts += 1;
            }
        }
        parts
    }

    fn quarter_line(&mut self, piece: &Piece) {
        let parts = self.dashes(piece, |_| {});
        self.quarters(parts, Press::stroke);
    }

    pub fn curve(&mut self, curve: &Curve, clip: Area) {
        let Curve { offset, points: [from, control, to], sharpness, line, ends } = *curve;
        let place = |p: Point| (units(p.x), units(p.y));
        let (origin, wide) = (place(to), wide(line.width));
        let from_end = |p: Point| (place(p).0 - origin.0, place(p).1 - origin.1);
        let mut start = from_end(from);
        // One as good as straight is printed as a line.
        const STRAIGHT: i32 = 8;
        let (bx, by) = from_end(control);
        if (start.0 * by - start.1 * bx).abs() < STRAIGHT {
            let on = |p: Point| Point { x: p.x + offset.0, y: p.y + offset.1 };
            return Pen::new(self.grid(), line.width, line.pattern, line.color, clip).alone(self, on(from), on(to), ends);
        }
        let control = from_end(control);
        let mut control = if self.is_viewpoint() { control } else { aside(start, control) };
        let mut window = window(clip, (offset.0 + to.x, offset.1 + to.y));
        self.aside(|press| {
            press.ink(line.color);
            press.fine();
            press.shift((units(offset.0) + origin.0, units(offset.1) + origin.1));
            press.width(wide);
            if ends == [End::Round; 2] && line.pattern == Pattern::Solid {
                press.ends(Ends::Round);
            } else {
                let first = press.curve_end(ends[0], false, line, window, start, control);
                let last = press.curve_end(ends[1], ends[0] == End::Round, line, window, (0, 0), control);
                start = first;
                if last != (0, 0) {
                    let less = |at: Place| (at.0 - last.0, at.1 - last.1);
                    (start, control) = (less(start), less(control));
                    window = Window { first: less(window.first), last: less(window.last) };
                    press.shift(last);
                }
                press.ends(Ends::Flat);
            }
            if let Some(way) = self::curve(start, control, sharpness, window) {
                for piece in way.pieces(way.dashes(line)) {
                    press.dashes(&piece, Press::stroke);
                }
            }
        });
    }

    /// Draws how a curve ends, and gives the place its line goes to.
    fn curve_end(&mut self, end: End, round: bool, line: Line, window: Window, tip: Place, toward: Place) -> Place {
        let wide = wide(line.width);
        match end {
            End::Flush => tip,
            End::Square => {
                let (across, down) = (tip.0 - toward.0, tip.1 - toward.1);
                let len = length(across, down).max(1);
                (tip.0 + across * (wide / 2) / len, tip.1 + down * (wide / 2) / len)
            }
            End::Round => {
                if !round {
                    self.ends(Ends::Round);
                }
                if window.holds(tip, wide / 2) {
                    self.move_to(tip);
                    self.line_to(tip);
                    self.stroke();
                }
                tip
            }
            End::Arrow(head) => {
                const QUARTERS: i32 = 288;
                Arrow::new(head, line.width, tip, toward, |quarters| quarters * 300 / QUARTERS).draw(self, &window)
            }
        }
    }
}
