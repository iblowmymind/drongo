//! Drawn shapes as a document stores them: lines, curves, and the shapes
//! that can be filled.
use super::stroke::{Area, Pattern};
use super::zone::{Figure, Node};
use super::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Point {
    pub x: i32,
    pub y: i32,
}

/// The look of an arrow head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Head {
    Wide,
    Pointed,
    /// Drawn in at the back.
    Notched,
}

/// How a line ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    /// At its last point.
    Flush,
    /// Half its width further.
    Square,
    Round,
    Arrow(Head),
}

/// The line drawn along or around a shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Line {
    pub width: i32,
    pub pattern: Pattern,
    /// In the document's table of colors, like the other colors here.
    pub color: u16,
}

/// What a shape is filled with: black dots of a pattern, and between them
/// a color or whatever is below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Fill {
    pub pattern: [u16; 4],
    pub color: u16,
    /// Whether there is a gray in the pattern, not only a texture.
    pub gray: bool,
    pub ground: Option<u16>,
    /// The gray and the textures the pattern is of, for paper.
    pub shade: u8,
    pub textures: [bool; 5],
}

/// The mark drawn at a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    Round,
    Square,
    Triangle,
    Cross,
}

/// A shape, with places counted from the corner of its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    Line { from: Point, to: Point, line: Line, ends: [End; 2] },
    /// A part of a conic between two points, drawn to a third. The
    /// sharpness, of 65536, says how near.
    Curve { from: Point, control: Point, to: Point, sharpness: u16, line: Line, ends: [End; 2] },
    /// `width` is its line's, also of one that is not drawn.
    Rectangle { area: Area, width: i32, line: Option<Line>, fill: Option<Fill> },
    /// The same.
    Ellipse { area: Area, width: i32, line: Option<Line>, fill: Option<Fill> },
    /// Its corners are in eighths of a point.
    Triangle { corners: [Point; 3], width: i32, line: Option<Line>, fill: Option<Fill> },
    /// A slice of a pie: its center, and where its arc begins, has its
    /// middle and ends.
    Slice { center: Point, from: Point, middle: Point, to: Point, radius: i32, line: Option<Line>, fill: Option<Fill> },
    Mark { at: Point, size: i32, mark: Mark, hollow: bool, color: u16 },
}

/// The widest line the editor offers is 6 points.
fn line(node: Node<'_>, color: usize) -> Result<Option<Line>> {
    let width = node.points(14)?;
    let pattern = match node.word(15)? >> 12 {
        1 => Pattern::Solid,
        2 => Pattern::Dashed,
        3 => Pattern::Dotted,
        4 => Pattern::Double,
        5 => Pattern::Broken,
        _ => return Ok(None),
    };
    Ok(Some(Line { width, pattern, color: node.word(color)? }).filter(|l| l.width > 0))
}

fn end(kind: u16, head: u16) -> End {
    match (kind & 7, head & 0xF) {
        (1, _) => End::Square,
        (2, _) => End::Round,
        (3, 2) => End::Arrow(Head::Pointed),
        (3, 3) => End::Arrow(Head::Wide),
        (3, _) => End::Arrow(Head::Notched),
        _ => End::Flush,
    }
}

fn ends(node: Node<'_>) -> Result<[End; 2]> {
    let [looks, last] = [node.word(15)?, node.word(16)?];
    Ok([end(looks >> 9, looks), end(looks >> 6, last >> 12)])
}

