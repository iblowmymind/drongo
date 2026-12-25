//! The icons of the workstation's software (.Icons files): for each type
//! of file a picture with its name in it, and a small one for a row of a
//! folder. Drongo has none of its own; they come from the software they
//! shipped in.
use super::screen_font::Face;
use super::{words, xchar, DocumentError, Resources, Result};
use std::collections::BTreeMap;

/// The side of an icon's field on the desktop, in pixels.
pub const FIELD: usize = 72;
/// The side of a small picture.
pub const SMALL: usize = 13;

/// How a file begins that ViewPoint, XWS and GVWin have.
pub const MARK: [u8; 16] = [0xCF, 0x48, 0x05, 0x02, 0x4B, 0x41, 0, 0, 0xAA, 0, 0, 0x89, 0x2E, 0x37, 0x1F, 0xDF];
/// GVX has its own form, with pictures in color before the same three.
pub(super) const MARK_GVX: [u8; 8] = [0, 0x1C, 0x02, 0xD0, 0xFA, 0x73, 0x02, 0x08];

/// The types follow the mark, then an entry for each. The sizes are in words.
const TYPES: usize = 8;
const HEAD: usize = 512;
const MOST: usize = (HEAD - TYPES) / 2;
/// Within an entry: its type, the box for the name, then the small picture.
const NAME_BOX: usize = 2;
const SMALL_PICTURE: usize = 6;
/// A picture's rows are 80 bits wide.
const ACROSS: usize = 5;
const PICTURE: usize = FIELD * ACROSS;

/// The two forms of the file.
#[derive(Clone, Copy)]
enum Form {
    ViewPoint,
    Gvx,
}

/// How long an entry is, and where its picture and its mask are.
struct Entry {
    len: usize,
    picture: usize,
    mask: usize,
}

impl Form {
    fn of(bytes: &[u8]) -> Option<Form> {
        if bytes.starts_with(&MARK) {
            Some(Form::ViewPoint)
        } else {
            bytes.starts_with(&MARK_GVX).then_some(Form::Gvx)
        }
    }

    fn entry(self) -> Entry {
        match self {
            Form::ViewPoint => Entry { len: 1280, picture: 35, mask: 784 },
            Form::Gvx => Entry { len: 2408, picture: 1114, mask: 1834 },
        }
    }

    fn file_type(self, low: u16, high: u16) -> u32 {
        match self {
            Form::ViewPoint => u32::from(low) | u32::from(high) << 16,
            Form::Gvx => u32::from(high) | u32::from(low) << 16,
        }
    }
}

/// The length of the icon file that begins here, if one does.
pub(super) fn length(bytes: &[u8]) -> Option<usize> {
    let form = Form::of(bytes)?;
    let head = words(bytes.get(..2 * HEAD)?);
    let len = 2 * (HEAD + form.entry().len * types(form, &head).count());
    // The end of the last entry is not used, and some files leave it out.
    let len = len.min(bytes.len());
    Icons::default().add(&bytes[..len]).ok().filter(|&icons| icons > 0).map(|_| len)
}

fn types(form: Form, head: &[u16]) -> impl Iterator<Item = u32> + '_ {
    head[TYPES..HEAD].as_chunks::<2>().0.iter().map(move |&[a, b]| form.file_type(a, b)).take_while(|&t| t != 0).take(MOST)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Icon {
    /// Where the name goes: its place, width and height.
    name: [i32; 4],
    small: Vec<u16>,
    picture: Vec<u16>,
    mask: Vec<u16>,
}

/// The icons at hand, by the type of the file.
#[derive(Default)]
pub struct Icons {
    all: BTreeMap<u32, Icon>,
}

/// An icon as it stands on the desktop, `FIELD` by `FIELD` pixels, row by
/// row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dot {
    /// The desktop shows.
    Clear,
    Paper,
    Ink,
}

impl Icons {
    /// Adds the icons of a file, and says how many. The first of a type
    /// stays.
    pub(super) fn add(&mut self, bytes: &[u8]) -> Result<usize> {
        let form = Form::of(bytes).ok_or(DocumentError::NotADocument)?;
        let head = words(bytes.get(..2 * HEAD).ok_or(DocumentError::NotADocument)?);
        let Entry { len, picture, mask } = form.entry();
        let mut found = Vec::new();
        for (n, file_type) in types(form, &head).enumerate() {
            let entry = &bytes[bytes.len().min(2 * (HEAD + n * len))..];
            let part = |at: usize, len: usize| entry.get(2 * at..2 * (at + len)).map(words).ok_or(DocumentError::Damaged("an icon"));
            let first = part(0, SMALL_PICTURE)?;
            if form.file_type(first[0], first[1]) != file_type {
                return Err(DocumentError::Damaged("an icon"));
            }
            let field = [0, 1, 2, 3].map(|i| i32::from(first[NAME_BOX + i]));
            if field.iter().any(|&v| v > FIELD as i32) {
                return Err(DocumentError::Damaged("an icon"));
            }
            found.push((file_type, Icon { name: field, small: part(SMALL_PICTURE, SMALL)?, picture: part(picture, PICTURE)?, mask: part(mask, PICTURE)? }));
        }
        let count = found.len();
        for (file_type, icon) in found {
            // Some types are there without a picture.
            if icon.picture.iter().any(|&w| w != 0) {
                self.all.entry(file_type).or_insert(icon);
            }
        }
        Ok(count)
    }

