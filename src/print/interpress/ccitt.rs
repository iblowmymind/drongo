//! CCITT Recommendation T.6 (Group 4 facsimile): the coding inside a
//! `[Xerox, CCITT-4]` pixel vector, each line told by how it differs from
//! the one above it.
//!
//! The vector's first word is a line's length in pixels, its second how the
//! bits lie in the bytes that follow, as Cedar's IPCCITTG4Stub reads it:
//! the most significant first, or, when the word is 0, the least.

use super::{Error, Result, MAX_VECTOR};

/// How the color changes come from the line above to this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// The change above ends unanswered: the color runs on under it.
    Pass,
    /// Two runs, by their lengths.
    Horizontal,
    /// A change this far right of the one above.
    Vertical(i32),
    /// Pixels as they are, from here (T.6's extension).
    Uncompressed,
}

/// (length in bits, code, what it stands for)
type Code<T> = (u8, u16, T);

const MODES: [Code<Mode>; 10] = [
    (1, 0b1, Mode::Vertical(0)),
    (3, 0b011, Mode::Vertical(1)),
    (3, 0b010, Mode::Vertical(-1)),
    (3, 0b001, Mode::Horizontal),
    (4, 0b0001, Mode::Pass),
    (6, 0b00_0011, Mode::Vertical(2)),
    (6, 0b00_0010, Mode::Vertical(-2)),
    (7, 0b000_0011, Mode::Vertical(3)),
    (7, 0b000_0010, Mode::Vertical(-3)),
    (10, 0b00_0000_1111, Mode::Uncompressed),
];

/// Runs of white: the 64 terminating codes, then the make-up codes from 64.
const WHITE: [(u8, u16); 91] = [
    (8, 0x35), (6, 0x07), (4, 0x07), (4, 0x08), (4, 0x0b), (4, 0x0c), (4, 0x0e), (4, 0x0f), (5, 0x13), (5, 0x14), (5, 0x07), (5, 0x08), (6, 0x08), (6, 0x03), (6, 0x34), (6, 0x35),
    (6, 0x2a), (6, 0x2b), (7, 0x27), (7, 0x0c), (7, 0x08), (7, 0x17), (7, 0x03), (7, 0x04), (7, 0x28), (7, 0x2b), (7, 0x13), (7, 0x24), (7, 0x18), (8, 0x02), (8, 0x03), (8, 0x1a),
    (8, 0x1b), (8, 0x12), (8, 0x13), (8, 0x14), (8, 0x15), (8, 0x16), (8, 0x17), (8, 0x28), (8, 0x29), (8, 0x2a), (8, 0x2b), (8, 0x2c), (8, 0x2d), (8, 0x04), (8, 0x05), (8, 0x0a),
    (8, 0x0b), (8, 0x52), (8, 0x53), (8, 0x54), (8, 0x55), (8, 0x24), (8, 0x25), (8, 0x58), (8, 0x59), (8, 0x5a), (8, 0x5b), (8, 0x4a), (8, 0x4b), (8, 0x32), (8, 0x33), (8, 0x34),
    (5, 0x1b), (5, 0x12), (6, 0x17), (7, 0x37), (8, 0x36), (8, 0x37), (8, 0x64), (8, 0x65), (8, 0x68), (8, 0x67), (9, 0xcc), (9, 0xcd), (9, 0xd2), (9, 0xd3), (9, 0xd4), (9, 0xd5),
    (9, 0xd6), (9, 0xd7), (9, 0xd8), (9, 0xd9), (9, 0xda), (9, 0xdb), (9, 0x98), (9, 0x99), (9, 0x9a), (6, 0x18), (9, 0x9b),
];

/// Runs of black, the same way.
const BLACK: [(u8, u16); 91] = [
    (10, 0x37), (3, 0x02), (2, 0x03), (2, 0x02), (3, 0x03), (4, 0x03), (4, 0x02), (5, 0x03), (6, 0x05), (6, 0x04), (7, 0x04), (7, 0x05), (7, 0x07), (8, 0x04), (8, 0x07), (9, 0x18),
    (10, 0x17), (10, 0x18), (10, 0x08), (11, 0x67), (11, 0x68), (11, 0x6c), (11, 0x37), (11, 0x28), (11, 0x17), (11, 0x18), (12, 0xca), (12, 0xcb), (12, 0xcc), (12, 0xcd), (12, 0x68), (12, 0x69),
    (12, 0x6a), (12, 0x6b), (12, 0xd2), (12, 0xd3), (12, 0xd4), (12, 0xd5), (12, 0xd6), (12, 0xd7), (12, 0x6c), (12, 0x6d), (12, 0xda), (12, 0xdb), (12, 0x54), (12, 0x55), (12, 0x56), (12, 0x57),
    (12, 0x64), (12, 0x65), (12, 0x52), (12, 0x53), (12, 0x24), (12, 0x37), (12, 0x38), (12, 0x27), (12, 0x28), (12, 0x58), (12, 0x59), (12, 0x2b), (12, 0x2c), (12, 0x5a), (12, 0x66), (12, 0x67),
    (10, 0x0f), (12, 0xc8), (12, 0xc9), (12, 0x5b), (12, 0x33), (12, 0x34), (12, 0x35), (13, 0x6c), (13, 0x6d), (13, 0x4a), (13, 0x4b), (13, 0x4c), (13, 0x4d), (13, 0x72), (13, 0x73), (13, 0x74),
    (13, 0x75), (13, 0x76), (13, 0x77), (13, 0x52), (13, 0x53), (13, 0x54), (13, 0x55), (13, 0x5a), (13, 0x5b), (13, 0x64), (13, 0x65),
];

