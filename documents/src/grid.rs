//! The grid of a graphics frame, which the workstation shows on its screen
//! and never prints. It turns what it stands on around: black to white.

use super::draw::{Picture, Turning};
use super::shape::Point;
use super::stroke::Area;
use super::text::Form;
use super::zone::{Kind, Node};
use super::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Dots,
    Pluses,
    /// Rulers along the four sides.
    Ticks,
}

#[derive(Debug, Clone)]
pub(super) struct Grid {
    style: Style,
    /// From one point of the grid to the next.
    step: i32,
    /// The first point, from the corner of the frame.
    x: i32,
    y: i32,
    /// The frames in the frame that hide the grid.
    pub hidden: Vec<Area>,
    form: Form,
}

/// Turns every fourth pixel of every second row around, counted from the
/// page's corner.
pub(super) fn dot(area: Area, picture: &mut Picture) {
    const STEP: i32 = 4;
    let Area { x, y, width, height } = area.within(picture.shown());
    for y in (y..y + height).filter(|y| y % 2 == 1) {
        for x in (x..x + width).filter(|x| (x - y) % STEP == 0) {
            picture.turn(x, y, Turning::Opposite);
        }
    }
}

impl Grid {
    /// The grid of a frame, if it is shown.
    pub fn read(node: Node<'_>, form: Form) -> Result<Option<Grid>> {
        const AT: usize = 24;
        const HIDDEN: u16 = 0x8000;
        let looks = node.word(AT)?;
        if !matches!(node.kind, Kind::GraphicsFrame | Kind::Button) || looks & HIDDEN != 0 {
            return Ok(None);
        }
        let style = match looks >> 12 {
            0 => Style::Dots,
            1 => Style::Pluses,
            2 => Style::Ticks,
            _ => return Ok(None),
        };
        let step = node.points(AT + 1)?.max(1);
        Ok(Some(Grid { style, step, x: node.points(AT + 2)?.rem_euclid(step), y: node.points(AT + 3)?.rem_euclid(step), hidden: Vec::new(), form }))
    }

    /// Draws the grid of a frame with its corner here, within the area its
    /// captions leave.
    pub fn draw(&self, corner: Point, area: Area, picture: &mut Picture) {
        let shown = area.within(picture.shown());
        let turning = if self.form == Form::Bytes { Turning::Neighbor } else { Turning::Opposite };
        let mut turn = |x, y| {
            if !self.hidden.iter().any(|h| (h.x..h.x + h.width).contains(&x) && (h.y..h.y + h.height).contains(&y)) {
                picture.turn(x, y, turning);
            }
        };
        match self.style {
            Style::Dots | Style::Pluses => {
                // The first column and row are the border's.
                let shown = Area { x: area.x + 1, y: area.y + 1, width: area.width - 1, height: area.height - 1 }.within(shown);
                for y in shown.y..shown.y + shown.height {
                    for x in shown.x..shown.x + shown.width {
                        if self.marks(x - corner.x, y - corner.y) {
                            turn(x, y);
                        }
                    }
                }
            }
            Style::Ticks => {
                const LONG: i32 = 8;
                let down = (area.height / 2 - 1).clamp(0, LONG);
                let across = (area.width / 2 - 1).clamp(0, down);
                for (x, long) in self.ticks(self.x, area.width) {
                    for i in 0..if long { down } else { down / 2 } {
                        turn(area.x + x, area.y + i);
                        turn(area.x + x, area.y + area.height - 1 - i);
                    }
                }
                for (y, long) in self.ticks(self.y, area.height) {
                    for i in 0..if long { across } else { across / 2 } {
                        turn(area.x + i, area.y + y);
                        turn(area.x + area.width - 1 - i, area.y + y);
                    }
                }
            }
        }
    }

    /// How far a pixel is from the nearest point of the grid, across or down.
    fn off(&self, at: i32, first: i32) -> i32 {
        /// The largest step whose first point may be on the frame's edge.
        const SMALL: i32 = 16;
        let off = (at - first).rem_euclid(self.step);
        let to_next = self.step - off;
        match self.step {
            ..=SMALL => off.min(to_next),
            _ if at < first + self.step / 2 && first == 0 => i32::MAX,
            _ => off.min(to_next),
        }
    }

    fn marks(&self, x: i32, y: i32) -> bool {
        if self.form == Form::Star && self.style == Style::Pluses {
            return self.crosses(x, y);
        }
        let arm = match self.style {
            Style::Pluses if self.step <= 4 => 1,
            Style::Pluses => 2,
            Style::Dots | Style::Ticks => 0,
        };
        let (x, y) = (self.off(x, self.x), self.off(y, self.y));
        x == 0 && y <= arm || y == 0 && x <= arm
    }

    /// The pluses of Star: none at the frame's edge. Of those so close that
    /// they meet, the lines across are one, but the lines down, drawn one row
    /// after another, turn each other back to white.
    fn crosses(&self, x: i32, y: i32) -> bool {
        const ARM: i32 = 2;
        let near = |at: i32, first: i32| (at - ARM..=at + ARM).filter(|&middle| middle > 0 && (middle - first) % self.step == 0).collect::<Vec<_>>();
        let (across, down) = (near(x, self.x), near(y, self.y));
        if down.contains(&y) { !across.is_empty() } else { across.contains(&x) && down.len() % 2 == 1 }
    }

    /// Where a side's marks are, but not on its beginning, and whether they
    /// are long.
    fn ticks(&self, first: i32, len: i32) -> impl Iterator<Item = (i32, bool)> + use<> {
        (first..len).step_by(self.step as usize).zip(0..).map(|(at, i)| (at, i % 5 == 0)).filter(|&(at, _)| at != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(form: Form, step: i32) -> [String; 9] {
        let grid = Grid { style: Style::Pluses, step, x: 0, y: 0, hidden: Vec::new(), form };
        std::array::from_fn(|y| (1..10).map(|x| if grid.marks(x, y as i32 + 1) { '#' } else { '.' }).collect())
    }

    #[test]
    fn pluses_of_star_leave_the_edge_free_and_turn_each_other_back_where_they_meet() {
        assert_eq!(rows(Form::Star, 8), [".........", ".........", ".........", ".........", ".........", ".......#.", ".......#.", ".....####", ".......#."]);
        assert_eq!(rows(Form::Star, 4)[..5], [".........", "...#...#.", "...#...#.", ".########", "...#...#."]);
        assert_eq!(rows(Form::Star, 4)[5], ".........");
        assert_eq!(rows(Form::Short, 8)[0], ".......#.");
    }
}
