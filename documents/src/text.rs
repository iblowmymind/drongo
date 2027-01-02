//! A document's text: one stream of characters and marks in which every
//! block has its beginning, with the styles the characters refer to.
use super::beside::Edition;
use super::dictionary::Language;
use super::direction::Direction;
use super::layout::SPACE;
use super::xchar::Run;
use super::zone::{Ref, Zone};
use super::{interim, palette, xchar, word, DocumentError, Face, Result};
use std::collections::HashMap;

const SEAL: u16 = 0x4475;
/// What a text of Star's begins with that has kept the form it was written in,
/// as those of its tabular forms do.
const LOOSE_SEAL: u16 = 0x3033;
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
    pub direction: Direction,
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
            direction: if behavior & 0x20 != 0 { Direction::Left } else { Direction::Right },
            hyphenated: behavior & 2 != 0,
            language: Language::numbered(byte(14)),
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
pub(super) const WHITE: Color = [255; 3];

/// The Y, E and S of a color: how light it is, and two differences.
pub(super) type Tone = [i32; 3];

/// Of what the parts of a color are counted.
pub(super) const WHOLE: i32 = 10_000;

/// A color as stored: Y, E and S in ten thousandths, as the screen shows it.
fn color(&[y, e, s, _]: &[u16; 4], form: Form) -> Color {
    let yes = [y, e, s].map(u16::cast_signed);
    match form {
        Form::Star | Form::Short | Form::Words => palette::shown(yes),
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
    /// What both are drawn in on the screen.
    pub ruling: Color,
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
    /// Of a document of Star's or an older ViewPoint's, black on white.
    fn older([a, b, c, d]: [u16; 4], colors: &[Color]) -> Result<Style> {
        let style = Style::read(&[a, b & 0x7FFE, c & 0x7FFE, d, 1, 0x8000, 0, 0, 0, 0, 0], colors)?;
        Ok(Style { ruling: style.color, ..style })
    }

    fn read(words: &[u16], colors: &[Color]) -> Result<Style> {
        // The first bit of a color's word is another flag.
        let color = |at: usize| Ok(colors.get(usize::from(word(words, at)? & 0x7FFF)).copied().unwrap_or(BLACK));
        const TRANSPARENT: u16 = 0x8000;
        let [look, flags] = [word(words, 0)?, word(words, 3)?];
        // What a revision took out is struck through, what it put in has two
        // lines under it.
        const TAKEN_OUT: u16 = 0x2000;
        const PUT_IN: u16 = 0x8000;
        const DOUBLE: u16 = 0x4000;
        const REVISED: Color = [255, 6, 5];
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
            underline: match (flags & (DOUBLE | PUT_IN) != 0, look & 0x10 != 0) {
                (true, _) => Underline::Double,
                (false, true) => Underline::Single,
                (false, false) => Underline::None,
            },
            strikeout: look & 8 != 0 || flags & TAKEN_OUT != 0,
            ruling: if flags & (TAKEN_OUT | PUT_IN) != 0 { REVISED } else { color(4)? },
            language: word(words, 10)?,
        })
    }
}

/// One place in the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Item {
    /// A character of `Text::styles` and, for the one that begins a
    /// paragraph, `Text::paragraphs`.
    /// `fresh` if a page of the text's segment begins with it, on Star any run.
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
    /// An anchor of Star's on which nothing hangs.
    Bare,
    Other,
}

/// A link of Star's to another document, which shows as a box in the text, with a
/// question mark in it or, if there is nothing at its end, an exclamation mark.
/// No text has these characters itself.
pub(super) const LINK: u16 = 0xFF3F;
pub(super) const DEAD_LINK: u16 = 0xFF21;
/// Beginning of a paragraph.
pub(super) const NEW_PARAGRAPH: u16 = 0x1D;
/// A new line in the same paragraph.
pub(super) const NEW_LINE: u16 = 0x0D;
pub(super) const TAB: u16 = 0x09;
/// A tab that the paragraph's further lines begin at too.
pub(super) const PARAGRAPH_TAB: u16 = 0x89;
pub(super) const PAGE_NUMBER: u16 = 0x87;

