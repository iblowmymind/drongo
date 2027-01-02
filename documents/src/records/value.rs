//! What a record has in a field, as a view shows it.

use super::super::sheet::{Decimal, Rounding};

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

/// How an amount is written: the letters around it, and what stands for its
/// digits, its sign, its point and its commas.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// The places before and behind the point.
    pub whole: usize,
    pub decimals: usize,
    /// Zeros at the end are left out.
    pub trims: bool,
    pub letters: Vec<u16>,
}

/// What stands for a digit, and for a zero before the first one.
const DIGIT: u16 = 0xF0E7;
const SPACE: u16 = 0xF0E8;
const STAR: u16 = 0xF0E9;
/// The places of a sign that always shows, and of a minus alone.
const SIGN: u16 = 0xF0EC;
const MINUS: u16 = 0xF0ED;
const COMMA: u16 = 0xF0EF;
const POINT: u16 = 0xF0EE;

impl Picture {
    fn is_place(letter: u16) -> bool {
        matches!(letter, DIGIT | SPACE | STAR | SIGN | MINUS | COMMA | POINT)
    }

    fn written(&self, number: Decimal) -> Vec<u16> {
        let digits = codes(&number.size().with_decimals(self.decimals.min(13) as u8, Rounding::Nearest));
        let zero = digits == [u16::from(b'0')];
        let mut parts = digits.split(|&digit| digit == u16::from(b'.'));
        let (mut whole, rest) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
        // Zero is a digit, and has no sign, only where nothing follows it.
        if self.decimals > 0 && whole == [u16::from(b'0')] {
            whole = &[];
        }
        let sign = (number.is_negative() && (self.decimals > 0 || !zero)).then_some(u16::from(b'-'));
        if self.whole > 0 && self.whole < whole.len() {
            return codes("#");
        }
        let mut shown = Vec::new();
        let mut letters = self.letters.iter().copied().peekable();
        letters_and_sign(&mut letters, sign, &mut shown);
        self.whole_places(&mut letters, whole, &mut shown);
        if letters.next_if_eq(&POINT).is_some() {
            if self.decimals > 0 {
                shown.extend(self.behind_the_point(rest));
            }
            while letters.next_if(|&letter| Picture::is_place(letter)).is_some() {}
        }
        letters_and_sign(&mut letters, None, &mut shown);
        shown
    }

    /// The places before the point: first all stars, then the spaces, then the
    /// digits.
    fn whole_places(&self, letters: &mut std::iter::Peekable<impl Iterator<Item = u16>>, whole: &[u16], shown: &mut Vec<u16>) {
        let mut empty = self.whole.saturating_sub(whole.len());
        let mut whole = whole.iter();
        let (mut before, mut begun) = (None, false);
        for (place, filler) in [(STAR, b'*'), (SPACE, b' '), (DIGIT, b'0')] {
            while let Some(letter) = letters.next_if(|&letter| letter == place || letter == COMMA) {
                if letter == place && empty > 0 {
                    empty -= 1;
                    shown.push(filler.into());
                } else if letter == place {
                    begun = true;
                    shown.extend(whole.next());
                } else if begun || before == Some(DIGIT) {
                    shown.push(b','.into());
                } else if matches!(before, Some(STAR | SPACE)) {
                    shown.push(filler.into());
                }
                before = Some(letter);
            }
        }
        // A number has a digit before its point.
        if self.whole > 0 && before == Some(SPACE) && shown.last() == Some(&b' '.into()) {
            shown.pop();
            shown.push(b'0'.into());
        }
    }

    /// The point and the digits behind it.
    fn behind_the_point(&self, rest: &[u16]) -> Vec<u16> {
        let zero = u16::from(b'0');
        let mut digits: Vec<u16> = rest.iter().copied().chain(std::iter::repeat(zero)).take(self.decimals).collect();
        if self.trims {
            digits.truncate(digits.iter().rposition(|&digit| digit != zero).map_or(0, |last| last + 1));
        }
        if !digits.is_empty() {
            digits.insert(0, b'.'.into());
        }
        digits
    }
}

/// The letters up to the first digit, with the sign where it belongs.
fn letters_and_sign(letters: &mut std::iter::Peekable<impl Iterator<Item = u16>>, sign: Option<u16>, shown: &mut Vec<u16>) {
    while let Some(letter) = letters.next_if(|&letter| matches!(letter, SIGN | MINUS) || !Picture::is_place(letter)) {
        match letter {
            SIGN => shown.push(sign.unwrap_or(b'+'.into())),
            MINUS => shown.extend(sign),
            _ => shown.push(letter),
        }
    }
}

/// What a record has in a field.
#[derive(Debug, Clone, PartialEq)]
pub enum Stored {
    Nothing,
    Text(Vec<u16>),
    Amount(Decimal),
    /// The month from 0.
    Date { month: u8, day: u8, year: u16 },
}

