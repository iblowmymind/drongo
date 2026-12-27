//! The page tree of ViewPoint 1 and 2, turned into the later one the way
//! the later software turns such a document when it opens one.
//!
//! A place in the old tree is that of a word, and nodes are of the same
//! classes, but their parts are shorter and stand elsewhere. Star's is
//! turned into ViewPoint's first (`star`).
use super::{image::IMAGE_COLOR, stroke::BLACK, word, star, zone::{Content, Kind, Node, Page, Ref}, DocumentError, Result};
use std::collections::HashMap;

pub(super) const SEAL: u16 = 0xA57E;

/// A node of the later form: its class and its words.
type Later = (u16, Vec<u16>);

/// The tree and the old words, which still hold the strings.
pub(super) struct Tree {
    words: Vec<u16>,
    pub maker: Maker,
    nodes: HashMap<Ref, Later>,
    /// What a text says that the tree has itself.
    texts: Vec<(Ref, Vec<u8>)>,
}

/// Whose tree it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Maker {
    ViewPoint,
    Star,
}

/// A part of a node: where it was, where it is now, and how long it is.
pub(super) type Part = (usize, usize, usize);

/// The length of a node of the later form, and the parts it takes over.
fn parts(class: u16) -> Option<(usize, &'static [Part])> {
    Some(match class {
        2 => (18, &[(0, 0, 2), (3, 4, 4), (7, 8, 9)]),
        3 => (8, &[(0, 0, 2), (3, 4, 3)]),
        4 => (8, &[(0, 0, 2), (3, 4, 4)]),
        6 => (16, &[(0, 0, 2), (3, 4, 4), (7, 8, 7)]),
        27 | 30 | 32 | 37 => (42, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 14, 2)]),
        28 => (34, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 14, 8), (19, 24, 1), (20, 26, 2), (22, 30, 4)]),
        33 => (30, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 14, 3), (14, 18, 8)]),
        34 => (22, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 14, 3), (14, 20, 1)]),
        29 | 35 => (38, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 14, 2), (14, 18, 1), (15, 20, 2), (17, 24, 4), (21, 28, 1)]),
        36 => (18, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 14, 3)]),
        38 => (30, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 14, 3), (14, 20, 6)]),
        39 => (18, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 14, 2)]),
        40 => (20, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 14, 3)]),
        42 => (32, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 14, 3), (14, 20, 12)]),
        43 | 45 => (26, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 14, 2), (14, 18, 1), (15, 20, 2)]),
        55 => (26, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 14, 2), (14, 18, 1), (15, 20, 2)]),
        58 => (26, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 14, 2), (14, 18, 1), (15, 20, 2)]),
        // An equation's frame, which became another class.
        13 | 61 => (30, &[(0, 0, 2), (3, 4, 6), (10, 12, 1), (11, 18, 1), (14, 24, 1), (15, 26, 2)]),
        44 => (12, &[(0, 0, 2), (3, 4, 4), (7, 8, 4)]),
        46 => (22, &[(0, 0, 2), (3, 4, 4), (7, 8, 11), (18, 20, 2)]),
        47 => (20, &[(0, 0, 2), (3, 4, 10), (17, 14, 1), (13, 16, 4)]),
        48 => (18, &[(0, 0, 2), (3, 4, 4), (7, 8, 3), (10, 12, 6)]),
        49 => (12, &[(0, 0, 2), (3, 4, 4), (8, 8, 2), (7, 10, 1)]),
        50 => (18, &[(0, 0, 2), (3, 4, 10), (14, 14, 1), (13, 16, 1)]),
        51 => (10, &[(0, 0, 2), (3, 4, 4), (7, 8, 1)]),
        53 | 56 => (16, &[(0, 0, 2), (3, 4, 10), (13, 14, 1)]),
        54 => (22, &[(0, 0, 2), (3, 4, 8), (13, 14, 3), (16, 18, 2)]),
        57 => (6, &[(0, 0, 2), (3, 4, 1)]),
        _ => return None,
    })
}



impl Tree {
    /// The tree, and its pages.
    pub fn open(words: Vec<u16>) -> Result<(Tree, Vec<Page>)> {
        let root = usize::from(word(&words, 1)?);
        let (maker, pages) = if word(&words, root)? == star::ROOT {
            (Maker::Star, star::pages(&words, root)?)
        } else {
            const TABLE: usize = 5;
            (Maker::ViewPoint, super::zone::pages(words.get(root + TABLE..).unwrap_or(&[]))?)
        };
        let mut tree = Tree { words, maker, nodes: HashMap::new(), texts: Vec::new() };
        let mut waiting: Vec<Ref> = pages.iter().map(|p| p.at).collect();
        while let Some(at) = waiting.pop() {
            if tree.nodes.contains_key(&at) {
                continue;
            }
            if maker == Maker::Star {
                tree.texts.extend(star::text(&tree.words, at)?.map(|text| (at, text)));
                star::rename(&mut tree.words, at)?;
            }
            let node = tree.later(at)?;
            waiting.extend(tree.follow(at, &node)?);
            tree.nodes.insert(at, node);
        }
        Ok((tree, pages))
    }

