//! Record files of VP List Manager. A record file is a folder; all of its
//! records, fields and views are in one file of it, the Base View. The other
//! views in the folder are files with nothing but a number.
//!
//! The Base View is a small store of its own: blocks of one or more pages,
//! each with some items, chained to the parts of the store. ViewPoint 1 and
//! 2.0 count in words, later software in pairs of words.

mod drawing;
mod filter;
mod printing;
mod store;
#[cfg(test)]
pub(super) mod tests;
mod value;

pub(super) use self::store::Form;
use self::filter::Filter;
use self::store::{orders, Order, Part, Sort, Store};
use self::value::{decimal, DateFormat, Picture, Stored};
use super::{word, xchar, DocumentError, Result};
use std::collections::HashMap;

/// The type of the Base View's file.
pub const BASE_VIEW: u32 = 4366;
/// The type of the other views' files.
pub const VIEW: u32 = 4389;
/// The attribute with a view's number. The Base View is 0.
pub const VIEW_NUMBER: u32 = 4421;

/// Every record has these fields before those people see: for the software.
const HIDDEN: usize = 5;
/// The most fields and records that are read.
const MOST_FIELDS: usize = 1000;
const MOST_RECORDS: usize = 100_000;
/// The most fields of all records together, and the most views.
const MOST_VALUES: usize = 2_000_000;
const MOST_VIEWS: usize = 250;
/// The most pixels a column is wide.
const WIDEST: u16 = 1000;

/// What a field holds, and where a record has it.
#[derive(Debug, Clone, PartialEq)]
enum Kind {
    /// The number of a text among the record's texts, from 1, and whether
    /// it is the last one of them.
    Text { number: usize, last: bool },
    Amount { at: usize, picture: Option<Picture> },
    Date { at: usize, format: DateFormat },
    /// The number of the row in the view, whatever the record has.
    Row,
    /// What only the software uses, or a kind no sample has.
    Other,
}

#[derive(Debug, Clone, PartialEq)]
struct Field {
    name: Vec<u16>,
    kind: Kind,
}

/// A column of a view: a field and how many pixels wide it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Column {
    field: usize,
    width: i32,
}

#[derive(Debug, Clone, PartialEq)]
struct View {
    columns: Vec<Column>,
    rows: Vec<usize>,
}

/// The records of a record file, and its views.
#[derive(Debug, Clone, PartialEq)]
pub struct Records {
    fields: Vec<Field>,
    records: Vec<Vec<Stored>>,
    views: Vec<View>,
}

impl Records {
    /// Reads the Base View's file.
    pub fn read(bytes: &[u8]) -> Result<Records> {
        let store = Store::open(bytes)?;
        let fields = fields(&store)?;
        let mut places = HashMap::new();
        let mut records = Vec::new();
        // No text is in two places, so together they are no longer than
        // the file.
        let mut left = bytes.len();
        for item in store.items(Part::Records).filter(|item| item.sort == Sort::Record).take(MOST_RECORDS) {
            places.insert(item.place, records.len());
            let values = fields.iter().map(|field| stored(store.form, item.words, &field.kind)).collect::<Result<Vec<_>>>()?;
            let length: usize = values.iter().map(|value| if let Stored::Text(text) = value { text.len() } else { 0 }).sum();
            left = left.checked_sub(length).ok_or(DocumentError::TooLarge)?;
            records.push(values);
            if records.len() * fields.len() > MOST_VALUES {
                return Err(DocumentError::TooLarge);
            }
        }
        let orders = orders(&store);
        let views = store.items(Part::Views).take(MOST_VIEWS).enumerate().map(|(number, item)| {
            let rows = match orders.get(number) {
                Some(Order::Sorted(sorted)) => {
                    let mut rows: Vec<usize> = sorted.iter().filter_map(|place| places.get(place).copied()).collect();
                    // It is stored with the first key going up.
                    if goes_down(store.form, item.words)? {
                        rows.reverse();
                    }
                    rows
                }
                Some(Order::Stored { count: 0, .. }) => Vec::new(),
                Some(Order::Stored { filter: Some(place), .. }) => {
                    // A filter of a kind that is not known leaves nothing out.
                    let filter = store.at(*place).and_then(|item| Filter::read(store.form, item.words).ok()).unwrap_or(Filter::Always(true));
                    (0..records.len()).filter(|&row| filter.passes(&records[row])).collect()
                }
                Some(Order::Stored { .. }) | None => (0..records.len()).collect(),
            };
            Ok(View { columns: columns(store.form, item.words, fields.len())?, rows })
        }).collect::<Result<_>>()?;
        Ok(Records { fields, records, views })
    }

