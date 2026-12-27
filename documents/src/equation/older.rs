//! Equations of ViewPoint 1 and 2: nodes of the page tree, laid out in whole
//! pixels, whose letters and signs are characters of Classic.
use super::super::screen_font::{Face, Glyph, ScreenFonts};
use super::super::shape::Point;
use super::super::stroke::Area;
use super::super::word;
use super::super::Result;
use super::{damaged, near, Piece, DEEPEST, MOST};
use std::collections::HashSet;

/// How far apart things are that nothing says more about.
const TOUCHING: i32 = 63;

/// What a node is, by its class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Letter,
    /// All of it, in its frame.
    Whole,
    /// Letters, signs and structures beside each other: one of its own, or
    /// one of a matrix.
    Field,
    Fraction,
    /// The name of a limit, and what stands under it.
    Limit,
    Overbar,
    /// Anything else that only holds others: indices, an integral or a sum
    /// with its limits, a matrix.
    Holder,
    Sign,
}

impl Kind {
    fn of(class: u16) -> Option<Kind> {
        Some(match class {
            7 => Kind::Letter,
            10 => Kind::Whole,
            11 | 17 => Kind::Field,
            12 => Kind::Fraction,
            15 => Kind::Limit,
            19 => Kind::Overbar,
            14 | 16 | 20 | 24 => Kind::Holder,
            25 => Kind::Sign,
            _ => return None,
        })
    }
}

/// How near something lets its neighbor come at one side.
#[derive(Debug, Clone, Copy)]
struct Margin(u16);

impl Margin {
    /// Two that both only ask for some room share it.
    fn between(self, other: Margin) -> i32 {
        let room = |margin: Margin| i32::from(margin.0 & 127) - TOUCHING;
        match (self.0 >> 7 & 1, other.0 >> 7 & 1) {
            (0, 0) => room(self) + room(other),
            (0, _) => room(other),
            (_, 0) => room(self),
            _ => room(self).max(room(other)),
        }
    }
}

#[derive(Clone, Copy)]
struct Node<'a> {
    words: &'a [u16],
    at: u16,
    kind: Kind,
}

impl<'a> Node<'a> {
    fn read(words: &'a [u16], at: u16) -> Result<Node<'a>> {
        Ok(Node { words, at, kind: Kind::of(word(words, at.into())?).ok_or_else(damaged)? })
    }

    fn word(self, n: usize) -> Result<u16> {
        word(self.words, usize::from(self.at) + n)
    }

    fn number(self, n: usize) -> Result<i32> {
        Ok((self.word(n)? as i16).into())
    }

    fn named(self, n: usize) -> Result<Option<Node<'a>>> {
        match self.word(n)? {
            0 => Ok(None),
            at => Node::read(self.words, at).map(Some),
        }
    }

    fn next(self) -> Result<Option<Node<'a>>> {
        self.named(2)
    }

    fn child(self) -> Result<Option<Node<'a>>> {
        self.named(if self.kind == Kind::Whole { 7 } else { 4 })
    }

    fn width(self) -> Result<i32> {
        Ok(match self.kind {
            Kind::Letter | Kind::Sign => i32::from(self.word(5)? & 0xFF),
            Kind::Whole | Kind::Field | Kind::Fraction | Kind::Limit | Kind::Overbar | Kind::Holder => self.number(5)?,
        })
    }

    /// How far its line is below its top.
    fn ascent(self) -> Result<i32> {
        const LETTERS: [i32; 4] = [8, 8, 10, 10];
        Ok(match self.kind {
            Kind::Letter => LETTERS[usize::from(self.word(5)? >> 8 & 3)],
            Kind::Sign => i32::from(self.word(6)? & 0xFF),
            Kind::Field => i32::from(self.word(7)? >> 6),
            Kind::Whole | Kind::Fraction | Kind::Limit | Kind::Overbar | Kind::Holder => i32::from(self.word(8)? >> 6),
        })
    }

    /// At its left and right.
    fn margins(self) -> Result<(Margin, Margin)> {
        Ok(match self.kind {
            Kind::Letter | Kind::Sign => {
                let look = self.word(5)?;
                // What reaches out of a letter goes over its neighbor.
                (Margin(TOUCHING as u16 - (look >> 11 & 1)), Margin(TOUCHING as u16 - (look >> 10 & 1)))
            }
            Kind::Whole | Kind::Field | Kind::Fraction | Kind::Limit | Kind::Overbar | Kind::Holder => {
                let [left, right] = self.word(7)?.to_be_bytes();
                (Margin(left.into()), Margin(right.into()))
            }
        })
    }

    /// Its place in what holds it.
    fn place(self) -> Result<(i32, i32)> {
        match self.kind {
            Kind::Sign => Ok((self.number(7)?, self.number(8)?)),
            Kind::Field => Ok((self.number(8)?, self.number(9)?)),
            Kind::Letter | Kind::Whole | Kind::Fraction | Kind::Limit | Kind::Overbar | Kind::Holder => Err(damaged()),
        }
    }

    /// Which of the four sizes it has, and its weight and emphasis.
    fn look(self) -> Result<(usize, u8)> {
        let look = self.word(5)?;
        Ok((usize::from(look >> 8 & 3), (look >> 8) as u8 & 0xE0))
    }

    fn face(self) -> Result<Face> {
        const LETTERS: [u8; 4] = [6, 8, 10, 12];
        /// Of sums, products, unions and intersections.
        const LARGE: [u8; 4] = [14, 16, 20, 26];
        /// Of integrals and of what stands on both sides.
        const HIGH: [u8; 4] = [16, 20, 26, 30];
        let (size, look) = self.look()?;
        let sizes = match (self.kind, self.word(4)?) {
            (Kind::Sign, 0xEF56 | 0xEF57 | 0xEF7A | 0xEF7B) => LARGE,
            (Kind::Sign, 0xEF75 | 0xEF76 | 0xEF32 | 0xEF33 | 0x28 | 0x29 | 0x3C | 0x3E | 0x5B | 0x5D | 0x7B..=0x7D) => HIGH,
            _ => LETTERS,
        };
        Ok(match sizes[size] {
            size @ ..=14 => Face::classic(size, look),
            // Larger signs are not in Classic itself.
            size => Face::signs(size, look),
        })
    }
}

