//! Canvases: pictures painted dot by dot or scanned. The file is an
//! Interpress master with nothing but one picture in it: a "raster encoding"
//! of a black and white one, and for one in color a list of its colors too.
use super::interpress::op;
use super::palette;
use super::text::BLACK;
use super::{DocumentError, Picture, Result, Size, LARGEST};

/// The type of a black and white one's file, and of one in color.
pub const CANVAS: u32 = 4428;
pub const COLOR_CANVAS: u32 = 6144;
const HEADER: &[u8] = b"Interpress/Xerox/2.1/RasterEncoding/1.0 ";
const COLOR_HEADER: &[u8] = b"Interpress/Xerox/3.0 ";
/// The rows of a picture are filled up to this many dots.
const ROW: usize = 32;

/// A canvas.
pub struct Canvas {
    pub(super) width: usize,
    pub(super) height: usize,
    /// The meters of a dot, down and across, each as parts of a whole.
    pub(super) pitch: [[i32; 2]; 2],
    pub(super) dots: Dots,
}

pub(super) enum Dots {
    /// Bits, row by row, each a whole number of [`ROW`]s, and set for black.
    Black(Vec<u8>),
    /// The number of its color for each, and the Y, E and S of the colors.
    Colored { numbers: Vec<u8>, colors: Vec<[i16; 3]> },
}

/// A token of an Interpress master.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Token<'a> {
    Number(i32),
    Ratio([i32; 2]),
    Operator(u16),
    Pixels(&'a [u8]),
    Bytes(&'a [u8]),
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
            8 => Some(Token::Bytes(bytes)),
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

    fn all(&mut self, expected: &[Token<'_>]) -> Result<bool> {
        for token in expected {
            if self.next()? != *token {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The meters of a dot.
    fn pitch(&mut self, first: Token<'_>) -> Result<[[i32; 2]; 2]> {
        let ratio = |token| match token {
            Token::Ratio(ratio @ [1..=i32::MAX, 1..=i32::MAX]) => Ok(ratio),
            _ => Err(DocumentError::Damaged("a canvas's scale")),
        };
        let down = ratio(first)?;
        let across = match self.next()? {
            Token::Operator(op::DUP) => down,
            other => ratio(other)?,
        };
        Ok([down, across])
    }

    /// The colors, each made of three numbers, up to how many they are.
    fn colors(&mut self) -> Result<Vec<[i16; 3]>> {
        const MOST: usize = 256;
        const MADE: [Token<'_>; 5] = [Token::Number(3), Token::Operator(op::MAKEVEC), Token::Number(0), Token::Operator(op::FGET), Token::Operator(op::DO)];
        let damaged = || DocumentError::Damaged("a canvas's colors");
        let part = |token| match token {
            Token::Number(n) => i16::try_from(n).map_err(|_| damaged()),
            _ => Err(damaged()),
        };
        let mut colors = Vec::new();
        loop {
            let first = self.next()?;
            let second = self.next()?;
            if second == Token::Operator(op::MAKEVEC) && first == Token::Number(colors.len() as i32) {
                return Ok(colors);
            }
            colors.push([part(first)?, part(second)?, part(self.next()?)?]);
            if colors.len() > MOST || !self.all(&MADE)? {
                return Err(damaged());
            }
        }
    }
}

impl Canvas {
    /// Whether a file whose type is not known begins as a black and white one.
    /// One in color begins as every master does.
    pub fn is_one(bytes: &[u8]) -> bool {
        bytes.starts_with(HEADER)
    }

    pub fn open(bytes: &[u8]) -> Result<Canvas> {
        if let Some(colored) = bytes.strip_prefix(COLOR_HEADER) {
            return Canvas::open_colored(colored);
        }
        let mut tokens = Tokens(bytes.strip_prefix(HEADER).ok_or(DocumentError::NotADocument)?);
        if tokens.next()? != Token::Operator(op::BEGIN) {
            return Err(DocumentError::NotADocument);
        }
        let first = tokens.next()?;
        let pitch = tokens.pitch(first)?;
        if !tokens.all(&[Token::Number(2), Token::Operator(op::MAKEVEC)])? {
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
        Ok(Canvas { width, height, pitch, dots: Dots::Black(dots.get(..len).ok_or(damaged)?.to_vec()) })
    }

    fn open_colored(bytes: &[u8]) -> Result<Canvas> {
        let mut tokens = Tokens(bytes);
        // What makes the operator for its colors comes first.
        let pitch = loop {
            if let first @ Token::Ratio(_) = tokens.next()? {
                break tokens.pitch(first)?;
            }
        };
        if !tokens.all(&[Token::Operator(op::SCALE2), Token::Operator(op::CONCATT)])? {
            return Err(DocumentError::Damaged("a canvas's scale"));
        }
        let colors = tokens.colors()?;
        while tokens.next()? != Token::Operator(op::FSET) {}
        let (height, width) = (tokens.side()?, tokens.side()?);
        if width * height > (LARGEST * LARGEST) as usize {
            return Err(DocumentError::TooLarge);
        }
        let damaged = DocumentError::Damaged("a canvas's dots");
        let numbers: Vec<u8> = loop {
            match tokens.next()? {
                Token::Pixels(&[0, bits @ (1 | 2 | 4 | 8), high, low, ref dots @ ..]) if usize::from(u16::from_be_bytes([high, low])) == width => {
                    let row = (width * usize::from(bits)).div_ceil(ROW) * (ROW / 8);
                    let number = |row: &[u8], x: usize| {
                        let bit = x * usize::from(bits);
                        row[bit / 8] << (bit % 8) >> (8 - bits)
                    };
                    break dots.chunks_exact(row).take(height).flat_map(|row| (0..width).map(move |x| number(row, x))).collect();
                }
                // As whole bytes, the first of which says how many each is.
                Token::Bytes(&[1, ref dots @ ..]) => break dots.iter().copied().take(width * height).collect(),
                Token::Pixels(_) | Token::Bytes(_) => return Err(damaged),
                Token::Number(_) | Token::Ratio(_) | Token::Operator(_) | Token::Other => {}
            }
        };
        if numbers.len() != width * height || numbers.iter().any(|&n| usize::from(n) >= colors.len()) {
            return Err(damaged);
        }
        Ok(Canvas { width, height, pitch, dots: Dots::Colored { numbers, colors } })
    }

    pub fn size(&self) -> Size {
        Size { width: self.width as i32, height: self.height as i32 }
    }

    /// What its window shows, each dot a pixel, without the dotted line that
    /// is drawn around it.
    pub fn draw(&self) -> Result<Picture> {
        let size = self.size();
        if self.width * self.height > (LARGEST * LARGEST) as usize {
            return Err(DocumentError::TooLarge);
        }
        let mut picture = Picture::new(size);
        match &self.dots {
            Dots::Black(bits) => {
                for (y, row) in picture.pixels.chunks_exact_mut(self.width).enumerate() {
                    for (_, pixel) in row.iter_mut().enumerate().filter(|&(x, _)| black(bits, self.width, x, y)) {
                        *pixel = BLACK;
                    }
                }
            }
            Dots::Colored { numbers, colors } => {
                let shown: Vec<_> = colors.iter().map(|&color| palette::shown(color)).collect();
                picture.pixels = numbers.iter().map(|&number| shown[usize::from(number)]).collect();
            }
        }
        Ok(picture)
    }
}

/// A dot of a black and white picture this wide.
pub(super) fn black(bits: &[u8], width: usize, x: usize, y: usize) -> bool {
    bits[y * width.div_ceil(ROW) * (ROW / 8) + x / 8] << (x % 8) & 0x80 != 0
}