/// How long a point is on paper, in lines of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scale {
    /// 35 micas, as on Star and in documents that say so.
    Whole,
    /// A 72nd of an inch.
    Exact,
}

impl Scale {
    fn of(form: Form) -> Scale {
        match form {
            Form::Star => Scale::Whole,
            Form::Short | Form::Words | Form::Bytes => Scale::Exact,
        }
    }

    /// Micas in a thousand points.
    fn micas_in_1000(self) -> i64 {
        match self {
            Scale::Whole => 35_000,
            Scale::Exact => 35_277,
        }
    }

    pub fn micas(self, points: i32) -> i32 {
        (i64::from(points) * self.micas_in_1000() / 1000) as i32
    }

    pub fn points(self, micas: i32) -> i32 {
        (i64::from(micas) * 1000 / self.micas_in_1000()) as i32
    }
}

pub(super) struct Text {
    pub form: Form,
    pub scale: Scale,
    pub edition: Edition,
    pub items: Vec<Item>,
    pub styles: Vec<Style>,
    /// How many of them the text's own table has.
    pub listed: usize,
    pub paragraphs: Vec<Paragraph>,
    colors: Vec<Color>,
    /// How dark each color prints, in ten thousandths.
    tones: Vec<Tone>,
    blocks: HashMap<Ref, usize>,
    /// The frames that hang on anchors, by the place after each.
    frames: HashMap<usize, Ref>,
}

