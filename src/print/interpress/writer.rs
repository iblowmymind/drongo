//! Writing Interpress masters in the Xerox encoding: the banner pages and
//! test patterns the Print Service makes, and the tests' masters.

use super::{accents, seq};
use crate::xns::xchar;

/// A master's tokens, written as the Xerox encoding writes them.
#[derive(Clone, Default)]
pub struct Master(pub Vec<u8>);

impl Master {
    pub fn new() -> Master {
        Master(b"Interpress/Xerox/3.0 ".to_vec())
    }
    pub fn n(mut self, v: i32) -> Self {
        let x = (v + 4000) as u16;
        self.0.extend([(x >> 8) as u8, x as u8]);
        self
    }
    /// A rational a/b.
    pub fn r(mut self, a: i32, b: i32) -> Self {
        self.0.extend([0xC0 | seq::RATIONAL, 8]);
        self.0.extend(a.to_be_bytes());
        self.0.extend(b.to_be_bytes());
        self
    }
    /// Any number, to nine figures.
    pub fn real(self, v: f64) -> Self {
        const MOST: f64 = 2e9;
        let v = v.clamp(-MOST, MOST);
        let mut of = 1;
        while of < 1_000_000_000 && (v * f64::from(of) * 10.0).abs() < MOST {
            of *= 10;
        }
        self.r((v * f64::from(of)).round() as i32, of)
    }
    pub fn op(mut self, o: u16) -> Self {
        if o < 32 {
            self.0.push(0x80 | o as u8);
        } else {
            self.0.extend([0xA0 | (o >> 8) as u8, o as u8]);
        }
        self
    }
    pub fn seq(mut self, kind: u8, d: &[u8]) -> Self {
        let d = &d[..d.len().min(255)];
        self.0.extend([0xC0 | kind, d.len() as u8]);
        self.0.extend(d);
        self
    }
    pub fn id(self, s: &str) -> Self {
        self.seq(seq::IDENTIFIER, s.as_bytes())
    }
    /// The file `name` of the printer's, in this place.
    pub fn insert(self, name: &str) -> Self {
        self.seq(seq::INSERT_FILE, name.as_bytes())
    }
    /// Character codes, each with its character set.
    pub fn codes(self, codes: &[u16]) -> Self {
        let b: Vec<u8> = [255, 255, 0].into_iter().chain(codes.iter().flat_map(|c| c.to_be_bytes())).collect();
        self.seq(seq::STRING, &b)
    }
    /// A string of Drongo's, one `char` for each of its bytes, cut off
    /// where a short sequence is full.
    pub fn string(self, s: &str) -> Self {
        if s.is_ascii() {
            return self.seq(seq::STRING, s.as_bytes());
        }
        let mut codes = accents::rendered(xchar::codes(s));
        codes.truncate(126);
        self.codes(&codes)
    }
}

