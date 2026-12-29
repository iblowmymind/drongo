//! What a person types in a browser as a workstation's string, and back:
//! Unicode and the Xerox Character Code Standard (XSIS 058404).  A string is
//! kept as its bytes, one `char` each, as everywhere in Drongo; an accent
//! stands before its letter.

use crate::print::interpress::accents;
use crate::xns::xchar;

/// Characters of set 0 that are not ASCII's.
const FIRST_SET: [(u8, char); 72] = [
    (0xA1, '¡'), (0xA2, '¢'), (0xA3, '£'), (0xA5, '¥'), (0xA7, '§'), (0xA9, '‘'), (0xAA, '“'), (0xAB, '«'), (0xAC, '←'), (0xAD, '↑'), (0xAE, '→'), (0xAF, '↓'),
    (0xB0, '°'), (0xB1, '±'), (0xB2, '²'), (0xB3, '³'), (0xB4, '×'), (0xB5, 'µ'), (0xB6, '¶'), (0xB7, '·'), (0xB8, '÷'), (0xB9, '’'), (0xBA, '”'), (0xBB, '»'),
    (0xBC, '¼'), (0xBD, '½'), (0xBE, '¾'), (0xBF, '¿'), (0xD0, '―'), (0xD1, '¹'), (0xD2, '®'), (0xD3, '©'), (0xD4, '™'), (0xD5, '♪'), (0xDC, '⅛'), (0xDD, '⅜'),
    (0xDE, '⅝'), (0xDF, '⅞'), (0xE0, 'Ω'), (0xE1, 'Æ'), (0xE2, 'Ð'), (0xE3, 'ª'), (0xE4, 'Ħ'), (0xE6, 'Ĳ'), (0xE7, 'Ŀ'), (0xE8, 'Ł'), (0xE9, 'Ø'), (0xEA, 'Œ'),
    (0xEB, 'º'), (0xEC, 'Þ'), (0xED, 'Ŧ'), (0xEE, 'Ŋ'), (0xEF, 'ŉ'), (0xF0, 'ĸ'), (0xF1, 'æ'), (0xF2, 'đ'), (0xF3, 'ð'), (0xF4, 'ħ'), (0xF5, 'ı'), (0xF6, 'ĳ'),
    (0xF7, 'ŀ'), (0xF8, 'ł'), (0xF9, 'ø'), (0xFA, 'œ'), (0xFB, 'ß'), (0xFC, 'þ'), (0xFD, 'ŧ'), (0xFE, 'ŋ'),
    // Read only: `$` is typed as ASCII's.
    (0xA4, '$'), (0xD6, '♪'), (0xE5, 'Þ'), (0xA6, '#'),
];

/// Those of other sets: the dashes and the bullet.
const OTHER_SETS: [(u16, char); 3] = [(0xEF24, '–'), (0xEF25, '—'), (0xEF66, '•')];

/// The accents, each with its letters and what the two are together.
const ACCENTED: [(u8, &str, &str); 9] = [
    (0xC1, "AEIOUaeiou", "ÀÈÌÒÙàèìòù"),
    (0xC2, "AEIOUYCLNRSZaeiouyclnrsz", "ÁÉÍÓÚÝĆĹŃŔŚŹáéíóúýćĺńŕśź"),
    (0xC3, "AEIOUaeiou", "ÂÊÎÔÛâêîôû"),
    (0xC4, "ANOano", "ÃÑÕãñõ"),
    (0xC8, "AEIOUYaeiouy", "ÄËÏÖÜŸäëïöüÿ"),
    (0xCA, "AUau", "ÅŮåů"),
    (0xCB, "CSTcst", "ÇŞŢçşţ"),
    (0xCE, "AEae", "ĄĘąę"),
    (0xCF, "CDENRSTZcenrsz", "ČĎĚŇŘŠŤŽčěňřšž"),
];

/// What was typed, as a workstation's string with its lines ended by CR; or
/// the characters there are none for.
pub fn typed(text: &str) -> Result<String, String> {
    let mut codes: Vec<u16> = Vec::new();
    let mut unknown = String::new();
    for c in text.replace("\r\n", "\n").chars() {
        match c {
            '\n' | '\r' => codes.push(0x0D),
            '\t' | ' '..='~' => codes.push(c as u16),
            '\u{A0}' => codes.push(0x20),
            '…' => codes.extend([0x2E; 3]),
            _ => {
                let plain = FIRST_SET.iter().find(|(_, u)| *u == c).map(|(b, _)| u16::from(*b));
                let accented = || ACCENTED.iter().find_map(|(accent, letters, both)| Some([u16::from(*accent), letters.chars().zip(both.chars()).find(|(_, u)| *u == c)?.0 as u16]));
                if let Some(code) = plain.or_else(|| OTHER_SETS.iter().find(|(_, u)| *u == c).map(|(code, _)| *code)) {
                    codes.push(code);
                } else if let Some(two) = accented() {
                    codes.extend(two);
                } else if !unknown.contains(c) {
                    unknown.push(c);
                }
            }
        }
    }
    if unknown.is_empty() { Ok(xchar::text(codes)) } else { Err(unknown) }
}