    /// Whether a view can be printed. One without records can't, as in List
    /// Manager.
    pub fn prints(&self, view: usize) -> bool {
        self.view(view).is_ok_and(|view| !view.rows.is_empty())
    }

    /// What a view shows of a record in a field. `row` is where the record
    /// is in the view, from 1.
    fn shown(&self, record: usize, field: usize, row: usize) -> Vec<u16> {
        let stored = &self.records[record][field];
        match &self.fields[field].kind {
            Kind::Row => row.to_string().bytes().map(u16::from).collect(),
            Kind::Date { format, .. } => stored.written(*format, None),
            Kind::Amount { picture, .. } => stored.written(DateFormat::Other, picture.as_ref()),
            Kind::Text { .. } | Kind::Other => stored.written(DateFormat::Other, None),
        }
    }

    /// A view is opened once there are fields.
    fn view(&self, number: usize) -> Result<&View> {
        if self.fields.len() <= HIDDEN {
            return Err(DocumentError::NoFields);
        }
        self.views.get(number).ok_or(DocumentError::NoSuchPage)
    }
}

/// The words of a part of an item, which is damaged if it has none there.
fn part(words: &[u16], from: usize, to: usize) -> Result<&[u16]> {
    words.get(from..to).ok_or(DocumentError::Damaged("a record has no such part"))
}

/// A text's characters. Behind the last one there may be bytes without
/// meaning, up to the end of a word or two.
fn codes(words: &[u16]) -> Vec<u16> {
    text_codes(&words.iter().flat_map(|word| word.to_be_bytes()).collect::<Vec<u8>>())
}

fn text_codes(bytes: &[u8]) -> Vec<u16> {
    let end = bytes.iter().rposition(|&byte| byte != 0xFF).map_or(0, |last| last + 1);
    let text: String = bytes[..end].iter().map(|&byte| char::from(byte)).collect();
    xchar::codes(&text).collect()
}

/// The kinds of the fields' descriptions.
mod kind {
    pub const RECORD: u16 = 1;
    pub const TEXT: u16 = 2;
    pub const AMOUNT: u16 = 3;
    pub const DATE: u16 = 4;
}

