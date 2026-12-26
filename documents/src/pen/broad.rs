//! Broad lines as ViewPoint prints them: every straight piece is a line of
//! its own, a little longer than it is, and where two of them meet an area
//! fills the notch they leave. What reaches out of the frame is an area too.
use super::{beside, corner as meeting, half, half_round, length, ratio, times, whole, Cap, Edges, Grain, Join, Line, Path, Spot, Step, ONE, QUARTER, SQUARED};

/// Parts of a mica. The unit is 256 micas.
const MICA: i64 = 256;
/// How far a line goes on past its ends, so that no gap shows between two.
const PAST: i64 = 8 * MICA;
/// Sides nearer to each other than this lie on one line.
const NEAR: i64 = 17 * MICA / 2;
/// A line narrower than this has notches of their true size.
const NARROW: i64 = 80 * MICA;
/// One as wide as this is an area.
const WIDE: i64 = 512 * MICA;
/// How near its curve a line is.
const CLOSE: i64 = 42 * MICA;

/// What a line is made of, in the order it is printed.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum Piece {
    Area(Path),
    Line([Spot; 2]),
}

/// Which way a line turns where it meets the next.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    /// The notch is on its left.
    Left,
    Right,
    Straight,
    Back,
}

/// What fills the notch out.
#[derive(Clone, Copy)]
enum Corner {
    Flat,
    /// Both sides go on as far as this.
    Sharp(Spot),
    /// A curve toward it, of some sharpness.
    Round(Spot, i64),
    /// Half of a circle around the end.
    Turned(Spot),
}

/// Where a piece of a line begins or ends.
#[derive(Clone, Copy)]
struct Joint {
    at: Spot,
    /// Of the piece that goes on from here, or that ends here.
    direction: Spot,
    /// To the side of the piece before, and of the one after.
    before: Spot,
    after: Spot,
    /// What their outer sides are led on to.
    corner: Corner,
    /// None where nothing meets it.
    turn: Option<Turn>,
    /// To the tip of the end, if nothing meets it.
    reach: Spot,
    /// Not all of it is in the frame.
    cut: bool,
}

/// Where on its dashes a line is.
struct Dashing<'a> {
    lengths: &'a [i64],
    which: usize,
    left: i64,
}

impl Dashing<'_> {
    fn gap(&self) -> bool {
        self.which % 2 != 0
    }

    fn next(&mut self) {
        self.which = (self.which + 1) % self.lengths.len();
        self.left = self.lengths[self.which];
    }
}

/// How a line is cut where it is narrow, and where it is wide.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Breadth {
    Narrow,
    Middle,
    Wide,
    /// On the screen all are areas, and none is longer than it is.
    Screen,
}

impl Breadth {
    /// The row of dots or pixels that a place is in.
    fn row(self, y: i64) -> i64 {
        match self {
            Breadth::Narrow | Breadth::Middle | Breadth::Wide => y / MICA,
            Breadth::Screen => i64::from(super::round(y)),
        }
    }

    /// How near its curve a line is.
    fn close(self) -> i64 {
        match self {
            Breadth::Narrow | Breadth::Middle | Breadth::Wide => CLOSE,
            Breadth::Screen => super::CLOSE,
        }
    }

    fn past(self) -> i64 {
        match self {
            Breadth::Narrow | Breadth::Middle | Breadth::Wide => PAST,
            Breadth::Screen => 0,
        }
    }
}

pub(in super::super) struct Broad {
    width: i64,
    breadth: Breadth,
    cap: Cap,
    join: Join,
    frame: Edges,
    pieces: Vec<Piece>,
}

impl Path {
    /// An outline once its curves are lines, cut at a frame by its left, top,
    /// right and bottom.
    pub fn cut(&self, [left, top, right, bottom]: [i64; 4]) -> Path {
        let mut corners = self.places(Grain::Close(CLOSE));
        if self.closed && corners.len() > 1 && corners.last() == corners.first() {
            corners.pop();
        }
        Edges { left, top, right, bottom }.outline(corners)
    }
}

