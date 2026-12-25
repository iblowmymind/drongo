//! What a line says, to be found, selected and copied.
use super::super::reading::Line;
use super::draw::{row, POINTS, RESOLUTION};
use super::line::{Cell, Shown};
use super::wheel::{HEIGHT, UNKNOWN};
use super::LINE;

/// Pixels in points.
fn points(pixels: i32) -> f32 {
    pixels as f32 * POINTS as f32 / RESOLUTION as f32
}

/// The text of one line of the page: a new one begins after a tab, and where
/// the paper moved a line or more. A number stays with the word before it if
/// its column moves it by no more than a space.
pub(super) fn lines(cells: &[Cell]) -> Vec<Line> {
    let goes_on = |a: &Cell, b: &Cell| {
        let most = [a, b].into_iter().find(|c| blank(c)).map_or(0, |space| space.width);
        b.x - a.x - a.width <= most && (b.y - a.y).abs() < LINE
    };
    cells.chunk_by(goes_on).filter_map(line).collect()
}

fn blank(cell: &Cell) -> bool {
    matches!(cell.shown, Shown::Space | Shown::CodedSpace)
}

fn line(cells: &[Cell]) -> Option<Line> {
    let kept = &cells[cells.iter().position(|c| !blank(c))?..=cells.iter().rposition(|c| !blank(c))?];
    let first = kept.first()?;
    let mut end = 0;
    let after = kept.iter().skip(1).map(|c| c.x).chain([i32::MIN]);
    let ends = kept.iter().zip(after).map(|(cell, next)| {
        // What is struck over a character before it adds nothing.
        end = end.max(next.max(cell.x + cell.width) - first.x);
        points(end)
    });
    Some(Line {
        at: (points(first.x), points(row(first.y))),
        toward: (1.0, 0.0),
        size: points(HEIGHT),
        ends: ends.collect(),
        text: kept.iter().map(|cell| character(cell.shown)).collect(),
    })
}

fn character(shown: Shown) -> char {
    match shown {
        Shown::Character(UNKNOWN) => char::REPLACEMENT_CHARACTER,
        Shown::Character(c) => c,
        Shown::Space | Shown::CodedSpace => ' ',
    }
}
