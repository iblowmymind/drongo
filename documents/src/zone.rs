//! The tree of a document's pages, columns and blocks: nodes in 8192-word
//! segments, each a length, a kind and the kind's own words.
use super::illustration::Artist;
use super::equation::Equations;
use super::{older, word, DocumentError, Result, Size};

const SEAL: u16 = 0xA72E;
const SEGMENT: usize = 8192;

/// Where a node is: its segment in the low bits, its place in the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Ref(pub u16);

/// A drawn shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Figure {
    Line,
    Curve,
    Rectangle,
    Ellipse,
    Triangle,
    Slice,
    Point,
}

/// What other frames hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Content {
    /// A scanned or painted picture.
    Image,
    /// A drawing of Pro Illustrator, or a diagram of DocuTeam. Without
    /// DocuTeam the workstation leaves a diagram's frame empty.
    Illustration(Artist),
    Equation,
}

/// What a node is, of those that take part in the layout of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Column,
    Filler,
    List,
    Page,
    Text,
    /// What a text in an illustration is under.
    Label,
    /// What a picture in an illustration is under.
    Picture,
    /// A frame's place in the text.
    Anchored,
    TextFrame,
    GraphicsFrame,
    /// A CUSP button, which holds its label as a graphics frame holds shapes.
    Button,
    TableFrame,
    Table,
    /// A column of a table, with the columns it is divided into.
    TableColumn,
    /// The text at the head of a column.
    Heading,
    /// The columns a column is divided into.
    Columns,
    Row,
    Cell,
    /// The rows of a table, or those a row has in a divided column.
    Rows,
    Drawn(Figure),
    /// A frame with something of another program in it.
    Framed(Content),
    /// A chart, with the shapes and text it is drawn with.
    Chart,
    Other(u16),
}

impl From<u16> for Kind {
    fn from(class: u16) -> Kind {
        match class {
            2 => Kind::Column,
            3 => Kind::Filler,
            4 => Kind::List,
            6 => Kind::Page,
            27 | 30 | 32 | 37 => Kind::Chart,
            28 => Kind::Framed(Content::Image),
            29 => Kind::Button,
            33 => Kind::Drawn(Figure::Curve),
            34 => Kind::Drawn(Figure::Ellipse),
            35 => Kind::GraphicsFrame,
            36 => Kind::Drawn(Figure::Line),
            38 => Kind::Drawn(Figure::Slice),
            39 => Kind::Drawn(Figure::Point),
            40 => Kind::Drawn(Figure::Rectangle),
            42 => Kind::Drawn(Figure::Triangle),
            43 => Kind::TextFrame,
            44 => Kind::Table,
            45 => Kind::TableFrame,
            46 => Kind::TableColumn,
            47 => Kind::Heading,
            48 => Kind::Columns,
            49 => Kind::Row,
            50 => Kind::Cell,
            51 => Kind::Rows,
            // In the text, in an illustration and in an equation.
            53 | 56 | 60 => Kind::Text,
            54 => Kind::Anchored,
            55 => Kind::Framed(Content::Illustration(Artist::ProIllustrator)),
            57 => Kind::Label,
            58 => Kind::Framed(Content::Illustration(Artist::DocuTeam)),
            61 => Kind::Framed(Content::Equation),
            62 => Kind::Picture,
            other => Kind::Other(other),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Node<'a> {
    pub at: Ref,
    pub kind: Kind,
    pub data: &'a [u16],
}

impl Node<'_> {
    pub fn word(&self, at: usize) -> Result<u16> {
        word(self.data, at)
    }

    /// A number of points.
    pub fn points(&self, at: usize) -> Result<i32> {
        Ok(self.word(at)?.into())
    }

    /// Two numbers of points, one in each byte.
    pub fn bytes(&self, at: usize) -> Result<[i32; 2]> {
        Ok(self.word(at)?.to_be_bytes().map(i32::from))
    }

    /// Another node this one names, if it does.
    pub fn link(&self, at: usize) -> Result<Option<Ref>> {
        Ok(Some(Ref(self.word(at)?)).filter(|r| r.0 != 0))
    }

    /// The bytes of a stored string.
    fn string(&self) -> Result<Vec<u8>> {
        const BYTES: usize = 7;
        let [end, begin] = [usize::from(self.word(2)?), usize::from(self.word(3)?)];
        let bytes: Vec<u8> = self.data.get(BYTES..).unwrap_or(&[]).iter().flat_map(|w| w.to_be_bytes()).collect();
        bytes.get(begin..end).map(<[u8]>::to_vec).ok_or(DocumentError::Damaged("a string"))
    }

    /// The first node under this one.
    pub fn child(&self) -> Result<Option<Ref>> {
        match self.kind {
            Kind::Page | Kind::Column | Kind::List | Kind::Table | Kind::TableColumn | Kind::Columns | Kind::Row | Kind::Rows => self.link(6),
            Kind::TextFrame | Kind::GraphicsFrame | Kind::Button | Kind::TableFrame | Kind::Chart | Kind::Picture => self.link(14),
            Kind::Label => self.link(4),
            Kind::Anchored => self.link(18),
            Kind::Filler | Kind::Text | Kind::Heading | Kind::Cell | Kind::Drawn(_) | Kind::Framed(_) | Kind::Other(_) => Ok(None),
        }
    }

    /// Where the record of a frame's captions is named, and where the words
    /// about its border and background begin.
    pub fn frame(&self) -> Option<(usize, usize)> {
        match self.kind {
            Kind::TextFrame | Kind::GraphicsFrame | Kind::Button | Kind::TableFrame | Kind::Framed(Content::Illustration(_)) => Some((18, 20)),
            Kind::Framed(Content::Image | Content::Equation) => Some((24, 26)),
            _ => None,
        }
    }

    pub fn size(&self) -> Result<Size> {
        let across = |at: usize| Ok(Size { width: self.points(at)?, height: self.points(at + 1)? });
        match self.kind {
            Kind::Page | Kind::Column | Kind::Filler | Kind::List | Kind::Table | Kind::TableColumn | Kind::Rows => across(4),
            // These run across, so their height comes first.
            Kind::Columns | Kind::Row => Ok(Size { width: self.points(5)?, height: self.points(4)? }),
            Kind::Text | Kind::Heading | Kind::Cell => across(9),
            Kind::TextFrame | Kind::GraphicsFrame | Kind::Button | Kind::TableFrame | Kind::Framed(_) | Kind::Chart | Kind::Drawn(_) => across(6),
            Kind::Anchored => across(7),
            Kind::Label | Kind::Picture | Kind::Other(_) => Ok(Size { width: 0, height: 0 }),
        }
    }
}

/// The tree of one of the versions.
pub(super) enum Zone {
    /// Of the software since ViewPoint 3.
    Later(Segments),
    /// Of Star 5 and ViewPoint 1 and 2.
    Older(older::Tree),
}

pub(super) struct Segments {
    words: Vec<u16>,
    segments: u16,
}

/// A page of the page table: where it is and its number.
#[derive(Clone, Copy)]
pub(super) struct Page {
    pub at: Ref,
    pub number: u16,
}

/// The pages of a page table: their number, stored twice, then each.
pub(super) fn pages(table: &[u16]) -> Result<Vec<Page>> {
    let count = usize::from(word(table, 0)?);
    let pages = table.get(2..2 + 2 * count).ok_or(DocumentError::Damaged("the page table"))?;
    Ok(pages.as_chunks::<2>().0.iter().map(|&[at, number]| Page { at: Ref(at), number }).collect())
}

impl Zone {
    pub fn is_older(&self) -> bool {
        matches!(self, Zone::Older(_))
    }

