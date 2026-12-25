//! The workstation's lexicons (US English System Dictionary and the like),
//! which tell where a word may be hyphenated. GlobalView looks a word up
//! while it draws, so without one its lines break elsewhere.
//!
//! A lexicon is a graph of characters stored as bytes: each arc is a
//! character with two flags, followed by its first arc onward or a pointer
//! to it; the next arc from the same place comes after all of that. Between
//! characters there can be arcs of marks, the places to hyphenate.
use super::{word, words, DocumentError, Result};

/// A place where a word may be hyphenated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Point {
    /// Characters before it.
    at: usize,
    /// How bad it is; lower is better.
    rank: usize,
}

/// A lexicon for one language.
pub struct Lexicon {
    bytes: Vec<u8>,
    words: Vec<u16>,
    /// Where each kind of byte ends and the characters begin.
    kinds: [u8; 3],
    graph: usize,
    /// The words of the language, and the names and terms besides.
    entries: [Entry; 2],
}

/// Where a part of the lexicon begins.
struct Entry {
    /// For each first character, where its arc is: three bytes.
    first: usize,
    /// The highest of the marks, and all of them by rank.
    marks: Vec<u8>,
}

/// What an arc's byte is.
enum Arc {
    /// A character, or a mark, with the flags `LAST` and `MORE`.
    Character(u8),
    /// The arcs onward are elsewhere.
    Onward(usize),
}

/// A word may end with this character.
const LAST: u8 = 1;
/// Other characters can stand in this one's place.
const MORE: u8 = 2;
const FLAGS: u8 = LAST | MORE;

/// The longest word looked up.
const LONGEST: usize = 50;
/// The letters that stay on either side of a hyphen.
const LEAST: usize = 2;

const CUT_OFF: DocumentError = DocumentError::Damaged("a lexicon");

impl Lexicon {
    pub const US_ENGLISH: &'static str = "US English";

