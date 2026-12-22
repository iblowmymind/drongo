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

/// The square queued on "P:D:O" with options: its document ID.
fn queued(s: &Spooler, name: &str, o: &Options) -> i64 {
    match s.submit_with("P:D:O", &square(), name, "x", 1, o).unwrap() {
        Submitted::Queued(id) => id,
        Submitted::QueueFull => panic!("the queue is full"),
    }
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
    // A banner page for the set, then two copies: three pages in the 4045's job.
    assert!(pdf.windows(b"/Count 3 >>".len()).any(|w| w == b"/Count 3 >>"));
    assert!(s.documents("Dover:Drongo:Xerox", false).unwrap().is_empty());
}

#[test]
fn a_master_that_is_not_interpress_is_aborted_and_said_so_and_a_canceled_one_never_prints() {
    let s = spooler("reject");
    let said = Arc::new(Mutex::new(Vec::new()));
    let to = said.clone();
    *s.log.lock().unwrap() = Some(Box::new(move |l: &str| to.lock().unwrap().push(l.to_string())));
    s.add_printer("P:D:O").unwrap();
    let id = s.submit("P:D:O", b"%!PS-Adobe-2.0", "Not IP", "x", 1).unwrap();
    s.print(&s.document(id).unwrap().unwrap()).unwrap();
    assert_eq!(s.document(id).unwrap().unwrap().status, Status::Aborted);
    assert_eq!(*said.lock().unwrap(), ["**\"Not IP\" is a badly structured Interpress master and has been aborted."]);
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

fn pages_in(pdf: &[u8], n: usize) -> bool {
    let want = format!("/Count {n} >>");
    pdf.windows(want.len()).any(|w| w == want.as_bytes())
}

#[test]
fn a_banner_goes_before_every_copy_or_none_as_set() {
    let s = spooler("banner");
    s.add_printer("Dover:Drongo:Xerox").unwrap();
    for (b, pages) in [(Banner::EveryCopy, 4), (Banner::Suppressed, 2)] {
        s.set_banner("Dover:Drongo:Xerox", b).unwrap();
        let id = s.submit("Dover:Drongo:Xerox", &square(), "Square", "Tom", 2).unwrap();
        let d = s.document(id).unwrap().unwrap();
        s.print(&d).unwrap();
        assert!(pages_in(&std::fs::read(s.history_file(&d)).unwrap(), pages), "{b:?}");
    }
    assert_eq!(s.stat("Dover:Drongo:Xerox", Stat::Printed), (2, 2));
}

#[test]
fn a_document_found_printing_at_restart_is_retried_once_then_purged() {
    let d = std::env::temp_dir().join(format!("drongo-spooler-recover-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let s = Spooler::open(&d).unwrap();
    s.add_printer("Dover:Drongo:Xerox").unwrap();
    let id = s.submit("Dover:Drongo:Xerox", &square(), "Square", "Tom", 1).unwrap();
    let crash = |s: &Spooler| s.db.lock().execute("UPDATE documents SET status = 1 WHERE id = ?1", [id]).unwrap();
    crash(&s);
    drop(s);
    let s = Spooler::open(&d).unwrap();
    assert_eq!(s.document(id).unwrap().unwrap().status, Status::Pending);
    assert_eq!(s.stat("Dover:Drongo:Xerox", Stat::RecoveryRetries), (1, 1));
    crash(&s);
    drop(s);
    let s = Spooler::open(&d).unwrap();
    assert_eq!(s.document(id).unwrap().unwrap().status, Status::Aborted);
    assert_eq!(s.stat("Dover:Drongo:Xerox", Stat::PurgedAtRecovery).1, 1);
    s.reset_statistics("Dover:Drongo:Xerox").unwrap();
    assert_eq!(s.stat("Dover:Drongo:Xerox", Stat::RecoveryRetries), (0, 0));
}

#[test]
fn a_test_pattern_prints_with_printing_stopped_and_is_counted() {
    let s = spooler("pattern");
    s.add_printer("Dover:Drongo:Xerox").unwrap();
    s.set_printing("Dover:Drongo:Xerox", &Switch::Stopped { by: "x".into(), reason: String::new() }).unwrap();
    let names: Vec<String> = s.test_patterns("Dover:Drongo:Xerox").into_iter().map(|t| t.0).collect();
    assert_eq!(names, ["Alignment Grid", "Font Sample", "Solid Areas"]);
    let id = s.print_test_pattern("Dover:Drongo:Xerox", "Alignment Grid", 1).unwrap();
    let mut done = None;
    for _ in 0..200 {
        let d = s.document(id).unwrap().unwrap();
        if d.status != Status::InProgress {
            done = Some(d);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let d = done.expect("printed");
    // Without installed fonts the built-in face draws the caption, with a warning.
    assert!(matches!(d.status, Status::Completed | Status::CompletedWithWarning), "{}", d.message);
    assert!(pages_in(&std::fs::read(s.history_file(&d)).unwrap(), 1));
    assert_eq!(s.stat("Dover:Drongo:Xerox", Stat::TestPatterns), (1, 1));
    assert_eq!(s.stat("Dover:Drongo:Xerox", Stat::Printed), (0, 0));
}

#[test]
fn pages_to_print_choose_a_range_counted_from_one_and_clipped_to_the_master() {
    assert_eq!(selected((2, 3), 5), 1..3);
    assert_eq!(selected((0, 1), 5), 0..1);
    assert_eq!(selected((4, 9), 5), 3..5);
    assert_eq!(selected((7, 9), 5), 5..5);
    assert_eq!(selected((3, 2), 5), 2..2);
}

/// The printing thread takes a document as soon as it is queued: queued
/// before its master was written, it was now and then given up with "No
/// such file or directory".
#[test]
fn a_document_is_queued_only_once_its_master_is_in_the_spool() {
    let s = spooler("master-first");
    s.add_printer("P:D:O").unwrap();
    std::fs::create_dir_all(s.dir("P:D:O").join("spool/1.ip")).unwrap();
    assert!(s.submit("P:D:O", &square(), "Memo", "x", 1).is_err(), "a folder is in the master's place");
    assert!(s.next().is_none() && s.documents("P:D:O", false).unwrap().is_empty());
}

#[test]
fn a_high_priority_request_prints_before_older_normal_ones() {
    let s = spooler("priority");
    s.add_printer("P:D:O").unwrap();
    s.set_printing("P:D:O", &Switch::Started).unwrap();
    let low = Options { priority: Priority::Low, ..Options::default() };
    let high = Options { priority: Priority::High, ..Options::default() };
    let a = queued(&s, "Low", &low);
    let b = s.submit("P:D:O", &square(), "Normal", "x", 1).unwrap();
    let c = queued(&s, "High", &high);
    let order: Vec<i64> = std::iter::from_fn(|| {
        let d = s.next()?;
        s.cancel(d.id).unwrap();
        Some(d.id)
    })
    .collect();
    assert_eq!(order, [c, b, a]);
}

/// `square()` in blue.
fn blue_square() -> Vec<u8> {
    use crate::print::interpress::{op::*, writer::Master};
    let m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE).op(LBRACE);
    let m = m.id("Xerox").id("Solid").id("Blue").n(3).op(MAKEVEC).op(FINDCOLOR).n(13).op(ISET);
    m.r(1, 20).r(1, 20).r(1, 20).r(1, 20).op(MASKRECTANGLE).op(RBRACE).op(END).0
}

#[test]
fn a_true_color_printer_keeps_its_model_and_prints_its_history_in_color() {
    let s = spooler("color");
    s.add_printer("Iris:Drongo:Xerox").unwrap();
    // A printer is a 4045 until it is set otherwise.
    assert_eq!(s.printer("Iris:Drongo:Xerox").unwrap().unwrap().model, Model::Laser4045);
    s.set_model("Iris:Drongo:Xerox", Model::TrueColor).unwrap();
    assert_eq!(s.printer("Iris:Drongo:Xerox").unwrap().unwrap().model, Model::TrueColor);
    let id = s.submit("Iris:Drongo:Xerox", &blue_square(), "Square", "Tom Sawyer:Drongo:Xerox", 1).unwrap();
    s.print(&s.document(id).unwrap().unwrap()).unwrap();
    let d = s.document(id).unwrap().unwrap();
    assert_eq!(d.status, Status::Completed, "{}", d.message);
    let pdf = std::fs::read(s.history_file(&d)).unwrap();
    // The banner, which is black, and the square in color.
    assert!(pages_in(&pdf, 2));
    let images = |space: &[u8]| pdf.windows(space.len()).filter(|w| w == &space).count();
    assert_eq!((images(b"/DeviceGray"), images(b"/DeviceRGB")), (1, 1));
}

#[test]
fn every_model_reads_back_as_it_is_kept() {
    for m in Model::ALL {
        assert_eq!(Model::parse(m.code()), Some(m));
    }
    assert_eq!(Model::parse("mauve"), None);
}

/// Printing 3's releaseKey is an Authentication HashedPassword; SDS 14
/// `NSPrintImpl.Print` puts a key other than 177777B on the job, which the
/// PS Executive's Release Job lets go with the password: a held request
/// stays out of the printing order until then, and a wrong password leaves
/// it held.
#[test]
fn a_request_with_a_release_key_is_held_until_released_with_its_password() {
    let s = spooler("release");
    s.add_printer("P:D:O").unwrap();
    s.set_printing("P:D:O", &Switch::Started).unwrap();
    let o = Options { release_key: Some(crate::xns::authentication::hash("open sesame")), ..Options::default() };
    let id = queued(&s, "Payroll", &o);
    assert_eq!(s.document(id).unwrap().unwrap().status, Status::Held);
    assert!(s.next().is_none(), "a held job is not printed");
    assert_eq!(s.documents("P:D:O", false).unwrap().len(), 1, "but it is in the queue");
    assert_eq!(s.release(id, "wrong").unwrap(), Release::WrongPassword);
    assert_eq!(s.document(id).unwrap().unwrap().status, Status::Held);
    assert_eq!(s.release(id, "open sesame").unwrap(), Release::Released);
    assert_ne!(s.document(id).unwrap().unwrap().status, Status::Held);
    assert_eq!(s.release(id, "open sesame").unwrap(), Release::NotHeld);
}

#[test]
fn a_banner_page_is_dated_by_the_server_s_clock() {
    let s = spooler("banner-clock");
    s.set_clock_offset(-28 * 365 * 86_400);
    let host = crate::time::DateTime::from_unix(crate::store::now_unix());
    assert!((27..=29).contains(&(host.year - s.local_time().year)));
}

/// SDS 14 tells every Executive when a printer stops, starts or prints a
/// test pattern (`StatusHandlerMsgUtilityImpl.GetSvcStatusMessage`).
#[test]
fn a_printer_that_stops_starts_or_prints_a_test_pattern_is_told_in_the_log() {
    let s = spooler("told");
    let said = Arc::new(Mutex::new(Vec::new()));
    let to = said.clone();
    *s.log.lock().unwrap() = Some(Box::new(move |l: &str| to.lock().unwrap().push(l.to_string())));
    s.add_printer("Dover:D:O").unwrap();
    s.set_printing("Dover:D:O", &Switch::Stopped { by: "x".into(), reason: String::new() }).unwrap();
    s.set_printing("Dover:D:O", &Switch::Started).unwrap();
    std::fs::create_dir_all(s.test_patterns_dir("Dover:D:O")).unwrap();
    std::fs::write(s.test_patterns_dir("Dover:D:O").join("Square.ip"), square()).unwrap();
    s.print_test_pattern("Dover:D:O", "Square", 1).unwrap();
    let want = ["**Dover has stopped.", "**Dover has started processing jobs.", "**Dover has started printing a test pattern.", "**Dover has finished printing a test pattern."];
    for _ in 0..500 {
        if said.lock().unwrap().len() >= want.len() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(*said.lock().unwrap(), want);
}

#[test]
fn a_document_a_user_cancels_is_counted_with_the_aborted_ones_once() {
    let s = spooler("cancel-count");
    let id = queued(&s, "Report", &Options::default());
    assert!(s.cancel(id).unwrap());
    assert!(!s.cancel(id).unwrap());
    assert_eq!(s.stat("P:D:O", Stat::Aborted), (1, 1));
}
