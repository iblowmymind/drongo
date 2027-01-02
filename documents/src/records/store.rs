//! The store inside of a Base View: its blocks, their items, and the order
//! the records have in each view.

use super::super::{word, words, DocumentError, Result, PAGE};

/// A block is one or more of these pages.
const WORDS: usize = 512;
/// The most items that are read.
const MOST_ITEMS: usize = 200_000;
/// In place of a block's number: there is none.
const NONE: u16 = 0xFFFF;

/// How the store counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// ViewPoint 1 and 2.0: in words.
    Words,
    /// Later software: in pairs of words, the low one first.
    Pairs,
}

impl Form {
    /// The word where the number at an index is.
    pub fn at(self, index: usize) -> usize {
        match self {
            Form::Words => index,
            Form::Pairs => 2 * index,
        }
    }

    /// One of the numbers something begins with. The later software leaves
    /// anything in the high word where a number is always small.
    pub fn number(self, words: &[u16], index: usize) -> Result<usize> {
        word(words, self.at(index)).map(usize::from)
    }
}

/// What a block holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Tables,
    Views,
    Records,
    Filters,
}

/// What an item of the records' blocks is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Record,
    Fields,
    /// A filter, a sorted order and what else belongs to a view.
    Other,
}

/// Where an item is: its block and its number in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Place {
    pub block: u16,
    pub item: u16,
}

#[derive(Debug, Clone, Copy)]
pub struct Item<'a> {
    pub place: Place,
    pub sort: Sort,
    pub words: &'a [u16],
    /// The words from its beginning to the end of its block.
    pub rest: &'a [u16],
}

pub struct Store {
    pub form: Form,
    words: Vec<u16>,
}

/// A block's head.
struct Block<'a> {
    part: Part,
    items: usize,
    before: u16,
    next: u16,
    words: &'a [u16],
}

impl Store {
    pub fn open(bytes: &[u8]) -> Result<Store> {
        // Other software than GlobalView for X puts a page before it.
        for start in [PAGE, 0] {
            let words = words(bytes.get(start..).unwrap_or_default());
            for form in [Form::Words, Form::Pairs] {
                let store = Store { form, words: words.clone() };
                let first = store.block(0).filter(|block| block.part == Part::Tables && block.before == NONE && block.items > 0);
                if first.is_some_and(|block| store.item(&block, 0, 0).is_some()) {
                    return Ok(store);
                }
            }
        }
        Err(DocumentError::NotADocument)
    }

    pub fn at(&self, place: Place) -> Option<Item<'_>> {
        self.item(&self.block(place.block)?, place.block, place.item)
    }

    fn block(&self, number: u16) -> Option<Block<'_>> {
        let words = self.words.get(usize::from(number) * WORDS..)?;
        let head = |at: usize| words.get(at + match self.form { Form::Words => 0, Form::Pairs => 1 }).copied();
        let first = head(1)?;
        let part = match first & 15 {
            0 => Part::Tables,
            1 => Part::Views,
            2 => Part::Records,
            3 => Part::Filters,
            _ => return None,
        };
        let pages = usize::from(first >> 12);
        let words = words.get(..pages * WORDS)?;
        Some(Block { part, items: (first >> 4 & 0xFF).into(), before: head(3)?, next: head(4)?, words })
    }

    fn item<'a>(&self, block: &Block<'a>, number: u16, item: u16) -> Option<Item<'a>> {
        /// It was moved or deleted.
        const GONE: u16 = 0x8000;
        let (head, each) = match self.form {
            Form::Words => (5, 3),
            Form::Pairs => (6, 4),
        };
        let entry = block.words.get(head + each * usize::from(item)..)?;
        let &[flags, .., at, len] = entry.get(..each)? else { return None };
        let rest = block.words.get(usize::from(at)..)?;
        let words = rest.get(..len.into())?;
        let sort = match flags >> 12 {
            0 => Sort::Record,
            4 => Sort::Fields,
            _ => Sort::Other,
        };
        let begins = usize::from(at) >= head + each * block.items;
        (flags & GONE == 0 && begins && len > 0).then_some(Item { place: Place { block: number, item }, sort, words, rest })
    }

    fn block_items<'a>(&'a self, number: u16, block: Block<'a>) -> impl Iterator<Item = Item<'a>> {
        (0..block.items as u16).filter_map(move |item| self.item(&block, number, item))
    }

    /// The items of a part, block by block as they are chained.
    pub fn items(&self, part: Part) -> impl Iterator<Item = Item<'_>> {
        let first = self.blocks().find(|(_, block)| block.part == part && block.before == NONE).map(|(number, _)| number);
        let mut left = self.words.len() / WORDS;
        let chain = std::iter::successors(first, move |&number| {
            left = left.checked_sub(1)?;
            self.block(number).map(|block| block.next).filter(|&next| next != NONE)
        });
        chain.filter_map(move |number| Some((number, self.block(number).filter(|block| block.part == part)?)))
            .flat_map(|(number, block)| self.block_items(number, block))
            .take(MOST_ITEMS)
    }

    /// The items of all tables. One that grew may be in a block by itself.
    fn tables(&self) -> impl Iterator<Item = Item<'_>> {
        self.blocks().filter(|(_, block)| block.part == Part::Tables).flat_map(|(number, block)| self.block_items(number, block))
    }

    fn blocks(&self) -> impl Iterator<Item = (u16, Block<'_>)> {
        let mut at = 0u16;
        std::iter::from_fn(move || {
            while usize::from(at) * WORDS < self.words.len() {
                let number = at;
                let block = self.block(at);
                let pages = block.as_ref().map_or(1, |block| (block.words.len() / WORDS).max(1));
                at = at.checked_add(pages as u16)?;
                if let Some(block) = block {
                    return Some((number, block));
                }
            }
            None
        })
    }
}