/// How a letter or sign is shown. Newer software lacks the font of the larger
/// signs: there they are of the next smaller Classic.
pub(in super::super) fn glyph(fonts: &ScreenFonts, face: Face, code: u16) -> Option<Glyph<'_>> {
    fonts.glyph(face, code).or_else(|| {
        let size = match face.size {
            16 => 14,
            20 => 18,
            26 => 24,
            size => size,
        };
        fonts.glyph(face.in_classic(size), code)
    })
}

struct Walk<'a> {
    fonts: &'a ScreenFonts,
    seen: HashSet<u16>,
    pieces: Vec<Piece>,
}

/// What the equation at a word is drawn with when its corner is at a place.
pub(super) fn pieces(words: &[u16], at: u16, corner: Point, fonts: &ScreenFonts) -> Vec<Piece> {
    let mut walk = Walk { fonts, seen: HashSet::new(), pieces: Vec::new() };
    // What is damaged is left out.
    let _ = Node::read(words, at).and_then(|whole| walk.node(whole, corner, 0));
    walk.pieces
}

/// Star shows a letter whose picture begins further left than its room was made
/// for from where the room begins.
pub(super) fn begin_in_room(piece: &mut Piece, fonts: &ScreenFonts) {
    if let Piece::Letter { face, code, at, room } = piece {
        if let Some(glyph) = glyph(fonts, *face, *code) {
            at.x = at.x.max(room.0 - glyph.columns().start.min(0));
        }
    }
}

