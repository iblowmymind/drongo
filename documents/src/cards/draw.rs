//! Cards as their windows show them: the bar with the name, and under it all
//! that is on the card. Places are pixels from the corner under the bar.

use super::super::draw::{Paint, Picture};
use super::super::letters::{lines, Letters, Side as At};
use super::super::screen_font::ScreenFonts;
use super::super::stroke::Area;
use super::super::text::{Color, BLACK};
use super::super::{palette, reading, DocumentError, Result, Size};
use super::lists::{Edges, Entry, Mark, Table};
use super::print::{below, hatched, height_of, icon, Words, GRAYS, ICON, LINK_EDGE, TEXT_EDGE};
use super::walk::{self, broken, curve, distance, pointing, quarter, Spot, Style};
use super::{Body, Card, Cards, Content, Fill, Kind, Link, More, Pen, Shape, Text, Tip, Yes, HATCHES};

/// The bar with the name, the line under it included.
const BAR: i32 = 23;
/// Where in it the card's icon is, and the name.
const BAR_ICON: Spot = (5, 1);
const BAR_NAME: Spot = (BAR_ICON.0 + ICON + 3, 2);
/// What is left free beside and under what is on a card.
const EDGE: i32 = 8;
/// The most pixels of a card.
const TALLEST: i32 = 60_000;
const WIDEST: i32 = 20_000;
const MOST: i32 = 32_000_000;
/// The rows of a table and of an outline: what is left free beside the
/// text, and how much higher than its lines they are.
const GAP: i32 = 5;
const LOWER: i32 = 5;
const HEAD_LINE: i32 = 2;
/// A table's button for the values that an item can have.
const BUTTON_ROOM: i32 = 20;
const BUTTON: [u16; 15] = [
    0x3FE0, 0x4010, 0x8008, 0x9FCC, 0x9FCC, 0x800C, 0x9FCC, 0x9FCC, 0x800C, 0x9FCC, 0x9FCC, 0x800C, 0x400C, 0x3FF8, 0x1FF0,
];
/// The marks beside a line of an outline that has others under it, hidden
/// and shown.
const CLOSED: [u16; 16] = [0, 0, 0, 3072, 3840, 4032, 4080, 4088, 4080, 4032, 3840, 3072, 0, 0, 0, 0];
const OPENED: [u16; 16] = [0, 0, 0, 48, 208, 784, 3088, 4112, 3088, 784, 208, 48, 0, 0, 0, 0];
const MARK: i32 = -6;

/// The rows of a line's end by its width.
const BRUSHES: [&[u8]; 6] = [&[0x80], &[0xC0, 0xC0], &[0x40, 0xE0, 0x40], &[0x60, 0xF0, 0xF0, 0x60], &[0x70, 0xF8, 0xF8, 0xF8, 0x70], &[0x30, 0x78, 0xFC, 0xFC, 0x78, 0x30]];

/// The rows of each hatching on the screen.
const HATCHINGS: [[u16; 4]; HATCHES] = [
    [0x4444; 4],
    [0, 0, 0xFFFF, 0],
    [0x8888, 0x4444, 0x2222, 0x1111],
    [0x8888, 0x1111, 0x2222, 0x4444],
    [0, 0x6666, 0x6666, 0],
];

fn shown(yes: Yes) -> Color {
    palette::shown(yes)
}

/// Where the two lines of an arrowhead begin that points from one spot to
/// another, by the width of its line.
fn barbs(from: Spot, to: Spot, width: i32) -> Vec<Spot> {
    if from == to {
        return Vec::new();
    }
    let long = f64::from(if (1..=6).contains(&width) { width + 3 } else { 10 });
    let turned = f64::from(to.1 - from.1).atan2(f64::from(to.0 - from.0));
    let (a, b) = ((long * turned.cos()).round() as i32, (long * turned.sin()).round() as i32);
    vec![(to.0 - a - b, to.1 + a - b), (to.0 - a + b, to.1 - a - b)]
}

