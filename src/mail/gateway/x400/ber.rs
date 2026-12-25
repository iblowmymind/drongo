//! The coding of X.400's data: X.409 (1984), which became ASN.1's Basic
//! Encoding Rules.

use crate::store::{civil_from_days, days_from_civil};

/// What is no X.409, or goes deeper than anything sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

pub type Result<T> = std::result::Result<T, Malformed>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Universal = 0,
    Application = 1,
    Context = 2,
    Private = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tag(pub Class, pub u32);

pub const fn uni(n: u32) -> Tag {
    Tag(Class::Universal, n)
}

pub const fn app(n: u32) -> Tag {
    Tag(Class::Application, n)
}

pub const fn ctx(n: u32) -> Tag {
    Tag(Class::Context, n)
}

pub const BOOLEAN: Tag = uni(1);
pub const INTEGER: Tag = uni(2);
pub const BITS: Tag = uni(3);
pub const OCTETS: Tag = uni(4);
pub const SEQUENCE: Tag = uni(16);
pub const SET: Tag = uni(17);
pub const NUMERIC: Tag = uni(18);
pub const PRINTABLE: Tag = uni(19);
pub const TELETEX: Tag = uni(20);
pub const IA5: Tag = uni(22);
pub const UTC_TIME: Tag = uni(23);

/// The deepest one element may be in others.
const MAX_DEPTH: u32 = 64;

fn encode(tag: Tag, constructed: bool, content: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(content.len() + 8);
    let first = (tag.0 as u8) << 6 | u8::from(constructed) << 5;
    if tag.1 < 31 {
        out.push(first | tag.1 as u8);
    } else {
        out.push(first | 31);
        let sevens = (32 - tag.1.leading_zeros()).div_ceil(7);
        out.extend((0..sevens).rev().map(|n| (tag.1 >> (7 * n)) as u8 & 0x7F | u8::from(n > 0) << 7));
    }
    let n = content.len();
    if n < 128 {
        out.push(n as u8);
    } else {
        let length: Vec<u8> = n.to_be_bytes().into_iter().skip_while(|b| *b == 0).collect();
        out.push(0x80 | length.len() as u8);
        out.extend(length);
    }
    out.extend(content);
    out
}

/// An element that holds a value.
pub fn prim(tag: Tag, value: impl AsRef<[u8]>) -> Vec<u8> {
    encode(tag, false, value.as_ref())
}

/// An element that holds others.
pub fn cons<P: AsRef<[u8]>>(tag: Tag, parts: impl IntoIterator<Item = P>) -> Vec<u8> {
    let mut content = Vec::new();
    for p in parts {
        content.extend_from_slice(p.as_ref());
    }
    encode(tag, true, &content)
}

pub fn int(tag: Tag, n: u32) -> Vec<u8> {
    let mut bytes = &i64::from(n).to_be_bytes()[..];
    while let [0, next, ..] = bytes {
        if next & 0x80 != 0 {
            break;
        }
        bytes = &bytes[1..];
    }
    prim(tag, bytes)
}

/// A bit string of up to a byte, its bit 0 the leftmost.
pub fn bits(tag: Tag, bits: u8, count: u8) -> Vec<u8> {
    prim(tag, [8 - count, bits])
}

/// A time to the second, in UTC.
pub fn time(tag: Tag, unix: i64) -> Vec<u8> {
    let (y, m, d) = civil_from_days(unix.div_euclid(86_400));
    let t = unix.rem_euclid(86_400);
    prim(tag, format!("{:02}{m:02}{d:02}{:02}{:02}{:02}Z", y.rem_euclid(100), t / 3600, t / 60 % 60, t % 60))
}

/// One element.
#[derive(Clone, Copy, Debug)]
pub struct Element<'a> {
    pub tag: Tag,
    constructed: bool,
    content: &'a [u8],
    depth: u32,
    /// The whole of it, with its tag.
    pub raw: &'a [u8],
}

