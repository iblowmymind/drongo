//! Accented letters: a string has the accent before its letter (XSIS
//! 058404), a font one character for both, in character set 0xF1.  The
//! master's maker turns the one into the other, as SDS 14's break page
//! does (`RenderingCodeImpl`).

const SET: u16 = 0xF100;

/// An accent, and the letters it goes with, each with its code in set
/// 0xF1.
const ACCENTS: [(u8, &[(u8, u8)]); 7] = [
    (0xC1, &[(b'A', 0x21), (b'a', 0xA1), (b'E', 0x30), (b'e', 0xB0), (b'I', 0x3E), (b'i', 0xBE), (b'O', 0x4F), (b'o', 0xCF), (b'U', 0x5F), (b'u', 0xDF)]),
    (0xC2, &[(b'A', 0x22), (b'a', 0xA2), (b'E', 0x31), (b'e', 0xB1), (b'I', 0x3F), (b'i', 0xBF), (b'O', 0x50), (b'o', 0xD0), (b'U', 0x60), (b'u', 0xE0)]),
    (0xC3, &[(b'A', 0x23), (b'a', 0xA3), (b'E', 0x32), (b'e', 0xB2), (b'I', 0x40), (b'i', 0xC0), (b'O', 0x51), (b'o', 0xD1), (b'U', 0x61), (b'u', 0xE1)]),
    (0xC4, &[(b'A', 0x24), (b'a', 0xA4), (b'N', 0x4C), (b'n', 0xCC), (b'O', 0x52), (b'o', 0xD2)]),
    (0xC8, &[(b'A', 0x27), (b'a', 0xA7), (b'E', 0x35), (b'e', 0xB5), (b'I', 0x44), (b'i', 0xC4), (b'O', 0x54), (b'o', 0xD4), (b'U', 0x65), (b'u', 0xE5)]),
    (0xCA, &[(b'A', 0x28), (b'a', 0xA8)]),
    (0xCB, &[(b'C', 0x2D), (b'c', 0xAD)]),
];

/// The characters a font shows for these codes of a string.
pub fn rendered(codes: impl IntoIterator<Item = u16>) -> Vec<u16> {
    let mut codes = codes.into_iter().peekable();
    let mut out = Vec::new();
    while let Some(c) = codes.next() {
        let letters = ACCENTS.iter().find(|(a, _)| u16::from(*a) == c).map_or(&[][..], |(_, l)| l);
        let both = letters.iter().find(|(l, _)| codes.next_if_eq(&u16::from(*l)).is_some());
        out.push(both.map_or(c, |(_, code)| SET | u16::from(*code)));
    }
    out
}

/// The accent and the letter of an accented character.
pub fn parts(code: u16) -> Option<(u8, u8)> {
    ACCENTS.iter().flat_map(|(a, l)| l.iter().map(move |(letter, c)| (*a, *letter, *c))).find(|(.., c)| SET | u16::from(*c) == code).map(|(a, letter, _)| (a, letter))
}

/// The letter of an accented character, for a face that has only letters.
pub fn letter(code: u16) -> Option<u8> {
    parts(code).map(|(_, letter)| letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_accent_and_its_letter_are_one_character_of_a_font_and_another_stands_as_it_is() {
        let codes = |b: &[u8]| rendered(b.iter().map(|b| u16::from(*b)));
        assert_eq!(codes(b"Caf\xC2e"), [0x43, 0x61, 0x66, 0xF1B1]);
        assert_eq!(codes(b"\xC2x\xC8"), [0xC2, 0x78, 0xC8]);
        assert_eq!((letter(0xF1B1), letter(0xF120)), (Some(b'e'), None));
    }
}
