//! Canvases: black and white pictures painted dot by dot or scanned. The
//! file is an Interpress "raster encoding", a master with nothing but one
//! picture in it.
use super::interpress::op;
use super::text::BLACK;
use super::{DocumentError, Picture, Result, Size, LARGEST};

/// The type of its file.
pub const CANVAS: u32 = 4428;
const HEADER: &[u8] = b"Interpress/Xerox/2.1/RasterEncoding/1.0 ";
/// The rows of a picture are filled up to this many dots.
const ROW: usize = 32;

/// A canvas.
pub struct Canvas {
    pub(super) width: usize,
    pub(super) height: usize,
    /// The meters of a dot, down and across, each as parts of a whole.
    pub(super) pitch: [[i32; 2]; 2],
    /// Bits, row by row, each a whole number of [`ROW`]s.
    dots: Vec<u8>,
}

/// A token of an Interpress master.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Token<'a> {
    Number(i32),
    Ratio([i32; 2]),
    Operator(u16),
    Pixels(&'a [u8]),
    Other,
}

struct Tokens<'a>(&'a [u8]);

impl<'a> Tokens<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(len).ok_or(DocumentError::Damaged("it ends early"))?;
        self.0 = rest;
        Ok(taken)
    }

    fn length(&mut self, bytes: usize) -> Result<usize> {
        Ok(self.take(bytes)?.iter().fold(0, |all, &b| all << 8 | usize::from(b)))
    }

    fn next(&mut self) -> Result<Token<'a>> {
        const ZERO: i32 = 4000;
        let first = self.take(1)?[0];
        let low = first & 0x1F;
        let len = match first >> 5 {
            0..=3 => return Ok(Token::Number((i32::from(first) << 8 | i32::from(self.take(1)?[0])) - ZERO)),
            4 => return Ok(Token::Operator(low.into())),
            5 => return Ok(Token::Operator(u16::from(low) << 8 | u16::from(self.take(1)?[0]))),
            6 => self.length(1)?,
            _ => self.length(3)?,
        };
        let bytes = self.take(len)?;
        let whole = |bytes: &[u8]| match bytes.len() {
            1..=4 => Some(bytes[1..].iter().fold(i32::from(bytes[0] as i8), |all, &b| all << 8 | i32::from(b))),
            _ => None,
        };
        Ok(match low {
            2 => whole(bytes).map(Token::Number),
            4 => {
                let (above, below) = bytes.split_at(len / 2);
                whole(above).zip(whole(below)).map(|(above, below)| Token::Ratio([above, below]))
            }
            9 => Some(Token::Pixels(bytes)),
            _ => None,
        }.unwrap_or(Token::Other))
    }

    fn side(&mut self) -> Result<usize> {
        match self.next()? {
            Token::Number(n @ 1..=0x7FFF) => Ok(n as usize),
            _ => Err(DocumentError::Damaged("a canvas's size")),
        }
    }
}

impl Canvas {
    /// Whether a file whose type is not known begins as one.
    pub fn is_one(bytes: &[u8]) -> bool {
        bytes.starts_with(HEADER)
    }

    pub fn open(bytes: &[u8]) -> Result<Canvas> {
        let mut tokens = Tokens(bytes.strip_prefix(HEADER).ok_or(DocumentError::NotADocument)?);
        if tokens.next()? != Token::Operator(op::BEGIN) {
            return Err(DocumentError::NotADocument);
        }
        let ratio = |token| match token {
            Token::Ratio(ratio @ [1..=i32::MAX, 1..=i32::MAX]) => Ok(ratio),
            _ => Err(DocumentError::Damaged("a canvas's scale")),
        };
        let down = ratio(tokens.next()?)?;
        let across = match tokens.next()? {
            Token::Operator(op::DUP) => down,
            other => ratio(other)?,
        };
        if [tokens.next()?, tokens.next()?] != [Token::Number(2), Token::Operator(op::MAKEVEC)] {
            return Err(DocumentError::Damaged("a canvas's scale"));
        }
        let (width, height) = (tokens.side()?, tokens.side()?);
        let pixels = loop {
            if let Token::Pixels(pixels) = tokens.next()? {
                break pixels;
            }
        };
        let damaged = DocumentError::Damaged("a canvas's dots");
        // How many bits a dot has comes first; old files say none.
        let [_, _, high, low, ref dots @ ..] = *pixels else { return Err(damaged) };
        let len = width.div_ceil(ROW) * (ROW / 8) * height;
        if usize::from(u16::from_be_bytes([high, low])) != width {
            return Err(damaged);
        }
        Ok(Canvas { width, height, pitch: [down, across], dots: dots.get(..len).ok_or(damaged)?.to_vec() })
    }

    pub fn size(&self) -> Size {
        Size { width: self.width as i32, height: self.height as i32 }
    }

    pub(super) fn black(&self, x: usize, y: usize) -> bool {
        x < self.width && y < self.height && self.dots[y * self.width.div_ceil(ROW) * (ROW / 8) + x / 8] << (x % 8) & 0x80 != 0
    }

    /// What its window shows, each dot a pixel, without the dotted line that
    /// is drawn around it.
    pub fn draw(&self) -> Result<Picture> {
        let size = self.size();
        if self.width * self.height > (LARGEST * LARGEST) as usize {
            return Err(DocumentError::TooLarge);
        }
        let mut picture = Picture::new(size);
        for (y, row) in picture.pixels.chunks_exact_mut(self.width).enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                if self.black(x, y) {
                    *pixel = BLACK;
                }
            }
        }
        Ok(picture)
    }
}
