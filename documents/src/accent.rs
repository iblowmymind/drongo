//! Accents over and under letters: which characters stand on which, and where.
//! Classic and Modern came with files that say it for each letter and accent;
//! in other fonts an accent stands in the middle of its letter.
use super::screen_font::Face;
use super::store::FontStyle;
use super::words;
use super::layout::SPACE;
use super::xchar::{accented, stands_over};

/// As many as stand on one letter.
const MOST: usize = 3;
const CIRCUMFLEX: u16 = 0xC3;
const BREVE: u16 = 0xC6;
const LINE_BELOW: u16 = 0xCC;
/// What stands on a circumflex or a breve: in this order the characters that are
/// both follow one another.
const OTHERS: [u16; 4] = [0x23C0, 0xC1, 0xC2, 0xC4];
/// The first size of Classic and Modern at which only some of the letters that
/// have their accent in them are used, as in every size of other fonts.
const LARGE: u8 = 30;
/// Whether each of these letters is, by its place among them.
const LETTERS: &[u8; 80] = b"11110011000010011100100000000111000100000001001111010000000000111000100000000000";

/// The accents by their place in the files: first those of the first character
/// set, four that are two in one, and so on.
const ACCENTS: [u16; 40] = [
    0xC1, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xCA, 0xCB, 0xCC, 0xCD, 0xCE, 0xCF, 0x23B4, 0x23B5, 0x23B6, 0x23B7, 0x23C0, 0x23C3, 0x23C4, 0x23C5, 0x23C6, 0x23C7, 0x23C9, 0x23CB, 0x23CC,
    0x23CE, 0x23D1, 0x23D2, 0x23D4, 0x23D5, 0x23D6, 0x23D7, 0x23D9, 0x23DA, 0x23DB, 0x23DD, 0x23DE, 0x23DF,
];

/// Whether an accent goes under its letter.
pub(super) fn is_below(accent: u16) -> bool {
    matches!(accent, 0xCB | 0xCC | 0xCE | 0x23D1..=0x23D9 | 0x23DB)
}

/// Whether a letter behind the character can have it as its accent.
fn stands(code: u16) -> bool {
    ACCENTS.contains(&code) && !matches!(code, 0x23B4..=0x23B7 | 0x23C4..=0x23C7)
}

/// Whether accents can stand on the character.
fn carries(code: u16) -> bool {
    matches!(code, 0x41..=0x5A | 0x61..=0x7A | 0xE1..=0xE2 | 0xE4..=0xEA | 0xEC..=0xFE | 0x2341..=0x2348 | 0x2361..=0x2368 | 0x2721..=0x274E | 0x2751..=0x277E | 0x27A1..=0x27A5 | 0x27D1..=0x27D5)
}

/// The one character for two accents over a letter, in either order.
pub(super) fn double(one: u16, other: u16, face: Face) -> Option<u16> {
    let with = |other| OTHERS.iter().position(|&a| a == other).map(|at| at as u16);
    match (one, other) {
        // Only Classic and Modern have these.
        _ if !face.is_sized() => None,
        (CIRCUMFLEX, other) | (other, CIRCUMFLEX) => with(other).map(|at| 0x23B4 + at),
        (BREVE, other) | (other, BREVE) => with(other).map(|at| 0x23C4 + at),
        _ => None,
    }
}

/// The accents that one is made of.
pub(super) fn parts(accent: u16) -> impl Iterator<Item = u16> {
    let both = match accent {
        0x23B4..=0x23B7 => [CIRCUMFLEX, OTHERS[usize::from(accent - 0x23B4)]],
        0x23C4..=0x23C7 => [BREVE, OTHERS[usize::from(accent - 0x23C4)]],
        _ => [accent, 0],
    };
    both.into_iter().filter(|&code| code != 0)
}

/// A letter and what stands on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Letter {
    pub code: u16,
    /// Zeros behind the last one.
    pub accents: [u16; MOST],
}

/// The ready-made letter that a text begins with, as lines that run down have it:
/// they put no other accents on their letters.
pub(super) fn ready(text: &[u16]) -> Option<(Letter, usize)> {
    let &[accent, letter, ..] = text else { return None };
    let code = if letter == SPACE && accent != LINE_BELOW && stands_over(accent) { accent } else { accented(accent, letter)? };
    Some((Letter { code, accents: [0; MOST] }, 2))
}

