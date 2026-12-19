//! Writing Interpress masters in the Xerox encoding: the banner pages and
//! test patterns the Print Service makes, and the tests' masters.

use super::seq;

/// A master's tokens, written as the Xerox encoding writes them.
#[derive(Default)]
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
    pub fn string(self, s: &str) -> Self {
        // A short sequence holds at most 255 bytes.
        let b: Vec<u8> = s.bytes().take(255).collect();
        self.seq(seq::STRING, &b)
    }
}

