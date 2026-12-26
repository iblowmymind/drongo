//! A document's text: one stream of characters and marks in which every
//! block has its beginning, with the styles the characters refer to.
use super::xchar::Run;
use super::zone::{Ref, Zone};
use super::{palette, xchar, word, DocumentError, Face, Result};
use std::collections::HashMap;

const SEAL: u16 = 0x4475;
/// The words of a page of text.
const PAGE: usize = 256;

/// Where a line's text goes between its limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Alignment {
    Left,
    Center,
    Right,
}

/// What stands at a tab stop: the beginning, the middle or the end of
/// the text after the tab, or its decimal point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TabKind {
    Left,
    Center,
    Right,
    Decimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Tab {
    /// Points from the paragraph's left limit.
    pub at: i32,
    pub kind: TabKind,
    /// Dots lead to it. Centered and decimal stops can ask for them too,
    /// but get none.
    pub dots: bool,
}

/// Whose rules a paragraph's words are divided by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Language {
    /// Of the United States.
    English,
    Other(u8),
}

/// A paragraph's properties, in points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Paragraph {
    pub before: i32,
    pub after: i32,
    pub line_height: i32,
    pub left: i32,
    pub right: i32,
    pub alignment: Alignment,
    pub justified: bool,
    pub language: Language,
    /// Words may be divided at the end of a line.
    pub hyphenated: bool,
    pub default_tab: i32,
    pub default_dots: bool,
    pub tabs: Vec<Tab>,
}

impl Paragraph {
    /// What a line height of 0 stands for.
    const LINE_HEIGHT: i32 = 12;

    /// The stored bytes: their number first.
    fn read(words: &[u16]) -> Result<Paragraph> {
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();
        let len = usize::from(*bytes.first().ok_or(DocumentError::Damaged("a paragraph style"))?);
        let byte = |i: usize| if i < len { bytes.get(i).copied().unwrap_or(0) } else { 0 };
        let tab = |i: usize| u16::from_be_bytes([byte(i), byte(i + 1)]);
        let points = |tab: u16| i32::from(tab >> 3 & 0x7FF);
        const DEFAULT_TAB: usize = 15;
        const TABS: usize = 17;
        const DOTS: u16 = 4;
        let behavior = byte(13);
        let mut at = 0;
        let tabs = (TABS..len.saturating_sub(1)).step_by(2).map(|i| {
            let tab = tab(i);
            at += points(tab);
            let kind = match tab & 3 {
                0 => TabKind::Left,
                1 => TabKind::Center,
                2 => TabKind::Right,
                _ => TabKind::Decimal,
            };
            Tab { at, kind, dots: tab & DOTS != 0 && matches!(kind, TabKind::Left | TabKind::Right) }
        }).collect();
        Ok(Paragraph {
            before: byte(4).into(),
            after: byte(5).into(),
            line_height: match byte(8) {
                0 => Self::LINE_HEIGHT,
                height => height.into(),
            },
            left: byte(9).into(),
            right: byte(10).into(),
            alignment: match behavior >> 3 & 3 {
                1 => Alignment::Center,
                2 => Alignment::Right,
                _ => Alignment::Left,
            },
            justified: behavior & 4 != 0,
            hyphenated: behavior & 2 != 0,
            language: match byte(14) {
                0 => Language::English,
                other => Language::Other(other),
            },
            default_tab: points(tab(DEFAULT_TAB)),
            default_dots: tab(DEFAULT_TAB) & DOTS != 0,
            tabs,
        })
    }
}

/// A line drawn under a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Underline {
    None,
    Single,
    Double,
}

/// Red, green and blue, as the screen shows them.
pub(super) type Color = [u8; 3];

pub(super) const BLACK: Color = [0; 3];

/// The Y, E and S of a color: how light it is, and two differences.
pub(super) type Tone = [i32; 3];

/// Of what the parts of a color are counted.
pub(super) const WHOLE: i32 = 10_000;