/// A number: four words with a sign, an exponent and thirteen digits.
pub fn decimal(words: &[u16]) -> Option<Decimal> {
    /// No number but a sign that there is none.
    const SPECIAL: u16 = 0x8000;
    let &[a, b, c, d] = words else { return None };
    if a & SPECIAL != 0 {
        return None;
    }
    let digits = [a, b, c, d].iter().fold(0u64, |all, &word| all << 16 | u64::from(word)) & 0x000F_FFFF_FFFF_FFFF;
    let number = (0..13).rev().try_fold(0u64, |number, digit| {
        let digit = digits >> (4 * digit) & 15;
        (digit < 10).then_some(number * 10 + digit)
    })?;
    Some(Decimal::new(a & 0x4000 != 0, i32::from(a >> 4 & 0x3FF) - 512, number))
}

impl Stored {
    /// A date: the month from 0, the day, then the year.
    pub fn date(words: &[u16]) -> Stored {
        let &[first, year] = words else { return Stored::Nothing };
        let [month, day] = first.to_be_bytes();
        if first == 0 && year == 0 { Stored::Nothing } else { Stored::Date { month, day, year } }
    }

    /// A date as a number that grows with time.
    pub fn day(&self) -> Option<u32> {
        match *self {
            Stored::Date { month, day, year } => Some(u32::from(year) << 16 | u32::from(u16::from_be_bytes([month, day]))),
            _ => None,
        }
    }

    pub fn written(&self, format: DateFormat, picture: Option<&Picture>) -> Vec<u16> {
        match self {
            Stored::Nothing => Vec::new(),
            Stored::Text(text) => text.clone(),
            Stored::Amount(number) => picture.map_or_else(|| codes(&number.in_full()), |picture| picture.written(*number)),
            &Stored::Date { month, day, year } => codes(&date(month, day, year, format)),
        }
    }
}

fn codes(text: &str) -> Vec<u16> {
    text.bytes().map(u16::from).collect()
}

fn date(month: u8, day: u8, year: u16, format: DateFormat) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let (Some(name), 0..=31) = (MONTHS.get(usize::from(month)), day) else { return String::new() };
    let month = month + 1;
    let year = if year < 100 { 1900 + year } else { year };
    match format {
        DateFormat::Slashes => format!("{month}/{day}/{:02}", year % 100),
        DateFormat::Month => format!("{name} {day}, {year:04}"),
        DateFormat::Dots => format!("{year:04}.{month}.{day}"),
        DateFormat::Other => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A number in a picture, in which Z, 9, *, +, -, the point and the comma
    /// are places.
    fn written(picture: &str, whole: usize, decimals: usize, trims: bool, number: f64) -> String {
        let letters = picture.chars().map(|c| match c {
            '9' => DIGIT,
            'Z' => SPACE,
            '*' => STAR,
            '+' => SIGN,
            '-' => MINUS,
            ',' => COMMA,
            '.' => POINT,
            c => c as u16,
        });
        let text = format!("{:.12e}", number.abs());
        let (digits, exponent) = text.split_once('e').unwrap();
        let number = Decimal::new(number < 0.0, exponent.parse().unwrap(), digits.replace('.', "").parse().unwrap());
        Picture { whole, decimals, trims, letters: letters.collect() }.written(number).into_iter().map(|code| char::from(code as u8)).collect()
    }

    #[test]
    fn an_amount_is_written_as_its_picture_says() {
        assert_eq!(written("$ZZ9.99", 3, 2, false, 25.0), "$ 25.00");
        assert_eq!(written("$ZZ9.99", 3, 2, false, 99.995), "$100.00");
        assert_eq!(written("$ZZ9.99", 3, 2, false, 1000.0), "#");
        assert_eq!(written("-9,999,999.99", 7, 2, false, -7.5), "-0,000,007.50");
        assert_eq!(written("-9,999,999.99", 7, 2, false, 7.5), "0,000,007.50");
        assert_eq!(written("-99", 2, 0, false, -7.5), "-08");
        assert_eq!(written("$*,***,**9.99 Dollars", 7, 2, false, 1234.567), "$****1,234.57 Dollars");
    }

    #[test]
    fn zeros_behind_the_point_can_be_left_out_and_the_point_with_them() {
        assert_eq!(written("+ZZZ,ZZ9.999", 6, 3, true, 12.3), "+     12.3");
        assert_eq!(written("+ZZZ,ZZ9.999", 6, 3, true, 25.0), "+     25");
    }

    #[test]
    fn a_number_shows_a_zero_when_all_its_places_are_spaces() {
        assert_eq!(written("ZZZ.99", 3, 2, false, 0.05), "  0.05");
        assert_eq!(written("**9.99", 3, 2, false, 0.05), "**0.05");
        assert_eq!(written("***.99", 3, 2, false, 0.05), "***.05");
    }

    #[test]
    fn what_is_rounded_to_zero_keeps_its_sign_only_before_a_point() {
        assert_eq!(written("-***", 3, 0, false, -0.4), "**0");
        assert_eq!(written("-***", 3, 0, false, -0.5), "-**1");
        assert_eq!(written("-ZZ9.99", 3, 2, false, -0.001), "-  0.00");
    }
}
