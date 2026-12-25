//! The tree of a document's pages, columns and blocks: nodes in 8192-word
//! segments, each a length, a kind and the kind's own words.
use super::{word, DocumentError, Result, Size};
use std::collections::HashSet;

const SEAL: u16 = 0xA72E;
const SEGMENT: usize = 8192;
/// Deeper than this no editor nests a page.
const DEEPEST: usize = 64;

/// Where a node is: its segment in the low bits, its place in the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Ref(pub u16);

/// What a node is, of those that take part in the layout of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Column,
    Filler,
    List,
    Page,
    Text,
    /// A frame anchored in the text.
    Anchored,
    Other(u16),
}

impl From<u16> for Kind {
    fn from(class: u16) -> Kind {
        match class {
            2 => Kind::Column,
            3 => Kind::Filler,
            4 => Kind::List,
            6 => Kind::Page,
            53 => Kind::Text,
            54 => Kind::Anchored,
            other => Kind::Other(other),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Node<'a> {
    pub at: Ref,
    pub kind: Kind,
    data: &'a [u16],
}

impl Node<'_> {
    pub fn word(&self, at: usize) -> Result<u16> {
        word(self.data, at)
    }

    fn pair(&self, at: usize) -> Result<Size> {
        Ok(Size { width: self.word(at)?.into(), height: self.word(at + 1)?.into() })
    }

    /// The node after this one under the same parent.
    fn next(&self) -> Result<Option<Ref>> {
        Ok(Some(Ref(self.word(1)?)).filter(|r| r.0 != 0))
    }

    /// The first node under this one.
    fn child(&self) -> Result<Option<Ref>> {
        match self.kind {
            Kind::Page | Kind::Column | Kind::List => Ok(Some(Ref(self.word(6)?)).filter(|r| r.0 != 0)),
            Kind::Filler | Kind::Text | Kind::Anchored | Kind::Other(_) => Ok(None),
        }
    }

    pub fn size(&self) -> Result<Size> {
        match self.kind {
            Kind::Page | Kind::Column | Kind::Filler | Kind::List => self.pair(4),
            Kind::Text => self.pair(9),
            Kind::Anchored => self.pair(7),
            Kind::Other(_) => Ok(Size { width: 0, height: 0 }),
        }
    }
}

/// A block of text on a page: where its window is and what it shows.
#[derive(Debug, Clone, Copy)]
pub(super) struct Block {
    pub at: Ref,
    pub x: i32,
    pub y: i32,
    pub size: Size,
    pub lines: usize,
    pub left: i32,
    pub right: i32,
    pub top: i32,
}

/// How the nodes under a node follow each other.
#[derive(Clone, Copy)]
enum Flow {
    Down,
    Across,
}

pub(super) struct Zone {
    words: Vec<u16>,
    segments: u16,
}

impl Zone {
    pub fn open(words: Vec<u16>) -> Result<Zone> {
        if word(&words, 0)? != SEAL {
            return Err(DocumentError::NotADocument);
        }
        let segments = word(&words, 7)?;
        if !segments.is_power_of_two() {
            return Err(DocumentError::Damaged("the page tree"));
        }
        Ok(Zone { words, segments })
    }

    pub fn root(&self) -> Ref {
        Ref(self.words[5])
    }

    pub fn node(&self, at: Ref) -> Result<Node<'_>> {
        /// A node's length and kind.
        const HEAD: usize = 2;
        let segment = at.0 & (self.segments - 1);
        let start = usize::from(segment) * SEGMENT + usize::from((at.0 - segment) >> 3);
        let len = usize::from(word(&self.words, start)?);
        let class = word(&self.words, start + 1)?;
        let data = self.words.get(start + HEAD..start + len).ok_or(DocumentError::Damaged("the page tree"))?;
        Ok(Node { at, kind: Kind::from(class >> 1), data })
    }

    /// The blocks of text of a page, each at its place.
    pub fn blocks(&self, page: Node<'_>) -> Result<Vec<Block>> {
        let mut blocks = Vec::new();
        self.place(page, 0, 0, Flow::Down, DEEPEST, &mut HashSet::new(), &mut blocks)?;
        Ok(blocks)
    }

    /// `seen` has the nodes placed so far: one that comes up again is in a
    /// ring of links.
    fn place(&self, node: Node<'_>, x: i32, y: i32, flow: Flow, depth: usize, seen: &mut HashSet<Ref>, out: &mut Vec<Block>) -> Result<()> {
        let deeper = depth.checked_sub(1).ok_or(DocumentError::Damaged("the page tree"))?;
        if node.kind == Kind::Text {
            let [side, ends] = [node.word(11)?, node.word(12)?].map(u16::to_be_bytes);
            out.push(Block {
                at: node.at,
                x,
                y,
                size: node.size()?,
                lines: node.word(4)?.into(),
                left: side[0].into(),
                right: side[1].into(),
                top: ends[0].into(),
            });
        }
        let (mut x, mut y) = (x, y);
        let mut next = node.child()?;
        while let Some(at) = next {
            if !seen.insert(at) {
                return Err(DocumentError::Damaged("the page tree"));
            }
            let child = self.node(at)?;
            // A page lists its columns across, a column its blocks down. A
            // list's size is given across its own direction first.
            let inside = match (child.kind, node.kind) {
                (Kind::List, Kind::Page) => Flow::Across,
                _ => Flow::Down,
            };
            self.place(child, x, y, inside, deeper, seen, out)?;
            let size = match (child.kind, inside) {
                (Kind::List, Flow::Across) => {
                    let Size { width, height } = child.size()?;
                    Size { width: height, height: width }
                }
                _ => child.size()?,
            };
            match flow {
                Flow::Down => y += size.height,
                Flow::Across => x += size.width,
            }
            next = child.next()?;
        }
        Ok(())
    }
}
