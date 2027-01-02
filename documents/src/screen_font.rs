//! The workstation's screen fonts (.NovaFont files, and Star's .StarFont): faces of one size
//! each, with a picture for every character. Drongo has none of its own;
//! they come from the software they shipped in.
use super::accent::Accents;
use super::store::{FontStyle, Fonts, Pictures, Script};
use super::{family, long, word, words, DocumentError, Missing, Result};
use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};

/// Which font: the parts of a font's description that choose its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Face {
    pub size: u8,
    /// Weight and emphasis, as stored.
    look: u8,
    /// The family's number. Whether it has serifs is stored beside it, but not
    /// every document says so.
    family: u16,
    /// 0 for a proportional font, 1 to 5 for one with characters of one width.
    width: u8,
}

impl Face {
    pub(super) fn read(description: &[u16]) -> Result<Face> {
        let [size, look] = word(description, 0)?.to_be_bytes();
        Ok(Face {
            size,
            look: look & 0xE0,
            family: word(description, 1)? >> 1 & 0xFFF,
            width: (word(description, 3)? >> 10 & 7) as u8,
        })
    }

    /// A font of an equation's brackets and signs, or the one of a number that
    /// is upright and of middle weight.
    pub(super) fn symbols(size: u8, number: u16) -> Face {
        Face { size, look: 0x40, family: number, width: 0 }
    }

    /// The font of an older equation's letters.
    pub(super) fn classic(size: u8, look: u8) -> Face {
        Face { size, look, family: 0, width: 0 }
    }

    /// The font of its signs, which came with the Classic of the time.
    pub(super) fn signs(size: u8, look: u8) -> Face {
        const SIGNS: u16 = 17;
        Face { family: SIGNS, ..Face::classic(size, look) }
    }

    /// The font of a text on a card, by its family's number.
    pub(super) fn of_card(family: u16, size: u8, is_bold: bool, is_italic: bool) -> Face {
        const WEIGHT: u8 = 0x40;
        const ITALIC: u8 = 0x20;
        Face { size, look: if is_bold { 2 * WEIGHT } else { WEIGHT } | if is_italic { ITALIC } else { 0 }, family, width: 0 }
    }

    /// Classic with the weight and emphasis of this one.
    pub(super) fn in_classic(self, size: u8) -> Face {
        Face::classic(size, self.look)
    }

    pub(super) fn is_classic(self) -> bool {
        self.family == Face::classic(0, 0).family
    }

    pub(super) fn of_size(self, size: u8) -> Face {
        Face { size, ..self }
    }

    /// Whether the other font may be shown in this one's place: it has the
    /// same size, weight, emphasis and width.
    fn resembles(self, other: Face) -> bool {
        (self.size, self.look, self.width) == (other.size, other.look, other.width)
    }

    pub(super) fn style(self) -> FontStyle {
        match (self.look >> 6, self.look & 0x20 != 0) {
            (0, false) => FontStyle::Light,
            (0, true) => FontStyle::LightItalic,
            (1, false) => FontStyle::Regular,
            (1, true) => FontStyle::Italic,
            (_, false) => FontStyle::Bold,
            (_, true) => FontStyle::BoldItalic,
        }
    }

    pub(super) fn describe(self) -> Missing {
        Missing { family: family::name(self.number()), size: self.size, style: self.style() }
    }

    /// Whether it is heavier than bold, for which printers have no name.
    pub(super) fn is_heaviest(self) -> bool {
        self.look >> 6 == 3
    }

    /// 0 for a proportional font, 1 to 5 for one with characters of a quarter,
    /// a third, half, three quarters or all of its size.
    pub(super) fn width(self) -> u8 {
        self.width
    }

    /// The family alone.
    pub(super) fn number(self) -> u16 {
        self.family
    }

    /// What printers tell typefaces apart by: family, look and width.
    pub(super) fn typeface(self) -> (u16, u8, u8) {
        (self.number(), self.look, self.width)
    }

