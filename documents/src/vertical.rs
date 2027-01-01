//! Text that runs from the top down, in lines from the right to the left, as
//! frames for Japanese text can have it.
use super::text::{Placement, Style};

/// Which way a block's lines run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Orientation {
    #[default]
    Across,
    Down,
}

impl Orientation {
    /// The code of the character that is shown for one.
    pub fn form(self, code: u16) -> u16 {
        match self {
            Orientation::Across => code,
            Orientation::Down => upright(code),
        }
    }

    /// Whether a character does not show: Arabic does not run down.
    pub fn leaves_out(self, code: u16) -> bool {
        self == Orientation::Down && code >> 8 == 0xE0
    }
}

/// Small letters of hiragana, which katakana has at the same places with two more.
const SMALL: [u8; 12] = [0x21, 0x23, 0x25, 0x27, 0x29, 0x43, 0x63, 0x65, 0x67, 0x6E, 0x75, 0x76];

/// The character shown for one in a line that runs down. Punctuation, brackets
/// and small letters have forms for it in a set of their own. Most fonts do not
/// have that set, and then a box is shown.
fn upright(code: u16) -> u16 {
    let [set, c] = code.to_be_bytes();
    let small = |first: u16, count: usize| SMALL[..count].iter().position(|&s| s == c).map(|i| first + i as u16);
    let own = match (set, c) {
        (0, 0x24) => return 0xA4,
        (0x21, 0x22 | 0x24) => Some(0x21),
        (0x21, 0x23 | 0x25) => Some(0x22),
        (0x21, 0x3C) => Some(0x25),
        (0x21, 0x3E) | (0xEF, 0x22) => Some(0x27),
        (0x21, 0x42) => Some(0x29),
        (0x21, 0x44 | 0x45) => Some(u16::from(c) - 0x44 + 0x2B),
        (0x21, 0x4C | 0x4D) => Some(u16::from(c) - 0x4C + 0x2F),
        (0x21, 0x56..=0x5B) => Some(u16::from(c) - 0x56 + 0x39),
        (0x21, 0x62) => Some(0x5D),
        (0x21, 0x65 | 0x66) => Some(u16::from(c) - 0x65 + 0x60),
        (0x22, 0x2E) => Some(0x62),
        (0x22, 0x2D) => Some(0x63),
        (0x22, 0x3A | 0x3B) => Some(u16::from(c) - 0x3A + 0x64),
        (0x23, 0xC3) => Some(0x23),
        (0x24, _) => small(0x40, 10),
        (0x25, _) => small(0x4A, 12),
        (0x2E, 0x21..=0x38) => Some(u16::from(c) - 0x21 + 0x66),
        (0xEE, 0x7E) => Some(0x28),
        (0xEE, 0x2D) => Some(0x5C),
        (0xEF, 0x24) => Some(0xA1),
        (0xEF, 0x25) => Some(0x26),
        (0xEF, 0x2A | 0x2B) => Some(u16::from(c) - 0x2A + 0x35),
        _ => None,
    };
    own.map_or(code, |own| 0x2F00 | own)
}

/// The character that was typed for one that is shown. Of a few that have the
/// same form it is the first.
pub(super) fn typed(code: u16) -> u16 {
    let sets = [0x21, 0x22, 0x23, 0x24, 0x25, 0x2E, 0xEE, 0xEF];
    let all = || sets.into_iter().flat_map(|set: u16| (0x21..=0xFE).map(move |c| set << 8 | c));
    if is_form(code) { all().find(|&typed| upright(typed) == code).unwrap_or(code) } else { code }
}

/// Whether a character is one of the forms.
pub(super) fn is_form(code: u16) -> bool {
    code >> 8 == 0x2F
}

/// Whether a full line is spread at one of the forms.
pub(super) fn spread(code: u16) -> bool {
    matches!(code, 0x2F21 | 0x2F22 | 0x2F25 | 0x2F39..=0x2F3C | 0x2F40..=0x2F55)
}

/// How far large letters are raised above an ordinary line, and letters of
/// every size to the right of one that runs down.
pub(super) fn raised(style: &Style) -> i32 {
    let s = i32::from(style.face.size);
    let d = (s + 3) / 10;
    match style.placement {
        Placement::OnLine => 0,
        Placement::Sub => d - (3 * s + 5) / 10,
        Placement::SubSub => 2 * d - (s + 1) / 2,
        Placement::SubSuper => (s + 5) / 10,
        Placement::Super => (s + 1) / 2 - d,
        Placement::SuperSub => (s + 2) / 4,
        Placement::SuperSuper => (9 * s + 5) / 10 - 2 * d,
    }
}

/// How far down a line the box goes that stands for a character no font has,
/// on the screen and on paper.
pub(super) fn missing(style: &Style) -> [i32; 2] {
    let size = i32::from(style.face.size);
    [size, 35 * size]
}
