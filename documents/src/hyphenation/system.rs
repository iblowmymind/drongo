//! What the hyphenation programs call in the rest of GlobalView.
use super::processor::Processor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Call {
    Allocate,
    Free,
    CreateHeap,
    MakeAtom,
    /// Calls a procedure later, when the user has logged on.
    Await,
    /// Gives the procedures that divide words of a language.
    Register,
    /// A copy of what reads a text, which stays where it is.
    Copy,
    NextCharacter,
    AppendCharacter,
    /// The character of a text by its number.
    Character,
    LowerCase,
    /// The memory for the arrays of a module written in C.
    Arrays,
    /// The next of these arrays.
    NextArray,
}

/// The texts of a run: what is read, and what was written.
#[derive(Default)]
pub(super) struct Texts {
    pub read: Vec<u16>,
    pub written: Vec<u16>,
    /// What was registered: a language and five procedures with their data.
    pub registered: Option<[u32; 7]>,
}

/// After the last character.
const END: u16 = u16::MAX;
/// What reads a text takes as many words; the first counts its characters.
const READER: usize = 5;

impl Call {
    const ALL: [Call; 13] = [
        Call::Allocate, Call::Free, Call::CreateHeap, Call::MakeAtom, Call::Await, Call::Register, Call::Copy, Call::NextCharacter,
        Call::AppendCharacter, Call::Character, Call::LowerCase, Call::Arrays, Call::NextArray,
    ];

    pub fn numbered(number: u16) -> Option<Call> {
        Call::ALL.get(usize::from(number)).copied()
    }

    /// The call by its interface and its number there.
    pub fn named(interface: &[u8], item: u16) -> Option<Call> {
        Some(match (interface, item) {
            (b"Heap", 3) => Call::CreateHeap,
            (b"Atom", 2) => Call::MakeAtom,
            (b"Event", 3) => Call::Await,
            (b"HyphenationCommonDefs", 0) => Call::Register,
            (b"XString", 6) => Call::Copy,
            (b"XString", 10) => Call::NextCharacter,
            (b"XString", 12) => Call::Character,
            (b"XString", 28) => Call::AppendCharacter,
            (b"XChar", 6) => Call::LowerCase,
            (b"CBasics", 2) => Call::Arrays,
            (b"CBasics", 3) => Call::NextArray,
            _ => return None,
        })
    }

    /// Does the call: the stack has its arguments and then its results.
    pub fn run(self, processor: &mut Processor, texts: &mut Texts) -> Option<()> {
        let passed = processor.passed();
        let word = |at: usize| passed.get(at).copied();
        let long = |at: usize| Some(u32::from(word(at + 1)?) << 16 | u32::from(word(at)?));
        match self {
            Call::Allocate => {
                let at = processor.reserve(word(2)?.into())?;
                processor.push_long(at as u32)
            }
            Call::Free => Some(()),
            // A heap is a pointer to a pointer to its two procedures.
            Call::CreateHeap => {
                let at = processor.reserve(8)? as u32;
                processor.write_long(at, at + 2)?;
                processor.write_long(at + 2, Processor::address_of(Call::Allocate))?;
                processor.write_long(at + 4, Processor::address_of(Call::Free))?;
                processor.push_long(at)
            }
            Call::MakeAtom => processor.push(1),
            Call::Await => processor.push_long(0),
            Call::Register => {
                let at = u32::from(word(0)?);
                let mut registered = [u32::from(processor.read(at)?), 0, 0, 0, 0, 0, 0];
                for (i, item) in (0..).zip(&mut registered[1..]) {
                    *item = processor.read_long(at + 1 + 2 * i)?;
                }
                texts.registered = Some(registered);
                Some(())
            }
            Call::Copy => (0..READER as u32).try_for_each(|i| {
                let word = processor.read(long(0)?.checked_add(i)?)?;
                processor.push(word)
            }),
            Call::NextCharacter => {
                let at = long(0)?;
                let count = processor.read(at)?;
                processor.write(at, count.saturating_add(1))?;
                processor.push(texts.read.get(usize::from(count)).copied().unwrap_or(END))
            }
            Call::AppendCharacter => {
                texts.written.push(word(2)?);
                Some(())
            }
            Call::Character => processor.push(texts.read.get(usize::from(word(2)?)).copied().unwrap_or(END)),
            Call::LowerCase => processor.push(lower_case(word(0)?)),
            Call::Arrays => {
                let at = processor.reserve(4)? as u32;
                let arrays = processor.reserve(long(0)? as usize)?;
                processor.write_long(at + 2, arrays as u32)?;
                processor.push_long(at)
            }
            Call::NextArray => {
                let at = long(0)?.checked_add(2)?;
                let array = processor.read_long(at)?;
                processor.write_long(at, array.checked_add(long(2)?)?)?;
                processor.push_long(array)
            }
        }
    }
}

/// The small letter of a capital one.
fn lower_case(character: u16) -> u16 {
    match character {
        0x41..=0x5A => character + 0x20,
        0xE1 | 0xE2 | 0xE4 | 0xE6..=0xEA | 0xEC..=0xEE => character + 0x10,
        _ => character,
    }
}
