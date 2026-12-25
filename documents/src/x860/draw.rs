//! The picture of a page: the printer's places with the screen's shapes.
use super::super::text::BLACK;
use super::super::{Picture, Size};
use super::line::{Cell, Rule, Shown};
use super::wheel::{self, HEIGHT, WIDTH};
use super::LINE;

/// Pixels to the inch: one for each step of the printer's carriage.
pub(super) const RESOLUTION: i32 = 120;
pub(super) const POINTS: i32 = 72;
/// The dots above the foot of a character without a tail.
const ABOVE: i32 = 14;

/// The pixel row under the characters at a place down the paper, in 1/48 inch.
pub(super) fn row(y: i32) -> i32 {
    // A line is 20 pixels; its characters stand a little above its foot.
    y * RESOLUTION / (6 * LINE) - 5
}

pub(super) fn page(points: Size, cells: &[Cell], rules: &[Rule]) -> Picture {
    let mut picture = Picture::new(Size { width: points.width * RESOLUTION / POINTS, height: points.height * RESOLUTION / POINTS });
    for cell in cells {
        let Shown::Character(c) = cell.shown else { continue };
        character(&mut picture, c, cell, 0);
        if cell.marks.bold {
            character(&mut picture, c, cell, -1);
        }
        if cell.marks.overstruck {
            character(&mut picture, '-', cell, 0);
        }
    }
    let bottom = picture.size.height;
    for rule in rules.iter().filter(|r| row(r.y) < bottom) {
        for x in rule.x.clone() {
            blacken(&mut picture, x, row(rule.y) + 2);
        }
    }
    picture
}

fn blacken(picture: &mut Picture, x: i32, y: i32) {
    let Size { width, height } = picture.size;
    if (0..width).contains(&x) && (0..height).contains(&y) {
        picture.pixels[(y * width + x) as usize] = BLACK;
    }
}

/// A character, drawn out to its width: its bars grow and shrink with it,
/// its uprights stay as thin as they are.
fn character(picture: &mut Picture, c: char, cell: &Cell, dx: i32) {
    const UPRIGHT: i32 = 2;
    let (left, top) = (cell.x + dx, row(cell.y) - ABOVE);
    for (y, &dots) in (0..HEIGHT).zip(wheel::shape(c)) {
        let black = |x: i32| x < WIDTH && dots >> (WIDTH - 1 - x) & 1 == 1;
        let mut x = 0;
        while x < WIDTH {
            let start = x;
            while black(x) {
                x += 1;
            }
            if x > start {
                let long = if x - start > UPRIGHT { (x - start) * cell.width / WIDTH } else { x - start };
                // Its middle goes to where it is in the width.
                let from = ((start + x) * cell.width / WIDTH - long) / 2;
                for x in from..from + long {
                    blacken(picture, left + x, top + y);
                }
            }
            x += 1;
        }
    }
}
