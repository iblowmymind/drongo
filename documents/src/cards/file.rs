//! The database a stack of cards is stored in: areas of units, each a few
//! words that name others by their area and number.

use super::super::xchar;
use std::cell::Cell;
use super::super::{long, word, words, DocumentError, Result, PAGE};

/// The words of a page.
const WORDS: usize = PAGE / 2;
/// What the table of areas and each area begin with.
const TABLE: u16 = 0x226F;
const AREA: u16 = 0x226C;
/// The area that has no units, but the items that cards can have.
const ITEMS: usize = 2;
/// The words of an entry in the table of areas, and in an area's own.
const ENTRY: usize = 6;

/// Where a unit is: its area, and its number there. The first of an area is 1.
pub(super) type Place = (u16, u16);

pub(super) struct File {
    words: Vec<u16>,
    /// The word that the items cards can have begin at.
    items: Option<usize>,
    /// The word each area begins at.
    areas: Vec<Option<usize>>,
    /// The words that may still be taken from it. Anything can name the same
    /// unit, so that a small file could hold any amount.
    left: Cell<usize>,
}

impl File {
    /// `pages` is how many of its last pages are the table's.
    pub fn read(bytes: &[u8], pages: usize) -> Result<File> {
        const COUNT: usize = 4;
        const FIRST: usize = 6;
        const EMPTY: u16 = 0x4000;
        let words = words(bytes);
        let table = (words.len() / WORDS).checked_sub(pages).filter(|_| pages > 0).ok_or(DocumentError::NotADocument)? * WORDS;
        let table = &words[table..];
        let begins = |area: usize| Ok(long(table, FIRST + ENTRY * area)?.checked_mul(WORDS));
        if word(table, 0)? != TABLE || word(table, 1)? != 1 {
            return Err(DocumentError::NotADocument);
        }
        let areas = (0..usize::from(word(table, COUNT)?))
            .map(|area| {
                let at = FIRST + ENTRY * area;
                let is_there = word(table, at + 4)? & EMPTY == 0 && long(table, at + 2)? != 0 && area != ITEMS;
                Ok(begins(area)?.filter(|&at| is_there && words.get(at) == Some(&AREA)))
            })
            .collect::<Result<_>>()?;
        let items = begins(ITEMS)?;
        // A file's units are read a few times each, a small one's any number.
        const TIMES: usize = 16;
        const LEAST: usize = 1 << 20;
        let left = Cell::new(words.len() * TIMES + LEAST);
        Ok(File { words, items, areas, left })
    }

    /// Takes as many words from it as something made of its units has.
    pub fn take(&self, words: usize) -> Result<()> {
        self.left.set(self.left.get().checked_sub(words).ok_or(DocumentError::TooLarge)?);
        Ok(())
    }

    /// The areas that have cards in them: those behind the tables.
    pub fn cards(&self) -> impl Iterator<Item = u16> + '_ {
        const FIRST: u16 = 36;
        (0..).zip(&self.areas).filter(|&(area, at)| area >= FIRST && at.is_some()).map(|(area, _)| area)
    }

    pub fn unit(&self, (area, unit): Place) -> Result<Unit<'_>> {
        const COUNT: usize = 5;
        const DIRECTORY: usize = 8;
        let at = self.areas.get(usize::from(area)).copied().flatten().ok_or(DocumentError::Damaged("an area of its cards"))?;
        let area = &self.words[at..];
        if unit >= word(area, COUNT)? {
            return Err(DocumentError::Damaged("a part of a card"));
        }
        let entry = long(area, DIRECTORY)? + ENTRY * usize::from(unit);
        let (at, len) = (long(area, entry)?, long(area, entry + 2)?);
        let unit = area.get(at..).filter(|_| at != 0).and_then(|unit| unit.get(..len)).ok_or(DocumentError::Damaged("a part of a card"))?;
        self.take(unit.len())?;
        Ok(Unit(unit))
    }

    /// A string, or none where there is none.
    pub fn string(&self, place: Option<Place>) -> Result<Vec<u16>> {
        let Some(place) = place else { return Ok(Vec::new()) };
        let Unit(string) = self.unit(place)?;
        let len = usize::from(word(string, 1)?);
        let bytes: String = string[2..].iter().flat_map(|word| word.to_be_bytes()).take(len).map(char::from).collect();
        Ok(xchar::codes(&bytes).collect())
    }

    /// The name of an item, by its number.
    pub fn item(&self, number: u16) -> Result<Vec<u16>> {
        const FIRST: usize = 8;
        const ITEM: usize = 16;
        const NAMES: u16 = 3;
        let at = self.items.and_then(|items| items.checked_add(FIRST + ITEM * usize::from(number) + 1));
        let name = word(&self.words, at.ok_or(DocumentError::Damaged("an item of its cards"))?)?;
        self.string(Some((NAMES, name)))
    }

    /// The units that a list names.
    pub fn list(&self, place: Option<Place>) -> Result<Vec<Place>> {
        let Some(place) = place else { return Ok(Vec::new()) };
        let list = self.unit(place)?;
        (0..usize::from(list.word(0)?)).filter_map(|n| list.place(2 + 2 * n).transpose()).collect()
    }
}

/// The words of a unit.
#[derive(Clone, Copy)]
pub(super) struct Unit<'a>(&'a [u16]);

impl<'a> Unit<'a> {
    pub fn word(self, at: usize) -> Result<u16> {
        word(self.0, at)
    }

    pub fn long(self, at: usize) -> Result<usize> {
        long(self.0, at)
    }

    pub fn words(self) -> &'a [u16] {
        self.0
    }

    pub fn number(self, at: usize) -> Result<i32> {
        Ok(i32::from(self.word(at)? as i16))
    }

    pub fn spot(self, at: usize) -> Result<(i32, i32)> {
        Ok((self.number(at)?, self.number(at + 1)?))
    }

    pub fn place(self, at: usize) -> Result<Option<Place>> {
        Ok(Some((self.word(at)?, self.word(at + 1)?)).filter(|&(area, _)| area != 0))
    }

    /// What begins at one of its words.
    pub fn from(self, at: usize) -> Result<Unit<'a>> {
        Ok(Unit(self.0.get(at..).ok_or(DocumentError::Damaged("a part of a card"))?))
    }
}
