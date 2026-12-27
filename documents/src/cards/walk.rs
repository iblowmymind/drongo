//! The pixels lines, circles, ellipses and curves go through, one after
//! another, and which of them the dashes of a broken line leave out. On paper
//! the same steps are taken in micas.

pub(super) type Spot = (i32, i32);

/// How a line is drawn, by its number in a stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    None,
    Solid,
    Dashed,
    Dotted,
    Double,
    DashedAndDotted,
}

impl Style {
    pub fn of(number: u16) -> Style {
        match number {
            1 => Style::Solid,
            2 => Style::Dashed,
            3 => Style::Dotted,
            4 => Style::Double,
            5 => Style::DashedAndDotted,
            _ => Style::None,
        }
    }

    /// Where the first dash ends, the second begins and ends, and the next
    /// ones begin again, in widths of the line.
    pub fn dashes(self) -> Option<[i32; 4]> {
        match self {
            Style::Dashed => Some([4, 6, 6, 6]),
            Style::Dotted => Some([1, 3, 3, 3]),
            Style::DashedAndDotted => Some([4, 6, 7, 9]),
            Style::None | Style::Solid | Style::Double => None,
        }
    }
}

/// A pixel of a broken line: the first of a dash, its last, or another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    Begins,
    Ends,
    On,
}

/// How far two spots are from each other.
pub(super) fn distance(a: Spot, b: Spot) -> i32 {
    f64::from(a.0 - b.0).hypot(f64::from(a.1 - b.1)).round_ties_even() as i32
}

/// The middle between two numbers, as the workstation divides.
fn half(sum: i32) -> i32 {
    sum / 2
}

/// A straight line, with both of its ends.
pub(super) fn line(from: Spot, to: Spot) -> Vec<Spot> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let (across, down) = (dx.abs(), dy.abs());
    let (long, short) = (across.max(down), across.min(down));
    let mut over = long / 2;
    let (mut x, mut y) = from;
    (0..=long)
        .map(|_| {
            let at = (x, y);
            over += short;
            let step = over >= long && long > 0;
            if step {
                over -= long;
            }
            if across >= down || step {
                x += dx.signum();
            }
            if across < down || step {
                y += dy.signum();
            }
            at
        })
        .collect()
}

/// An ellipse around 0 from its right end on, all the way around, with y
/// growing first. Large ones overflow as they do on the workstation.
fn round(across: i32, down: i32) -> Vec<Spot> {
    /// The most steps, which are more than any ellipse on a page takes.
    const MOST: usize = 1 << 18;
    if across == 0 {
        return line((0, -down), (0, down));
    }
    if down == 0 {
        return line((-across, 0), (across, 0));
    }
    let (wide, high) = if across == down {
        (1, 1)
    } else {
        const LARGE: i32 = 650;
        let most = across.abs().max(down.abs());
        let by = if most > LARGE { (most + LARGE) / LARGE } else { 1 };
        ((across / by).pow(2), (down / by).pow(2))
    };
    if across != down && (wide < 2 || high < 2) {
        return Vec::new();
    }
    let error = |from: i32, weight: i32, at: i32, way: i32| at.wrapping_mul(2).wrapping_mul(way).wrapping_add(1).wrapping_mul(weight).wrapping_add(from);
    let (mut x, mut y, mut off) = (across, 0, 0);
    let mut spots = Vec::new();
    while spots.is_empty() || !(y == 0 && x > 0) {
        if across == down && spots.len() > 1 && (x, y) == (across, 0) || spots.len() > MOST {
            break;
        }
        spots.push((x, y));
        let (left, along) = (if y < 0 { 1 } else { -1 }, if x < 0 { -1 } else { 1 });
        let (by_x, by_y) = (error(off, high, x, left), error(off, wide, y, along));
        let both = by_x.wrapping_add(by_y).wrapping_sub(off);
        let (a, b, c) = (by_x.wrapping_abs(), by_y.wrapping_abs(), both.wrapping_abs());
        if c < a && c < b {
            (x, y, off) = (x + left, y + along, both);
        } else if c >= a && a <= b {
            (x, off) = (x + left, by_x);
        } else {
            (y, off) = (y + along, by_y);
        }
    }
    spots
}

