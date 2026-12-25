//! What the software keeps beside a document, in an attribute of its file:
//! a record for each part of the editor that has something to keep.

use crate::illustration::Detail;

/// Where the records begin.
const FIRST: usize = 18;
/// The number of the record that Pro Illustrator keeps.
const ILLUSTRATIONS: u16 = 13;

/// The record with this number. Each has its number and how many pairs of
/// words follow.
fn record(words: &[u16], number: u16) -> Option<&[u16]> {
    let mut rest = words.get(FIRST..)?;
    while let [found, pairs, after @ ..] = rest {
        let (record, next) = after.split_at_checked(usize::from(*pairs) * 2)?;
        if *found == number {
            return Some(record);
        }
        rest = next;
    }
    None
}

pub(super) fn detail(words: &[u16]) -> Detail {
    const OUTLINES: u16 = 0x8000;
    match record(words, ILLUSTRATIONS).and_then(|r| r.get(7)) {
        Some(flags) if flags & OUTLINES != 0 => Detail::Outlines,
        _ => Detail::Whole,
    }
}
