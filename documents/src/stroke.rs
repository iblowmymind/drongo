//! Lines as the workstation draws them: solid, broken in several ways or
//! double, each a row of filled rectangles.

use super::text::Form;

/// Black, in the table of colors every document has.
pub(super) const BLACK: u16 = 1;
pub(super) const WHITE: u16 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub fn corner(self) -> (i32, i32) {
        (self.x, self.y)
    }

    /// The part that is also in another area.
    pub fn within(self, other: Area) -> Area {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = (self.x + self.width).min(other.x + other.width);
        let bottom = (self.y + self.height).min(other.y + other.height);
        Area { x, y, width: (right - x).max(0), height: (bottom - y).max(0) }
    }

    /// What a larger area has around this one: above and below it as wide as
    /// the larger, then left and right of it.
    pub fn around(self, larger: Area) -> [Area; 4] {
        let [right, bottom] = [self.x + self.width, self.y + self.height];
        [
            Area { height: self.y - larger.y, ..larger },
            Area { y: bottom, height: larger.y + larger.height - bottom, ..larger },
            Area { x: larger.x, width: self.x - larger.x, ..self },
            Area { x: right, width: larger.x + larger.width - right, ..self },
        ]
    }

    /// The same with so much more on every side.
    pub fn wider(self, by: i32) -> Area {
        Area { x: self.x - by, y: self.y - by, width: self.width + 2 * by, height: self.height + 2 * by }
    }

    /// Whether it does not even touch another.
    pub fn misses(self, other: Area) -> bool {
        let beside = |at: i32, len: i32, first: i32, all: i32| at > first + all || at + len < first;
        beside(self.x, self.width, other.x, other.width) || beside(self.y, self.height, other.y, other.height)
    }

    pub fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pattern {
    Solid,
    Dashed,
    Dotted,
    Double,
    /// Dashes with a dot between them.
    Broken,
}

/// How a line is drawn. A double line's width is that of each of its two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Stroke {
    pub width: i32,
    pub pattern: Pattern,
    /// In the document's table of colors.
    pub color: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    Across,
    Down,
}

/// Where the dashes of a line begin and end: the first and last take what
/// is left over, but are no shorter than `shortest`.
fn dashes(len: i32, dash: i32, gap: i32, shortest: i32) -> Vec<(i32, i32)> {
    if 2 * shortest + gap > len {
        return vec![(0, len)];
    }
    if 2 * dash + gap > len {
        let first = (len - gap) / 2;
        return vec![(0, first), (first + gap, len)];
    }
    let step = dash + gap;
    let steps = (len - dash) / step;
    let first = (2 * dash + (len - dash - steps * step)) / 2;
    let middle = (0..steps - 1).map(|i| first + gap + i * step).map(|from| (from, from + dash));
    let last = first + gap + (steps - 1) * step;
    std::iter::once((0, first)).chain(middle).chain([(last, len)]).collect()
}

impl Stroke {
    /// How thick it is altogether.
    pub fn thickness(&self) -> i32 {
        if self.pattern == Pattern::Double { 3 * self.width } else { self.width }
    }

    /// Every other pixel of one row.
    pub fn is_thin_and_dotted(&self) -> bool {
        self.pattern == Pattern::Dotted && self.width == 1
    }

    /// The rectangles of a line that goes `len` points from a point.
    pub fn line(&self, x: i32, y: i32, direction: Direction, len: i32, form: Form) -> Vec<Area> {
        let width = self.width;
        // Its parts: how far from the line, and from where to where along it.
        let parts: Vec<(i32, i32, i32)> = match self.pattern {
            Pattern::Solid => vec![(-(width / 2), 0, len)],
            Pattern::Double => [-(width * 3 / 2), -(width * 3 / 2) + 2 * width].map(|side| (side, 0, len)).to_vec(),
            // Every other pixel of a page, counted from its corner, or on Star
            // from the pixel beside it: the corner of the screen.
            Pattern::Dotted if self.is_thin_and_dotted() => (0..len).filter(|at| (x + y + at) % 2 == i32::from(form == Form::Star)).map(|at| (0, at, at + 1)).collect(),
            Pattern::Dotted => Self::beside(width, dashes(len, width, 2 * width, width)),
            Pattern::Dashed => Self::beside(width, dashes(len, 4 * width, 2 * width, 4 * width)),
            Pattern::Broken => {
                let ends = dashes(len, 4 * width, 5 * width, 3 * width);
                let dots = ends.iter().skip(1).map(|&(from, _)| (from - 3 * width, from - 2 * width)).collect();
                [Self::beside(width, ends), Self::beside(width, dots)].concat()
            }
        };
        parts.into_iter().map(|(side, from, to)| match direction {
            Direction::Across => Area { x: x + from, y: y + side, width: to - from, height: width },
            Direction::Down => Area { x: x + side, y: y + from, width, height: to - from },
        }).collect()
    }