/// A color as stored: Y, E and S in ten thousandths, as the screen shows it.
fn color(&[y, e, s, _]: &[u16; 4], form: Form) -> Color {
    let yes = [y, e, s].map(u16::cast_signed);
    match form {
        Form::Short | Form::Words => palette::shown(yes),
        Form::Bytes => palette::shown_by_x(yes),
    }
}

/// How characters look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Style {
    pub face: Face,
    pub color: Color,
    /// What shows behind the character, unless the paper does.
    pub highlight: Option<Color>,
    /// The numbers of both in the document's table of colors.
    pub ink: u16,
    pub ground: u16,
    pub placement: Placement,
    pub underline: Underline,
    pub strikeout: bool,
    /// Tells fonts apart that GlobalView for X prints, nothing else.
    pub language: u16,
}

/// Above or below the line, by one step or two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Placement {
    OnLine,
    Sub,
    SubSub,
    SubSuper,
    Super,
    SuperSub,
    SuperSuper,
}

impl Style {
    fn read(words: &[u16], colors: &[Color]) -> Result<Style> {
        // The first bit of a color's word is another flag.
        let color = |at: usize| Ok(colors.get(usize::from(word(words, at)? & 0x7FFF)).copied().unwrap_or(BLACK));
        const TRANSPARENT: u16 = 0x8000;
        let [look, flags] = [word(words, 0)?, word(words, 3)?];
        Ok(Style {
            face: Face::read(words)?,
            color: color(4)?,
            highlight: if word(words, 5)? & TRANSPARENT != 0 { None } else { Some(color(5)?) },
            ink: word(words, 4)? & 0x7FFF,
            ground: word(words, 5)? & 0x7FFF,
            placement: match look & 7 {
                1 => Placement::Sub,
                2 => Placement::SubSub,
                3 => Placement::SubSuper,
                4 => Placement::Super,
                5 => Placement::SuperSub,
                6 => Placement::SuperSuper,
                _ => Placement::OnLine,
            },
            underline: match (flags & 0x4000 != 0, look & 0x10 != 0) {
                (true, _) => Underline::Double,
                (false, true) => Underline::Single,
                (false, false) => Underline::None,
            },
            strikeout: look & 8 != 0,
            language: word(words, 10)?,
        })
    }
}

/// One place in the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Item {
    /// A character of `Text::styles` and, for the one that begins a
    /// paragraph, `Text::paragraphs`.
    /// `fresh` if a page of the text's segment begins with it.
    Character { code: u16, style: u16, paragraph: u16, fresh: bool },
    /// Here a block of text begins, and the one before it ends.
    Block,
    /// The document's end.
    End,
    /// A mark that shows only with the document's structure, and its style.
    Mark(Mark, Option<u16>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    /// A frame hangs on it, or a new page begins after it.
    Anchor,
    Other,
}

/// Beginning of a paragraph.
pub(super) const NEW_PARAGRAPH: u16 = 0x1D;
/// A new line in the same paragraph.
pub(super) const NEW_LINE: u16 = 0x0D;
pub(super) const TAB: u16 = 0x09;
/// A tab that the paragraph's further lines begin at too.
pub(super) const PARAGRAPH_TAB: u16 = 0x89;
pub(super) const PAGE_NUMBER: u16 = 0x87;

pub(super) struct Text {
    pub form: Form,
    pub items: Vec<Item>,
    pub styles: Vec<Style>,
    pub paragraphs: Vec<Paragraph>,
    colors: Vec<Color>,
    /// How dark each color prints, in ten thousandths.
    tones: Vec<Tone>,
    blocks: HashMap<Ref, usize>,
}

/// How the tables tell where something is.
#[derive(Debug, Clone, Copy)]
pub(super) enum Form {
    /// ViewPoint 1 and 2: one word is a number, and a run takes three.
    Short,
    /// The low word of a number first, counting words.
    Words,
    /// The high word first, counting bytes: GlobalView for X writes this.
    Bytes,
}

impl Form {
    fn of(version: u16) -> Form {
        match version {
            ..=5 => Form::Short,
            6..10 => Form::Words,
            _ => Form::Bytes,
        }
    }

    /// Whether ViewPoint stored the document, which lays out and prints in a
    /// way of its own.
    pub fn is_viewpoint(self) -> bool {
        match self {
            Form::Short => true,
            Form::Words | Form::Bytes => false,
        }
    }

