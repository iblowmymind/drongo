//! Documents as Interpress masters, written as GlobalView writes them.
//! Unlike the screen's, all places are in micas, and text is as wide as the
//! printer's own fonts.
mod book;
mod canvas;
mod conic;
mod dashes;
mod down;
mod equation;
pub(super) mod figure;
mod flat;
mod image;
mod imager;
pub(super) mod master;
pub(super) mod plain;
mod press;
mod real;
mod shape;
#[cfg(test)]
mod tests;
mod typeface;
mod x_imager;

pub use book::bound;
pub(super) use master::op;

use super::arabic;
use super::direction::{Direction, Piece};
use super::frame::{Edge, Inside};
use super::image::IMAGE_COLOR;
use super::layout::{shown, Layout, Line, Look, Marked, Paper, Placed, Role};
use super::place::{Block, Holder, Item};
use super::sheets::{sheets, Sheet};
use super::text::{Form, Style, Underline};
use super::stroke::{Area, BLACK, WHITE};
use super::vertical::Orientation;
use super::{Document, Framed, Held, Resources, Result, Size};
pub(super) use press::Ends;
use flat::Flat;
use press::{Correct, Press, Writer};

/// What a master says of itself, and which pages it has.
#[derive(Debug, Clone, Copy)]
pub struct Printing<'a> {
    /// Its name in Xerox's characters.
    pub name: &'a [u8],
    /// Who prints it, with domain and organization, in the same.
    pub sender: &'a [u8],
    pub colors: Colors,
}

/// What the printer has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colors {
    Black,
    All,
}

impl Document {
    /// The whole document as an Interpress master.
    pub fn interpress(&self, resources: &Resources, printing: Printing<'_>) -> Result<Vec<u8>> {
        let writer = match self.text.form {
            Form::Words => Writer::Windows(self.text.edition),
            Form::Star => Writer::Star,
            Form::Short => Writer::ViewPoint,
            Form::Bytes => Writer::X(Flat::default()),
        };
        let mut press = Press::new(writer, printing, self.text.tones().to_vec(), self.text.styles.iter().take(self.text.listed).map(|s| (s.face, s.language)));
        for n in 0..self.pages() {
            let size = self.page_size(n)?;
            let layout = |further: usize| Layout::new(&self.text, resources, (usize::from(self.pages[n].number) + further).to_string(), self.sizes);
            let first = layout(0);
            let (size, sheets) = sheets(&self.zone, &first, self.page(n)?, size)?;
            for (further, sheet) in sheets.into_iter().enumerate() {
                self.print_sheet(&mut press, &layout(further), size, sheet)?;
            }
        }
        Ok(press.finish())
    }

    fn print_sheet(&self, press: &mut Press, layout: &Layout<'_>, size: Size, sheet: Sheet) -> Result<()> {
        press.page(size.width, size.height);
        let mut items = sheet.into_iter().peekable();
        while let Some((item, clip)) = items.next() {
            if clip.is_empty() && !matches!(item, Item::Text(_)) {
                continue;
            }
            match item {
                // A block without any height does not even give a place.
                Item::Text(block) if block.size.height == 0 => {}
                Item::Text(block) if !block.prints => {}
                Item::Text(block) => {
                    press.text(&block, layout)?;
                }
                Item::Begins => press.above(true),
                Item::Ends => press.above(false),
                Item::Background { area, whole, from, border, color } => {
                    let around = items.next_if(|(next, _)| matches!(next, Item::Border(border) if border.inside == Inside::Text && matches!(border.edge, Edge::Frame | Edge::TableFrame)));
                    if area.misses(clip) && press.is_x() {
                        continue;
                    }
                    press.count_from(from);
                    press.apart(|press| {
                        press.background(if press.is_viewpoint() { whole } else { area }, border, clip, color);
                        if let Some((Item::Border(border), clip)) = around.filter(|(_, clip)| !clip.is_empty()) {
                            press.border(&border, clip);
                        }
                    });
                }
                Item::Strips(strips, from) => {
                    press.count_from(from);
                    strips.into_iter().for_each(|strip| press.unlined(strip, clip, WHITE));
                }
                Item::Caption(area) => press.caption(area),
                Item::White(area) => press.whiten(area),
                Item::Border(border) => {
                    press.count_from(match border.edge {
                        Edge::Frame | Edge::Button | Edge::TableFrame => border.whole.corner(),
                        Edge::Table => border.area.corner(),
                        Edge::DottedTable => (border.area.x - 1, border.area.y - 1),
                    });
                    if matches!(border.edge, Edge::Frame | Edge::TableFrame) && !border.area.misses(clip) {
                        press.apart(|press| press.border(&border, clip));
                    } else {
                        press.border(&border, clip);
                    }
                }
                Item::Rule(rule) => {
                    press.count_from(rule.from);
                    press.table_rule(&rule, clip);
                }
                Item::Shape { shape, x, y, .. } => {
                    press.count_from((x, y));
                    press.shape(&shape, (x, y), clip);
                }
                Item::Image(framed) if !framed.prints => {}
                Item::Inserted { name, area, color } => press.inserted(&self.zone.string(name)?, area, color),
                Item::Image(framed) => {
                    if let Some(standing) = self.images.find(framed) {
                        press.image(&standing, framed.color);
                    }
                }
                Item::Illustration { area, drawn } => {
                    let show = &mut |press: &mut Press, held| {
                        // What is not there leaves its place empty.
                        let _ = self.print_held(press, layout, held, area);
                    };
                    if press.is_x() {
                        press.x_illustration(area, &mut |imager| self.illustrations.print(imager, imager.corner(), drawn, show));
                    } else {
                        press.illustration(area, &mut |imager| self.illustrations.print(imager, imager.corner(), drawn, show));
                    }
                }
                Item::Equation(number, corner) => self.print_equation(press, layout, number, corner)?,
                Item::Ground(..) | Item::Corner(..) | Item::Grid(..) | Item::OutOfUse(_) => {}
            }
        }
        press.end_page();
        Ok(())
    }