/// The make-up codes of 1792 to 2560 pixels, the same for both colors.
const LONG: [(u8, u16); 13] = [(11, 0x08), (11, 0x0c), (11, 0x0d), (12, 0x12), (12, 0x13), (12, 0x14), (12, 0x15), (12, 0x16), (12, 0x17), (12, 0x1c), (12, 0x1d), (12, 0x1e), (12, 0x1f)];

/// What ends the image: an end-of-line code, sent twice.
const END_OF_LINE: (u8, u16) = (12, 1);
/// The most pixels an uncompressed code holds.
const LITERAL: usize = 5;

struct Bits<'a> {
    words: &'a [u16],
    at: usize,
    most_significant_first: bool,
}

impl Bits<'_> {
    /// The next `n` bits, at most 13, zeros past the end.
    fn peek(&self, n: u8) -> u16 {
        (0..usize::from(n)).fold(0, |v, i| {
            let at = self.at + i;
            let bit = self.words.get(at / 16).map_or(0, |w| {
                let within = if self.most_significant_first { 15 - at % 16 } else { (at % 16) ^ 8 };
                w >> within & 1
            });
            v << 1 | bit
        })
    }

    fn at_end(&self) -> bool {
        self.at >= self.words.len() * 16
    }

    /// Whether `code` comes next; it is taken if it does.
    fn takes(&mut self, (length, code): (u8, u16)) -> bool {
        let found = self.peek(length) == code && !self.at_end();
        self.at += if found { usize::from(length) } else { 0 };
        found
    }

    fn mode(&mut self) -> Option<Mode> {
        MODES.iter().find(|(length, code, _)| self.takes((*length, *code))).map(|(_, _, mode)| *mode)
    }

    /// A run's length: make-up codes, then a terminating one.
    fn run(&mut self, black: bool) -> Option<usize> {
        let codes = if black { &BLACK } else { &WHITE };
        let mut length = 0;
        loop {
            if let Some(i) = codes.iter().position(|c| self.takes(*c)) {
                if i < 64 {
                    return Some(length + i);
                }
                length += (i - 63) * 64;
            } else {
                length += 1792 + 64 * LONG.iter().position(|c| self.takes(*c))?;
            }
            if length > MAX_VECTOR {
                return None;
            }
        }
    }
}

/// The samples of a CCITT-4 pixel vector, 1 for black.  What follows a code
/// that stands for nothing is lost: the lines before it are the image.
pub fn expand(words: &[u16]) -> Result<Vec<u16>> {
    let [length, order, data @ ..] = words else { return Err(Error::Master(super::Code::Value, "a CCITT-4 pixel vector without its line length".into())) };
    let width = usize::from(*length);
    if width == 0 {
        return Err(Error::Master(super::Code::Value, "a CCITT-4 pixel vector with empty lines".into()));
    }
    let mut bits = Bits { words: data, at: 0, most_significant_first: *order != 0 };
    let mut out: Vec<u16> = Vec::new();
    let mut above = vec![0u16; width];
    while !bits.at_end() && bits.peek(END_OF_LINE.0) != END_OF_LINE.1 {
        if out.len() + width > MAX_VECTOR {
            return Err(Error::Limit("pixel vector"));
        }
        let Some(line) = line(&mut bits, &above) else { break };
        out.extend_from_slice(&line);
        above = line;
    }
    Ok(out)
}

/// The line above, and the changes last found on it: they are asked for from
/// left to right, so a line is gone over once for each color.
struct Above<'a> {
    line: &'a [u16],
    found: [Option<usize>; 2],
}

impl Above<'_> {
    /// The first change right of `from`, or of the line's beginning, to a
    /// color other than `color`, or the line's end.
    fn change(&mut self, from: Option<usize>, color: u16) -> usize {
        let line = self.line;
        let found = &mut self.found[usize::from(color)];
        match *found {
            Some(x) if from.is_none_or(|from| x > from) => x,
            _ => {
                let start = from.map_or(0, |x| x + 1);
                let x = (start..line.len()).find(|&x| line[x] != color && (if x == 0 { 0 } else { line[x - 1] }) == color).unwrap_or(line.len());
                *found = Some(x);
                x
            }
        }
    }
}