    /// Whether printers have a font of its own for each size: of Classic and
    /// Modern.
    pub(super) fn is_sized(self) -> bool {
        matches!(self.number(), 0 | 1)
    }

    /// Brackets and other pieces of equations never replace a font.
    fn is_equation_piece(self) -> bool {
        matches!(self.number(), 212..=217)
    }
}

/// A character's picture and widths.
#[derive(Debug, Clone, Copy)]
pub(super) struct Glyph<'a> {
    /// Pixels to the next character.
    pub width: i32,
    /// Micas to the next character on paper.
    pub mica: i32,
    /// The columns the picture covers.
    left: i32,
    right: i32,
    /// Rows of the picture above the baseline, and all of them.
    pub ascent: i32,
    pub height: i32,
    raster: &'a [u16],
}

impl Glyph<'_> {
    /// The columns the picture covers.
    pub fn columns(&self) -> std::ops::Range<i32> {
        self.left..self.right
    }

    /// Whether the picture is black there; `row` 0 is its top.
    pub fn black(&self, column: i32, row: i32) -> bool {
        let across = self.columns().len();
        let bit = row as usize * across + (column - self.left) as usize;
        self.raster.get(bit / 16).is_some_and(|w| w >> (15 - bit % 16) & 1 == 1)
    }
}

/// Where one character set of a face begins, in which file.
#[derive(Debug, Clone, Copy)]
struct CharacterSet {
    file: usize,
    at: usize,
    kind: Kind,
    /// How many fonts the file has.
    fonts: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// Only the widths on paper: the screen shows another font's pictures.
    Widths,
    Pictures,
}

/// A font as the workstation weighs it when it looks for one to show in
/// another's place.
#[derive(Debug, Clone, Copy)]
struct Sample {
    face: Face,
    has_serifs: bool,
    kind: Kind,
    /// How wide the letters of a sample are together.
    width: u32,
}

impl Sample {
    /// Whether `new` is closer to this font than `old` is: the widest font
    /// that is no wider, or else the narrowest.
    fn prefers(&self, new: Sample, old: Option<Sample>) -> bool {
        self.has_serifs == new.has_serifs
            && self.face.resembles(new.face)
            && !new.face.is_equation_piece()
            && old.is_none_or(|old| if old.width > self.width { new.width < old.width } else { (old.width + 1..=self.width).contains(&new.width) })
    }
}

/// The fonts at hand.
#[derive(Default)]
pub struct ScreenFonts {
    files: Vec<Vec<u16>>,
    sets: HashMap<(Face, u8), CharacterSet>,
    /// What other files have of the same, for the pictures the first one
    /// lacks.
    further: HashMap<(Face, u8), Vec<CharacterSet>>,
    sizes: HashMap<Face, Vec<u8>>,
    samples: Vec<Sample>,
    /// The font shown in the place of one with widths only.
    stand_ins: HashMap<Face, Sample>,
    /// Where accents go on letters.
    pub accents: Accents,
}

/// A character set: its version, ascent and height, then its tables.
const VERSION: usize = 2;
const WIDTHS_ONLY: u16 = 0x2FF;
const HEIGHT: usize = 5;
const ASCENT: usize = 6;
const PICTURES: usize = 12;
const MICAS: usize = PICTURES + 256;
const WIDTHS: usize = MICAS + 256;
const RASTERS: usize = WIDTHS + 128;
/// Where the micas are in a character set without pictures.
const MICAS_ALONE: usize = 12;
/// Where a character set names a character's picture and its mica. Star has
/// the two beside each other. The first characters have no picture there but a
/// mica, and nothing at all in the others.
fn places(words: &[u16], kind: Kind, c: usize) -> Result<(usize, usize)> {
    Ok(match kind {
        Kind::Widths => (MICAS_ALONE + c, MICAS_ALONE + c),
        Kind::Pictures if word(words, PICTURES + 1)? != 0 => (PICTURES + 2 * c, PICTURES + 2 * c + 1),
        Kind::Pictures => (PICTURES + c, MICAS + c),
    })
}
const NOT_THERE: u16 = 0xFFFF;
/// A character set's number is a byte.
const MOST_SETS: usize = 256;
/// The tallest character a font may have, in pixels.
const TALLEST: u16 = 256;

