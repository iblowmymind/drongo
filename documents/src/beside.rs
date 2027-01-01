//! What the software keeps beside a document, in attributes of its file.

use crate::illustration::Detail;
use crate::layout::Sizes;
use crate::text::Scale;

/// The attribute with a record for each part of the editor that has something
/// to keep.
const RECORDS: u32 = 4374;
/// The attribute that says how the document is stored.
const VERSION: u32 = 4376;

/// Where the records begin.
const FIRST: usize = 18;
/// The number of the record that Pro Illustrator keeps.
const ILLUSTRATIONS: u16 = 13;

/// What stands in those attributes. Without them a document is shown whole and
/// with the sizes it was stored with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Beside {
    records: Vec<u16>,
    version: Vec<u16>,
}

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

impl Beside {
    /// `attribute` finds an attribute's value by its number.
    pub fn read(mut attribute: impl FnMut(u32) -> Option<Vec<u16>>) -> Beside {
        let mut value = |number| attribute(number).unwrap_or_default();
        Beside { records: value(RECORDS), version: value(VERSION) }
    }

    pub(super) fn detail(&self) -> Detail {
        const OUTLINES: u16 = 0x8000;
        match record(&self.records, ILLUSTRATIONS).and_then(|r| r.get(7)) {
            Some(flags) if flags & OUTLINES != 0 => Detail::Outlines,
            _ => Detail::Whole,
        }
    }

    /// How long a point is, if the document says it.
    pub(super) fn scale(&self) -> Option<Scale> {
        const LOOKS: usize = 6;
        const EXACT: u16 = 0x40;
        let looks = self.records.get(LOOKS)?;
        Some(if looks & EXACT != 0 { Scale::Exact } else { Scale::Whole })
    }

    pub(super) fn sizes(&self) -> Sizes {
        const VIEWPOINT_1: u16 = 1;
        match self.version.get(2) {
            Some(&VIEWPOINT_1) => Sizes::MeasuredAgain,
            _ => Sizes::AsStored,
        }
    }
}