/// Read one element from the front of `b`, and what follows it.
fn take(b: &[u8], depth: u32) -> Result<(Element<'_>, &[u8])> {
    if depth > MAX_DEPTH {
        return Err(Malformed);
    }
    let (first, mut rest) = b.split_first().ok_or(Malformed)?;
    let class = match first >> 6 {
        0 => Class::Universal,
        1 => Class::Application,
        2 => Class::Context,
        _ => Class::Private,
    };
    let mut number = u32::from(first & 31);
    if number == 31 {
        number = 0;
        loop {
            let (b, after) = rest.split_first().ok_or(Malformed)?;
            rest = after;
            number = number.checked_mul(128).ok_or(Malformed)? | u32::from(b & 0x7F);
            if b & 0x80 == 0 {
                break;
            }
        }
    }
    let constructed = first & 0x20 != 0;
    let (length, after) = rest.split_first().ok_or(Malformed)?;
    rest = after;
    let content = match length {
        0..=0x7F => rest.get(..usize::from(*length)).ok_or(Malformed)?,
        // Of a length not said: up to two zero bytes.
        0x80 if constructed => {
            let mut inside = rest;
            while !inside.starts_with(&[0, 0]) {
                inside = take(inside, depth + 1)?.1;
            }
            let content = &rest[..rest.len() - inside.len()];
            rest = &inside[2..];
            let raw = &b[..b.len() - rest.len()];
            return Ok((Element { tag: Tag(class, number), constructed, content, depth, raw }, rest));
        }
        0x81..=0x84 => {
            let (n, after) = rest.split_at_checked(usize::from(length & 0x7F)).ok_or(Malformed)?;
            rest = after;
            rest.get(..n.iter().fold(0, |n, b| n << 8 | usize::from(*b))).ok_or(Malformed)?
        }
        _ => return Err(Malformed),
    };
    rest = &rest[content.len()..];
    Ok((Element { tag: Tag(class, number), constructed, content, depth, raw: &b[..b.len() - rest.len()] }, rest))
}

/// The one element `b` is.
pub fn read(b: &[u8]) -> Result<Element<'_>> {
    match take(b, 0)? {
        (e, []) => Ok(e),
        _ => Err(Malformed),
    }
}