    /// The texts the tree has itself, each of a node.
    pub fn texts(&self) -> &[(Ref, Vec<u8>)] {
        &self.texts
    }

    pub fn words(&self) -> &[u16] {
        &self.words
    }

    pub fn node(&self, at: Ref) -> Result<Node<'_>> {
        let (class, data) = self.nodes.get(&at).ok_or(DocumentError::Damaged("the page tree"))?;
        Ok(Node { at, kind: Kind::from(*class), data })
    }

    /// The bytes of a stored string.
    pub fn string(&self, at: Ref) -> Result<Vec<u8>> {
        const BYTES: usize = 5;
        let len = usize::from(self.old(at, 2));
        let words = self.words.get(usize::from(at.0) + BYTES..).unwrap_or(&[]);
        let bytes: Vec<u8> = words.iter().take(len.div_ceil(2)).flat_map(|w| w.to_be_bytes()).collect();
        bytes.get(..len).map(<[u8]>::to_vec).ok_or(DocumentError::Damaged("a string"))
    }

    /// A word near a place; nodes were stored shorter by the first versions.
    fn old(&self, at: Ref, offset: usize) -> u16 {
        self.words.get(usize::from(at.0) + offset).copied().unwrap_or(0)
    }

    /// The nodes this one leads to: the first under it, the next beside it
    /// and those of its captions, whose record is taken over here.
    fn follow(&mut self, at: Ref, (class, data): &Later) -> Result<Vec<Ref>> {
        let node = Node { at, kind: Kind::from(*class), data };
        if data.is_empty() {
            return Ok(Vec::new());
        }
        let mut found = vec![node.link(1)?, node.child()?];
        if matches!(node.kind, Kind::Framed(Content::Illustration(_))) {
            const LABELS: usize = 15;
            found.push(node.link(LABELS)?);
        }
        if let Some(captions) = node.frame().map(|(captions, _)| node.link(captions)).transpose()?.flatten() {
            const TEXTS: [usize; 4] = [4, 5, 6, 7];
            const LENGTH: usize = 9;
            let record: Vec<u16> = (0..LENGTH).map(|i| self.old(captions, i)).chain([0]).collect();
            found.extend(TEXTS.map(|i| Some(Ref(record[i])).filter(|r| r.0 != 0)));
            self.nodes.insert(captions, (0, record));
        }
        Ok(found.into_iter().flatten().collect())
    }

    fn later(&self, at: Ref) -> Result<Later> {
        let class = word(&self.words, at.0.into())?;
        let old = |i: usize| self.old(at, 1 + i);
        let own = if self.maker == Maker::Star { star::parts(class) } else { None };
        let Some((len, parts)) = own.or_else(|| parts(class)) else {
            // Its neighbors are all that is known of it.
            return Ok((class, vec![old(0), old(1)]));
        };
        let mut data = vec![0; len];
        for &(from, to, len) in parts {
            for i in 0..len {
                data[to + i] = old(from + i);
            }
        }
        const EQUATION: u16 = 13;
        /// What holds a text in an illustration.
        const LABEL: u16 = 57;
        let class = if class == EQUATION { 61 } else { class };
        // Whether what is under a text shows through, which its block says.
        let seen_through = |block: u16| {
            const LOOK: usize = 1 + 3 + 9;
            self.old(Ref(block), LOOK) & 2 != 0
        };
        if class == LABEL {
            data[5] = u16::from(seen_through(old(3)));
        }
        let node = Node { at, kind: Kind::from(class), data: &data };
        let kind = node.kind;
        if let Some((_, looks)) = node.frame() {
            // The background is white, or not there.
            let clear = match kind {
                Kind::TextFrame => seen_through(old(11)),
                Kind::Framed(Content::Image) => old(11) & 1 == 0,
                _ => false,
            };
            data[looks + 1] = data[looks + 1] & !0x100 | u16::from(clear) << 8;
            if kind == Kind::Framed(Content::Image) {
                data[IMAGE_COLOR] = BLACK;
            }
            (data[looks + 2], data[looks + 3]) = (BLACK, if clear { 0x7FFF } else { 0 });
        } else if let Kind::Drawn(figure) = node.kind {
            figure.color(&mut data, |i| self.old(Ref(old(20)), i));
        }
        Ok((class, data))
    }
}

impl super::zone::Figure {
    /// The colors a shape did not have: its lines and patterns were black on
    /// white. `ends` are the words a slice kept apart.
    fn color(self, data: &mut [u16], ends: impl Fn(usize) -> u16) {
        use super::zone::Figure::{Curve, Ellipse, Line, Point, Rectangle, Slice, Triangle};
        match self {
            Line | Curve => data[17] = BLACK,
            Point => data[16] = BLACK,
            Rectangle | Ellipse | Triangle | Slice => data[17..20].fill(BLACK),
        }
        match self {
            Curve => data[26..29].fill(BLACK),
            Slice => (26..29).for_each(|i| data[i] = ends(i - 26)),
            Line | Point | Rectangle | Ellipse | Triangle => {}
        }
    }
}
