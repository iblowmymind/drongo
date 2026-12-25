//! No file can make the renderer panic, stall or run out of memory. The
//! inputs are pseudo-random but fixed, so a failure repeats.
use super::{extract::extract, tests::made, Document, Lexicon, Resources, View};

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
    let whole = [made::document("|ab c#|d/e fghijklm", made::JUSTIFIED | made::HYPHENATED, 1), made::table("|ab", true, 0), made::shapes(), made::pictures(1, 10, 352), made::widths(2, 300), made::lexicon("fg-hi=jklm")];
    for _ in 0..3000 {
        let [document, table, drawing, pictures, widths, lexicon] = whole.clone().map(|mut file| {
            for _ in 0..random.next() % 6 {
                // Half of the damage hits the tables at the beginning.
                let len = if random.next() % 2 == 0 { file.len() } else { file.len().min(1100) };
                let at = random.next() as usize % len;
                file[at] = random.next() as u8;
            }
            file
        });
        let mut resources = Resources { dictionaries: Lexicon::open(&lexicon).into_iter().collect(), ..Resources::default() };
        let _ = resources.fonts.add(&pictures);
        let _ = resources.fonts.add(&widths);
        for document in [document, table, drawing] {
            if let Ok(document) = Document::open(&document) {
                let _ = document.draw(0, &resources, View::Printed);
            }
        }
    }
}

#[test]
fn a_damaged_disc_gives_up_what_is_whole_on_it_and_never_a_panic() {
    let mut random = Random(0x1f83_d9ab_fb41_bd6b);
    let mut packed = b"SZDD\x88\xF0'3A\0\0\x10\0\0".to_vec();
    packed.extend((0..2000).map(|_| random.next() as u8));
    let whole = [made::pictures(1, 10, 352), made::lexicon("fg-hi"), packed, made::widths(2, 300), made::icons(&[1, 2])].concat();
    assert_eq!(extract(&whole).len(), 4);
    for _ in 0..300 {
        let mut disc = whole.clone();
        for _ in 0..random.next() % 20 {
            let at = random.next() as usize % disc.len();
            disc[at] = random.next() as u8;
        }
        assert!(extract(&disc).len() <= 4);
    }
}

#[test]
fn a_file_of_nothing_but_beginnings_is_searched_in_a_moment() {
    let font = made::pictures(1, 10, 352);
    let begun = std::time::Instant::now();
    let mut heads = font[..28].repeat(100_000);
    // Each says that a million words are its own, and leads nowhere.
    for head in heads.as_chunks_mut::<28>().0 {
        head[20..24].copy_from_slice(&[0, 0, 0, 0x10]);
        head[26..].copy_from_slice(&[0x7F, 0xFF]);
    }
    assert!(extract(&heads).is_empty());
    assert!(extract(&b"SZDD\x88\xF0'3A\0\xFF\xFF\xFF\xFF".repeat(100_000)).is_empty());
    let icons = made::icons(&[1; 200]);
    assert!(extract(&icons[..1024].repeat(2000)).is_empty());
    assert!(begun.elapsed().as_secs() < 20);
}
