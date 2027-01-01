//! The pictures in bitmap frames: rows of dots with their number to the
//! meter, kept in a segment of their own.
use super::draw::Picture;
use super::stroke::Area;
use super::zone::{Node, Ref};
use super::text::Color;
use super::{long, palette, word, words, DocumentError, Result, PAGE};

const SEAL: u16 = 0x5BA0;
/// The words before a picture's dots, and before those of XWS.
const HEADER: usize = 16;
const OLDER_HEADER: usize = 14;
/// A color of a picture, its Y, E and S and nothing.
const COLOR: usize = 8;
/// Where a frame's words about its picture begin.
const TRAIT: usize = 14;
/// And the color of its dots.
pub(super) const IMAGE_COLOR: usize = TRAIT + 8;

/// Where a picture stands in its frame, across or down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Begin,
    Center,
    End,
}

impl Side {
    /// 1 is the center, 2 the right or bottom, 3 the left or top.
    fn read(bits: u16) -> Option<Side> {
        match bits & 3 {
            0 => None,
            1 => Some(Side::Center),
            2 => Some(Side::End),
            _ => Some(Side::Begin),
        }
    }

    fn place(self, room: i32, len: i32) -> i32 {
        match self {
            Side::Begin => 0,
            Side::Center => (room - len) / 2,
            Side::End => room - len,
        }
    }
}

/// How large a picture is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    /// By its own dots to the inch, or by these.
    Resolution(u16),
    /// At a percentage of its own size.
    Percent { scale: u16, across: Side, down: Side },
    /// As large as the frame allows without changing its shape.
    Whole,
    /// As large as the frame.
    Stretched,
}

/// A picture in its frame.
#[derive(Debug, Clone, Copy)]
pub(super) struct Framed {
    pub area: Area,
    fit: Fit,
    number: usize,
    segment: u16,
    /// What its dots are drawn with, in the document's table of colors.
    pub color: u16,
    /// Otherwise paper has another picture, from a file.
    pub prints: bool,
}

impl Framed {
    pub fn read(node: Node<'_>, area: Area) -> Result<Option<Framed>> {
        const NONE: u16 = 0xFFFF;
        let w = |at: usize| node.word(TRAIT + at);
        let looks = w(0)?;
        // What the screen shows can be a file on the desktop, which is not here.
        let is_elsewhere = w(5)? != 0;
        if w(1)? == NONE || is_elsewhere {
            return Ok(None);
        }
        let fit = match (Side::read(looks >> 14), Side::read(looks >> 12)) {
            (None, None) => Fit::Resolution(w(7)?),
            (Some(across), Some(down)) => Fit::Percent { scale: looks >> 2 & 0x3FF, across, down },
            (None, Some(_)) => Fit::Whole,
            (Some(_), None) => Fit::Stretched,
        };
        Ok(Some(Framed { area, fit, number: w(1)?.into(), segment: w(2)?, color: node.word(IMAGE_COLOR)?, prints: w(6)? == 0 }))
    }

    /// The name of a file that the printer has, and prints in the frame.
    pub fn on_printer(node: Node<'_>) -> Result<Option<Ref>> {
        const ON_PRINTER: u16 = 2;
        Ok(node.link(TRAIT + 6)?.filter(|_| node.word(TRAIT).is_ok_and(|looks| looks & ON_PRINTER != 0)))
    }
}

/// Meters between dots, as two numbers.
pub(super) type Pitch = [usize; 2];

const POINTS_TO_THE_METER: usize = 720_000;
/// A point is 254 of 720,000 parts of a meter.
const POINT: usize = 254;
pub(super) const POINTS: Pitch = [POINT, POINTS_TO_THE_METER];

/// How many dots of one pitch are as long as so many of another.
pub(super) fn measured(len: usize, [part, whole]: Pitch, other: Pitch) -> usize {
    (len * part * other[1]).checked_div(whole * other[0] / 2).unwrap_or(0).div_ceil(2)
}

/// A picture with the size it is shown at.
pub(super) struct Standing<'a> {
    pub area: Area,
    pub dots: Dots<'a>,
    pub pitch: [Pitch; 2],
    /// In points.
    pub size: [usize; 2],
    /// Where its first dot is, from the frame's corner.
    pub begin: (i32, i32),
}

pub(super) struct Dots<'a> {
    pub width: usize,
    pub height: usize,
    pitch: [Pitch; 2],
    /// Bits from row to row.
    row: usize,
    /// Bits to the dot.
    pub bits: usize,
    /// The Y, E and S of each number a dot can have. None if it is black and
    /// white.
    pub colors: Vec<[i16; 3]>,
    dots: &'a [u8],
}