/// How the tables tell where something is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    /// Star 5: as ViewPoint 1, but every mark's record tells what it is.
    Star,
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
            ..=4 => Form::Star,
            5 => Form::Short,
            6..10 => Form::Words,
            _ => Form::Bytes,
        }
    }

    /// Whether ViewPoint stored the document, which lays out and prints in a
    /// way of its own, or Star, which it took that from.
    pub fn is_viewpoint(self) -> bool {
        match self {
            Form::Star | Form::Short => true,
            Form::Words | Form::Bytes => false,
        }
    }

    /// The number that begins here.
    fn number(self, words: &[u16], at: usize) -> Result<usize> {
        let word = |at| word(words, at).map(usize::from);
        Ok(match self {
            Form::Star | Form::Short => word(at)?,
            Form::Words => word(at + 1)? << 16 | word(at)?,
            Form::Bytes => word(at)? << 16 | word(at + 1)?,
        })
    }

    /// The word a place is at.
    fn step(self, place: usize) -> usize {
        match self {
            Form::Star | Form::Short | Form::Words => place,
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
            Form::Star | Form::Short => page.get(last(LAST_SHORT)..LAST_SHORT).unwrap_or(&[]).as_rchunks::<3>().1.iter().rev().map(|&[end, look, paragraph]| [end & 0x3FF, end >> 10 & 31, look, paragraph]).collect(),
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
    runs: Runs,
}

/// What a run is.
const CHARACTERS: u16 = 0;
const BEGIN: u16 = 1;
const END: u16 = 2;
const ANCHOR: u16 = 3;
const BLOCK_END: u16 = 8;
const BLOCK_BEGIN: u16 = 31;

/// How the pages of a text have its runs.
#[derive(Debug, Clone, Copy)]
enum Runs {
    /// As its form does.
    Finished(Form),
    /// As Star had them while the text was written.
    Loose,
}

impl Runs {
    fn of(self, page: &[u16]) -> Vec<[u16; 4]> {
        match self {
            Runs::Finished(form) => form.runs(page),
            Runs::Loose => loose_runs(page).unwrap_or_default(),
        }
    }
}

/// The runs of a page of a loose text, in the way a finished one has them.
/// Six bytes at the page's end tell where its tables are: the ends and the
/// styles of the runs, stored from the last one on, where other paragraphs
/// begin, and what some runs are.
fn loose_runs(page: &[u16]) -> Option<Vec<[u16; 4]>> {
    const LAST: usize = 253;
    const NONE: u16 = 0x3FFF;
    const BLOCK_PLACE: u16 = 6;
    const LOOSE_MARK: u16 = 7;
    let [[_, first], [paragraphs, kinds], [large, _]] = <[u16; 3]>::try_from(page.get(LAST..)?).ok()?.map(|at| at.to_be_bytes().map(usize::from));
    let styles = page.get(first..paragraphs)?;
    let paragraphs = page.get(paragraphs..kinds)?;
    let kinds = page.get(kinds..large)?.as_chunks::<2>().0;
    let runs = styles.iter().rev().zip(1..).map(|(&run, number)| {
        // Numbers too great for their bits are in a table of their own.
        let style = match run & 0x7F {
            style @ ..=0x3F => style,
            0x40 => NONE,
            at => page.get(LAST - usize::from(at & 0x3F))?.to_owned(),
        };
        let paragraph = paragraphs.iter().find(|&&p| p >> 8 <= number).map_or(0, |p| p & 0x7F);
        let kind = kinds.iter().find_map(|&[of, kind]| {
            let [from, to] = of.to_be_bytes().map(u16::from);
            (from..=to).contains(&number).then_some((kind >> 10, from == number, to == number))
        });
        let kind = match kind {
            // A block's place in the tree is between two marks.
            Some((BLOCK_PLACE, true, _)) => BLOCK,
            Some((BLOCK_PLACE, _, true)) => BLOCK_BEGIN,
            Some((LOOSE_MARK, ..)) => ANCHOR,
            Some((BLOCK_PLACE, ..)) | None => CHARACTERS,
            Some(_) => BEGIN,
        };
        Some([run >> 7, kind, if style == NONE { 0 } else { style + 1 }, paragraph])
    });
    runs.collect()
}


impl Tables {
    /// Of a text whose tables are on pages of their own, which its first page
    /// lists.
    fn loose(words: &[u16]) -> Result<Tables> {
        const COUNT: usize = 2;
        const LIST: usize = 4;
        let damaged = || DocumentError::Damaged("the text's tables");
        let pages = words.get(LIST..).unwrap_or(&[]).iter().take(word(words, COUNT)?.into());
        let pages = pages.map(|&page| words.get(usize::from(page) * PAGE..(usize::from(page) + 1) * PAGE).ok_or_else(damaged));
        let tables = pages.collect::<Result<Vec<_>>>()?.concat();
        let table = |at: usize| tables.get(word(&tables, at)?.into()..word(&tables, at + 1)?.into()).ok_or_else(damaged);
        // The paragraphs' looks follow one another, and this has their lengths.
        let mut shapes = table(4)?;
        let paragraphs = table(3)?.iter().map(|&len| {
            let (shape, rest) = shapes.split_at_checked(len.into()).ok_or_else(damaged)?;
            shapes = rest;
            Paragraph::read(&later_paragraph(shape))
        });
        let paragraphs = paragraphs.collect::<Result<_>>()?;
        Tables::older(Form::Star, Runs::Loose, paragraphs, table(5)?, table(7)?)
    }

    /// As Star and ViewPoint 1 and 2 had them. Documents were black on white.
    fn older(form: Form, runs: Runs, paragraphs: Vec<Paragraph>, styles: &[u16], order: &[u16]) -> Result<Tables> {
        let colors = vec![[0xFF; 3], BLACK];
        Ok(Tables {
            form,
            paragraphs,
            styles: styles.as_chunks::<5>().0.iter().map(|&[a, b, c, d, _]| Style::older([a, b, c, d], &colors)).collect::<Result<_>>()?,
            colors,
            tones: vec![[WHOLE, 0, 0], [0; 3]],
            runs,
            order: order.as_chunks::<2>().0.iter().map(|&[page, _]| page.into()).collect(),
        })
    }

    fn read(words: &[u16]) -> Result<Tables> {
        let form = Form::of(word(words, 1)?);
        let damaged = || DocumentError::Damaged("the text's tables");
        if matches!(form, Form::Star | Form::Short) {
            let table = |at: usize| words.get(word(words, at)?.into()..word(words, at + 1)?.into()).ok_or_else(damaged);
            let shapes = table(18)?;
            // Where each paragraph begins, and where the last one ends.
            let begins = table(17)?;
            let paragraphs = begins.iter().take(begins.len().saturating_sub(1)).map(|&at| Paragraph::read(&later_paragraph(shapes.get(at.into()..).unwrap_or(&[]))));
            return Tables::older(form, Runs::Finished(form), paragraphs.collect::<Result<_>>()?, table(19)?, table(22)?);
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
            runs: Runs::Finished(form),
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
        let tables = match word(&words, 0)? {
            SEAL => Tables::read(&words)?,
            LOOSE_SEAL if zone.is_older() => Tables::loose(&words)?,
            _ => return Err(DocumentError::NotADocument),
        };
        let mut text = Text { form: tables.form, scale: Scale::of(tables.form), edition: Edition::Later, items: Vec::new(), listed: tables.styles.len(), styles: tables.styles, paragraphs: tables.paragraphs, colors: tables.colors, tones: tables.tones, blocks: HashMap::new(), frames: HashMap::new() };
        // The pages of text in their order; there are no more than fit.
        let last = (usize::from(word(&words, 2)?) + usize::from(word(&words, 3)?)).min(words.len() / PAGE);
        let mut run = Run::OneSet(0);
        // The look of a mark whose record comes next, maybe on the next page.
        let mut mark = None;
        for page in tables.order.into_iter().take(last) {
            text.page(&mut run, &mut mark, tables.runs, tables.form, words.get(page * PAGE..(page + 1) * PAGE).ok_or(DocumentError::Damaged("a page of text"))?, zone)?;
        }
        for (at, string) in zone.texts() {
            text.string(*at, string)?;
        }
        Ok(text)
    }

    /// A text of Star's that is a string of its own: characters with their
    /// looks and the paragraphs' between them.
    fn string(&mut self, at: Ref, string: &[u8]) -> Result<()> {
        /// What begins such a look, which its length and its kind follow.
        const LOOK: u8 = 0xFF;
        const PARAGRAPH: u8 = 0xFE;
        const FONT: u8 = 0xFD;
        /// Whether a paragraph is what comes next, looks aside.
        fn begins_paragraph(rest: &[u8]) -> bool {
            match *rest {
                [LOOK, LOOK, len, ..] => rest.get(2 + usize::from(len).max(1)..).is_some_and(begins_paragraph),
                [first, ..] => u16::from(first) == NEW_PARAGRAPH,
                [] => true,
            }
        }
        /// What a text has that does not say.
        const USUAL_FONT: [u16; 4] = [0x0C40, 0x4002, 0x4000, 0];
        const USUAL_PARAGRAPH: [u8; 15] = [15, PARAGRAPH, 0, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0, 0x90];
        self.items.push(Item::Block);
        self.blocks.insert(at, self.items.len());
        let mut set = Run::OneSet(0);
        let mut style = self.style(USUAL_FONT)?;
        let mut paragraph = self.paragraph(&USUAL_PARAGRAPH)?;
        let mut rest = string;
        while let Some(&first) = rest.first() {
            if let &[LOOK, LOOK, len, kind, ..] = rest {
                let look = rest.get(2..2 + usize::from(len)).filter(|look| look.len() >= 2).ok_or(DocumentError::Damaged("a look in a text"))?;
                match kind {
                    // One inside a paragraph changes nothing.
                    PARAGRAPH if begins_paragraph(&rest[2 + look.len()..]) => paragraph = self.paragraph(look)?,
                    FONT => style = self.style(super::words(&look[2..]).first_chunk().copied().unwrap_or(USUAL_FONT))?,
                    _ => {}
                }
                rest = &rest[2 + look.len()..];
                continue;
            }
            // The character set is chosen by two bytes.
            let one = rest.len().min(if first == LOOK { 2 } else { 1 });
            self.characters(&mut set, &rest[..one], style, paragraph);
            rest = &rest[one..];
        }
        self.items.push(Item::End);
        Ok(())
    }

    /// The number of a look among the document's, counted from 1.
    fn style(&mut self, words: [u16; 4]) -> Result<u16> {
        let style = Style::older(words, &self.colors)?;
        Ok(number(&mut self.styles, style))
    }

    fn paragraph(&mut self, bytes: &[u8]) -> Result<u16> {
        let whole: Vec<u8> = bytes.iter().copied().chain([0]).collect();
        let paragraph = Paragraph::read(&later_paragraph(&super::words(&whole)))?;
        Ok(number(&mut self.paragraphs, paragraph))
    }

    fn page(&mut self, set: &mut Run, mark: &mut Option<Waiting>, runs: Runs, form: Form, page: &[u16], zone: &Zone) -> Result<()> {
        let bytes: Vec<u8> = page.iter().flat_map(|w| w.to_be_bytes()).collect();
        let (mut begin, before) = (0, self.items.len());
        for [end, kind, style, paragraph] in runs.of(page) {
            let end = usize::from(end);
            let run = bytes.get(begin..end).ok_or(DocumentError::Damaged("a run of text"))?;
            begin = end;
            let kind = kind & 0x7FFF;
            match (kind, form) {
                // A run without a style is the record of the mark before it.
                (CHARACTERS, Form::Star) if style == 0 => {
                    // It can go on in the next page of text.
                    if let Some(known) = mark.as_mut() {
                        known.record.extend_from_slice(run);
                    }
                    if let Some(whole) = mark.take_if(|known| known.is_whole()) {
                        self.star_mark(&whole, zone)?;
                    }
                }
                (CHARACTERS, _) if style == 0 => {
                    if let (Some(Waiting { kind: ANCHOR, .. }), &[_, _, high, low, ..]) = (&mark, run) {
                        self.frames.insert(self.items.len(), Ref(u16::from_be_bytes([high, low])));
                    }
                    if let (Some(Waiting { style, paragraph, .. }), Some(string)) = (mark.take(), shown_by(run)) {
                        self.characters(&mut Run::OneSet(0), &zone.string(string)?, style, paragraph);
                    }
                }
                (CHARACTERS, _) => {
                    let first = self.items.len();
                    self.characters(set, run, style, paragraph);
                    if matches!(runs, Runs::Loose) {
                        for item in &mut self.items[first..] {
                            if let Item::Character { code, .. } = item {
                                *code = interim::later(*code);
                            }
                        }
                    }
                    if let (Form::Star, Some(Item::Character { fresh, .. })) = (form, self.items.get_mut(first)) {
                        *fresh = true;
                    }
                }
                (END, _) => self.items.push(Item::End),
                (BLOCK, Form::Star) => {
                    self.items.push(Item::Block);
                    *mark = Some(Waiting::new(kind, style, paragraph));
                }
                (BEGIN | BLOCK_BEGIN | BLOCK_END, Form::Star) => {}
                (ANCHOR, Form::Star) => *mark = Some(Waiting::new(kind, style, paragraph)),
                (BLOCK, _) => {
                    self.items.push(Item::Block);
                    self.blocks.insert(Ref(style), self.items.len());
                }
                _ => {
                    *mark = (style != 0).then(|| Waiting::new(kind, style, paragraph));
                    self.items.push(Item::Mark(if kind == ANCHOR { Mark::Anchor } else { Mark::Other }, style.checked_sub(1)));
                }
            }
        }
        if let Some(Item::Character { fresh, .. }) = self.items.get_mut(before) {
            *fresh = true;
        }
        Ok(())
    }

    /// A mark of Star's, by its record: a block's has where it is in the
    /// tree, all others their length and what they are.
    fn star_mark(&mut self, &Waiting { kind, style, paragraph, ref record }: &Waiting, zone: &Zone) -> Result<()> {
        /// A frame's place in the text: a graphic, text, table or bar chart, or
        /// an equation; the beginning of a page or of pages that look other.
        const ANCHORS: [u8; 6] = [3, 7, 8, 9, 14, 15];
        const LINKED: u8 = 4;
        const UNLINKED: u8 = 10;
        match (kind, record.as_slice()) {
            (BLOCK, &[high, low, ..]) => drop(self.blocks.insert(Ref(u16::from_be_bytes([high, low])), self.items.len())),
            (_, &[_, kind @ (LINKED | UNLINKED), ..]) => {
                let code = if kind == LINKED { LINK } else { DEAD_LINK };
                // Its own third number only counts such marks.
                let paragraph = self.items.iter().rev().find_map(|item| if let Item::Character { paragraph, .. } = item { Some(*paragraph) } else { None });
                self.items.push(Item::Character { code, style: style.saturating_sub(1), paragraph: paragraph.unwrap_or(0), fresh: false });
            }
            (_, &[_, kind, ..]) => {
                let mark = match record.get(2..4) {
                    Some([0, 0]) if ANCHORS.contains(&kind) => Mark::Bare,
                    _ if ANCHORS.contains(&kind) => Mark::Anchor,
                    _ => Mark::Other,
                };
                self.items.push(Item::Mark(mark, style.checked_sub(1)));
                if let Some(string) = shown_by(record).filter(|_| style != 0) {
                    self.characters(&mut Run::OneSet(0), &zone.string(string)?, style, paragraph);
                }
            }
            _ => {}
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

    /// If the last character of a block is a space.
    pub fn ends_with_space(&self, block: Ref) -> bool {
        let last = self.block(block).iter().rfind(|i| matches!(i, Item::Character { .. }));
        matches!(last, Some(Item::Character { code: SPACE, .. }))
    }

    /// The anchors a block ends with, each with the frame that hangs on it.
    pub fn anchors(&self, block: Ref) -> Vec<Option<Ref>> {
        let text = self.block(block);
        let end = self.blocks.get(&block).map_or(0, |begin| begin + text.len());
        let count = text.iter().rev().take_while(|i| matches!(i, Item::Mark(Mark::Anchor | Mark::Bare, _))).count();
        (0..count).map(|n| self.frames.get(&(end - n)).copied()).collect()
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

/// Where something is in a table that it is added to if it is new, counted
/// from 1.
fn number<T: PartialEq>(table: &mut Vec<T>, new: T) -> u16 {
    let at = table.iter().position(|old| *old == new).unwrap_or_else(|| {
        table.push(new);
        table.len() - 1
    });
    u16::try_from(at + 1).unwrap_or(1)
}

/// What begins a block of text.
const BLOCK: u16 = 7;

/// A mark whose record comes after it, and what of the record has come.
struct Waiting {
    kind: u16,
    style: u16,
    paragraph: u16,
    record: Vec<u8>,
}

impl Waiting {
    fn new(kind: u16, style: u16, paragraph: u16) -> Waiting {
        Waiting { kind, style, paragraph, record: Vec::new() }
    }

    /// A block's record is where it is in the tree. All others begin with how
    /// long they are.
    fn is_whole(&self) -> bool {
        let len = if self.kind == BLOCK { 2 } else { self.record.first().copied().map_or(1, usize::from) };
        self.record.len() >= len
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
