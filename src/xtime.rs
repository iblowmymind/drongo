//! Dates and times as people type them to the Services Executive: the
//! grammar of Services 11.2's XTimeImplB (`XTime.ParseReceptacle`), whose
//! older DateImpl reads the same.
//!
//! A text is words, numbers and separators (`, . : / - +` and blanks;
//! blanks beside another separator don't count).  A date is `25-Apr-85`,
//! `Apr 25, 1985`, `25Apr85` or `4/25/85`; months may be cut short or
//! roman numerals.  A time may follow: `14:00`, `1400`, `14:00:30`,
//! `140030`, `2:00 PM`; and after it a zone: `PST`, `GMT`, `Z`, `+0100`,
//! `+5:30`.

use crate::store::days_from_civil;
use crate::time::DateTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token<'t> {
    Word(&'t str),
    Number(&'t str),
    Separator(char),
}

/// The words, numbers and separators of `text`; none if two separators
/// other than blanks stand together.
fn tokens(text: &str) -> Option<Vec<Token<'_>>> {
    let kind = |c: char| match c {
        '0'..='9' => 0,
        ',' | '.' | ':' | '/' | '-' | '+' | ' ' | '\t' => 1,
        _ => 2,
    };
    let mut v = Vec::new();
    let mut rest = text.trim();
    while let Some(c) = rest.chars().next() {
        if kind(c) == 1 {
            let c = if c == '\t' { ' ' } else { c };
            match v.last_mut() {
                Some(Token::Separator(was)) if *was == ' ' => *was = c,
                Some(Token::Separator(_)) if c == ' ' => {}
                Some(Token::Separator(_)) => return None,
                Some(Token::Word(_) | Token::Number(_)) | None => v.push(Token::Separator(c)),
            }
            rest = &rest[1..];
            continue;
        }
        let end = rest.find(|x| kind(x) != kind(c)).unwrap_or(rest.len());
        let (t, after) = rest.split_at(end);
        v.push(if kind(c) == 0 { Token::Number(t) } else { Token::Word(t) });
        rest = after;
    }
    Some(v)
}

/// The tokens still to be read.
struct Reader<'t> {
    tokens: Vec<Token<'t>>,
    at: usize,
}

impl<'t> Reader<'t> {
    fn new(text: &'t str) -> Option<Reader<'t>> {
        Some(Reader { tokens: tokens(text)?, at: 0 })
    }

    fn peek(&self) -> Option<Token<'t>> {
        self.tokens.get(self.at).copied()
    }

