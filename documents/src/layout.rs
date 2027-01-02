//! Breaks a block's text into lines and gives every character its place,
//! as the workstation does: whether a character still fits is decided by
//! its width on paper, where it stands by its width on the screen.
use super::accent::{self, Both, Letter, Places};
use super::arabic;
use super::beside::Edition;
use super::breaks;
use super::direction::{self, Direction, Order, Piece, State};
use super::screen_font::Glyph;
use super::xchar;
use super::vertical::{self, Orientation};
use super::text::{Alignment, Form, Item, Mark, Paragraph, Placement, Style, TabKind, Text, Underline, NEW_LINE, NEW_PARAGRAPH, DEAD_LINK, LINK, PAGE_NUMBER, PARAGRAPH_TAB, TAB};
use super::place::{Block, Break, Holder};
use super::stroke::Area;
use super::{DocumentError, Face, Resources, Result, Size};
use std::collections::{HashMap, HashSet};

pub(super) const SPACE: u16 = 0x20;
const HYPHEN: u16 = 0x2D;
/// Shows, as a hyphen, only at the end of a line.
pub(super) const SOFT_HYPHEN: u16 = 0xEF23;
/// What stands around the contents of a field.
const FIELD_BEGIN: u16 = 0x8E;
const FIELD_END: u16 = 0x8F;
/// Marks that show only with the document's structure.
const MARK: u16 = 0x87;
const FIRST_DIRECTION: u16 = 0xE0FC;
const LAST_DIRECTION: u16 = 0xE0FE;
/// A hyphen no line ends at.
pub(super) const FAST_HYPHEN: u16 = 0xEF22;
pub(super) const POINT: u16 = 0x2E;
/// What the keyboard's hyphen is shown and measured by.
const SHOWN_HYPHEN: u16 = 0x213E;

/// A character at its place.
#[derive(Clone)]
pub(super) struct Placed<'a> {
    pub code: u16,
    /// Its place among the block's characters, unless the line added it.
    at: Option<usize>,
    /// Pixels from the page's left edge to the character's origin.
    pub x: i32,
    pub width: i32,
    /// Micas from the line's left edge to the character's two ends on paper.
    pub from: i32,
    pub paper: i32,
    /// None where the fonts at hand do not have it.
    pub glyph: Option<Glyph<'a>>,
    /// The pixels its font's letters reach above the line.
    pub ascent: i32,
    pub style: Style,
    /// Pixels the character is raised above the line.
    pub raised: i32,
    pub role: Role,
    pub mark: Marked<'a>,
}

/// How accents and letters stand together.
#[derive(Clone)]
pub(super) enum Marked<'a> {
    None,
    /// An accent without a width over a character that is no letter: micas to
    /// where it begins, and from there to the character.
    Over { to: i32, on: i32 },
    /// A letter with accents, moved this far to the right for them.
    Under { moved: Both, accents: Vec<Accent<'a>> },
}

/// An accent on its letter, from where the letter's room begins and the line is.
#[derive(Clone)]
pub(super) struct Accent<'a> {
    pub code: u16,
    pub glyph: Glyph<'a>,
    pub across: Both,
    pub down: Both,
}

/// What a character is to its line.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Text,
    /// A space, which justifying widens.
    Pad,
    /// With dots that lead to its stop, or empty.
    Tab { dots: bool },
    /// One of those dots, after the line's own characters.
    Dot,
    /// A box that stands for a link. Paper has only its room, at the line's end.
    Link,
}

/// A character of a block, still to be placed.
#[derive(Clone, Copy)]
struct Character {
    code: u16,
    style: u16,
    paragraph: u16,
    fresh: bool,
    /// Whether a mark, as of a field or an anchor, stands before it.
    marked: Option<Mark>,
    stands: Stands,
    /// The codes in the text that it stands for, zeros behind the last one.
    typed: [u16; 4],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stands {
    Alone,
    /// An accent over the next character.
    Over,
    /// A letter that took its accents, zeros behind the last one. Of one that
    /// has its accent in it there are none.
    Under([u16; 3]),
}

pub(super) struct Line<'a> {
    pub characters: Vec<Placed<'a>>,
    /// Pixels from the page's top edge to the row under the baseline.
    pub baseline: i32,
    /// The rows the line has to itself; what is higher or lower is cut off.
    pub rows: std::ops::Range<i32>,
    /// The columns of the strip of memory the workstation paints it in.
    pub strip: std::ops::Range<i32>,
    /// How high the line is where nothing is cut off.
    pub height: i32,
    /// Where it begins with the space before its paragraph.
    pub top: i32,
    pub paper: Paper,
    pub form: Form,
    pub edition: Edition,
    /// Of a line that runs down the places of its characters count down the
    /// page, its rows are columns, and its top is its right edge.
    pub orientation: Orientation,
}

/// A line as it is printed.
#[derive(Clone, Default)]
pub(super) struct Paper {
    /// Micas from the block's left edge to where the line begins.
    pub begin: i32,
    /// How far the paragraph moves it from there.
    pub shift: i32,
    /// Micas the line is wide, if the printer is to fit it.
    pub width: Option<i32>,
    /// Micas from the block's left edge to where its lines end.
    pub limit: i32,
    /// How much wider than usual its spaces are, as a ratio.
    pub spaces: Option<(i32, i32)>,
    /// Whether the last character is a space that keeps its width: the last
    /// of those that stay at the end of a full line.
    pub hangs: bool,
    /// Whether it would begin behind the right margin. GVWin then prints
    /// nothing more of the block.
    pub lost: bool,
    /// The direction of its paragraph. From right to left the line begins at
    /// its right end.
    pub direction: Direction,
    /// The pieces of a line with text from right to left, by their places among
    /// its characters.
    pub pieces: Vec<Piece>,
    /// The looks of the characters the line went over, also of those that do
    /// not show.
    pub looks: Vec<Look>,
}

impl Paper {
    /// Micas from the block's left edge to a place on the line before the
    /// paragraph moved it.
    pub fn place(&self, mica: i32) -> i32 {
        self.shift + match self.direction {
            Direction::Right => mica,
            Direction::Left => 2 * self.begin - mica,
        }
    }

    /// How wide some of the line's characters are.
    pub fn wide(&self, characters: &[Placed<'_>], some: std::ops::Range<usize>) -> i32 {
        // Only what is behind the last tab is spread.
        let spread = self.spaces.filter(|_| !characters[some.start..].iter().any(|c| matches!(c.role, Role::Tab { .. })));
        let wide = |c: &Placed<'_>| match spread {
            Some((above, below)) if c.stretches() && below > 0 => (i64::from(c.paper - c.from) * i64::from(above) / i64::from(below)) as i32,
            _ => c.paper - c.from,
        };
        characters[some].iter().map(wide).sum()
    }
}

impl Placed<'_> {
    /// Whether a full line is spread at it, but on Star's paper.
    fn stretches(&self) -> bool {
        self.role == Role::Pad || self.role == Role::Text && spread(self.code)
    }
}

/// The look of a character that a line went over.
#[derive(Clone, Copy)]
pub(super) struct Look {
    /// How many of the line's characters come before it.
    pub before: usize,
    pub face: Face,
    /// Pixels it is raised above the line.
    pub raised: i32,
    /// If a page of the text's segment begins with it, on Star any run.
    pub fresh: bool,
    /// If lines go under it or through it.
    pub ruled: bool,
    /// Whether one goes under it and one through it, which Star has with the font.
    pub rules: [bool; 2],
    pub language: u16,
}