    fn beside(width: i32, parts: Vec<(i32, i32)>) -> Vec<(i32, i32, i32)> {
        parts.into_iter().map(|(from, to)| (-(width / 2), from, to)).collect()
    }

    /// The four lines around an area, centered on its edges and meeting
    /// at the corners. A double line has squares at its outer corners.
    pub fn around(&self, area: Area, form: Form) -> Vec<Area> {
        let mut parts = self.meeting(area, form);
        if self.pattern != Pattern::Double {
            return parts;
        }
        let out = self.width * 3 / 2;
        for x in [area.x - out, area.x + area.width - out + 2 * self.width] {
            for y in [area.y - out, area.y + area.height - out + 2 * self.width] {
                parts.push(Area { x, y, width: self.width, height: self.width });
            }
        }
        parts
    }

    /// The same around a table: its lines are longer by twice half their
    /// width, and the dashes of all count from above or from the left.
    pub fn around_table(&self, area: Area, form: Form) -> Vec<Area> {
        let more = 2 * (self.width / 2);
        let begin = Area { x: area.x - self.width / 2, y: area.y - self.width / 2, ..area };
        [
            self.line(begin.x, area.y, Direction::Across, area.width + more, form),
            self.line(begin.x, area.y + area.height, Direction::Across, area.width + more, form),
            self.line(area.x + area.width, begin.y, Direction::Down, area.height + more, form),
            self.line(area.x, begin.y, Direction::Down, area.height + more, form),
        ].concat()
    }

    /// Four lines around an area, each longer than its side by its width.
    /// The dashes of the lower and the left one count from their other end.
    fn meeting(&self, area: Area, form: Form) -> Vec<Area> {
        let half = self.width / 2;
        let even = self.is_thin_and_dotted();
        let Area { x, y, width, height } = area;
        [
            (x - half, y, Direction::Across, width, false),
            (x - half, y + height, Direction::Across, width, !even),
            (x, y - half, Direction::Down, height, !even),
            (x + width, y - half, Direction::Down, height, false),
        ].into_iter().flat_map(|(x, y, direction, len, back)| {
            let len = len + self.width;
            self.line(x, y, direction, len, form).into_iter().map(move |a| match (back, direction) {
                (true, Direction::Across) => Area { x: 2 * x + len - a.x - a.width, ..a },
                (true, Direction::Down) => Area { y: 2 * y + len - a.y - a.height, ..a },
                (false, _) => a,
            })
        }).collect()
    }

    /// The border of a button: a line along its edge with its corners cut.
    pub fn button(&self, area: Area, form: Form) -> Vec<Area> {
        if self.pattern != Pattern::Solid {
            return self.around(area, form);
        }
        let line = self.width;
        let Area { x, y, width, height } = area;
        let cut = (width.min(height) / 8).max(4);
        (0..height).flat_map(|row| {
            // Counted from the nearer edge, as the two halves mirror.
            let from_edge = row.min(height - 1 - row);
            // A line with a middle has its upper corners cut a row less.
            let cut = if row == from_edge { cut - line % 2 } else { cut };
            let begin = (cut - from_edge).max(0);
            let end = if from_edge < line { (width + 1) / 2 } else { (cut + line + 1 - from_edge).max(line) };
            let across = |x, width| Area { x, y: y + row, width, height: 1 };
            [across(x + begin, end - begin), across(x + width - end, end - begin)]
        }).collect()
    }
}