impl Edges {
    /// From the first corner around, and back to it.
    fn outline(self, mut corners: Vec<Spot>) -> Path {
        corners.rotate_left(1);
        let inside = self.around(&corners);
        Path { start: inside[inside.len() - 1], steps: inside.into_iter().map(Step::Line).collect(), closed: true }
    }
}

/// The pieces of a line of some width along a path, in a frame by its left,
/// top, right and bottom.
pub(in super::super) fn broad(path: &Path, line: Line<'_>, [left, top, right, bottom]: [i64; 4]) -> Vec<Piece> {
    let width = super::fixed(line.width);
    let breadth = if width < NARROW {
        Breadth::Narrow
    } else if width < WIDE {
        Breadth::Middle
    } else {
        Breadth::Wide
    };
    along(path, line, (width, breadth), Edges { left, top, right, bottom })
}

/// The areas a line of some width is shown as on the screen, in pixels.
pub(super) fn shown(path: &Path, line: Line<'_>, frame: Edges) -> Vec<Path> {
    let pieces = along(path, line, (whole(super::fixed(line.width)), Breadth::Screen), frame);
    pieces.into_iter().filter_map(|piece| if let Piece::Area(area) = piece { Some(area) } else { None }).collect()
}

fn along(path: &Path, line: Line<'_>, (width, breadth): (i64, Breadth), frame: Edges) -> Vec<Piece> {
    let lengths: Vec<_> = line.dashes.iter().map(|&len| super::fixed(len)).collect();
    let mut dashing = lengths.first().filter(|_| lengths.iter().sum::<i64>() > 0).map(|&left| Dashing { lengths: &lengths, which: 0, left });
    let mut corners = path.places(Grain::Close(breadth.close()));
    if path.closed {
        corners = from_the_top(&corners, breadth);
    }
    corners.dedup();
    pieces(&corners, path.closed, line, (width, breadth), &mut dashing, frame)
}

/// The same of a straight line that is not whole in its frame.
pub(in super::super) fn cut_line(ends: [Spot; 2], line: Line<'_>, [left, top, right, bottom]: [i64; 4]) -> Vec<Piece> {
    pieces(&ends, false, line, (super::fixed(line.width), Breadth::Narrow), &mut None, Edges { left, top, right, bottom })
}

/// A closed line begins where it reaches its highest place first.
fn from_the_top(corners: &[Spot], breadth: Breadth) -> Vec<Spot> {
    let ends = if corners.first() == corners.last() { &corners[1..] } else { corners };
    let mut turned = ends.to_vec();
    if ends.len() == corners.len() {
        // The step back to its start comes last.
        turned.rotate_left(1);
    }
    let first = (0..turned.len()).min_by_key(|&n| breadth.row(turned[n].y)).unwrap_or(0);
    turned.rotate_left(first);
    turned
}

fn pieces(corners: &[Spot], closed: bool, line: Line<'_>, (width, breadth): (i64, Breadth), dashing: &mut Option<Dashing<'_>>, frame: Edges) -> Vec<Piece> {
    let mut broad = Broad { width, breadth, cap: line.cap, join: line.join, frame, pieces: Vec::new() };
    let (&[first, second, ref rest @ ..], limit) = (corners, super::DASHES) else {
        if let (&[at], Cap::Square | Cap::Round) = (corners, line.cap) {
            let along = broad.begin(at, Spot { x: at.x + ONE, y: at.y });
            broad.end(along, at);
        }
        return broad.pieces;
    };
    let mut last = second;
    let mut joint = broad.starts(first, second, dashing);
    let again: &[_] = if closed { &[first, second] } else { &[] };
    for &next in rest.iter().chain(again) {
        joint = broad.goes(joint, [last, next], dashing);
        last = next;
        if broad.pieces.len() > limit {
            return broad.pieces;
        }
    }
    if !closed {
        broad.ends(joint, last, dashing);
    }
    broad.pieces
}

