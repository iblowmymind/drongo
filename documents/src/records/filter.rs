//! What a view leaves out: the filter of a view that has never been sorted.
//! List Manager stores those of sorted views' records instead.

use super::super::sheet::Decimal;
use super::super::{word, DocumentError, Result};
use super::store::Form;
use super::value::{decimal, Stored};
use super::{part, text_codes};
use std::cmp::Ordering;
use std::ops::Range;

/// The most parts of a filter.
const MOST_PARTS: usize = 2000;
/// Where "anything" is meant in a text that is looked for.
const ANYTHING: u16 = 0xF0E3;

/// What a record has to be for a view to show it.
#[derive(Debug, Clone, PartialEq)]
pub enum Filter {
    Both(Box<Filter>, Box<Filter>),
    Either(Box<Filter>, Box<Filter>),
    Not(Box<Filter>),
    Field { field: usize, test: Test, outside: bool },
    Always(bool),
}

/// What a field has to be like.
#[derive(Debug, Clone, PartialEq)]
pub enum Test {
    /// Any text at all.
    SomeText,
    Like(Vec<u16>),
    /// From the first to the second text, either of which may be empty.
    Texts(Vec<u16>, Vec<u16>),
    Amounts(Decimal, Decimal),
    Dates(Range<u32>),
}

impl Filter {
    /// Reads one. Only the later form's is known.
    pub fn read(form: Form, words: &[u16]) -> Result<Filter> {
        match form {
            Form::Pairs => read(words, 0, &mut { MOST_PARTS }),
            Form::Words => Err(DocumentError::Damaged("a filter of ViewPoint 2.0")),
        }
    }

    pub fn passes(&self, record: &[Stored]) -> bool {
        match self {
            Filter::Both(a, b) => a.passes(record) && b.passes(record),
            Filter::Either(a, b) => a.passes(record) || b.passes(record),
            Filter::Not(a) => !a.passes(record),
            Filter::Always(passes) => *passes,
            Filter::Field { field, test, outside } => match record.get(*field) {
                // What has nothing is outside of everything.
                None | Some(Stored::Nothing) => *outside,
                Some(stored) => test.holds(stored) != *outside,
            },
        }
    }
}

impl Test {
    fn holds(&self, stored: &Stored) -> bool {
        match (self, stored) {
            (Test::SomeText, Stored::Text(text)) => !text.is_empty(),
            (Test::Like(like), Stored::Text(text)) => is_like(text, like),
            (Test::Texts(low, high), Stored::Text(text)) => {
                let begins = low.is_empty() || order(text, low).is_ge();
                // The last text may end with "anything".
                begins && (high.is_empty() || order(text, high).is_le() || is_like(text, high))
            }
            (Test::Amounts(low, high), Stored::Amount(amount)) => amount.against(*low).is_ge() && amount.against(*high).is_le(),
            (Test::Dates(dates), Stored::Date { .. }) => stored.day().is_some_and(|day| dates.contains(&day)),
            _ => false,
        }
    }
}

/// A part of a filter, which stands before the parts it is made of.
fn read(words: &[u16], at: usize, left: &mut usize) -> Result<Filter> {
    *left = left.checked_sub(1).ok_or(DocumentError::TooLarge)?;
    let number = |index: usize| word(words, at + 2 * index).map(usize::from);
    let mut inner = |index: usize| {
        let next = number(index)?;
        if next <= at { Err(DocumentError::Damaged("a filter is part of itself")) } else { read(words, next, left).map(Box::new) }
    };
    Ok(match number(0)? {
        0 => Filter::Both(inner(1)?, inner(2)?),
        1 => Filter::Either(inner(1)?, inner(2)?),
        2 => Filter::Not(inner(1)?),
        4 => field(words, word(words, number(1)?)?.into(), number(2)?, number(3)?)?,
        5 => Filter::Always(true),
        6 => Filter::Always(false),
        // 3 asks for the groups within a record, which are not shown.
        _ => return Err(DocumentError::Damaged("a filter of a kind that is not known")),
    })
}

/// What is asked of a field. Behind how many bytes it has comes what is
/// looked for, which begins with whether it must not be so.
fn field(words: &[u16], field: usize, kind: usize, at: usize) -> Result<Filter> {
    let bytes = usize::from(word(words, at)?);
    if bytes == 0 {
        return Ok(Filter::Always(true));
    }
    let own = part(words, at + 2, at + 2 + bytes.div_ceil(2))?;
    let first = word(own, 0)?;
    let day = |at: usize| Ok::<_, DocumentError>(u32::from(word(own, at + 1)?) << 16 | u32::from(word(own, at)?));
    let (outside, test) = match kind {
        2 => {
            const OUTSIDE: u16 = 0x8000;
            let (low, high) = (usize::from(word(own, 1)?), usize::from(word(own, 2)?));
            let text: Vec<u8> = own[3..].iter().flat_map(|word| word.to_be_bytes()).collect();
            let text = |from: usize, to: usize| text.get(from..to).map(text_codes).ok_or(DocumentError::Damaged("a filter's text is too short"));
            let test = match first & !OUTSIDE {
                _ if low == 0 && high == 0 => Test::SomeText,
                0 => Test::Like(text(0, low)?),
                _ => Test::Texts(text(0, low)?, text(low, low + high)?),
            };
            (first & OUTSIDE != 0, test)
        }
        3 => {
            let amount = |at: usize| Ok::<_, DocumentError>(decimal(part(own, at, at + 4)?));
            let all = Decimal::new(false, 511, u64::MAX);
            (first != 0, Test::Amounts(amount(1)?.unwrap_or(all.negated()), amount(5)?.unwrap_or(all)))
        }
        4 => (first != 0, Test::Dates(day(1)?..day(3)?.saturating_add(1))),
        _ => return Err(DocumentError::Damaged("a filter of a field of no kind")),
    };
    Ok(Filter::Field { field, test, outside })
}

/// Small and capital letters are the same.
fn small(code: u16) -> u16 {
    match code {
        // Latin and Greek letters.
        0x0041..=0x005A | 0x2641..=0x265C => code + 0x20,
        // Russian letters.
        0x2721..=0x2741 => code + 0x30,
        _ => code,
    }
}

fn order(text: &[u16], other: &[u16]) -> Ordering {
    text.iter().map(|&code| small(code)).cmp(other.iter().map(|&code| small(code)))
}

/// Whether a text is the one looked for, in which "anything" stands for any
/// letters or none.
fn is_like(text: &[u16], like: &[u16]) -> bool {
    let (mut at, mut next) = (0, 0);
    // Where the last "anything" was, and how far it reaches.
    let mut anything = None;
    while at < text.len() {
        match like.get(next) {
            Some(&ANYTHING) => {
                anything = Some((next, at));
                next += 1;
            }
            Some(&code) if small(code) == small(text[at]) => {
                at += 1;
                next += 1;
            }
            _ => {
                let Some((from, reached)) = anything else { return false };
                anything = Some((from, reached + 1));
                at = reached + 1;
                next = from + 1;
            }
        }
    }
    like[next..].iter().all(|&code| code == ANYTHING)
}