    /// The equations of a document with this tree.
    pub fn equations(&self, segments: &[(u16, &[u8])]) -> Equations {
        match self {
            Zone::Older(tree) => Equations::Older(tree.words().to_vec(), tree.maker),
            Zone::Later(_) => Equations::later(segments),
        }
    }

    /// The tree, and the pages in it.
    pub fn open(words: Vec<u16>) -> Result<(Zone, Vec<Page>)> {
        const OLDER_SEAL: usize = 2;
        if word(&words, OLDER_SEAL)? == older::SEAL && word(&words, 0)? != SEAL {
            let (tree, pages) = older::Tree::open(words)?;
            return Ok((Zone::Older(tree), pages));
        }
        if word(&words, 0)? != SEAL {
            return Err(DocumentError::NotADocument);
        }
        let segments = word(&words, 7)?;
        if !segments.is_power_of_two() {
            return Err(DocumentError::Damaged("the page tree"));
        }
        let root = Ref(word(&words, 5)?);
        let zone = Segments { words, segments };
        const TABLE: usize = 6;
        let pages = pages(zone.node(root)?.data.get(TABLE..).unwrap_or(&[]))?;
        Ok((Zone::Later(zone), pages))
    }

    pub fn node(&self, at: Ref) -> Result<Node<'_>> {
        match self {
            Zone::Later(zone) => zone.node(at),
            Zone::Older(tree) => tree.node(at),
        }
    }

    /// The texts that are in the tree and not with the others.
    pub fn texts(&self) -> &[(Ref, Vec<u8>)] {
        match self {
            Zone::Later(_) => &[],
            Zone::Older(tree) => tree.texts(),
        }
    }

    /// The bytes of a stored string.
    pub fn string(&self, at: Ref) -> Result<Vec<u8>> {
        match self {
            Zone::Later(zone) => zone.node(at)?.string(),
            Zone::Older(tree) => tree.string(at),
        }
    }
}

impl Segments {
    fn node(&self, at: Ref) -> Result<Node<'_>> {
        /// A node's length and kind.
        const HEAD: usize = 2;
        let segment = at.0 & (self.segments - 1);
        let start = usize::from(segment) * SEGMENT + usize::from((at.0 - segment) >> 3);
        let len = usize::from(word(&self.words, start)?);
        let class = word(&self.words, start + 1)?;
        let data = self.words.get(start + HEAD..start + len).ok_or(DocumentError::Damaged("the page tree"))?;
        Ok(Node { at, kind: Kind::from(class >> 1), data })
    }
}
