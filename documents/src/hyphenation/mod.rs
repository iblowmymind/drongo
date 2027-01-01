//! Where words of other languages than US English are divided. GlobalView has
//! no lexicons of them: each came with a program of its own, most of them
//! with a long table of rules. Those programs are run here as they are on the
//! disc, because only they know the rules.
mod processor;
mod program;
mod system;

use super::dictionary::{Language, Point};
use processor::Processor;
use program::Code;
use system::Texts;

pub(super) use program::length;

/// The words of a list of places: one that counts them, and four for each.
const PLACE: u32 = 4;
const PLACES: u32 = 31;

/// A program that divides words of a language.
pub struct Hyphenation {
    language: Language,
    code: Code,
    /// As it is when the program waits for a word.
    ready: Processor,
    /// Reads a word, and divides what was read.
    procedures: [u32; 2],
    data: u32,
    /// Memory for what reads a word, for what writes one and for the places.
    reader: u32,
    writer: u32,
    places: u32,
}

impl Hyphenation {
    pub fn open(bytes: &[u8]) -> Option<Hyphenation> {
        let (code, mut ready) = Code::open(bytes)?;
        let mut texts = Texts::default();
        for start in code.starts() {
            ready.run(&code, start, |processor, call| call.run(processor, &mut texts))?;
            ready.passed();
        }
        let [language, read, divide, .., data] = texts.registered?;
        let mut memory = |words: usize| ready.reserve(words).map(|at| at as u32);
        let (reader, writer, places) = (memory(8)?, memory(8)?, memory(128)?);
        Some(Hyphenation { language: Language::numbered(language.try_into().ok()?), code, ready, procedures: [read, divide], data, reader, writer, places })
    }

    pub fn language(&self) -> Language {
        self.language
    }

    /// Where a word can be divided.
    pub(super) fn points(&self, word: &[u16]) -> Option<Vec<Point>> {
        let mut processor = self.ready.clone();
        let mut texts = Texts { read: word.to_vec(), ..Texts::default() };
        let [read, divide] = self.procedures;
        for address in [self.reader, self.writer, self.places, self.data, 0] {
            processor.push_long(address)?;
        }
        processor.push(1)?;
        processor.run(&self.code, read, |processor, call| call.run(processor, &mut texts))?;
        // What it returns: the length, and if the word has hyphens of its own.
        processor.passed();
        texts.read = std::mem::take(&mut texts.written);
        processor.write(self.reader, 0)?;
        for address in [self.reader, self.places, self.data] {
            processor.push_long(address)?;
        }
        processor.run(&self.code, divide, |processor, call| call.run(processor, &mut texts))?;
        let count = u32::from(processor.read(self.places)? & 0x1FFF).min(PLACES);
        (0..count).map(|i| {
            let [rank, at] = processor.read(self.places + 1 + PLACE * i)?.to_be_bytes();
            Some(Point { at: at.into(), rank: (rank & 0x1F).into() })
        }).collect()
    }
}
