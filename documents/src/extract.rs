//! Finds the screen fonts, dictionaries, icons and pictures of points inside the
//! files they shipped in: GlobalView's application files, images of discs and
//! floppies, and the compressed files of GlobalView for Windows. A font begins
//! with a mark and tells its length, so it is found wherever it is stored whole.
use super::accent::Accents;
use super::{hyphenation, icon, Lexicon, Points, ScreenFonts};

/// More than the largest compressed file of any version unpacks to.
const LARGEST: usize = 64 << 20;
/// How Microsoft's COMPRESS marks its files.
const COMPRESSED: [u8; 10] = [b'S', b'Z', b'D', b'D', 0x88, 0xF0, b'\'', b'3', b'A', 0];

/// What was found, as the workstation stores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Font,
    Dictionary,
    Icons,
    /// The small points of illustrations.
    Points,
    /// Where accents go on letters.
    Accents,
}

/// All of these in a file.
pub(super) fn extract(bytes: &[u8]) -> Vec<(Kind, Vec<u8>)> {
    let mut found = Vec::new();
    scan(bytes, &mut found);
    let mut rest = bytes;
    while let Some(next) = position(rest, &COMPRESSED) {
        let (file, after) = unpack(&rest[next + COMPRESSED.len()..]);
        scan(&file, &mut found);
        rest = after;
    }
    // There are sixteen small ones, which are stored as one.
    let accents: Vec<_> = found.extract_if(.., |(kind, _)| *kind == Kind::Accents).flat_map(|(_, file)| file).collect();
    if !accents.is_empty() {
        found.push((Kind::Accents, accents));
    }
    found
}

fn position(bytes: &[u8], mark: &[u8]) -> Option<usize> {
    bytes.windows(mark.len()).position(|w| w == mark)
}

fn scan(bytes: &[u8], found: &mut Vec<(Kind, Vec<u8>)>) {
    let mut at = 0;
    // What looks like the beginning of a font and is none may be read this
    // often in all, so that no file takes forever.
    let mut left = 8 * bytes.len();
    while at + 64 <= bytes.len() {
        let rest = &bytes[at..];
        let icons = || Some((Kind::Icons, &rest[..icon::length(rest)?]));
        let points = || Points::table(rest).map(|table| (Kind::Points, table));
        match font(rest, &mut left).or_else(|| accents(rest, &mut left)).or_else(|| dictionary(rest)).or_else(|| program(rest)).or_else(icons).or_else(points) {
            Some((kind, file)) => {
                at += file.len();
                found.push((kind, file.to_vec()));
            }
            None => at += 1,
        }
    }
}

fn number(bytes: &[u8], at: usize) -> usize {
    bytes.get(2 * at..2 * at + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]).into())
}

/// The font that begins here, if one does.
fn font<'a>(bytes: &'a [u8], left: &mut usize) -> Option<(Kind, &'a [u8])> {
    const MARK: [u8; 6] = [0, 0, 0, 0, 0xFF, 0xFF];
    const HEAD: usize = 12;
    if !bytes.starts_with(&MARK) {
        return None;
    }
    let long = |at: usize| number(bytes, at) | number(bytes, at + 1) << 16;
    let count = number(bytes, 3);
    let len = 2 * (HEAD + 2 * count + long(4) + long(10));
    // Four words before the length are not used.
    if count == 0 || (6..10).any(|at| number(bytes, at) != 0) {
        return None;
    }
    // Its fonts are within it and have character sets, whose number is a byte.
    for at in (0..count).map(|i| 2 * long(HEAD + 2 * i)) {
        *left = left.checked_sub(1)?;
        if at != 0 && (at >= len || !(1..=256).contains(&number(bytes, at / 2 + 3))) {
            return None;
        }
    }
    let file = bytes.get(..len)?;
    *left = left.checked_sub(len)?;
    ScreenFonts::default().add(file).ok().filter(|&fonts| fonts > 0)?;
    Some((Kind::Font, file))
}

/// The table of where accents go that begins here, if one does.
fn accents<'a>(bytes: &'a [u8], left: &mut usize) -> Option<(Kind, &'a [u8])> {
    *left = left.checked_sub(Accents::looked_at(bytes))?;
    Accents::file(bytes).map(|file| (Kind::Accents, file))
}

/// The dictionary that begins here, if one does.
fn dictionary(bytes: &[u8]) -> Option<(Kind, &[u8])> {
    const PAGE: usize = 512;
    let &[a, b, c, 0, 1..=0xFF, 2, ..] = bytes else { return None };
    // It has the words of a language, and mostly names and terms besides.
    if !matches!([number(bytes, 27), number(bytes, 32), number(bytes, 33)], [0x103 | 0x203, 1, 0]) {
        return None;
    }
    let len = u32::from_be_bytes([0, a, b, c]) as usize;
    let file = bytes.get(..len.next_multiple_of(PAGE)).or(bytes.get(..len))?;
    Lexicon::open(file).ok().filter(Lexicon::divides)?;
    Some((Kind::Dictionary, file))
}

/// The hyphenation program that begins here, if one does.
fn program(bytes: &[u8]) -> Option<(Kind, &[u8])> {
    let file = bytes.get(..hyphenation::length(bytes)?)?;
    hyphenation::Hyphenation::open(file)?;
    Some((Kind::Dictionary, file))
}

/// Unpacks a compressed file: groups of eight, each a byte itself or a
/// place in the last 4096 bytes and how many to take from there. Returns
/// also what comes after it.
fn unpack(bytes: &[u8]) -> (Vec<u8>, &[u8]) {
    const WINDOW: usize = 4096;
    const START: usize = WINDOW - 16;
    let Some((head, mut rest)) = bytes.split_first_chunk::<4>() else { return (Vec::new(), &[]) };
    let len = (u32::from_le_bytes(*head) as usize).min(LARGEST);
    let mut out: Vec<u8> = Vec::new();
    let mut take = || {
        let (&first, others) = rest.split_first()?;
        rest = others;
        Some(first)
    };
    while out.len() < len {
        let Some(flags) = take() else { break };
        for bit in 0..8 {
            if flags >> bit & 1 == 1 {
                let Some(byte) = take() else { return (out, &[]) };
                out.push(byte);
                continue;
            }
            let (Some(low), Some(high)) = (take(), take()) else { return (out, &[]) };
            let place = usize::from(low) | usize::from(high & 0xF0) << 4;
            // How far back that place of the window was last written.
            let back = (START + out.len() - place - 1) % WINDOW + 1;
            for _ in 0..usize::from(high & 0xF) + 3 {
                let byte = out.len().checked_sub(back).map_or(b' ', |at| out[at]);
                out.push(byte);
            }
        }
    }
    out.truncate(len);
    (out, rest)
}
