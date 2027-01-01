//! Xerox characters (XSIS 058404): what a string's bytes stand for, and
//! which of them are the same letter. Drongo keeps strings as their bytes,
//! one `char` each, as they came (`courier::Reader::string`).
use std::cmp::Ordering;

/// Selects the character set of the bytes that follow; twice, that every
/// character now takes two bytes.
const SELECT: u8 = 0xFF;

/// How the next byte of a string is read. A selection or a character can
/// be cut between two pieces of text.
#[derive(Debug, Clone, Copy)]
pub enum Run {
    OneSet(u8),
    TwoBytes,
    /// After the first byte of a character of two bytes.
    Second(u8),
    /// After one `SELECT`, and after two.
    Selecting,
    SelectingTwo,
}

/// The character codes of a string, the character set in the high byte.
/// A string cut off within a selection just ends; what is no byte (text
/// that never was on the network) stands for itself.
pub fn codes(s: &str) -> impl Iterator<Item = u16> + '_ {
    let (mut chars, mut run) = (s.chars(), Run::OneSet(0));
    std::iter::from_fn(move || next(&mut chars, &mut run))
}

/// The next character code; `run` lasts from one piece of text to the next.
pub(crate) fn next(chars: &mut impl Iterator<Item = char>, run: &mut Run) -> Option<u16> {
    loop {
        let c = chars.next()?;
        let Ok(b) = u8::try_from(c) else { return Some(c as u32 as u16) };
        *run = match (*run, b) {
            (Run::Selecting, SELECT) => Run::SelectingTwo,
            (Run::Selecting, set) => Run::OneSet(set),
            (Run::SelectingTwo, _) => Run::TwoBytes,
            (Run::Second(set), _) => {
                *run = Run::TwoBytes;
                return Some(u16::from_be_bytes([set, b]));
            }
            (Run::OneSet(_) | Run::TwoBytes, SELECT) => Run::Selecting,
            (Run::OneSet(set), _) => return Some(u16::from_be_bytes([set, b])),
            (Run::TwoBytes, set) => Run::Second(set),
        };
    }
}

/// The string of these character codes: `codes`, turned back.
pub fn text(codes: impl IntoIterator<Item = u16>) -> String {
    let mut out = String::new();
    let mut now = 0;
    for c in codes {
        let [set, b] = c.to_be_bytes();
        if set != now {
            out.extend([char::from(SELECT), char::from(set)]);
            now = set;
        }
        out.push(char::from(b));
    }
    out
}

/// The capital letters with an accent, from code 361 41 (octal) on, and the
/// accent of each: the last digit of its code from 300 on.
const ACCENTED: &[u8; 80] = b"AAAAAAAAACCCCCDEEEEEEEEGGGGGHIIIIIIIIJKLLLNNNNOOOOOOORRRSSSSTTUUUUUUUUUUWYYYYZZZ";
const ACCENT: &[u8; 80] = b"1234568ae237bff123578ef2367b31234578e3b2bf24bf123458d2bf23bfbf1234568ade3123827f";

/// An accent of another set that three letters have in them.
const COMMA_BELOW: u16 = 0x23CB;

/// If the character is drawn over the one that follows it.
pub fn stands_over(code: u16) -> bool {
    matches!(code, 0xC1..=0xC8 | 0xCA..=0xCF)
}

/// The one character that an accent and the letter after it make.
pub fn accented(accent: u16, letter: u16) -> Option<u16> {
    let letter = u8::try_from(letter).ok().filter(u8::is_ascii_alphabetic)?;
    if accent == COMMA_BELOW {
        return b"LTDltd".iter().position(|&l| l == letter).map(|at| if at < 3 { 0xF171 + at as u16 } else { 0xF1EE + at as u16 });
    }
    let accent = stands_over(accent).then(|| b"0123456789abcdef"[usize::from(accent & 15)])?;
    let at = ACCENTED.iter().zip(ACCENT).position(|pair| pair == (&letter.to_ascii_uppercase(), &accent))?;
    let small = if letter.is_ascii_lowercase() { 0x80 } else { 0 };
    // A small i has its dot already.
    (letter != b'i' || accent != b'7').then_some(0xF121 + at as u16 + small)
}

/// The accent and the letter of a letter that has its accent in it. Any
/// other code is itself.
pub fn spelled(code: u16) -> Vec<u16> {
    let parts = (0xC1..=0xCF).chain([COMMA_BELOW]).flat_map(|accent| (b'A'..=b'z').map(move |letter| [accent, letter.into()]));
    parts.into_iter().find(|&[accent, letter]| accented(accent, letter) == Some(code)).map_or_else(|| vec![code], Vec::from)
}

/// The codes of a string of bytes, a to z for A to Z.
pub fn letters(s: &[u8]) -> Vec<u16> {
    let text: String = s.iter().map(|&b| char::from(b)).collect();
    codes(&text).map(|c| u8::try_from(c).map_or(c, |b| b.to_ascii_lowercase().into())).collect()
}

/// Back to the first character set, that of a string's beginning.
pub const FIRST_SET: [u8; 2] = [SELECT, 0];