/// The parts of a segment: its children's places and its own words.
fn segment(words: &[u16], at: usize) -> Result<(Vec<Option<usize>>, usize)> {
    const HEAD: usize = 12;
    let count = usize::from(word(words, at + 3)?);
    let children = (0..count).map(|i| Ok(Some(long(words, at + HEAD + 2 * i)?).filter(|&p| p != 0).map(|p| at + p))).collect::<Result<_>>()?;
    Ok((children, at + HEAD + 2 * count + long(words, at + 4)?))
}

impl ScreenFonts {
    /// Adds the fonts of a file, and says how many. The first one added of a
    /// face and character set is shown, but pictures come before widths alone, and a file of several fonts
    /// before the one of the workstation's own windows, which has one.
    pub fn add(&mut self, bytes: &[u8]) -> Result<usize> {
        let words = words(bytes);
        let file = self.files.len();
        let (mut found, mut samples) = (Vec::new(), Vec::new());
        // Every character set has at least its widths.
        let most = words.len() / MICAS;
        let fonts = segment(&words, 0)?.0;
        for font in fonts.iter().copied().flatten() {
            let (sets, own) = segment(&words, font)?;
            // The size of the font's own words comes before its description.
            const SERIFS: u16 = 0x2000;
            let description = words.get(own + 1..).ok_or(DocumentError::Damaged("a font"))?;
            let (face, has_serifs) = (Face::read(description)?, word(description, 1)? & SERIFS != 0);
            if found.len() + sets.len() > most + MOST_SETS {
                return Err(DocumentError::Damaged("a font"));
            }
            for (set, at) in sets.into_iter().enumerate() {
                if let (Some(at), Ok(set)) = (at, u8::try_from(set)) {
                    let kind = if word(&words, at + VERSION)? == WIDTHS_ONLY { Kind::Widths } else { Kind::Pictures };
                    if kind == Kind::Pictures && word(&words, at + HEIGHT)? > TALLEST {
                        return Err(DocumentError::Damaged("a font"));
                    }
                    found.push((face, set, CharacterSet { file, at, kind, fonts: fonts.len() }));
                    if set == 0 {
                        samples.push(sample(&words[at..], face, has_serifs, kind)?);
                    }
                }
            }
        }
        self.files.push(words);
        let count = found.len();
        for (face, set, here) in found {
            match self.sets.entry((face, set)) {
                Entry::Vacant(entry) => {
                    entry.insert(here);
                }
                Entry::Occupied(mut entry) => {
                    let kept = entry.get_mut();
                    let other = if (here.kind, here.fonts) > (kept.kind, kept.fonts) { std::mem::replace(kept, here) } else { here };
                    if other.kind == Kind::Pictures {
                        let further = self.further.entry((face, set)).or_default();
                        further.insert(further.partition_point(|f| f.fonts >= other.fonts), other);
                    }
                }
            }
            let sizes = self.sizes.entry(face.of_size(0)).or_default();
            if let Err(i) = sizes.binary_search(&face.size) {
                sizes.insert(i, face.size);
            }
        }
        samples.into_iter().for_each(|sample| self.weigh(sample));
        Ok(count)
    }

    /// Whether every character set of the others is here, with pictures if
    /// it has them there.
    pub(super) fn cover(&self, others: &ScreenFonts) -> bool {
        others.sets.iter().all(|(key, other)| self.sets.get(key).is_some_and(|own| own.kind == Kind::Pictures || other.kind == Kind::Widths))
    }

