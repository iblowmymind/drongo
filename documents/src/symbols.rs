//! The shapes that Pro Illustrator puts at the ends of lines and at points.
#![expect(clippy::approx_constant, reason = "0.318 is a measure of a shape, not a part of pi")]
use super::arc::QUARTER as CIRCLE;
use Edge::{Curve, Round, To};

/// One edge of an outline, from where the edge before it ends. The outline
/// begins where its last edge ends. Y is upward.
#[derive(Debug, Clone, Copy)]
pub(super) enum Edge {
    To(f32, f32),
    /// Two controls and an end.
    Curve([f32; 6]),
    /// Part of a circle: a control, an end, and the sharpness.
    Round([f32; 4], f32),
}

/// A look of a line's end, in widths of the line. The line comes from the
/// left and ends at 0.
#[derive(Debug, Clone, Copy)]
pub(super) struct Tip {
    /// How much sooner the line itself ends.
    pub shorter: f32,
    pub forms: &'static [&'static [Edge]],
}

impl Tip {
    /// How far any of it is from the line's end.
    pub fn reach(&self) -> f32 {
        let far = |edge: &Edge| match *edge {
            Edge::To(x, y) => x.abs().max(y.abs()),
            Edge::Curve(places) => places.iter().fold(0.0, |far, v| v.abs().max(far)),
            Edge::Round(places, _) => places.iter().fold(0.0, |far, v| v.abs().max(far)),
        };
        self.forms.iter().copied().flatten().map(far).fold(0.0, f32::max)
    }
}

/// The number of the first of [`TIPS`]. The looks before it are plain ends.
pub(super) const FIRST_TIP: u8 = 3;