/// Which bytes of a string are each a character of the first set, and
/// whether the string ends in that set.
pub fn plain(s: &[u8]) -> (Vec<bool>, bool) {
    let mut plain = vec![false; s.len()];
    let (mut first, mut width) = (true, 1);
    let mut i = 0;
    while i < s.len() {
        if s[i] != SELECT {
            plain[i] = first;
            i += width;
            continue;
        }
        let two_bytes = s.get(i + 1) == Some(&SELECT);
        first = !two_bytes && s.get(i + 1) == Some(&0);
        width = if two_bytes { 2 } else { 1 };
        i += if two_bytes { 3 } else { 2 };
    }
    (plain, first)
}

/// The small letter of a capital, everything else as it is (SDS 14
/// `XCharImpl.LowerCase`).
pub fn lower_case(c: u16) -> u16 {
    let [set, code] = c.to_be_bytes();
    let up = match (set, code) {
        (0, b'A'..=b'Z') => 0x20,
        // The letters that are no plain letter with an accent.
        (0, 0xE1 | 0xE2 | 0xE4 | 0xE6..=0xEA | 0xEC..=0xEE) => 0x10,
        (0x23, 0x41..=0x48) => 0x20,
        // Greek.
        (0x26, 0x41..=0x5E) => 0x20,
        // Cyrillic.
        (0x27, 0x21..=0x4E | 0xA1..=0xA5) => 0x30,
        // Letters with their accent.
        (0xF1, 0x21..=0x42 | 0x44..=0x73) => 0x80,
        _ => 0,
    };
    c + up
}

/// The codes of a string with its capitals made small.
pub fn folded(s: &str) -> impl Iterator<Item = u16> + '_ {
    codes(s).map(lower_case)
}

/// Whether two strings are the same without regard to case.
pub fn equivalent(a: &str, b: &str) -> bool {
    folded(a).eq(folded(b))
}

/// The order of two strings without regard to case.
pub fn compare(a: &str, b: &str) -> Ordering {
    folded(a).cmp(folded(b))
}

/// Whether a code is an accent, which belongs to the letter after it.
fn is_accent(c: u16) -> bool {
    matches!(c, 0x00C1..=0x00CF | 0x2BC0..=0x2BDF)
}

/// Whether a string is of a pattern: `*` matches any run of characters but
/// one that ends between an accent and its letter, everything else itself
/// without regard to case (Services 11.2 `PatternsImpl`).
pub fn matches(pattern: &str, s: &str) -> bool {
    const STAR: u16 = b'*' as u16;
    let (p, s): (Vec<u16>, Vec<u16>) = (folded(pattern).collect(), folded(s).collect());
    let after_accent = |i: usize| i.checked_sub(1).and_then(|i| s.get(i)).is_some_and(|c| is_accent(*c));
    let (mut at, mut from) = (0, 0);
    // The last `*` passed, and where what follows it is being tried: only
    // that one need ever take more, so many of them cost no more time.
    let mut star: Option<(usize, usize)> = None;
    while from < s.len() {
        match (p.get(at), star) {
            (Some(&STAR), _) => {
                star = Some((at + 1, from));
                at += 1;
            }
            (Some(c), _) if *c == s[from] => (at, from) = (at + 1, from + 1),
            (_, Some((after, tried))) => {
                let next = (tried + 1..s.len()).find(|&i| !after_accent(i)).unwrap_or(s.len());
                star = Some((after, next));
                (at, from) = (after, next);
            }
            (_, None) => return false,
        }
    }
    p[at..].iter().all(|c| *c == STAR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_made_of_codes_gives_those_codes() {
        let all = [0x41, 0x2121, 0x2122, 0x42, 0xEE2D];
        assert_eq!(codes(&text(all)).collect::<Vec<_>>(), all);
        assert_eq!(text([0x48, 0x69]), "Hi");
    }

    #[test]
    fn letters_outside_ascii_are_the_same_in_either_case() {
        // Ørsted, with the capital and the small letter of set 0.
        assert!(equivalent("\u{e9}rsted", "\u{f9}RSTED"));
        // Greek alpha and beta, one set selected; the same in two bytes.
        assert!(equivalent("\u{ff}\u{26}\u{41}\u{42}", "\u{ff}\u{26}\u{61}\u{62}"));
        assert!(equivalent("\u{ff}\u{ff}\u{0}\u{26}\u{41}\u{26}\u{42}", "\u{ff}\u{26}\u{61}\u{62}"));
        // Cyrillic.
        assert!(equivalent("\u{ff}\u{27}\u{21}\u{ff}\u{0}x", "\u{ff}\u{27}\u{51}\u{ff}\u{0}X"));
        // An acute accent is not a small letter's capital.
        assert!(!equivalent("\u{c2}e", "\u{e2}e"));
        assert!(!equivalent("A", "\u{ff}\u{26}A"));
    }

    #[test]
    fn a_star_does_not_part_an_accent_from_its_letter() {
        // "café", its accent before the e.
        let cafe = "caf\u{c2}e";
        assert!(!matches("*e", cafe));
        assert!(matches("*\u{c2}E", cafe) && matches("caf*", cafe) && matches("*", cafe));
        assert!(!matches("*e*", cafe));
        assert!(matches("*e", "caf\u{c2}ee"));
        // A capital accent code is no letter.
        assert!(!matches("\u{c2}*", "\u{e2}x"));
    }

    #[test]
    fn a_string_cut_off_within_a_selection_just_ends() {
        for s in ["\u{ff}", "\u{ff}\u{ff}", "\u{ff}\u{ff}\u{0}\u{26}"] {
            assert_eq!(codes(s).count(), 0, "{s:?}");
        }
    }
}
