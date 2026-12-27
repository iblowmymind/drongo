//! The page tree of Star 5, the Star before ViewPoint. ViewPoint 1 kept
//! its nodes as they are but gave them other classes, as Star's own Object
//! Conversion Utility tells. Tables were given fewer words, and their text,
//! which Star has in the tree, went to the other text.
use super::older::Part;
use super::zone::{Page, Ref};
use super::{word, DocumentError, Result};

/// What the root of a tree of Star's is.
pub(super) const ROOT: u16 = 8;

/// The class ViewPoint gave to a node of this one.
fn class(star: u16) -> u16 {
    match star {
        2 => 27,
        4 => 29,
        5 => 30,
        6 => 2,
        7 => 31,
        9 | 27 => 53,
        10 => 7,
        15 => 11,
        19 => 3,
        20 => 54,
        21 => 35,
        22 => 36,
        23 => 4,
        24 => 6,
        25 => 39,
        26 => 40,
        28 => 43,
        29 => 42,
        32 => 33,
        33 => 44,
        34 => 46,
        35 => 47,
        36 => 48,
        37 => 49,
        38 => 50,
        39 => 51,
        40 => 34,
        41 => 10,
        42 => 12,
        43 => 13,
        44 => 14,
        45 => 15,
        46 => 20,
        47 => 24,
        48 => 25,
        53 => 41,
        55 => 45,
        62 => 19,
        63 => 16,
        64 => 17,
        // One of its own, which none of the later ones may be taken for.
        other => 0x100 | other,
    }
}

/// Gives a node ViewPoint's class, and an equation's parts theirs.
pub(super) fn rename(words: &mut [u16], at: Ref) -> Result<()> {
    const EQUATION: u16 = 43;
    /// Star draws a curve whose line has no pattern like one with a solid line.
    const CURVE: u16 = 32;
    const LINE: u16 = 13;
    const PATTERN: u16 = 0xF000;
    const SOLID: u16 = 0x1000;
    /// They have a character where others name their parts.
    const LETTER: u16 = 10;
    const SIGN: u16 = 48;
    /// Where a frame, a whole equation and its parts name what is in them.
    const HELD: usize = 12;
    const WHOLE: usize = 7;
    const PART: usize = 4;
    const NEXT: usize = 2;
    let star = word(words, at.0.into())?;
    set(words, at.0, class(star))?;
    if star == CURVE {
        let line = at.0.saturating_add(LINE);
        let looks = word(words, line.into())?;
        if looks & PATTERN == 0 {
            set(words, line, looks | SOLID)?;
        }
    }
    if star != EQUATION {
        return Ok(());
    }
    let mut waiting = vec![(word(words, usize::from(at.0) + HELD)?, WHOLE)];
    let mut left = words.len();
    while let Some((at, held)) = waiting.pop() {
        if at == 0 {
            continue;
        }
        left = left.checked_sub(1).ok_or(DocumentError::Damaged("an equation"))?;
        let node = usize::from(at);
        let star = word(words, node)?;
        set(words, at, class(star))?;
        if !matches!(star, LETTER | SIGN) {
            waiting.push((word(words, node + held)?, PART));
        }
        if held == PART {
            waiting.push((word(words, node + NEXT)?, PART));
        }
    }
    Ok(())
}

fn set(words: &mut [u16], at: u16, class: u16) -> Result<()> {
    *words.get_mut(usize::from(at)).ok_or(DocumentError::Damaged("the page tree"))? = class;
    Ok(())
}

/// The length and the parts of the nodes of a table, which stand elsewhere
/// in Star's. All others are ViewPoint 1's.
pub(super) fn parts(class: u16) -> Option<(usize, &'static [Part])> {
    Some(match class {
        44 => (12, &[(0, 0, 2), (3, 4, 4), (11, 8, 2), (7, 10, 1), (10, 11, 1)]),
        46 => (22, &[(0, 0, 2), (3, 4, 4), (12, 8, 1), (7, 20, 1), (10, 21, 1)]),
        47 => (20, &[(0, 0, 2), (3, 4, 10), (15, 16, 1), (14, 17, 1), (13, 18, 1), (16, 19, 1)]),
        48 => (18, &[(0, 0, 2), (3, 4, 4), (9, 9, 1), (8, 10, 1), (7, 12, 1), (10, 13, 1)]),
        49 => (12, &[(0, 0, 2), (3, 4, 4), (7, 8, 1), (10, 9, 1), (11, 10, 1)]),
        50 => (18, &[(0, 0, 2), (3, 4, 10), (17, 16, 1)]),
        51 => (10, &[(0, 0, 2), (3, 4, 4), (11, 8, 1)]),
        _ => return None,
    })
}

/// The classes with text of their own in the tree, and where they tell of it:
/// that there is one, where it is, the bytes there are for it and those it
/// takes.
const fn told(star: u16) -> Option<usize> {
    match star {
        27 => Some(14),
        35 => Some(18),
        38 => Some(19),
        _ => None,
    }
}

/// The bytes of a node's own text, by the node's class in the tree.
pub(super) fn text(words: &[u16], at: Ref) -> Result<Option<Vec<u8>>> {
    let node = usize::from(at.0);
    let Some(told) = told(word(words, node)?) else { return Ok(None) };
    let [kind, begin, _, len] = [0, 1, 2, 3].map(|i| word(words, node + told + i));
    if kind? == 0 {
        return Ok(None);
    }
    let (begin, len) = (usize::from(begin?), usize::from(len?));
    let bytes = words.get(begin..begin + len.div_ceil(2)).ok_or(DocumentError::Damaged("a text"))?;
    Ok(Some(bytes.iter().flat_map(|w| w.to_be_bytes()).take(len).collect()))
}

/// The pages, each naming the next. A tabular form may have none.
pub(super) fn pages(words: &[u16], root: usize) -> Result<Vec<Page>> {
    const FIRST: usize = 6;
    const NEXT: usize = 2;
    const NUMBER: usize = 13;
    let mut pages = Vec::new();
    let mut at = word(words, root + FIRST)?;
    while at != 0 {
        if pages.len() >= words.len() {
            return Err(DocumentError::Damaged("the pages"));
        }
        let node = usize::from(at);
        pages.push(Page { at: Ref(at), number: word(words, node + NUMBER)? });
        at = word(words, node + NEXT)?;
    }
    Ok(pages)
}