/// One line, told by the one above it.
fn line(bits: &mut Bits, above: &[u16]) -> Option<Vec<u16>> {
    let width = above.len();
    let mut above = Above { line: above, found: [None; 2] };
    let mut line = Vec::with_capacity(width);
    let mut color = 0u16;
    while line.len() < width {
        // Where the last change was: before the line, at its beginning.
        let last = (!line.is_empty()).then_some(line.len());
        let first = above.change(last, color);
        match bits.mode()? {
            Mode::Pass => line.resize(above.change(Some(first), 1 - color), color),
            Mode::Horizontal => {
                for color in [color, 1 - color] {
                    let run = bits.run(color == 1)?;
                    line.resize((line.len() + run).min(width), color);
                }
            }
            Mode::Vertical(by) => {
                let to = first.checked_add_signed(by as isize).filter(|&x| x >= line.len())?;
                line.resize(to.min(width), color);
                color = 1 - color;
            }
            Mode::Uncompressed => color = uncompressed(bits, &mut line, width)?,
        }
    }
    Some(line)
}

/// Pixels as they are, up to the code that leaves this mode: the color of
/// the run after them.
fn uncompressed(bits: &mut Bits, line: &mut Vec<u16>, width: usize) -> Option<u16> {
    loop {
        // Up to five whites, then a black; six zeros or more leave the mode,
        // with the whites past the sixth and the next color after them.
        let zeros = (0..=LITERAL + 5).find(|&i| bits.peek(i as u8 + 1) & 1 == 1)?;
        bits.at += zeros + 1;
        let whites = if zeros <= LITERAL { zeros } else { zeros - LITERAL - 1 };
        line.resize((line.len() + whites).min(width), 0);
        if zeros > LITERAL {
            let color = bits.peek(1);
            bits.at += 1;
            return Some(color);
        }
        // Five whites stand alone.
        if zeros < LITERAL && line.len() < width {
            line.push(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of a pixel vector: its line length, its bit order and codes.
    fn vector(width: u16, most_significant_first: bool, codes: &str) -> Vec<u16> {
        let bits: Vec<u16> = codes.bytes().filter(|b| *b != b' ').map(|b| u16::from(b - b'0')).collect();
        let words = bits.chunks(16).map(|c| (0..16).fold(0, |w, i| w << 1 | c.get(i).unwrap_or(&0)));
        let words = words.map(|w| if most_significant_first { w } else { w.reverse_bits().swap_bytes() });
        [width, u16::from(most_significant_first)].into_iter().chain(words).collect()
    }

    fn lines(words: &[u16]) -> Vec<String> {
        let width = usize::from(words[0]);
        expand(words).unwrap().chunks(width).map(|l| l.iter().map(|s| char::from(b'0' + *s as u8)).collect()).collect()
    }

    const END: &str = "000000000001 000000000001";

    /// Every way a line can follow from the one above it, in both bit orders.
    #[test]
    fn a_ccitt_4_image_expands_each_way_a_line_can_be_coded() {
        let codes = [
            // Three white, two black, then white to the end.
            "001 1000 11 1",
            // The same, its changes one left and one right.
            "010 011 1",
            // The black run passed over: a white line.
            "0001 1",
            // Black from the first pixel, up to the last.
            "001 00110101 000101 1",
            END,
        ]
        .concat();
        for order in [true, false] {
            assert_eq!(lines(&vector(9, order, &codes)), ["000110000", "001111000", "000000000", "111111110"]);
        }
    }

    #[test]
    fn a_run_longer_than_63_pixels_is_made_up_of_two_codes() {
        // White 1792 + 64 + 1, black 64 + 2.
        let codes = ["001 00000001000 11011 000111 0000001111 11 1", END].concat();
        let line = lines(&vector(2000, true, &codes)).remove(0);
        assert_eq!((line.find('1'), line.matches('1').count()), (Some(1857), 66));
    }

    #[test]
    fn pixels_sent_as_they_are_are_taken_as_they_are() {
        // 01, 1, 00000, 001, then out with one white and black to follow.
        let codes = ["0000001111 01 1 000001 001 00000001 1 1", END].concat();
        assert_eq!(lines(&vector(14, true, &codes)), ["01100000001011"]);
    }

    #[test]
    fn a_damaged_image_keeps_the_lines_before_the_damage_and_never_panics() {
        assert_eq!(lines(&vector(4, true, "1 0000000011")), ["0000"]);
        assert!(expand(&[9]).is_err() && expand(&[0, 1, 5]).is_err());
        let mut seed = 7u32;
        for width in [1, 2, 7, 64, 3000] {
            for _ in 0..200 {
                let mut words = vec![width, 1];
                words.extend((0..40).map(|_| {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    (seed >> 16) as u16
                }));
                assert_eq!(expand(&words).unwrap().len() % usize::from(width), 0);
            }
        }
    }
}
