//! Cards as Interpress masters, written as ViewCards writes them. Places are
//! in pixels of 72 to an inch, printed as the nearest mica.

use super::super::interpress::master::{op, variable};
use super::super::interpress::plain::Plain;
use super::super::letters::{lines, Letters};
use super::super::screen_font::{Face, ScreenFonts};
use super::super::stroke::Area;
use super::super::{DocumentError, Result};
use super::walk::{broken, broken_quarter, curve, distance, pointing, quarter, Spot, Step, Style};
use super::lists::{Edges, Entry, Row, Table};
use super::{Body, Card, Cards, Content, Fill, Font, Kind, Link, More, Pen, Raster, Shape, Side, Text, Tip, Yes, HATCHES};
use std::ops::Range;

/// The micas and the pixels of an inch.
const MICAS: i32 = 2540;
const PIXELS: i32 = 72;
/// Left free around a text in its frame, and around a link's icon and words.
pub(super) const TEXT_EDGE: i32 = 5;
pub(super) const LINK_EDGE: i32 = 2;
/// Between a card's name and what is on the card, and left of the name.
const NAME_EDGE: i32 = 3;
/// The widest line that prints at its width.
const WIDEST: i32 = 6;
/// The spots of a circle or a curve that are left out between two.
const APART: usize = 20;
/// The spots after which a line of them ends and another begins.
const PIECE: usize = 1600;
const BLACK: Yes = [0; 3];
const WHITE: Yes = [10_000, 0, 0];
/// What a table is ruled with.
const THIN: Pen = Pen { width: 1, style: Style::Solid, color: BLACK };
/// The imager's fonts that hold colors.
const GRAY: i32 = 47;
const HATCHED: i32 = 49;
/// How a line's ends look.
const BUTT: i32 = 0;
const ROUND: i32 = 2;
/// The highest gray, which is all of the color.
const FULL: u8 = 4;

/// The rows of each hatching on paper.
const HATCHINGS: [[u16; 16]; HATCHES] = [
    [60; 16],
    [0, 0, 0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [30, 15, 32775, 49155, 57345, 61440, 30720, 15360, 7680, 3840, 1920, 960, 480, 240, 120, 60],
    [60, 120, 240, 480, 960, 1920, 3840, 7680, 15360, 30720, 61440, 57345, 49155, 32775, 15, 30],
    [0, 0, 0, 0, 4080, 4080, 4080, 4080, 4080, 4080, 4080, 4080, 0, 0, 0, 0],
];

/// Two rows of each gray, which take turns.
pub(super) const GRAYS: [[u16; 2]; 5] = [[0, 0], [0x5555, 0], [0x5555, 0xAAAA], [0x5555, 0xFFFF], [0xFFFF, 0xFFFF]];

fn micas(pixels: i32) -> i32 {
    let [micas, points] = [MICAS, PIXELS].map(i64::from);
    ((2 * i64::from(pixels).abs() * micas + points) / (2 * points)) as i32 * pixels.signum()
}

fn pixels(micas: i32) -> i32 {
    ((2 * micas.abs() * PIXELS + MICAS) / (2 * MICAS)) * micas.signum()
}

fn spot((x, y): Spot) -> Spot {
    (micas(x), micas(y))
}

/// The nearest whole number.
fn part(number: i32, above: i32, below: i32) -> i32 {
    (f64::from(number) * f64::from(above) / f64::from(below)).round() as i32
}

impl Font {
    /// The face the fonts at hand have for it, or the workstation's own.
    pub(super) fn letters(self, fonts: &ScreenFonts) -> Letters<'_> {
        let mut letters = Letters::new(fonts);
        if self != Font::SYSTEM {
            let face = self.face();
            letters.face = Some(face).filter(|&face| fonts.shows(face, 0)).or(letters.face);
        }
        letters
    }
}

struct Paper<'a> {
    out: Plain<'a>,
    fonts: &'a ScreenFonts,
    /// The faces that are printed, by the numbers they are set under.
    faces: Vec<Option<Face>>,
    /// The rows that `GRAY` and `HATCHED` hold, if it is rows that they hold.
    held: [Option<[u16; 16]>; 2],
}

impl Cards {
    /// Some of the cards, counted from 0, as an Interpress master, each on
    /// sheets of its own. The workstation prints one at a time.
    pub fn interpress(&self, fonts: &ScreenFonts, cards: Range<usize>) -> Result<Vec<u8>> {
        Ok(print(fonts, self.cards.get(cards).ok_or(DocumentError::NoSuchPage)?))
    }
}

fn print(fonts: &ScreenFonts, cards: &[Card]) -> Vec<u8> {
    const SIZE: (i32, i32) = (7620, 18);
    let letters = Letters::new(fonts);
    let mut faces = Vec::new();
    for face in cards.iter().flat_map(|card| card.fonts()).filter_map(|font| font.letters(fonts).face) {
        if Some(face) != letters.face && !faces.contains(&face) {
            faces.push(face);
        }
    }
    let out = Plain::with(letters, SIZE, &faces);
    let mut paper = Paper { out, fonts, faces: [letters.face].into_iter().chain(faces.into_iter().map(Some)).collect(), held: [None; 2] };
    for card in cards {
        paper.card(card);
    }
    paper.out.finish()
}