    fn next(&mut self) -> Option<Token<'t>> {
        let t = self.peek();
        self.at += usize::from(t.is_some());
        t
    }

    /// Pass over one separator, if `which` takes it.
    fn skip(&mut self, which: impl Fn(char) -> bool) {
        if matches!(self.peek(), Some(Token::Separator(c)) if which(c)) {
            self.at += 1;
        }
    }

    fn date(&mut self) -> Option<(i64, u32, u32)> {
        let a = self.next()?;
        self.skip(|_| true);
        let b = self.next()?;
        self.skip(|_| true);
        let c = self.next()?;
        let (m, d) = match (a, b) {
            (Token::Word(m), Token::Number(d)) | (Token::Number(d), Token::Word(m)) => (month(m)?, d),
            // The message that would choose European dates says no.
            (Token::Number(m), Token::Number(d)) => (within(m, 1, 12)?, d),
            _ => return None,
        };
        let Token::Number(y) = c else { return None };
        let y = year(y)?;
        let d = within(d, 1, DateTime::days_in_month(i32::try_from(y).ok()?, m))?;
        Some((y, m, d))
    }

    /// The seconds since midnight.
    fn clock(&mut self) -> Option<u32> {
        let Token::Number(first) = self.next()? else { return None };
        // `14:00`, `1400` or `140030`: what follows the hour.
        let (hour, rest) = match first.len() {
            1 | 2 => {
                let Token::Separator(_) = self.next()? else { return None };
                let Token::Number(n) = self.next()? else { return None };
                (first, n)
            }
            4 | 6 => first.split_at(2),
            _ => return None,
        };
        let (minute, second) = match rest.len() {
            2 => (rest, None),
            4 => (&rest[..2], Some(&rest[2..])),
            _ => return None,
        };
        let mut hour = within(hour, 0, 23)?;
        let minute = within(minute, 0, 59)?;
        let second = match second {
            Some(s) => within(s, 0, 59)?,
            None if self.peek() == Some(Token::Separator(':')) => {
                self.at += 1;
                let Token::Number(s) = self.next()? else { return None };
                within(s, 0, 59)?
            }
            None => 0,
        };
        let half = usize::from(matches!(self.peek(), Some(Token::Separator(_))));
        if let Some(Token::Word(w)) = self.tokens.get(self.at + half) {
            let afternoon = w.eq_ignore_ascii_case("pm");
            if afternoon || w.eq_ignore_ascii_case("am") {
                if !(1..=12).contains(&hour) {
                    return None;
                }
                hour = hour % 12 + if afternoon { 12 } else { 0 };
                self.at += half + 1;
            }
        }
        Some(hour * 3600 + minute * 60 + second)
    }

    /// Minutes east of Greenwich; none if no zone is given.
    fn zone(&mut self) -> Option<Option<i64>> {
        let sign = match self.peek() {
            None => return Some(None),
            Some(Token::Separator(c)) => {
                self.at += 1;
                c
            }
            Some(Token::Word(_) | Token::Number(_)) => ' ',
        };
        let minutes = match (sign, self.next()?) {
            (' ' | '-', Token::Word(w)) => zone_named(w)?,
            ('+' | '-', Token::Number(n)) => {
                let (h, m) = match n.len() {
                    1 | 2 => (n, "0"),
                    4 => n.split_at(2),
                    _ => return None,
                };
                let mut east = i64::from(within(h, 0, 23)? * 60 + within(m, 0, 59)?);
                if n.len() < 3 && self.peek() == Some(Token::Separator(':')) {
                    self.at += 1;
                    let Token::Number(m) = self.next()? else { return None };
                    east += i64::from(within(m, 0, 59)?);
                }
                if sign == '-' { -east } else { east }
            }
            _ => return None,
        };
        Some(Some(minutes))
    }

    fn done(&self) -> Option<()> {
        self.peek().is_none().then_some(())
    }
}

fn within(digits: &str, low: u32, high: u32) -> Option<u32> {
    digits.parse().ok().filter(|n| (low..=high).contains(n))
}

/// A month's number: its name or as much of it as is typed (the first
/// that fits: `J` is January, `Ma` March), or a roman numeral.
fn month(word: &str) -> Option<u32> {
    const NAMES: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    const ROMAN: [&str; 12] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII"];
    let at = match word.chars().next()?.to_ascii_uppercase() {
        'I' | 'V' | 'X' => ROMAN.iter().position(|r| r.eq_ignore_ascii_case(word)),
        _ => NAMES.iter().position(|n| n.get(..word.len()).is_some_and(|n| n.eq_ignore_ascii_case(word))),
    };
    at.and_then(|i| u32::try_from(i + 1).ok())
}

/// A year of two or four digits.  Services takes 68 to 99 and 1968 to
/// 2104, all its clocks can show; here 00 to 67 are 2000 to 2067.
fn year(digits: &str) -> Option<i64> {
    let y = match digits.len() {
        2 => match within(digits, 0, 99)? {
            y @ 0..=67 => 2000 + y,
            y => 1900 + y,
        },
        _ => within(digits, 1968, 2104)?,
    };
    Some(i64::from(y))
}

