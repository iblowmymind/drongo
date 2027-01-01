//! Canvases as they are printed: from the page's lower left corner on, and
//! a wide one on its side.
use super::super::beside::Edition;
use super::super::canvas::{black, Canvas, Dots};
use super::super::palette::{self, Printed};
use super::master::{op, variable, Master};
use super::press::{begun, model, Press, Writer};
use super::{Colors, Printing};
use std::borrow::Cow;

/// The most bytes of the dots in one picture. What is left goes into further
/// ones beside it.
const MOST: usize = 0xFFFF - 4;
/// Lines are filled up to a whole number of these dots.
const FILL: usize = 32;

impl Canvas {
    /// The canvas as an Interpress master of one page. One in black and white
    /// has no colors even for a printer that has them.
    pub fn interpress(&self, printing: Printing<'_>) -> Vec<u8> {
        let bits = match &self.dots {
            Dots::Black(bits) => Cow::Borrowed(bits),
            Dots::Colored { numbers, colors } => {
                let printed: Vec<_> = colors.iter().map(|&color| palette::printed(color)).collect();
                match printing.colors {
                    Colors::All => return self.in_colors(numbers, &printed, printing),
                    Colors::Black => Cow::Owned(self.in_black(numbers, &printed)),
                }
            }
        };
        self.in_bits(&bits, printing)
    }

    /// Each color as black dots among white ones: what a dot is too light or
    /// too dark goes on to those right of it and below.
    fn in_black(&self, numbers: &[u8], colors: &[Printed]) -> Vec<u8> {
        const WHITE: i32 = 255;
        let filled = self.width.next_multiple_of(FILL);
        let (mut row, mut below) = (vec![0; self.width + 1], vec![0; self.width + 1]);
        let mut bits = vec![0; filled / 8 * self.height];
        for (y, line) in numbers.chunks_exact(self.width).enumerate() {
            for (x, &number) in line.iter().enumerate() {
                let light = i32::from(colors[usize::from(number)].light) + row[x];
                let over = if light > WHITE / 2 { light - WHITE } else { light };
                if over == light {
                    bits[(y * filled + x) / 8] |= 0x80 >> (x % 8);
                }
                row[x + 1] += over * 3 / 8;
                below[x] += over * 3 / 8;
                below[x + 1] += over / 4;
            }
            std::mem::swap(&mut row, &mut below);
            below.fill(0);
        }
        bits
    }

    /// In the colors that its window shows, numbered as they come. A wide one
    /// is on its side.
    fn in_colors(&self, numbers: &[u8], colors: &[Printed], printing: Printing<'_>) -> Vec<u8> {
        const MODEL: i32 = 0;
        const MAP: i32 = 1;
        let mut order: Vec<&Printed> = Vec::new();
        let mut places = vec![None; colors.len()];
        let numbers: Vec<u8> = numbers
            .iter()
            .map(|&number| {
                let color = &colors[usize::from(number)];
                *places[usize::from(number)].get_or_insert_with(|| {
                    order.iter().position(|known| *known == color).unwrap_or_else(|| {
                        order.push(color);
                        order.len() - 1
                    }) as u8
                })
            })
            .collect();
        let bits = match order.len() {
            0..=2 => 1,
            3..=4 => 2,
            5..=16 => 4,
            _ => 8,
        };
        let mut out = begun(printing);
        model(&mut out);
        out.put(&[MODEL], op::FSET);
        out.op(op::RBRACE);
        self.begin(&mut out);
        for color in &order {
            for part in color.yes {
                out.number(part);
            }
            out.put(&[3], op::MAKEVEC);
            out.put(&[MODEL], op::FGET);
            out.op(op::DO);
        }
        out.put(&[order.len() as i32], op::MAKEVEC);
        out.name(&["Xerox", "Map"]);
        out.op(op::FINDCOLORMODELOPERATOR);
        out.op(op::DO);
        out.put(&[MAP], op::FSET);
        let (width, height) = (self.width as i32, self.height as i32);
        for n in [height, width, 1, order.len() as i32 - 1, 0] {
            out.number(n);
        }
        let turned = width > height;
        if turned {
            out.put(&[1], op::SCALE);
        } else {
            out.put(&[-90], op::ROTATE);
            out.put(&[0, height], op::TRANSLATE);
            out.op(op::CONCAT);
        }
        let a_byte = 8 / usize::from(bits);
        let filled = self.width.next_multiple_of(FILL / usize::from(bits));
        let bytes = numbers.chunks_exact(self.width).flat_map(|row| (0..filled).step_by(a_byte).map(|x| (x..x + a_byte).fold(0, |byte: u8, x| byte.checked_shl(bits.into()).unwrap_or(0) | row.get(x).copied().unwrap_or(0))));
        out.pixels(bits, self.width as u16, bytes);
        out.op(op::MAKEPIXELARRAY);
        out.put(&[variable::TRANSFORMATION], op::IGET);
        out.put(&[MAP], op::FGET);
        out.op(op::MAKESAMPLEDCOLOR);
        out.put(&[variable::COLOR], op::ISET);
        let (across, up) = if turned { (height, width) } else { (width, height) };
        out.put(&[0, 0, across, up], op::MASKRECTANGLE);
        out.op(op::RBRACE);
        out.op(op::END);
        out.finish()
    }

    /// The page, from its corner on and in dots.
    fn begin(&self, out: &mut Master) {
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
    }

    fn in_bits(&self, bits: &[u8], printing: Printing<'_>) -> Vec<u8> {
        let mut press = Press::new(Writer::Windows(Edition::Later), Printing { colors: Colors::Black, ..printing }, Vec::new(), std::iter::empty());
        let out = &mut press.out;
        let turned = self.width > self.height;
        // Columns go up the paper, from the left edge on. On its side it is
        // turned to the left: rows go down, the last one first and from its
        // right end, beginning farthest from the edge.
        let (lines, long) = if turned { (self.height, self.width) } else { (self.width, self.height) };
        let filled = long.next_multiple_of(FILL);
        self.begin(out);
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
            let dot = |line: usize, at: usize| at < long && if turned { black(bits, self.width, long - 1 - at, lines - 1 - line) } else { black(bits, self.width, line, long - 1 - at) };
            let bytes = (first..first + count)
                .flat_map(|line| (0..filled).step_by(8).map(move |at| (line, at)))
                .map(|(line, at)| (0..8).fold(0, |bits, bit| bits << 1 | u8::from(dot(line, at + bit))));
            out.pixels(1, filled as u16, bytes);
            out.op(op::MAKEPIXELARRAY);
            out.op(op::MASKPIXEL);
        }
        out.op(op::RBRACE);
        press.finish()
    }
}