impl<'a> Dots<'a> {
    fn read(segment: &'a [u8], number: usize) -> Result<Dots<'a>> {
        let damaged = || DocumentError::Damaged("a picture");
        let index = words(segment.get(..PAGE).ok_or_else(damaged)?);
        // A segment begins with the first page and the pages of each picture.
        let entry = number.checked_mul(4).ok_or_else(damaged)?;
        // GlobalView for X can have the high half of a long number first. No
        // picture is on the first page.
        let high_first = word(&index, entry)? == 0;
        let long = |words: &[u16], at, high_first| if high_first { Ok(usize::from(word(words, at + 1)?) | usize::from(word(words, at)?) << 16) } else { long(words, at) };
        let (page, pages) = (long(&index, entry, high_first)?, long(&index, entry + 2, high_first)?);
        let bytes = page.checked_mul(PAGE).and_then(|at| segment.get(at..)).ok_or_else(damaged)?;
        let head = words(bytes.get(..2 * HEADER).ok_or_else(damaged)?);
        let w = |at| word(&head, at).map(usize::from);
        if word(&head, 0)? != SEAL {
            return Err(damaged());
        }
        // XWS kept the number of pages where the colors are now, and nothing
        // after it.
        let older = w(12)? == pages && w(14)? != pages || high_first && long(&head, 12, true)? == pages;
        // Its own long numbers can have the high half first too: the parts of
        // a meter a dot is wide are few.
        let head_high_first = w(1)? == 0;
        let part = |at| long(&head, at, head_high_first);
        let (bits, colors) = if older { (1, 0) } else { (w(12)?, w(13)?) };
        let bytes = &bytes[2 * if older { OLDER_HEADER } else { HEADER }..];
        let (colors, bytes) = bytes.split_at_checked(colors * COLOR).ok_or_else(damaged)?;
        let dots = Dots {
            width: w(9)?,
            height: w(10)?,
            pitch: [[part(1)?, part(3)?], [part(5)?, part(7)?]],
            row: w(11)?,
            bits,
            colors: colors.as_chunks::<COLOR>().0.iter().map(|color| [0, 2, 4].map(|at| i16::from_be_bytes([color[at], color[at + 1]]))).collect(),
            dots: bytes,
        };
        if !matches!(bits, 1 | 2 | 4 | 8) || bits > 1 && dots.colors.is_empty() || dots.width * bits > dots.row || dots.pitch.as_flattened().contains(&0) || dots.row * dots.height > dots.dots.len() * 8 {
            return Err(damaged());
        }
        Ok(dots)
    }

    pub fn number(&self, x: usize, y: usize) -> usize {
        let at = y * self.row + x * self.bits;
        usize::from(self.dots[at / 8] << (at % 8) >> (8 - self.bits))
    }

    /// Whether a dot is black on paper without colors: there, each color less
    /// than half as light as white is.
    pub fn black(&self, x: usize, y: usize) -> bool {
        const HALF: i16 = 5000;
        let number = self.number(x, y);
        if self.colors.is_empty() { number != 0 } else { self.colors.get(number).is_some_and(|&[light, ..]| light < HALF) }
    }
}

/// The pictures of a document, by the segment they are in.
pub(super) struct Images(Vec<(u16, Vec<u8>)>);

impl Images {
    pub fn new(segments: &[(u16, &[u8])]) -> Images {
        /// Those before hold the pages, the text and the style sheets.
        const FIRST: u16 = 5;
        Images(segments.iter().filter(|s| s.0 >= FIRST).map(|&(id, bytes)| (id, bytes.to_vec())).collect())
    }

    /// A picture as it stands in its frame. One that is damaged stays away,
    /// as in the real software.
    pub fn find(&self, framed: Framed) -> Option<Standing<'_>> {
        let (_, segment) = self.0.iter().find(|s| s.0 == framed.segment)?;
        let dots = Dots::read(segment, framed.number).ok()?;
        let Area { width, height, .. } = framed.area;
        let (room_across, room_down) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
        if room_across == 0 || room_down == 0 {
            return None;
        }
        let [mut across, mut down] = dots.pitch;
        match framed.fit {
            Fit::Resolution(0) | Fit::Percent { scale: 0 | 100, .. } => {}
            Fit::Resolution(inch) => (across, down) = ([POINT, usize::from(inch) * 10_000], [POINT, usize::from(inch) * 10_000]),
            Fit::Percent { scale, .. } => {
                across[1] = across[1] * 100 / usize::from(scale);
                down[1] = down[1] * 100 / usize::from(scale);
            }
            Fit::Whole => {
                let parts = (dots.width * POINTS_TO_THE_METER / room_across).max(dots.height * POINTS_TO_THE_METER / room_down);
                (across, down) = ([POINT, parts], [POINT, parts]);
            }
            Fit::Stretched => (across, down) = ([POINT, dots.width * POINTS_TO_THE_METER / room_across], [POINT, dots.height * POINTS_TO_THE_METER / room_down]),
        }
        let pitch = [across, down];
        let size = [measured(dots.width, across, POINTS), measured(dots.height, down, POINTS)];
        let [wide, high] = size.map(|n| i32::try_from(n).unwrap_or(i32::MAX / 2));
        let begin = match framed.fit {
            Fit::Percent { across, down, .. } => (across.place(width, wide), down.place(height, high)),
            Fit::Whole => (Side::Center.place(width, wide), Side::Center.place(height, high)),
            Fit::Resolution(_) | Fit::Stretched => (0, 0),
        };
        Some(Standing { area: framed.area, dots, pitch, size, begin })
    }

    /// Draws a picture in its frame.
    pub fn draw(&self, picture: &mut Picture, framed: Framed, color: Color) {
        let Some(Standing { area, dots, size: [wide, high], begin: (left, top), .. }) = self.find(framed) else { return };
        let Area { x, y, width, height } = area;
        let place = |room: i32, begin: i32, size: usize| {
            (begin.max(0)..room).filter_map(move |at| Some((at, usize::try_from(at - begin).ok().filter(|&n| n < size)?)))
        };
        let colors: Vec<Color> = dots.colors.iter().map(|&yes| palette::shown(yes)).collect();
        for (row, down) in place(height, top, high) {
            for (column, across) in place(width, left, wide) {
                let number = dots.number(across * dots.width / wide, down * dots.height / high);
                let shown = if colors.is_empty() { (number != 0).then_some(color) } else { colors.get(number).copied() };
                if let Some(shown) = shown {
                    picture.set(x + column, y + row, shown);
                }
            }
        }
    }
}
