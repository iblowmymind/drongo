//! The tree of a document's pages, columns and blocks: nodes in 8192-word
//! segments, each a length, a kind and the kind's own words.
use super::{word, DocumentError, Result, Size};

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

/// What a node is, of those that take part in the layout of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Column,
    Filler,
    List,
    Page,
    Text,
    /// A frame's place in the text.
    Anchored,
    TextFrame,
    GraphicsFrame,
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
    pub fn string(&self) -> Result<Vec<u8>> {
        const BYTES: usize = 7;
        let [end, begin] = [usize::from(self.word(2)?), usize::from(self.word(3)?)];
        let bytes: Vec<u8> = self.data.get(BYTES..).unwrap_or(&[]).iter().flat_map(|w| w.to_be_bytes()).collect();
        bytes.get(begin..end).map(<[u8]>::to_vec).ok_or(DocumentError::Damaged("a string"))
    }

    /// The first node under this one.
    pub fn child(&self) -> Result<Option<Ref>> {
        match self.kind {
            Kind::Page | Kind::Column | Kind::List | Kind::Table | Kind::TableColumn | Kind::Columns | Kind::Row | Kind::Rows => self.link(6),
            Kind::TextFrame | Kind::GraphicsFrame | Kind::TableFrame | Kind::Chart => self.link(14),
            Kind::Anchored => self.link(18),
            Kind::Filler | Kind::Text | Kind::Heading | Kind::Cell | Kind::Drawn(_) | Kind::Other(_) => Ok(None),
        }
    }

    pub fn size(&self) -> Result<Size> {
        let across = |at: usize| Ok(Size { width: self.points(at)?, height: self.points(at + 1)? });
        match self.kind {
            Kind::Page | Kind::Column | Kind::Filler | Kind::List | Kind::Table | Kind::TableColumn | Kind::Rows => across(4),
            // These run across, so their height comes first.
            Kind::Columns | Kind::Row => Ok(Size { width: self.points(5)?, height: self.points(4)? }),
            Kind::Text | Kind::Heading | Kind::Cell => across(9),
            Kind::TextFrame | Kind::GraphicsFrame | Kind::TableFrame | Kind::Chart | Kind::Drawn(_) => across(6),
            Kind::Anchored => across(7),
            Kind::Other(_) => Ok(Size { width: 0, height: 0 }),
        }
    }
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
}