/// The letter that a text begins with when its accents come first, and how many
/// characters it is made of.
pub(super) fn letter(text: &[u16], face: Face) -> Option<(Letter, usize)> {
    if let &[accent, letter, ..] = text {
        if letter == SPACE && accent != LINE_BELOW && stands_over(accent) {
            return Some((Letter { code: accent, accents: [0; MOST] }, 2));
        }
        let small = |code: u16| usize::from(code - 0xF121) % 0x80;
        let has = |code: &u16| face.is_sized() && face.size < LARGE || LETTERS.get(small(*code)) == Some(&b'1');
        if let Some(code) = accented(accent, letter).filter(has) {
            return Some((Letter { code, accents: [0; MOST] }, 2));
        }
    }
    let over = text.iter().take(MOST).take_while(|&&code| stands(code)).count();
    let code = *text.get(over).filter(|&&code| over > 0 && carries(code))?;
    let double = |one, other| double(one, other, face);
    let accents = match text[..over] {
        [a, b] => double(a, b).map(|one| [one, 0, 0]).unwrap_or([a, b, 0]),
        [a, b, c] => match (double(a, b), double(b, c)) {
            (Some(one), _) => [one, c, 0],
            (None, Some(one)) => [a, one, 0],
            (None, None) => [a, b, c],
        },
        [a, ..] => [a, 0, 0],
        [] => return None,
    };
    Some((Letter { code, accents }, over + 1))
}

/// Two widths of a character or two ways to go: in pixels and in micas.
pub(super) type Both = [i32; 2];

/// Where a letter and its accents go, from where the letter would begin without
/// them.
pub(super) struct Places {
    pub letter: Both,
    /// Across and down.
    pub accents: Vec<[Both; 2]>,
    pub width: Both,
}

/// What a font's two files say, in parts of a character's width of which there
/// are 1024.
#[derive(Debug, Default)]
struct Points {
    /// The point of each accent that is put on its letter's, and how far the
    /// accent reaches to both sides.
    accents: Vec<i16>,
    /// Runs of characters. The first word of each is its first character, and
    /// the second how many there are and how many points each has: one for
    /// accents above it, one for those below.
    letters: Vec<u16>,
}

impl Points {
    /// The point of an accent and its two ends.
    fn accent(&self, accent: u16) -> Option<[i16; 4]> {
        let at = 5 * ACCENTS.iter().position(|&a| a == accent)?;
        self.accents.get(at + 1..at + 5)?.try_into().ok()
    }

    fn letter(&self, letter: u16, below: bool) -> Option<[i16; 2]> {
        let mut rest = &self.letters[..];
        while let &[first, counts, ref points @ ..] = rest {
            let [count, each] = counts.to_be_bytes().map(usize::from);
            let at = usize::from(letter.wrapping_sub(first));
            if at < count {
                let at = 2 * (at * each + usize::from(below));
                return Some([*points.get(at)? as i16, *points.get(at + 1)? as i16]);
            }
            rest = points.get(2 * count * each..)?;
        }
        None
    }
}

/// These files of all fonts that have them. They are the workstation's
/// software, which whoever has it installs with its fonts.
#[derive(Debug, Default)]
pub struct Accents([Points; 8]);

/// Which of a font's two files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Of {
    Accents,
    Letters,
}

const LENGTHS: [(Of, usize, [u8; 2]); 2] = [(Of::Accents, 400, [0, 0xC1]), (Of::Letters, 1628, [0, 0x41])];

/// The files have no names in them. These are the sums of their bytes, of
/// Classic and then Modern, each plain, italic, bold and bold italic.
const SUMS: [(Of, [u64; 8]); 2] = [
    (Of::Accents, [0x7989_ADA0_1C8D_B5E8, 0xDAC8_1FE6_C23C_E3DD, 0xE068_9C0C_60EF_3C3B, 0xDA87_AA79_CC78_B6B5, 0xD41F_C6AB_B7C9_DCE9, 0xD74E_89AE_1F72_AC9D, 0x499C_6624_C566_DA78, 0x2969_5760_8B11_B475]),
    (Of::Letters, [0x541A_65E9_337E_A5FB, 0x9E3F_2E2A_CD87_C4A6, 0x9EAB_E97B_69A1_0DC1, 0x24CD_794B_513D_B064, 0xA04C_BA1F_55AB_24FB, 0x267C_EAE2_580D_E1BB, 0xA6A0_FBAA_82B9_74D1, 0xEB7E_C1D8_6B5F_CF7A]),
];