/// The pixels of a straight line, with both of its ends.
fn line([from, to]: [Spot; 2]) -> Vec<Spot> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let (across, down) = (dx.abs(), dy.abs());
    let (long, short) = (across.max(down), across.min(down));
    let (mut x, mut y) = from;
    let mut over = 0;
    (0..=long)
        .map(|_| {
            let at = (x, y);
            over += short;
            let step = over >= long && long > 0;
            if step {
                over -= long;
            }
            x += if across >= down || step { dx.signum() } else { 0 };
            y += if down >= across || step { dy.signum() } else { 0 };
            at
        })
        .collect()
}

/// The pixels of a line as thin as it can be, from its lower end up.
fn thin([from, to]: [Spot; 2]) -> Vec<Spot> {
    let [(mut x, mut y), to] = if from.1 < to.1 { [to, from] } else { [from, to] };
    let (dx, dy) = (to.0 - x, to.1 - y);
    let (long, short) = (dx.abs().max(dy.abs()), dx.abs().min(dy.abs()));
    let mut off = 2 * short - long;
    (0..=long)
        .map(|_| {
            let at = (x, y);
            let step = off > 0;
            off += 2 * short - if step { 2 * long } else { 0 };
            x += if dx.abs() >= dy.abs() || step { dx.signum() } else { 0 };
            y += if dy.abs() >= dx.abs() || step { dy.signum() } else { 0 };
            at
        })
        .collect()
}

/// Which pixels of a straight line are drawn.
fn dashes(count: usize, style: Style, width: i32) -> Vec<bool> {
    let Some(usual) = style.dashes().map(|dashes| dashes.map(|end| end * width)) else { return vec![true; count] };
    let left = count as i32 - usual[0];
    let (mut first, mut last, mut rounds) = (0, 0, -1);
    if left > 0 {
        (first, rounds) = (left % usual[3] / 2, left / usual[3]);
        last = left % usual[3] - first;
        if rounds == 0 {
            first = usual[3];
        }
    }
    let of = |round: i32| usual.map(|end| end + if round == 0 { first } else if round == rounds { last } else { 0 });
    let (mut at, mut round, mut now) = (0, 0, of(0));
    (0..count)
        .map(|_| {
            let is_on = at < now[0] || (now[1]..now[2]).contains(&at);
            at += 1;
            if at >= now[3] {
                (at, round) = (0, round + 1);
                now = of(round);
            }
            is_on
        })
        .collect()
}

/// Which pixels of a quarter of an ellipse are drawn. What the dashes are too
/// long or too short together is made up by a pixel in each of the first.
fn quarter_dashes(count: i32, style: Style, width: i32) -> Vec<bool> {
    const TRIES: usize = 5;
    let Some(usual) = style.dashes() else { return vec![true; count as usize] };
    let [mut first, mut second, mut end, mut whole] = usual.map(|end| end * width);
    let mut left = 0;
    for tried in 1..=TRIES {
        let (rounds, rest) = (count / whole, count % whole);
        if rounds == 0 {
            [first, second, end, whole] = [count + 1; 4];
            left = 0;
            break;
        }
        left = if rest > whole / 2 { rest - whole } else { rest };
        if left == 0 || rounds >= left.abs() || tried == TRIES {
            break;
        }
        if whole == end {
            [second, end, whole] = [whole - 1; 3];
        } else {
            [first, second, end, whole] = [first, second, end, whole].map(|end| end + 1);
        }
    }
    let mut next = move || {
        let more = left.signum();
        left -= more;
        [first, second + more, end + more, whole + more]
    };
    let mut now = next();
    // The first dash is shared with the quarter before.
    let half = now[0] / 2;
    now = now.map(|end| end - half);
    let mut at = 0;
    (0..count)
        .map(|_| {
            let is_on = at < now[0] || (now[1]..now[2]).contains(&at);
            at += 1;
            if at >= now[3] {
                (at, now) = (0, next());
            }
            is_on
        })
        .collect()
}

/// A line of text.
struct Written<'a> {
    letters: Letters<'a>,
    text: Vec<u16>,
    /// Where its baseline begins.
    at: Spot,
    color: Yes,
}

impl<'a> Written<'a> {
    /// One in a line that begins this high.
    fn new(letters: Letters<'a>, text: &[u16], (x, top): Spot, color: Yes) -> Written<'a> {
        Written { letters, text: text.to_vec(), at: (x, top + height_of(letters) - below(letters)), color }
    }

    fn moved(self, by: Spot) -> Written<'a> {
        Written { at: (self.at.0 + by.0, self.at.1 + by.1), ..self }
    }