/// The first quarter of an ellipse around 0, from its right end to its
/// lowest spot. The others are drawn by turning it over.
pub(super) fn quarter(across: i32, down: i32) -> Vec<Spot> {
    let mut spots = round(across, down);
    if across != 0 && down != 0 {
        let end = spots.iter().position(|spot| spot.0 == 0).map_or(spots.len(), |at| at + 1);
        spots.truncate(end);
    }
    spots
}

/// A number with its fraction in the lower half.
type Fixed = i64;
const ONE: Fixed = 1 << 16;

/// Three of them: a spot times its weight, and the weight.
type Weighed = [Fixed; 3];

fn times(a: Fixed, b: Fixed) -> Fixed {
    ((a.abs() * b.abs()) >> 16) * a.signum() * b.signum()
}

/// Divides as the workstation does, whose divisor loses its last digits
/// where the rest of the division would not fit.
fn over(a: Fixed, b: Fixed) -> Fixed {
    if b == 0 {
        return 0;
    }
    let (whole, rest) = (a / b, a % b);
    let shift = match rest.abs() {
        ..0x8000 => 16,
        0x8000..0x8_0000 => 12,
        0x8_0000..0x80_0000 => 8,
        0x80_0000..0x800_0000 => 4,
        _ => 0,
    };
    let below = b >> (16 - shift);
    (whole << 16) + if below == 0 { 0 } else { (rest << shift) / below }
}

/// A curve from one spot to another, drawn toward a third between them, more
/// the greater `pull` is, a part of 65536.
pub(super) fn curve([from, toward, to]: [Spot; 3], pull: u16) -> Vec<Spot> {
    /// How often a piece is halved at most.
    const DEEPEST: usize = 16;
    const HALF: u16 = 0x8000;
    let pull = Fixed::from(pull);
    let is_even = pull == Fixed::from(HALF);
    let weighed = |spot: Spot, weight| [spot.0, spot.1].map(|v| times((Fixed::from(v) << 16) + 0x8000, weight));
    let with = |spot: Spot, weight: Fixed| -> Weighed {
        let [x, y] = weighed(spot, weight);
        [x, y, weight]
    };
    let ends = if is_even { ONE } else { ONE - pull };
    let (first, last) = (with(from, ends), with(to, ends));
    let middle = with(toward, if is_even { ONE } else { pull });
    let bend: Weighed = std::array::from_fn(|i| first[i] + last[i] - (middle[i] << 1));
    let bends: Vec<Weighed> = std::iter::successors(Some(bend), |bend| Some(bend.map(|v| v >> 2))).take(DEEPEST + 1).collect();
    let mut spots = vec![from];
    let mut waiting = vec![(last, to, 1)];
    let (mut here, mut at) = (first, from);
    while let Some((end, spot, depth)) = waiting.pop() {
        if (spot.0 - at.0).abs() <= 1 && (spot.1 - at.1).abs() <= 1 || depth >= DEEPEST {
            spots.push(spot);
            (here, at) = (end, spot);
            continue;
        }
        let halfway: Weighed = std::array::from_fn(|i| ((end[i] + here[i]) >> 1) - bends[depth][i]);
        let place = |v: Fixed| (if is_even { v } else { over(v, halfway[2]) } >> 16) as i32;
        waiting.push((end, spot, depth + 1));
        waiting.push((halfway, (place(halfway[0]), place(halfway[1])), depth + 1));
    }
    spots
}

/// Where a curve's own ends point to, for their arrowheads.
pub(super) fn pointing([from, toward, to]: [Spot; 3], pull: u16) -> Spot {
    let middle = (half(from.0 + to.0), half(from.1 + to.1));
    let across = distance(from, to);
    let away = distance(middle, toward);
    let pull = i32::from(pull);
    match away {
        0 => toward,
        _ => match i64::from(pull) * i64::from(across) / i64::from(away) + i64::from(pull) {
            by @ ..ONE => {
                let part = |mid: i32, there: i32| (i64::from(there - mid) * by / ONE) as i32 + mid;
                (part(middle.0, toward.0), part(middle.1, toward.1))
            }
            _ => toward,
        },
    }
}

