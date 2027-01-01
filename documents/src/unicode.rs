//! Unicode and the characters of Xerox workstations (XSIS 058605), for
//! mail with the internet and for the text of printed pages.  There a letter
//! with an accent is the accent and then the letter.

use crate::xchar;
use unicode_normalization::UnicodeNormalization;

/// A Xerox accent and Unicode's, which follows its letter.
const ACCENTS: [(u16, char); 13] = [
    (0xC1, '\u{300}'),
    (0xC2, '\u{301}'),
    (0xC3, '\u{302}'),
    (0xC4, '\u{303}'),
    (0xC5, '\u{304}'),
    (0xC6, '\u{306}'),
    (0xC7, '\u{307}'),
    (0xC8, '\u{308}'),
    (0xCA, '\u{30A}'),
    (0xCB, '\u{327}'),
    (0xCD, '\u{30B}'),
    (0xCE, '\u{328}'),
    (0xCF, '\u{30C}'),
];

/// Runs of characters that follow one another in both: the first code, and
/// the characters from there on; a blank is a code left out.
const RUNS: [(u16, &str); 13] = [
    // The keyboard's dollar is the currency sign's code.
    (0x20, " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~"),
    (0xA1, "¡¢£ ¥ § ‘“«←↑→↓°±²³×µ¶·÷’”»¼½¾¿"),
    (0xD0, "―¹®©™♪      ⅛⅜⅝⅞"),
    (0xE0, "\u{2126}ÆĐªĦ ĲĿŁØŒºÞŦŊŉĸæđðħıĳŀłøœßþŧŋ"),
    (0x2641, "ΑΒ ΓΔΕ  ΖΗΘΙΚΛΜΝΞΟΠ ΡΣ ΤΥΦΧΨΩ"),
    (0x2661, "αβ γδε  ζηθικλμνξοπ ρσςτυφχψω"),
    (0x2721, "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ"),
    (0x2751, "абвгдеёжзийклмнопрстуфхцчшщъыьэюя"),
    (0xEE2D, "−"),
    (0xEF24, "–—"),
    (0xEF28, "„"),
    (0xEF42, "≪≫"),
    (0xEF66, "•"),
];

/// Characters Xerox has none of, and what is written for them.
fn instead(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{A0}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}' => " ",
        // Invisible: hyphenation, joining, direction, the look of an emoji.
        '\u{AD}' | '\u{34F}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' => "",
        '\u{2028}' | '\u{2029}' => "\r",
        '…' => "...",
        '‐' | '‑' | '‒' => "-",
        '‚' => ",",
        '‹' => "<",
        '›' => ">",
        '€' => "EUR",
        '✓' | '✔' => "*",
        _ => return None,
    })
}

fn code(c: char) -> Option<u16> {
    RUNS.iter().find_map(|(first, run)| run.chars().position(|r| r == c && (r != ' ' || *first == 0x20)).map(|n| first + n as u16))
}

/// The Unicode accent, which follows its letter, of a Xerox one, which
/// stands before it.
pub fn accent(code: u16) -> Option<char> {
    ACCENTS.iter().find(|a| a.0 == code).map(|a| a.1)
}

/// The Unicode character of any code but an accent's.
pub fn character(code: u16) -> Option<char> {
    match code {
        0xA4 => return Some('$'),
        0xF121..=0xF1FF => return ligature(code),
        // Arabic and Hebrew, whose sets follow the same order.
        0xE02C | 0xE03B | 0xE03F | 0xE041..=0xE05A | 0xE060..=0xE072 => return char::from_u32(u32::from(code) - 0xE000 + 0x5E0),
        0xE030..=0xE039 => return char::from_u32(u32::from(code) - 0xE030 + 0x660),
        0xE140..=0xE15A => return char::from_u32(u32::from(code) - 0xE140 + 0x5D0),
        // The punctuation, kana and kanji of the Japanese standard.
        0x2121..=0x227E | 0x2421..=0x257E | 0x3021..=0x737E => {
            let euc = code.to_be_bytes().map(|b| b | 0x80);
            let (text, bad) = encoding_rs::EUC_JP.decode_without_bom_handling(&euc);
            return text.chars().next().filter(|_| !bad);
        }
        _ => {}
    }
    RUNS.iter().find_map(|(first, run)| run.chars().nth(usize::from(code.checked_sub(*first)?)).filter(|r| *r != ' ' || code == 0x20))
}

/// Text in Xerox characters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Written {
    pub text: String,
    /// The characters written as a question mark, for want of one.
    pub lost: usize,
    pub letters: usize,
}

impl Written {
    /// Whether it still says what it said.
    pub fn readable(&self) -> bool {
        self.lost * 20 <= self.letters
    }
}

