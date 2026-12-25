//! A document's text: one stream of characters and marks in which every
//! block has its beginning, with the styles the characters refer to.
use super::xchar::Run;
use super::zone::{Ref, Zone};
use super::{palette, xchar, word, DocumentError, Face, Result};
use std::collections::HashMap;

const SEAL: u16 = 0x4475;
/// The words of a page of text.
const PAGE: usize = 256;
/// Where on a page the first run is told; the others go down from it.
const FIRST_RUN: usize = 250;
/// The word that tells where the last one is.
const LAST_RUN: usize = 254;
const RUN: usize = 4;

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
            Tab { at, kind }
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

/// A color as stored: Y, E and S in ten thousandths, as the screen shows it.
fn color(&[y, e, s, _]: &[u16; 4]) -> Color {
    palette::shown([y, e, s].map(u16::cast_signed))
}

/// How characters look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Style {
    pub face: Face,
    pub color: Color,
    /// What shows behind the character, unless the paper does.
    pub highlight: Option<Color>,
    pub placement: Placement,
    pub underline: Underline,
    pub strikeout: bool,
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
        })
    }
}

/// One place in the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Item {
    /// A character of `Text::styles` and, for the one that begins a
    /// paragraph, `Text::paragraphs`.
    Character { code: u16, style: u16, paragraph: u16 },
    /// Here a block of text begins, and the one before it ends.
    Block,
    /// The document's end.
    End,
    /// A mark that shows only with the document's structure.
    Mark,
}

/// Beginning of a paragraph.
pub(super) const NEW_PARAGRAPH: u16 = 0x1D;
/// A new line in the same paragraph.
pub(super) const NEW_LINE: u16 = 0x0D;
pub(super) const TAB: u16 = 0x09;
pub(super) const PAGE_NUMBER: u16 = 0x87;

pub(super) struct Text {
    pub items: Vec<Item>,
    pub styles: Vec<Style>,
    pub paragraphs: Vec<Paragraph>,
    colors: Vec<Color>,
    blocks: HashMap<Ref, usize>,
}

/// How the tables tell where something is.
#[derive(Debug, Clone, Copy)]
enum Form {
    /// The low word of a number first, counting words.
    Words,
    /// The high word first, counting bytes: GlobalView for X writes this.
    Bytes,
}

impl Form {
    fn of(version: u16) -> Form {
        if version < 10 { Form::Words } else { Form::Bytes }
    }

    /// A number of two words.
    fn number(self, [first, second]: [u16; 2]) -> usize {
        let [first, second] = [first, second].map(usize::from);
        match self {
            Form::Words => second << 16 | first,
            Form::Bytes => first << 16 | second,
        }
    }

    /// The word a place is at.
    fn step(self, place: usize) -> usize {
        match self {
            Form::Words => place,
            Form::Bytes => place / 2,
        }
    }

    fn place(self, words: [u16; 2]) -> usize {
        self.step(self.number(words))
    }
}

impl Text {
    /// The text and the looks of a document; `zone` holds the strings some
    /// marks show.
    pub fn open(words: Vec<u16>, zone: &Zone) -> Result<Text> {
        if word(&words, 0)? != SEAL {
            return Err(DocumentError::NotADocument);
        }
        let form = Form::of(word(&words, 1)?);
        let pair = |at| Ok([word(&words, at)?, word(&words, at + 1)?]);
        let table = |from: usize, to: usize| {
            let range = form.place(pair(from)?)..form.place(pair(to)?);
            words.get(range).ok_or(DocumentError::Damaged("the text's tables"))
        };
        let shapes = table(10, 12)?;
        let paragraphs = table(8, 10)?.as_chunks::<2>().0.iter().map(|at| Paragraph::read(shapes.get(form.step(at[0].into())..).unwrap_or(&[]))).collect::<Result<_>>()?;
        let colors: Vec<Color> = table(12, 14)?.as_chunks::<4>().0.iter().map(color).collect();
        let styles = table(14, 16)?.as_chunks::<16>().0.iter().map(|s| Style::read(s, &colors)).collect::<Result<_>>()?;
        let mut text = Text { items: Vec::new(), styles, paragraphs, colors, blocks: HashMap::new() };
        // The pages of text in their order; there are no more than fit.
        let order = table(20, 22)?.as_chunks::<4>().0.iter().map(|page| form.number([page[0], page[1]]));
        let last = (usize::from(word(&words, 2)?) + usize::from(word(&words, 3)?)).min(words.len() / PAGE);
        let mut run = Run::OneSet(0);
        for page in order.take(last) {
            text.page(&mut run, form, words.get(page * PAGE..(page + 1) * PAGE).ok_or(DocumentError::Damaged("a page of text"))?, zone)?;
        }
        Ok(text)
    }

    fn page(&mut self, set: &mut Run, form: Form, page: &[u16], zone: &Zone) -> Result<()> {
        let bytes: Vec<u8> = page.iter().flat_map(|w| w.to_be_bytes()).collect();
        let last = form.place([page[LAST_RUN], page[LAST_RUN + 1]]);
        let mut begin = 0;
        // The look of a mark whose record comes next.
        let mut mark = None;
        for at in (last..=FIRST_RUN).rev().step_by(RUN) {
            let [end, kind, style, paragraph] = [page[at], page[at + 1], page[at + 2], page[at + 3]];
            let end = usize::from(end);
            let run = bytes.get(begin..end).ok_or(DocumentError::Damaged("a run of text"))?;
            begin = end;
            const CHARACTERS: u16 = 0;
            const END: u16 = 2;
            const BLOCK: u16 = 7;
            match kind & 0x7FFF {
                // A run without a style is the record of the mark before it.
                CHARACTERS if style == 0 => {
                    if let (Some((style, paragraph)), Some(string)) = (mark.take(), shown_by(run)) {
                        self.characters(&mut Run::OneSet(0), &zone.node(string)?.string()?, style, paragraph);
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
                    self.items.push(Item::Mark);
                }
            }
        }
        Ok(())
    }

    /// Styles and paragraphs are stored counted from 1. The character set
    /// chosen last holds on in the next run.
    fn characters(&mut self, set: &mut Run, run: &[u8], style: u16, paragraph: u16) {
        let mut bytes = run.iter().map(|&b| char::from(b));
        self.items.extend(std::iter::from_fn(|| xchar::next(&mut bytes, set)).map(|code| Item::Character { code, style: style - 1, paragraph: paragraph.saturating_sub(1) }));
    }

    /// A color by its number in the document's table.
    pub fn color(&self, number: u16) -> Color {
        self.colors.get(usize::from(number)).copied().unwrap_or(BLACK)
    }

    /// The text of a block, up to where the next one begins.
    pub fn block(&self, block: Ref) -> &[Item] {
        self.divided(block).0
    }

    /// If the last paragraph of a block goes on in the next one.
    pub fn runs_on(&self, block: Ref) -> bool {
        let next = self.divided(block).1.iter().find(|i| !matches!(i, Item::Block | Item::Mark));
        matches!(next, Some(&Item::Character { code, .. }) if code != NEW_PARAGRAPH)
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
