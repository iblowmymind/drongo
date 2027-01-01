//! Interpress tokens in the Xerox encoding, each in the form GlobalView
//! gives it.

/// Operators, by their numbers in the standard.
pub(crate) mod op {
    pub const SETXY: u16 = 10;
    pub const SETXYREL: u16 = 11;
    pub const SETXREL: u16 = 12;
    pub const SETYREL: u16 = 13;
    pub const LINETOX: u16 = 14;
    pub const LINETOY: u16 = 15;
    pub const IGET: u16 = 18;
    pub const ISET: u16 = 19;
    pub const FGET: u16 = 20;
    pub const FSET: u16 = 21;
    pub const SHOW: u16 = 22;
    pub const LINETO: u16 = 23;
    pub const MASKSTROKE: u16 = 24;
    pub const MOVETO: u16 = 25;
    pub const BEGIN: u16 = 102;
    pub const END: u16 = 103;
    pub const LBRACE: u16 = 106;
    pub const RBRACE: u16 = 107;
    pub const CORRECT: u16 = 110;
    pub const MAKESIMPLECO: u16 = 114;
    pub const DOSAVESIMPLEBODY: u16 = 120;
    pub const DO: u16 = 231;
    pub const DOSAVEALL: u16 = 233;
    pub const FINDCOLORMODELOPERATOR: u16 = 422;
    pub const GETCP: u16 = 159;
    pub const FINDFONT: u16 = 147;
    pub const MODIFYFONT: u16 = 148;
    pub const SETFONT: u16 = 151;
    pub const SETCORRECTMEASURE: u16 = 154;
    pub const SETCORRECTTOLERANCE: u16 = 155;
    pub const CONCAT: u16 = 165;
    pub const TRANSLATE: u16 = 162;
    pub const ROTATE: u16 = 163;
    pub const SCALE: u16 = 164;
    pub const SCALE2: u16 = 166;
    pub const CONCATT: u16 = 168;
    pub const POP: u16 = 180;
    pub const DUP: u16 = 181;
    pub const MARK: u16 = 186;
    pub const COUNT: u16 = 188;
    pub const UNMARK0: u16 = 192;
    pub const MAKEVEC: u16 = 283;
    pub const CURVETO: u16 = 402;
    pub const CONICTO: u16 = 404;
    pub const MASKRECTANGLE: u16 = 410;
    pub const STARTUNDERLINE: u16 = 413;
    pub const MASKUNDERLINE: u16 = 414;
    pub const CLIPRECTANGLE: u16 = 419;
    pub const MASKVECTOR: u16 = 441;
    pub const MASKSTROKECLOSED: u16 = 440;
    pub const MASKDASHEDSTROKE: u16 = 442;
    pub const SETGRAY: u16 = 424;
    pub const MAKEGRAY: u16 = 425;
    pub const MASKFILL: u16 = 409;
    pub const MAKEOUTLINE: u16 = 417;
    pub const COPY: u16 = 183;
    pub const MAKESAMPLEDBLACK: u16 = 426;
    pub const MAKESAMPLEDCOLOR: u16 = 427;
    pub const MAKEPIXELARRAY: u16 = 450;
    pub const MASKPIXEL: u16 = 452;
    pub const ERROR: u16 = 600;
}

/// The imager's variables, by their numbers.
pub(crate) mod variable {
    pub const TRANSFORMATION: i32 = 4;
    pub const PRIORITY: i32 = 5;
    pub const FONT: i32 = 12;
    pub const COLOR: i32 = 13;
    pub const STROKE_WIDTH: i32 = 15;
    pub const STROKE_END: i32 = 16;
    pub const AMPLIFY_SPACE: i32 = 18;
    pub const STROKE_JOINT: i32 = 23;
}

const STRING: u8 = 1;
const INTEGER: u8 = 2;
const RATIONAL: u8 = 4;
const IDENTIFIER: u8 = 5;
const LARGE_VECTOR: u8 = 8;
const PACKED_PIXELS: u8 = 9;
const INSERTED_FILE: u8 = 11;

/// The Interpress of the last ones.
pub(crate) const NEWEST: &str = "3.0";

/// A master being written.
pub(crate) struct Master(Vec<u8>);

impl Master {
    pub fn new(version: &str) -> Master {
        Master(format!("Interpress/Xerox/{version} ").into_bytes())
    }

    pub fn finish(self) -> Vec<u8> {
        self.0
    }