/// A sum that tells files apart (FNV-1a).
fn sum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xCBF2_9CE4_8422_2325, |sum, &b| (sum ^ u64::from(b)).wrapping_mul(0x100_0000_01B3))
}

fn known(file: &[u8]) -> Option<(Of, usize)> {
    let sum = sum(file);
    SUMS.iter().find_map(|(of, sums)| Some((*of, sums.iter().position(|&s| s == sum)?)))
}

/// Files that follow one another.
fn each(mut rest: &[u8]) -> impl Iterator<Item = &[u8]> {
    std::iter::from_fn(move || {
        let file = Accents::file(rest)?;
        rest = &rest[file.len()..];
        Some(file)
    })
}

impl Accents {
    /// How many bytes `file` looks at to know.
    pub(super) fn looked_at(bytes: &[u8]) -> usize {
        LENGTHS.iter().filter(|(.., begin)| bytes.starts_with(begin)).map(|(_, len, _)| len).sum()
    }

    /// The file that begins here, if one does.
    pub(super) fn file(bytes: &[u8]) -> Option<&[u8]> {
        LENGTHS.iter().filter(|(.., begin)| bytes.starts_with(begin)).filter_map(|&(_, len, _)| bytes.get(..len)).find(|file| known(file).is_some())
    }

    /// Adds files that follow one another.
    pub(super) fn add(&mut self, files: &[u8]) {
        for file in each(files) {
            match known(file) {
                Some((Of::Accents, at)) => self.0[at].accents = words(file).into_iter().map(|w| w as i16).collect(),
                Some((Of::Letters, at)) => self.0[at].letters = words(file),
                None => {}
            }
        }
    }

    pub(super) fn has(&self, files: &[u8]) -> bool {
        each(files).filter_map(known).all(|(of, at)| match of {
            Of::Accents => !self.0[at].accents.is_empty(),
            Of::Letters => !self.0[at].letters.is_empty(),
        })
    }

    fn points(&self, face: Face) -> Option<&Points> {
        let look = match face.style() {
            FontStyle::Light | FontStyle::Regular => 0,
            FontStyle::LightItalic | FontStyle::Italic => 1,
            FontStyle::Bold => 2,
            FontStyle::BoldItalic => 3,
        };
        self.0.get(4 * usize::from(face.number()) + look).filter(|points| !points.accents.is_empty() && !points.letters.is_empty())
    }