impl Walk<'_> {
    fn node(&mut self, node: Node<'_>, corner: Point, depth: usize) -> Result<()> {
        if depth > DEEPEST || self.pieces.len() > MOST || !self.seen.insert(node.at) {
            return Err(damaged());
        }
        match node.kind {
            Kind::Letter => self.letter(node, Point { y: corner.y + node.ascent()?, ..corner }),
            Kind::Sign => {
                // Its top is where its picture begins.
                let Some(glyph) = glyph(self.fonts, node.face()?, node.word(4)?) else { return Ok(()) };
                let blank = (0..glyph.height).find(|&row| glyph.columns().any(|column| glyph.black(column, row))).unwrap_or(0);
                self.letter(node, Point { y: corner.y + glyph.ascent - blank, ..corner })
            }
            Kind::Field => self.field(node, corner, depth),
            Kind::Limit => {
                let (mut name, mut below) = (Vec::new(), None);
                let mut next = node.child()?;
                while let Some(part) = next {
                    if part.kind != Kind::Letter || name.len() > MOST {
                        below = Some(part);
                        break;
                    }
                    name.push(part);
                    next = part.next()?;
                }
                let widths = name.iter().map(|letter| letter.width()).sum::<Result<i32>>()?;
                let mut x = corner.x + (node.width()? - widths) / 2;
                for letter in name {
                    self.node(letter, Point { x, ..corner }, depth + 1)?;
                    x += letter.width()?;
                }
                below.map_or(Ok(()), |part| self.placed(part, corner, depth))
            }
            Kind::Fraction | Kind::Overbar | Kind::Whole | Kind::Holder => {
                let line = match (node.kind, node.child()?) {
                    (Kind::Overbar, _) => Some(1),
                    (Kind::Fraction, Some(above)) => Some(above.place()?.1 + above.number(6)? + 1),
                    _ => None,
                };
                if let Some(y) = line {
                    self.pieces.push(Piece::Bar(Area { x: corner.x, y: near(corner.y + y)?, width: node.width()?, height: 1 }));
                }
                self.held(node.child()?, corner, depth)
            }
        }
    }

    fn letter(&mut self, node: Node<'_>, Point { x, y }: Point) -> Result<()> {
        let out = i32::from(node.word(5)? >> 11 & 1);
        self.pieces.push(Piece::Letter { face: node.face()?, code: node.word(4)?, at: Point { x: x + out, y }, room: (x, x + node.width()?) });
        Ok(())
    }

    /// Parts that each say where they are.
    fn held(&mut self, mut next: Option<Node<'_>>, corner: Point, depth: usize) -> Result<()> {
        while let Some(part) = next {
            self.placed(part, corner, depth)?;
            next = part.next()?;
        }
        Ok(())
    }

    fn placed(&mut self, part: Node<'_>, corner: Point, depth: usize) -> Result<()> {
        let (x, y) = part.place()?;
        self.node(part, Point { x: near(corner.x + x)?, y: near(corner.y + y)? }, depth + 1)
    }

    /// Parts beside each other with their lines in one.
    fn field(&mut self, field: Node<'_>, corner: Point, depth: usize) -> Result<()> {
        let line = corner.y + field.ascent()?;
        let (mut x, mut next) = (corner.x, field.child()?);
        while let Some(part) = next {
            self.node(part, Point { x, y: near(line - part.ascent()?)? }, depth + 1)?;
            next = part.next()?;
            let between = next.map(|after| Ok(part.margins()?.1.between(after.margins()?.0))).transpose()?;
            x = near(x + part.width()? + between.unwrap_or(0))?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(in super::super) mod tests {
    use super::*;

    /// A page tree with nothing in it but equations.
    struct Tree(Vec<u16>);

    impl Tree {
        fn node(&mut self, class: u16, own: &[u16]) -> u16 {
            let at = self.0.len() as u16;
            self.0.extend([&[class, 0, 0, 0], own].concat());
            at
        }

        /// A letter 6 pixels wide, of a size from 0, 6 points, to 3, 12.
        fn letter(&mut self, code: char, size: u16) -> u16 {
            self.node(7, &[code as u16, 0x4000 | size << 8 | 6])
        }

        /// A field with its line 10 pixels down, at a place.
        fn field(&mut self, class: u16, parts: &[u16], (x, y): (u16, u16)) -> u16 {
            let first = self.beside(parts);
            self.node(class, &[first, 20, 14, 10 << 6, x, y])
        }

        /// A structure 40 pixels wide with its line 12 down, which keeps two
        /// pixels free at both sides.
        fn structure(&mut self, class: u16, parts: &[u16]) -> u16 {
            let first = self.beside(parts);
            self.node(class, &[first, 40, 30 << 6, 0xC1C1, 12 << 6])
        }

        fn sign(&mut self, code: u16, (x, y): (u16, u16)) -> u16 {
            self.node(25, &[code, 0x4000 | 2 << 8 | 7, 8 << 8 | 7, x, y])
        }

        fn beside(&mut self, parts: &[u16]) -> u16 {
            for pair in parts.windows(2) {
                self.0[usize::from(pair[0]) + 2] = pair[1];
            }
            parts.first().copied().unwrap_or(0)
        }

        fn whole(&mut self, field: u16) -> u16 {
            self.node(10, &[2 << 8, 100, 40, field])
        }

        /// The letters and lines of one, at the corner of the page.
        fn drawn(&self, at: u16) -> Vec<(char, i32, i32)> {
            pieces(&self.0, at, Point { x: 0, y: 0 }, &ScreenFonts::default())
                .iter()
                .map(|piece| match piece {
                    Piece::Letter { code, at, .. } => (char::from(*code as u8), at.x, at.y),
                    Piece::Bar(area) => ('-', area.x, area.y),
                    _ => unreachable!("no other piece is of an older equation"),
                })
                .collect()
        }
    }

    /// Every kind of part, and where it begins.
    pub(in super::super::super) fn every_part() -> (Vec<u16>, u16) {
        let mut tree = Tree(vec![0; 8]);
        let mut parts = Vec::new();
        for class in [12, 14, 15, 16, 19, 20, 24] {
            let letters = [tree.letter('a', 1), tree.letter('b', 2)];
            let (upper, lower) = (tree.field(if class == 16 { 17 } else { 11 }, &letters, (3, 0)), tree.field(11, &[], (0, 20)));
            let first = match class {
                14 | 24 => tree.sign(0x61, (0, 4)),
                15 => tree.letter('l', 2),
                _ => upper,
            };
            let held = if first == upper { vec![upper, lower] } else { vec![first, upper, lower] };
            parts.push(tree.structure(class, &held));
        }
        parts.push(tree.letter('z', 3));
        let field = tree.field(11, &parts, (5, 6));
        let whole = tree.whole(field);
        (tree.0, whole)
    }

    #[test]
    fn letters_of_any_size_stand_on_the_line_of_their_field() {
        let mut tree = Tree(vec![0; 8]);
        let parts = [tree.letter('a', 0), tree.letter('b', 3)];
        let field = tree.field(11, &parts, (30, 9));
        let whole = tree.whole(field);
        assert_eq!(tree.drawn(whole), [('a', 30, 19), ('b', 36, 19)]);
    }

    #[test]
    fn neighbors_share_the_room_they_both_ask_for() {
        let mut tree = Tree(vec![0; 8]);
        let mut held = |code| {
            let letter = tree.letter(code, 2);
            let field = tree.field(11, &[letter], (0, 2));
            tree.structure(20, &[field])
        };
        let parts = [held('a'), held('b')];
        let last = tree.letter('c', 2);
        let field = tree.field(11, &[&parts[..], &[last]].concat(), (0, 0));
        assert_eq!(tree.drawn(field), [('a', 0, 10), ('b', 42, 10), ('c', 84, 10)]);
    }

    #[test]
    fn a_fraction_has_its_line_a_pixel_below_what_is_above_it() {
        let mut tree = Tree(vec![0; 8]);
        let (above, below) = (tree.letter('a', 2), tree.letter('b', 2));
        let parts = [tree.field(11, &[above], (3, 0)), tree.field(11, &[below], (4, 17))];
        let fraction = tree.structure(12, &parts);
        assert_eq!(tree.drawn(fraction), [('-', 0, 15), ('a', 3, 10), ('b', 4, 27)]);
    }

    #[test]
    fn the_name_of_a_limit_is_in_the_middle_above_what_it_goes_to() {
        let mut tree = Tree(vec![0; 8]);
        let (below, name) = (tree.letter('n', 0), "lim".chars().map(|c| tree.letter(c, 2)).collect::<Vec<_>>());
        let below = tree.field(11, &[below], (17, 12));
        let limit = tree.structure(15, &[&name[..], &[below]].concat());
        assert_eq!(tree.drawn(limit), [('l', 11, 10), ('i', 17, 10), ('m', 23, 10), ('n', 17, 22)]);
    }

    /// The faces of what an equation shows.
    fn faces(tree: &Tree, field: u16) -> Vec<Face> {
        let pieces = pieces(&tree.0, field, Point { x: 0, y: 0 }, &ScreenFonts::default());
        pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Letter { face, .. } => Some(*face),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_letter_is_cut_where_its_room_ends() {
        let mut tree = Tree(vec![0; 8]);
        let parts = [tree.letter('a', 2), tree.letter('f', 2)];
        let field = tree.field(11, &parts, (0, 0));
        let rooms: Vec<_> = pieces(&tree.0, field, Point { x: 3, y: 0 }, &ScreenFonts::default())
            .iter()
            .filter_map(|piece| match piece {
                Piece::Letter { room, .. } => Some(*room),
                _ => None,
            })
            .collect();
        assert_eq!(rooms, [(3, 9), (9, 15)]);
    }

    #[test]
    fn a_letter_has_the_size_its_two_bits_name() {
        let mut tree = Tree(vec![0; 8]);
        let parts = [0, 1, 2, 3].map(|size| tree.letter('a', size));
        let field = tree.field(11, &parts, (0, 0));
        assert_eq!(faces(&tree, field), [6, 8, 10, 12].map(|size| Face::classic(size, 0x40)));
    }

    #[test]
    fn signs_are_larger_than_letters_of_their_size_and_the_largest_have_a_font_of_their_own() {
        const SUM: u16 = 0xEF56;
        const INTEGRAL: u16 = 0xEF75;
        let mut tree = Tree(vec![0; 8]);
        let mut face = |code, size: u16| {
            let sign = tree.node(25, &[code, 0x4000 | size << 8 | 7, 8 << 8 | 7, 0, 0]);
            Node::read(&tree.0, sign).and_then(Node::face).ok()
        };
        assert_eq!([0, 1, 3].map(|size| face(SUM, size)), [Face::classic(14, 0x40), Face::signs(16, 0x40), Face::signs(26, 0x40)].map(Some));
        assert_eq!([0, 3].map(|size| face(INTEGRAL, size)), [16, 30].map(|size| Some(Face::signs(size, 0x40))));
    }

    #[test]
    fn a_part_that_is_beside_itself_ends_the_equation() {
        let mut tree = Tree(vec![0; 8]);
        let letter = tree.letter('a', 2);
        let field = tree.field(11, &[letter, letter], (0, 0));
        assert_eq!(tree.drawn(field), [('a', 0, 10)]);
    }
}
