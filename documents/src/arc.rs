//! Parts of an ellipse as Pro Illustrator cuts them into conics: at the ends
//! of the axes.

type Point = [f32; 2];

/// How an arc goes round, counted by the quarters of `Arc::ends`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    Up,
    Down,
}

/// Which part of a quarter an arc covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// From where the arc begins to an axis.
    First,
    /// From an axis to where the arc ends.
    Last,
    /// All of the arc.
    Within,
}

/// What the program has for the sharpness of a quarter of a circle.
pub(super) const QUARTER: f32 = 0.414_213;

/// An ellipse that touches the sides of a parallelogram.
pub(super) struct Arc {
    way: Way,
    middle: Point,
    /// The parallelogram's corners by quarter.
    corners: [Point; 4],
    /// Halves of its sides, on which the ellipse is a circle around zero.
    across: Point,
    down: Point,
    /// Where it touches the parallelogram first.
    axes: [Point; 2],
    root: fn(f32) -> f32,
    /// Whether a place a digit beside an axis is on it.
    lenient: bool,
}

/// Whether a number is less than a power of two.
fn tiny(number: f32, power: i32) -> bool {
    number.abs() < 2.0_f32.powi(power)
}

/// A square root is made better no more often than this.
const MOST_STEPS: u32 = 12;

/// A square root as the workstation finds it, by Newton's steps until one is
/// tiny. It can be the number beside the nearest.
pub(super) fn root(square: f32) -> f32 {
    const TINY: i32 = -24;
    if square <= 0.0 {
        return 0.0;
    }
    // Half of its exponent makes the first guess.
    let power = square.log2().floor();
    let mut root = square / 2.0_f32.powi((power / 2.0).ceil() as i32);
    for _ in 0..MOST_STEPS {
        let step = (root * root - square) / (2.0 * root);
        root -= step;
        if tiny(step / root, TINY) {
            break;
        }
    }
    root
}

/// A square root as GlobalView for X finds it for arcs, by Newton's steps until
/// the one before the last was near enough.
pub(super) fn root_by_x(square: f32) -> f32 {
    const NEAR: f32 = 1e-6;
    const FRACTION: u32 = 0x007F_FFFF;
    const BIAS: i32 = 127;
    if square <= 0.0 || !square.is_finite() {
        return 0.0;
    }
    // Half of its exponent makes the first guess.
    let bits = square.to_bits();
    let power = ((bits >> 23) as i32 - BIAS) / 2 + BIAS;
    let mut root = f32::from_bits(bits & FRACTION | (power as u32) << 23);
    for _ in 0..MOST_STEPS {
        let off = root * root - square;
        root -= off / (2.0 * root);
        if (off / square).abs() <= NEAR {
            break;
        }
    }
    root
}

fn plus(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}

fn between(a: Point, b: Point) -> Point {
    plus(a, b).map(|side| side / 2.0)
}

impl Arc {
    pub fn new([p, q, r]: [Point; 3], way: Way, root: fn(f32) -> f32) -> Self {
        let half = |a: Point, b: Point| [(a[0] - b[0]) / 2.0, (a[1] - b[1]) / 2.0];
        let (middle, across, down) = (between(p, r), half(q, p), half(q, r));
        Self {
            way,
            middle,
            corners: [q, p, [r[0] - q[0] + p[0], r[1] - q[1] + p[1]], r],
            across,
            down,
            axes: [plus(middle, across), plus(middle, down)],
            root,
            lenient: true,
        }
    }

    /// The same as ViewPoint finds it, by the middles of the parallelogram's
    /// sides. The last digits of its places are others, and a place just beside
    /// an axis is in the next quarter.
    pub fn by_middles(corners @ [p, q, r]: [Point; 3], way: Way) -> Self {
        let axes = [between(q, r), between(p, q)];
        let middle = between(p, r);
        let [across, down] = axes.map(|[x, y]| [x - middle[0], y - middle[1]]);
        Self { axes, across, down, lenient: false, ..Self::new(corners, way, root) }
    }

    /// A place as it lies on the circle.
    fn round(&self, at: Point) -> Point {
        let ([a, b], [c, d]) = (self.across, self.down);
        let all = a * d - b * c;
        let [x, y] = [at[0] - self.middle[0], at[1] - self.middle[1]];
        let mut unit = [d / all * x + -c / all * y, -b / all * x + a / all * y];
        const NEAR: i32 = -5;
        if !tiny(unit[0] * unit[0] + unit[1] * unit[1] - 1.0, NEAR) {
            let other = |of: f32, like: f32| (self.root)(1.0 - of * of).copysign(like);
            unit = match unit {
                [x, y] if x.abs() <= 1.0 => [x, other(x, y)],
                [x, y] if y.abs() <= 1.0 => [other(y, x), y],
                _ => [1.0, 0.0],
            };
        }
        unit
    }