impl Paper<'_> {
    fn number(&mut self, n: i32) {
        self.out.out.number(n);
    }

    fn op(&mut self, operator: u16) {
        self.out.out.op(operator);
    }

    fn put(&mut self, numbers: &[i32], operator: u16) {
        self.out.out.put(numbers, operator);
    }

    fn set(&mut self, value: i32, variable: i32) {
        self.put(&[value, variable], op::ISET);
    }

    /// How much black there is for a part of yellow.
    fn darkness(&mut self, y: i16) {
        const ALL: i32 = 10_000;
        match ALL - i32::from(y) {
            0 => self.number(0),
            dark => self.out.out.ratio(dark, ALL),
        }
    }

    fn color(&mut self, [y, ..]: Yes) {
        self.darkness(y);
        self.op(op::SETGRAY);
    }

    fn translate(&mut self, (x, y): Spot) {
        self.put(&[x, y], op::TRANSLATE);
        self.op(op::CONCATT);
    }

    /// Turns what follows over, across or down.
    fn turn(&mut self, x: i32, y: i32) {
        self.out.out.ratio(x, 1);
        self.out.out.ratio(y, 1);
        self.op(op::SCALE2);
        self.op(op::CONCATT);
    }

    fn begin(&mut self) {
        self.op(op::DOSAVESIMPLEBODY);
        self.op(op::LBRACE);
    }

    fn end(&mut self) {
        self.held = [None; 2];
        self.op(op::RBRACE);
    }

    fn rectangle(&mut self, [x, y, width, height]: [i32; 4]) {
        self.put(&[x, y, width, height], op::MASKRECTANGLE);
    }

    fn blank(&mut self, area: [i32; 4], color: Yes) {
        self.color(color);
        self.rectangle(area);
        self.color(BLACK);
    }

    fn card(&mut self, card: &Card) {
        self.page(card);
        let letters = self.out.letters;
        let line = height_of(letters);
        let name = card.name.split(|&code| code == NEW_LINE).next().unwrap_or_default();
        self.words(letters, name, card.color, (NAME_EDGE, 0), line);
        let first = line + NAME_EDGE;
        let room = card.paper.height - card.margins[0] - card.margins[1];
        match &card.more {
            More::Table(table) => return self.table(card, table, first, room),
            More::Outline(entries) => return self.outline(card, entries, first, room),
            More::None | More::Edges(_) => {}
        }
        let place = |body: &Body| (body.area.y + first, body.area.height);
        let pages = card.bodies.iter().map(place).map(|(y, height)| (y + height) / room).max().unwrap_or(0);
        for page in 0..=pages {
            if page > 0 {
                self.page(card);
            }
            for body in &card.bodies {
                let (y, height) = place(body);
                if (y / room..=(y + height) / room).contains(&page) {
                    self.begin();
                    self.translate(spot((body.area.x, y - room * page)));
                    self.body(body);
                    self.end();
                }
            }
            if let More::Edges(edges) = &card.more {
                self.edges(edges, first - room * page);
            }
            self.margins(card, 0);
        }
    }

    /// Ends a page with what its margins cover. `moved` is how far down, in
    /// micas, everything is moved.
    fn margins(&mut self, card: &Card, moved: i32) {
        let [above, below, left, right] = card.margins.map(micas);
        let (width, height) = (micas(card.paper.width), micas(card.paper.height));
        for [x, y, width, height] in [
            [width - left - right, 0, right, height - above],
            [0, height - above - below, width - left, below],
            [-left, -above, width, above],
            [-left, -above, left, height],
        ] {
            self.blank([x, y - moved, width, height], WHITE);
        }
        self.op(op::RBRACE);
    }

    /// The lines between the links of a browser, which are all this much
    /// lower than they are stored.
    fn edges(&mut self, Edges { edges, tip }: &Edges, down: i32) {
        let lower = |(x, y): Spot| (x, y + down);
        for edge in edges {
            let ends = edge.ends.map(lower);
            let turn = edge.turn().map(lower);
            match (turn, tip) {
                (None, _) => self.line(ends, [Tip::None, *tip], edge.pen, None),
                (Some(turn), Tip::Middle) => {
                    self.line([ends[0], turn], [Tip::None, Tip::End], edge.pen, None);
                    self.line([turn, ends[1]], [Tip::None; 2], edge.pen, None);
                }
                (Some(turn), _) => {
                    self.line([ends[0], turn], [Tip::None; 2], edge.pen, None);
                    self.line([turn, ends[1]], [Tip::None, *tip], edge.pen, None);
                }
            }
        }
    }

    /// The text of a row in its columns, and how high the row is with it.
    fn cells(&mut self, table: &Table, Row { cells, color, .. }: &Row, top: i32) -> i32 {
        let letters = table.font.letters(self.fonts);
        let height = height_of(letters);
        let mut left = 0;
        let mut most = 0;
        for (column, cell) in table.columns.iter().zip(cells) {
            let lines = lines(cell, |text| letters.fitting(text, column.width).shown);
            let shown = lines.iter().map(Vec::as_slice).filter(|_| !cell.is_empty());
            self.lines(letters, shown, *color, (left + TEXT_EDGE, top + TEXT_EDGE), height);
            left += column.width + 2 * TEXT_EDGE;
            most = most.max(lines.len() as i32);
        }
        most * height + 2 * TEXT_EDGE
    }

    /// The lines beside the columns, and the end of the page.
    fn columns(&mut self, card: &Card, table: &Table, top: i32, bottom: i32) {
        let mut left = 0;
        for width in table.columns.iter().map(|column| column.width + 2 * TEXT_EDGE).chain([0]) {
            self.line([(left, top), (left, bottom)], [Tip::None; 2], THIN, None);
            left += width;
        }
        self.margins(card, 0);
    }

    fn table(&mut self, card: &Card, table: &Table, first: i32, room: i32) {
        let width = table.columns.iter().map(|column| column.width + 2 * TEXT_EDGE).sum();
        let height = height_of(table.font.letters(self.fonts));
        let titles = Row { cells: table.columns.iter().map(|column| column.title.clone()).collect(), color: BLACK, kind: Kind::Table };
        let across = |paper: &mut Self, y: i32, thickness: i32| paper.line([(0, y), (width, y)], [Tip::None; 2], Pen { width: thickness, ..THIN }, None);
        let (mut top, mut y) = (first, first);
        for (at, row) in [&titles].into_iter().chain(&table.rows).enumerate() {
            let lines = |row: &Row| {
                let letters = table.font.letters(self.fonts);
                table.columns.iter().zip(&row.cells).map(|(column, cell)| lines(cell, |text| letters.fitting(text, column.width).shown).len() as i32).max().unwrap_or(0) * height + 2 * TEXT_EDGE
            };
            let high = lines(row);
            if at > 0 && y + high > room && y > top {
                self.columns(card, table, top, y);
                self.page(card);
                (top, y) = (0, 0);
            }
            if y == top {
                across(self, y, 1);
            }
            self.cells(table, row, y);
            self.gray(&Fill { gray: FULL, hatches: [false; HATCHES], behind: WHITE, front: BLACK });
            self.rectangle([0, micas(y), micas(width), micas(high)]);
            self.cells(table, row, y);
            y += high;
            across(self, y, if at == 0 { 2 } else { 1 });
        }
        self.columns(card, table, top, y);
    }

    fn outline(&mut self, card: &Card, entries: &[Entry], first: i32, room: i32) {
        let width = card.paper.width - card.margins[2] - card.margins[3];
        let mut y = first;
        self.translate((0, micas(first)));
        for entry in entries {
            let letters = entry.name.font.letters(self.fonts);
            let height = height_of(letters);
            let left = ICON * (entry.depth + 1);
            let beside = left + letters.measure(&entry.number).0;
            let lines = lines(&entry.name.text, |text| letters.fitting(text, width - beside).shown);
            let high = height * lines.len() as i32 + TEXT_EDGE;
            if y + high > room && y > 0 {
                self.margins(card, micas(y));
                self.page(card);
                y = 0;
            }
            let name = |paper: &mut Self| paper.lines(letters, lines.iter().map(Vec::as_slice), entry.name.color, (beside, TEXT_EDGE), height);
            name(self);
            self.gray(&Fill { gray: FULL, hatches: [false; HATCHES], behind: WHITE, front: BLACK });
            self.rectangle([0, 0, micas(width - beside), micas(high)]);
            if entry.number.is_empty() {
                self.color(entry.name.color);
                self.put(&[0], op::SETFONT);
            } else {
                self.words(letters, &entry.number, entry.name.color, (left, TEXT_EDGE), height);
            }
            name(self);
            self.translate((0, micas(high)));
            y += high;
        }
        self.margins(card, micas(y));
    }

    fn page(&mut self, card: &Card) {
        const FINEST: i32 = 100_000;
        const TURN: i32 = 90;
        let height = micas(card.paper.height);
        self.held = [None; 2];
        self.op(op::LBRACE);
        self.out.out.ratio(1, FINEST);
        self.op(op::SCALE);
        self.op(op::CONCATT);
        if height > micas(card.paper.width) {
            self.translate((0, height));
        } else {
            self.put(&[TURN], op::ROTATE);
            self.op(op::CONCATT);
        }
        self.turn(1, -1);
        self.translate((micas(card.margins[2]), micas(card.margins[0])));
        self.set(1, variable::PRIORITY);
        self.color(BLACK);
    }

    /// A line of text in a place this high.
    fn words(&mut self, letters: Letters, text: &[u16], color: Yes, at: Spot, height: i32) {
        self.lines(letters, [text], color, at, height);
    }

    fn lines<'a>(&mut self, letters: Letters, lines: impl IntoIterator<Item = &'a [u16]>, color: Yes, (x, y): Spot, height: i32) {
        let number = self.faces.iter().position(|&face| face == letters.face).unwrap_or(0);
        self.color(color);
        self.put(&[number as i32], op::SETFONT);
        let mut y = micas(y) - micas(below(letters));
        for line in lines {
            y += micas(height);
            self.put(&[micas(x), y], op::SETXY);
            self.out.show(line);
        }
    }

    fn body(&mut self, body: &Body) {
        let area = Area { x: 0, y: 0, ..body.area };
        match &body.content {
            Content::Text(text) => self.text(body, area, text),
            Content::Graphics(shapes) => {
                self.graphics(body, area);
                for shape in shapes {
                    self.shape(shape, area);
                }
            }
            Content::Link(link) => self.link(body, link),
            Content::Raster(raster) => {
                self.backed(body, area);
                self.raster(raster);
            }
            Content::Other => self.backed(body, area),
        }
    }

    /// Whole, however small its frame. Only a printer for black takes a card,
    /// so every color but the first is marked.
    fn raster(&mut self, raster: &Raster) {
        const FILL: usize = 32;
        let Raster { width, numbers, color, .. } = raster;
        if numbers.is_empty() {
            return;
        }
        let height = numbers.len() / width;
        let filled = height.next_multiple_of(FILL);
        self.op(op::DOSAVESIMPLEBODY);
        self.op(op::LBRACE);
        self.color(*color);
        self.out.out.ratio(MICAS, PIXELS);
        self.out.out.ratio(MICAS, PIXELS);
        self.op(op::SCALE2);
        self.op(op::CONCATT);
        for n in [*width as i32, filled as i32, 1, 1, 1, 1, -1] {
            self.number(n);
        }
        self.op(op::SCALE2);
        self.put(&[0, height as i32], op::TRANSLATE);
        self.op(op::CONCAT);
        // Columns, each from its lower end up.
        let marked = |x: usize, up: usize| up < height && numbers[(height - 1 - up) * width + x] != 0;
        let bytes = (0..*width).flat_map(|x| (0..filled).step_by(8).map(move |up| (x, up)));
        let bytes = bytes.map(|(x, up)| (up..up + 8).fold(0, |byte, up| byte << 1 | u8::from(marked(x, up))));
        self.out.out.pixels(1, filled as u16, bytes);
        self.op(op::MAKEPIXELARRAY);
        self.op(op::MASKPIXEL);
        self.op(op::RBRACE);
    }

    fn text(&mut self, body: &Body, area: Area, Text { text, font, color }: &Text) {
        let letters = font.letters(self.fonts);
        let height = height_of(letters);
        let lines = lines(text, |text| letters.fitting(text, area.width - 2 * TEXT_EDGE).shown);
        let area = Area { height: 2 * TEXT_EDGE + height * lines.len() as i32, ..area };
        let behind = Fill { gray: if body.behind.is_some() { FULL } else { 0 }, hatches: [false; HATCHES], behind: body.behind.unwrap_or(WHITE), front: BLACK };
        self.filled(area, &behind, true);
        self.frame(area, body.border, None);
        self.translate(spot((TEXT_EDGE, TEXT_EDGE)));
        for (line, y) in lines.iter().zip((0..).step_by(height as usize)) {
            self.words(letters, line, *color, (0, y), height);
        }
    }

    fn graphics(&mut self, body: &Body, area: Area) {
        if body.behind.is_some() {
            self.blank([0, 0, micas(area.width), micas(area.height)], WHITE);
        }
        self.backed(body, area);
    }

    fn backed(&mut self, body: &Body, area: Area) {
        if let Some(behind) = body.behind {
            self.filled(area, &Fill { gray: FULL, hatches: [false; HATCHES], behind, front: BLACK }, false);
        }
        self.frame(area, body.border, None);
    }

    /// Sets one of the two colors that are kept to rows of pixels.
    fn rows(&mut self, rows: [u16; 16], held: i32) {
        const SIDE: i32 = 16;
        const TURN: i32 = -90;
        /// The micas of so many pixels of a hatching.
        const SCALE: (i32, i32) = (4064, 30);
        let place = usize::from(held == GRAY);
        if self.held[place] == Some(rows) {
            self.put(&[held], op::FGET);
        } else {
            for n in [SIDE, SIDE, 1, 1, 1] {
                self.number(n);
            }
            self.out.out.ratio(1, SIDE);
            self.op(op::SCALE);
            self.put(&[TURN], op::ROTATE);
            self.op(op::CONCAT);
            self.put(&[0, 1], op::TRANSLATE);
            self.op(op::CONCAT);
            self.out.out.pixels(1, SIDE as u16, rows.into_iter().flat_map(|row| [row, 0]).flat_map(u16::to_be_bytes));
            self.op(op::MAKEPIXELARRAY);
            self.out.out.ratio(-SCALE.0, SCALE.1);
            self.out.out.ratio(SCALE.0, SCALE.1);
            self.op(op::SCALE2);
            self.put(&[variable::TRANSFORMATION], op::IGET);
            self.op(op::CONCAT);
            self.put(&[1], op::MAKESAMPLEDBLACK);
            self.op(op::DUP);
        }
        self.put(&[variable::COLOR], op::ISET);
        if self.held[place] != Some(rows) {
            self.put(&[held], op::FSET);
            self.held[place] = Some(rows);
        }
    }

    fn gray(&mut self, fill: &Fill) {
        if fill.gray == FULL {
            self.darkness(fill.behind[0]);
            self.op(op::MAKEGRAY);
            self.op(op::DUP);
            self.put(&[variable::COLOR], op::ISET);
            self.put(&[GRAY], op::FSET);
        } else {
            let [even, odd] = GRAYS[usize::from(fill.gray)];
            self.rows(std::array::from_fn(|row| if row % 2 == 0 { even } else { odd }), GRAY);
        }
    }

    fn filled(&mut self, area: Area, fill: &Fill, is_text: bool) {
        if fill.is_clear() && !is_text {
            return;
        }
        let [left, top, right, bottom] = [area.x, area.y, area.x + area.width, area.y + area.height];
        let area = [left.min(right), top.min(bottom), area.width.abs(), area.height.abs()].map(micas);
        if fill.gray != 0 {
            self.gray(fill);
            self.rectangle(area);
        }
        let hatching = hatching(fill);
        if hatching != [0; 16] || is_text {
            self.rows(hatching, HATCHED);
            self.rectangle(area);
        }
    }

    /// The four lines around an area. Those of a rectangle in a frame are cut
    /// where the frame ends.
    fn frame(&mut self, area: Area, pen: Pen, room: Option<Area>) {
        let (left, top) = area.corner();
        let (right, bottom) = (left + area.width, top + area.height);
        if pen.width == 0 || pen.style == Style::None || left == right || top == bottom {
            return;
        }
        let corners = [(left, top), (left, bottom), (right, bottom), (right, top)];
        if pen.style == Style::Double {
            let width = micas(pen.width);
            let [left, right, top, bottom] = [left.min(right), left.max(right), top.min(bottom), top.max(bottom)].map(micas);
            for ends in [
                [(left, top), (left, bottom + width)],
                [(left, bottom), (right + width, bottom)],
                [(right, bottom), (right, top - width)],
                [(right, top), (left - width, top)],
            ] {
                self.double(ends, pen, room);
            }
            return;
        }
        for at in 0..corners.len() {
            self.line([corners[at], corners[(at + 1) % corners.len()]], [Tip::None; 2], pen, room);
        }
    }

    fn pen(&mut self, pen: Pen, width: i32) {
        self.color(pen.color);
        self.set(width, variable::STROKE_WIDTH);
    }

    /// Strokes from one spot to another, in micas.
    fn stroke(&mut self, from: Spot, to: Spot, room: Option<Area>) {
        let to = match room {
            None => to,
            Some(room) => {
                let ends = [from, to].map(|(x, y)| (pixels(x), pixels(y)));
                match cut(ends, room) {
                    None => return,
                    Some(cut) => {
                        if cut != ends {
                            self.move_to(spot(cut[0]));
                        }
                        spot(cut[1])
                    }
                }
            }
        };
        self.put(&[to.0, to.1], op::LINETO);
        self.op(op::MASKSTROKE);
    }

    fn move_to(&mut self, (x, y): Spot) {
        self.put(&[x, y], op::MOVETO);
    }

    fn line(&mut self, ends: [Spot; 2], tips: [Tip; 2], pen: Pen, room: Option<Area>) {
        if pen.width == 0 || pen.style == Style::None {
            return;
        }
        self.color(pen.color);
        if ends[0] == ends[1] {
            return self.point(ends[0], pen.width, pen.color);
        }
        self.set(BUTT, variable::STROKE_END);
        let there = match room {
            None => Some(ends),
            Some(room) => cut(ends, room),
        };
        if let Some(there) = there {
            let there = there.map(spot);
            match pen.style {
                Style::Double => self.double(there, pen, room),
                Style::Dashed | Style::Dotted | Style::DashedAndDotted => self.dashes(there, pen, room),
                Style::Solid | Style::None => {
                    self.set(micas(pen.width.min(WIDEST)), variable::STROKE_WIDTH);
                    self.move_to(there[0]);
                    self.stroke(there[0], there[1], room);
                }
            }
        }
        self.tips(ends, tips, pen);
    }

    fn point(&mut self, at: Spot, width: i32, color: Yes) {
        if width == 0 {
            return;
        }
        self.color(color);
        self.set(micas(width.min(WIDEST)), variable::STROKE_WIDTH);
        self.set(ROUND, variable::STROKE_END);
        self.move_to(spot(at));
        self.stroke(spot(at), spot(at), None);
    }

    fn double(&mut self, [from, to]: [Spot; 2], pen: Pen, room: Option<Area>) {
        let width = micas(pen.width.min(WIDEST));
        self.pen(pen, width);
        let len = distance(from, to);
        let (x, y) = if len == 0 { (0, width) } else { (part(to.0 - from.0, width, len), part(to.1 - from.1, width, len)) };
        for (x, y) in [(y, -x), (-y, x)] {
            let [from, to] = [from, to].map(|at| (at.0 + x, at.1 + y));
            self.move_to(from);
            self.stroke(from, to, room);
        }
    }

    fn dashes(&mut self, [from, to]: [Spot; 2], pen: Pen, room: Option<Area>) {
        /// The lengths of a dash and of what is left out behind it, in widths.
        const DASHED: &[i32] = &[4, 2];
        const DOTTED: &[i32] = &[2, 4];
        const BOTH: &[i32] = &[4, 2, 1, 2];
        let lengths = match pen.style {
            Style::Dotted => DOTTED,
            Style::DashedAndDotted => BOTH,
            _ => DASHED,
        };
        let width = micas(pen.width);
        let len = distance(from, to);
        let whole = lengths.iter().sum::<i32>() * width;
        let first = lengths[0] * width;
        let along = |by: i32| (part(to.0 - from.0, by, len) + from.0, part(to.1 - from.1, by, len) + from.1);
        if len < whole {
            self.set(width, variable::STROKE_WIDTH);
            return self.short([from, to], lengths[1] * width / 2, width, room);
        }
        self.pen(pen, width);
        let rest = (len - first).max(0) % whole;
        let mut rounds = (len - first) / whole;
        let mut at = if whole / 2 < rest {
            rounds += 1;
            first - (whole - rest) / 2
        } else {
            first + rest / 2
        };
        self.move_to(from);
        self.stroke(from, along(at), room);
        let mut last = from;
        let pattern = || lengths.iter().enumerate().map(|(n, len)| (n % 2 == 0, len * width));
        let first = pattern().skip(1).map(|step| (step, false));
        let others = (1..rounds).flat_map(|_| pattern().map(|step| (step, true)));
        for ((is_drawn, by), may_end) in first.chain(others) {
            let there = along(at + by);
            if may_end && distance(from, there) > len {
                return self.stroke(last, to, room);
            }
            if is_drawn {
                self.stroke(last, there, room);
            } else {
                self.move_to(there);
                last = there;
            }
            at += by;
        }
        self.stroke(last, to, room);
    }

    /// A line too short for its dashes has one gap, in its middle.
    fn short(&mut self, [from, to]: [Spot; 2], mut gap: i32, width: i32, room: Option<Area>) {
        /// How often the gap is halved at most.
        const TRIES: usize = 10;
        let len = distance(from, to);
        self.move_to(from);
        if width * 3 > len {
            return self.stroke(from, to, room);
        }
        for _ in 0..TRIES {
            if width * 2 <= (len - gap) / 2 {
                break;
            }
            gap /= 2;
        }
        let along = |by: i32| (part(to.0 - from.0, by, len) + from.0, part(to.1 - from.1, by, len) + from.1);
        self.stroke(from, along((len - gap) / 2), room);
        self.move_to(along(gap));
        self.stroke(along(gap), to, room);
    }

    /// The arrowheads of a line between two spots, in pixels.
    fn tips(&mut self, [from, to]: [Spot; 2], [first, second]: [Tip; 2], pen: Pen) {
        const BACK: i32 = 8;
        const ASIDE: i32 = 2;
        for (tip, from, to) in [(second, from, to), (first, to, from)] {
            let to = match tip {
                Tip::None => continue,
                Tip::End => to,
                Tip::Middle => ((from.0 + to.0) / 2, (from.1 + to.1) / 2),
            };
            let (x, y) = (from.0 - to.0, from.1 - to.1);
            let len = distance(from, to);
            if len == 0 {
                continue;
            }
            self.pen(pen, micas(pen.width));
            for aside in [ASIDE * pen.width, -ASIDE * pen.width] {
                let back = BACK * pen.width;
                self.move_to(spot(to));
                self.stroke(spot(to), spot(((back * x - aside * y) / len + to.0, (aside * x + back * y) / len + to.1)), None);
            }
        }
    }

    fn shape(&mut self, shape: &Shape, room: Area) {
        match *shape {
            Shape::Point { at, width, color } => self.point(at, width, color),
            Shape::Line { ends, tips, pen } => {
                if let Some(ends) = shortened(ends, room) {
                    self.line(ends, tips, pen, None);
                }
            }
            Shape::Curve { spots, pull, tips, pen } => self.curve(spots, pull, tips, pen),
            Shape::Round { middle, across, down, pen, fill, .. } => self.round(middle, (across, down), pen, &fill),
            Shape::Triangle { corners, pen, fill } => self.triangle(corners, pen, &fill, room),
            Shape::Rectangle { area, pen, fill } => {
                if area.width != 0 && area.height != 0 {
                    self.filled(area, &fill, false);
                    self.frame(area, pen, Some(room));
                }
            }
        }
    }

    fn triangle(&mut self, corners: [Spot; 3], pen: Pen, fill: &Fill, room: Area) {
        if !fill.is_clear() {
            self.rows(hatching(fill), HATCHED);
            self.gray(fill);
            let mut order = corners;
            order.sort_by_key(|corner| corner.1);
            if order[1].0 < order[2].0 {
                order.swap(1, 2);
            }
            for (at, corner) in order.into_iter().enumerate() {
                let (x, y) = spot(corner);
                self.put(&[x, y], if at == 0 { op::MOVETO } else { op::LINETO });
            }
            self.put(&[1], op::MAKEOUTLINE);
            self.op(op::DUP);
            self.op(op::MASKFILL);
            self.put(&[HATCHED], op::FGET);
            self.put(&[variable::COLOR], op::ISET);
            self.op(op::MASKFILL);
        }
        for at in 0..corners.len() {
            self.line([corners[at], corners[(at + 1) % corners.len()]], [Tip::None; 2], pen, Some(room));
        }
    }

    /// Sets the scale and the middle of what is drawn next.
    fn around(&mut self, (above, below): (i32, i32), (x, y): Spot) {
        self.out.out.ratio(above, below);
        self.op(op::SCALE);
        self.put(&[x, y], op::TRANSLATE);
        self.op(op::CONCAT);
        self.op(op::CONCATT);
    }

    /// The first of every so many spots.
    fn some(&mut self, spots: &[Spot], first: usize) {
        for &(x, y) in spots.iter().step_by(APART).skip(first) {
            self.put(&[x, y], op::LINETO);
        }
    }

    /// Does this to what is on the stack in each of the four quarters.
    fn quarters(&mut self, lines: usize, operator: u16) {
        self.begin();
        for turn in [Some((1, -1)), Some((-1, 1)), Some((1, -1)), None] {
            if turn.is_some() {
                self.put(&[lines as i32], op::COPY);
            }
            for _ in 0..lines {
                self.op(operator);
            }
            if let Some((x, y)) = turn {
                self.turn(x, y);
            }
        }
        self.end();
    }

    fn round(&mut self, middle: Spot, (across, down): (i32, i32), pen: Pen, fill: &Fill) {
        /// The largest half that is printed without being made smaller first.
        const LARGE: i32 = 1000;
        let (middle, across, down) = (spot(middle), micas(across), micas(down));
        let scale = match across.abs().max(down.abs()) {
            large if large > LARGE => (large, LARGE),
            _ => (1, 1),
        };
        let small = |n: i32| part(n, scale.1, scale.0);
        let spots = quarter(small(across), small(down));
        let Some(&first) = spots.first() else { return };
        self.begin();
        if !fill.is_clear() {
            self.begin();
            self.rows(hatching(fill), HATCHED);
            self.gray(fill);
            self.around(scale, middle);
            self.move_to((0, 0));
            self.some(&spots, 0);
            self.put(&[0, small(down)], op::LINETO);
            self.put(&[1], op::MAKEOUTLINE);
            self.put(&[1], op::COPY);
            self.quarters(1, op::MASKFILL);
            self.put(&[HATCHED], op::FGET);
            self.put(&[variable::COLOR], op::ISET);
            self.quarters(1, op::MASKFILL);
            self.end();
        }
        self.color(pen.color);
        self.around(scale, middle);
        self.set(ROUND, variable::STROKE_END);
        self.set(if pen.style == Style::None { 0 } else { small(micas(pen.width)) }, variable::STROKE_WIDTH);
        let lines = match pen.style.dashes() {
            None => self.pieces(&spots, None),
            Some(dashes) => {
                let steps = broken_quarter(spots.len(), dashes, pen.width, small(micas(1)));
                let (mut count, mut drawn) = (1, 0);
                self.move_to(first);
                for (&(x, y), step) in spots.iter().zip(steps) {
                    match step {
                        None => {}
                        Some(Step::On) => {
                            if drawn % APART == 0 {
                                self.put(&[x, y], op::LINETO);
                            }
                            drawn += 1;
                        }
                        Some(Step::Begins) => {
                            self.move_to((x, y));
                            drawn = 0;
                            count += 1;
                        }
                        Some(Step::Ends) => self.put(&[x, y], op::LINETO),
                    }
                }
                count
            }
        };
        self.put(&[0, small(down)], op::LINETO);
        self.quarters(lines, op::MASKSTROKE);
        self.end();
    }

    fn curve(&mut self, spots: [Spot; 3], pull: u16, tips: [Tip; 2], pen: Pen) {
        /// How large all curves are made at first.
        const LARGE: i32 = 8000;
        let there = spots.map(spot);
        let middle = (there.iter().map(|at| at.0).sum::<i32>() / 3, there.iter().map(|at| at.1).sum::<i32>() / 3);
        let own = there.map(|at| (at.0 - middle.0, at.1 - middle.1));
        let far = |a: Spot, b: Spot| (a.0 - b.0).abs().max((a.1 - b.1).abs());
        let scale = match far(own[1], own[0]) + far(own[2], own[0]) {
            0 => (1, 1),
            size => (size, LARGE),
        };
        let large = |n: i32| part(n, scale.1, scale.0);
        self.begin();
        self.color(pen.color);
        self.around(scale, middle);
        self.set(ROUND, variable::STROKE_END);
        self.set(if pen.style == Style::None { 0 } else { large(micas(pen.width)) }, variable::STROKE_WIDTH);
        let walked = curve(own.map(|at| (large(at.0), large(at.1))), pull);
        match pen.style.dashes() {
            None => {
                self.pieces(&walked, Some(op::MASKSTROKE));
            }
            Some(dashes) => {
                let mut drawn = 0;
                for (&(x, y), step) in walked.iter().zip(broken(walked.len(), dashes, pen.width, large(micas(1)))) {
                    match step {
                        None => {}
                        Some(Step::Begins) => {
                            self.move_to((x, y));
                            drawn = 0;
                        }
                        Some(Step::On) => {
                            if drawn % APART == 0 {
                                self.put(&[x, y], op::LINETO);
                            }
                            drawn += 1;
                        }
                        Some(Step::Ends) => {
                            self.put(&[x, y], op::LINETO);
                            self.op(op::MASKSTROKE);
                        }
                    }
                }
            }
        }
        self.end();
        let tips = tips.map(|tip| if tip == Tip::End { Tip::End } else { Tip::None });
        let toward = pointing(spots, pull);
        self.tips([spots[0], toward], [tips[0], Tip::None], pen);
        self.tips([toward, spots[2]], [Tip::None, tips[1]], pen);
    }

    /// A line through spots, in pieces, and how many. Those of a curve are
    /// stroked, each on its own, the others stay on the stack.
    fn pieces(&mut self, spots: &[Spot], stroke: Option<u16>) -> usize {
        let (mut from, mut count) = (0, 0);
        loop {
            let to = (from + PIECE).min(spots.len() - 1);
            self.move_to(spots[from]);
            count += 1;
            self.some(&spots[from..=to], 1);
            let is_last = from + PIECE >= spots.len();
            if stroke.is_some() || !is_last {
                self.put(&[spots[to].0, spots[to].1], op::LINETO);
            }
            if let Some(stroke) = stroke {
                self.op(stroke);
            }
            if is_last {
                return count;
            }
            from = to;
        }
    }

    /// Pixels in a color, each as large as the screen's.
    fn bitmap(&mut self, width: i32, height: i32, is_black: impl Fn(i32, i32) -> bool, color: Yes) {
        const ROW: i32 = 32;
        self.begin();
        self.color(color);
        self.out.out.ratio(MICAS, PIXELS);
        self.out.out.ratio(MICAS, PIXELS);
        self.op(op::SCALE2);
        self.op(op::CONCATT);
        // Its lines are the picture's columns, from the lowest row up.
        let long = (height + ROW - 1) / ROW * ROW;
        for n in [width, long, 1, 1, 1] {
            self.number(n);
        }
        self.turned(height);
        let bits = (0..width).flat_map(|column| {
            let is_black = &is_black;
            (0..long / 8).map(move |byte| (0..8).fold(0, |bits, bit| {
                let row = height - 1 - (8 * byte + bit);
                bits << 1 | u8::from(row >= 0 && is_black(column, row))
            }))
        });
        let bits: Vec<u8> = bits.collect();
        self.out.out.pixels(1, long as u16, bits.into_iter());
        self.op(op::MAKEPIXELARRAY);
        self.op(op::MASKPIXEL);
        self.end();
    }

    fn turned(&mut self, height: i32) {
        self.out.out.ratio(1, 1);
        self.out.out.ratio(-1, 1);
        self.op(op::SCALE2);
        self.put(&[0, height], op::TRANSLATE);
        self.op(op::CONCAT);
    }

    fn link(&mut self, body: &Body, link: &Link) {
        let letters = link.name.font.letters(self.fonts);
        let words = Words::of(letters, link);
        let area = Area { x: 0, y: 0, width: words.width, height: words.height };
        if body.behind.is_some() {
            self.blank([0, 0, micas(area.width), micas(area.height)], WHITE);
        }
        self.frame(area, body.border, None);
        if link.is_known {
            self.bitmap(area.width, area.height, hatched, link.name.color);
        }
        if let Some(kind) = link.icon {
            self.begin();
            self.translate(spot((words.icon(link.side), LINK_EDGE)));
            let icon = icon(kind);
            self.bitmap(ICON, icon.len() as i32, |column, row| icon[row as usize] << column & 0x8000 != 0, link.name.color);
            self.end();
        }
        let height = height_of(letters) + LINK_EDGE;
        let mut last = (0, 0);
        for (line, at) in words.lines.iter().zip(words.places(link.side)) {
            self.translate(spot((at.0 - last.0, at.1 - last.1)));
            self.words(letters, line, link.name.color, (0, -2 * LINK_EDGE), height);
            last = at;
        }
        self.put(&[0], op::SETFONT);
    }
}