/// The order of a view's records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// Those that pass the view's filter, sorted.
    Sorted(Vec<Place>),
    /// As they are stored, how many pass the view's filter, and where it is.
    Stored { count: usize, filter: Option<Place> },
}

/// The orders of all views, the Base View's first. The table that says
/// where they are has a description of the records, then one for each view.
pub fn orders(store: &Store) -> Vec<Order> {
    /// The first byte of the table of the records; there is another one of
    /// the filters.
    const RECORDS: u16 = 0x22;
    let Some(table) = store.tables().find(|item| item.words.first().is_some_and(|word| word >> 8 == RECORDS)) else { return Vec::new() };
    let (form, words) = (store.form, table.words);
    let head = match form {
        Form::Words => 29,
        Form::Pairs => 27,
    };
    let mut at = form.at(head + 1);
    let count = form.number(words, head).unwrap_or(0);
    (0..count.min(super::MOST_VIEWS)).map_while(|_| {
        let own = words.get(at..)?;
        at += form.number(own, 0).ok().filter(|&len| len > 0)?;
        // Behind the length: the view's number, its filter's place, and so on.
        let (filter, count, first) = match form {
            Form::Words => (4, 8, 17),
            Form::Pairs => (6, 10, 20),
        };
        let filter = own.get(filter..filter + 2).filter(|place| place[0] != NONE).map(|place| Place { block: place[0], item: place[1] });
        let first = word(own, first).ok().filter(|&first| first != NONE);
        let sorted = first.and_then(|first| sorted(store, first));
        Some(sorted.map_or(Order::Stored { count: own.get(count).copied().unwrap_or(0).into(), filter }, Order::Sorted))
    }).collect()
}

/// The records of a sorted order, from its first block on.
fn sorted(store: &Store, first: u16) -> Option<Vec<Place>> {
    let mut places = Vec::new();
    let mut next = first;
    // No order is longer than all blocks.
    for _ in 0..=store.words.len() / WORDS {
        let block = store.block(next).filter(|block| block.part == Part::Records)?;
        let words = store.item(&block, next, 0)?.rest;
        let (count, begins) = match store.form {
            Form::Words => (4, 5),
            Form::Pairs => (10, 12),
        };
        for index in 0..usize::from(*words.get(count)?).min(WORDS) {
            let entry = words.get(usize::from(*words.get(begins + store.form.at(index))?)..)?;
            // An entry says how many parts it has and where the second one
            // and those behind it begin. The last one is the record's
            // number and its place.
            let last = match store.form {
                Form::Words => {
                    let parts = entry.first()? >> 8;
                    let byte = usize::from(parts.checked_sub(1)?);
                    entry.get(byte / 2)?.to_be_bytes()[byte % 2].into()
                }
                Form::Pairs => usize::from(*entry.get(store.form.at(usize::from(entry.first()?.checked_sub(1)?)))?),
            };
            places.push(Place { block: *entry.get(last + 2)?, item: *entry.get(last + 3)? });
        }
        let after = match store.form {
            Form::Words => 3,
            Form::Pairs => 8,
        };
        next = *words.get(after)?;
        if next == NONE {
            return Some(places);
        }
        if places.len() > super::MOST_RECORDS {
            return None;
        }
    }
    None
}
