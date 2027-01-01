//! What GlobalView divides the words of a language by: a lexicon for US
//! English and Finnish, and for every other language a program.
use super::xchar::spelled;
use super::hyphenation::Hyphenation;
use super::Lexicon;

/// A paragraph's language, in the order of the numbers documents have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    UsEnglish,
    UkEnglish,
    French,
    German,
    Swedish,
    Italian,
    Dutch,
    Danish,
    Norwegian,
    Finnish,
    Spanish,
    Portuguese,
    Japanese,
    CanadianFrench,
    CanadianEnglish,
    Other,
}

impl Language {
    pub(super) fn numbered(number: u8) -> Language {
        use Language::*;
        const NUMBERED: [Language; 15] = [
            UsEnglish, UkEnglish, French, German, Swedish, Italian, Dutch, Danish, Norwegian, Finnish, Spanish, Portuguese, Japanese, CanadianFrench,
            CanadianEnglish,
        ];
        NUMBERED.get(usize::from(number)).copied().unwrap_or(Other)
    }

    /// The language whose dictionary divides its words.
    fn divided_as(self) -> Language {
        match self {
            Language::CanadianEnglish => Language::UsEnglish,
            other => other,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Language::UsEnglish => "US English",
            Language::UkEnglish => "UK English",
            Language::French => "French",
            Language::German => "German",
            Language::Swedish => "Swedish",
            Language::Italian => "Italian",
            Language::Dutch => "Dutch",
            Language::Danish => "Danish",
            Language::Norwegian => "Norwegian",
            Language::Finnish => "Finnish",
            Language::Spanish => "Spanish",
            Language::Portuguese => "Portuguese",
            Language::Japanese => "Japanese",
            Language::CanadianFrench => "Canadian French",
            Language::CanadianEnglish => "Canadian English",
            Language::Other => "Unknown Language",
        }
    }
}

/// A place where a word may be hyphenated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Point {
    /// Characters before it.
    pub at: usize,
    /// How bad it is; lower is better.
    pub rank: usize,
}

pub enum Dictionary {
    Lexicon(Lexicon),
    Program(Hyphenation),
}

/// The letters that stay on either side of a hyphen.
const LEAST: usize = 2;

impl Dictionary {
    pub fn open(bytes: &[u8]) -> Option<Dictionary> {
        let lexicon = || Lexicon::open(bytes).ok().filter(Lexicon::divides).map(Dictionary::Lexicon);
        Hyphenation::open(bytes).map(Dictionary::Program).or_else(lexicon)
    }

    pub fn language(&self) -> Language {
        match self {
            Dictionary::Lexicon(lexicon) => lexicon.language(),
            Dictionary::Program(program) => program.language(),
        }
    }

    /// Whether it is for the words of a language.
    pub(super) fn divides(&self, language: Language) -> bool {
        self.language() == language.divided_as()
    }

    /// How a dictionary reads a letter. Only the programs know the letters
    /// with an accent in them: no lexicon has a word with one.
    pub(super) fn spelled(&self, code: u16) -> Vec<u16> {
        match self {
            Dictionary::Lexicon(_) => vec![code],
            Dictionary::Program(_) => spelled(code),
        }
    }

    /// The letters of a word that stay on the line before a hyphen, of at
    /// most `most`.
    pub(super) fn hyphenate(&self, letters: &[u16], most: usize) -> Option<usize> {
        let last = letters.len().checked_sub(LEAST)?;
        let points = match self {
            Dictionary::Lexicon(lexicon) => lexicon.points(letters)?,
            Dictionary::Program(program) => program.points(letters)?,
        };
        let end = most.min(last) + 1;
        let mut best: Option<Point> = None;
        for point in points.into_iter().filter(|p| p.at < end) {
            // A later place is worth a rank for each letter still to spare.
            if best.is_none_or(|b| point.rank <= b.rank || point.rank - b.rank + point.at < end) {
                best = Some(point);
            }
        }
        best.map(|p| p.at).filter(|&at| at >= LEAST)
    }
}