impl Broad {
    /// Goes on from a place, or from where the gap there ends.
    fn starts(&self, at: Spot, next: Spot, dashing: &mut Option<Dashing<'_>>) -> Option<Joint> {
        let Some(dashing) = dashing.as_mut().filter(|dashing| dashing.gap()) else { return Some(self.begin(at, next)) };
        let way = next.minus(at);
        let len = length(way);
        if len < dashing.left {
            dashing.left -= len;
            return None;
        }
        let at = at.plus(way.unit().scaled(dashing.left));
        dashing.next();
        Some(self.begin(at, next))
    }

    /// Draws the dashes that end before a place. The last one goes on to it.
    fn dashes(&mut self, mut joint: Joint, to: Spot, dashing: &mut Option<Dashing<'_>>) -> Option<Joint> {
        let mut rest = length(to.minus(joint.at));
        while let Some(dash) = dashing {
            if rest < dash.left {
                dash.left -= rest;
                break;
            }
            if self.pieces.len() > super::DASHES {
                return None;
            }
            let at = joint.at.plus(joint.direction.scaled(dash.left));
            self.end(joint, at);
            rest -= dash.left;
            dash.next();
            rest -= dash.left;
            joint = self.starts(at, to, dashing)?;
        }
        Some(joint)
    }

    fn goes(&mut self, joint: Option<Joint>, [at, next]: [Spot; 2], dashing: &mut Option<Dashing<'_>>) -> Option<Joint> {
        match joint.and_then(|joint| self.dashes(joint, at, dashing)) {
            Some(joint) => Some(self.meet(joint, at, next)),
            None => self.starts(at, next, dashing),
        }
    }

    fn ends(&mut self, joint: Option<Joint>, to: Spot, dashing: &mut Option<Dashing<'_>>) {
        if let Some(joint) = joint.and_then(|joint| self.dashes(joint, to, dashing)) {
            self.end(joint, to);
        }
    }

    fn beside(&self, direction: Spot) -> Spot {
        beside(direction, self.width, if self.breadth == Breadth::Screen { SQUARED } else { ONE })
    }

    fn begin(&self, at: Spot, next: Spot) -> Joint {
        let direction = next.minus(at).unit();
        let side = self.beside(direction);
        let reach = half(Spot { x: -direction.x, y: -direction.y }, self.width);
        self.joint(Joint { at, direction, before: side, after: side, corner: Corner::Flat, turn: None, reach, cut: false })
    }

    /// Whether all that belongs to a joint is in the frame.
    fn joint(&self, joint: Joint) -> Joint {
        let reach = if self.cap == Cap::Flat || joint.turn.is_some() { Spot { x: 0, y: 0 } } else { joint.reach };
        let corner = match joint.corner {
            Corner::Flat => reach,
            Corner::Sharp(corner) | Corner::Round(corner, _) | Corner::Turned(corner) => corner,
        };
        let parts = [joint.before, joint.after, corner, reach];
        let across = parts.iter().map(|part| part.x.abs()).max().unwrap_or(0);
        let down = parts.iter().map(|part| part.y.abs()).max().unwrap_or(0);
        let Edges { left, right, top, bottom } = self.frame;
        let whole = left + across <= joint.at.x && joint.at.x < right - across && top + down <= joint.at.y && joint.at.y < bottom - down;
        Joint { cut: !whole, ..joint }
    }

    /// Draws a piece that nothing follows.
    fn end(&mut self, from: Joint, at: Spot) {
        let reach = half(from.direction, self.width);
        let to = self.joint(Joint { at, before: from.after, corner: Corner::Flat, turn: None, reach, ..from });
        self.piece(from, to);
    }