const NEW_LINE: u16 = 0x0D;
/// The pixels a card's icon is wide.
pub(super) const ICON: i32 = 16;

/// The rows of a card's icon.
pub(super) fn icon(kind: Kind) -> &'static [u16] {
    match kind {
        Kind::Linear => &[0, 0, 32640, 16512, 32640, 0, 32766, 16386, 16386, 16386, 32766, 0, 32752, 16400, 32752, 0, 0],
        Kind::Spatial => &[0, 0, 32640, 16512, 16638, 16514, 32642, 514, 514, 514, 15874, 9214, 8200, 8200, 16376, 0, 0],
        Kind::Box => &[0, 0, 2046, 3078, 6158, 12314, 32754, 16418, 16418, 16418, 16418, 16422, 16428, 16440, 32752, 0, 0],
        Kind::Browser => &[0, 0, 124, 68, 68, 196, 32124, 17920, 17408, 17920, 32124, 196, 68, 68, 124, 0, 0],
        Kind::Document => &[0, 2044, 1034, 8169, 4143, 32673, 16573, 23173, 16629, 19733, 16405, 23319, 16404, 19868, 16400, 32752, 0],
        Kind::Search => &[0, 4092, 2052, 2052, 2055, 2055, 2055, 8191, 16379, 32763, 16443, 16446, 16440, 16440, 16432, 32736, 0],
        Kind::Table => &[0, 0, 0, 16122, 8322, 8322, 2, 16122, 8322, 8322, 2, 16122, 8322, 8322, 2, 32766, 0],
    }
}

