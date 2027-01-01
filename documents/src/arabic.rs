//! The shapes of Arabic letters. A document stores the letter; what stands
//! beside it decides which of its shapes is shown.

/// How a letter goes together with those beside it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Joins {
    No,
    /// On both sides.
    Both,
    /// With the one before it only.
    Before,
    /// A sign above or below a letter, which the letters join through.
    Through,
}

/// A letter's shapes: the one at a word's beginning, which the one inside a
/// word follows, and the one at its end.
struct Shapes {
    first: Option<u16>,
    last: u16,
}

const fn both(first: u16) -> Shapes {
    Shapes { first: Some(first), last: first + 2 }
}

const fn before(last: u16) -> Shapes {
    Shapes { first: None, last }
}

/// Keeps the letters on its two sides apart.
const APART: u16 = 0xE0FE;
/// The stroke that makes a word longer. It looks the same everywhere.
const STROKE: u16 = 0xE060;

fn shapes(code: u16) -> Option<Shapes> {
    Some(match code {
        // The standard letters. Hamza stands alone.
        0xE042..=0xE045 => before(0xF521 + (code - 0xE042)),
        0xE046 => both(0xF525),
        0xE047 => before(0xF528),
        0xE048 => both(0xF529),
        0xE049 => before(0xF52C),
        0xE04A..=0xE04E => both(0xF52D + 3 * (code - 0xE04A)),
        0xE04F..=0xE052 => before(0xF53C + (code - 0xE04F)),
        0xE053..=0xE05A => both(0xF540 + 3 * (code - 0xE053)),
        0xE061..=0xE067 => both(0xF558 + 3 * (code - 0xE061)),
        0xE068 | 0xE069 => before(0xF56D + (code - 0xE068)),
        0xE06A => both(0xF56F),
        // Those of other languages written in Arabic letters.
        0xE0A1 => both(0xF5A7),
        0xE0A2 | 0xE0A3 => both(0xF5EC + 3 * (code - 0xE0A2)),
        0xE0A4 => before(0xF5F2),
        0xE0A5 => both(0xF5F5),
        0xE0A6 => before(0xF5F8),
        0xE0A7 => both(0xF621),
        0xE0A8 | 0xE0A9 => before(0xF624 + (code - 0xE0A8)),
        0xE0AA => Shapes { first: Some(0xF567), last: 0xF626 },
        0xE0AB | 0xE0AC => both(0xF627 + 3 * (code - 0xE0AB)),
        0xE0AD | 0xE0AE => before(0xF62D + (code - 0xE0AD)),
        0xE0AF => Shapes { first: Some(0xF56F), last: 0xF62F },
        0xE0B1..=0xE0B3 => both(0xF630 + 3 * (code - 0xE0B1)),
        0xE0B4..=0xE0B6 => before(0xF639 + (code - 0xE0B4)),
        0xE0B7..=0xE0B9 => both(0xF63C + 3 * (code - 0xE0B7)),
        0xE0BA => before(0xF645),
        0xF5AA => Shapes { first: Some(0xF56F), last: 0xF56E },
        0xF5F3 => Shapes { first: Some(0xF55E), last: 0xF5F3 },
        _ => return None,
    })
}

fn joins(code: u16) -> Joins {
    match code {
        // The codes without a letter in the standard are taken for one.
        0xE05B..=0xE05F | STROKE | 0xF5AA | 0xF5DF | 0xF5F3 => Joins::Both,
        0xE06B..=0xE073 | 0xE1C1..=0xE1CA | 0xE1CE | 0xE1CF | 0xF5A1..=0xF5A6 => Joins::Through,
        0xE12C | 0xF57A..=0xF57E => Joins::No,
        // A letter typed in one of its shapes, or a Hebrew one.
        0xF521..=0xF5FE => Joins::Before,
        0xE121..=0xE1FE => Joins::Both,
        _ => match shapes(code) {
            Some(Shapes { first: Some(_), .. }) => Joins::Both,
            Some(Shapes { first: None, .. }) => Joins::Before,
            None => Joins::No,
        },
    }
}

/// The letter that a shape shows, or the character itself.
pub(super) fn letter(shape: u16) -> u16 {
    let shows = |code: &u16| shapes(*code).is_some_and(|Shapes { first, last }| last == shape || first.is_some_and(|first| first == shape || first + 1 == shape));
    (0xE042..=0xE0BA).find(shows).unwrap_or(shape)
}

/// Whether the character is a sign above or below the letter before it, and
/// takes no room.
pub(super) fn is_sign(code: u16) -> bool {
    matches!(code, 0xE06B..=0xE073)
}

/// If the letter at a place joins the next one, signs between them aside.
fn goes_on(codes: &[u16], at: usize) -> bool {
    joins(codes[at]) == Joins::Both
        && codes[at + 1..].iter().take_while(|&&code| code != APART).map(|&code| joins(code)).find(|&joins| joins != Joins::Through).is_some_and(|joins| joins != Joins::No)
}

/// The shapes that the letters of a text take.
pub(super) fn joined(codes: &[u16]) -> Vec<u16> {
    let mut from_before = false;
    (0..codes.len()).map(|at| {
        let code = codes[at];
        if joins(code) == Joins::Through {
            return code;
        }
        let goes_on = goes_on(codes, at);
        let joined = std::mem::replace(&mut from_before, goes_on);
        match (shapes(code), goes_on, joined) {
            (Some(Shapes { first: Some(first), .. }), true, false) => first,
            (Some(Shapes { first: Some(first), .. }), true, true) => first + 1,
            (Some(Shapes { last, .. }), false, true) => last,
            _ => code,
        }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALEF: u16 = 0xE047;
    const BEH: u16 = 0xE048;
    const VOWEL: u16 = 0xE06B;

    #[test]
    fn a_letter_takes_the_shape_of_its_place_in_the_word() {
        assert_eq!(joined(&[BEH, BEH, BEH, 0x20, BEH]), [0xF529, 0xF52A, 0xF52B, 0x20, BEH]);
        // Alef joins nothing behind it.
        assert_eq!(joined(&[BEH, ALEF, BEH]), [0xF529, 0xF528, BEH]);
        assert_eq!(joined(&[BEH, APART, BEH]), [BEH, APART, BEH]);
    }

    #[test]
    fn letters_join_through_a_vowel_sign() {
        assert_eq!(joined(&[BEH, VOWEL, BEH]), [0xF529, VOWEL, 0xF52B]);
    }

    #[test]
    fn each_shape_shows_its_letter() {
        for code in 0xE042..=0xE05A {
            for shape in joined(&[BEH, code, BEH]) {
                assert!([BEH, code].contains(&letter(shape)), "{code:04X} as {shape:04X}");
            }
        }
        assert_eq!(letter(0x41), 0x41);
    }
}