    fn place(&self) -> Area {
        self.letters.at(&self.text, self.at)
    }
}

/// The rows of a table or of an outline.
struct Rows<'a> {
    text: Vec<Written<'a>>,
    /// Pictures 16 pixels wide.
    marks: Vec<(Spot, &'static [u16])>,
    /// The first pixel under each row.
    ends: Vec<i32>,
    width: i32,
}

/// Lines of text under each other, the first as high as `at`.
fn paragraph<'a>(letters: Letters<'a>, text: &[u16], width: i32, at: Spot, color: Yes) -> Vec<Written<'a>> {
    let height = height_of(letters);
    lines(text, |text| letters.fitting(text, width).shown).iter().zip((at.1..).step_by(height as usize)).map(|(line, y)| Written::new(letters, line, (at.0, y), color)).collect()
}

fn table<'a>(fonts: &'a ScreenFonts, table: &Table) -> Rows<'a> {
    let letters = table.font.letters(fonts);
    let height = height_of(letters);
    let mut rows = Rows { text: Vec::new(), marks: Vec::new(), ends: Vec::new(), width: 0 };
    let mut y = 0;
    let titles: Vec<Vec<u16>> = table.columns.iter().map(|column| column.title.clone()).collect();
    let titles = (0, None, &titles, [0; 3]);
    let others = table.rows.iter().map(|row| (ICON, Some(row.kind), &row.cells, row.color));
    for (first, kind, cells, color) in [(GAP, titles.1, titles.2, titles.3)].into_iter().chain(others) {
        let mut x = GAP + first + GAP;
        let mut most = 1;
        rows.marks.extend(kind.map(|kind| ((GAP, y + 1), icon(kind))));
        for (at, (column, cell)) in table.columns.iter().zip(cells).enumerate() {
            if at > 0 || !table.is_named {
                rows.marks.extend(kind.map(|_| ((x, y + 2), &BUTTON[..])));
                x += BUTTON_ROOM + GAP;
            }
            let text = paragraph(letters, cell, column.width, (x, y + 2), color);
            most = most.max(text.len() as i32);
            rows.text.extend(text);
            x += column.width + GAP;
        }
        y += most * height + LOWER;
        rows.ends.push(y);
        rows.width = rows.width.max(x);
    }
    rows
}

fn outline<'a>(fonts: &'a ScreenFonts, entries: &[Entry], width: i32) -> Rows<'a> {
    let mut rows = Rows { text: Vec::new(), marks: Vec::new(), ends: Vec::new(), width };
    let mut y = 0;
    for entry in entries {
        let letters = entry.name.font.letters(fonts);
        let x = ICON * entry.depth;
        match entry.mark {
            Mark::None => {}
            Mark::Open => rows.marks.push(((x + MARK, y), &OPENED)),
            Mark::Closed => rows.marks.push(((x + MARK, y), &CLOSED)),
            Mark::Aside => rows.text.push(Written::new(Letters::new(fonts), &[u16::from(b'*')], (x + MARK, y + 1), [0; 3])),
        }
        let x = x + MARK + ICON + GAP;
        rows.text.push(Written::new(letters, &entry.number, (x, y + 2), entry.name.color));
        let x = x + letters.measure(&entry.number).0 + GAP;
        let text = paragraph(letters, &entry.name.text, width - x, (x, y + 2), entry.name.color);
        y += text.len() as i32 * height_of(letters) + LOWER;
        rows.text.extend(text);
        rows.ends.push(y);
    }
    rows
}

/// What is written in a frame, from its corner on.
fn written<'a>(fonts: &'a ScreenFonts, body: &Body) -> Vec<Written<'a>> {
    match &body.content {
        Content::Text(Text { text, font, color }) => paragraph(font.letters(fonts), text, body.area.width - 2 * TEXT_EDGE, (TEXT_EDGE, TEXT_EDGE), *color),
        Content::Link(link) => {
            let letters = link.name.font.letters(fonts);
            let words = Words::of(letters, link);
            words.lines.iter().zip(words.places(link.side)).map(|(line, at)| Written::new(letters, line, at, link.name.color)).collect()
        }
        Content::Graphics(_) | Content::Raster(_) | Content::Other => Vec::new(),
    }
}

