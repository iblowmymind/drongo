//! Compressed pixel vectors: the decompression operators of §2.5.3 and the
//! sequence tokens that stand for them.

use super::{ccitt, vector, Code, Error, Result, Value, MAX_VECTOR};

/// Name [Xerox, …] FINDDECOMPRESSOR gives an operator for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decompressor {
    /// Samples packed into words, lines ending on 32 bits.
    Packed,
    /// The Xerox integration standard's compression of scanned images, as
    /// PARC's XeroxDecompressImpl and GlobalView's IPXeroxCompressedImpl
    /// read it.
    Compressed,
    /// CCITT Group 4 facsimile.
    Ccitt4,
}

/// Why `[Xerox, adaptive]` finds nothing.
pub const ADAPTIVE: &str = "a pixel vector in Xerox's adaptive compression, which the printer cannot expand";

impl Decompressor {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "xerox/packed" => Some(Decompressor::Packed),
            "xerox/compressed" => Some(Decompressor::Compressed),
            "xerox/ccitt-4" => Some(Decompressor::Ccitt4),
            _ => None,
        }
    }

    pub fn apply(self, words: &[Value]) -> Result<Value> {
        let words: Vec<u16> = words.iter().map(|x| if let Value::Num(n) = x { *n as u16 } else { 0 }).collect();
        let samples = match self {
            Decompressor::Packed => packed(&words)?,
            Decompressor::Compressed => compressed(&words)?,
            Decompressor::Ccitt4 => ccitt::expand(&words)?,
        };
        Ok(vector(samples.into_iter().map(|s| Value::Num(f64::from(s))).collect()))
    }
}

/// A packed vector of 8 bit samples with every two neighbours in a line
/// exchanged; `None` for any other.  Lines are padded to 32 bits, so the
/// last sample of an odd line changes places with the padding.
pub fn neighbours_exchanged(words: &[Value]) -> Option<Vec<Value>> {
    let [Value::Num(bits), _, ..] = words else { return None };
    (*bits == 8.0).then(|| words.iter().enumerate().map(|(i, w)| if let (2.., Value::Num(n)) = (i, w) { Value::Num(f64::from((*n as u16).swap_bytes())) } else { w.clone() }).collect())
}

fn wrong<T>(what: &str) -> Result<T> {
    Err(Error::Master(Code::Value, what.into()))
}

fn packed(words: &[u16]) -> Result<Vec<u16>> {
    let (bits, per_line, data) = match words {
        [b, n, data @ ..] if matches!(b, 1 | 2 | 4 | 8 | 16) && *n > 0 => (usize::from(*b), usize::from(*n), data),
        _ => return wrong("a packed pixel vector without its bits per sample and line length"),
    };
    let line_words = (per_line * bits).div_ceil(32) * 2;
    let lines = data.len() / line_words;
    if lines * per_line > MAX_VECTOR {
        return Err(Error::Limit("pixel vector"));
    }
    let mut out = Vec::with_capacity(lines * per_line);
    for line in data.chunks_exact(line_words) {
        for bit in (0..per_line).map(|i| i * bits) {
            let shift = 16 - bits - bit % 16;
            out.push((line[bit / 16] >> shift) & ((1u32 << bits) - 1) as u16);
        }
    }
    Ok(out)
}

/// How a scan line is coded: what the runs decoded into it stand for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Line {
    /// The bits themselves, with no runs.
    Raw,
    /// The change from the line before.
    FromLast,
    /// The bits.
    Encoded,
    /// The change from the bits one halftone cell to the left.
    Halftone,
}

const START_OF_IMAGE: u8 = 0x70;
const END_OF_IMAGE: u8 = 0x71;

struct Nibbles<'a> {
    words: &'a [u16],
    at: usize,
}

impl Nibbles<'_> {
    fn next(&mut self) -> Result<u8> {
        let Some(w) = self.words.get(self.at / 4) else { return wrong("a compressed pixel vector without its end") };
        let n = (w >> (12 - 4 * (self.at % 4))) & 15;
        self.at += 1;
        Ok(n as u8)
    }

    fn byte(&mut self) -> Result<u8> {
        Ok(self.next()? << 4 | self.next()?)
    }
}

/// The coding of the next line, or `None` at the end of the image.
fn line_coding(code: u8) -> Result<Option<Line>> {
    Ok(Some(match code {
        0 => Line::Raw,
        1 => Line::FromLast,
        2 => Line::Encoded,
        3 => Line::Halftone,
        END_OF_IMAGE => return Ok(None),
        _ => return wrong("a compressed pixel vector with an unknown line coding"),
    }))
}