/// Whether a pixel is black in what covers a link that has been followed.
pub(super) fn hatched(column: i32, row: i32) -> bool {
    const ROWS: [u16; 4] = [0x8888, 0x1111, 0x2222, 0x4444];
    ROWS[(row / 2 % 4) as usize] << (column % 16) & 0x8000 != 0
}

/// The words of a link, and how large it is with them.
pub(super) struct Words {
    pub lines: Vec<Vec<u16>>,
    pub width: i32,
    pub height: i32,
    /// How wide each line is, the first with the icon before it.
    widths: Vec<i32>,
    /// From the icon's edge to the first line, and from the first line to the
    /// second.
    before: i32,
    under: i32,
    line: i32,
}

impl Words {
    pub fn of(letters: Letters, link: &Link) -> Words {
        let lines: Vec<Vec<u16>> = Some(&link.name.text).filter(|name| !name.is_empty()).into_iter().flat_map(|name| name.split(|&code| code == NEW_LINE)).map(<[u16]>::to_vec).collect();
        let line = height_of(letters);
        let icon = link.icon.map_or(0, |kind| icon(kind).len() as i32);
        let before = match link.icon {
            Some(_) if !lines.is_empty() => ICON + LINK_EDGE,
            Some(_) => ICON,
            None => 0,
        };
        let widths: Vec<i32> = lines.iter().enumerate().map(|(at, line)| letters.measure(line).0 + if at == 0 { before } else { 0 }).collect();
        let under = icon.max(line) + LINK_EDGE;
        let height = match lines.len() as i32 {
            0 => icon,
            count => icon.max(line) + (count - 1) * (line + LINK_EDGE),
        };
        Words { width: widths.iter().copied().max().unwrap_or(before) + 2 * LINK_EDGE, height: height + 2 * LINK_EDGE, widths, before, under, line, lines }
    }