/// How a line came to its end.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    /// Full.
    Full,
    /// By a new line or a new paragraph.
    Ended,
    /// By the end of the block.
    Open,
}

pub(super) struct Layout<'a> {
    pub text: &'a Text,
    resources: &'a Resources,
    /// What stands for the page number character.
    number: String,
    sizes: Sizes,
}

/// How large the blocks are that are as large as their text.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Sizes {
    AsStored,
    /// ViewPoint 2 measures the texts of a document of ViewPoint 1.
    MeasuredAgain,
}

/// Where a line can be broken.
#[derive(Clone, Copy)]
struct Fold {
    /// The characters it then has.
    count: usize,
    /// Where the next line begins in the text.
    next: usize,
    /// The look of the hyphen that is put at the end.
    hyphen: Option<Style>,
}

/// Points from the block's left edge to the edges of its text.
/// A block's lines, and the height they take.
struct Laid<'a> {
    lines: Vec<Line<'a>>,
    height: i32,
}

impl Laid<'_> {
    /// Whether the block had one more line, with nothing to show in it, as of
    /// anchors alone.
    fn ends_unseen(&self, block: &Block) -> bool {
        self.lines.iter().filter(|line| line.height > 0).count() + 1 == block.lines
    }
}

#[derive(Clone, Copy)]
struct Limits {
    column: i32,
    right: i32,
    orientation: Orientation,
}

impl Block {
    pub fn area(&self) -> Area {
        Area { x: self.x, y: self.y, width: self.size.width, height: self.size.height }
    }

    /// The block as one that runs across a page turned to the left.
    fn turned(&self) -> Block {
        Block { x: self.y, y: -(self.x + self.size.width), size: Size { width: self.size.height, height: self.size.width }, ..*self }
    }

    fn limits(&self, paragraph: &Paragraph) -> Limits {
        Limits { column: self.left, right: self.size.width - paragraph.right - self.right, orientation: self.orientation }
    }
}

/// Micas and pixels from the left limit.
#[derive(Clone, Copy, Default)]
struct Along {
    mica: i32,
    pixel: i32,
}

/// How wide the box is that stands for a character no font has, on the screen
/// and on paper, where it has 35 micas for each point.
pub(super) fn missing(style: &Style) -> [i32; 2] {
    let width = i32::from(style.face.size) / 2 + 2;
    [width, 35 * width]
}

/// How high the black boxes are that stand for a font that is missing.
pub(super) fn missing_ascent(size: i32) -> i32 {
    size - size / 4
}

/// Whether a full line is spread at a character as it is at a
/// space: one of the sets that Japanese is written in.
fn spread(code: u16) -> bool {
    match (code >> 8, code & 0xFF) {
        (0x21, code) => matches!(code, 33..=60 | 86..=89),
        (0x24 | 0x25 | 0x74 | 0x30..=0xDF, code) => code < 0xFF,
        (0xE3, code) => code == 0xA1,
        _ => vertical::spread(code),
    }
}

/// How wide the box of a link is.
pub(super) const LINK_WIDTH: i32 = 16;

/// The keyboard's hyphen and dollar are shown by other characters, and so is
/// the hyphen no line ends at.
pub(super) fn shown(code: u16) -> u16 {
    match code {
        HYPHEN | FAST_HYPHEN => SHOWN_HYPHEN,
        0x24 => 0xA4,
        other => other,
    }
}

/// The characters a word is made of.
fn letter(code: u16) -> bool {
    matches!(code, 0x41..=0x5A | 0x61..=0x7A | 0xC0..=0xFF | 0xF121..=0xF1FE)
}