    /// Adds what is written already.
    pub fn raw(&mut self, bytes: &[u8]) {
        self.0.extend(bytes);
    }

    pub fn op(&mut self, operator: u16) {
        const LONG: u16 = 32;
        if operator < LONG {
            self.0.push(0x80 | operator as u8);
        } else {
            self.0.extend((0xA000 | operator).to_be_bytes());
        }
    }

    pub fn sequence(&mut self, kind: u8, bytes: &[u8]) {
        match u8::try_from(bytes.len()) {
            Ok(len) => self.0.extend([0xC0 | kind, len]),
            Err(_) => self.0.extend((u32::from(0xE0 | kind) << 24 | bytes.len() as u32 & 0xFF_FFFF).to_be_bytes()),
        }
        self.0.extend(bytes);
    }

    pub fn number(&mut self, n: i32) {
        const ZERO: i32 = 4000;
        const MOST: i32 = 0x7FFF - ZERO;
        match i16::try_from(n) {
            _ if (-ZERO..=MOST).contains(&n) => self.0.extend(((n + ZERO) as u16).to_be_bytes()),
            Ok(n) => self.sequence(INTEGER, &n.to_be_bytes()),
            Err(_) => self.sequence(INTEGER, &n.to_be_bytes()),
        }
    }

    pub fn ratio(&mut self, above: i32, below: i32) {
        if below == 1 {
            return self.number(above);
        }
        match (i16::try_from(above), i16::try_from(below)) {
            (Ok(above), Ok(below)) => self.sequence(RATIONAL, &[above.to_be_bytes(), below.to_be_bytes()].concat()),
            _ => self.sequence(RATIONAL, &[above.to_be_bytes(), below.to_be_bytes()].concat()),
        }
    }

    /// A number as GlobalView for X gives it: whole, or as the first fraction
    /// that comes so near that nobody can tell.
    pub fn real(&mut self, number: f32) {
        const WHOLE_AT: f32 = 2_147_483_520.0;
        const NEAR: f32 = 1.0 / (1 << 21) as f32;
        /// The bits of a number's power of two.
        const POWER: u32 = 0x7F80_0000;
        if number.round_ties_even() == number {
            return self.number(number as i32);
        }
        let size = number.abs();
        let (mut above, mut below) = (size.trunc(), 1.0);
        let (mut last, mut rest) = ((1.0, 0.0), size - above);
        let power = |v: f32| f32::from_bits(v.to_bits() & POWER);
        while above != size * below && (above - size * below).abs() > NEAR * power(above.max(size * below)) {
            let turned = 1.0 / rest;
            let whole = turned.trunc();
            let next = (whole * above + last.0, whole * below + last.1);
            if next.0 > WHOLE_AT || next.1 > WHOLE_AT {
                break;
            }
            last = (above, below);
            (above, below) = next;
            rest = turned - whole;
        }
        self.ratio(above.copysign(number) as i32, below as i32);
    }

    pub fn identifier(&mut self, name: &str) {
        self.sequence(IDENTIFIER, name.as_bytes());
    }

    pub fn string(&mut self, bytes: &[u8]) {
        self.sequence(STRING, bytes);
    }

    /// What a file the printer has stands for.
    pub fn inserted(&mut self, name: &[u8]) {
        self.sequence(INSERTED_FILE, name);
    }

    /// Rows of pixels of so many bits each, a row filled up to 32.
    pub fn pixels(&mut self, bits: u16, width: u16, rows: impl Iterator<Item = u8>) {
        let vector: Vec<u8> = bits.to_be_bytes().into_iter().chain(width.to_be_bytes()).chain(rows).collect();
        self.sequence(PACKED_PIXELS, &vector);
    }

    /// Small numbers, each in a byte.
    pub fn bytes(&mut self, numbers: impl Iterator<Item = u8>) {
        let vector: Vec<u8> = std::iter::once(1).chain(numbers).collect();
        self.sequence(LARGE_VECTOR, &vector);
    }

    /// Numbers and what is done with them.
    pub fn put(&mut self, numbers: &[i32], operator: u16) {
        for &n in numbers {
            self.number(n);
        }
        self.op(operator);
    }

    /// A vector of an identifier's parts.
    pub fn name(&mut self, parts: &[&str]) {
        for part in parts {
            self.identifier(part);
        }
        self.put(&[parts.len() as i32], op::MAKEVEC);
    }
}