impl Card {
    /// The rows of a table or an outline.
    fn rows<'a>(&self, fonts: &'a ScreenFonts) -> Option<Rows<'a>> {
        match &self.more {
            More::None | More::Edges(_) => None,
            More::Table(own) => Some(table(fonts, own)),
            More::Outline(entries) => Some(outline(fonts, entries, self.paper.width - self.margins[2] - self.margins[3])),
        }
    }

    fn title<'a>(&self, fonts: &'a ScreenFonts) -> Written<'a> {
        Written::new(Letters::new(fonts), &self.name, BAR_NAME, self.color)
    }

    /// Everything that is written on its picture.
    fn written<'a>(&self, fonts: &'a ScreenFonts) -> Vec<Written<'a>> {
        let bodies = self.bodies.iter().flat_map(|body| written(fonts, body).into_iter().map(|line| line.moved(body.area.corner())));
        let rows = self.rows(fonts).map(|rows| rows.text).unwrap_or_default();
        [self.title(fonts)].into_iter().chain(rows.into_iter().chain(bodies).map(|line| line.moved((0, BAR)))).collect()
    }

    fn size(&self, fonts: &ScreenFonts) -> Result<Size> {
        let title = self.title(fonts).place();
        let mut ends = vec![(title.x + title.width, 0)];
        ends.extend(self.bodies.iter().map(|body| (body.area.x + body.area.width, body.area.y + body.area.height)));
        if let More::Edges(Edges { edges, .. }) = &self.more {
            ends.extend(edges.iter().flat_map(|edge| edge.ends.into_iter().chain(edge.turn())));
        }
        ends.extend(self.rows(fonts).map(|rows| (rows.width, rows.ends.last().copied().unwrap_or(0))));
        let width = ends.iter().map(|end| end.0).max().unwrap_or(0) + EDGE;
        let height = ends.iter().map(|end| end.1).max().unwrap_or(0) + EDGE + BAR;
        if width > WIDEST || height > TALLEST || width * height > MOST {
            return Err(DocumentError::TooLarge);
        }
        Ok(Size { width, height })
    }
}

struct Screen<'a> {
    fonts: &'a ScreenFonts,
    picture: Picture,
    /// Where on the picture 0 is.
    origin: Spot,
}

impl Cards {
    /// The size of a card's picture.
    pub fn size(&self, fonts: &ScreenFonts, card: usize) -> Result<Size> {
        self.card(card)?.size(fonts)
    }

    pub fn draw(&self, fonts: &ScreenFonts, card: usize) -> Result<Picture> {
        let card = self.card(card)?;
        let size = card.size(fonts)?;
        let mut screen = Screen { fonts, picture: Picture::new(size), origin: (0, 0) };
        screen.fill(Area { x: 0, y: BAR - 1, width: size.width, height: 1 }, BLACK);
        screen.mark(BAR_ICON, icon(card.kind), BLACK);
        screen.write(&card.title(fonts));
        screen.origin = (0, BAR);
        let is_table = card.kind == Kind::Table;
        if let Some(rows) = card.rows(fonts) {
            for (at, &end) in rows.ends.iter().enumerate() {
                if at == 0 && is_table {
                    screen.fill(Area { x: 0, y: end - HEAD_LINE, width: size.width, height: HEAD_LINE }, BLACK);
                } else {
                    screen.side(Area { x: 0, y: end - 1, width: size.width, height: 1 }, Style::Dotted, BLACK);
                }
            }
            for (at, mark) in rows.marks {
                screen.mark(at, mark, BLACK);
            }
            for line in &rows.text {
                screen.write(line);
            }
        }
        for body in &card.bodies {
            screen.body(body);
        }
        if let More::Edges(edges) = &card.more {
            screen.edges(edges);
        }
        Ok(screen.picture)
    }

