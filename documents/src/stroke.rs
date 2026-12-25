//! Lines as the workstation draws them: solid, broken in several ways or
//! double, each a row of filled rectangles.

/// Black, in the table of colors every document has.
pub(super) const BLACK: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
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
    /// The rectangles of a line that goes `len` points from a point.
    pub fn line(&self, x: i32, y: i32, direction: Direction, len: i32) -> Vec<Area> {
        let width = self.width;
        // Its parts: how far from the line, and from where to where along it.
        let parts: Vec<(i32, i32, i32)> = match self.pattern {
            Pattern::Solid => vec![(-(width / 2), 0, len)],
            Pattern::Double => [-(width * 3 / 2), -(width * 3 / 2) + 2 * width].map(|side| (side, 0, len)).to_vec(),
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
    /// at the corners.
    pub fn around(&self, area: Area) -> Vec<Area> {
        let half = self.width / 2;
        let Area { x, y, width, height } = area;
        [
            (x - half, y, Direction::Across, width),
            (x - half, y + height, Direction::Across, width),
            (x, y - half, Direction::Down, height),
            (x + width, y - half, Direction::Down, height),
        ].into_iter().flat_map(|(x, y, direction, len)| self.line(x, y, direction, len + 2 * half)).collect()
    }
}