    /// Prints a text or a picture in an illustration.
    fn print_held(&self, press: &mut Press, layout: &Layout<'_>, held: Held, clip: Area) -> Result<()> {
        match held {
            Held::Text { node, x, y, around } => {
                press.held_text();
                let Some((block, _)) = self.held_text(layout, node, (x, y), clip)? else { return Ok(()) };
                let Area { y, height, .. } = block.area();
                if press.is_xws() && (y < clip.y || y + height > clip.y + clip.height) {
                    return Ok(());
                }
                // Its label tells whether what is under it shows through.
                if self.zone.node(node)?.word(5)? != 0 {
                    press.caption(block.area());
                }
                if around.within(clip) == around {
                    press.text(&block, layout)?;
                } else {
                    for line in layout.block(&block)?.iter().filter(|line| block.x >= clip.x && line.top >= clip.y && line.top <= clip.y + clip.height) {
                        press.line(line, block.x, false);
                    }
                    if !press.draws_apart() && !press.is_x() {
                        press.warn("Text frame extends outside an Illustrator frame and will not print ");
                    }
                }
            }
            Held::Image { node, area } => {
                let Some(node) = self.zone.node(node)?.child()? else { return Ok(()) };
                let node = self.zone.node(node)?;
                press.covered(press.shade_of(node.word(IMAGE_COLOR)?));
                if let Some(standing) = Framed::read(node, area)?.filter(|framed| framed.prints).and_then(|framed| self.images.find(framed)) {
                    press.image(&standing, BLACK);
                }
            }
        }
        Ok(())
    }
}

/// The character that is printed for one of a text.
pub(super) fn printed(code: u16) -> u16 {
    /// A hyphen of another character set, which fonts for printing lack.
    const OTHER_HYPHEN: u16 = 0xEE2D;
    match shown(code) {
        OTHER_HYPHEN => 0x2D,
        code => code,
    }
}

impl Style {
    /// If lines go under it or through it, or a color lies under it, which
    /// begins as lines do.
    fn ruled(&self) -> bool {
        self.underline != Underline::None || self.strikeout || self.highlight.is_some()
    }
}

/// A piece of a line that is not written on from the one before it.
struct Turn<'a> {
    piece: &'a Piece,
    /// The characters of the pieces around it that go in the same direction.
    group: std::ops::Range<usize>,
}

impl Turn<'_> {
    fn at(paper: &Paper, at: usize) -> Option<Turn<'_>> {
        let goes_back = |piece: &Piece| piece.with == Direction::Left || paper.direction == Direction::Left;
        let pieces = paper.pieces.chunk_by(|a, b| a.with == b.with).find(|pieces| pieces.iter().any(|piece| piece.places.contains(&at)))?;
        let group = pieces.first()?.places.start..pieces.last()?.places.end;
        let piece = pieces.iter().find(|piece| piece.places.contains(&at))?;
        goes_back(piece).then_some(Turn { piece, group })
    }
}

