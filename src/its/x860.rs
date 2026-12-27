//! Xerox 860 documents to and from text (ITS 10.0 `ITSAscii860Impl`): a
//! document is its paragraphs, each after a frame of formatting codes and
//! ended by two paragraph marks.

/// The 860 character for each of the text's; 160 for one it lacks.
const TO_860: [u8; 256] = [
    0, 160, 160, 160, 160, 160, 160, 160, 159, 153, 155, 160, 160, 151, 160, 160,
    160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160,
    32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47,
    48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
    64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79,
    80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95,
    39, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111,
    112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 160,
    160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160,
    160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160,
    160, 222, 96, 219, 36, 220, 160, 167, 221, 160, 160, 160, 160, 160, 160, 160,
    164, 171, 162, 163, 160, 165, 166, 178, 176, 160, 160, 160, 187, 189, 191, 223,
    160, 236, 235, 237, 234, 160, 160, 160, 233, 160, 160, 238, 239, 160, 160, 160,
    160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160,
    160, 208, 160, 227, 160, 160, 160, 160, 160, 210, 160, 226, 160, 160, 160, 215,
    160, 209, 160, 160, 160, 212, 214, 160, 160, 211, 213, 224, 160, 160, 160, 160,
];

/// The text character for each of an 860's.
const FROM_860: [u8; 256] = [
    0, 160, 160, 160, 160, 160, 160, 160, 160, 9, 160, 160, 160, 13, 160, 160,
    160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160,
    32, 33, 34, 35, 164, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47,
    48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
    64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79,
    80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95,
    162, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111,
    112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 160,
    160, 160, 160, 160, 160, 160, 160, 160, 35, 160, 160, 160, 160, 160, 160, 160,
    160, 160, 160, 160, 160, 160, 13, 13, 13, 9, 9, 10, 160, 160, 8, 8,
    32, 45, 178, 179, 176, 181, 182, 167, 40, 41, 32, 177, 44, 45, 46, 46,
    184, 160, 183, 160, 160, 160, 35, 160, 160, 193, 195, 188, 160, 189, 160, 190,
    43, 45, 124, 43, 45, 124, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160,
    225, 241, 233, 249, 245, 250, 246, 239, 160, 160, 160, 163, 165, 168, 161, 191,
    251, 160, 235, 227, 160, 160, 194, 193, 195, 200, 196, 194, 193, 195, 203, 204,
    160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160, 160,
];

/// A paragraph mark and a carriage return.
const MARK: u8 = 150;

/// The characters a frame of codes begins with, and ends with again.
const FRAMES: std::ops::RangeInclusive<u8> = 141..=145;

/// A format frame, the same one before every paragraph: pages, margins,
/// spacing and tabs, numbers in six-bit characters from 64.
const FORMAT: [u8; 47] = {
    const fn n(v: u16) -> [u8; 2] {
        [((v & 0xfff) / 64 + 64) as u8, ((v & 63) + 64) as u8]
    }
    let (w12, w84, w11, w48, w528) = (n(12), n(84), n(11), n(48), n(528));
    [
        144, 48, 96, 64, 253, 49, w12[0], w12[1], w84[0], w84[1], 253, 50, 64, 253, 51, 72, 253, 52, 88, 76, w11[0], w11[1], 64, 64, 64, 253, 56, w48[0], w48[1], w48[0],
        w48[1], w528[0], w528[1], 64, 64, 64, 64, 253, 57, 64, 64, 64, 64, 251, 252, 251, 252,
    ]
};

/// Text as an 860 document: a blank line ends a paragraph.
pub fn from_text(text: &str) -> Vec<u8> {
    let text: Vec<u8> = text.chars().map(|c| if c == '\n' { b'\r' } else { u8::try_from(c).unwrap_or(b'?') }).collect();
    let mut out = Vec::with_capacity(text.len() + 64);
    let mut at = 0;
    loop {
        out.extend_from_slice(&FORMAT);
        out.extend([253, 144]);
        let end = text[at..].windows(2).position(|w| w == b"\r\r").map_or(text.len(), |n| at + n);
        paragraph(&text[at..end], &mut out);
        out.extend([MARK, MARK]);
        if end == text.len() {
            return out;
        }
        at = end + 2;
    }
}

fn paragraph(t: &[u8], out: &mut Vec<u8>) {
    let mut at = 0;
    while at < t.len() {
        let next = t.get(at + 1).copied().unwrap_or(0);
        // An accent is another character over a capital; a ring is over an
        // A only, and one character with it.
        let over = |capital, small| if next.is_ascii_uppercase() { capital } else { small };
        out.push(match t[at] {
            0xc1 => over(231, 236),
            0xc2 => over(230, 235),
            0xc3 => over(232, 237),
            0xca => {
                at += 1;
                if next == b'A' {
                    228
                } else {
                    229
                }
            }
            c => TO_860[usize::from(c)],
        });
        at += 1;
    }
}

/// An 860 document's text, None where it is no such document: one begins
/// with a frame.
pub fn to_text(data: &[u8]) -> Option<String> {
    if !data.first().is_some_and(|b| FRAMES.contains(b)) {
        return None;
    }
    let mut out = String::new();
    let mut frame = None;
    for &b in data {
        match (frame, b) {
            (Some(f), _) => {
                if b == f {
                    frame = None;
                }
            }
            (None, b) if FRAMES.contains(&b) => frame = Some(b),
            (None, 0 | 128..=133 | 137 | 138) => {}
            (None, 228) => out.push_str("\u{ca}A"),
            (None, 229) => out.push_str("\u{ca}a"),
            (None, b) => out.push(match FROM_860[usize::from(b)] {
                b'\r' => '\n',
                c => char::from(c),
            }),
        }
    }
    // The marks that end the last paragraph are no text of it.
    if frame.is_none() && data.ends_with(&[MARK, MARK]) {
        out.truncate(out.len() - 2);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_comes_back_from_an_860_document() {
        for t in ["", "One line", "Two\nlines\n\nand a paragraph", "1/2 & (three) \u{c2}e \u{ca}A"] {
            assert_eq!(to_text(&from_text(t)).as_deref(), Some(t));
        }
    }

    #[test]
    fn an_860_document_made_here_is_one_the_viewer_opens() {
        let d = from_text("Dear Ann,\n\nThe fence is painted.");
        assert!(xerox_documents::x860::Document::is_one(&d));
        let d = xerox_documents::x860::Document::open(&d).unwrap();
        let text = d.text(0).unwrap();
        assert!(format!("{text:?}").contains("fence"), "{text:?}");
    }

    #[test]
    fn what_begins_with_no_frame_is_no_860_document() {
        assert_eq!(to_text(b"plain text"), None);
        assert_eq!(to_text(b""), None);
    }
}