impl<'a> Element<'a> {
    /// The elements this one holds.
    pub fn children(&self) -> Result<Vec<Element<'a>>> {
        if !self.constructed {
            return Err(Malformed);
        }
        let mut rest = self.content;
        let mut out = Vec::new();
        while !rest.is_empty() {
            let (e, after) = take(rest, self.depth + 1)?;
            out.push(e);
            rest = after;
        }
        Ok(out)
    }

    /// The one element this one, a tag of its own around another, holds.
    pub fn inner(&self) -> Result<Element<'a>> {
        match self.children()?.as_slice() {
            [e] => Ok(*e),
            _ => Err(Malformed),
        }
    }

    /// The bytes of a string, which may come in pieces.
    pub fn bytes(&self) -> Result<Vec<u8>> {
        if !self.constructed {
            return Ok(self.content.to_vec());
        }
        let mut out = Vec::new();
        for c in self.children()? {
            out.extend(c.bytes()?);
        }
        Ok(out)
    }

    /// A string, a character to each of its bytes.
    pub fn text(&self) -> Result<String> {
        Ok(self.bytes()?.into_iter().map(char::from).collect())
    }

    pub fn number(&self) -> Result<u32> {
        match self.content {
            [] => Err(Malformed),
            [first, ..] if first & 0x80 != 0 => Err(Malformed),
            b if b.len() > 5 || b.len() == 5 && b[0] != 0 => Err(Malformed),
            b => Ok(b.iter().fold(0, |n, b| n << 8 | u32::from(*b))),
        }
    }

    pub fn boolean(&self) -> Result<bool> {
        match self.content {
            [b] => Ok(*b != 0),
            _ => Err(Malformed),
        }
    }

    /// The first eight bits of a bit string, those not sent 0.
    pub fn bits(&self) -> Result<u8> {
        match self.bytes()?.as_slice() {
            [_] => Ok(0),
            [unused, first, rest @ ..] if *unused < 8 => Ok(if rest.is_empty() { first >> unused << unused } else { *first }),
            _ => Err(Malformed),
        }
    }

    /// A time: `yymmddhhmm`, perhaps seconds, then `Z` or the zone.
    pub fn time(&self) -> Result<i64> {
        let text = self.bytes()?;
        let digits = text.iter().take_while(|b| b.is_ascii_digit()).count();
        if digits != 10 && digits != 12 {
            return Err(Malformed);
        }
        let two = |b: &[u8]| match b {
            [t, u, ..] if t.is_ascii_digit() && u.is_ascii_digit() => Ok(i64::from((t - b'0') * 10 + (u - b'0'))),
            _ => Err(Malformed),
        };
        let field = |n: usize| two(text.get(2 * n..).ok_or(Malformed)?);
        let zone = match &text[digits..] {
            b"Z" | b"" => 0,
            [sign @ (b'+' | b'-'), t @ ..] if t.len() == 4 => (two(t)? * 60 + two(&t[2..])?) * if *sign == b'+' { 60 } else { -60 },
            _ => return Err(Malformed),
        };
        let year = field(0)?;
        let (month, day, hour, minute) = (field(1)?, field(2)?, field(3)?, field(4)?);
        let second = if digits == 12 { field(5)? } else { 0 };
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 59 {
            return Err(Malformed);
        }
        let year = year + if year < 70 { 2000 } else { 1900 };
        Ok(days_from_civil(year, month as u32, day as u32) * 86_400 + hour * 3600 + minute * 60 + second - zone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_tags_and_lengths_are_coded_as_x409_has_them() {
        assert_eq!(int(INTEGER, 5), [2, 1, 5]);
        assert_eq!(int(INTEGER, 0), [2, 1, 0]);
        assert_eq!(int(INTEGER, 128), [2, 2, 0, 128], "a leading zero keeps it from being negative");
        assert_eq!(int(ctx(310), 1)[..4], [0x9F, 0x82, 0x36, 1]);
        assert_eq!(prim(OCTETS, [7; 200])[..3], [4, 0x81, 200]);
        for n in [0, 127, 128, 255, 256, 65_535, 0x8000_0000, u32::MAX] {
            assert_eq!(read(&int(app(n), n)).map(|e| (e.tag, e.number())), Ok((app(n), Ok(n))));
        }
        assert_eq!(read(&bits(BITS, 0xA0, 4)).unwrap().bits(), Ok(0xA0));
    }

    #[test]
    fn an_element_without_a_length_ends_at_its_two_zero_bytes() {
        let b = [0x30, 0x80, 0x24, 0x80, 4, 1, b'a', 4, 2, 0, 0, 0, 0, 2, 1, 9, 0, 0];
        let e = read(&b).unwrap();
        let c = e.children().unwrap();
        assert_eq!((c[0].bytes().unwrap(), c[1].number()), (vec![b'a', 0, 0], Ok(9)));
        assert_eq!(c[0].raw, &b[2..13]);
        assert_eq!(read(&b[..17]).unwrap_err(), Malformed);
    }

    #[test]
    fn a_time_is_read_with_and_without_seconds_and_in_any_zone() {
        let read = |s: &str| read(&prim(UTC_TIME, s)).unwrap().time();
        assert_eq!(super::read(&time(UTC_TIME, 880_977_600)).unwrap().bytes().unwrap(), b"971201120000Z");
        for s in ["971201120000Z", "9712011200Z", "9712011400+0200", "971201040000-0800"] {
            assert_eq!(read(s), Ok(880_977_600), "{s}");
        }
        for s in ["", "97", "971301120000Z", "9712011200X", "97120112000Z"] {
            assert_eq!(read(s), Err(Malformed), "{s}");
        }
    }

    #[test]
    fn what_goes_too_deep_or_ends_early_is_refused() {
        let deep = (0..200).fold(prim(INTEGER, [1]), |b, _| cons(SEQUENCE, [b]));
        let mut e = read(&deep).unwrap();
        let depth = (0..200).take_while(|_| e.inner().map(|i| e = i).is_ok()).count();
        assert_eq!(depth, MAX_DEPTH as usize);
        assert!(read(&[0x30, 0x80].repeat(1000)).is_err());
        assert!(read(&[4, 0x84, 0xFF, 0xFF, 0xFF, 0xFF]).is_err());
        assert!(read(&[2, 1, 1, 0]).is_err(), "something follows");
    }
}
