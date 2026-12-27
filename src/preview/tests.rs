use super::*;

/// A PNG's head for a picture of this size.
fn png(w: u32, h: u32) -> Vec<u8> {
    [&b"\x89PNG\r\n\x1a\n\0\0\0\x0DIHDR"[..], &w.to_be_bytes(), &h.to_be_bytes(), &[8, 2, 0, 0, 0]].concat()
}

/// A JPEG's up to its frame's head, after a segment `skipped` long.
fn jpeg(w: u16, h: u16, skipped: u16) -> Vec<u8> {
    let mut j = vec![0xFF, 0xD8, 0xFF, 0xE0];
    j.extend(skipped.to_be_bytes());
    j.extend(vec![0xFF; usize::from(skipped) - 2]);
    j.extend([0xFF, 0xFF, 0xC2, 0, 17, 8]);
    j.extend([h.to_be_bytes(), w.to_be_bytes()].concat());
    j.extend([0; 10]);
    j
}

#[test]
fn a_file_without_a_type_is_known_by_what_is_in_it() {
    let of = |data: &[u8]| Kind::of(T_UNSPECIFIED, data);
    assert_eq!(of(b"Interpress/Xerox/2.1 \x0F\xA0"), Some(Kind::Interpress));
    assert_eq!(of(b"Interpress/Xerox/2.1/RasterEncoding/1.0 \xA0\x66"), Some(Kind::Canvas));
    assert_eq!(of(&png(640, 480)), Some(Kind::Picture((640, 480))));
    assert_eq!(of(&jpeg(300, 200, 16)), Some(Kind::Picture((300, 200))));
    assert_eq!(of(b"Whitewash the fence.\rTom"), Some(Kind::Text));
    assert_eq!(of("Çeşme, Ağustos".as_bytes()), Some(Kind::Text));
    assert_eq!(of(b"caf\xC2e \xFF\x26\x41\xFF\x00 and more"), Some(Kind::Text), "Xerox's accents and character sets");
    assert_eq!(of(b"BravoX text\x1Ax\x01"), Some(Kind::Text), "an editor's trailer");
    assert_eq!(of(b""), None);
    assert_eq!(of(b"\x1A"), None);
    assert_eq!(of(b"MZ\x90\0\x03\0\0\0"), None);
    assert_eq!(of(&[0xC3; 40]), None);
}

#[test]
fn a_files_type_goes_before_what_is_in_it() {
    assert_eq!(Kind::of(DOCUMENT, b"words"), Some(Kind::Document));
    assert_eq!(Kind::of(T_TEXT, b"\0\x01"), Some(Kind::Text));
    assert_eq!(Kind::of(MAIL_NOTE, b""), None);
    // A spreadsheet is a file of commands in plain characters.
    assert_eq!(Kind::of(SPREADSHEET, b">A1:A:\"words\r"), Some(Kind::Spreadsheet));
    // An application's, with words in it.
    assert_eq!(Kind::of(6000, b"words"), Some(Kind::Text));
}

/// A page of the Xerox 860, as it files it.
const PAGE_860: &[u8] = b"\x900`@\xFD1@LAT\xFD3H\xFD4XJ@K@@@\xFD8@p@pHP@@@@\xFD9@@@@\xFB\xFC\xFB\xFC\xFD\x90Dear Becky,\x97";

#[test]
fn an_860s_documents_are_shown_and_its_programs_are_not() {
    assert_eq!(Kind::of(FILE_860, PAGE_860), Some(Kind::Document860));
    assert_eq!(Kind::of(T_UNSPECIFIED, PAGE_860), Some(Kind::Document860));
    // Type 5121, as a program of its own came to a File Service.
    assert_eq!(Kind::of(5121, b"\x00\x06\x01\xF8\x00\x00\xFE\x1003"), None);
}

#[test]
fn an_860s_page_is_drawn_whole_and_small() {
    let page = |n| x860::Document::open(PAGE_860).unwrap().draw(n).map(|p| (png_size(&drawn(&p, false)), png_size(&drawn(&p, true))));
    assert_eq!(page(0), Ok((Some((1020, 1320)), Some((510, 660)))));
    assert_eq!(page(1), Err(DocumentError::NoSuchPage));
}

#[test]
fn a_file_wrapped_for_pc_file_access_is_shown_as_what_is_in_it() {
    let item = pcfa::Item { name: b"Memo".to_vec(), file_type: T_TEXT, data: b"Dear Becky,\r".to_vec(), ..pcfa::Item::default() };
    assert_eq!(Contents::of(0, pcfa::write(&item, 0), Beside::default()).unwrap().kind, Kind::Text);
    let folder = pcfa::Item { is_dir: true, file_type: 1, children: vec![item.clone()], data: Vec::new(), ..item };
    assert_eq!(Contents::of(0, pcfa::write(&folder, 0), Beside::default()).err(), Some(Problem::UnknownType));
}

#[test]
fn how_a_wrapped_document_is_shown_comes_with_it() {
    let kept = Beside::read(|number| match number {
        4374 => Some(vec![7, 8]),
        4376 => Some(vec![0, 0, 1]),
        _ => None,
    });
    let extended = [(4374, vec![7, 8]), (4376, vec![0, 0, 1])].into();
    let item = pcfa::Item { name: b"Memo".to_vec(), file_type: DOCUMENT, extended, ..pcfa::Item::default() };
    assert_eq!(Contents::of(0, pcfa::write(&item, 0), Beside::default()).unwrap().beside, kept);
    assert_eq!(Contents::of(DOCUMENT, vec![1], kept.clone()).unwrap().beside, kept);
}

#[test]
fn text_reads_the_same_whatever_system_wrote_it() {
    for (bytes, read) in [
        (&b"One\rTwo"[..], "One\nTwo"),
        (b"One\r\nTwo", "One\nTwo"),
        (b"One\nTwo", "One\nTwo"),
        (b"caf\xC2e", "café"),
        ("\u{FEFF}café\u{7}".as_bytes(), "café"),
    ] {
        assert_eq!(text(bytes), read);
    }
    let long = "é".repeat(MAX_TEXT);
    assert_eq!(text(&long.as_bytes()[..long.len() - 1]), "é".repeat(MAX_TEXT / 2), "a character cut at the end is left out");
}

#[test]
fn damaged_and_cut_files_are_refused_and_never_panic() {
    for whole in [png(9, 9), jpeg(9, 9, 40), b"\xFF\xD8\xFF\xE0\0\0".to_vec(), b"\xFF\xD8\xFF\xFF\xFF".to_vec()] {
        for n in 0..whole.len() {
            let _ = Kind::of(0, &whole[..n]);
        }
    }
    assert_eq!(jpeg_size(b"\xFF\xD8\xFF\xE0\0\0\xFF\xE0\0\0"), None, "a segment shorter than its own length");
}

#[test]
fn the_files_opened_longest_ago_are_let_go() {
    let kept = Kept::default();
    let add = |n: usize| kept.add(Contents { kind: Kind::Text, data: vec![b'x'; n], beside: Beside::default(), chapters: Vec::new() }).unwrap();
    let first = add(1);
    let second = add(1);
    let more: Vec<String> = (2..MOST_KEPT).map(|_| add(1)).collect();
    assert!(kept.get(&first).is_some());
    let last = add(1);
    assert!(kept.get(&second).is_none(), "the first was looked at since");
    assert!([&first, &last].into_iter().chain(&more).all(|id| kept.get(id).is_some()));
    let large = add(MOST_BYTES + 1);
    assert!(kept.get(&large).is_some() && kept.get(&last).is_none(), "a large one stays alone");
}