    fn on(&self, [x, y]: Point) -> Point {
        let ([a, b], [c, d]) = (self.across, self.down);
        plus([a * x + c * y, b * x + d * y], self.middle)
    }

    /// Where a quarter begins and ends.
    fn ends(&self, quarter: usize) -> [Point; 2] {
        let far = self.corners[2];
        let axes = [self.axes[0], self.axes[1], plus(far, self.down), plus(far, self.across)];
        let ends = [axes[quarter], axes[(quarter + 1) % 4]];
        match self.way {
            Way::Up => ends,
            Way::Down => [ends[1], ends[0]],
        }
    }

    /// Gives the conics of an arc: control, end and sharpness.
    pub fn trace(&self, from: Point, to: Point, mut conic: impl FnMut(Point, Point, f32)) {
        const SAME: i32 = -20;
        let on_axis = |unit: Point| unit.map(|v| tiny(v, SAME));
        let whole = on_axis([from[0] - to[0], from[1] - to[1]]) == [true; 2];
        let (begin, end) = (self.round(from), self.round(to));
        let quarter = |[x, y]: Point| match [x, y].map(|v| v >= 0.0 || self.lenient && tiny(v, SAME)) {
            [true, true] => 0,
            [false, true] => 1,
            [false, false] => 2,
            [true, false] => 3,
        };
        let next = |quarter: usize| match self.way {
            Way::Up => (quarter + 1) % 4,
            Way::Down => (quarter + 3) % 4,
        };
        let last = quarter(end);
        // One that begins on an axis begins in the quarter that it goes into.
        let first = match (self.way, quarter(begin), on_axis(begin)) {
            (_, at, _) if !self.lenient => at,
            (Way::Down, at @ 3, [true, _]) | (Way::Down, at @ 0, [_, true]) | (Way::Up, at @ 1, [_, true]) | (Way::Up, at @ 0, [true, _]) => next(at),
            (_, at, _) => at,
        };
        if whole && self.lenient && on_axis(begin).contains(&true) {
            let mut at = first;
            for _ in 0..4 {
                conic(self.corners[at], self.ends(at)[1], QUARTER);
                at = next(at);
            }
            return;
        }
        let direct = !whole && first == last && {
            let (from, to) = (begin[1].abs(), end[1].abs());
            if (first % 2 == 0) == (self.way == Way::Down) { from > to } else { from < to }
        };
        if direct {
            return self.part(first, begin, end, to, Part::Within, &mut conic);
        }
        self.part(first, begin, end, to, Part::First, &mut conic);
        let mut at = next(first);
        while at != last {
            conic(self.corners[at], self.ends(at)[1], QUARTER);
            at = next(at);
        }
        self.part(at, end, end, to, Part::Last, &mut conic);
    }

    fn part(&self, quarter: usize, from: Point, to: Point, end: Point, part: Part, conic: &mut impl FnMut(Point, Point, f32)) {
        const EMPTY: i32 = -5;
        const NEAR: i32 = -16;
        let abs = |p: Point| p.map(f32::abs);
        let (mut a, mut b) = (abs(from), abs(to));
        let mut unit = a;
        if part == Part::Within {
            if b[1] > a[1] {
                (a, b) = (b, a);
            }
            unit = [a[0] * b[0] + a[1] * b[1], a[1] * b[0] - a[0] * b[1]];
        }
        // Whether the part lies at the axis that leads down.
        let steep = match part {
            Part::Within => false,
            Part::First => (quarter % 2 == 0) == (self.way == Way::Up),
            Part::Last => (quarter % 2 == 0) == (self.way == Way::Down),
        };
        if steep {
            unit.reverse();
        }
        let [cos, sin] = unit;
        let end = if part == Part::First { self.ends(quarter)[1] } else { end };
        if tiny(cos, NEAR) || tiny(1.0 - sin, NEAR) {
            // A whole quarter ends on its axis, a digit beside the given end.
            return conic(self.corners[quarter], self.ends(quarter)[1], QUARTER);
        }
        if tiny(sin, EMPTY) {
            if part == Part::Within {
                conic(end, end, 0.5);
            }
            return;
        }
        let (less, more) = (1.0 - cos, 1.0 + cos);
        let sharpness = ((self.root)(more * 2.0) - more) / less;
        let mut control = [1.0, sin - cos * less / sin];
        if steep {
            control.reverse();
        }
        if part == Part::Within {
            let [x, y] = control;
            control = [x * b[0] - y * b[1], x * b[1] + y * b[0]];
            // The control of a short part can fall inside of the ellipse.
            if b[0] > control[0] && (a[1] - b[1]) / (a[0] - b[0]) * (control[0] - b[0]) > control[1] - b[1] {
                control = between(a, b);
            }
        }
        if matches!(quarter, 1 | 2) {
            control[0] = -control[0];
        }
        if matches!(quarter, 2 | 3) {
            control[1] = -control[1];
        }
        conic(self.on(control), end, sharpness);
    }
}