fn compressed(words: &[u16]) -> Result<Vec<u16>> {
    let (cell, length, data) = match words {
        // The first word says whether a line that stands by itself comes at
        // least every sixteen.  A cell out of range is brought into it, as
        // GVWin's interpreter does.
        [_, cell, length, data @ ..] if *length > 0 && length % 8 == 0 => (usize::from(*cell).clamp(5, 8), usize::from(*length), data),
        _ => return wrong("a compressed pixel vector without its header"),
    };
    let mut code = Nibbles { words: data, at: 0 };
    if code.byte()? != START_OF_IMAGE {
        return wrong("a compressed pixel vector without its start");
    }
    let mut coding = line_coding(code.byte()?)?;
    let mut out: Vec<u16> = Vec::new();
    while let Some(how) = coding {
        let start = out.len();
        if start + length > MAX_VECTOR {
            return Err(Error::Limit("pixel vector"));
        }
        coding = if how == Line::Raw {
            for _ in 0..length / 4 {
                let n = code.next()?;
                push(&mut out, n);
            }
            line_coding(code.byte()?)?
        } else {
            runs(&mut code, &mut out, start + length)?
        };
        match how {
            Line::Raw | Line::Encoded => {}
            // Before the first line is a blank one.
            Line::FromLast if start == 0 => {}
            Line::FromLast => (start..start + length).for_each(|i| out[i] ^= out[i - length]),
            Line::Halftone => (start + cell..start + length).for_each(|i| out[i] ^= out[i - cell]),
        }
    }
    Ok(out)
}

fn push(out: &mut Vec<u16>, nibble: u8) {
    out.extend((0..4).rev().map(|b| u16::from(nibble >> b & 1)));
}

/// A line's runs, up to the code that ends it: how the next line is coded.
fn runs(code: &mut Nibbles, out: &mut Vec<u16>, end: usize) -> Result<Option<Line>> {
    loop {
        // (nibbles of zero, the nibble after them)
        let (zeros, nibble) = match code.next()? {
            c @ 8..=11 => (0, 8 >> (c % 4)),
            high => match high << 4 | code.next()? {
                c @ (0..=3 | END_OF_IMAGE) => {
                    out.resize(end, 0);
                    return line_coding(c);
                }
                START_OF_IMAGE => return wrong("a compressed pixel vector that starts twice"),
                c @ 0x04..=0x67 => (usize::from(c / 4), 8 >> (c % 4)),
                c @ 0x68..=0x7f => (usize::from(c % 2), if c < 0x6a { 3 } else { c / 2 % 16 }),
                c => match (usize::from(c & 0x3f), code.next()?) {
                    (0, 0) => (0, 0),
                    (n, 0) => (64 * n - 1, 0),
                    (n, nibble) => (n, nibble),
                },
            },
        };
        if out.len() + 4 * (zeros + 1) > end {
            return wrong("a compressed line longer than the image is wide");
        }
        out.resize(out.len() + 4 * zeros, 0);
        push(out, nibble);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples(code: &str) -> Result<Vec<String>> {
        let code: String = code.split_whitespace().collect();
        let nibbles: Vec<u16> = code.chars().map(|c| c.to_digit(16).unwrap() as u16).collect();
        let words: Vec<u16> = nibbles.chunks(4).map(|c| (0..4).fold(0, |w, i| w << 4 | c.get(i).unwrap_or(&0))).collect();
        let line = usize::from(words[2]);
        Ok(compressed(&words)?.chunks(line).map(|l| l.iter().map(|s| char::from(b'0' + *s as u8)).collect()).collect())
    }

    #[test]
    fn a_compressed_image_expands_each_way_a_line_can_be_coded() {
        // Cells of 8 bits, lines of 16. Raw a5a5; the same with its last bit
        // changed; runs: one zero nibble then 1, then 8; a halftone of f0.
        let image = "0000 0008 0010 70 00 a5a5 01 c31 02 07 8 03 c0f 71";
        assert_eq!(samples(image).unwrap(), ["1010010110100101", "1010010110100100", "0000000110000000", "1111000011110000"]);
    }

    #[test]
    fn a_compressed_image_may_begin_with_a_change_and_have_an_unusual_header() {
        // Changed from a blank line, then seventeen times from the last.
        let image = format!("0001 0004 0010 70 01 88 {} 71", "01 c0f".repeat(17));
        let lines = samples(&image).unwrap();
        assert_eq!((lines.len(), lines[0].as_str(), lines[1].as_str()), (18, "1000100000000000", "0111100000000000"));
    }

    #[test]
    fn a_damaged_compressed_image_is_refused() {
        for (image, why) in [
            ("0000 0008 0010 70 02 c5 1 71", "a compressed line longer than the image is wide"),
            ("0000 0008 0010 70 02", "a compressed pixel vector without its end"),
            ("0000 0008 0010 71", "a compressed pixel vector without its start"),
            ("0000 0008 0011 70 71", "a compressed pixel vector without its header"),
        ] {
            assert!(matches!(samples(image), Err(Error::Master(_, e)) if e == why), "{image}: {why}");
        }
    }
}
