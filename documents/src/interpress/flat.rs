//! What GlobalView for X makes of a path before it prints it: straight lines
//! only, and nothing of them outside of the window.
use super::super::nib::root;

/// In micas.
pub(super) type Place = [f32; 2];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Step {
    /// Another part begins here.
    Start(Place),
    Line(Place),
    /// A Bézier curve by its two control points and its end.
    Curve([Place; 3]),
}

/// The left upper and the right lower corner of what can be seen.
pub(super) type Window = [Place; 2];

/// A line through these places.
pub(super) type Part = Vec<Place>;

/// Farther than any page.
const FAR: f32 = 2_147_483_648.0;
/// How far from a curve's middle its lines may be.
const NEAR: f32 = 10.0;
/// The most often a curve is halved.
const HALVINGS: u8 = 16;

fn middle(a: Place, b: Place) -> Place {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
}

fn apart(a: Place, b: Place) -> f32 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs()
}

/// The Bézier curves that stand for a conic section.
pub(super) fn conic([a, b, c]: [Place; 3], sharpness: f32, curve: &mut impl FnMut([Place; 3])) {
    const PARABOLA: std::ops::RangeInclusive<f32> = 0.4641..=0.533;
    const SHARPEST: f32 = 0.99999;
    /// Four thirds, a little short.
    const THIRDS: f32 = 1.333_333;
    let toward = |from: Place, by: f32| [0, 1].map(|i| (b[i] - from[i]) * by + from[i]);
    if PARABOLA.contains(&sharpness) {
        let by = THIRDS * sharpness;
        return curve([toward(a, by), toward(c, by), c]);
    }
    let half = [0, 1].map(|i| (a[i] + c[i]) * 0.5);
    let on = toward(half, sharpness);
    let next = (1.0 / (1.0 + root((1.0 - sharpness) * 2.0))).min(SHARPEST);
    conic([a, toward(a, sharpness), on], next, curve);
    conic([on, toward(c, sharpness), c], next, curve);
}

/// Where the lines go that stand for a curve. All of these places are whole.
fn straight(from: Place, [a, b, to]: [Place; 3], near: f32, halvings: u8, line: &mut impl FnMut(Place)) {
    let [first, second, third] = [middle(from, a), middle(a, b), middle(b, to)];
    let (left, right) = (middle(first, second), middle(second, third));
    let half = middle(left, right);
    if halvings == 0 || near > apart(middle(from, b), a) && near > apart(middle(a, to), b) {
        [half, to].map(|at| at.map(f32::round_ties_even)).into_iter().for_each(line);
        return;
    }
    straight(from, [first, left, half], near, halvings - 1, line);
    straight(half, [right, third, to], near, halvings - 1, line);
}

/// The corners of a path, each with whether a part begins there.
fn corners(path: &[Step], near: f32, mut corner: impl FnMut(Place, bool)) {
    let mut at = [0.0; 2];
    for &step in path {
        match step {
            Step::Start(to) => corner(to, true),
            Step::Line(to) => corner(to, false),
            Step::Curve(curve) => straight(at, curve, near, HALVINGS, &mut |to| corner(to, false)),
        }
        at = match step {
            Step::Start(to) | Step::Line(to) | Step::Curve([.., to]) => to,
        };
    }
}

fn inside([x, y]: Place, [first, last]: Window) -> bool {
    first[0] <= x && first[1] <= y && x <= last[0] && y <= last[1]
}

/// Along one side of the window: when a line comes in and goes out, in parts of
/// its length, and where.
struct Crossing {
    enters: f32,
    leaves: f32,
    entry: f32,
    exit: f32,
}

impl Crossing {
    fn new(from: f32, way: f32, first: f32, last: f32) -> Crossing {
        let (entry, exit) = if way > 0.0 || way == 0.0 && from > last { (first, last) } else { (last, first) };
        if way == 0.0 {
            return Crossing { enters: -FAR, leaves: if (first..=last).contains(&from) { FAR } else { -FAR }, entry, exit };
        }
        Crossing { enters: (entry - from) / way, leaves: (exit - from) / way, entry, exit }
    }
}

