//! Pictures made of dots as they are printed.
use super::super::image::{measured, Pitch, Standing, POINTS};
use super::super::stroke::{Area, BLACK};
use super::figure::Grid;
use super::master::{op, variable};
use super::press::{Press, MAP};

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
    fn new(grid: Grid, len: usize, pitch: Pitch, at: i32, room: i32, begin: i32) -> Option<Seen> {
        let inside = grid.micas(begin.max(0));
        let room = usize::try_from(grid.micas(room) - inside).ok()?;
        let first = measured(usize::try_from(-begin.min(0)).ok()?, POINTS, pitch);
        let fitting = measured(room, [1, METER], pitch);
        Some(Seen { first, len: fitting.min(len.saturating_sub(first)), at: grid.micas(at) + inside })
    }
}

impl Press {
    pub fn image(&mut self, standing: &Standing<'_>, color: u16) {
        let Standing { area, dots, pitch, begin, .. } = standing;
        let grid = if self.is_viewpoint() { Grid::POINTS } else { self.grid() };
        let Some(across) = Seen::new(grid, dots.width, pitch[0], area.x, area.width, begin.0) else { return };
        let Some(down) = Seen::new(grid, dots.height, pitch[1], area.y, area.height, begin.1) else { return };
        let (Ok(width), Ok(_)) = (u16::try_from(across.len), i32::try_from(down.len)) else { return };
        if self.has_colors() && !dots.colors.is_empty() && !self.is_x() {
            return self.in_colors(standing, [&across, &down]);
        }
        self.dots_in(color);
        // Only a picture leaves the kept pattern as it was.
        let kept = self.set.tile;
        for (part, at) in self.bands(&down, width, pitch[1]) {
            let height = part.len() as i32;
            self.aside(|press| {
                let place = |press: &mut Press| {
                    press.shift((across.at, at));
                    let [x, y] = pitch.map(|[part, whole]| ((part * METER) as i32, whole as i32));
                    press.stretch(x, y);
                };
                if press.is_x() {
                    place(press);
                }
                for n in [height, width.into(), 1, 1, 1] {
                    press.out.number(n);
                }
                press.ratio(1, 1);
                press.ratio(-1, 1);
                press.out.op(op::SCALE2);
                press.out.put(&[90], op::ROTATE);
                press.out.op(op::CONCAT);
                let black = |x: usize, y: usize| x < across.len && dots.black(x + across.first, y);
                let line = across.len.div_ceil(32) * 4;
                let rows = part
                    .flat_map(|y| (0..line).map(move |byte| (byte, y)))
                    .map(|(byte, y)| (0..8).fold(0, |bits, bit| bits << 1 | u8::from(black(byte * 8 + bit, y))));
                press.out.pixels(1, width, rows);
                press.out.op(op::MAKEPIXELARRAY);
                if !press.is_x() {
                    place(press);
                }
                press.out.op(op::MASKPIXEL);
            });
        }
        self.set.tile = kept;
    }

    /// A picture in colors of its own, as a color that is different at every dot
    /// and fills its place.
    fn in_colors(&mut self, Standing { area, dots, pitch, size, begin }: &Standing<'_>, [across, down]: [&Seen; 2]) {
        let Ok(width) = u16::try_from(across.len) else { return };
        self.aside(|press| {
            for color in &dots.colors {
                press.made(&color.map(i32::from));
            }
            press.map(dots.colors.len());
            press.out.put(&[MAP], op::FSET);
            for n in [down.len as i32, width.into(), 1, dots.colors.len() as i32 - 1, 0] {
                press.out.number(n);
            }
            press.ratio(1, 1);
            press.ratio(-1, 1);
            press.out.op(op::SCALE2);
            press.out.put(&[90], op::ROTATE);
            press.out.op(op::CONCAT);
            let line = (across.len * dots.bits).div_ceil(32) * 4;
            let number = |x: usize, y: usize| if x < across.len { dots.number(x + across.first, y) } else { 0 };
            let rows = (down.first..down.first + down.len)
                .flat_map(|y| (0..line).map(move |byte| (byte * 8 / dots.bits, y)))
                .map(|(x, y)| (x..x + 8 / dots.bits).fold(0, |byte, x| byte << (dots.bits % 8) | number(x, y) as u8));
            press.out.pixels(dots.bits as u16, width, rows);
            press.out.op(op::MAKEPIXELARRAY);
            for [part, whole] in *pitch {
                press.ratio((part * METER) as i32, whole as i32);
            }
            press.out.op(op::SCALE2);
            press.out.put(&[across.at, down.at], op::TRANSLATE);
            press.out.op(op::CONCAT);
            press.out.put(&[variable::TRANSFORMATION], op::IGET);
            press.out.op(op::CONCAT);
            press.out.put(&[MAP], op::FGET);
            press.out.op(op::MAKESAMPLEDCOLOR);
            press.out.put(&[variable::COLOR], op::ISET);
            let shown = |begin: i32, size: usize, room: i32| Grid::POINTS.micas(begin.saturating_add(size as i32).min(room) - begin.max(0));
            press.out.put(&[across.at, down.at, shown(begin.0, size[0], area.width), shown(begin.1, size[1], area.height)], op::MASKRECTANGLE);
        });
    }

    fn dots_in(&mut self, color: u16) {
        if self.has_colors() {
            self.ink(color);
        } else if color != BLACK && self.is_viewpoint() {
            self.paint(color);
        }
    }

    /// A file the printer has: an operator that draws one by one, made as large
    /// as the area. What the files leave on the stack is taken away.
    pub fn inserted(&mut self, name: &[u8], area: Area, color: u16) {
        /// More of a name is lost.
        const LONGEST: usize = 120;
        const FIGURES: &[u8] = b"LIB>ILF";
        self.dots_in(color);
        // A text that waits comes after it.
        self.go();
        let grid = self.grid();
        let out = &mut self.out;
        out.put(&[0], op::MARK);
        out.put(&[0, -1], op::TRANSLATE);
        out.put(&[1, -1], op::SCALE2);
        out.op(op::CONCAT);
        out.put(&[area.width, area.height].map(|len| grid.micas(len)), op::SCALE2);
        out.op(op::CONCAT);
        out.put(&[area.x, area.y].map(|at| grid.micas(at)), op::TRANSLATE);
        out.op(op::CONCAT);
        out.inserted(&name[..name.len().min(LONGEST)]);
        out.inserted(FIGURES);
        out.op(op::COUNT);
        out.op(op::MAKEVEC);
        out.op(op::POP);
        out.op(op::UNMARK0);
    }

    /// The rows that are printed at once, and where they begin. GlobalView for X
    /// prints as many as it has room for with a word more for each.
    fn bands(&self, down: &Seen, width: u16, [part, whole]: Pitch) -> Vec<(std::ops::Range<usize>, i32)> {
        const WORDS: usize = 8188;
        let most = if self.is_x() { WORDS / (usize::from(width).div_ceil(16) + 1) } else { down.len.max(1) };
        let tall = (part * METER) as f32 / whole as f32;
        let bands = (0..down.len).step_by(most.max(1));
        let bands = bands.map(|row| (down.first + row..down.first + (row + most).min(down.len), down.at + (row as f32 * tall).round_ties_even() as i32));
        if down.len == 0 { vec![(down.first..down.first, down.at)] } else { bands.collect() }
    }
}