    /// The number that begins here.
    fn number(self, words: &[u16], at: usize) -> Result<usize> {
        let word = |at| word(words, at).map(usize::from);
        Ok(match self {
            Form::Short => word(at)?,
            Form::Words => word(at + 1)? << 16 | word(at)?,
            Form::Bytes => word(at)? << 16 | word(at + 1)?,
        })
    }

    /// The word a place is at.
    fn step(self, place: usize) -> usize {
        match self {
            Form::Short | Form::Words => place,
            Form::Bytes => place / 2,
        }
    }

    /// The runs of a page: each its end, kind, look and paragraph. They are
    /// stored from the end of the page backwards.
    fn runs(self, page: &[u16]) -> Vec<[u16; 4]> {
        /// The word that tells where the last one is.
        const LAST: usize = 254;
        const LAST_SHORT: usize = 255;
        let last = |at| self.number(page, at).map_or(PAGE, |n| self.step(n));
        match self {
            Form::Short => page.get(last(LAST_SHORT)..LAST_SHORT).unwrap_or(&[]).as_rchunks::<3>().1.iter().rev().map(|&[end, look, paragraph]| [end & 0x3FF, end >> 10 & 31, look, paragraph]).collect(),
            Form::Words | Form::Bytes => page.get(last(LAST)..LAST).unwrap_or(&[]).as_rchunks::<4>().1.iter().rev().copied().collect(),
        }
    }
}

/// The tables before the text.
struct Tables {
    form: Form,
    paragraphs: Vec<Paragraph>,
    styles: Vec<Style>,
    colors: Vec<Color>,
    /// How dark each color prints, in ten thousandths.
    tones: Vec<Tone>,
    /// The pages the text is on, in its order.
    order: Vec<usize>,
}

impl Tables {
    fn read(words: &[u16]) -> Result<Tables> {
        let form = Form::of(word(words, 1)?);
        let damaged = || DocumentError::Damaged("the text's tables");
        if matches!(form, Form::Short) {
            let table = |at: usize| words.get(word(words, at)?.into()..word(words, at + 1)?.into()).ok_or_else(damaged);
            let shapes = table(18)?;
            // Where each paragraph begins, and where the last one ends.
            let begins = table(17)?;
            let paragraphs = begins.iter().take(begins.len().saturating_sub(1)).map(|&at| Paragraph::read(&later_paragraph(shapes.get(at.into()..).unwrap_or(&[]))));
            // Documents were black on white.
            let colors = vec![[0xFF; 3], BLACK];
            return Ok(Tables {
                form,
                paragraphs: paragraphs.collect::<Result<_>>()?,
                styles: table(19)?.as_chunks::<5>().0.iter().map(|&[a, b, c, d, _]| Style::read(&[a, b & 0x7FFE, c & 0x7FFE, d, 1, 0x8000, 0, 0, 0, 0, 0], &colors)).collect::<Result<_>>()?,
                colors,
                tones: vec![[WHOLE, 0, 0], [0; 3]],
                order: table(22)?.as_chunks::<2>().0.iter().map(|&[page, _]| page.into()).collect(),
            });
        }
        let table = |at: usize| words.get(form.step(form.number(words, at)?)..form.step(form.number(words, at + 2)?)).ok_or_else(damaged);
        let shapes = table(10)?;
        let colors: Vec<Color> = table(12)?.as_chunks::<4>().0.iter().map(|stored| color(stored, form)).collect();
        Ok(Tables {
            form,
            paragraphs: table(8)?.as_chunks::<2>().0.iter().map(|at| Paragraph::read(shapes.get(form.step(at[0].into())..).unwrap_or(&[]))).collect::<Result<_>>()?,
            styles: table(14)?.as_chunks::<16>().0.iter().map(|s| Style::read(s, &colors)).collect::<Result<_>>()?,
            colors,
            tones: table(12)?.as_chunks::<4>().0.iter().map(|&[y, e, s, _]| [y, e, s].map(|part| part.cast_signed().into())).collect(),
            order: table(20)?.as_chunks::<4>().0.iter().map(|page| form.number(page, 0)).collect::<Result<_>>()?,
        })
    }
}

