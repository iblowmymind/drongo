//! Where the dashes and dots of a printed line are.
use super::super::stroke::Pattern;

/// How a line is divided. All counts in halves of its width.
pub(super) struct Dashes {
    /// Between two dashes, with the dot if there is one.
    gap: i32,
    /// From a dash to the dot.
    space: i32,
    dash: i32,
    /// How many gaps there are, and the dashes at both ends.
    gaps: i32,
    first: i32,
    last: i32,
}

impl Dashes {
    /// `closed` is for a curve, on which dashes and gaps have equal parts.
    pub fn new(pattern: Pattern, len: i32, width: i32, closed: bool) -> Option<Dashes> {
        // The shortest the dashes at both ends are together.
        let (gap, space, dash, shortest) = match pattern {
            Pattern::Solid | Pattern::Double => return None,
            Pattern::Dashed => (4, 4, 8, 8),
            Pattern::Dotted => (4, 4, 2, 2),
            Pattern::Broken => (10, 4, 8, 6),
        };
        let len = (2 * len).checked_div(width)?;
        let (room, ends) = if closed { (len, dash) } else {
            let room = (dash + len - shortest).max(0);
            (room, shortest + room % (gap + dash))
        };
        let gaps = room / (gap + dash);
        let ends = if gaps == 0 { len } else { ends };
        Some(Dashes { gap, space, dash, gaps, first: ends / 2, last: ends - ends / 2 })
    }

    /// Shares a distance out: where each part begins and ends. With `back` a
    /// space without any room goes back instead.
    pub fn share(&self, distance: i32, back: bool) -> Vec<(i32, i32)> {
        let Dashes { gap, space, dash, gaps, first, last } = *self;
        let total = first + last + if gaps > 0 { gap * gaps + (gaps - 1) * dash } else { 0 };
        let part = |n: i32| (i64::from(n) * i64::from(distance) + i64::from(total / 2)).checked_div(i64::from(total)).unwrap_or(0) as i32;
        let (begin, ends) = (part(first), part(first) + part(last));
        let mut parts = vec![(0, begin)];
        if gaps == 0 {
            parts.push((begin, distance));
            return parts;
        }
        let (middle, dotted) = (part(dash), gap > 2 * space);
        let whole = part(gap);
        let (steps, mut step, dot) = if dotted { (2 * gaps, part(space), (whole - 2 * part(space)).max(0)) } else { (gaps, whole, 0) };
        // What rounding left over goes into the spaces.
        let over = distance - ((gaps - 1) * middle + ends + gaps * whole);
        let (more, mut rest) = (over.div_euclid(steps), over.abs() % steps);
        if over < 0 {
            rest = steps - rest;
        }
        let more = if over < 0 { -(over.abs() / steps) - 1 } else { more };
        if step == 0 && more < 0 && !back {
            rest = 0;
        } else {
            step += more;
        }
        let mut error = -steps / 2;
        let mut at = begin;
        for n in 1..=steps {
            at += step;
            error += rest;
            if error > 0 {
                at += 1;
                error -= steps;
            }
            let end = if n == steps { distance } else { at + if dotted && n % 2 == 1 { dot } else { middle } };
            parts.push((at, end));
            at = end;
        }
        parts
    }
}
