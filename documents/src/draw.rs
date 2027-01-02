//! Pictures of pages.
use super::beside::Edition;
use super::layout::{missing, Line, LINK_WIDTH, Marked, Placed, Role, SOFT_HYPHEN};
use super::palette;
use super::screen_font::Glyph;
use super::stroke::Area;
use super::text::{Color, Form, Underline, BLACK, LINK};
use super::vertical::Orientation;
use super::Size;

/// What besides the printed page is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// What prints, and the grids of graphics frames, which do not.
    Printed,
}

/// A page's pixels, row by row, each red, green and blue.
pub struct Picture {
    pub size: Size,
    pub pixels: Vec<Color>,
    /// The frame that is being drawn in, which nothing leaves.
    clip: Area,
}

/// What a pixel that is turned around becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Turning {
    /// The color beside its own in GVWin's table. Black and white are the
    /// opposite of each other everywhere.
    Opposite,
    /// The one beside it in the table of GlobalView for X.
    Neighbor,
}

impl Turning {
    fn of(self, color: Color) -> Color {
        match self {
            Turning::Opposite => palette::turned(color),
            Turning::Neighbor => palette::turned_by_x(color),
        }
    }
}

/// What an area is filled with.
#[derive(Debug, Clone, Copy)]
pub(super) enum Paint {
    Solid(Color),
    /// A pattern of 16 by 4 pixels that begins at `origin`, in one color
    /// over another or over what is there.
    Pattern { bits: [u16; 4], color: Color, ground: Option<Color>, origin: (i32, i32) },
}

const WHITE: Color = [0xFF; 3];

impl Picture {
    /// White paper. The size has been checked against `LARGEST`.
    pub(super) fn new(size: Size) -> Picture {
        Picture { size, pixels: vec![WHITE; (size.width * size.height) as usize], clip: Area { x: 0, y: 0, width: size.width, height: size.height } }
    }

    /// Draws only within an area from now on.
    pub(super) fn cut(&mut self, area: Area) {
        self.clip = area.within(Area { x: 0, y: 0, width: self.size.width, height: self.size.height });
    }

    /// The area nothing is drawn outside of.
    pub(super) fn shown(&self) -> Area {
        self.clip
    }

    pub(super) fn bottom(&self) -> i32 {
        self.clip.y + self.clip.height
    }

    pub(super) fn set(&mut self, x: i32, y: i32, color: Color) {
        if (self.clip.x..self.clip.x + self.clip.width).contains(&x) && (self.clip.y..self.clip.y + self.clip.height).contains(&y) {
            self.pixels[(y * self.size.width + x) as usize] = color;
        }
    }

    /// Turns a pixel around, into its other color.
    pub(super) fn turn(&mut self, x: i32, y: i32, turning: Turning) {
        if let (true, Some(pixel)) = (x < self.size.width, self.pixels.get((y * self.size.width + x) as usize)) {
            self.set(x, y, turning.of(*pixel));
        }
    }

    pub(super) fn fill(&mut self, area: Area, color: Color) {
        let area = area.within(self.clip);
        for y in area.y..area.y + area.height {
            for x in area.x..area.x + area.width {
                self.set(x, y, color);
            }
        }
    }

    pub(super) fn areas(&mut self, areas: Vec<Area>, color: Color) {
        for area in areas {
            self.fill(area, color);
        }
    }

    pub(super) fn paint(&mut self, area: Area, paint: Paint) {
        let (bits, color, ground, origin) = match paint {
            Paint::Solid(color) => return self.fill(area, color),
            Paint::Pattern { bits, color, ground, origin } => (bits, color, ground, origin),
        };
        let area = area.within(self.clip);
        for y in area.y..area.y + area.height {
            let row = bits[(y - origin.1).rem_euclid(4) as usize];
            for x in area.x..area.x + area.width {
                if row << (x - origin.0).rem_euclid(16) & 0x8000 != 0 {
                    self.set(x, y, color);
                } else if let Some(ground) = ground {
                    self.set(x, y, ground);
                }
            }
        }
    }

