//! The background and the border of a frame.
use super::stroke::{Area, Direction, Pattern, Stroke};
use super::text::Form;
use super::zone::{Kind, Node};
use super::Result;

/// Among the looks of a frame.
const TRANSPARENT: u16 = 0x100;

/// Whether a frame stands in the text or in another frame. The border of
/// the first is inside its area, that of the second around its edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Inside {
    Text,
    Frame,
}

/// What a border goes around.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Edge {
    Frame,
    Button,
    TableFrame,
    /// A table whose frame leaves the border to it.
    Table,
    /// The same with a dotted border, which goes around the table on the
    /// screen and is a line on paper.
    DottedTable,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Border {
    pub stroke: Stroke,
    pub edge: Edge,
    pub inside: Inside,
    /// What it goes around.
    pub area: Area,
    /// The frame with its captions; for a table, where its lines may print.
    pub whole: Area,
}

impl Border {
    /// How thick it is altogether.
    pub fn thickness(&self) -> i32 {
        if self.stroke.pattern == Pattern::Double { 3 * self.stroke.width } else { self.stroke.width }
    }

    /// The same with half of its lines above and below its area.
    pub fn higher(self) -> Border {
        let half = self.thickness() / 2;
        let more = |area: Area| Area { y: area.y - half, height: area.height + 2 * half, ..area };
        Border { area: more(self.area), whole: more(self.whole), ..self }
    }

    /// The rectangles it is on the screen.
    pub fn areas(&self, form: Form) -> Vec<Area> {
        if self.edge == Edge::DottedTable && form.is_viewpoint() {
            let (stroke, area) = self.dotted();
            return stroke.around_table(area, form);
        }
        let line = match (self.inside, self.edge) {
            (Inside::Text, Edge::Frame | Edge::TableFrame) => self.middle(),
            (Inside::Frame, _) | (_, Edge::Button | Edge::Table | Edge::DottedTable) => self.area,
        };
        match self.edge {
            Edge::Button => self.stroke.button(line, form),
            Edge::TableFrame | Edge::Table | Edge::DottedTable => self.stroke.around_table(line, form),
            Edge::Frame => self.stroke.around(line, form),
        }
    }

    /// A dotted border as it is printed, and as ViewPoint shows it: as wide as
    /// the number that a dotted look has, along the edge of its table.
    pub fn dotted(&self) -> (Stroke, Area) {
        const DOTTED: i32 = 4;
        let Area { x, y, width, height } = self.area;
        (Stroke { width: DOTTED, ..self.stroke }, Area { x: x - 1, y: y - 1, width: width + 3, height: height + 3 })
    }

    /// The middle of its line if none of it leaves the area.
    pub fn middle(&self) -> Area {
        let thickness = self.thickness();
        let Area { x, y, width, height } = self.area;
        Area { x: x + thickness / 2, y: y + thickness / 2, width: width - thickness, height: height - thickness }
    }
}

/// What a frame looks like, by the words from `at` on.
pub(super) struct Looks {
    /// `None` lets what is below show through.
    pub background: Option<u16>,
    /// Its background has no color at all, which printers are told.
    pub unfilled: bool,
    /// Its thickness is stored, which a double line shares with the space
    /// between.
    pub border: Option<Stroke>,
}

impl Looks {
    pub fn read(node: Node<'_>, at: usize) -> Result<Looks> {
        const NO_COLOR: u16 = 0x7FFF;
        let thickness = node.points(at)?;
        let looks = node.word(at + 1)?;
        let pattern = match looks >> 12 {
            1 => Some(Pattern::Solid),
            2 => Some(Pattern::Dashed),
            3 => Some(Pattern::Dotted),
            4 => Some(Pattern::Double),
            5 => Some(Pattern::Broken),
            _ => None,
        };
        let color = node.word(at + 2)?;
        let fill = node.word(at + 3)?;
        let background = Some(fill).filter(|&color| looks & TRANSPARENT == 0 && color != NO_COLOR);
        let border = pattern.filter(|_| thickness > 0).map(|pattern| {
            let width = if pattern == Pattern::Double { thickness / 3 } else { thickness };
            Stroke { width, pattern, color }
        });
        Ok(Looks { background, unfilled: fill == NO_COLOR, border })
    }

    /// Whether what is below shows, even without a background's color.
    pub fn is_transparent(node: Node<'_>, at: usize) -> Result<bool> {
        Ok(node.word(at + 1)? & TRANSPARENT != 0)
    }
}

/// A line of a table.
#[derive(Debug, Clone, Copy)]
pub(super) struct Rule {
    pub stroke: Stroke,
    pub x: i32,
    pub y: i32,
    pub direction: Direction,
    pub len: i32,
    /// The corner of the part of the table it belongs to.
    pub from: (i32, i32),
    /// The area the line prints in, if it is in a frame with a border that
    /// stands in text.
    pub framed: Option<Area>,
}

impl Rule {
    pub fn areas(&self, form: Form) -> Vec<Area> {
        self.stroke.line(self.x, self.y, self.direction, self.len, form)
    }

    pub fn end(&self) -> (i32, i32) {
        match self.direction {
            Direction::Across => (self.x + self.len, self.y),
            Direction::Down => (self.x, self.y + self.len),
        }
    }
}

impl Edge {
    pub fn of(kind: Kind) -> Edge {
        match kind {
            Kind::Button => Edge::Button,
            Kind::TableFrame => Edge::TableFrame,
            _ => Edge::Frame,
        }
    }
}