    /// Where something so wide begins.
    fn beside(&self, side: Side, width: i32) -> i32 {
        match side {
            Side::Left => LINK_EDGE,
            Side::Middle => (self.width - width - 2 * LINK_EDGE) / 2 + LINK_EDGE,
            Side::Right => self.width - width - LINK_EDGE,
        }
    }

    pub fn icon(&self, side: Side) -> i32 {
        self.beside(side, self.widths.first().copied().unwrap_or(self.before))
    }

    /// Where each line begins.
    pub fn places(&self, side: Side) -> Vec<Spot> {
        self.widths
            .iter()
            .enumerate()
            .map(|(at, &width)| match at as i32 {
                0 => (self.beside(side, width) + self.before, LINK_EDGE),
                at => (self.beside(side, width), LINK_EDGE + self.under + (at - 1) * (self.line + LINK_EDGE)),
            })
            .collect()
    }
}

/// The rows of all of an area's hatchings together.
fn hatching(fill: &Fill) -> [u16; 16] {
    std::array::from_fn(|row| HATCHINGS.iter().zip(fill.hatches).filter(|&(_, is_there)| is_there).fold(0, |all, (rows, _)| all | rows[row]))
}

/// From one line of a font to the next, and how far its letters reach below
/// the baseline.
pub(super) fn height_of(letters: Letters) -> i32 {
    letters.line_height().0.max(1)
}