/// A paragraph of ViewPoint 1 and 2: later ones have two bytes more at the
/// beginning.
fn later_paragraph(words: &[u16]) -> Vec<u16> {
    const LONGER: u16 = 2 << 8;
    let (first, rest) = words.split_first().unwrap_or((&0, &[]));
    [first.wrapping_add(LONGER), 0].into_iter().chain(rest.iter().take(0x80).copied()).collect()
}

impl Text {
    /// The text and the looks of a document; `zone` holds the strings some
    /// marks show.
    pub fn open(words: Vec<u16>, zone: &Zone) -> Result<Text> {
        if word(&words, 0)? != SEAL {
            return Err(DocumentError::NotADocument);
        }
        let tables = Tables::read(&words)?;
        let mut text = Text { form: tables.form, items: Vec::new(), styles: tables.styles, paragraphs: tables.paragraphs, colors: tables.colors, tones: tables.tones, blocks: HashMap::new() };
        // The pages of text in their order; there are no more than fit.
        let last = (usize::from(word(&words, 2)?) + usize::from(word(&words, 3)?)).min(words.len() / PAGE);
        let mut run = Run::OneSet(0);
        for page in tables.order.into_iter().take(last) {
            text.page(&mut run, tables.form, words.get(page * PAGE..(page + 1) * PAGE).ok_or(DocumentError::Damaged("a page of text"))?, zone)?;
        }
        Ok(text)
    }

    fn page(&mut self, set: &mut Run, form: Form, page: &[u16], zone: &Zone) -> Result<()> {
        let bytes: Vec<u8> = page.iter().flat_map(|w| w.to_be_bytes()).collect();
        let (mut begin, before) = (0, self.items.len());
        // The look of a mark whose record comes next.
        let mut mark = None;
        for [end, kind, style, paragraph] in form.runs(page) {
            let end = usize::from(end);
            let run = bytes.get(begin..end).ok_or(DocumentError::Damaged("a run of text"))?;
            begin = end;
            const CHARACTERS: u16 = 0;
            const END: u16 = 2;
            const ANCHOR: u16 = 3;
            const BLOCK: u16 = 7;
            match kind & 0x7FFF {
                // A run without a style is the record of the mark before it.
                CHARACTERS if style == 0 => {
                    if let (Some((style, paragraph)), Some(string)) = (mark.take(), shown_by(run)) {
                        self.characters(&mut Run::OneSet(0), &zone.string(string)?, style, paragraph);
                    }
                }
                CHARACTERS => self.characters(set, run, style, paragraph),
                END => self.items.push(Item::End),
                BLOCK => {
                    self.items.push(Item::Block);
                    self.blocks.insert(Ref(style), self.items.len());
                }
                _ => {
                    mark = (style != 0).then_some((style, paragraph));
                    self.items.push(Item::Mark(if kind & 0x7FFF == ANCHOR { Mark::Anchor } else { Mark::Other }, style.checked_sub(1)));
                }
            }
        }
        if let Some(Item::Character { fresh, .. }) = self.items.get_mut(before) {
            *fresh = true;
        }
        Ok(())
    }

    /// Styles and paragraphs are stored counted from 1. The character set
    /// chosen last holds on in the next run.
    fn characters(&mut self, set: &mut Run, run: &[u8], style: u16, paragraph: u16) {
        let mut bytes = run.iter().map(|&b| char::from(b));
        self.items.extend(std::iter::from_fn(|| xchar::next(&mut bytes, set)).map(|code| Item::Character { code, style: style - 1, paragraph: paragraph.saturating_sub(1), fresh: false }));
    }

    /// A color by its number in the document's table.
    pub fn color(&self, number: u16) -> Color {
        self.colors.get(usize::from(number)).copied().unwrap_or(BLACK)
    }

    /// The document's table of colors, for paper.
    pub fn tones(&self) -> &[Tone] {
        &self.tones
    }

    /// The text of a block, up to where the next one begins.
    pub fn block(&self, block: Ref) -> &[Item] {
        self.divided(block).0
    }

