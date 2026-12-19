use super::*;

fn spooler(tag: &str) -> Arc<Spooler> {
    let d = std::env::temp_dir().join(format!("drongo-spooler-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Spooler::open(&d).unwrap()
}

/// A one-page master: a half-inch black square an inch from the corner.
fn square() -> Vec<u8> {
    let mut m = b"Interpress/Xerox/3.0 ".to_vec();
    let rat = |m: &mut Vec<u8>, a: i32, b: i32| {
        m.extend([0xC0 | 4, 8]);
        m.extend(a.to_be_bytes());
        m.extend(b.to_be_bytes());
    };
    let op = |m: &mut Vec<u8>, o: u16| m.extend([0xA0 | (o >> 8) as u8, o as u8]);
    op(&mut m, 102);
    op(&mut m, 106);
    op(&mut m, 107);
    op(&mut m, 106);
    rat(&mut m, 254, 10000);
    rat(&mut m, 254, 10000);
    rat(&mut m, 127, 10000);
    rat(&mut m, 127, 10000);
    op(&mut m, 410);
    op(&mut m, 107);
    op(&mut m, 103);
    m
}

#[test]
fn a_queued_master_goes_through_the_4045_into_a_pdf_in_the_history() {
    let s = spooler("print");
    assert!(s.add_printer("Dover:Drongo:Xerox").unwrap());
    let id = s.submit("Dover:Drongo:Xerox", &square(), "Square", "Tom Sawyer:Drongo:Xerox", 2).unwrap();
    let d = s.document(id).unwrap().unwrap();
    assert_eq!(d.status, Status::Pending);
    s.print(&d).unwrap();
    let d = s.document(id).unwrap().unwrap();
    assert_eq!((d.status, d.pages), (Status::Completed, 1), "{}", d.message);
    let pdf = std::fs::read(s.history_file(&d)).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    // Two copies: two pages in the 4045's job.
    assert!(pdf.windows(b"/Count 2 >>".len()).any(|w| w == b"/Count 2 >>"));
    assert!(s.documents("Dover:Drongo:Xerox", false).unwrap().is_empty());
}

#[test]
fn a_master_that_is_not_interpress_is_rejected_and_a_canceled_one_never_prints() {
    let s = spooler("reject");
    s.add_printer("P:D:O").unwrap();
    let id = s.submit("P:D:O", b"%!PS-Adobe-2.0", "Not IP", "x", 1).unwrap();
    s.print(&s.document(id).unwrap().unwrap()).unwrap();
    assert_eq!(s.document(id).unwrap().unwrap().status, Status::Rejected);
    let id = s.submit("P:D:O", &square(), "Later", "x", 1).unwrap();
    assert!(s.cancel(id).unwrap());
    assert_eq!(s.document(id).unwrap().unwrap().status, Status::Canceled);
    assert!(!s.cancel(id).unwrap());
}

#[test]
fn the_4045_bitmap_stream_gives_back_the_pages_it_was_made_from() {
    let (w, h): (usize, usize) = (100, 3);
    let mut bits = vec![0u8; w.div_ceil(8) * h];
    bits[0] = 0xff;
    bits[1] = 0xff;
    bits[14] = 0x5a;
    bits[26] = 0x81;
    let mut e = Laser4045::keeping("t");
    e.write(&laser4045::bitmap_stream(&[(w, h, &bits)]));
    let jobs = e.take_jobs();
    let crate::print::Page::Raster { width, height, bits: got, .. } = &jobs[0].pages[0] else { panic!("raster") };
    assert_eq!(*height, 3);
    let row = (*width as usize).div_ceil(8);
    for y in 0..h {
        assert_eq!(&got[y * row..y * row + 13], &bits[y * 13..y * 13 + 13], "line {y}");
    }
}
