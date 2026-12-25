//! No file can make the renderer panic, stall or run out of memory. The
//! inputs are pseudo-random but fixed, so a failure repeats.
use super::{tests::made, Document, Lexicon, Resources, View};

/// A fixed sequence of pseudo-random numbers (xorshift).
struct Random(u64);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 24) as u32
    }
}

#[test]
fn damaged_documents_and_screen_fonts_are_refused_or_drawn_never_a_panic() {
    let mut random = Random(0x3c6e_f372_fe94_f82b);
    let whole = [made::document("|ab c#|d/e fghijklm", made::JUSTIFIED | made::HYPHENATED, 1), made::table("|ab", true, 0), made::pictures(1, 10, 352), made::widths(2, 300), made::lexicon("fg-hi=jklm")];
    for _ in 0..3000 {
        let [document, table, pictures, widths, lexicon] = whole.clone().map(|mut file| {
            for _ in 0..random.next() % 6 {
                // Half of the damage hits the tables at the beginning.
                let len = if random.next() % 2 == 0 { file.len() } else { file.len().min(1100) };
                let at = random.next() as usize % len;
                file[at] = random.next() as u8;
            }
            file
        });
        let mut resources = Resources { english: Lexicon::open(&lexicon).ok(), ..Resources::default() };
        let _ = resources.fonts.add(&pictures);
        let _ = resources.fonts.add(&widths);
        for document in [document, table] {
            if let Ok(document) = Document::open(&document) {
                let _ = document.draw(0, &resources, View::Printed);
            }
        }
    }
}
