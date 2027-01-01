//! Where a line may end inside a word: after hyphens, and beside the
//! characters of Chinese and Japanese.

/// If a line may end between two characters, neither of them a space.
pub(super) fn may_end_between(last: u16, next: u16) -> bool {
    (is_hyphen(last) || is_wide(last) || is_wide(next)) && may_be_cut_between(last, next)
}

/// If a line may end there only for the next character's sake, a Chinese or
/// Japanese one that does not fit. No line goes back to such a place.
pub(super) fn may_end_before(last: u16, next: u16) -> bool {
    !is_hyphen(last) && !is_wide(last) && is_wide(next) && may_be_cut_between(last, next)
}

/// The same for characters of which none is Chinese or Japanese.
pub(super) fn may_end_after_hyphen(last: u16, next: u16) -> bool {
    is_hyphen(last) && may_be_cut_between(last, next)
}

/// If a word longer than its line may be cut between two characters.
pub(super) fn may_be_cut_between(last: u16, next: u16) -> bool {
    !begins_no_line(next) && !ends_no_line(last)
}

fn is_hyphen(code: u16) -> bool {
    matches!(code, 0x2D | 0x213E | 0x2F26 | 0x2F27 | 0x2F5C | 0x2F7E | 0xE12D | 0xEE2D | 0xEF23..=0xEF26)
}

/// Kanji, hanzi, kana and their marks.
fn is_wide(code: u16) -> bool {
    matches!(code, 0x2121..=0x213C | 0x2156..=0x2159 | 0x2400..=0x25FF | 0x3000..=0x7EFF | 0xA100..=0xDFFF)
}

pub(super) fn begins_no_line(code: u16) -> bool {
    let [set, c] = code.to_be_bytes();
    is_hyphen(code) || between(code) || match set {
        0 => matches!(c, b'!' | b')' | b',' | b'.' | b':' | b';' | b'>' | b'?' | b'\\' | b']' | b'}' | 0xA1 | 0xA2 | 0xB0 | 0xB7 | 0xB9..=0xBB | 0xD2 | 0xD4 | 0xE0),
        0x21 => matches!(c, 0x22..=0x25 | 0x2B | 0x2C | 0x33..=0x39 | 0x3C | 0x4D | 0x57 | 0x59 | 0x5B | 0x6C..=0x6E),
        0x24 | 0x25 => matches!(c, 0x21 | 0x23 | 0x25 | 0x27 | 0x29 | 0x43 | 0x63 | 0x65 | 0x67 | 0x6E | 0x75 | 0x76),
        _ => false,
    }
}

fn ends_no_line(code: u16) -> bool {
    let [set, c] = code.to_be_bytes();
    between(code) || match set {
        0 => matches!(c, b'#' | b'$' | b'&' | b'(' | b'<' | b'@' | b'[' | b'{' | 0xA3..=0xA5 | 0xA7 | 0xA9..=0xAB | 0xB5 | 0xB6 | 0xBF),
        0x21 => matches!(c, 0x4C | 0x56 | 0x58 | 0x5A),
        _ => false,
    }
}

/// Signs that stay between their neighbors.
fn between(code: u16) -> bool {
    matches!(code, 0x2A | 0x2B | 0x2F | 0x3D | 0x7C | 0xB4 | 0xB8 | 0x2142 | 0x2162 | 0x2165 | 0x2166 | 0x2168)
}