    pub(super) fn cover(&self, others: &Icons) -> bool {
        others.all.keys().all(|t| self.all.contains_key(t))
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// The small picture of a type: `SMALL` rows, the first column in the
    /// highest bit.
    pub fn small(&self, file_type: u32) -> Option<&[u16]> {
        // A box with a line across it, for a type nobody knows.
        const UNKNOWN: [u16; SMALL] = [0xFFF8, 0x8008, 0xBE08, 0x8008, 0xFFF8, 0x8008, 0x8008, 0x8008, 0x8008, 0x8008, 0x8008, 0x8008, 0xFFF8];
        let own = self.all.get(&file_type).map(|i| i.small.as_slice()).filter(|s| s.iter().any(|&w| w != 0));
        own.or((!self.is_empty()).then_some(&UNKNOWN))
    }
}

/// The box a file of a type nobody knows stands as: 65 by 64 pixels, its
/// lines two wide, and one across it under the number of its type.
fn unknown() -> Vec<Dot> {
    let (left, top, width, height) = (2, 4, 65, 64);
    let side = FIELD as i32;
    (0..side * side)
        .map(|n| (n % side - left, n / side - top))
        .map(|(x, y)| {
            let (x_in, y_in) = (x.min(width - 1 - x), y.min(height - 1 - y));
            match (x_in + y_in, x_in.min(y_in)) {
                (_, ..0) | (..2, _) => Dot::Clear,
                (2, _) | (4, 2) | (_, ..2) => Dot::Ink,
                _ if matches!(y, 17 | 18) => Dot::Ink,
                _ => Dot::Paper,
            }
        })
        .collect()
}

/// The lines of a name are this far apart, and the first one's baseline is
/// this far below the top of its box.
const LINE: i32 = 13;
const BASELINE: i32 = 10;

impl Resources {
    /// An icon with its name in it, given as character codes; nothing if
    /// the icon or the font is not installed.
    pub fn icon(&self, file_type: u32, name: &[u16]) -> Option<Vec<Dot>> {
        let face = self.fonts.system()?;
        let name = &composed(name);
        let Some(icon) = self.icons.all.get(&file_type) else {
            let mut dots = (!self.icons.is_empty()).then(unknown)?;
            let number: Vec<u16> = file_type.to_string().bytes().map(u16::from).collect();
            self.write(&mut dots, face, &number, [7, 9, 55, LINE]);
            self.write(&mut dots, face, name, [7, 25, 55, 39]);
            return Some(dots);
        };
        let bit = |rows: &[u16], x: usize, y: usize| rows[y * ACROSS + x / 16] << (x % 16) & 0x8000 != 0;
        let mut dots: Vec<Dot> = (0..FIELD * FIELD)
            .map(|n| (n % FIELD, n / FIELD))
            .map(|(x, y)| match (bit(&icon.picture, x, y), bit(&icon.mask, x, y)) {
                (true, _) => Dot::Ink,
                (false, true) => Dot::Paper,
                (false, false) => Dot::Clear,
            })
            .collect();
        self.write(&mut dots, face, name, icon.name);
        Some(dots)
    }

    /// Writes a name in its box.
    fn write(&self, dots: &mut [Dot], face: Face, name: &[u16], [left, top, width, height]: [i32; 4]) {
        let wide = |c: u16| self.fonts.glyph(face, c).map_or(0, |g| g.width);
        for (n, line) in broken(name, width, wide).into_iter().take((height / (LINE - 1)) as usize).enumerate() {
            let (mut x, baseline) = (left, top + BASELINE + LINE * n as i32);
            for glyph in line.iter().filter_map(|&c| self.fonts.glyph(face, c)) {
                for (row, column) in (0..glyph.height).flat_map(|row| glyph.columns().map(move |column| (row, column))) {
                    let (x, y) = (x + column, baseline - glyph.ascent + row);
                    if let (true, Ok(x @ 0..FIELD), Ok(y @ 0..FIELD)) = (glyph.black(column, row), usize::try_from(x), usize::try_from(y)) {
                        dots[y * FIELD + x] = Dot::Ink;
                    }
                }
                x += glyph.width;
            }
        }
    }
}

/// An accent and its letter as the one character fonts have for them.
pub(super) fn composed(name: &[u16]) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::new();
    for &c in name {
        match out.last_mut() {
            Some(accent) if let Some(one) = xchar::accented(*accent, c) => *accent = one,
            _ => out.push(c),
        }
    }
    out
}

/// A name in lines no wider than `width`, broken after a space or else
/// anywhere.
fn broken(name: &[u16], width: i32, wide: impl Fn(u16) -> i32) -> Vec<&[u16]> {
    const SPACE: u16 = 0x20;
    let (mut lines, mut rest) = (Vec::new(), name);
    while !rest.is_empty() {
        let mut across = 0;
        let fits = rest.iter().take_while(|&&c| { across += wide(c); across <= width }).count();
        let end = if fits == rest.len() || rest[fits] == SPACE {
            fits
        } else {
            rest[..fits].iter().rposition(|&c| c == SPACE).map_or(fits.max(1), |space| space + 1)
        };
        lines.push(&rest[..end]);
        rest = &rest[end..];
        while rest.first() == Some(&SPACE) {
            rest = &rest[1..];
        }
    }
    lines
}