    /// Draws a piece as far as the next one goes on.
    fn meet(&mut self, from: Joint, at: Spot, next: Spot) -> Joint {
        const SAME: i64 = 100;
        let direction = next.minus(at).unit();
        let after = self.beside(direction);
        let turns = times(from.direction.x, direction.y) - times(direction.x, from.direction.y);
        let turn = match turns {
            1.. => Turn::Right,
            ..=-1 => Turn::Left,
            0 if super::apart(from.direction, direction) < SAME => Turn::Straight,
            0 => Turn::Back,
        };
        let corner = match (self.join, turn) {
            (Join::Corner, Turn::Left | Turn::Right) => Corner::Sharp(meeting([from.direction, direction], [from.after, after], turns)),
            (Join::Cut, _) if self.breadth == Breadth::Screen => Corner::Flat,
            (Join::Cut, Turn::Left | Turn::Right) => rounded(meeting([from.direction, direction], [from.after, after], turns), [from.after, after]),
            (Join::Cut, Turn::Back) => Corner::Turned(Spot { x: 0, y: 0 }),
            (Join::Corner, Turn::Back) | (_, Turn::Straight) => Corner::Flat,
        };
        let mut to = self.joint(Joint { at, direction, before: from.after, after, corner, turn: Some(turn), reach: Spot { x: 0, y: 0 }, cut: false });
        // Where it goes on out of the frame counts too.
        to.cut |= !self.frame.holds(next);
        self.piece(from, to);
        to
    }

    fn area(&mut self, start: Spot, steps: Vec<Step>) {
        let corners = Path { start, steps, closed: false }.bends(Grain::Close(self.breadth.close()));
        self.pieces.push(Piece::Area(self.frame.outline(corners)));
    }

    fn piece(&mut self, from: Joint, to: Joint) {
        let past = from.direction.scaled(self.breadth.past());
        let [mut start, mut end] = [from.at.minus(past), to.at.plus(past)];
        if matches!(self.breadth, Breadth::Wide | Breadth::Screen) || from.cut || to.cut {
            for (joint, end) in [(from, &mut start), (to, &mut end)] {
                if joint.turn.is_none() && self.cap == Cap::Square {
                    *end = end.plus(joint.reach);
                }
            }
            // Its sides turn over where one goes on in another quarter.
            let over = |a: i64, b: i64| match self.breadth {
                Breadth::Screen => a >= 0 && b < 0 || a < 0 && b > 0,
                Breadth::Narrow | Breadth::Middle | Breadth::Wide => a < NEAR && b > -NEAR || b < NEAR && a > -NEAR,
            };
            if over(to.before.x, to.after.x) || over(to.before.y, to.after.y) {
                let steps = self.sides(from, to, [start, end], Vec::new());
                self.area(start.plus(from.after), steps);
                self.notch(to);
            } else {
                let more = self.beyond(from, to, end);
                let steps = self.sides(from, to, [start, end], more);
                self.area(start.plus(from.after), steps);
            }
            return;
        }
        self.notch(to);
        for (joint, end) in [(from, &mut start), (to, &mut end)] {
            match self.cap {
                _ if joint.turn.is_some() => {}
                Cap::Square => *end = end.plus(joint.reach),
                Cap::Round => self.round(*end, length(joint.reach)),
                Cap::Flat => {}
            }
        }
        self.pieces.push(Piece::Line([start, end]));
    }

    /// A round end, all around.
    fn round(&mut self, at: Spot, half: i64) {
        let place = |x: i64, y: i64| Spot { x: at.x + x * half, y: at.y + y * half };
        let steps = [(1, 1, 1, 0), (1, -1, 0, -1), (-1, -1, -1, 0), (-1, 1, 0, 1)].map(|(a, b, x, y)| Step::Conic(place(a, b), place(x, y), QUARTER));
        self.area(place(0, 1), steps.to_vec());
    }