    pub(super) fn describe(&self) -> Fonts {
        let faces: BTreeSet<_> = self.sets.keys().map(|(face, _)| (face.number(), face.size, face.style())).collect();
        let mut families: Vec<_> = faces.iter().map(|f| family::name(f.0)).collect();
        families.dedup();
        let sizes: BTreeSet<_> = faces.iter().map(|f| f.1).collect();
        let styles: BTreeSet<_> = faces.iter().map(|f| f.2).collect();
        Fonts {
            families,
            sizes: sizes.into_iter().collect(),
            styles: styles.into_iter().collect(),
            script: self.script(),
            pictures: if self.sets.values().any(|s| s.kind == Kind::Pictures) { Pictures::Own } else { Pictures::Borrowed },
        }
    }

    fn script(&self) -> Script {
        let first = self.sets.keys().map(|(_, set)| *set).min();
        match first {
            Some(0x24..=0x25) => Script::Kana,
            Some(0x30..=0x7E) => Script::Kanji,
            Some(0xA1..=0xDF) => Script::Chinese,
            Some(0xE0) => Script::Arabic,
            Some(0xE1) => Script::Hebrew,
            _ => Script::Latin,
        }
    }

    /// The font itself, or Classic of its size for a character set it lacks.
    fn with_set(&self, face: Face, set: u8) -> Face {
        const LETTERS: u8 = 0;
        if self.sets.contains_key(&(face, LETTERS)) && !self.sets.contains_key(&(face, set)) {
            Face::classic(face.size, 0x40)
        } else {
            face
        }
    }

    /// Whether there is anything to show of a character set.
    pub(super) fn shows(&self, face: Face, set: u8) -> bool {
        let face = self.with_set(face, set);
        self.sets.get(&(face, set)).is_some_and(|s| match s.kind {
            Kind::Pictures => true,
            Kind::Widths => self.stand_ins.get(&face).is_some_and(|other| self.sets.contains_key(&(other.face, set))),
        })
    }

    /// Lets a new font stand in for others, or finds one for it.
    fn weigh(&mut self, new: Sample) {
        self.samples.push(new);
        let (wanting, shown) = match new.kind {
            Kind::Widths => (vec![new], self.samples.clone()),
            Kind::Pictures => (self.samples.clone(), vec![new]),
        };
        for font in wanting.iter().filter(|f| f.kind == Kind::Widths) {
            for &other in shown.iter().filter(|f| f.kind == Kind::Pictures) {
                if font.prefers(other, self.stand_ins.get(&font.face).copied()) {
                    self.stand_ins.insert(font.face, other);
                }
            }
        }
    }

    /// The face of raised and lowered characters, one or two steps smaller.
    /// GVWin takes 14 points two steps down to 11, unlike every other size.
    pub(super) fn smaller(&self, face: Face, steps: i32) -> Face {
        match (face.size, steps) {
            (14, 2) => self.at_most(face, 11),
            _ => (0..steps).fold(face, |face, _| self.at_most(face, face.size.saturating_sub(2))),
        }
    }

    /// The largest size of the face up to `most`, or else the smallest.
    fn at_most(&self, face: Face, most: u8) -> Face {
        let sizes = self.sizes.get(&face.of_size(0)).map_or(&[][..], Vec::as_slice);
        sizes.iter().rev().find(|&&s| s <= most).or(sizes.first()).map_or(face, |&s| face.of_size(s))
    }

    /// The font the workstation has for its own words: Modern, 12 points.
    pub(super) fn system(&self) -> Option<Face> {
        let face = Face { size: 12, look: 0x40, family: 1, width: 0 };
        self.sets.contains_key(&(face, 0)).then_some(face)
    }

    /// How far a font's highest and lowest letters are apart, over all of its
    /// character sets, and how far the lowest reach below the baseline.
    pub(super) fn line_height(&self, face: Face) -> (i32, i32) {
        let sets = self.sets.iter().filter(|(key, set)| key.0 == face && set.kind == Kind::Pictures);
        let (above, below) = sets.fold((0, 0), |(above, below), (_, set)| {
            let words = &self.files[set.file][set.at..];
            let [height, ascent] = [HEIGHT, ASCENT].map(|at| words.get(at).map_or(0, |&word| i32::from(word as i16)));
            (above.max(ascent), below.max(height - ascent))
        });
        (above + below, below)
    }