    pub fn language(&self) -> &'static str {
        const LANGUAGE: usize = 16;
        match self.words.get(LANGUAGE).map_or(0, |w| w & 0xFF) {
            1 => Lexicon::US_ENGLISH,
            2 => "UK English",
            3 => "French",
            4 => "Spanish",
            5 => "German",
            6 => "Italian",
            7 => "Dutch",
            0xA => "Swedish",
            0xB => "Portuguese",
            0xD => "Danish",
            _ => "Unknown Language",
        }
    }

    pub fn open(bytes: &[u8]) -> Result<Lexicon> {
        let words = words(bytes);
        let place = |at: usize| Ok(usize::from(word(&words, at)?));
        let byte = |at: usize| bytes.get(at).copied().ok_or(CUT_OFF);
        const KINDS: usize = 7;
        const GRAPH: usize = 9;
        const PARTS: usize = 21;
        const ROLES: usize = 31;
        // Which part has the language's words, and which its names.
        let roles = place(ROLES)?;
        let entry = |role: usize| {
            let part = place(place(PARTS)? / 2 + usize::from(byte(roles + role)?))? / 2;
            let marks = place(part + 7)?;
            Ok(Entry {
                first: place(part + 1)?,
                marks: match marks {
                    0 => Vec::new(),
                    at => bytes.get(at + 1..at + usize::from(byte(at)?)).ok_or(CUT_OFF)?.to_vec(),
                },
            })
        };
        Ok(Lexicon {
            kinds: [byte(KINDS)?, byte(KINDS + 1)?, byte(KINDS + 2)?],
            graph: place(GRAPH)?,
            entries: [entry(1)?, entry(2)?],
            bytes: bytes.to_vec(),
            words,
        })
    }

    fn byte(&self, at: usize) -> Option<u8> {
        self.bytes.get(self.graph + at).copied()
    }

    /// The arc at a place, and the bytes it takes.
    fn arc(&self, at: usize) -> Option<(Arc, usize)> {
        const SHORT: usize = 6;
        const MIDDLE: usize = 7;
        let table = |header: usize, i: usize| Some(usize::from(*self.words.get(usize::from(*self.words.get(header)?) / 2 + i)?));
        let byte = self.byte(at)?;
        let [short, middle, far] = self.kinds;
        Some(if byte < short {
            (Arc::Onward(table(SHORT, byte.into())?), 1)
        } else if byte < middle {
            (Arc::Onward(table(MIDDLE, usize::from(byte - short) << 8 | usize::from(self.byte(at + 1)?))?), 2)
        } else if byte < far {
            let [high, low] = [self.byte(at + 1)?, self.byte(at + 2)?].map(usize::from);
            (Arc::Onward(usize::from(byte - middle) << 16 | high << 8 | low), 3)
        } else {
            (Arc::Character(byte - far), 1)
        })
    }

    /// The character's arc at a place or where that place points.
    fn follow(&self, at: usize) -> Option<usize> {
        Some(match self.arc(at)?.0 {
            Arc::Character(_) => at,
            Arc::Onward(there) => there,
        })
    }

    /// The next arc that can stand in the place of the one at `at`.
    fn sibling(&self, at: usize) -> Option<usize> {
        let mut at = at + 1;
        let mut open = 1;
        while open > 0 {
            let (arc, len) = self.arc(at)?;
            match arc {
                Arc::Character(c) if c & MORE != 0 => open += 1,
                Arc::Character(_) => {}
                Arc::Onward(_) => open -= 1,
            }
            at += len;
        }
        self.follow(at)
    }

    /// A word as the lexicon's characters, each with the letter it is part
    /// of: capitals and rare letters take several.
    fn encode(&self, letters: &[u16]) -> Option<Vec<(u8, usize)>> {
        const TABLE: usize = 5;
        const FIRST: usize = 22;
        const COUNT: usize = 46;
        /// The character that comes before those of several.
        const PREFIX: usize = 23;
        const NONE: u8 = 0xFF;
        let table = usize::from(*self.words.get(TABLE)?);
        let mut out = Vec::new();
        for (i, letter) in letters.iter().enumerate() {
            let at = letter.checked_sub(*self.words.get(FIRST)?)?;
            if at >= (*self.bytes.get(COUNT)?).into() {
                return None;
            }
            let code = *self.bytes.get(table + usize::from(at)).filter(|&&c| c != NONE)?;
            out.extend(std::iter::repeat_n((*self.bytes.get(PREFIX)?, i), (code & FLAGS).into()));
            out.push((code & !FLAGS, i));
        }
        Some(out)
    }

    fn look_up(&self, letters: &[u16], entry: &Entry) -> Option<Vec<Point>> {
        let word = self.encode(letters)?;
        let first = entry.first + 3 * usize::from(word.first()?.0 >> 2);
        let start = self.bytes.get(first..first + 3)?.iter().fold(0, |at, &b| at << 8 | usize::from(b));
        let highest = entry.marks.first().copied();
        // The marks passed, each with its place in the graph.
        let mut passed: Vec<(usize, Point, usize)> = Vec::new();
        let mut at = Some(start).filter(|&s| s != 0);
        let mut i = 0;
        // Damaged lexicons can lead in a ring.
        for _ in 0..self.bytes.len() {
            let Some(here) = at else {
                // Back to the last mark, to go on without it.
                let (place, _, wanted) = passed.pop()?;
                i = wanted;
                at = self.more(place).and_then(|()| self.sibling(place));
                continue;
            };
            let Some((Arc::Character(c), _)) = self.arc(here) else {
                at = None;
                continue;
            };
            let (wanted, letter) = word[i];
            at = if c & !FLAGS == wanted {
                i += 1;
                if i == word.len() {
                    if c & LAST != 0 {
                        return Some(passed.into_iter().map(|p| p.1).collect());
                    }
                    None
                } else {
                    Some(here + 1).filter(|&n| self.byte(n) != Some(0)).and_then(|n| self.follow(n))
                }
            } else if highest.is_some_and(|h| c & !FLAGS <= h) {
                let rank = entry.marks.iter().skip(1).position(|&m| m == c & !FLAGS)?;
                passed.push((here, Point { at: letter, rank }, i));
                self.follow(here + 1)
            } else {
                self.more(here).and_then(|()| self.sibling(here))
            };
        }
        None
    }

    /// Whether another arc can stand in this one's place.
    fn more(&self, at: usize) -> Option<()> {
        matches!(self.arc(at)?.0, Arc::Character(c) if c & MORE != 0).then_some(())
    }

    /// The letters of a word that stay on the line before a hyphen, of at
    /// most `most`.
    pub(super) fn hyphenate(&self, letters: &[u16], most: usize) -> Option<usize> {
        if letters.len() > LONGEST || letters.len() < 2 * LEAST {
            return None;
        }
        let points = self.spellings(letters).iter().find_map(|word| self.look_up(word, &self.entries[0]))
            .or_else(|| self.spellings(letters).iter().find_map(|word| self.look_up(word, &self.entries[1])))?;
        let end = most.min(letters.len() - LEAST) + 1;
        let mut best: Option<Point> = None;
        for point in points.into_iter().filter(|p| p.at < end) {
            // A later place is worth a rank for each letter still to spare.
            if best.is_none_or(|b| point.rank <= b.rank || point.rank - b.rank + point.at < end) {
                best = Some(point);
            }
        }
        best.map(|p| p.at).filter(|&at| at >= LEAST)
    }

    /// How a word may be written in the lexicon, by its capitals.
    fn spellings(&self, letters: &[u16]) -> Vec<Vec<u16>> {
        let capital = |c: u16| (0x41..=0x5A).contains(&c);
        let small = |c: &u16| if capital(*c) { c + 0x20 } else { *c };
        let lowered = |from: usize| letters.iter().enumerate().map(|(i, c)| if i < from { *c } else { small(c) }).collect::<Vec<_>>();
        let whole = letters.to_vec();
        match (letters.iter().filter(|&&c| capital(c)).count(), letters.first()) {
            (0, _) => vec![whole],
            (n, _) if n == letters.len() => vec![lowered(0), lowered(1), whole],
            (1, Some(&first)) if capital(first) => vec![lowered(0), whole],
            _ => vec![whole],
        }
    }
}