/// A workstation's string as it is read; a character that has no Unicode
/// here is a replacement character.
pub fn read(string: &str) -> String {
    let mut out = String::new();
    // An accented letter of set 0xF1 is its accent and its letter.
    let mut codes = xchar::codes(string).flat_map(|c| accents::parts(c).map_or([Some(c), None], |(a, l)| [Some(a.into()), Some(l.into())])).flatten().peekable();
    while let Some(c) = codes.next() {
        let accent = ACCENTED.iter().find(|(a, ..)| u16::from(*a) == c);
        let both = accent.and_then(|(_, letters, both)| codes.peek().and_then(|next| letters.chars().zip(both.chars()).find(|(l, _)| *l as u16 == *next)));
        if let Some((_, both)) = both {
            codes.next();
            out.push(both);
            continue;
        }
        out.push(match c {
            0x0D | 0x0A => '\n',
            0x09 | 0x20..=0x7E => char::from(c as u8),
            _ => {
                let first = u8::try_from(c).ok().and_then(|b| FIRST_SET.iter().find(|(x, _)| *x == b)).map(|(_, u)| *u);
                first
                    .or_else(|| OTHER_SETS.iter().find(|(x, _)| *x == c).map(|(_, u)| *u))
                    .or_else(|| xerox_documents::unicode::character(c))
                    .unwrap_or(char::REPLACEMENT_CHARACTER)
            }
        });
    }
    out
}

/// A file's name as it is read: a workstation's string, or UTF-8 where a
/// name of this computer's came as it was.
pub fn file_name(name: &[u8]) -> String {
    match std::str::from_utf8(name) {
        Ok(s) => s.to_string(),
        Err(_) => read(&name.iter().map(|b| char::from(*b)).collect::<String>()),
    }
}

/// A file's name typed or uploaded, as a workstation shows it; one with
/// characters it does not have stays as it is.
pub fn typed_name(name: &str) -> Vec<u8> {
    typed(name).map_or_else(|_| name.as_bytes().to_vec(), |s| s.chars().map(|c| c as u8).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_is_read_again_and_an_accent_stands_before_its_letter() {
        let text = "Café “Ørsted” – it’s $5…\nÜber";
        let sent = typed(text).unwrap();
        assert!(sent.starts_with("Caf\u{C2}e \u{AA}\u{E9}rsted\u{BA} \u{FF}\u{EF}\u{24}\u{FF}\u{0} it\u{B9}s $5...\r\u{C8}U"), "{sent:?}");
        assert_eq!(read(&sent), text.replace('…', "..."));
        for (_, letters, both) in ACCENTED {
            assert_eq!(letters.chars().count(), both.chars().count(), "{both}");
        }
    }

    #[test]
    fn a_character_no_workstation_has_is_named_and_one_not_known_is_seen_to_be_missing() {
        assert_eq!(typed("Lunch? 🍕 or 🍜 🍕").unwrap_err(), "🍕🍜");
        assert_eq!(read("a\u{FF}\u{26}\u{41}"), "aΑ");
        assert_eq!(read("a\u{FF}\u{FE}\u{9F}"), "a\u{FFFD}");
        // The accented letter of a font's set.
        assert_eq!(read("Caf\u{FF}\u{F1}\u{B1}"), "Café");
        // Quick Art star (XCCS 0x217A) surrounding ASCII after returning to set 0.
        assert_eq!(file_name(b"\xff!zz\xff\x00XPI 1\xff!zz"), "★★XPI 1★★");
    }

    #[test]
    fn a_files_name_is_kept_as_a_workstation_shows_it_and_read_from_either() {
        assert_eq!(typed_name("Café 1"), b"Caf\xC2e 1");
        assert_eq!(file_name(b"Re: Caf\xC2e 1"), "Re: Café 1");
        assert_eq!(typed_name("🍕"), "🍕".as_bytes());
        assert_eq!(file_name("Café 🍕".as_bytes()), "Café 🍕");
    }
}