    pub(super) fn glyph(&self, face: Face, code: u16) -> Option<Glyph<'_>> {
        let [set, c] = code.to_be_bytes();
        let face = self.with_set(face, set);
        let &CharacterSet { file, at, kind, .. } = self.sets.get(&(face, set))?;
        let words = self.files[file].get(at..)?;
        if code == WILD_CARD {
            let mica = (*words.get(places(words, kind, c.into()).ok()?.1)?).into();
            return Some(Glyph { width: 13, mica, left: 0, right: 16, ascent: 9, height: 12, raster: &WILD_CARD_PICTURE });
        }
        match kind {
            Kind::Pictures => {
                let further = self.further.get(&(face, set)).into_iter().flatten();
                let other = || further.filter_map(|f| self.files[f.file].get(f.at..)).find(|words| has_picture(words, c));
                pictured(if has_picture(words, c) { words } else { other().unwrap_or(words) }, c.into())
            }
            Kind::Widths => {
                let mica = *words.get(MICAS_ALONE + usize::from(c)).filter(|&&m| m != NOT_THERE)?;
                let shown = self.stand_ins.get(&face)?.face;
                let &CharacterSet { file, at, .. } = self.sets.get(&(shown, set))?;
                let picture = pictured(self.files[file].get(at..)?, c.into())?;
                Some(Glyph { mica: mica.into(), ..picture })
            }
        }
    }
}

/// The wild card of a search has a picture of its own in every font.
const WILD_CARD: u16 = 0xF0E5;
const WILD_CARD_PICTURE: [u16; 12] = [0x7FF0, 0x4010, 0x58D0, 0x58D0, 0x4D90, 0x4710, 0x4710, 0x4D90, 0x58D0, 0x58D0, 0x4010, 0x7FF0];

/// Whether a character set with pictures has one of this character. The first
/// picture is the black box for the others.
fn has_picture(words: &[u16], c: u8) -> bool {
    places(words, Kind::Pictures, c.into()).is_ok_and(|(picture, _)| words.get(picture).is_some_and(|&p| p != 0))
}

/// A character of a character set with pictures.
fn pictured(words: &[u16], c: usize) -> Option<Glyph<'_>> {
    let (picture, mica) = places(words, Kind::Pictures, c).ok()?;
    let mica = *words.get(mica).filter(|&&m| m != NOT_THERE)?;
    let picture = *words.get(picture)?;
    let width = words.get(WIDTHS + c / 2)?.to_be_bytes()[c % 2].into();
    Some(Glyph {
        width,
        mica: mica.into(),
        left: -i32::from(picture >> 15),
        right: width + i32::from(picture >> 14 & 1),
        ascent: (*words.get(ASCENT)? as i16).into(),
        height: (*words.get(HEIGHT)? as i16).into(),
        raster: words.get(RASTERS + usize::from(picture & 0x3FFF)..)?,
    })
}

/// How the workstation weighs a font: by the letters and accents of its
/// first character set. One that lacks some of them comes last.
fn sample(words: &[u16], face: Face, has_serifs: bool, kind: Kind) -> Result<Sample> {
    let (mut width, mut whole) = (0, true);
    for c in (b'a'..=b'z').chain([0o301, 0o302, 0o303, 0o361, 0o366, 0o371, 0o372]).map(usize::from) {
        let (there, mica) = places(words, kind, c)?;
        if word(words, there)? == 0 {
            whole = false;
        } else {
            width += u32::from(word(words, mica)?);
        }
    }
    let width = if whole || kind == Kind::Widths { width } else { u32::MAX - width };
    Ok(Sample { face, has_serifs, kind, width })
}
