//! Pictures made of dots as they are printed.
use super::super::image::{measured, Pitch, Standing, POINTS};
use super::super::stroke::BLACK;
use super::figure::micas;
use super::master::op;
use super::press::Press;

/// Micas to the meter.
const METER: usize = 100_000;

/// What a frame shows of a picture's rows or of the dots in them.
struct Seen {
    first: usize,
    len: usize,
    /// Where it begins on the page, in micas.
    at: i32,
}

impl Seen {
    fn new(len: usize, pitch: Pitch, at: i32, room: i32, begin: i32) -> Option<Seen> {
        let inside = micas(begin.max(0));
        let room = usize::try_from(micas(room) - inside).ok()?;
        let first = measured(usize::try_from(-begin.min(0)).ok()?, POINTS, pitch);
        let fitting = measured(room, [1, METER], pitch);
        Some(Seen { first, len: fitting.min(len.saturating_sub(first)), at: micas(at) + inside })
    }
}

impl Press {
    pub fn image(&mut self, standing: &Standing<'_>, color: u16) {
        let Standing { area, dots, pitch, begin, .. } = standing;
        let Some(across) = Seen::new(dots.width, pitch[0], area.x, area.width, begin.0) else { return };
        let Some(down) = Seen::new(dots.height, pitch[1], area.y, area.height, begin.1) else { return };
        let (Ok(width), Ok(height)) = (u16::try_from(across.len), i32::try_from(down.len)) else { return };
        if self.has_colors() {
            self.ink(color);
        } else if color != BLACK {
            self.paint(color);
        }
        // Only a picture leaves the kept pattern as it was.
        let kept = self.set.tile;
        self.aside(|press| {
            for n in [height, width.into(), 1, 1, 1] {
                press.out.number(n);
            }
            press.out.ratio(1, 1);
            press.out.ratio(-1, 1);
            press.out.op(op::SCALE2);
            press.out.put(&[90], op::ROTATE);
            press.out.op(op::CONCAT);
            let black = |x: usize, y: usize| x < across.len && dots.black(x + across.first, y);
            let line = across.len.div_ceil(32) * 4;
            let rows = (down.first..down.first + down.len)
                .flat_map(|y| (0..line).map(move |byte| (byte, y)))
                .map(|(byte, y)| (0..8).fold(0, |bits, bit| bits << 1 | u8::from(black(byte * 8 + bit, y))));
            press.out.pixels(1, width, rows);
            press.out.op(op::MAKEPIXELARRAY);
            press.shift((across.at, down.at));
            for [part, whole] in *pitch {
                press.out.ratio((part * METER) as i32, whole as i32);
            }
            press.out.op(op::SCALE2);
            press.out.op(op::CONCATT);
            press.out.op(op::MASKPIXEL);
        });
        self.set.tile = kept;
    }
}