impl Press {
    /// Text prints lines until one begins below its block, all but the
    /// headings of pages. Star prints all.
    fn text(&mut self, block: &Block, layout: &Layout<'_>) -> Result<()> {
        let bottom = if !self.is_star() && block.holder != Holder::Page { block.y + block.size.height } else { i32::MAX };
        // ViewPoint lays out a frame's text again, however many lines it had.
        let again = self.is_viewpoint() && !self.is_star() && block.holder == Holder::Frame && !block.fits_width;
        let lines = layout.block(&Block { lines: if again { usize::MAX } else { block.lines }, ..*block })?;
        let fits = |line: &&Line<'_>| match block.orientation {
            Orientation::Across => line.top <= bottom,
            Orientation::Down => line.top > block.x,
        };
        for line in lines.iter().take_while(fits) {
            if line.paper.lost && !self.is_viewpoint() {
                if let Some(width) = line.paper.width {
                    self.measure(width);
                }
                break;
            }
            match block.orientation {
                Orientation::Across => self.line(line, block.x, lines.len() == 1 && block.breaks.is_none()),
                Orientation::Down => self.down(line, block.y),
            }
        }
        Ok(())
    }

    /// `alone` is a line without which its block, which ends here, has none.
    fn line(&mut self, line: &Line<'_>, left: i32, alone: bool) {
        let x = self.micas(left);
        let paper = &line.paper;
        self.evenly();
        self.line_at(x + paper.shift + paper.begin, self.micas(line.baseline));
        let after = line.characters.iter().rposition(|c| matches!(c.role, Role::Tab { .. })).map_or(0, |i| i + 1);
        self.characters(line, 0..after, left);
        if let Some(width) = paper.width {
            self.correct(Correct { width, spaces: paper.spaces }, |press| press.characters(line, after..usize::MAX, left));
        } else {
            self.characters(line, after..usize::MAX, left);
        }
        if self.is_x() {
            if !alone && line.characters.is_empty() && line.paper.looks.first().is_some_and(|look| look.ruled) {
                self.begin_rule();
            }
            self.rule_like(None);
        }
        // The looks of what the line went over behind its last character.
        // They are lost where fitting the line to its width ends.
        let len = line.characters.len();
        for look in line.paper.looks.iter().filter(|look| look.before >= len && (paper.width.is_none() || len == 0)) {
            if look.fresh {
                self.begin_run(false);
            }
            self.look_of(look);
        }
    }

    /// What comes next looks like this.
    fn look_of(&mut self, look: &Look) {
        let (face, raised) = ((look.face, look.language), self.micas(look.raised));
        if self.is_star() {
            self.star_look(face, raised, look.rules);
        } else {
            self.look(face, raised);
        }
    }

    fn characters(&mut self, line: &Line<'_>, part: std::ops::Range<usize>, left: i32) {
        self.rise_again();
        let x = self.micas(left);
        let mut looks = line.paper.looks.iter().filter(|look| part.contains(&look.before) && look.before < line.characters.len()).peekable();
        let end = part.end.min(line.characters.len());
        let mut next = part.start;
        let mut raised: Option<&Look> = None;
        while next < end {
            self.rise_again();
            let first = &line.characters[next];
            // Raised text also begins anew with every character set.
            if let Some(last) = raised.filter(|_| next > part.start && line.characters[next - 1].code >> 8 != first.code >> 8) {
                if !looks.clone().take_while(|look| look.before <= next).any(|look| look.fresh || look.raised != last.raised) {
                    self.begin_run(true);
                    self.look_of(last);
                }
            }
            while let Some(look) = looks.next_if(|look| look.before <= next) {
                if look.fresh {
                    self.begin_run(look.raised != 0);
                }
                self.look_of(look);
                raised = Some(look).filter(|look| look.raised != 0);
            }
            if first.role == Role::Link {
                next += 1;
                continue;
            }
            if first.role == Role::Dot {
                break;
            }
            if let Role::Tab { dots } = first.role {
                self.tint(first.style.ink);
                let end = (x + line.paper.place(first.paper), self.micas(line.baseline));
                if self.has_colors() && first.style.highlight.is_some() {
                    self.highlight_to(first.style.ground, line.height, end);
                }
                let style = if self.is_star() { Style { underline: Underline::None, strikeout: false, ..first.style } } else { first.style };
                self.ruled(&style, |press| {
                    if dots {
                        press.leader(first.from, first.x - left + first.width, x, press.micas(line.baseline));
                    } else {
                        press.ink(first.style.ink);
                    }
                    press.tab(end.0, end.1);
                });
                next += 1;
                continue;
            }
            // Characters that look the same have their lines drawn at once, as
            // far as they are of one character set and on one page of the
            // text's segment.
            let star = self.is_star();
            // Star has a line under text stop where a run of its own begins
            // another character set.
            let changes = |at: usize| at > next && line.characters.get(at).is_some_and(|c| shown(c.code) >> 8 != shown(line.characters[at - 1].code) >> 8);
            let end = looks.clone().find(|look| look.fresh && (look.raised != 0 || !star || look.ruled && changes(look.before))).map_or(end, |look| end.min(look.before));
            let hanging = if line.paper.hangs && !self.is_viewpoint() { line.characters.iter().rposition(|c| c.role != Role::Dot) } else { None };
            let end = hanging.filter(|&at| at > next).map_or(end, |at| end.min(at));
            let turn = Turn::at(&line.paper, next);
            let end = match (&turn, line.paper.pieces.iter().find(|piece| piece.places.end > next)) {
                (Some(turn), _) => turn.piece.places.end,
                (None, Some(piece)) => end.min(piece.places.end),
                (None, None) => end,
            };
            let run = line.characters[next..end].iter().take_while(|c| matches!(c.role, Role::Text | Role::Pad) && c.style == first.style && (star || !first.style.ruled() || shown(c.code) >> 8 == shown(first.code) >> 8));
            // So have a letter with its accents, by itself.
            let marks = |c: &&Placed<'_>| !matches!(c.mark, Marked::None);
            let alone = first.style.ruled() && marks(&first);
            let run = run.take_while(|c| alone || !first.style.ruled() || !marks(c)).take(if alone { 1 } else { usize::MAX });
            let whole = raised.is_none();
            let run = run.take_while(|c| whole || c.code >> 8 == first.code >> 8);
            let unstretched = hanging == Some(next) && line.paper.spaces.is_some();
            let begin = next;
            next += run.clone().count();
            self.tint(first.style.ink);
            if self.has_colors() && first.style.highlight.is_some() {
                let run = run.clone();
                self.highlight(first.style.ground, line.height, |press| run.for_each(|c| press.placed(c)));
            }
            self.ruled(&first.style, |press| {
                if unstretched {
                    press.unstretched();
                }
                match turn {
                    None => run.for_each(|c| press.placed(c)),
                    Some(turn) => press.turned(line, begin..next, &turn),
                }
            });
        }
        for look in looks {
            self.look_of(look);
        }
    }

    /// Characters that the next go to the left of. The place is where they end
    /// before and after.
    fn turned(&mut self, line: &Line<'_>, part: std::ops::Range<usize>, turn: &Turn<'_>) {
        let (characters, paper) = (&line.characters, &line.paper);
        // Among text from left to right the place goes to their right end first.
        let whole = || paper.wide(characters, turn.group.clone());
        if paper.direction == Direction::Right && part.start == turn.group.start {
            self.along(whole(), false);
        }
        // An Arabic vowel sign begins where its letter does.
        let sign = |c: &Placed<'_>| if arabic::is_sign(c.code) { c.glyph.map_or(0, |g| g.mica) } else { 0 };
        let mut begin = part.start;
        for these in characters[part.clone()].chunk_by(|_, next| !arabic::is_sign(next.code)) {
            let back = these.first().map_or(0, sign);
            let wide = paper.wide(characters, begin..begin + these.len()) + back;
            begin += these.len();
            if back != 0 {
                self.along(back, true);
            }
            self.along(-wide, turn.piece.own == Direction::Left);
            match turn.piece.own {
                Direction::Right => these.iter().for_each(|c| self.placed(c)),
                Direction::Left => these.iter().rev().for_each(|c| self.placed(c)),
            }
            self.along(-wide, true);
        }
        if paper.direction == Direction::Right && part.end == turn.group.end {
            self.along(whole(), true);
        }
    }

    /// The dots in a tab from a place in micas to one in points. They stand in
    /// cells of 6 points counted from the block's edge, with a space in the
    /// second half of each.
    fn leader(&mut self, from: i32, to: i32, x: i32, baseline: i32) {
        const CELL: i32 = 6;
        const MICAS: i32 = 212;
        let first = from / MICAS + 2;
        let halves = to.div_euclid(CELL / 2) - 3 - 2 * first;
        if halves > 0 {
            self.place(x + first * MICAS, baseline);
            for half in 0..halves {
                self.character(if half % 2 == 0 { super::layout::POINT } else { super::layout::SPACE });
            }
            self.show();
        }
    }

    /// Puts out what has this style with the lines under and through it.
    fn ruled(&mut self, style: &Style, put: impl FnOnce(&mut Press)) {
        if self.is_x() {
            self.rule_like(Some((style.face, style.underline, style.strikeout)));
            return put(self);
        }
        let ruled = style.ruled();
        if ruled {
            self.begin_rule();
        }
        put(self);
        if ruled {
            self.end_rule(style.face.size, style.underline, style.strikeout);
        }
    }
}
