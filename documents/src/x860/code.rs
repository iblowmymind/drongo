//! The bytes of a document's text: ASCII, and codes from 80 up.
use super::format::Format;

/// What a character is marked with, from one code to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    Overstruck,
    Bold,
    Underlined,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    /// A line the 860 ended to fit the margins.
    Soft,
    /// RETURN.
    Hard,
    Page,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Code {
    Character(u8),
    /// A character typed with CODE: a full column wide.
    Coded(u8),
    Space,
    /// A space that no line ends at and that keeps its width.
    CodedSpace,
    /// Prints only at the end of a line.
    SoftHyphen,
    Begin(Mark),
    Stop(Mark),
    PageNumber,
    /// The column of numbers is ruled off here.
    ColumnRule,
    /// Each column's text goes to its middle, from here to the line's end.
    CenterColumns,
    CenterBetweenMargins,
    FlushRight,
    /// To the next stop.
    Tab,
    /// To the next stop, on a paragraph's first line.
    Indent,
    /// The paper moves by this many 1/48 inch.
    Index(i32),
    /// Back by 1/120 inch.
    Nudge,
    /// Back by a column.
    Back,
    End(End),
    Format(Box<Format>),
}

/// The codes in a document's bytes. One the printer does nothing for, or
/// that is not known, is left out.
pub(super) struct Codes<'a> {
    bytes: &'a [u8],
}

impl<'a> Codes<'a> {
    pub(super) fn new(bytes: &'a [u8]) -> Codes<'a> {
        Codes { bytes }
    }
}

impl Iterator for Codes<'_> {
    type Item = Code;

    fn next(&mut self) -> Option<Code> {
        loop {
            let (&byte, rest) = self.bytes.split_first()?;
            let whole = self.bytes;
            self.bytes = rest;
            // Codes that stand between two of the same byte.
            if let (0x8F | 0x91, [what, last, after @ ..]) = (byte, rest) {
                if *last == byte {
                    self.bytes = after;
                    match (byte, what) {
                        (0x91, b'"') => return Some(Code::CenterColumns),
                        (0x91, b'#') => return Some(Code::CenterBetweenMargins),
                        (0x91, b'%') => return Some(Code::FlushRight),
                        _ => continue,
                    }
                }
            }
            if byte == 0x90 {
                // One that is damaged is passed over byte by byte.
                let Some((format, length)) = Format::open(whole) else { continue };
                self.bytes = &whole[length..];
                return Some(Code::Format(Box::new(format)));
            }
            return Some(match byte {
                b' ' => Code::Space,
                0x21..=0x7E => Code::Character(byte),
                0x80 => Code::Begin(Mark::Overstruck),
                0x81 => Code::Stop(Mark::Overstruck),
                0x82 => Code::Begin(Mark::Bold),
                0x83 => Code::Stop(Mark::Bold),
                0x84 => Code::Begin(Mark::Underlined),
                0x85 => Code::Stop(Mark::Underlined),
                0x88 => Code::PageNumber,
                0x89 => Code::ColumnRule,
                0x94 | 0x95 => Code::End(End::Page),
                0x96 => Code::End(End::Soft),
                0x97 => Code::End(End::Hard),
                0x99 => Code::Tab,
                0x9A => Code::Indent,
                0x9C => Code::Index(2),
                0x9D => Code::Index(-2),
                0x9E => Code::Nudge,
                0x9F => Code::Back,
                0xA0 | 0xAA | 0xB9 | 0xBA => Code::CodedSpace,
                0xA1 => Code::SoftHyphen,
                // The 860 shows nothing for the ones after these.
                0xA2..=0xE5 => Code::Coded(byte & 0x7F),
                _ => continue,
            });
        }
    }
}
