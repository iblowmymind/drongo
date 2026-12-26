//! What a record has in a field, as a view shows it.

use super::super::sheet::Decimal;

/// How a date is written, as people in the United States write it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateFormat {
    /// 6/16/90
    Slashes,
    /// June 16, 1990
    Month,
    /// 1990.6.16
    Dots,
    /// One that only Japanese software has.
    Other,
}

impl From<u16> for DateFormat {
    fn from(number: u16) -> DateFormat {
        match number {
            0 => DateFormat::Slashes,
            1 => DateFormat::Month,
            2 => DateFormat::Dots,
            _ => DateFormat::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Nothing,
    Text(Vec<u16>),
    /// The number of the row, whatever is stored.
    Row,
}

impl Value {
    /// A number: four words with a sign, an exponent and thirteen digits.
    pub fn amount(words: &[u16]) -> Value {
        /// No number but a sign that there is none.
        const SPECIAL: u16 = 0x8000;
        let &[a, b, c, d] = words else { return Value::Nothing };
        if a & SPECIAL != 0 {
            return Value::Nothing;
        }
        let digits = [a, b, c, d].iter().fold(0u64, |all, &word| all << 16 | u64::from(word)) & 0x000F_FFFF_FFFF_FFFF;
        let number = (0..13).rev().try_fold(0u64, |number, digit| {
            let digit = digits >> (4 * digit) & 15;
            (digit < 10).then_some(number * 10 + digit)
        });
        number.map_or(Value::Nothing, |number| Value::text(&Decimal::new(a & 0x4000 != 0, i32::from(a >> 4 & 0x3FF) - 512, number).in_full()))
    }

    /// A date: the month from 0, the day, then the year.
    pub fn date(words: &[u16], format: DateFormat) -> Value {
        const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        let &[first, year] = words else { return Value::Nothing };
        let [month, day] = first.to_be_bytes();
        let name = MONTHS.get(usize::from(month));
        let (Some(name), 0..=31, true) = (name, day, first != 0 || year != 0) else { return Value::Nothing };
        let month = month + 1;
        let year = if year < 100 { 1900 + year } else { year };
        Value::text(&match format {
            DateFormat::Slashes => format!("{month}/{day}/{:02}", year % 100),
            DateFormat::Month => format!("{name} {day}, {year:04}"),
            DateFormat::Dots => format!("{year:04}.{month}.{day}"),
            DateFormat::Other => return Value::Nothing,
        })
    }

    /// What a view shows in this row, counted from 1.
    pub fn shown(&self, row: usize) -> Vec<u16> {
        match self {
            Value::Nothing => Vec::new(),
            Value::Text(text) => text.clone(),
            Value::Row => row.to_string().bytes().map(u16::from).collect(),
        }
    }

    fn text(text: &str) -> Value {
        Value::Text(text.bytes().map(u16::from).collect())
    }
}