#[rustfmt::skip]
pub(super) static TIPS: [Tip; 24] = [
    Tip { shorter: 6.5, forms: &[&[To(-0.5, 0.0), To(-7.07, -1.8675), To(-7.07, 1.8675)]] },
    Tip { shorter: 2.5, forms: &[&[To(-0.5, 0.0), To(-2.8865, -3.2865), To(-2.8865, 3.2865)]] },
    Tip { shorter: 4.5, forms: &[&[To(-4.979, -2.712), To(-4.979, 2.712), To(-0.5, 0.0)]] },
    Tip { shorter: 8.0, forms: &[&[To(-0.5, 0.0), To(-8.1815, -1.494), To(-8.1815, 1.494)]] },
    Tip { shorter: 4.5, forms: &[&[To(-5.876, -2.6895), To(-0.5, 0.0), To(-5.876, 2.6895), To(-4.6805, 0.0)]] },
    Tip { shorter: 7.0, forms: &[&[To(-8.2655, -2.091), To(-0.5, 0.0), To(-8.2655, 2.091), To(-7.07, 0.0)]] },
    Tip { shorter: 6.5, forms: &[&[To(-0.5, 0.0), To(-7.07, -1.8675), To(-7.07, 1.8675)], &[To(-3.524, 0.0), To(-6.0815, -0.726), To(-6.0815, 0.726)]] },
    Tip { shorter: 2.5, forms: &[&[To(-0.5, 0.0), To(-2.8865, -3.2865), To(-2.8865, 3.2865)], &[To(-1.436, 0.0), To(-2.1845, -1.0275), To(-2.1845, 1.0275)]] },
    Tip { shorter: 4.5, forms: &[&[To(-4.979, -2.712), To(-4.979, 2.712), To(-0.5, 0.0)], &[To(-3.917, -0.9135), To(-3.917, 0.9135), To(-2.423, 0.0)]] },
    Tip { shorter: 8.0, forms: &[&[To(-0.5, 0.0), To(-8.1815, -1.494), To(-8.1815, 1.494)], &[To(-4.778, 0.0), To(-7.133, -0.4575), To(-7.133, 0.4575)]] },
    Tip { shorter: 4.5, forms: &[&[To(-5.876, -2.6895), To(-0.5, 0.0), To(-5.876, 2.6895), To(-4.6805, 0.0)], &[To(-4.0805, -0.8085), To(-2.468, 0.0), To(-4.0805, 0.8085), To(-3.722, 0.0)]] },
    Tip { shorter: 7.0, forms: &[&[To(-8.2655, -2.091), To(-0.5, 0.0), To(-8.2655, 2.091), To(-7.07, 0.0)], &[To(-6.425, -0.6795), To(-3.902, 0.0), To(-6.425, 0.6795), To(-6.0365, 0.0)]] },
    Tip { shorter: 2.1, forms: &[&[To(-2.96, 4.21), To(-4.2305, 3.4665), To(-2.1305, 0.0), To(-4.2305, -3.4665), To(-2.96, -4.21), To(-0.5, 0.0)]] },
    Tip { shorter: 2.55, forms: &[&[To(-5.57, 2.988), To(-3.485, 2.988), To(-0.5, 0.0), To(-3.485, -2.988), To(-5.57, -2.988), To(-2.588, 0.0)]] },
    Tip { shorter: 0.0, forms: &[&[Round([-1.8675, 1.8675, -1.8675, 0.0], CIRCLE), Round([-1.8675, -1.8675, 0.0, -1.8675], CIRCLE), Round([1.8675, -1.8675, 1.8675, 0.0], CIRCLE), Round([1.8675, 1.8675, 0.0, 1.8675], CIRCLE)]] },
    Tip { shorter: 0.0, forms: &[&[Round([-1.8675, 1.8675, -1.8675, 0.0], CIRCLE), Round([-1.8675, -1.8675, 0.0, -1.8675], CIRCLE), Round([1.8675, -1.8675, 1.8675, 0.0], CIRCLE), Round([1.8675, 1.8675, 0.0, 1.8675], CIRCLE)], &[Round([-0.8625, 0.8625, -0.8625, 0.0], CIRCLE), Round([-0.8625, -0.8625, 0.0, -0.8625], CIRCLE), Round([0.8625, -0.8625, 0.8625, 0.0], CIRCLE), Round([0.8625, 0.8625, 0.0, 0.8625], CIRCLE)]] },
    Tip { shorter: 0.0, forms: &[&[Curve([-2.664, -0.4725, 4.6125, -0.0765, 0.279, 4.266]), To(-0.8565, 3.1695), Curve([2.466, 0.318, -4.809, -0.0765, -0.4785, -4.41]), To(0.6555, -3.315)]] },
    Tip { shorter: 0.0, forms: &[&[To(1.9035, 3.129), To(-0.495, -3.6285), To(-1.9035, -3.129), To(0.495, 3.6285)]] },
    Tip { shorter: 13.0, forms: &[&[To(-0.5, 0.0), To(-7.07, -1.8675), To(-7.07, 1.8675)], &[To(-7.07, 0.0), To(-13.64, -1.8675), To(-13.64, 1.8675)]] },
    Tip { shorter: 9.0, forms: &[&[To(-4.979, -2.712), To(-4.979, 2.712), To(-0.5, 0.0)], &[To(-4.979, 0.0), To(-9.458, -2.712), To(-9.458, 2.712)]] },
    Tip { shorter: 8.8, forms: &[&[To(-5.876, -2.6895), To(-0.5, 0.0), To(-5.876, 2.6895), To(-4.6805, 0.0)], &[To(-4.6805, 0.0), To(-10.057, -2.6895), To(-8.861, 0.0), To(-10.057, 2.6895)]] },
    Tip { shorter: 4.5, forms: &[&[Curve([-5.013_596, -0.667_205_8, -6.104_919, -1.370_453, -7.580_78, -2.526_184]), To(-7.580_78, 0.5), To(-0.5, 0.5)]] },
    Tip { shorter: 4.5, forms: &[&[Curve([-5.013_596, 0.667_205_8, -6.104_919, 1.370_453, -7.580_78, 2.526_184]), To(-7.580_78, -0.5), To(-0.5, -0.5)]] },
    Tip { shorter: 1.5, forms: &[&[To(-0.5, 0.0), To(-3.809_219, 2.317_154), To(-4.388_504, 1.489_822), To(-2.260_788, 0.0), To(-4.388_504, -1.489_868), To(-3.809_219, -2.317_154)]] },
];