    /// Where the letter and its accents go in a font, by their widths.
    pub(super) fn place(&self, face: Face, letter: Letter, width: Both, accent: impl Fn(u16) -> Both) -> Places {
        /// In the middle, not raised, and never wider than the letter.
        const MIDDLE: i16 = 512;
        let part = |part: i16, width: i32| i32::from(part.signum()) * ((i32::from(part).abs() * width + 512) / 1024);
        let points = self.points(face);
        let (mut left, mut right) = ([0; 2], width);
        let mut accents = Vec::new();
        for code in letter.accents.into_iter().take_while(|&code| code != 0) {
            let own = accent(code);
            let [x, y, from, to] = points.map_or([MIDDLE, 0, 0, 0], |points| points.accent(code).unwrap_or_default());
            let [to_x, to_y] = points.map_or([MIDDLE, 0], |points| points.letter(letter.code, is_below(code)).unwrap_or_default());
            let across = [0, 1].map(|i| part(to_x, width[i]) - part(x, own[i]));
            let down = [0, 1].map(|i| part(to_y, width[i]) - part(y, own[i]));
            let end = |at: i16| [0, 1].map(|i| across[i] + part(at, own[i]));
            if [from, to].iter().any(|&end| part(end, own[0]) != 0) {
                // The pixels decide for the paper too.
                left = [left, end(from)].into_iter().min_by_key(|end| end[0]).unwrap_or(left);
                right = [end(to), right].into_iter().max_by_key(|end| end[0]).unwrap_or(right);
            }
            accents.push([across, down]);
        }
        for [across, _] in &mut accents {
            *across = [0, 1].map(|i| across[i] - left[i]);
        }
        Places { letter: left.map(|x| -x), accents, width: [0, 1].map(|i| right[i] - left[i]) }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    const TIMES: [u16; 4] = [0x0C40, 0x61A0, 0x4000, 0];

    fn read(text: &[u16], face: Face) -> Option<(u16, Vec<u16>, usize)> {
        letter(text, face).map(|(Letter { code, accents }, count)| (code, accents.into_iter().filter(|&a| a != 0).collect(), count))
    }

    #[test]
    fn a_letter_takes_as_many_accents_as_come_before_it_up_to_three() {
        let face = Face::classic(12, 0x40);
        assert_eq!(read(&[0xC1, 0x77, 0x78], face), Some((0x77, vec![0xC1], 2)));
        assert_eq!(read(&[0xC1, 0xC1, 0x77], face), Some((0x77, vec![0xC1, 0xC1], 3)));
        assert_eq!(read(&[0xC1, 0xC1, 0xC1, 0x77], face), Some((0x77, vec![0xC1; 3], 4)));
        assert_eq!(read(&[0xC1; 5], face), None);
        assert_eq!(read(&[0xC1, 0x31], face), None);
        assert_eq!(read(&[0xC1, 0x20], face), Some((0xC1, vec![], 2)));
    }

    #[test]
    fn two_accents_over_each_other_are_one_character_in_classic_and_modern_alone() {
        let (classic, times) = (Face::classic(12, 0x40), Face::read(&TIMES).unwrap());
        for pair in [[0xC3, 0xC1], [0xC1, 0xC3]] {
            assert_eq!(read(&[pair[0], pair[1], 0x77], classic), Some((0x77, vec![0x23B5], 3)));
            assert_eq!(read(&[pair[0], pair[1], 0x77], times), Some((0x77, pair.to_vec(), 3)));
        }
        assert_eq!(parts(0x23B5).collect::<Vec<_>>(), [0xC3, 0xC1]);
    }

    #[test]
    fn only_some_letters_with_an_accent_in_them_are_used_in_large_sizes_and_other_fonts() {
        // The A with a grave accent is one of them, and the one with a macron none.
        for face in [Face::classic(30, 0x40), Face::read(&TIMES).unwrap()] {
            assert_eq!(read(&[0xC1, 0x41], face), Some((0xF121, vec![], 2)));
            assert_eq!(read(&[0xC5, 0x41], face), Some((0x41, vec![0xC5], 2)));
        }
        assert_eq!(read(&[0xC5, 0x41], Face::classic(24, 0x40)), Some((0xF125, vec![], 2)));
    }

    /// Classic and Modern of 12 points with these files for both.
    pub fn tables(accents: &[i16], letters: &[u16]) -> Accents {
        let mut all = Accents::default();
        for font in [0, 4] {
            all.0[font] = Points { accents: accents.to_vec(), letters: letters.to_vec() };
        }
        all
    }

    #[test]
    fn an_accent_goes_with_its_point_on_the_point_of_the_letter() {
        // The point of the grave accent is at its middle and 1024 up, and the
        // one of an A is at 256 and 1536 up.
        let all = tables(&[0xC1, 512, -1024, 0, 0], &[0x41, 0x0102, 256, 1536_u16.wrapping_neg(), 0, 0]);
        let places = all.place(Face::classic(12, 0x40), Letter { code: 0x41, accents: [0xC1, 0, 0] }, [8, 256], |_| [4, 128]);
        assert_eq!((places.letter, places.width), ([0, 0], [8, 256]));
        assert_eq!(places.accents, [[[0, 0], [-8, -256]]]);
    }

    #[test]
    fn an_accent_wider_than_its_letter_makes_room_on_both_sides() {
        let all = tables(&[0xC1, 512, 0, 0, 1024], &[0x41, 0x0101, 512, 0]);
        let places = all.place(Face::classic(12, 0x40), Letter { code: 0x41, accents: [0xC1, 0, 0] }, [4, 128], |_| [8, 256]);
        assert_eq!((places.letter, places.width), ([2, 64], [8, 256]));
        assert_eq!(places.accents, [[[0, 0], [0, 0]]]);
    }

    #[test]
    fn damaged_tables_put_accents_nowhere_else() {
        for letters in [vec![], vec![0x41], vec![0x41, 0xFFFF], vec![0x41, 0xFF00, 0x41, 0xFF00], vec![0x41, 0x0100]] {
            let all = tables(&[0xC1], &letters);
            all.place(Face::classic(12, 0x40), Letter { code: 0x41, accents: [0xC1, 0xCB, 0] }, [4, 128], |_| [8, 256]);
        }
        assert!(Accents::file(&[0; 2000]).is_none());
        assert!(Accents::file(&[0, 0xC1]).is_none());
    }
}