    /// Shows a character's picture from the pixel where it begins, as far as
    /// it is in some of the page's columns.
    pub(super) fn stamp(&mut self, glyph: &Glyph<'_>, x: i32, y: i32, room: impl std::ops::RangeBounds<i32>) {
        for row in 0..glyph.height {
            for column in glyph.columns().filter(|&column| room.contains(&(x + column)) && glyph.black(column, row)) {
                self.set(x + column, y + row, BLACK);
            }
        }
    }

    pub(super) fn line(&mut self, line: &Line<'_>, View::Printed: View) {
        if line.orientation == Orientation::Down {
            return self.down(line);
        }
        self.highlight(line);
        for c in &line.characters {
            // The workstation raises letters that took their accents twice.
            let raised = if matches!(c.mark, Marked::Under { .. }) { c.raised + c.raised.max(0) } else { c.raised };
            self.character(c, line.baseline - raised, line);
            self.rules(c, line);
        }
    }

    /// A line that runs down: each character stands upright in the middle.
    fn down(&mut self, line: &Line<'_>) {
        let (begin, columns) = (line.rows.end - line.height, line.rows.clone());
        for c in &line.characters {
            if let Some(color) = c.style.highlight {
                self.fill(Area { x: columns.start, y: c.x, width: columns.end - columns.start, height: c.width }, color);
            }
        }
        for c in &line.characters {
            let size = i32::from(c.style.face.size);
            let middle = |wide: i32| begin + (line.height - wide).div_euclid(2) + c.raised;
            let mut show = |glyph: &Glyph<'_>, left: i32, top: i32| {
                for row in 0..glyph.height {
                    for x in glyph.columns().filter(|&x| columns.contains(&(left + x)) && glyph.black(x, row)) {
                        self.set(left + x, top + row, c.style.color);
                    }
                }
            };
            match &c.glyph {
                _ if matches!(c.role, Role::Tab { .. }) => {}
                Some(glyph) => show(glyph, middle(glyph.columns().len() as i32) - glyph.columns().start, c.x),
                None => {
                    let wide = missing(&c.style)[0] - 2;
                    self.fill(Area { x: middle(wide), y: c.x, width: wide, height: size - size / 4 + 1 }, c.style.color);
                }
            }
            let under: &[i32] = match c.style.underline {
                Underline::None => &[],
                Underline::Single => &[0],
                Underline::Double => &[0, 2],
            };
            // Lines under text are at its right.
            for across in under.iter().map(|&more| size / 2 - 1 + more).chain(c.style.strikeout.then_some(0)) {
                self.fill(Area { x: begin + line.height / 2 + across, y: c.x, width: 1, height: c.width }, c.style.ruling);
            }
        }
    }

    /// What is behind highlighted text, a pixel wider at both its ends.
    fn highlight(&mut self, line: &Line<'_>) {
        let mut follows = false;
        for c in &line.characters {
            if let Some(color) = c.style.highlight {
                for y in line.rows.clone() {
                    for x in c.x - i32::from(!follows)..=c.x + c.width {
                        self.set(x, y, color);
                    }
                }
            }
            follows = c.style.highlight.is_some();
        }
    }

    /// A black box with a white question or exclamation mark in it.
    fn link(&mut self, c: &Placed<'_>, baseline: i32) {
        const HEIGHT: i32 = 14;
        const ABOVE: i32 = 11;
        /// Where the mark begins in the box.
        const MARK: (i32, i32) = (5, 3);
        const QUESTION: [u8; 8] = [0b0111_1000, 0b1100_1100, 0b1100_1100, 0b0001_1000, 0b0011_0000, 0, 0b0011_0000, 0b0011_0000];
        const EXCLAMATION: [u8; 8] = [0b0011_0000, 0b0011_0000, 0b0011_0000, 0b0011_0000, 0b0011_0000, 0, 0b0011_0000, 0b0011_0000];
        let white = if c.code == LINK { QUESTION } else { EXCLAMATION };
        for y in 0..HEIGHT {
            let round = i32::from(y == 0 || y == HEIGHT - 1);
            for x in round..LINK_WIDTH - round {
                let bit = |row: u8| (0..8).contains(&(x - MARK.0)) && row >> (7 - (x - MARK.0)) & 1 == 1;
                let is_white = usize::try_from(y - MARK.1).ok().and_then(|row| white.get(row)).is_some_and(|&row| bit(row));
                self.set(c.x + x, baseline - ABOVE + y, if is_white { WHITE } else { BLACK });
            }
        }
    }

    /// A picture that goes past the end of the strip goes on where the strip's
    /// next row begins. What is before the beginning is lost, but ViewPoint
    /// shows it at the end of the row above.
    fn character(&mut self, c: &Placed<'_>, baseline: i32, &Line { ref rows, ref strip, form, .. }: &Line<'_>) {
        if c.role == Role::Link {
            return self.link(c, baseline);
        }
        let Some(glyph) = &c.glyph else {
            return if !matches!(c.role, Role::Tab { .. }) { self.missing(c, baseline) };
        };
        let kept = |x: i32| x >= strip.start || form.is_viewpoint();
        let mut dot = |x: i32, y: i32| {
            let across = (strip.end - strip.start).max(1);
            let past = (x - strip.start).div_euclid(across);
            if rows.contains(&y) && rows.contains(&(y + past)) {
                self.set(x - past * across, y + past, c.style.color);
            }
        };
        if form == Form::Star && c.code == SOFT_HYPHEN {
            // The same in every font.
            return (c.x + 1..=c.x + 3).for_each(|x| dot(x, baseline - 4));
        }
        let mut show = |glyph: &Glyph<'_>, x: i32, top: i32| {
            for row in 0..glyph.height {
                for column in glyph.columns().filter(|&column| kept(x + column) && glyph.black(column, row)) {
                    dot(x + column, top + row);
                }
            }
        };
        let Marked::Under { moved, accents } = &c.mark else { return show(glyph, c.x, baseline - glyph.ascent) };
        show(glyph, c.x + moved[0], baseline - glyph.ascent);
        for accent in accents {
            show(&accent.glyph, c.x + accent.across[0], baseline - accent.glyph.ascent + accent.down[0]);
        }
    }

    /// The black box shown for a character no font has.
    fn missing(&mut self, c: &Placed<'_>, baseline: i32) {
        let size = i32::from(c.style.face.size);
        for y in baseline - (size - size / 4)..=baseline {
            for x in c.x + 1..c.x + missing(&c.style)[0] - 1 {
                self.set(x, y, BLACK);
            }
        }
    }

    fn rules(&mut self, c: &Placed<'_>, &Line { baseline, ref rows, ref strip, form, edition, .. }: &Line<'_>) {
        // Star's fonts for text with a line have it in their characters, and
        // a tab is none.
        if form == Form::Star && matches!(c.role, Role::Tab { .. }) {
            return;
        }
        let ascent = c.ascent + c.raised;
        let under: &[i32] = match c.style.underline {
            Underline::None => &[],
            Underline::Single => &[0],
            Underline::Double => &[0, 2],
        };
        let below = match form {
            Form::Star | Form::Short => 0,
            _ if matches!(edition, Edition::Xws | Edition::X1) => 0,
            Form::Words | Form::Bytes if c.style.face.size == 18 => 3,
            Form::Words | Form::Bytes => ascent / 3 - 1,
        };
        // The line through what a revision took out begins a pixel before it,
        // and those under what it put in end one behind it.
        let more = i32::from(c.style.ruling != c.style.color);
        let under = under.iter().map(|&row| (below + row, c.x..c.x + c.width + more));
        let struck = c.style.strikeout.then_some((-(ascent * 4 / 10), c.x - more..c.x + c.width));
        for (row, across) in under.chain(struck).filter(|(row, _)| rows.contains(&(baseline + row))) {
            for x in across {
                self.set(x, baseline + row, c.style.ruling);
            }
            // ViewPoint and XWS go on in the row below here, too.
            if (form.is_viewpoint() || edition == Edition::Xws) && rows.contains(&(baseline + row + 1)) {
                for x in strip.end..c.x + c.width {
                    self.set(x - strip.end + strip.start, baseline + row + 1, c.style.ruling);
                }
            }
        }
    }
}