fn fill(node: Node<'_>) -> Result<Option<Fill>> {
    let shading = node.word(16)?;
    const GRAYS: [[u16; 4]; 4] = [[0; 4], [0xAAAA, 0, 0xAAAA, 0], [0xAAAA, 0x5555, 0xAAAA, 0x5555], [0xAAAA, 0xFFFF, 0xAAAA, 0xFFFF]];
    /// Lines up, across, down and up to the right, and dots.
    const TEXTURES: [(u16, [u16; 4]); 5] = [
        (0x800, [0x4444; 4]),
        (0x400, [0, 0, 0xFFFF, 0]),
        (0x200, [0x4444, 0x2222, 0x1111, 0x8888]),
        (0x100, [0x4444, 0x8888, 0x1111, 0x2222]),
        (0x080, [0, 0, 0x3333, 0x3333]),
    ];
    const SOLID: u16 = 4;
    let gray = shading >> 12;
    let mut pattern = GRAYS.get(usize::from(gray)).copied().unwrap_or([0; 4]);
    for (_, texture) in TEXTURES.iter().filter(|(bit, _)| shading & bit != 0) {
        for (row, more) in pattern.iter_mut().zip(texture) {
            *row |= more;
        }
    }
    let ground = if gray == SOLID { Some(node.word(19)?) } else { None };
    let shade = if gray < SOLID { gray as u8 } else { 0 };
    let textures = TEXTURES.map(|(bit, _)| shading & bit != 0);
    Ok(Some(Fill { pattern, shade, textures, gray: (1..SOLID).contains(&gray), color: node.word(18)?, ground }).filter(|f| f.ground.is_some() || f.pattern != [0; 4]))
}

impl Shape {
    /// The shape a node describes, if it can be seen.
    pub fn read(figure: Figure, node: Node<'_>) -> Result<Option<Shape>> {
        let number = |at: usize| Ok(i32::from(node.word(at)?.cast_signed()));
        let point = |at: usize| Ok(Point { x: number(at)?, y: number(at + 1)? });
        let [width, height] = [node.points(6)?, node.points(7)?];
        let area = Area { x: 0, y: 0, width, height };
        Ok(Some(match figure {
            Figure::Line => {
                let [from, to] = match node.word(15)? >> 4 & 3 {
                    0 => [(0, 0), (width, 0)],
                    1 => [(0, 0), (0, height)],
                    2 => [(0, 0), (width, height)],
                    _ => [(0, height), (width, 0)],
                }.map(|(x, y)| Point { x, y });
                let Some(line) = line(node, 17)? else { return Ok(None) };
                Shape::Line { from, to, line, ends: ends(node)? }
            }
            Figure::Curve => {
                let Some(line) = line(node, 17)? else { return Ok(None) };
                Shape::Curve { from: point(18)?, control: point(20)?, to: point(22)?, sharpness: node.word(24)?, line, ends: ends(node)? }
            }
            Figure::Rectangle => Shape::Rectangle { area, width: node.points(14)?, line: line(node, 17)?, fill: fill(node)? },
            Figure::Ellipse => {
                // An ellipse's gray covers what is below it. Other shapes'
                // grays, and all textures, let it show through.
                const WHITE: u16 = 0;
                let fill = fill(node)?.map(|f| Fill { ground: f.ground.or(f.gray.then_some(WHITE)), ..f });
                Shape::Ellipse { area, width: node.points(14)?, line: line(node, 17)?, fill }
            }
            Figure::Triangle => {
                // Each number has a word of 65536ths before it, which the screen leaves out.
                let corner = |at: usize| Ok(Point { x: node.points(at + 1)?, y: node.points(at + 3)? });
                Shape::Triangle { corners: [corner(20)?, corner(24)?, corner(28)?], width: node.points(14)?, line: line(node, 17)?, fill: fill(node)? }
            }
            Figure::Slice => Shape::Slice {
                center: point(20)?,
                from: point(22)?,
                to: point(24)?,
                radius: node.points(26)?,
                middle: point(27)?,
                line: line(node, 17)?,
                fill: fill(node)?,
            },
            Figure::Point => {
                let [hollow, mark] = node.bytes(15)?;
                let mark = match mark {
                    0 => Mark::Round,
                    1 => Mark::Square,
                    2 => Mark::Triangle,
                    _ => Mark::Cross,
                };
                Shape::Mark { at: Point { x: 0, y: 0 }, size: node.points(14)?, mark, hollow: hollow != 0, color: node.word(16)? }
            }
        }))
    }
}