/// `GMT`, a zone of North America (`PST`, `PDT`, ...), or one of the
/// one-letter zones (`Z` is Greenwich), as minutes east of it.
fn zone_named(word: &str) -> Option<i64> {
    let w = word.to_ascii_uppercase();
    let at = |list: &str, c: char| list.find(c).and_then(|i| i64::try_from(i).ok());
    let letters: Vec<char> = w.chars().collect();
    match letters[..] {
        [c] => Some(at("YXWVUTSRQPONZABCDEFGHIKLM", c)? * 60 - 720),
        ['G', 'S' | 'M', 'T'] => Some(0),
        ['N', 'S' | 'M', 'T'] => Some(-210),
        ['N', 'D', 'T'] => Some(-150),
        [c, kind @ ('S' | 'M' | 'D'), 'T'] => Some(at("BHYPMCEA", c)? * 60 - 660 + if kind == 'D' { 60 } else { 0 }),
        _ => None,
    }
}

/// A date, and a time if one follows (midnight if not), as Unix time; in
/// a zone `local` seconds east of Greenwich unless the text names its own.
pub fn parse(text: &str, local: i64) -> Option<i64> {
    let mut r = Reader::new(text)?;
    let (y, m, d) = r.date()?;
    r.skip(|c| c == ' ' || c == ',');
    let mut seconds = days_from_civil(y, m, d) * 86_400;
    let mut east = local;
    if r.peek().is_some() {
        seconds += i64::from(r.clock()?);
        if let Some(minutes) = r.zone()? {
            east = minutes * 60;
        }
    }
    r.done()?;
    Some(seconds - east)
}

/// A time of day, as seconds since midnight.
pub fn parse_clock(text: &str) -> Option<u32> {
    let mut r = Reader::new(text)?;
    let t = r.clock()?;
    r.done()?;
    Some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EST: i64 = -5 * 3600;

    #[test]
    fn a_date_is_read_in_every_order_and_spelling_services_takes() {
        let day = days_from_civil(1985, 4, 25) * 86_400 - EST;
        for t in ["25-Apr-85", "25 April 1985", "apr 25, 1985", "25Apr85", "4/25/85", "25.IV.85", "25 - ap - 85", " 4-25-1985 "] {
            assert_eq!(parse(t, EST), Some(day), "{t}");
        }
        for t in ["", "25", "25-Apr", "31-Foo-85", "31-Apr-85", "29-Feb-85", "25-Apr-1900", "4//25/85", "25/4/85", "Apr-Apr-85", "25-Apr-85 xyz"] {
            assert_eq!(parse(t, EST), None, "{t}");
        }
        assert_eq!(parse("29-Feb-88", 0), Some(days_from_civil(1988, 2, 29) * 86_400));
        assert_eq!(parse("1-Jan-05", 0), Some(days_from_civil(2005, 1, 1) * 86_400));
    }

    #[test]
    fn a_time_after_a_date_may_be_run_together_halved_or_in_another_zone() {
        let at = |h: i64, m: i64, s: i64| Some(days_from_civil(1985, 4, 25) * 86_400 + h * 3600 + m * 60 + s);
        for t in ["14:00", "1400", "140000", "2:00 PM", "2:00pm", "14:00:00"] {
            assert_eq!(parse(&format!("25-Apr-85 {t}"), EST), at(19, 0, 0), "{t}");
        }
        for (t, h, m) in [("GMT", 14, 0), ("Z", 14, 0), ("PST", 22, 0), ("PDT", 21, 0), ("NST", 17, 30), ("A", 13, 0)] {
            assert_eq!(parse(&format!("25-Apr-85 14:00 {t}"), EST), at(h, m, 0), "{t}");
        }
        assert_eq!(parse("25-Apr-85 14:00:30 +0130", EST), at(12, 30, 30));
        assert_eq!(parse("25-Apr-85 14:00 -8", EST), at(22, 0, 0));
    }

    #[test]
    fn a_time_of_day_is_read_alone() {
        assert_eq!(parse_clock("7:15"), Some(7 * 3600 + 15 * 60));
        assert_eq!(parse_clock("0715"), parse_clock("7:15 am"));
        assert_eq!(parse_clock("12:30 AM"), Some(30 * 60));
        assert_eq!(parse_clock("4:00:30"), Some(4 * 3600 + 30));
        for t in ["", "7", "715", "24:00", "7:60", "13:00 PM", "0:30 AM", "noon", "7:15 7"] {
            assert_eq!(parse_clock(t), None, "{t}");
        }
    }
}