/// The outlines of the points, for a size of 1.
#[rustfmt::skip]
pub(super) static POINTS: [&[&[Edge]]; 27] = [
    &[&[To(0.461, 0.461), To(0.461, -0.461), To(-0.461, -0.461), To(-0.461, 0.461)]],
    &[&[Round([-0.498, 0.498, -0.498, 0.0], CIRCLE), Round([-0.498, -0.498, 0.0, -0.498], CIRCLE), Round([0.498, -0.498, 0.498, 0.0], CIRCLE), Round([0.498, 0.498, 0.0, 0.498], CIRCLE)]],
    &[&[To(0.0, 0.576), To(0.576, 0.0), To(0.0, -0.576), To(-0.576, 0.0)]],
    &[&[To(0.0, 0.664), To(0.498, -0.332), To(-0.498, -0.332)]],
    &[&[To(0.0, -0.664), To(0.498, 0.332), To(-0.498, 0.332)]],
    &[&[To(0.664, 0.0), To(-0.332, 0.498), To(-0.332, -0.498)]],
    &[&[To(-0.664, 0.0), To(0.332, 0.498), To(0.332, -0.498)]],
    &[&[To(0.461, 0.461), To(0.461, -0.461), To(-0.461, -0.461), To(-0.461, 0.461), To(0.461, 0.461), To(0.29, 0.29), To(-0.29, 0.29), To(-0.29, -0.29), To(0.29, -0.29), To(0.29, 0.29)]],
    &[&[Round([-0.498, 0.498, -0.498, 0.0], CIRCLE), Round([-0.498, -0.498, 0.0, -0.498], CIRCLE), Round([0.498, -0.498, 0.498, 0.0], CIRCLE), Round([0.498, 0.498, 0.0, 0.498], CIRCLE), To(0.0, 0.332), Round([0.332, 0.332, 0.332, 0.0], CIRCLE), Round([0.332, -0.332, 0.0, -0.332], CIRCLE), Round([-0.332, -0.332, -0.332, 0.0], CIRCLE), Round([-0.332, 0.332, 0.0, 0.332], CIRCLE), To(0.0, 0.498)]],
    &[&[To(0.0, 0.576), To(0.576, 0.0), To(0.0, -0.576), To(-0.576, 0.0), To(0.0, 0.576), To(0.0, 0.342), To(-0.342, 0.0), To(0.0, -0.342), To(0.342, 0.0), To(0.0, 0.342)]],
    &[&[To(0.0, 0.664), To(0.498, -0.332), To(-0.498, -0.332), To(0.0, 0.664), To(0.0, 0.296), To(-0.231, -0.166), To(0.231, -0.166), To(0.0, 0.296)]],
    &[&[To(0.0, -0.664), To(0.498, 0.332), To(-0.498, 0.332), To(0.0, -0.664), To(0.0, -0.296), To(-0.231, 0.166), To(0.231, 0.166), To(0.0, -0.296)]],
    &[&[To(0.664, 0.0), To(-0.332, 0.498), To(-0.332, -0.498), To(0.664, 0.0), To(0.296, 0.0), To(-0.166, -0.231), To(-0.166, 0.231), To(0.296, 0.0)]],
    &[&[To(-0.664, 0.0), To(0.332, 0.498), To(0.332, -0.498), To(-0.664, 0.0), To(-0.296, 0.0), To(0.166, -0.231), To(0.166, 0.231), To(-0.296, 0.0)]],
    &[&[To(0.461, 0.461), To(0.461, -0.461), To(-0.461, -0.461), To(-0.461, 0.461), To(0.461, 0.461), To(0.29, 0.29), To(-0.29, 0.29), To(-0.29, -0.29), To(0.29, -0.29), To(0.29, 0.29)], &[Round([-0.069, -0.069, 0.0, -0.069], CIRCLE), Round([0.069, -0.069, 0.069, 0.0], CIRCLE), Round([0.069, 0.069, 0.0, 0.069], CIRCLE), Round([-0.069, 0.069, -0.069, 0.0], CIRCLE)]],
    &[&[Round([-0.498, 0.498, -0.498, 0.0], CIRCLE), Round([-0.498, -0.498, 0.0, -0.498], CIRCLE), Round([0.498, -0.498, 0.498, 0.0], CIRCLE), Round([0.498, 0.498, 0.0, 0.498], CIRCLE), To(0.0, 0.332), Round([0.332, 0.332, 0.332, 0.0], CIRCLE), Round([0.332, -0.332, 0.0, -0.332], CIRCLE), Round([-0.332, -0.332, -0.332, 0.0], CIRCLE), Round([-0.332, 0.332, 0.0, 0.332], CIRCLE), To(0.0, 0.498)], &[Round([-0.069, -0.069, 0.0, -0.069], CIRCLE), Round([0.069, -0.069, 0.069, 0.0], CIRCLE), Round([0.069, 0.069, 0.0, 0.069], CIRCLE), Round([-0.069, 0.069, -0.069, 0.0], CIRCLE)]],
    &[&[To(0.0, 0.576), To(0.576, 0.0), To(0.0, -0.576), To(-0.576, 0.0), To(0.0, 0.576), To(0.0, 0.342), To(-0.342, 0.0), To(0.0, -0.342), To(0.342, 0.0), To(0.0, 0.342)], &[Round([-0.069, -0.069, 0.0, -0.069], CIRCLE), Round([0.069, -0.069, 0.069, 0.0], CIRCLE), Round([0.069, 0.069, 0.0, 0.069], CIRCLE), Round([-0.069, 0.069, -0.069, 0.0], CIRCLE)]],
    &[&[Round([-0.581, 0.318, 0.0, 0.318], CIRCLE), Round([0.581, 0.318, 0.581, -0.263], CIRCLE), To(-0.581, -0.263)]],
    &[&[Round([0.581, -0.318, 0.0, -0.318], CIRCLE), Round([-0.581, -0.318, -0.581, 0.263], CIRCLE), To(0.581, 0.263)]],
    &[&[To(0.16, 0.219), To(0.679, 0.219), To(0.259, -0.085), To(0.42, -0.579), To(0.0, -0.274), To(-0.42, -0.579), To(-0.259, -0.085), To(-0.679, 0.219), To(-0.16, 0.219), To(0.0, 0.713)]],
    &[&[To(0.0, 0.138), To(-0.319, 0.456), To(-0.456, 0.319), To(-0.138, 0.0), To(-0.456, -0.319), To(-0.319, -0.456), To(0.0, -0.138), To(0.319, -0.456), To(0.456, -0.319), To(0.138, 0.0), To(0.456, 0.319), To(0.319, 0.456)]],
    &[&[To(-0.096, 0.096), To(-0.519, 0.096), To(-0.519, -0.096), To(-0.096, -0.096), To(-0.096, -0.519), To(0.096, -0.519), To(0.096, -0.096), To(0.519, -0.096), To(0.519, 0.096), To(0.096, 0.096), To(0.096, 0.519), To(-0.096, 0.519)]],
    &[&[To(0.387, -0.111), Round([0.28331, 0.153, 0.0, 0.153], 0.452430), Round([-0.28331, 0.153, -0.387, -0.111], 0.452430), To(0.387, -0.111), To(0.581, -0.263), To(-0.581, -0.263), Round([-0.581, 0.318, 0.0, 0.318], CIRCLE), Round([0.581, 0.318, 0.581, -0.263], CIRCLE)]],
    &[&[To(-0.387, 0.111), Round([-0.28331, -0.153, 0.0, -0.153], 0.452430), Round([0.28331, -0.153, 0.387, 0.111], 0.452430), To(-0.387, 0.111), To(-0.581, 0.263), To(0.581, 0.263), Round([0.581, -0.318, 0.0, -0.318], CIRCLE), Round([-0.581, -0.318, -0.581, 0.263], CIRCLE)]],
    &[&[To(0.0, 0.309), To(0.07, 0.094), To(0.296, 0.094), To(0.113, -0.039), To(0.183, -0.254), To(0.0, -0.121), To(-0.183, -0.254), To(-0.113, -0.039), To(-0.296, 0.094), To(-0.07, 0.094), To(0.0, 0.309), To(0.0, 0.713), To(-0.16, 0.219), To(-0.679, 0.219), To(-0.259, -0.085), To(-0.42, -0.579), To(0.0, -0.274), To(0.42, -0.579), To(0.259, -0.085), To(0.679, 0.219), To(0.16, 0.219), To(0.0, 0.713)]],
    &[&[To(-0.083, 0.145), To(-0.399, 0.321), To(-0.473, 0.177), To(-0.166, 0.0), To(-0.473, -0.177), To(-0.399, -0.321), To(-0.083, -0.145), To(-0.083, -0.498), To(0.083, -0.498), To(0.083, -0.145), To(0.399, -0.321), To(0.473, -0.177), To(0.166, 0.0), To(0.473, 0.177), To(0.399, 0.321), To(0.083, 0.145), To(0.083, 0.498), To(-0.083, 0.498)]],
    &[&[Curve([-0.501, 0.342, -0.489, 0.342, -0.454, 0.356]), Curve([-0.278, 0.426, -0.233, 0.435, -0.189, 0.405]), Curve([-0.155, 0.382, -0.155, 0.382, 0.0327, 0.152]), Curve([0.147, 0.342, 0.493, 0.659, 0.753, 0.837]), Curve([0.395, 0.463, 0.139, 0.059, 0.123, -0.082]), Curve([0.119, -0.118, -0.052, -0.152, -0.077, -0.118]), Curve([-0.373, 0.282, -0.383, 0.273, -0.442, 0.308])]],
];

