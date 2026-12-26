//! The drawings of Pro Illustrator 2 in ViewPoint 2's documents, turned into
//! the later form. Each has a segment of its own, a small store like the
//! page tree's; its lists are the same, but lead on by one word where the
//! later ones take two, and what a look is made of is packed closer.
use super::illustration::{damaged, SEAL};
use super::{word, Result};
use std::collections::HashSet;

/// How such a store begins.
const STORE: u16 = 0xA72E;
/// The segment of the first drawing; the others follow it.
const FIRST: u16 = 8;
/// More words than any drawing has.
const MOST: usize = 1 << 20;

/// The number of the drawing in a segment that begins like this.
pub(super) fn number(segment: u16, words: &[u16]) -> Option<u16> {
    let store = Store(words);
    let sealed = || store.start(word(words, 3).ok()?).ok().filter(|&root| word(words, root).ok() == Some(SEAL));
    (words.first() == Some(&STORE)).then(sealed)?;
    segment.checked_sub(FIRST)
}

/// Where things are in one.
#[derive(Clone, Copy)]
struct Store<'a>(&'a [u16]);

impl Store<'_> {
    /// Where the words of a part begin.
    fn start(self, at: u16) -> Result<usize> {
        /// The words of a part of the store that one reference reaches.
        const REACH: usize = 1 << 13;
        let parts = word(self.0, 7)?;
        if !parts.is_power_of_two() {
            return Err(damaged());
        }
        let part = at & (parts - 1);
        Ok(usize::from(part) * REACH + usize::from((at - part) >> 3) + 1)
    }
}

struct Turning<'a> {
    old: Store<'a>,
    new: Vec<u16>,
    seen: HashSet<u16>,
}

/// The words of the drawing as the later software would have them.
pub(super) fn later(words: &[u16]) -> Result<Vec<u16>> {
    let old = Store(words);
    let frame = old.start(word(words, old.start(word(words, 3)?)? + 2)?)?;
    const HEAD: usize = 46;
    /// Of a grid only the axes are shown.
    const AXES: u16 = 0x4000;
    /// A drawing has a pin if it has a grid.
    const NO_GRID: u16 = 4;
    const PINNED: u16 = 0x8000;
    let mut turning = Turning { old, new: vec![0; HEAD], seen: HashSet::new() };
    turning.copy(frame + 3, 24, 2)?;
    turning.copy(frame + 6, 28, 12)?;
    turning.copy(frame + 32, 4, 4)?;
    turning.copy(frame + 50, 22, 1)?;
    turning.new[44] = AXES;
    if turning.word(frame + 2)? != NO_GRID {
        turning.new[43] = PINNED;
    }
    turning.list(word(words, frame)?, 0, 0, Turning::form)?;
    Ok(turning.new)
}

impl Turning<'_> {
    fn word(&self, at: usize) -> Result<u16> {
        word(self.old.0, at)
    }

    fn copy(&mut self, from: usize, to: usize, len: usize) -> Result<()> {
        let words = self.old.0.get(from..from + len).ok_or_else(damaged)?;
        self.new.get_mut(to..to + len).ok_or_else(damaged)?.copy_from_slice(words);
        Ok(())
    }

    /// Room for so many words, and a link to it.
    fn room(&mut self, link: usize, len: usize) -> Result<usize> {
        let at = self.new.len();
        if at + len > MOST {
            return Err(damaged());
        }
        self.new.resize(at + len, 0);
        self.new[link..link + 2].copy_from_slice(&[at as u16, (at >> 16) as u16]);
        Ok(at)
    }

    /// Takes over what follows one another from here on: `next` is where
    /// each names the one after it, `one` takes over one and returns where
    /// it is now.
    fn list(&mut self, first: u16, link: usize, next: usize, one: impl Fn(&mut Self, usize, usize) -> Result<usize>) -> Result<()> {
        let (mut from, mut link) = (first, link);
        while from != 0 {
            if !self.seen.insert(from) {
                return Err(damaged());
            }
            let at = self.old.start(from)?;
            link = one(self, at, link)?;
            from = self.word(at + next)?;
        }
        Ok(())
    }

    fn form(&mut self, at: usize, link: usize) -> Result<usize> {
        const LENGTH: usize = 19;
        let to = self.room(link, LENGTH)?;
        let kind = self.word(at + 4)?;
        self.new[to + 6] = kind;
        self.list(self.word(at + 1)?, to + 2, 0, Turning::look)?;
        match kind & 0xF {
            0 => self.copy(at + 5, to + 7, 4)?,
            1 | 2 => self.copy(at + 5, to + 7, 8)?,
            3 | 8 => self.copy(at + 5, to + 7, 12)?,
            4 => {
                self.copy(at + 5, to + 7, 4)?;
                self.list(self.word(at + 9)?, to + 11, 5, Turning::edge)?;
            }
            5 => self.list(self.word(at + 5)?, to + 7, 5, Turning::edge)?,
            6 => self.list(self.word(at + 5)?, to + 7, 0, Turning::form)?,
            7 => self.list(self.word(at + 6)?, to + 7, 0, Turning::form)?,
            10 | 11 => self.copy(at + 5, to + 7, 9)?,
            _ => {}
        }
        Ok(to)
    }

    fn edge(&mut self, at: usize, link: usize) -> Result<usize> {
        const LENGTH: usize = 20;
        let to = self.room(link, LENGTH)?;
        self.copy(at, to + 2, 4)?;
        let kind = self.word(at + 6)?;
        self.new[to + 6] = kind;
        self.copy(at + 7, to + 7, match kind & 0xF {
            1 => 6,
            2 => 8,
            3 => 13,
            _ => 0,
        })?;
        Ok(to)
    }

    fn look(&mut self, at: usize, link: usize) -> Result<usize> {
        const LENGTH: usize = 11;
        let to = self.room(link, LENGTH)?;
        let head = self.word(at + 1)?;
        let bits = head >> 8 & 0xF;
        self.new[to + 2] = head & 0xF000 | bits;
        match head >> 12 {
            // Whether it prints.
            0 => self.new[to + 3] = head << 8 & 0xC000,
            1 => {
                self.new[to + 3] = head << 4 & 0xFF00;
                self.copy(at + 2, to + 4, 3)?;
            }
            2 => {
                self.copy(at + 2, to + 3, 2)?;
                self.copy(at + 5, to + 7, 1)?;
                let dashes = self.word(at + 4)?;
                if dashes != 0 {
                    // The number of dashes and their lengths.
                    const ENTRY: usize = 5;
                    let dashes = self.old.start(dashes)?;
                    let len = 2 + ENTRY * usize::from(self.word(dashes + 1)?);
                    let new = self.room(to + 5, len)?;
                    self.copy(dashes, new, len)?;
                }
            }
            3 => self.copy(at + 2, to + 3, 5)?,
            4 => {
                self.copy(at + 2, to + 3, 1)?;
                self.copy(at + 3, to + 6, 2)?;
            }
            // The margins of a text have another number.
            7 => {
                self.new[to + 2] = 6 << 12;
                self.copy(at + 2, to + 3, 8)?;
            }
            // How a text grows does not show.
            _ => self.new[to + 2] = 5 << 12,
        }
        Ok(to)
    }
}