    /// The text of a card, where `draw` shows it.
    pub fn text(&self, fonts: &ScreenFonts, card: usize) -> Result<Vec<reading::Line>> {
        let mut left = reading::MOST;
        let lines = self.card(card)?.written(fonts).into_iter().filter_map(|line| line.letters.line(&line.text, line.place(), At::Left));
        Ok(lines.take_while(|line| {
            let fits = line.ends.len() <= left;
            left = left.saturating_sub(line.ends.len());
            fits
        }).collect())
    }
}

impl Screen<'_> {
    fn moved(&self, area: Area) -> Area {
        Area { x: area.x + self.origin.0, y: area.y + self.origin.1, ..area }
    }

    fn fill(&mut self, area: Area, color: Color) {
        self.picture.fill(self.moved(area), color);
    }

    fn set(&mut self, (x, y): Spot, color: Color) {
        self.picture.set(x + self.origin.0, y + self.origin.1, color);
    }

    /// A picture 16 pixels wide.
    fn mark(&mut self, (x, y): Spot, rows: &[u16], color: Color) {
        for (row, bits) in (y..).zip(rows) {
            for column in (0..ICON).filter(|column| bits << column & 0x8000 != 0) {
                self.set((x + column, row), color);
            }
        }
    }

    fn write(&mut self, line: &Written) {
        let color = shown(line.color);
        for (x, baseline, _, glyph) in line.letters.place(&line.text, line.place(), At::Left).glyphs {
            for row in 0..glyph.height {
                for column in glyph.columns().filter(|&column| glyph.black(column, row)) {
                    self.set((x + column, baseline - glyph.ascent + row), color);
                }
            }
        }
    }

    fn body(&mut self, body: &Body) {
        let origin = self.origin;
        self.origin = (origin.0 + body.area.x, origin.1 + body.area.y);
        let area = Area { x: 0, y: 0, ..body.area };
        if let Some(behind) = body.behind {
            self.fill(area, shown(behind));
        }
        match &body.content {
            Content::Text(_) => {
                self.border(area, body.border);
                // The text's own place, which covers the inner lines of a
                // wide double border.
                if let Some(behind) = body.behind.filter(|_| body.border.style == Style::Double) {
                    self.fill(Area { x: TEXT_EDGE, y: TEXT_EDGE, width: area.width - 2 * TEXT_EDGE, height: area.height - 2 * TEXT_EDGE }, shown(behind));
                }
            }
            Content::Graphics(shapes) => {
                let clip = self.picture.shown();
                self.picture.cut(self.moved(area).within(clip));
                for shape in shapes {
                    self.shape(shape);
                }
                self.picture.cut(clip);
                self.border(area, body.border);
            }
            Content::Link(link) => self.link(area, link),
            Content::Raster(raster) => {
                for (row, y) in raster.numbers.chunks(raster.width.max(1)).zip(0..area.height) {
                    for (&number, x) in row.iter().zip(0..area.width) {
                        match &raster.colors {
                            Some(colors) => self.set((x, y), shown(colors[usize::from(number)])),
                            None if number != 0 => self.set((x, y), shown(raster.color)),
                            None => {}
                        }
                    }
                }
                self.border(area, body.border);
            }
            Content::Other => self.border(area, body.border),
        }
        for line in written(self.fonts, body) {
            self.write(&line);
        }
        if let Content::Link(_) = body.content {
            self.border(area, body.border);
        }
        self.origin = origin;
    }

    fn link(&mut self, area: Area, link: &Link) {
        let words = Words::of(link.name.font.letters(self.fonts), link);
        let color = shown(link.name.color);
        let (left, top) = (self.origin.0, self.origin.1 - BAR);
        if link.is_known {
            for y in 0..area.height {
                for x in (0..area.width).filter(|&x| hatched(x + left, y + top)) {
                    self.set((x, y), color);
                }
            }
        }
        if let Some(kind) = link.icon {
            self.mark((words.icon(link.side), LINK_EDGE), icon(kind), color);
        }
    }

    /// One side of a frame, whose dashes begin at its left or upper end.
    fn side(&mut self, area: Area, style: Style, color: Color) {
        // The pixels that are drawn and left out in turn.
        let lengths: &[i32] = match style {
            Style::None => return,
            Style::Solid | Style::Double => return self.fill(area, color),
            Style::Dashed => &[8, 4, 8],
            Style::Dotted => &[2, 2],
            Style::DashedAndDotted => &[7, 2, 3, 2, 8],
        };
        let lies = area.width >= area.height;
        let len = area.width.max(area.height);
        let whole: i32 = lengths.iter().sum();
        for at in 0..len {
            let mut rest = at % whole;
            let place = lengths.iter().position(|&by| {
                rest -= by;
                rest < 0
            });
            if place.is_some_and(|place| place % 2 == 0) {
                self.fill(if lies { Area { x: area.x + at, width: 1, ..area } } else { Area { y: area.y + at, height: 1, ..area } }, color);
            }
        }
    }

    /// The border of a frame, all of it inside.
    fn border(&mut self, area: Area, Pen { width, style, color }: Pen) {
        let color = shown(color);
        let mut around = |area: Area| {
            for side in [
                Area { width, ..area },
                Area { y: area.y + area.height - width, height: width, ..area },
                Area { x: area.x + area.width - width, width, ..area },
                Area { height: width, ..area },
            ] {
                self.side(side, style, color);
            }
        };
        around(area);
        let inner = 2 * width;
        if style == Style::Double && area.width.min(area.height) > 3 * width {
            around(Area { x: area.x + inner, y: area.y + inner, width: area.width - 2 * inner, height: area.height - 2 * inner });
        }
    }

    /// The end of a line this wide at a spot.
    fn brush(&mut self, (x, y): Spot, width: i32, color: Color) {
        let Some(rows) = usize::try_from(width - 1).ok().and_then(|at| BRUSHES.get(at)) else {
            return self.fill(Area { x: x - width / 2, y: y - width / 2, width, height: width }, color);
        };
        for (row, bits) in (0..).zip(*rows) {
            for column in (0..8).filter(|column| bits << column & 0x80 != 0) {
                self.set((x - width / 2 + column, y - width / 2 + row), color);
            }
        }
    }

    fn straight(&mut self, ends: [Spot; 2], pen: Pen) {
        let color = shown(pen.color);
        match pen.style {
            Style::None => {}
            Style::Double => {
                let [from, to] = ends;
                let len = distance(from, to);
                let part = |by: i32| if len == 0 { 0 } else { (f64::from(by) * f64::from(pen.width) / f64::from(len)).round() as i32 };
                let (x, y) = (part(to.1 - from.1), -part(to.0 - from.0));
                for (x, y) in [(x, y), (-x, -y)] {
                    self.straight(ends.map(|at| (at.0 + x, at.1 + y)), Pen { style: Style::Solid, ..pen });
                }
            }
            style => {
                let spots = line(ends);
                let drawn = dashes(spots.len(), style, pen.width);
                for (spot, _) in spots.into_iter().zip(drawn).filter(|&(_, is_on)| is_on) {
                    self.brush(spot, pen.width, color);
                }
            }
        }
    }

    /// An arrowhead of a line from one spot to another.
    fn head(&mut self, from: Spot, to: Spot, tip: Tip, pen: Pen) {
        let to = match tip {
            Tip::None => return,
            Tip::End => to,
            Tip::Middle => ((from.0 + to.0) / 2, (from.1 + to.1) / 2),
        };
        if pen.style != Style::None {
            for back in barbs(from, to, pen.width) {
                self.straight([back, to], Pen { style: Style::Solid, ..pen });
            }
        }
    }

    /// One of a curve, which is walked as the curve is.
    fn curve_head(&mut self, from: Spot, to: Spot, tip: Tip, pen: Pen) {
        if tip == Tip::End && pen.style != Style::None {
            for spot in barbs(from, to, pen.width).into_iter().flat_map(|back| walk::line(to, back)) {
                self.brush(spot, pen.width, shown(pen.color));
            }
        }
    }

    fn shape(&mut self, shape: &Shape) {
        match *shape {
            Shape::Point { at, width, color } => self.brush(at, width, shown(color)),
            Shape::Line { ends, tips, pen } => {
                self.straight(ends, pen);
                self.head(ends[0], ends[1], tips[1], pen);
                self.head(ends[1], ends[0], tips[0], pen);
            }
            Shape::Curve { spots, pull, tips, pen } => {
                if pen.style != Style::None {
                    let walked = curve(spots, pull);
                    let steps = pen.style.dashes().map(|dashes| broken(walked.len(), dashes, pen.width, 1));
                    for (at, &spot) in walked.iter().enumerate() {
                        if steps.as_ref().is_none_or(|steps| steps.get(at).is_some_and(Option::is_some)) {
                            self.brush(spot, pen.width, shown(pen.color));
                        }
                    }
                }
                let toward = pointing(spots, pull);
                self.curve_head(toward, spots[2], tips[1], pen);
                self.curve_head(toward, spots[0], tips[0], pen);
            }
            Shape::Round { middle, shown, pen, fill, .. } => self.round(middle, shown, pen, &fill),
            Shape::Triangle { corners, pen, fill } => self.triangle(corners, pen, &fill),
            Shape::Rectangle { area, pen, fill } => self.rectangle(area, pen, &fill),
        }
    }

    /// Fills a part of a row.
    fn filled(&mut self, area: Area, fill: &Fill) {
        let front = shown(fill.front);
        if fill.gray == 4 {
            self.fill(area, shown(fill.behind));
        }
        let gray = if fill.gray < 4 { GRAYS[usize::from(fill.gray)] } else { [0; 2] };
        let bits = std::array::from_fn(|row| HATCHINGS.iter().zip(fill.hatches).filter(|&(_, is_on)| is_on).fold(gray[row % 2], |bits, (rows, _)| bits | rows[row]));
        if bits != [0; 4] {
            let area = self.moved(area);
            self.picture.paint(area, Paint::Pattern { bits, color: front, ground: None, origin: (0, BAR) });
        }
    }

    fn rectangle(&mut self, area: Area, pen: Pen, fill: &Fill) {
        let area = Area { x: area.x.min(area.x + area.width), y: area.y.min(area.y + area.height), width: area.width.abs() - 1, height: area.height.abs() - 1 };
        let Area { x, y, width, height } = area;
        self.filled(area, fill);
        let color = shown(pen.color);
        let wide = pen.width;
        let mut around = |out: i32| {
            for side in [
                Area { x: x - out, y: y - out, width: width + wide + 2 * (out - wide / 2), height: wide },
                Area { x: x - out, y: y + height + out - 2 * (wide / 2), width: width + wide + 2 * (out - wide / 2), height: wide },
                Area { x: x - out, y: y - out, width: wide, height: height + wide + 2 * (out - wide / 2) },
                Area { x: x + width + out - 2 * (wide / 2), y: y - out, width: wide, height: height + wide + 2 * (out - wide / 2) },
            ] {
                self.fill(side, color);
            }
        };
        match pen.style {
            Style::None => {}
            Style::Solid => around(wide / 2),
            Style::Double => {
                let near = (wide + 1) / 2;
                let far = near + wide;
                let long = |len: i32| len + 3 * wide;
                for (x, y, width, height) in [
                    (x - far, y - far, long(width), wide),
                    (x - far, y + near, long(width), wide),
                    (x - far, y + height + near, long(width), wide),
                    (x - far, y + height - far, long(width), wide),
                    (x - far, y - far, wide, long(height)),
                    (x + width + near, y - far, wide, long(height)),
                    (x + width - far, y - far, wide, long(height)),
                    (x + near, y - far, wide, long(height)),
                ] {
                    self.fill(Area { x, y, width, height }, color);
                }
            }
            _ => {
                let corners = [(x, y), (x + width, y), (x + width, y + height), (x, y + height)];
                for at in 0..corners.len() {
                    self.straight([corners[at], corners[(at + 1) % corners.len()]], pen);
                }
            }
        }
    }

    fn round(&mut self, (x, y): Spot, (across, down): (i32, i32), pen: Pen, fill: &Fill) {
        let spots = quarter(across, down);
        let mut last = None;
        for &(right, row) in &spots {
            if last.replace(row) == Some(row) {
                continue;
            }
            for row in [row, -row].into_iter().take(if row == 0 { 1 } else { 2 }) {
                self.filled(Area { x: x - right, y: y + row, width: 2 * right, height: 1 }, fill);
            }
        }
        if pen.style == Style::None {
            return;
        }
        // The highest and the lowest pixel are left out, and an odd pen is a
        // pixel too high.
        let drawn = quarter_dashes(spots.len() as i32 - 1, pen.style, pen.width);
        for (&(right, row), _) in spots.iter().zip(drawn).filter(|&(_, is_on)| is_on) {
            for (right, row) in [(right, row), (-right, row), (right, -row), (-right, -row)] {
                self.brush((x + right, y + row - pen.width % 2), pen.width, shown(pen.color));
            }
        }
    }

    fn triangle(&mut self, corners: [Spot; 3], pen: Pen, fill: &Fill) {
        /// A part of a pixel.
        const ONE: i64 = 1 << 16;
        let mut order = corners;
        order.sort_by_key(|corner| corner.1);
        let [top, middle, bottom] = order;
        if top.1 != bottom.1 {
            let part = |by: i32, of: i32| i64::from(by / of) * ONE + i64::from(by % of) * (ONE - 1) / i64::from(of);
            // What gets less, or stays, is counted down from the next whole one.
            let less = |by: i32, of: i32| i64::from(of - by % of) * (ONE - 1) / i64::from(of) - i64::from(by / of + 1) * ONE;
            let toward = |by: i32, of: i32| if by > 0 { part(by, of) } else { less(-by, of) };
            let across = (i64::from(middle.1 - top.1) * i64::from(bottom.0 - top.0) / i64::from(bottom.1 - top.1)) as i32 + top.0;
            let (left, wide) = (across.min(middle.0), (across - middle.0).abs());
            let mut rows = |from: i32, count: i32, (x, dx): (i32, i64), (width, dw): (i32, i64)| {
                for row in 0..count {
                    let at = |start: i32, by: i64| ((i64::from(start) * ONE + i64::from(row) * by) >> 16) as i32;
                    self.filled(Area { x: at(x, dx), y: from + row, width: at(width, dw), height: 1 }, fill);
                }
            };
            let (above, under) = (middle.1 - top.1, bottom.1 - middle.1);
            if above != 0 {
                rows(top.1, above, (top.0, toward(left - top.0, above)), (0, part(wide, above)));
            }
            if under != 0 {
                rows(middle.1, under, (left, toward(bottom.0 - left, under)), (wide, less(wide, under)));
            }
        }
        for at in 0..corners.len() {
            self.straight([corners[at], corners[(at + 1) % corners.len()]], pen);
        }
    }

    /// The lines between the links of a browser, which are all a pixel wide.
    fn edges(&mut self, Edges { edges, tip }: &Edges) {
        for edge in edges {
            let [from, to] = edge.ends;
            let turn = edge.turn();
            for ends in turn.map_or(vec![[from, to]], |turn| vec![[from, turn], [turn, to]]) {
                self.edge(ends, edge.pen.style, shown(edge.pen.color));
            }
            let (from, at) = match (tip, turn) {
                (Tip::None, _) => continue,
                (Tip::End, turn) => (turn.unwrap_or(from), to),
                (Tip::Middle, Some(turn)) => (from, turn),
                (Tip::Middle, None) => (from, ((from.0 + to.0) / 2, (from.1 + to.1) / 2)),
            };
            let len = distance(from, at);
            if len == 0 {
                continue;
            }
            let (dx, dy) = (from.0 - at.0, from.1 - at.1);
            for (x, y) in [(8 * dx - 2 * dy, 2 * dx + 8 * dy), (8 * dx + 2 * dy, 8 * dy - 2 * dx)] {
                self.edge([at, (at.0 + x / len, at.1 + y / len)], Style::Solid, shown(edge.pen.color));
            }
        }
    }

    fn edge(&mut self, ends: [Spot; 2], style: Style, color: Color) {
        // The pixels that are drawn and left out in turn.
        let lengths: &[usize] = match style {
            Style::None => return,
            Style::Solid | Style::Double => &[1],
            Style::Dashed => &[4, 4],
            Style::Dotted => &[2, 5],
            Style::DashedAndDotted => &[10, 4, 2, 4],
        };
        let drawn = lengths.iter().enumerate().flat_map(|(at, &len)| std::iter::repeat_n(at % 2 == 0, len)).cycle();
        for (spot, _) in thin(ends).into_iter().zip(drawn).filter(|&(_, is_on)| is_on) {
            self.set(spot, color);
        }
    }
}
