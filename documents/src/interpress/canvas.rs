//! Canvases as they are printed: from the page's lower left corner on, and
//! a wide one on its side.
use super::super::canvas::Canvas;
use super::master::op;
use super::press::Press;
use super::{Colors, Printing};

/// The most bytes of the dots in one picture. What is left goes into further
/// ones beside it.
const MOST: usize = 0xFFFF - 4;
/// Lines are filled up to a whole number of these dots.
const FILL: usize = 32;

impl Canvas {
    /// The canvas as an Interpress master of one page, which has no colors
    /// even for a printer that has them.
    pub fn interpress(&self, printing: Printing<'_>) -> Vec<u8> {
        let mut press = Press::new(Printing { colors: Colors::Black, ..printing }, Vec::new(), std::iter::empty());
        let out = &mut press.out;
        let turned = self.width > self.height;
        // Columns go up the paper, from the left edge on. On its side it is
        // turned to the left: rows go down, the last one first and from its
        // right end, beginning farthest from the edge.
        let (lines, long) = if turned { (self.height, self.width) } else { (self.width, self.height) };
        let filled = long.next_multiple_of(FILL);
        out.op(op::LBRACE);
        out.ratio(1, 1000);
        out.ratio(1, 1000);
        out.op(op::TRANSLATE);
        out.op(op::CONCATT);
        for [part, whole] in self.pitch {
            out.ratio(part, whole);
        }
        out.op(op::SCALE2);
        out.op(op::CONCATT);
        let most = MOST / (filled / 8);
        for first in (0..lines).step_by(most) {
            let count = most.min(lines - first);
            // How far it stands from the picture before it.
            let step = match (turned, first) {
                (false, 0) => None,
                (false, _) => Some(most as i32),
                (true, 0) => Some((lines - count) as i32),
                (true, _) => Some(-(count as i32)),
            };
            if let Some(step) = step {
                out.put(&[step, 0], op::TRANSLATE);
                out.op(op::CONCATT);
            }
            for n in [count, filled, 1, 1, 1] {
                out.number(n as i32);
            }
            if turned {
                out.put(&[180], op::ROTATE);
                out.put(&[count as i32, long as i32], op::TRANSLATE);
                out.op(op::CONCAT);
            } else {
                out.put(&[1], op::SCALE);
            }
            let black = |line: usize, at: usize| at < long && if turned { self.black(long - 1 - at, lines - 1 - line) } else { self.black(line, long - 1 - at) };
            let bytes = (first..first + count)
                .flat_map(|line| (0..filled).step_by(8).map(move |at| (line, at)))
                .map(|(line, at)| (0..8).fold(0, |bits, bit| bits << 1 | u8::from(black(line, at + bit))));
            out.pixels(filled as u16, bytes);
            out.op(op::MAKEPIXELARRAY);
            out.op(op::MASKPIXEL);
        }
        out.op(op::RBRACE);
        press.finish()
    }
}