    /// What a block's first paragraph has in the blocks before it.
    pub fn before(&self, block: Ref) -> &[Item] {
        match self.block(block).iter().find(|i| matches!(i, Item::Character { .. })) {
            None | Some(Item::Character { code: NEW_PARAGRAPH, .. }) => &[],
            Some(_) => self.last_paragraph(block),
        }
    }

    /// The last paragraph that begins before a block.
    pub fn last_paragraph(&self, block: Ref) -> &[Item] {
        let end = self.blocks.get(&block).copied().unwrap_or(0);
        let begin = self.items[..end].iter().rposition(|i| matches!(i, Item::Character { code: NEW_PARAGRAPH, .. }));
        &self.items[begin.unwrap_or(end)..end]
    }

    /// The last character of the block before, if a block begins with marks
    /// that belong to its paragraph: they have a line of their own.
    pub fn left_over(&self, block: Ref) -> Option<&Item> {
        let own = self.block(block);
        let first = own.iter().position(|i| matches!(i, Item::Character { .. }))?;
        let alone = first > 0 && matches!(own.get(first), Some(Item::Character { code: NEW_PARAGRAPH, .. }));
        self.last_before(block).filter(|_| alone)
    }

    /// The last character before a block.
    pub fn last_before(&self, block: Ref) -> Option<&Item> {
        let end = self.blocks.get(&block).copied()?;
        self.items.get(..end)?.iter().rfind(|i| matches!(i, Item::Character { .. }))
    }

    /// The first character after a block's text.
    pub fn after(&self, block: Ref) -> Option<u16> {
        self.divided(block).1.iter().find_map(|i| match i {
            Item::Character { code, .. } => Some(*code),
            Item::Block | Item::End | Item::Mark(..) => None,
        })
    }

    /// If the last paragraph of a block goes on in the next one.
    pub fn runs_on(&self, block: Ref) -> bool {
        let next = self.divided(block).1.iter().find(|i| !matches!(i, Item::Block | Item::Mark(..)));
        matches!(next, Some(&Item::Character { code, .. }) if code != NEW_PARAGRAPH)
    }

    /// The block whose text comes after a block's own.
    pub fn following(&self, block: Ref) -> Option<Ref> {
        let begin = self.blocks.get(&block)? + self.divided(block).0.len() + 1;
        self.blocks.iter().find(|(_, &at)| at == begin).map(|(&next, _)| next)
    }

    /// If a block has no more than marks and the beginning of a paragraph.
    pub fn is_empty(&self, block: Ref) -> bool {
        self.block(block).iter().all(|i| matches!(i, Item::Mark(..) | Item::Character { code: NEW_PARAGRAPH, .. }))
    }

    /// How many anchors a block ends with.
    pub fn anchors(&self, block: Ref) -> usize {
        self.block(block).iter().rev().take_while(|i| matches!(i, Item::Mark(Mark::Anchor, _))).count()
    }

    /// If the last thing in a block is what an anchored frame hangs on.
    pub fn ends_with_anchor(&self, block: Ref) -> bool {
        matches!(self.divided(block).0, [.., Item::Mark(..)])
    }

    /// A block's text, and all that comes after it.
    fn divided(&self, block: Ref) -> (&[Item], &[Item]) {
        let rest = self.blocks.get(&block).map_or(&[][..], |&at| &self.items[at..]);
        rest.split_at(rest.iter().position(|i| matches!(i, Item::Block | Item::End)).unwrap_or(rest.len()))
    }
}

/// The string a mark shows: the number of a footnote, in the text and in
/// the note. Its record holds its own length and kind, then the string's
/// place last.
fn shown_by(record: &[u8]) -> Option<Ref> {
    const FOOTNOTE: u8 = 0x18;
    const NOTE_NUMBER: u8 = 0x19;
    let &[len, FOOTNOTE | NOTE_NUMBER, ..] = record else { return None };
    let record = record.get(..len.into())?;
    let string = u16::from_be_bytes(*record.last_chunk()?);
    (string != 0).then_some(Ref(string))
}