/// The corners of an area as far as it is in the window, after Liang and
/// Barsky: of a side outside, the corners of the window it goes around stay.
fn cut_side(from: Place, to: Place, window: Window, mut corner: impl FnMut(Place)) {
    let way = [to[0] - from[0], to[1] - from[1]];
    let [x, y] = [0, 1].map(|axis| Crossing::new(from[axis], way[axis], window[0][axis], window[1][axis]));
    let (first_out, last_out) = if y.leaves > x.leaves { (x.leaves, y.leaves) } else { (y.leaves, x.leaves) };
    if last_out <= 0.0 {
        return;
    }
    let last_in = if y.enters > x.enters { y.enters } else { x.enters };
    if last_in > first_out {
        if first_out > 0.0 && first_out <= 1.0 {
            corner(if y.enters > x.enters { [x.exit, y.entry] } else { [x.entry, y.exit] });
        }
    } else if first_out > 0.0 && last_in <= 1.0 {
        if last_in > 0.0 {
            corner(if x.enters > y.enters { [x.entry, from[1] + x.enters * way[1]] } else { [from[0] + y.enters * way[0], y.entry] });
        }
        corner(if first_out < 1.0 {
            if y.leaves > x.leaves { [x.exit, from[1] + x.leaves * way[1]] } else { [from[0] + y.leaves * way[0], y.exit] }
        } else {
            to
        });
    }
    if last_out <= 1.0 {
        corner([x.exit, y.exit]);
    }
}

/// The outlines that are filled for a path.
pub(super) fn outlines(path: &[Step], window: Window, near: f32) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    let mut last = None;
    corners(path, near, |at, begins| {
        let mut put = |corner: Place| match parts.last_mut() {
            Some(part) if !begins => part.push(corner),
            _ => parts.push(vec![corner]),
        };
        match last {
            Some(from) => cut_side(from, at, window, &mut put),
            None if inside(at, window) => put(at),
            None => {}
        }
        last = Some(at);
    });
    parts.retain(|part| part.len() > 1);
    parts
}

/// The part of a straight line that is seen. GlobalView cuts it as the side of
/// an area. Where that also gives a corner of the window, its master is
/// damaged, and ours has the line alone.
pub(super) fn vector([from, to]: [Place; 2], window: Window) -> Option<[Place; 2]> {
    let mut places: Vec<Place> = inside(from, window).then_some(from).into_iter().collect();
    cut_side(from, to, window, |corner| places.push(corner));
    <[Place; 2]>::try_from(places).ok()
}

/// Where a line crosses one side of the window, given by its axis and corner.
/// It is reckoned from the nearer end.
fn crossing(a: Place, b: Place, axis: usize, side: f32) -> Place {
    let other = 1 - axis;
    let (low, high) = if a[axis] > b[axis] { (b, a) } else { (a, b) };
    let slope = (high[other] - low[other]) / (high[axis] - low[axis]);
    let (before, after) = (side - low[axis], high[axis] - side);
    let mut at = [side; 2];
    at[other] = if after > before { low[other] + slope * before } else { high[other] - slope * after };
    at
}

/// The lines that are drawn for a path.
pub(super) fn lines(path: &[Step], window: Window, near: f32) -> Vec<Part> {
    const SIDES: [(usize, usize); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)];
    let mut parts: Vec<Part> = Vec::new();
    // Whether the line is outside, where the next place begins a part.
    let (mut lost, mut last) = (true, [0.0; 2]);
    corners(path, near, |at, begins| {
        let mut put = |corner: Place, begins: bool| match parts.last_mut() {
            Some(part) if !begins => part.push(corner),
            _ => parts.push(vec![corner]),
        };
        if begins {
            lost = !inside(at, window);
            if !lost {
                put(at, true);
            }
        } else {
            for (axis, end) in SIDES {
                let side = window[end][axis];
                let within = |place: Place| if end == 0 { side <= place[axis] } else { place[axis] <= side };
                if within(last) != within(at) {
                    let on = crossing(last, at, axis, side);
                    if inside(on, window) {
                        put(on, lost);
                        lost = false;
                    }
                }
            }
            if inside(at, window) {
                put(at, lost);
                lost = false;
            } else {
                lost = true;
            }
        }
        last = at;
    });
    parts.retain(|part| part.len() > 1);
    parts
}

/// A path as it is being made, and what is seen of it.
pub(super) struct Flat {
    steps: Vec<Step>,
    pub window: Window,
}

impl Default for Flat {
    /// Without any window.
    fn default() -> Flat {
        Flat { steps: Vec::new(), window: [[-FAR; 2], [FAR; 2]] }
    }
}

impl Flat {
    pub fn go(&mut self, step: Step) {
        self.steps.push(step);
    }

    /// Only this area is seen, by its corner and size.
    pub fn see(&mut self, [x, y, width, height]: [f32; 4]) {
        self.window = [[x, y], [x + width, y + height]];
    }

    /// The path as lines, unless there is none.
    pub fn lines(&mut self) -> Option<Vec<Part>> {
        let steps = std::mem::take(&mut self.steps);
        (!steps.is_empty()).then(|| lines(&steps, self.window, NEAR))
    }

    /// The path as the edge of an area.
    pub fn outlines(&mut self) -> Vec<Part> {
        outlines(&std::mem::take(&mut self.steps), self.window, NEAR)
    }
}