/// The largest size of a point that has a picture.
pub(super) const LARGEST: usize = 16;
/// The rows of the pictures of one look: one of 1 row, one of 2, and so on.
const ROWS: usize = LARGEST * (LARGEST + 1) / 2;
/// The looks in the order of the software's table.
const LOOKS: [u8; 27] = [1, 8, 0, 7, 3, 10, 2, 9, 20, 4, 5, 6, 11, 12, 13, 14, 15, 16, 17, 19, 21, 22, 23, 18, 24, 25, 26];

/// Whether Pro Illustrator had pictures of this look from the beginning. For
/// ViewPoint it draws small points of the others like large ones.
pub(super) fn is_early(look: u8) -> bool {
    LOOKS[..9].contains(&look)
}

/// The pictures of small points, which Pro Illustrator's software holds.
/// Without them a small point is drawn like a large one.
#[derive(Debug, Default)]
pub struct Points(Vec<u16>);

impl Points {
    /// The table that begins here, if one does.
    pub(super) fn table(bytes: &[u8]) -> Option<&[u8]> {
        let table = bytes.get(..LOOKS.len() * 2 * ROWS)?;
        table.as_chunks().0.iter().all(pictures).then_some(table)
    }

    pub(super) fn add(&mut self, table: &[u8]) {
        self.0 = super::words(table);
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The rows of a point, the leftmost pixel in the highest bit.
    pub(super) fn picture(&self, look: u8, size: usize) -> Option<&[u16]> {
        let at = LOOKS.iter().position(|&l| l == look)?;
        let first = at * ROWS + size * size.checked_sub(1)? / 2;
        self.0.get(first..first + size)
    }
}

/// Whether these are the pictures of one look: the first is one pixel, none
/// is empty, and no more than three rows are wider than their picture is high.
fn pictures(rows: &[u8; 2 * ROWS]) -> bool {
    if !rows.starts_with(&[0x80, 0]) {
        return false;
    }
    let mut rows = rows.as_chunks::<2>().0.iter().map(|row| u16::from_be_bytes(*row));
    let mut wide = 0;
    for size in 1..=LARGEST {
        let mut inked = false;
        for row in rows.by_ref().take(size) {
            inked |= row != 0;
            wide += usize::from(row.trailing_zeros() as usize + size < LARGEST);
        }
        if !inked {
            return false;
        }
    }
    wide <= 3
}

/// What is white in a point.
#[derive(Debug, Clone, Copy)]
pub(super) enum Hole {
    Edges(&'static [Edge]),
    /// A straight side, and the arc that leads from its end back to its start.
    /// The arc is by three corners of the square around its circle.
    Arc { side: [[f32; 2]; 2], corners: [[f32; 2]; 3] },
}

/// How ViewPoint draws a point with a hole: the look of its outline, and what
/// it makes white in it.
#[rustfmt::skip]
pub(super) fn ring(look: u8) -> Option<(usize, Hole)> {
    use Hole::{Arc, Edges};
    Some(match look {
        7 | 14 => (0, Edges(&[To(0.29, 0.29), To(0.29, -0.29), To(-0.29, -0.29), To(-0.29, 0.29)])),
        8 | 15 => (1, Edges(&[Round([-0.332, 0.332, -0.332, 0.0], CIRCLE), Round([-0.332, -0.332, 0.0, -0.332], CIRCLE), Round([0.332, -0.332, 0.332, 0.0], CIRCLE), Round([0.332, 0.332, 0.0, 0.332], CIRCLE)])),
        9 | 16 => (2, Edges(&[To(0.342, 0.0), To(0.0, -0.342), To(-0.342, 0.0), To(0.0, 0.342)])),
        10 => (3, Edges(&[To(0.231, -0.166), To(-0.231, -0.166), To(0.0, 0.296)])),
        11 => (4, Edges(&[To(-0.231, 0.166), To(0.231, 0.166), To(0.0, -0.296)])),
        12 => (5, Edges(&[To(-0.166, -0.231), To(-0.166, 0.231), To(0.296, 0.0)])),
        13 => (6, Edges(&[To(0.166, 0.231), To(0.166, -0.231), To(-0.296, 0.0)])),
        22 => (17, Arc { side: [[-0.387, -0.111], [0.387, -0.111]], corners: [[-0.416, 0.153], [0.416, 0.153], [0.416, -0.679]] }),
        23 => (18, Arc { side: [[0.387, 0.111], [-0.387, 0.111]], corners: [[0.416, -0.153], [-0.416, -0.153], [-0.416, 0.679]] }),
        24 => (19, Edges(&[To(0.07, 0.094), To(0.296, 0.094), To(0.113, -0.039), To(0.183, -0.254), To(0.0, -0.121), To(-0.183, -0.254), To(-0.113, -0.039), To(-0.296, 0.094), To(-0.07, 0.094), To(0.0, 0.309)])),
        _ => return None,
    })
}