impl<'a> Layout<'a> {
    pub fn new(text: &'a Text, resources: &'a Resources, number: String, sizes: Sizes) -> Layout<'a> {
        Layout { text, resources, number, sizes }
    }

    pub fn fonts(&self) -> &'a super::screen_font::ScreenFonts {
        &self.resources.fonts
    }

    /// The lines of a block that the screen shows: those before the first that
    /// would begin behind the right margin. Paper has them all.
    pub fn shown(&self, block: &Block) -> Result<Vec<Line<'a>>> {
        let mut lines = self.block(block)?;
        lines.truncate(lines.iter().take_while(|line| !line.paper.lost).count());
        Ok(lines)
    }

    pub fn block(&self, block: &Block) -> Result<Vec<Line<'a>>> {
        let mut lines = self.lay(block)?.lines;
        // A line of marks alone has a place on paper.
        let own = self.text.block(block.at);
        let marks = lines.is_empty() && matches!(own, [Item::Mark(..), ..]);
        if let Some(Item::Character { paragraph, .. }) = self.text.last_before(block.at).filter(|_| marks) {
            let paragraph = self.text.paragraphs.get(usize::from(*paragraph)).ok_or(DocumentError::Damaged("a paragraph style"))?;
            let hung = if block.hung { self.hung(block, &self.characters(self.text.last_paragraph(block.at), block.holder, block.orientation))? } else { None };
            let mut line = self.empty(block, paragraph, block.y + block.top, hung, if own.len() == 1 { End::Full } else { End::Ended });
            line.paper.looks = self.marks(own);
            lines.push(line);
        }
        Ok(lines)
    }

    /// As wide as the block, in whole words.
    fn strip(block: &Block) -> std::ops::Range<i32> {
        block.x..block.x + (block.size.width + 15) / 16 * 16
    }

    fn lay(&self, block: &Block) -> Result<Laid<'a>> {
        match block.orientation {
            Orientation::Across => self.laid(block),
            Orientation::Down => {
                let mut laid = self.laid(&block.turned())?;
                for line in &mut laid.lines {
                    line.rows = -line.rows.end..-line.rows.start;
                    line.top = -line.top;
                    line.baseline = -line.baseline;
                }
                Ok(laid)
            }
        }
    }

    fn laid(&self, block: &Block) -> Result<Laid<'a>> {
        let text = self.characters(self.text.block(block.at), block.holder, block.orientation);
        let mut lines = Vec::new();
        let before = self.characters(self.text.before(block.at), block.holder, block.orientation);
        // The new line that ended the last line of the block before.
        let skipped = !before.is_empty() && text.first().is_some_and(|c| c.code == NEW_LINE);
        let mut at = usize::from(skipped);
        let mut y = block.y + block.top;
        let mut hung = if block.hung { self.hung(block, &before)? } else { None };
        // It leaves an empty line if its paragraph ends with it.
        if at == 1 && text.get(1).is_some_and(|c| c.code == NEW_PARAGRAPH) {
            let paragraph = self.paragraph(&text[0])?;
            lines.push(self.empty(block, paragraph, y, hung, End::Ended));
            y += paragraph.line_height + paragraph.after;
            hung = None;
        }
        if let Some(&Item::Character { paragraph, .. }) = self.text.left_over(block.at) {
            let paragraph = self.text.paragraphs.get(usize::from(paragraph)).ok_or(DocumentError::Damaged("a paragraph style"))?;
            lines.push(self.empty(block, paragraph, y, None, End::Ended));
            y += paragraph.line_height + paragraph.after;
        }
        let codes: Vec<u16> = text.iter().map(|c| c.code).collect();
        let mut state = State::new(text.get(at).map(|c| self.paragraph(c)).transpose()?.map_or(Direction::Right, |paragraph| paragraph.direction));
        while at < text.len() && lines.len() < block.lines {
            let paragraph = self.paragraph(&text[at])?;
            let first = text[at].code == NEW_PARAGRAPH;
            let limits = block.limits(paragraph);
            let start = self.micas(limits.column + paragraph.left).max(hung.map_or(0, |h| h.mica));
            let (mut line, next, mut end) = self.line(&text, at, paragraph, limits, &mut hung)?;
            let bare = first && next == at + 1;
            let lost = line.is_empty() && end == End::Full;
            // A block counts one line more than its text fills when only an
            // anchor is left for its last line, after a space.
            let anchors_follow = !matches!(self.text.form, Form::Star) && lines.len() + 2 == block.lines && self.text.ends_with_anchor(block.at) && text.last().is_some_and(|c| c.code == SPACE);
            let runs_on = block.flows && next == text.len() && (anchors_follow || self.text.runs_on(block.at));
            if runs_on {
                // The next block's first character can be the new line that ends this one.
                end = if self.text.after(block.at) == Some(NEW_LINE) || text.last().is_some_and(|c| c.code == NEW_LINE) || self.text.form.is_viewpoint() && block.breaks.is_some() || bare && !self.text.form.is_viewpoint() { End::Ended } else { End::Full };
                // On Star the text of a frame between them is what comes next.
                if !(matches!(self.text.form, Form::Star) && self.text.ends_with_anchor(block.at)) {
                    self.hyphened(&mut line, text.last(), self.text.after(block.at));
                }
                // Spaces on both sides of an anchor are not at the line's end.
                let parted = self.text.ends_with_anchor(block.at) && self.text.after(block.at) == Some(SPACE);
                if end == End::Full && !parted && !self.text.form.is_viewpoint() {
                    line = Self::trimmed(line, 2);
                }
            }
            // Star keeps the spaces of the last line if it has only one or two
            // characters, or no more than one without them. Marks count too, and so
            // does the new line before it.
            let spaces = text[at..next].iter().rev().take(2).take_while(|c| c.code == SPACE).count();
            let count = usize::from(at > 0 && text[at - 1].code == NEW_LINE) + text[at..next].iter().map(|c| 1 + usize::from(c.marked.is_some())).sum::<usize>();
            let few = matches!(self.text.form, Form::Star) && (count <= 2 || count - spaces <= 1);
            if self.text.form.is_viewpoint() && !few && next == text.len() && text[next - 1].code != NEW_LINE && matches!(self.text.block(block.at), [.., Item::Character { .. }]) {
                line = Self::trimmed(line, self.passed(&text, next));
            }
            if text.get(next).is_some_and(|c| c.code == NEW_PARAGRAPH) {
                hung = None;
            }
            // On Star a line that only its last spaces fill is full, even if
            // nothing else of its paragraph is left.
            let filled = matches!(self.text.form, Form::Star) && end == End::Full && next < text.len();
            let last = !runs_on && !filled && text.get(next).is_none_or(|c| c.code == NEW_PARAGRAPH);
            let end = if last { End::Ended } else { end };
            // Only what comes after the block tells that its paragraph has ended.
            let ends = last && next == text.len() || runs_on && self.text.after(block.at) == Some(NEW_LINE);
            // An anchor behind a tab ends the line as well.
            let anchored = matches!(text[next - 1].code, TAB | PARAGRAPH_TAB) && matches!(self.text.block(block.at), [.., Item::Mark(Mark::Anchor | Mark::Bare, _)]);
            let open = ends && (block.breaks.is_none() || block.breaks == Some(Break::Moved) && !bare) && text[next - 1].code != NEW_LINE && !anchored;
            // A new line at the end of a paragraph leaves an empty one, which
            // has the new line's look.
            let leaves = last && next.checked_sub(1).is_some_and(|i| text[i].code == NEW_LINE);
            let shown = if leaves { next - 1 } else { next };
            // A new line begins the line it makes. Only on Star that is so
            // at the end of the block, too.
            let star = matches!(self.text.form, Form::Star);
            let is_new_line = |at: usize| usize::from(text[at].code == NEW_LINE);
            let from = at - at.checked_sub(1).map_or(0, is_new_line);
            let to = if star || leaves || next < text.len() { next - is_new_line(next - 1) } else { next };
            let went = if lost && star { from..from } else { from..to };
            let mut paper = Paper { looks: self.looks(&line, &text, went), ..self.printed(&line, start, paragraph, limits.right, if open { End::Open } else { end }) };
            // A full line without spaces is as wide as its room, in GlobalView
            // only if it ends inside a word or could have.
            if let (true, true, End::Full, Some(width), None, Some(last)) = (self.text.form.is_viewpoint() || paragraph.hyphenated || text[next - 1].code != SPACE, paragraph.justified, end, paper.width.as_mut(), paper.spaces, line.last()) {
                *width += (self.micas(limits.right) - last.paper).max(0);
            }
            // A word between a tab and the line's end is as wide as its room.
            let tabbed = line.iter().any(|c| matches!(c.role, Role::Tab { .. }));
            if let (End::Full, Some(width), None, SPACE, Some(last @ Placed { role: Role::Text, .. })) = (end, paper.width.as_mut().filter(|_| tabbed), paper.spaces, text[next - 1].code, line.last()) {
                *width += (self.micas(limits.right) - last.paper).max(0);
            }
            self.align(&mut line, paragraph, limits.right, end);
            let dots = self.dots(&line);
            if first {
                state = State::new(paragraph.direction);
            }
            // A line that runs down has its text as it was typed.
            let order = match block.orientation {
                Orientation::Across => direction::order(&codes, at..next, line.last().and_then(|c| c.at).map_or(next, |last| last + 1), paragraph.direction, state),
                Orientation::Down => None,
            };
            if let Some(order) = order {
                Self::arrange(&mut line, &order, paragraph.alignment);
                state = order.state;
                // What the line added goes with the character before it.
                let begin = |at: usize| line.iter().position(|c| c.at.is_some_and(|c| c >= at)).unwrap_or(line.len());
                paper.pieces = order.pieces.into_iter().map(|piece| Piece { places: begin(piece.places.start)..begin(piece.places.end), ..piece }).collect();
            }
            line.extend(dots);
            let top = y;
            if first {
                y += paragraph.before;
            }
            let height = paragraph.line_height;
            let characters = line.into_iter().map(|c| Placed { x: c.x + block.x, ..c }).collect();
            lines.push(Line { characters, baseline: y + height - height / 4, rows: y..(y + height).min(block.y + block.size.height), strip: Self::strip(block), height, top, paper, form: self.text.form, edition: self.text.edition, orientation: block.orientation });
            y += height;
            if leaves {
                let open = block.breaks.is_none() && next == text.len();
                let mut empty = self.empty(block, paragraph, y, hung, if open { End::Open } else { End::Ended });
                empty.paper.looks = self.looks(&[], &text, shown..next);
                lines.push(empty);
                y += height;
            }
            // There is none after an empty line with a bare anchor.
            let bare = leaves && text.get(next).is_some_and(|c| c.marked == Some(Mark::Bare));
            if last && !bare {
                y += paragraph.after;
            }
            at = next;
        }
        // ViewPoint puts out the line between the new lines of two blocks.
        if let (true, true, Some(NEW_LINE), Some(last @ Character { code: NEW_LINE, .. })) = (self.text.form.is_viewpoint() && block.breaks.is_none(), lines.len() + 1 == block.lines, self.text.after(block.at), text.last()) {
            let mut empty = self.empty(block, self.paragraph(last)?, y, hung, End::Full);
            if matches!(self.text.form, Form::Star) {
                empty.paper.looks = self.looks(&[], std::slice::from_ref(last), 0..1);
            }
            lines.push(empty);
        }
        // On Star an anchor behind a full line has one, too.
        if let (Form::Star, true, true, Some(last)) = (self.text.form, lines.len() + 1 == block.lines, self.text.ends_with_anchor(block.at), text.last()) {
            lines.push(self.empty(block, self.paragraph(last)?, y, hung, End::Ended));
        }
        // Two anchors that ask for a new page have a line of their own, and so
        // has one whose frame is on the next page.
        let least = match block.breaks {
            None => usize::MAX,
            Some(Break::Asked) => 2,
            Some(Break::Moved) => 1,
        };
        if let (true, Some(last)) = (lines.len() + 1 == block.lines && self.text.anchors(block.at).len() >= least, text.last()) {
            lines.push(self.empty(block, self.paragraph(last)?, y, hung, End::Full));
        }
        let height = y - block.y - block.top;
        if let Some(line) = lines.first_mut() {
            line.paper.looks.splice(0..0, self.marks(self.text.block(block.at)));
        }
        // Its look goes out on paper too.
        if let Some(passed) = text.first().filter(|_| skipped) {
            let looks = self.looks(&[], std::slice::from_ref(passed), 0..1);
            match lines.first_mut() {
                Some(line) => line.paper.looks.splice(0..0, looks).for_each(drop),
                None => lines.push(Line { characters: Vec::new(), baseline: y, rows: y..y, strip: 0..0, height: 0, top: y, paper: Paper { looks, ..Paper::default() }, form: self.text.form, edition: self.text.edition, orientation: block.orientation }),
            }
        }
        Ok(Laid { lines, height })
    }

    /// A line with nothing in it.
    fn empty(&self, block: &Block, paragraph: &Paragraph, y: i32, hung: Option<Along>, end: End) -> Line<'a> {
        let limits = block.limits(paragraph);
        let start = self.micas(limits.column + paragraph.left).max(hung.map_or(0, |h| h.mica));
        let height = paragraph.line_height;
        Line { characters: Vec::new(), baseline: y + height - height / 4, rows: y..y, strip: 0..0, height, top: y, paper: self.printed(&[], start, paragraph, limits.right, end), form: self.text.form, edition: self.text.edition, orientation: block.orientation }
    }

    fn look(&self, style: &Style, before: usize, fresh: bool) -> Look {
        let (face, raised) = self.placed(style);
        Look { before, face, raised, fresh, ruled: style.underline != Underline::None || style.strikeout, rules: [style.underline != Underline::None, style.strikeout], language: style.language }
    }

    /// The looks of the marks that a block begins with. Star passes them over.
    fn marks(&self, block: &[Item]) -> Vec<Look> {
        if matches!(self.text.form, Form::Star) {
            return Vec::new();
        }
        let styles = block.iter().map_while(|item| if let Item::Mark(_, style) = item { Some(*style) } else { None });
        styles.flatten().filter_map(|style| Some(self.look(self.text.styles.get(usize::from(style))?, 0, false))).collect()
    }

    /// The looks of the characters a line goes over. Spaces behind its last
    /// character are left out: they are not printed.
    fn looks(&self, line: &[Placed<'a>], text: &[Character], passed: std::ops::Range<usize>) -> Vec<Look> {
        let mut before = 0;
        // Star steps over what begins a paragraph, and over links.
        let star = matches!(self.text.form, Form::Star);
        passed.filter(|&at| !(star && matches!(text[at].code, NEW_PARAGRAPH | LINK | DEAD_LINK))).filter_map(|at| {
            before += line[before..].iter().take_while(|c| c.at.is_none_or(|own| own < at)).count();
            if before == line.len() && (before > 0 || self.text.form.is_viewpoint()) && text[at].code == SPACE {
                return None;
            }
            self.text.styles.get(usize::from(text[at].style)).map(|style| self.look(style, before, text[at].fresh))
        }).collect()
    }

    /// A line as it is printed, from how it was laid out before `align`.
    /// Its text can begin at `start`.
    fn printed(&self, line: &[Placed<'a>], start: i32, paragraph: &Paragraph, right: i32, end: End) -> Paper {
        let first = line.first().map_or(start, |c| c.from);
        let last = line.last().map_or(start, |c| c.paper);
        let begin = line.iter().rposition(|c| matches!(c.role, Role::Tab { .. })).map_or(0, |i| i + 1);
        let extra = self.micas(right) - last;
        let after = line.get(begin).map_or(last, |c| c.from);
        // Star puts a line to its right or middle whole, and corrects every
        // line of a justified paragraph, its last too.
        let star = matches!(self.text.form, Form::Star);
        let stretches = |c: &Placed<'_>| c.role == Role::Pad || !star && c.stretches();
        let hangs = end == End::Full && line.len() > begin && line.last().is_some_and(stretches);
        let stretched = line.len() - usize::from(hangs);
        let spaces: i32 = line[begin..stretched].iter().filter(|c| stretches(c)).map(|c| c.paper - c.from).sum();
        let spread = paragraph.justified && end == End::Full && spaces > 0;
        let wide = last - after + if spread { extra } else { extra.min(0) };
        let lost = first > self.micas(right);
        let backward = paragraph.direction == Direction::Left;
        let short = i32::from(!star && !backward);
        let shift = match paragraph.alignment {
            _ if spread || star && paragraph.justified && end == End::Full => 0,
            Alignment::Left => 0,
            Alignment::Center => (extra.max(0) / 2 - short).max(0),
            Alignment::Right => (extra - short).max(0),
        };
        let fitted = if star { paragraph.justified } else { backward && !line.is_empty() || paragraph.justified && (end != End::Ended || extra < 0 && !self.text.form.is_viewpoint()) || paragraph.alignment == Alignment::Right };
        Paper {
            begin: first,
            shift: shift + if backward { after - first + wide - i32::from(spread) } else { 0 },
            // The width of a lost one is counted in 16 bits.
            width: fitted.then_some(match lost {
                true => wide & 0xFFFF,
                false if backward && !line.is_empty() => 1 - wide,
                false => wide,
            }),
            limit: self.micas(right),
            spaces: spread.then_some((spaces + extra, spaces)),
            hangs,
            lost,
            direction: paragraph.direction,
            pieces: Vec::new(),
            looks: Vec::new(),
        }
    }

    /// Puts a line's characters in the order they are shown in.
    fn arrange(line: &mut [Placed<'a>], order: &Order, alignment: Alignment) {
        let Some(mut x) = line.first().map(|c| c.x) else { return };
        let rank: HashMap<usize, usize> = order.shown.iter().enumerate().map(|(rank, &at)| (at, rank)).collect();
        let mut places: Vec<usize> = (0..line.len()).collect();
        // What the line added goes with the character before it.
        places.sort_by_key(|&i| line[..=i].iter().rev().find_map(|c| rank.get(&c.at?)));
        // At the left margin GVWin leaves a pixel free before text that turns back.
        let turned = if alignment == Alignment::Left { &order.shown[..order.turned] } else { &[] };
        for &i in &places {
            line[i].x = x + i32::from(line[i].at.is_some_and(|at| turned.contains(&at)));
            x += line[i].width;
        }
    }

    /// The dots in a line's tabs. They stand in cells counted from the
    /// block's edge, and leave one empty next to the text on both sides.
    fn dots(&self, line: &[Placed<'a>]) -> Vec<Placed<'a>> {
        const CELL: i32 = 6;
        let mut dots = Vec::new();
        for tab in line.iter().filter(|c| c.role == Role::Tab { dots: true }) {
            let (glyph, raised) = self.glyph(&tab.style, POINT);
            let style = Style { highlight: None, underline: Underline::None, strikeout: false, ..tab.style };
            let end = tab.x + tab.width;
            let first = (tab.x.div_euclid(CELL) + 2) * CELL;
            let last = (end.div_euclid(CELL) - 1) * CELL;
            dots.extend((first..last).step_by(CELL as usize).map(|x| Placed { code: POINT, at: None, x, width: CELL, from: self.micas(x), paper: self.micas(x + CELL), glyph, ascent: self.ascent(&style), style, raised, role: Role::Dot, mark: Marked::None }));
        }
        dots
    }

    /// A block that is as large as its text. GlobalView measures those of
    /// ViewPoint 2 again. One whose last line has nothing to show, as of anchors
    /// alone, stays as it was, and so does a block that leaves its text no width.
    pub fn fitted(&self, block: Block) -> Result<Block> {
        if self.sizes == Sizes::AsStored || block.in_table || !(block.fits_width || block.fits_height) {
            return Ok(block);
        }
        if !block.fits_width && block.size.width <= 0 {
            return Ok(block);
        }
        // A text that sets the width breaks its lines only where it says.
        const ENDLESS: i32 = 10_000;
        let widest = if block.fits_width { ENDLESS } else { block.size.width };
        let laid = self.lay(&Block { lines: usize::MAX, size: Size { width: widest, ..block.size }, ..block })?;
        // A line at the right keeps a mica free, see `paper`.
        let free = |line: &Line<'_>| i32::from(line.paper.width.is_some());
        let widest = laid.lines.iter().filter_map(|line| Some(line.characters.iter().map(|c| c.paper).max()? + free(line))).max().unwrap_or(0);
        let width = self.points(widest) + i32::from(self.micas(self.points(widest)) < widest);
        Ok(Block {
            size: Size {
                width: if block.fits_width { width } else { block.size.width },
                height: if block.fits_height && !laid.ends_unseen(&block) { laid.height } else { block.size.height },
            },
            ..block
        })
    }

    /// Where a paragraph that goes on from the block before has its lines
    /// begin.
    fn hung(&self, block: &Block, before: &[Character]) -> Result<Option<Along>> {
        let mut hung = None;
        let mut at = 0;
        while at < before.len() && (hung.is_some() || before[at..].iter().any(|c| c.code == PARAGRAPH_TAB)) {
            let paragraph = self.paragraph(&before[at])?;
            at = self.line(before, at, paragraph, block.limits(paragraph), &mut hung)?.1;
        }
        Ok(hung)
    }

    fn paragraph(&self, c: &Character) -> Result<&'a Paragraph> {
        self.text.paragraphs.get(usize::from(c.paragraph)).ok_or(DocumentError::Damaged("a paragraph style"))
    }

    /// The characters of a block that take part in its lines.
    fn characters(&self, items: &[Item], holder: Holder, orientation: Orientation) -> Vec<Character> {
        let mut characters: Vec<Character> = Vec::with_capacity(items.len());
        let mut marked = None;
        let mut add = |code, style, paragraph, fresh, marked| characters.push(Character { code, style, paragraph, fresh, marked, stands: Stands::Alone, typed: [code, 0, 0, 0] });
        for &item in items {
            match item {
                Item::Character { code: PAGE_NUMBER, style, paragraph, .. } if holder == Holder::Page => self.number.bytes().for_each(|b| add(b.into(), style, paragraph, false, None)),
                Item::Character { code, style, paragraph, fresh } => add(code, style, paragraph, fresh, marked),
                Item::Block | Item::End | Item::Mark(..) => {}
            }
            marked = if let Item::Mark(mark, _) = item { Some(mark) } else { None };
        }
        if orientation == Orientation::Across {
            let codes: Vec<u16> = characters.iter().map(|c| c.code).collect();
            for (c, code) in characters.iter_mut().zip(arabic::joined(&codes)) {
                c.code = code;
            }
        }
        self.joined(&characters, orientation)
    }

    /// Accents come before their letter. Each letter takes its own.
    fn joined(&self, characters: &[Character], orientation: Orientation) -> Vec<Character> {
        let mut joined = Vec::with_capacity(characters.len());
        let mut rest = characters;
        while let Some(&first) = rest.first() {
            let next: Vec<u16> = rest.iter().take(4).take_while(|c| c.style == first.style).map(|c| c.code).collect();
            let face = self.text.styles.get(usize::from(first.style)).map(|style| self.placed(style).0);
            let both = || accent::double(first.code, *next.get(1)?, face?).filter(|_| xchar::stands_over(first.code));
            let letter = match orientation {
                Orientation::Across => face.and_then(|face| accent::letter(&next, face)),
                Orientation::Down => accent::ready(&next),
            };
            let (code, stands, count) = if let Some((Letter { code, accents }, count)) = letter {
                (code, Stands::Under(accents), count)
            } else if let Some(code) = both() {
                (code, Stands::Over, 2)
            } else {
                (first.code, if xchar::stands_over(first.code) { Stands::Over } else { Stands::Alone }, 1)
            };
            rest = &rest[count..];
            let typed = std::array::from_fn(|i| next[..count].get(i).copied().unwrap_or(0));
            joined.push(Character { code, stands, typed, ..first });
        }
        joined
    }

    /// Where a letter and its accents go.
    fn places(&self, style: &Style, code: u16, accents: [u16; 3], width: Both) -> Places {
        let accent = |code| self.glyph(style, code).0.map_or([0; 2], |g| [g.width, g.mica]);
        self.resources.fonts.accents.place(self.placed(style).0, Letter { code, accents }, width, accent)
    }

    fn mark(&self, style: &Style, c: &Character, width: Both) -> Marked<'a> {
        match c.stands {
            Stands::Alone => Marked::None,
            Stands::Over => Marked::Over { to: 0, on: 0 },
            Stands::Under(codes) => {
                let places = self.places(style, c.code, codes, width);
                let accents = codes.into_iter().zip(places.accents).filter_map(|(code, [across, down])| Some(Accent { code, glyph: self.glyph(style, code).0?, across, down }));
                Marked::Under { moved: places.letter, accents: accents.collect() }
            }
        }
    }

    fn glyph(&self, style: &Style, code: u16) -> (Option<Glyph<'a>>, i32) {
        let (face, raised) = self.placed(style);
        (self.resources.fonts.glyph(face, shown(code)), raised)
    }

    fn ascent(&self, style: &Style) -> i32 {
        let size = i32::from(style.face.size);
        self.glyph(style, SPACE).0.map_or_else(|| missing_ascent(size), |g| g.ascent)
    }

    /// The faces nothing can be shown of, with characters in the text.
    pub fn missing(&self) -> HashSet<Face> {
        let used: HashSet<(u16, u8)> = self.characters(&self.text.items, Holder::Page, Orientation::Across).into_iter()
            .filter(|c| !matches!(c.code, NEW_PARAGRAPH | NEW_LINE | TAB | PARAGRAPH_TAB))
            .map(|c| (c.style, shown(c.code).to_be_bytes()[0]))
            .collect();
        used.into_iter().filter_map(|(style, set)| {
            let (face, _) = self.placed(self.text.styles.get(usize::from(style))?);
            (!self.resources.fonts.shows(face, set)).then_some(face)
        }).collect()
    }

    /// The face of characters above or below the line, and their height.
    fn placed(&self, style: &Style) -> (Face, i32) {
        let s = i32::from(style.face.size);
        let (steps, small) = match style.placement {
            Placement::OnLine => return (style.face, 0),
            Placement::Sub => (1, -2),
            Placement::SubSub => (2, -4),
            Placement::SubSuper => (2, -1),
            Placement::Super => (1, 2),
            Placement::SuperSub => (2, 1),
            Placement::SuperSuper => (2, 4),
        };
        let large = vertical::raised(style);
        let face = self.resources.fonts.smaller(style.face, steps);
        // Star raises large letters no more than small ones.
        (face, if s <= 12 || matches!(self.text.form, Form::Star) { small } else { large })
    }

    fn micas(&self, points: i32) -> i32 {
        self.text.scale.micas(points)
    }

    fn points(&self, micas: i32) -> i32 {
        self.text.scale.points(micas)
    }

    /// If a line may end between two characters, neither of them a space. Star
    /// asks nothing of the next one, but lets lines end behind any mark.
    fn may_end_between(&self, last: u16, next: &Character) -> bool {
        match self.text.form {
            // Star knows nothing of Chinese and Japanese words.
            Form::Star => last == HYPHEN || next.marked.is_some() || breaks::may_end_after_hyphen(last, next.code),
            _ => breaks::may_end_between(last, next.code),
        }
    }

    /// One line from `begin`: its characters, where the next line begins
    /// and how this one ended. `hung` is where a paragraph tab has the
    /// paragraph's further lines begin.
    fn line(&self, text: &[Character], begin: usize, paragraph: &Paragraph, Limits { column, right, orientation }: Limits, hung: &mut Option<Along>) -> Result<(Vec<Placed<'a>>, usize, End)> {
        let limit = self.micas(right);
        let left = column + paragraph.left;
        let mut line: Vec<Placed<'a>> = Vec::new();
        // A line that begins at the right margin has its tabs count from a pixel
        // behind it.
        let begins_right = paragraph.direction == Direction::Left && paragraph.alignment == Alignment::Right;
        let mut now = Along { mica: self.micas(left), pixel: left - i32::from(begins_right) };
        if let Some(hung) = hung.filter(|h| h.mica > now.mica) {
            now = hung;
        }
        // Where the last tab was reached, or the first of several in a row.
        let mut reached = now;
        let mut fold: Option<Fold> = None;
        // For each character of the line, its place in the text and the
        // width on paper up to its end.
        let mut ends: Vec<(usize, i32)> = Vec::new();
        let mut accents = 0;
        // In GlobalView a full line of nothing but spaces keeps them, unless it
        // begins a paragraph.
        let goes_on = matches!(self.text.form, Form::Words | Form::Bytes) && text.get(begin).is_some_and(|c| c.code != NEW_PARAGRAPH);
        let only_spaces = |line: &[Placed<'a>], most: usize| goes_on && line.len() <= most && line.iter().all(|c| c.role == Role::Pad);
        let mut at = begin;
        while let Some(&Character { code, style, stands, .. }) = text.get(at) {
            let style = *self.text.styles.get(usize::from(style)).ok_or(DocumentError::Damaged("a character style"))?;
            match code {
                NEW_PARAGRAPH if at == begin => {
                    at += 1;
                    continue;
                }
                NEW_PARAGRAPH => return Ok((line, at, End::Ended)),
                NEW_LINE => return Ok((line, at + 1, End::Ended)),
                TAB | PARAGRAPH_TAB => {
                    let ((kind, there), dots) = self.tab(paragraph, column, now);
                    if code == PARAGRAPH_TAB && hung.is_none_or(|h| h.mica < there.mica) {
                        *hung = Some(there);
                    }
                    // Of tabs right after one another the last one's text can
                    // begin where the first was reached.
                    if !line.last().is_some_and(|c| matches!(c.role, Role::Tab { .. })) {
                        reached = now;
                    }
                    // Where the whole line moves from where it begins, a tab is as
                    // wide as its mark.
                    const SHOWN: i32 = 9;
                    let next = if begins_right || paragraph.direction == Direction::Right && paragraph.alignment == Alignment::Left {
                        self.led(&text[at + 1..], orientation, kind, there, reached)?
                    } else {
                        Along { mica: now.mica + self.micas(SHOWN), pixel: now.pixel + SHOWN }
                    };
                    let (glyph, raised) = self.glyph(&style, SPACE);
                    line.push(Placed { code, at: Some(at), x: now.pixel, width: next.pixel - now.pixel, from: now.mica, paper: next.mica, glyph, ascent: self.ascent(&style), style, raised, role: Role::Tab { dots }, mark: Marked::None });
                    ends.push((at, now.mica));
                    now = next;
                    at += 1;
                    fold = Some(Fold { count: line.len(), next: at, hyphen: None });
                    continue;
                }
                FIELD_BEGIN | FIELD_END | MARK | FIRST_DIRECTION..=LAST_DIRECTION => {
                    at += 1;
                    continue;
                }
                _ if orientation.leaves_out(code) => {
                    at += 1;
                    continue;
                }
                _ => {}
            }
            if code == SOFT_HYPHEN {
                at += 1;
                let ends = text.get(at).is_none_or(|next| self.may_end_between(code, next));
                if ends && now.mica + self.hyphen(&style)[1] <= limit && !line.is_empty() {
                    fold = Some(Fold { count: line.len(), next: at, hyphen: Some(style) });
                }
                continue;
            }
            let form = orientation.form(code);
            let (glyph, raised) = match orientation {
                Orientation::Across => self.glyph(&style, form),
                Orientation::Down => (self.resources.fonts.glyph(self.placed(&style).0, form), vertical::raised(&style)),
            };
            let (width, mica) = self.widths(&text[at], orientation)?;
            let end = now.mica + mica;
            // No character is shown that is wider than the whole line, but in ViewPoint. One
            // that begins a paragraph has a line behind the paragraph's first.
            if !self.text.form.is_viewpoint() && end > limit && line.is_empty() {
                return Ok((line, at.max(begin + 1), End::Full));
            }
            if end > limit && !line.is_empty() {
                // Two spaces at the end of a full line are passed over, and
                // no more. One right behind accents on a letter is not,
                // nor in ViewPoint a single one that ends the text behind a
                // word that reaches the very end of the line.
                let accented = line.last().is_some_and(|c| matches!(c.mark, Marked::Under { .. }));
                let ends_text = self.text.form.is_viewpoint() && now.mica == limit && at + 1 == text.len() && text[at - 1].code != SPACE;
                if code == SPACE && !(fold.is_some() && (accented || ends_text)) {
                    let passed = self.passed(text, at);
                    if only_spaces(&line, passed) {
                        return Ok((line, at, End::Full));
                    }
                    let fitted = line.len();
                    let line = Self::trimmed(line, passed);
                    let end = at - (fitted - line.len());
                    let spaces = text[end..].iter().take(2).take_while(|c| c.code == SPACE).count();
                    // So is a new line right after them.
                    let new_line = usize::from(text.get(end + spaces).is_some_and(|c| c.code == NEW_LINE));
                    return Ok((line, end + spaces + new_line, End::Full));
                }
                if at > begin && !matches!(self.text.form, Form::Star) && breaks::may_end_before(text[at - 1].code, code) {
                    fold = Some(Fold { count: line.len(), next: at, hyphen: None });
                }
                // On Star a line never ends behind the spaces it begins with.
                let fold = fold.filter(|fold| !matches!(self.text.form, Form::Star) || line[..fold.count].iter().any(|c| c.role != Role::Pad));
                let divided = match orientation {
                    Orientation::Across => self.divide(text, begin, fold, &ends, paragraph, limit),
                    Orientation::Down => None,
                };
                if let Some(Fold { count, next, hyphen }) = divided.or(fold) {
                    line.truncate(count);
                    if let (Some(style), Some(last)) = (hyphen, line.last()) {
                        let (glyph, raised) = self.glyph(&style, HYPHEN);
                        let [width, mica] = self.hyphen(&style);
                        // Star prints the one that was typed.
                        let typed = matches!(self.text.form, Form::Star) && text[next - 1].code == SOFT_HYPHEN;
                        line.push(Placed { code: if typed { SOFT_HYPHEN } else { HYPHEN }, at: typed.then(|| next - 1), x: last.x + last.width, width, from: last.paper, paper: last.paper + mica, glyph, ascent: self.ascent(&style), style, raised, role: Role::Text, mark: Marked::None });
                    }
                    let passed = self.passed(text, next);
                    let passed = if only_spaces(&line, passed) { 0 } else { passed };
                    return Ok((Self::trimmed(line, passed), next, End::Full));
                }
                let count = Self::cut(text, &ends);
                line.truncate(count);
                return Ok((line, ends.get(count).map_or(at, |&(next, _)| next), End::Full));
            }
            let role = match code {
                SPACE => Role::Pad,
                LINK | DEAD_LINK => Role::Link,
                _ => Role::Text,
            };
            // What is no letter has accents over its middle, but only on paper.
            for accent in line.iter_mut().rev().take(if stands == Stands::Over { 0 } else { accents }) {
                let printed = accent.glyph.map_or(0, |g| g.mica);
                let to = (mica - printed) / 2;
                accent.mark = Marked::Over { to, on: to - (mica - printed) };
            }
            accents = if stands == Stands::Over { accents + 1 } else { 0 };
            let mark = self.mark(&style, &text[at], glyph.map_or([width, mica], |g| [g.width, g.mica]));
            line.push(Placed { code: form, at: Some(at), x: now.pixel, width, from: now.mica, paper: now.mica + mica, glyph, ascent: self.ascent(&style), style, raised, role, mark });
            now = Along { mica: now.mica + mica, pixel: now.pixel + width };
            ends.push((at, now.mica));
            at += 1;
            let kept = |next: &Character| self.may_end_between(code, next) && (matches!(self.text.form, Form::Star) || !breaks::may_end_before(code, next.code));
            if code == SPACE || text.get(at).is_some_and(kept) {
                fold = Some(Fold { count: line.len(), next: at, hyphen: None });
            }
        }
        Ok((line, at, End::Ended))
    }

    /// How many of the characters that fit a line stay when a word is longer
    /// than the line. Where none may be parted, as in a row of hyphens, a
    /// paragraph's first line is filled and the others have one each.
    fn cut(text: &[Character], ends: &[(usize, i32)]) -> usize {
        let code = |at: usize| text.get(at).map_or(0, |c| c.code);
        let apart = |&count: &usize| breaks::may_be_cut_between(code(ends[count - 1].0), code(ends[count - 1].0 + 1));
        (1..=ends.len()).rev().find(apart).unwrap_or_else(|| {
            let first = ends.first().is_some_and(|&(at, _)| at == 0 || matches!(code(at - 1), NEW_PARAGRAPH | NEW_LINE));
            if first { ends.len() } else { 1 }
        })
    }

    /// A word divided between two blocks is stored without its hyphen.
    fn hyphened(&self, line: &mut Vec<Placed<'a>>, last: Option<&Character>, after: Option<u16>) {
        let (Some(end), Some(last)) = (line.last(), last.filter(|c| letter(c.code) && after.is_some_and(letter))) else { return };
        let Some(style) = self.text.styles.get(usize::from(last.style)) else { return };
        let (glyph, raised) = self.glyph(style, HYPHEN);
        let [width, mica] = self.hyphen(style);
        line.push(Placed { code: HYPHEN, at: None, x: end.x + end.width, width, from: end.paper, paper: end.paper + mica, glyph, ascent: self.ascent(style), style: *style, raised, role: Role::Text, mark: Marked::None });
    }

    /// How wide a hyphen is on the screen and on paper.
    fn hyphen(&self, style: &Style) -> [i32; 2] {
        self.glyph(style, HYPHEN).0.map_or_else(|| missing(style), |g| [g.width, g.mica])
    }

    /// Divides the word at the end of a full line, if its language allows
    /// it and a part fits with a hyphen. `fold` is where the word begins.
    fn divide(&self, text: &[Character], begin: usize, fold: Option<Fold>, ends: &[(usize, i32)], paragraph: &Paragraph, limit: i32) -> Option<Fold> {
        if !paragraph.hyphenated {
            return None;
        }
        let dictionary = self.resources.dictionaries.iter().find(|d| d.divides(paragraph.language))?;
        let from = fold.map_or(begin, |f| f.next);
        let first = from + text[from..].iter().position(|c| letter(c.code))?;
        let rest = text[first..].iter().take_while(|c| !matches!(c.code, SPACE | NEW_LINE | NEW_PARAGRAPH | TAB));
        let before = text[..first].iter().rev().take_while(|c| !matches!(c.code, SPACE | NEW_LINE | NEW_PARAGRAPH | TAB));
        // A word with a hyphen of its own is divided nowhere else.
        if before.chain(rest.clone()).any(|c| matches!(c.code, HYPHEN | SOFT_HYPHEN)) {
            return None;
        }
        // A letter with accents counts as many as it takes to type.
        let spelled: Vec<Vec<u16>> = rest.map(|c| c.typed.into_iter().take_while(|&code| code != 0).flat_map(|code| dictionary.spelled(code)).collect::<Vec<_>>()).take_while(|codes| codes.iter().all(|&c| letter(c))).collect();
        let typed = |letters: usize| spelled[..letters].iter().map(Vec::len).sum::<usize>();
        let fits = |&&(at, end): &&(usize, i32)| {
            let style = self.text.styles.get(usize::from(text[at].style));
            style.is_some_and(|s| end + self.hyphen(s)[1] <= limit)
        };
        let most = ends.iter().filter(|e| (first..first + spelled.len()).contains(&e.0)).take_while(fits).count();
        // Alone on its line, a word keeps one letter less.
        let most = most.saturating_sub(fold.is_none().into());
        let place = dictionary.hyphenate(&spelled.concat(), typed(most))?;
        let next = first + (0..=most).find(|&letters| typed(letters) >= place)?;
        let count = ends.iter().position(|e| e.0 == next - 1)? + 1;
        Some(Fold { count, next, hyphen: self.text.styles.get(usize::from(text[next - 1].style)).copied() })
    }

    /// The stop after `now`: one of the paragraph's, or the next multiple of
    /// its default. Both count from the column's own edge, in whole micas for
    /// each distance.
    fn tab(&self, paragraph: &Paragraph, column: i32, now: Along) -> ((TabKind, Along), bool) {
        let along = |mica: i32| Along { mica, pixel: self.points(mica) };
        let edge = self.micas(column);
        let mut at = edge;
        let mut before = 0;
        for tab in &paragraph.tabs {
            at += self.micas(tab.at - before);
            before = tab.at;
            if at > now.mica {
                return ((tab.kind, along(at)), tab.dots);
            }
        }
        let each = self.micas(paragraph.default_tab).max(1);
        ((TabKind::Left, along(edge + ((now.mica - edge) / each + 1) * each)), paragraph.default_dots)
    }

    /// If a number ends before a character, or its whole part does.
    fn number_ends(text: &[Character], at: usize) -> bool {
        let digit = |at: Option<usize>| at.and_then(|at| text.get(at)).is_some_and(|c| (0x30..=0x39).contains(&c.code));
        text[at].code == POINT || !digit(Some(at)) && digit(at.checked_sub(1)) && !digit(Some(at + 1))
    }

    /// Where the text after a tab begins, so that it ends at the stop or has
    /// its middle there. It is measured up to the next tab or the end of the
    /// paragraph, also where the line ends before. Too wide, it begins where
    /// the tab was `reached`.
    fn led(&self, text: &[Character], orientation: Orientation, kind: TabKind, stop: Along, reached: Along) -> Result<Along> {
        let mut wide = Along::default();
        if kind != TabKind::Left {
            for (at, c) in text.iter().enumerate() {
                if matches!(c.code, TAB | PARAGRAPH_TAB | NEW_LINE | NEW_PARAGRAPH) || kind == TabKind::Decimal && Self::number_ends(text, at) {
                    break;
                }
                let (width, mica) = self.widths(c, orientation)?;
                wide = Along { mica: wide.mica + mica, pixel: wide.pixel + width };
            }
        }
        let before = if kind == TabKind::Center { Along { mica: wide.mica / 2, pixel: wide.pixel / 2 } } else { wide };
        let room = stop.mica - reached.mica;
        Ok(if before.mica <= room {
            Along { mica: stop.mica - before.mica, pixel: (stop.pixel - before.pixel).max(0) }
        } else if kind == TabKind::Center {
            Along { mica: reached.mica, pixel: stop.pixel - self.points(room * 2) / 2 }
        } else {
            Along { mica: reached.mica, pixel: self.points(reached.mica) }
        })
    }

    /// How wide a character is on the screen and on paper.
    fn widths(&self, c: &Character, orientation: Orientation) -> Result<(i32, i32)> {
        if c.stands == Stands::Over || arabic::is_sign(c.code) || matches!(c.code, SOFT_HYPHEN | FIELD_BEGIN | FIELD_END | MARK | FIRST_DIRECTION..=LAST_DIRECTION) {
            return Ok((0, 0));
        }
        if matches!(c.code, LINK | DEAD_LINK) {
            return Ok((LINK_WIDTH, self.micas(LINK_WIDTH)));
        }
        let style = self.text.styles.get(usize::from(c.style)).ok_or(DocumentError::Damaged("a character style"))?;
        if orientation == Orientation::Down {
            let (face, _) = self.placed(style);
            if orientation.leaves_out(c.code) {
                return Ok((0, 0));
            }
            let Some(glyph) = self.resources.fonts.glyph(face, orientation.form(c.code)) else {
                let [height, mica] = vertical::missing(style);
                return Ok((height, mica));
            };
            return Ok((glyph.height, 35 * i32::from(face.size)));
        }
        let [width, mica] = self.glyph(style, c.code).0.map_or_else(|| missing(style), |g| [g.width, g.mica]);
        let [width, mica] = if let Stands::Under(accents) = c.stands { self.places(style, c.code, accents, [width, mica]).width } else { [width, mica] };
        Ok((width, mica))
    }

    /// How many spaces before this character are left out at the end of a full
    /// line. ViewPoint keeps those before a mark.
    fn passed(&self, text: &[Character], next: usize) -> usize {
        const MOST: usize = 2;
        let marked = |back: &usize| next.checked_sub(*back).and_then(|at| text.get(at)).is_some_and(|c| c.marked.is_some());
        if self.text.form.is_viewpoint() { (0..MOST).find(marked).unwrap_or(MOST) } else { MOST }
    }

    /// A line without its last spaces, of which at most `most` go.
    fn trimmed(mut line: Vec<Placed<'a>>, most: usize) -> Vec<Placed<'a>> {
        let spaces = line.iter().rev().take(most).take_while(|c| c.role == Role::Pad).count();
        line.truncate(line.len() - spaces);
        line
    }

    /// Spreads the spaces of a full line, or puts the line where the
    /// paragraph wants it.
    fn align(&self, line: &mut [Placed<'a>], paragraph: &Paragraph, right: i32, end: End) {
        let Some(last) = line.last() else { return };
        let extra = right - (last.x + last.width);
        let begin = line.iter().rposition(|c| matches!(c.role, Role::Tab { .. })).map_or(0, |i| i + 1);
        // In ViewPoint, but not Star, a space that ends the line stays as wide as it is.
        // Nor is a line spread behind its last character, but in Star.
        let hangs = match last.role {
            Role::Pad => self.text.form == Form::Short && end == End::Full,
            Role::Tab { .. } => false,
            _ => self.text.form != Form::Star && end != End::Ended,
        };
        let stretched = line.len() - usize::from(hangs);
        let is_pad = |c: &Placed<'_>| c.role == Role::Pad || c.role == Role::Text && spread(c.code);
        let pads = line[begin..stretched].iter().filter(|c| is_pad(c)).count() as i32;
        // A line from right to left is spread a pixel less, but moves one farther.
        let backward = i32::from(paragraph.direction == Direction::Left);
        if pads > 0 && (extra < backward || paragraph.justified && end == End::Full) {
            let extra = extra - backward;
            let (each, more) = (extra.div_euclid(pads), extra.rem_euclid(pads));
            let mut moved = 0;
            let mut pad = 0;
            for c in &mut line[begin..] {
                c.x += moved;
                if is_pad(c) && pad < pads {
                    // The first pads take the pixels left over.
                    let wider = each + i32::from(pad < more);
                    c.width += wider;
                    moved += wider;
                    pad += 1;
                }
            }
            return;
        }
        let short = i32::from(!matches!(self.text.form, Form::Star)) - backward;
        let shift = match paragraph.alignment {
            Alignment::Left => 0,
            Alignment::Center => (extra.max(0) / 2 - short).max(0),
            Alignment::Right => (extra - short).max(0),
        };
        for c in line {
            c.x += shift;
        }
    }
}