/// Text from the internet in Xerox characters, each line ending with a
/// carriage return.
pub fn to_xerox(s: &str) -> Written {
    let mut codes: Vec<u16> = Vec::with_capacity(s.len());
    let (mut lost, mut letters) = (0, 0);
    let mut before = ' ';
    // A letter the standard has whole, such as й, stays whole.
    for c in s.nfc().flat_map(|c| if code(c).is_some() { vec![c] } else { c.nfd().collect() }) {
        letters += 1;
        let after_return = before == '\r';
        before = c;
        match c {
            '\n' if after_return => {}
            '\r' | '\n' => codes.push(0x0D),
            '\t' => codes.push(0x09),
            c if c.is_control() => {}
            c => {
                if let Some(c) = code(c) {
                    codes.push(c);
                } else if let Some((accent, _)) = ACCENTS.iter().find(|a| a.1 == c) {
                    // It stands before its letter.
                    let at = codes.len().saturating_sub(1);
                    codes.insert(at, *accent);
                } else if let Some(s) = instead(c) {
                    codes.extend(s.bytes().map(u16::from));
                } else {
                    // One question mark for a run of them.
                    if codes.last() != Some(&u16::from(b'?')) {
                        codes.push(b'?'.into());
                    }
                    lost += 1;
                }
            }
        }
    }
    Written { text: xchar::text(codes), lost, letters }
}

/// Text of a workstation in Unicode, each line ending with a line feed.
pub fn to_unicode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut accents: Vec<char> = Vec::new();
    for c in xchar::codes(s) {
        if let Some(accent) = accent(c) {
            accents.push(accent);
            continue;
        }
        match c {
            // A paragraph and a new line of a document.
            0x0D | 0x0A | 0x1D => out.push('\n'),
            0x09 => out.push('\t'),
            c => out.push(character(c).unwrap_or('\u{FFFD}')),
        }
        out.extend(accents.drain(..).rev());
    }
    out.nfc().collect()
}

/// The letters with an accent from code 361 41 (octal) on, for display; the
/// small ones are 200 (octal) higher.
const LIGATURES: &str = "ÀÁÂÃĀĂÄÅĄĆĈĊÇČĎÈÉÊĒĖËĘĚǴĜĞĠĢĤÌÍÎĨĪİÏĮĴĶĹĻĽŃÑŅŇÒÓÔÕŌÖŐŔŖŘŚŜŞŠŢŤÙÚÛŨŪŬÜŮŰŲŴỲÝŶŸŹŻŽ";

fn ligature(code: u16) -> Option<char> {
    let small = code & 0x80 != 0;
    let c = LIGATURES.chars().nth(usize::from((code & 0x7F).checked_sub(0x21)?))?;
    if small { c.to_lowercase().next() } else { Some(c) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_with_accents_and_other_alphabets_come_back_as_they_were() {
        for s in ["Grüße aus Zürich, señor", "Ελληνικός", "Привет, Ёжик", "«Łódź» – 20 °C — “ok”", "price: $5 & more", "façade ŷ Ő", "two\nlines\tand a tab"] {
            let w = to_xerox(s);
            assert_eq!((w.lost, to_unicode(&w.text).as_str()), (0, s));
            assert!(w.text.chars().all(|c| u8::try_from(c).is_ok()));
        }
        assert_eq!(to_xerox("ü").text, "\u{C8}u");
        assert_eq!(to_xerox("a\r\nb").text, "a\rb");
    }

    #[test]
    fn the_codes_are_those_of_the_character_code_standard() {
        // XSIS 058605: chapter 3, in octal.
        for (c, set, low) in [('—', 0o357, 0o45), ('•', 0o357, 0o146), ('−', 0o356, 0o55), ('\u{2126}', 0, 0o340), ('Σ', 0o46, 0o126), ('μ', 0o46, 0o157), ('ω', 0o46, 0o175), ('ß', 0, 0o373), ('ŋ', 0, 0o376), ('½', 0, 0o275), ('⅞', 0, 0o337), ('ø', 0, 0o371), ('Ł', 0, 0o350), ('»', 0, 0o273)] {
            assert_eq!(code(c), Some(u16::from_be_bytes([set, low])), "{c}");
        }
    }

    #[test]
    fn what_cannot_be_written_is_counted_and_leaves_one_mark() {
        let w = to_xerox("Hi 日本語 there");
        assert_eq!((w.text.as_str(), w.lost, w.readable()), ("Hi ? there", 3, false));
        assert!(to_xerox("A long enough line of text with one 🎉 in it.").readable());
        assert_eq!(to_xerox("a\u{200B}b\u{A0}c…").text, "ab c...");
    }

    #[test]
    fn the_letters_for_display_are_read_too() {
        assert_eq!(to_unicode(&xchar::text([0xF1A1, 0xF121])), "àÀ");
        assert_eq!([0x2122, 0x2422, 0x306C, 0x737F].map(character), [Some('、'), Some('あ'), Some('一'), None]);
        assert_eq!(LIGATURES.chars().count(), 80);
    }
}