/// The dashes of a broken line that is a number of pixels long: which of
/// them are drawn, and the first and last of each dash.
pub(super) fn broken(count: usize, dashes: [i32; 4], width: i32, unit: i32) -> Vec<Option<Step>> {
    let usual = dashes.map(|end| end * width * unit.max(1));
    let count = count as i32;
    let left = (count - usual[0]) % usual[3];
    let last = (count - usual[0]) / usual[3];
    let before = left - usual[3];
    let (more, at_end) = if left >= 0 && last != 0 {
        (left / 2, left - left / 2)
    } else if left >= 0 && -before <= usual[0] {
        (before / 2, before - before / 2)
    } else {
        (usual[3], left - left / 2)
    };
    let mut now = usual.map(|end| end + more);
    let (mut at, mut round) = (0, 1);
    let mut steps = Vec::with_capacity(count as usize);
    for _ in 0..count {
        if let Some(step) = step(at, now) {
            steps.push(Some(step));
        } else {
            steps.push(None);
            if at + 1 >= now[3] {
                at = 0;
                now = if round == last { usual.map(|end| end + at_end) } else { usual };
                round += 1;
                continue;
            }
        }
        at += 1;
    }
    steps
}

/// What a dash does at a pixel, or none where there is none.
fn step(at: i32, [first, second, end, _]: [i32; 4]) -> Option<Step> {
    if !(first > at || second <= at && end > at) {
        return None;
    }
    Some(if at == 0 || at == second {
        Step::Begins
    } else if at + 1 == first || at + 1 == end {
        Step::Ends
    } else {
        Step::On
    })
}

/// The same for a quarter of an ellipse, whose dashes are made to fit so that
/// they meet those of the next quarter. `width` is 1 when the lengths have
/// it in them already.
pub(super) fn broken_quarter(count: usize, dashes: [i32; 4], width: i32, unit: i32) -> Vec<Option<Step>> {
    /// How often lengths are tried that don't fit.
    const TRIES: usize = 6;
    let by = unit.max(1);
    let mut usual = dashes.map(|end| end * width * by);
    let end = count as i32 - 1;
    for tried in 1.. {
        let mut rounds = end / usual[3];
        let mut left = 0;
        if rounds == 0 {
            usual = [end + 1; 4];
        } else {
            usual = shortened(usual, end / rounds);
            left = end % usual[3];
            rounds = end / usual[3];
        }
        let is_short = left > usual[3] / 2;
        if is_short {
            left = usual[3] - left;
        }
        let every = if left == 0 { 0 } else { rounds / ((by + left - 1) / by) };
        if left != 0 && every <= 0 {
            usual = if usual[3] != usual[2] { usual.map(|end| end + by) } else { [usual[0], usual[3] - by, usual[3] - by, usual[3] - by] };
            if tried < TRIES && usual[3] > 0 {
                continue;
            }
        }
        return fitted(count, usual, by, Fit { left, every, is_short });
    }
    Vec::new()
}

/// What is missing or over when the dashes of a quarter are laid out, and
/// after how many of them a part of that is made up for.
struct Fit {
    left: i32,
    every: i32,
    is_short: bool,
}

fn fitted(count: usize, usual: [i32; 4], by: i32, Fit { left, every, is_short }: Fit) -> Vec<Option<Step>> {
    let (mut at, mut round, mut next) = (usual[0] / 2, 1, every);
    let (mut skipped, mut waited) = (0, 0);
    (0..count)
        .map(|_| {
            if let Some(step) = step(at, usual) {
                at += 1;
                return Some(step);
            }
            if at + 1 >= usual[3] {
                at = 0;
                round += 1;
                return None;
            }
            if round == next {
                if is_short && skipped < left {
                    skipped += by;
                    at = if skipped < left { at + by + 1 } else { left + at + by - skipped };
                    next += every;
                    return None;
                }
                if !is_short && waited < left {
                    waited += 1;
                    if waited % by == 0 {
                        next += every;
                    }
                    return None;
                }
            }
            at += 1;
            None
        })
        .collect()
}

/// The dashes made to be this long together, unless they are longer than
/// what they are now.
fn shortened(dashes: [i32; 4], all: i32) -> [i32; 4] {
    let [first, second, end, whole] = dashes;
    if whole > all {
        return dashes;
    }
    let part = |len: i32| (i64::from(all) * i64::from(len) / i64::from(whole)) as i32;
    if end == whole {
        return [part(first), all, all, all];
    }
    let second = part(first) + part(second - first);
    [part(first), second, second + part(end - (dashes[1])), all]
}