pub(super) fn below(letters: Letters) -> i32 {
    letters.line_height().1
}

/// A line cut where it leaves an area, or none where it never is in it.
fn cut([from, to]: [Spot; 2], room: Area) -> Option<[Spot; 2]> {
    let (left, top) = room.corner();
    let (right, bottom) = (left + room.width, top + room.height);
    let outside = |(x, y): Spot| [x < left, x > right, y < top, y > bottom];
    let (mut from, mut to) = (from, to);
    for _ in 0..8 {
        let (a, b) = (outside(from), outside(to));
        if a == [false; 4] && b == [false; 4] {
            return Some([from, to]);
        }
        if a.iter().zip(b).any(|(&a, b)| a && b) {
            return None;
        }
        let is_first = a != [false; 4];
        let sides = if is_first { a } else { b };
        let across = |x: i32| (x, (i64::from(to.1 - from.1) * i64::from(x - from.0) / i64::from(to.0 - from.0)) as i32 + from.1);
        let along = |y: i32| ((i64::from(to.0 - from.0) * i64::from(y - from.1) / i64::from(to.1 - from.1)) as i32 + from.0, y);
        let there = match sides {
            [true, ..] if to.0 != from.0 => across(left),
            [_, true, ..] if to.0 != from.0 => across(right),
            [_, _, true, _] if to.1 != from.1 => along(top),
            _ if to.1 != from.1 => along(bottom),
            _ => return None,
        };
        if is_first {
            from = there;
        } else {
            to = there;
        }
    }
    None
}

/// A line whose end is outside of its frame, cut by halving the way to it.
pub(super) fn shortened([from, to]: [Spot; 2], room: Area) -> Option<[Spot; 2]> {
    let is_in = |(x, y): Spot, edge: i32| (edge..room.width - edge).contains(&x) && (edge..room.height - edge).contains(&y);
    let (mut inside, mut outside) = match (is_in(from, 1), is_in(to, 1)) {
        (true, true) => return Some([from, to]),
        (false, false) => return None,
        (true, false) => (from, to),
        (false, true) => (to, from),
    };
    let first = inside;
    let between = |a: Spot, b: Spot| ((a.0 + b.0) / 2, (a.1 + b.1) / 2);
    let near = |a: Spot, b: Spot| (a.0 - b.0).abs() < 2 && (a.1 - b.1).abs() < 2;
    let mut middle = between(inside, outside);
    loop {
        if is_in(middle, 1) {
            inside = middle;
            middle = between(middle, outside);
            if near(middle, inside) {
                break;
            }
        } else {
            if is_in(middle, 0) {
                break;
            }
            outside = middle;
            middle = between(middle, inside);
            if near(outside, middle) {
                break;
            }
        }
    }
    Some([first, middle])
}