fn fields(store: &Store) -> Result<Vec<Field>> {
    /// The numbers of a field's description: where each of its texts ends,
    /// then what it is, then the first text.
    const TEXTS: usize = 5;
    const FIXED: usize = 13;
    let form = store.form;
    let item = store.items(Part::Records).find(|item| item.sort == Sort::Fields).ok_or(DocumentError::Damaged("it has no fields"))?;
    let all = item.words.get(form.number(item.words, 0)?..).ok_or(DocumentError::Damaged("its fields are elsewhere"))?;
    let count = form.number(all, 0)?;
    if count > MOST_FIELDS {
        return Err(DocumentError::TooLarge);
    }
    let mut texts = 0;
    (0..count).map(|index| {
        let own = all.get(form.number(all, 1 + index)?..).ok_or(DocumentError::Damaged("a field is elsewhere"))?;
        let number = |at: usize| form.number(own, TEXTS + at);
        let sort = match form {
            Form::Words => word(own, TEXTS)? >> 6 & 15,
            Form::Pairs => word(own, 2 * TEXTS + 1)? >> 7 & 15,
        };
        let kind = match sort {
            // The record itself, with how many texts it has and one more.
            kind::RECORD if index == 0 => {
                texts = number(7)?.saturating_sub(1);
                Kind::Other
            }
            kind::TEXT if (1..=texts).contains(&number(5)?) => Kind::Text { number: number(5)?, last: number(5)? == texts },
            kind::AMOUNT => Kind::Amount { at: number(4)?, picture: picture(part(own, form.number(own, 2)?, form.number(own, 3)?)?) },
            kind::DATE => {
                let format = part(own, form.number(own, 2)?, form.number(own, 3)?)?;
                Kind::Date { at: number(4)?, format: DateFormat::from(format.first().copied().unwrap_or(0)) }
            }
            _ => Kind::Other,
        };
        let kind = if index == HIDDEN && matches!(kind, Kind::Amount { .. }) { Kind::Row } else { kind };
        // It has a name of its own in the file, which nobody sees.
        let name = if kind == Kind::Row { "No.".bytes().map(u16::from).collect() } else { codes(part(own, form.at(FIXED), form.number(own, 0)?)?) };
        Ok(Field { name, kind })
    }).collect()
}

/// How amounts are written: the places before and behind the point, a bit for
/// zeros that are left out, then the letters.
fn picture(words: &[u16]) -> Option<Picture> {
    const TRIMS: u16 = 0x8000;
    let &[places, flags, ref letters @ ..] = words else { return None };
    let [whole, decimals] = places.to_be_bytes().map(usize::from);
    Some(Picture { whole, decimals, trims: flags & TRIMS != 0, letters: codes(letters) })
}

fn stored(form: Form, words: &[u16], kind: &Kind) -> Result<Stored> {
    Ok(match *kind {
        // A record begins with where its texts begin.
        Kind::Text { number, last } => {
            let end = if last { words.len() } else { form.number(words, number)? };
            Stored::Text(codes(part(words, form.number(words, number - 1)?, end)?))
        }
        Kind::Amount { at, .. } => decimal(part(words, at, at + 4)?).map_or(Stored::Nothing, Stored::Amount),
        Kind::Date { at, .. } => Stored::date(part(words, at, at + 2)?),
        Kind::Row | Kind::Other => Stored::Nothing,
    })
}

/// Whether a sorted view's first key goes down: from the highest to the
/// lowest.
fn goes_down(form: Form, words: &[u16]) -> Result<bool> {
    // Where the keys are, then for each its field and whether it goes up.
    let list = form.number(words, 3)?;
    let key = list + form.number(part(words, list, list + form.at(2))?, 1)?;
    let up = match form {
        Form::Words => key + 1,
        Form::Pairs => key + 3,
    };
    // An order may be there without a key.
    Ok(words.get(up) == Some(&0))
}

/// The columns a view shows.
fn columns(form: Form, words: &[u16], fields: usize) -> Result<Vec<Column>> {
    const VISIBLE: u16 = 0x8000;
    let list = words.get(form.number(words, 2)?..).ok_or(DocumentError::Damaged("a view's columns are elsewhere"))?;
    let count = form.number(list, 0)?.min(fields);
    let all = (0..count).map(|field| {
        let (visible, width) = match form {
            Form::Words => {
                let word = word(list, 1 + field)?;
                (word & VISIBLE != 0, word & !VISIBLE)
            }
            Form::Pairs => (word(list, 2 + 2 * field)? != 0, word(list, 3 + 2 * field)?),
        };
        Ok((visible, Column { field, width: width.min(WIDEST).into() }))
    }).collect::<Result<Vec<_>>>()?;
    Ok(all.into_iter().skip(HIDDEN).filter_map(|(visible, column)| visible.then_some(column)).collect())
}