    /// Around a piece, from one side of its beginning on, with what belongs to
    /// its end.
    fn sides(&self, from: Joint, to: Joint, [start, end]: [Spot; 2], more: Vec<Step>) -> Vec<Step> {
        let mut steps = Vec::new();
        if from.turn.is_none() && self.cap == Cap::Round {
            steps.extend(half_round(start, from.after, from.reach));
        } else {
            steps.push(Step::Line(start.minus(from.after)));
        }
        steps.push(Step::Line(end.minus(to.before)));
        steps.extend(more);
        if to.turn.is_none() && self.cap == Cap::Round {
            steps.extend(half_round(end, Spot { x: -to.before.x, y: -to.before.y }, to.reach));
        } else {
            steps.push(Step::Line(end.plus(to.before)));
        }
        steps
    }

    /// A way from a joint to the side of its notch.
    fn out(to: Joint, way: Spot) -> Spot {
        if to.turn == Some(Turn::Left) { to.at.plus(way) } else { to.at.minus(way) }
    }

    /// What fills the notch, where it is part of the piece before it.
    fn beyond(&self, from: Joint, to: Joint, end: Spot) -> Vec<Step> {
        const NONE: i64 = 10;
        let Some(turn) = to.turn else { return Vec::new() };
        let [first, second] = [to.before, to.after].map(|side| Self::out(to, side));
        let way = second.minus(first);
        let along = if length(way) < NONE { from.direction } else { way.unit() }.scaled(self.breadth.past());
        let (first, second) = (first.minus(along), second.plus(along));
        // It goes there from the middle, or back.
        let ends = |steps: Vec<Step>| match turn {
            Turn::Left => [Step::Line(end), Step::Line(second)].into_iter().chain(steps).collect(),
            Turn::Right => steps.into_iter().chain([Step::Line(second), Step::Line(end)]).collect(),
            Turn::Straight | Turn::Back => steps,
        };
        let out = |way: Spot| if turn == Turn::Left { end.plus(way) } else { end.minus(way) };
        match (to.corner, turn) {
            (Corner::Flat, _) => ends(Vec::new()),
            (Corner::Sharp(corner), _) => ends(vec![Step::Line(out(corner))]),
            (Corner::Round(corner, sharpness), Turn::Left) => ends(vec![curve(out(corner), first, sharpness)]),
            (Corner::Round(corner, sharpness), _) => vec![curve(out(corner), second, sharpness), Step::Line(end)],
            (Corner::Turned(reach), _) => half_round(end, Spot { x: -to.before.x, y: -to.before.y }, reach).to_vec(),
        }
    }

    fn notch(&mut self, to: Joint) {
        let [mut first, mut second] = [to.before, to.after].map(|side| Self::out(to, side));
        let end = second;
        if self.breadth == Breadth::Middle {
            let past = second.minus(first).unit().scaled(PAST);
            (first, second) = (first.minus(past), second.plus(past));
        }
        let mut steps = vec![Step::Line(first)];
        match to.corner {
            Corner::Flat => {}
            Corner::Sharp(corner) => steps.push(Step::Line(Self::out(to, corner))),
            Corner::Round(corner, sharpness) => steps.push(curve(Self::out(to, corner), end, sharpness)),
            Corner::Turned(reach) => steps.extend(half_round(to.at, Spot { x: -to.before.x, y: -to.before.y }, reach)),
        }
        steps.push(Step::Line(second));
        self.area(to.at, steps);
    }
}

fn curve(control: Spot, end: Spot, sharpness: i64) -> Step {
    Step::Conic(control, end, sharpness as f32 / ONE as f32)
}

/// A notch between two sides that is nearly flat stays so.
fn rounded(corner: Spot, [before, after]: [Spot; 2]) -> Corner {
    let middle = length(Grain::Close(CLOSE).middle(before, after));
    let high = length(corner) - middle;
    if high > NEAR {
        Corner::Round(corner, ratio(length(before) / 2 + length(after) / 2 - middle, high))
    } else {
        Corner::Flat
    }
}
