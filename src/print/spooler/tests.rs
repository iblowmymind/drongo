use crate::print::laser4045::{self, Laser4045};
use super::*;

/// A count since boot and since the last reset.
fn both(c: Count) -> (u64, u64) {
    (c.since_boot, c.since_reset)
}

fn sealer() -> Arc<Sealer> {
    Arc::new(Sealer::from_key([7; 32]))
}

fn spooler(tag: &str) -> Arc<Spooler> {
    let d = std::env::temp_dir().join(format!("drongo-spooler-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Spooler::open(&d, sealer()).unwrap()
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
    match s.submit_with("P:D:O", square().as_slice(), name, "x", Some(1), o).unwrap() {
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
        s.change("Dover:Drongo:Xerox", |x| x.banner = b).unwrap();
        let id = s.submit("Dover:Drongo:Xerox", &square(), "Square", "Tom", 2).unwrap();
        let d = s.document(id).unwrap().unwrap();
        s.print(&d).unwrap();
        assert!(pages_in(&std::fs::read(s.history_file(&d)).unwrap(), pages), "{b:?}");
    }
    assert_eq!(both(s.stat("Dover:Drongo:Xerox", Stat::Printed)), (2, 2));
}

#[test]
fn a_document_found_printing_at_restart_is_retried_once_then_purged() {
    let d = std::env::temp_dir().join(format!("drongo-spooler-recover-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let s = Spooler::open(&d, sealer()).unwrap();
    s.add_printer("Dover:Drongo:Xerox").unwrap();
    let id = s.submit("Dover:Drongo:Xerox", &square(), "Square", "Tom", 1).unwrap();
    let crash = |s: &Spooler| s.db.lock().execute("UPDATE documents SET status = 1 WHERE id = ?1", [id]).unwrap();
    crash(&s);
    drop(s);
    let s = Spooler::open(&d, sealer()).unwrap();
    assert_eq!(s.document(id).unwrap().unwrap().status, Status::Pending);
    assert_eq!(both(s.stat("Dover:Drongo:Xerox", Stat::RecoveryRetries)), (1, 1));
    crash(&s);
    drop(s);
    let s = Spooler::open(&d, sealer()).unwrap();
    assert_eq!(s.document(id).unwrap().unwrap().status, Status::Aborted);
    assert_eq!(s.stat("Dover:Drongo:Xerox", Stat::PurgedAtRecovery).total, 1);
    s.reset_statistics("Dover:Drongo:Xerox").unwrap();
    assert_eq!(both(s.stat("Dover:Drongo:Xerox", Stat::RecoveryRetries)), (0, 0));
}

#[test]
fn a_test_pattern_prints_with_printing_stopped_and_is_counted() {
    let s = spooler("pattern");
    s.add_printer("Dover:Drongo:Xerox").unwrap();
    s.set_printing("Dover:Drongo:Xerox", &Switch::Stopped { by: "x".into(), reason: String::new() }).unwrap();
    let names: Vec<String> = s.data_files("Dover:Drongo:Xerox", Folder::TestPatterns).into_iter().map(|t| t.name).collect();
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
    assert_eq!(both(s.stat("Dover:Drongo:Xerox", Stat::TestPatterns)), (1, 1));
    assert_eq!(both(s.stat("Dover:Drongo:Xerox", Stat::Printed)), (0, 0));
}

/// The printing thread takes a document as soon as it is queued, so one
/// queued before its master is written would be given up as missing.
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
    s.set_printing("P:D:O", &Switch::Started { by: String::new() }).unwrap();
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
fn a_new_printer_is_a_true_color_one_and_prints_its_history_in_color() {
    let s = spooler("color");
    s.add_printer("Iris:Drongo:Xerox").unwrap();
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
fn a_printer_that_was_there_already_keeps_its_model() {
    let d = std::env::temp_dir().join(format!("drongo-models-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let model = |s: &Spooler, n: &str| s.printer(n).unwrap().unwrap().model;
    let s = Spooler::open(&d, sealer()).unwrap();
    for n in ["Dover:D:O", "Iris:D:O"] {
        s.add_printer(n).unwrap();
    }
    s.set_model("Dover:D:O", Model::Laser4045).unwrap();
    drop(s);
    let s = Spooler::open(&d, sealer()).unwrap();
    assert_eq!((model(&s, "Dover:D:O"), model(&s, "Iris:D:O")), (Model::Laser4045, Model::TrueColor));
    // One from before printers had models was a 4045.
    s.db().lock().execute("ALTER TABLE printers DROP COLUMN model", []).unwrap();
    drop(s);
    let s = Spooler::open(&d, sealer()).unwrap();
    assert_eq!(model(&s, "Iris:D:O"), Model::Laser4045);
    s.add_printer("Siena:D:O").unwrap();
    assert_eq!(model(&s, "Siena:D:O"), Model::TrueColor);
    let _ = std::fs::remove_dir_all(&d);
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
    s.set_printing("P:D:O", &Switch::Started { by: String::new() }).unwrap();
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
    assert!((27..=29).contains(&(host.year - s.local(crate::store::now_unix()).year)));
}

/// What the server log gets from now on.
fn heard(s: &Spooler) -> Arc<Mutex<Vec<String>>> {
    let said = Arc::new(Mutex::new(Vec::new()));
    let to = said.clone();
    *s.log.lock().unwrap() = Some(Box::new(move |l: &str| to.lock().unwrap().push(l.to_string())));
    said
}

/// SDS 14 tells every Executive when a printer stops, starts or prints a
/// test pattern (`StatusHandlerMsgUtilityImpl.GetSvcStatusMessage`).
#[test]
fn a_printer_that_stops_starts_or_prints_a_test_pattern_is_told_in_the_log() {
    let s = spooler("told");
    let said = heard(&s);
    s.add_printer("Dover:D:O").unwrap();
    s.set_printing("Dover:D:O", &Switch::Stopped { by: "x".into(), reason: String::new() }).unwrap();
    s.set_printing("Dover:D:O", &Switch::Started { by: String::new() }).unwrap();
    std::fs::create_dir_all(s.folder_dir("Dover:D:O", Folder::TestPatterns)).unwrap();
    std::fs::write(s.folder_dir("Dover:D:O", Folder::TestPatterns).join("Square.ip"), square()).unwrap();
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
    assert_eq!(both(s.stat("P:D:O", Stat::Aborted)), (1, 1));
}

const P: &str = "P:D:O";

/// A printer set as `change` says.
fn set(tag: &str, change: impl FnOnce(&mut Settings)) -> Arc<Spooler> {
    let s = spooler(tag);
    s.add_printer(P).unwrap();
    s.change(P, change).unwrap();
    s
}

/// `master` printed with options: its document, and the PDF as text.
fn printed(s: &Spooler, master: &[u8], copies: u32, o: &Options) -> (Document, String) {
    let Submitted::Queued(id) = s.submit_with(P, master, "Memo", "Tom", Some(copies), o).unwrap() else { panic!("the queue is full") };
    s.print(&s.document(id).unwrap().unwrap()).unwrap();
    let d = s.document(id).unwrap().unwrap();
    let pdf = std::fs::read(s.history_file(&d)).map_or(String::new(), |b| String::from_utf8_lossy(&b).into_owned());
    (d, pdf)
}

/// The sizes of a PDF's pages, in points.
fn sheets(pdf: &str) -> Vec<&str> {
    pdf.split("/MediaBox [0 0 ").skip(1).map(|p| p.split(']').next().unwrap()).collect()
}

/// A one-page master whose page is `body`.
fn page_of(body: impl FnOnce(crate::print::interpress::writer::Master) -> crate::print::interpress::writer::Master) -> Vec<u8> {
    use crate::print::interpress::{op, writer::Master};
    body(Master::new().op(op::BEGIN).op(op::LBRACE).op(op::RBRACE).op(op::LBRACE)).op(op::RBRACE).op(op::END).0
}

#[test]
fn how_a_printer_is_set_is_kept_and_what_its_model_cannot_take_is_dropped() {
    let a0 = Paper::parse("A0").unwrap();
    let s = set("settings", |x| {
        x.paper = Paper::A4;
        x.papers = vec![Paper::LEGAL, a0, Paper::A4];
        x.banner = Banner::EveryCopy;
        x.banner_detail = Detail::Terse;
        x.banner_master = Some("Ours".into());
        x.banner_paper = Paper::parse("100x215.9");
        x.error_page = ErrorPage::Printed(Detail::Terse);
        x.error_paper = Some(a0);
        x.plex = Plex::TumbleDuplex;
        x.on_run = OnRun::Wait;
        x.substitution = "Classic".into();
    });
    s.set_model(P, Model::Laser4045).unwrap();
    let p = s.printer(P).unwrap().unwrap();
    assert_eq!(p.papers(), [Paper::A4, Paper::LEGAL], "the 4045 takes no A0");
    let x = &p.settings;
    assert_eq!((x.banner, x.banner_detail, x.banner_master.as_deref(), x.banner_paper.map(|p| p.code())), (Banner::EveryCopy, Detail::Terse, Some("Ours"), Some("100x215.9".into())));
    assert_eq!((x.error_page, x.error_paper, x.plex, x.on_run, x.substitution.as_str()), (ErrorPage::Printed(Detail::Terse), None, Plex::TumbleDuplex, OnRun::Wait, "Classic"));
    s.set_model(P, Model::TrueColor).unwrap();
    s.change(P, |x| x.paper = a0).unwrap();
    s.set_model(P, Model::Laser4045).unwrap();
    assert_eq!(s.printer(P).unwrap().unwrap().settings.paper, Paper::LETTER);
}

#[test]
fn a_document_prints_on_the_paper_it_asks_for_and_its_banner_on_its_own() {
    let s = set("papers", |x| {
        x.papers = vec![Paper::A4];
        x.banner_paper = Some(Paper::LEGAL);
    });
    let on = |paper| Options { paper, ..Options::default() };
    assert_eq!(sheets(&printed(&s, &square(), 1, &on(Some(Paper::A4))).1), ["612.00 1008.00", "595.28 841.89"]);
    assert_eq!(sheets(&printed(&s, &square(), 1, &on(None)).1), ["612.00 1008.00", "612.00 792.00"]);
}

#[test]
fn two_sided_every_copy_begins_a_sheet_and_the_pdf_asks_to_be_printed_so() {
    let s = set("plex", |x| x.banner = Banner::Suppressed);
    let (_, pdf) = printed(&s, &square(), 2, &Options::default());
    assert!(sheets(&pdf).len() == 2 && !pdf.contains("/Duplex"));
    let (_, pdf) = printed(&s, &square(), 2, &Options { two_sided: Some(true), ..Options::default() });
    assert!(sheets(&pdf).len() == 4 && pdf.contains("/Duplex /DuplexFlipLongEdge"), "asked by the document");
    s.change(P, |x| x.plex = Plex::TumbleDuplex).unwrap();
    assert!(printed(&s, &square(), 1, &Options::default()).1.contains("/Duplex /DuplexFlipShortEdge"), "set for the printer");
}

#[test]
fn an_error_page_follows_the_first_copy_of_a_document_with_errors_when_set() {
    use crate::print::interpress::op;
    let s = set("errors", |x| x.banner = Banner::Suppressed);
    assert_eq!(s.printer(P).unwrap().unwrap().settings.error_page, ErrorPage::Printed(Detail::Verbose), "a new printer prints it");
    let bad = page_of(|m| m.op(op::POP));
    let (d, pdf) = printed(&s, &bad, 2, &Options::default());
    assert_eq!((d.status, sheets(&pdf).len()), (Status::CompletedWithWarning, 3), "{}", d.message);
    assert_eq!(sheets(&printed(&s, &square(), 2, &Options::default()).1).len(), 2, "none without errors");
    s.change(P, |x| x.error_page = ErrorPage::Suppressed).unwrap();
    assert_eq!(sheets(&printed(&s, &bad, 2, &Options::default()).1).len(), 2);
}

#[test]
fn a_document_takes_in_the_files_it_names_from_the_printer_or_its_remote_directory() {
    use crate::print::interpress::{op, seq, writer::Master};
    let s = set("inserts", |x| x.banner = Banner::Suppressed);
    let logo = Master::new().op(op::BEGIN).n(0).n(0).r(1, 100).r(1, 100).op(op::MASKRECTANGLE).op(op::END).0;
    assert_eq!(s.add_data_file(P, Folder::Logos, "Company.ip", &logo).unwrap(), "Company");
    assert!(s.add_data_file(P, Folder::Logos, "Notes", b"not a master").is_err());
    let with = |name: &str| page_of(|m| m.seq(seq::INSERT_FILE, name.as_bytes()));
    assert_eq!(printed(&s, &with("LGO>company"), 1, &Options::default()).0.status, Status::Completed);
    assert_eq!(printed(&s, &with("Company"), 1, &Options::default()).0.status, Status::Completed, "looked for in every folder");
    let far = with("FRM>Far");
    let (d, _) = printed(&s, &far, 1, &Options::default());
    assert_eq!((d.status, d.message.as_str()), (Status::CompletedWithWarning, "page 1: master error: file FRM>Far is not on the printer"));
    let directory = RemoteDirectory { path: "(FS:D:O)Printer".into(), user: "Tom:D:O".into(), key: Some(77) };
    s.set_remote_directory(P, Some(&directory)).unwrap();
    assert_eq!(s.remote_directory(P).unwrap(), Some(directory.clone()));
    let asked = directory.clone();
    *s.fetch.lock().unwrap() = Some(Box::new(move |from, folder, name| (*from == asked && (folder, name) == ("FRM", "Far")).then(|| logo.clone())));
    assert_eq!(printed(&s, &far, 1, &Options::default()).0.status, Status::Completed);
}

#[test]
fn a_break_page_of_the_break_pages_folder_is_printed_in_place_of_drongo_s_own() {
    use crate::print::interpress::op;
    let s = set("design", |x| x.banner_master = Some("Ours".into()));
    // It marks the page only if it is told the job's name.
    let ask = page_of(|m| m.id("jobName").id("Xerox").id("GetInstructionValue").n(2).op(op::MAKEVEC).op(op::FINDOPERATOR).op(op::DO).op(op::IF).op(op::LBRACE).op(op::POP).n(0).n(0).r(1, 10).r(1, 10).op(op::MASKRECTANGLE).op(op::RBRACE));
    let (_, own) = printed(&s, &square(), 1, &Options::default());
    s.add_data_file(P, Folder::BreakPages, "Ours", &ask).unwrap();
    let (_, designed) = printed(&s, &square(), 1, &Options::default());
    assert_eq!((sheets(&own).len(), sheets(&designed).len()), (2, 2));
    assert_ne!(own, designed);
    s.add_data_file(P, Folder::BreakPages, "ours", &page_of(|m| m)).unwrap();
    assert_eq!(s.data_files(P, Folder::BreakPages).len(), 1, "the same name in another case is the same file");
    assert_ne!(designed, printed(&s, &square(), 1, &Options::default()).1);
}

#[test]
fn a_break_page_design_that_is_missing_or_no_master_is_told_in_the_log_and_drongo_s_own_printed() {
    let s = set("nodesign", |x| (x.banner, x.banner_master) = (Banner::EveryCopy, Some("Ours".into())));
    let said = heard(&s);
    let (_, missing) = printed(&s, &square(), 2, &Options::default());
    std::fs::write(s.folder_dir(P, Folder::BreakPages).join("Ours.ip"), b"nothing").unwrap();
    let (_, broken) = printed(&s, &square(), 2, &Options::default());
    assert_eq!((sheets(&missing).len(), sheets(&broken).len()), (4, 4));
    assert_eq!(*said.lock().unwrap(), ["**Cannot find Break Page file.", "**The Break Page file does not contain valid Interpress instructions."]);
}

#[test]
fn stopped_immediately_the_document_in_hand_goes_back_in_the_queue() {
    let s = set("stopnow", |_| {});
    let id = queued(&s, "Memo", &Options::default());
    s.set_status(id, Status::InProgress, "", 0).unwrap();
    s.stop_printing_now(P, Switch::Stopped { by: "Tom".into(), reason: "Jam".into() }).unwrap();
    let d = s.document(id).unwrap().unwrap();
    assert_eq!(d.status, Status::Pending);
    s.render(&d).unwrap();
    assert_eq!(s.document(id).unwrap().unwrap().status, Status::Pending, "what was made of it is dropped");
    assert!(s.spool_file(&d).exists() && !s.history_file(&d).exists());
}

#[test]
fn a_printer_set_to_wait_is_stopped_when_the_service_runs() {
    let s = set("wait", |x| x.on_run = OnRun::Wait);
    s.add_printer("Q:D:O").unwrap();
    s.on_run().unwrap();
    let started = |p: &str| s.printer(p).unwrap().map(|p| (p.queuing.is_started(), p.printing.is_started()));
    assert_eq!((started(P), started("Q:D:O")), (Some((false, false)), Some((true, true))));
}

#[test]
fn a_waiting_document_takes_another_priority_and_only_a_finished_one_is_deleted() {
    let s = set("priority", |_| {});
    let (first, second) = (queued(&s, "First", &Options::default()), queued(&s, "Second", &Options::default()));
    assert!(s.set_priority(second, Priority::SaHigh).unwrap());
    assert_eq!(s.next().unwrap().id, second);
    s.set_priority(second, Priority::SaLow).unwrap();
    assert_eq!(s.next().unwrap().id, first);
    assert!(!s.delete(first).unwrap());
    s.print(&s.document(first).unwrap().unwrap()).unwrap();
    let pdf = s.history_file(&s.document(first).unwrap().unwrap());
    assert!(pdf.exists() && !s.set_priority(first, Priority::High).unwrap());
    assert!(s.delete(first).unwrap() && s.document(first).unwrap().is_none() && !pdf.exists());
}

#[test]
fn a_document_joins_its_priority_behind_the_others_and_an_interrupted_one_is_next() {
    let s = set("place", |_| {});
    let key = crate::xns::authentication::hash("sesame");
    let held = queued(&s, "Held", &Options { release_key: Some(key), ..Options::default() });
    let raised = queued(&s, "Raised", &Options { priority: Priority::Low, ..Options::default() });
    let plain = queued(&s, "Plain", &Options::default());
    let high = queued(&s, "High", &Options { priority: Priority::High, ..Options::default() });
    let order = |s: &Spooler| s.documents(P, false).unwrap().iter().map(|d| d.id).collect::<Vec<_>>();
    assert_eq!(order(&s), [high, plain, raised, held]);
    s.set_priority(raised, Priority::Normal).unwrap();
    assert_eq!(s.release(held, "sesame").unwrap(), Release::Released);
    assert_eq!(order(&s), [high, plain, raised, held], "each behind those that had the priority before it");
    // Printing stops with a normal document in hand.
    s.set_status(plain, Status::InProgress, "", 0).unwrap();
    s.stop_printing_now(P, Switch::Stopped { by: "x".into(), reason: String::new() }).unwrap();
    assert_eq!(order(&s), [plain, high, raised, held]);
    assert_eq!(s.document(plain).unwrap().unwrap().options.priority.text(), "System Higher");
    // The server stops with a released one in hand: it is held again.
    s.set_status(held, Status::InProgress, "", 0).unwrap();
    let root = s.root.clone();
    drop(s);
    let s = Spooler::open(&root, sealer()).unwrap();
    assert_eq!(s.document(held).unwrap().unwrap().status, Status::Held);
}

#[test]
fn pages_of_every_copy_are_counted_and_a_reset_leaves_the_total() {
    let s = set("pages", |_| {});
    assert_eq!(s.statistics_reset(P), None);
    printed(&s, &square(), 3, &Options::default());
    s.reset_statistics(P).unwrap();
    printed(&s, &square(), 2, &Options::default());
    assert_eq!(s.stat(P, Stat::Pages), Count { since_reset: 2, since_boot: 2, total: 5 });
    assert!(s.statistics_reset(P).is_some());
}

#[test]
fn a_printer_substitutes_the_families_of_its_fonts() {
    let s = set("families", |_| {});
    for f in ["Xerox.XC1-3-3.Optima", "Xerox.XC1-3-3.Optima-Bold-Italic", "Xerox.XC1-1-1.Modern-Bold"] {
        std::fs::write(s.folder_dir(P, Folder::Fonts).join(format!("{f}.ip")), b"Interpress/Xerox/3.0 ").unwrap();
    }
    assert_eq!(s.families(P), ["Modern", "Classic", "Optima"]);
}

#[test]
fn the_kanji_table_is_installed_like_a_font_and_substitutes_for_none() {
    let s = set("kanji", |_| {});
    let table = b"XC1K kanji\n3000";
    assert_eq!(s.add_data_file(P, Folder::Fonts, "Xerox.XC1K.Kanji.font", table).as_deref(), Ok("Xerox.XC1K.Kanji"));
    assert!(s.fonts(P).iter().any(|(name, _)| name == "Xerox/XC1K/Kanji"));
    assert_eq!(s.families(P), ["Modern", "Classic"]);
    assert!(s.add_data_file(P, Folder::Fonts, "Xerox.XC1K.Kanji.font", b"XC1 kanji").is_err());
}

/// A PNG's width and height.
fn size(png: &[u8]) -> (u32, u32) {
    let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n") && png.ends_with(b"IEND\xae\x42\x60\x82"));
    (side(16), side(20))
}

/// How much of a gray PNG this module made is dark.
fn darkness(png: &[u8]) -> f64 {
    let (w, h) = size(png);
    let n = u32::from_be_bytes(png[33..37].try_into().unwrap()) as usize;
    let rows = miniz_oxide::inflate::decompress_to_vec_zlib(&png[41..41 + n]).unwrap();
    assert_eq!(rows.len() as u32, h * (w + 1), "gray");
    let sum: u64 = rows.chunks(w as usize + 1).flat_map(|r| &r[1..]).map(|g| u64::from(255 - *g)).sum();
    sum as f64 / 255.0 / f64::from(w * h)
}

#[test]
fn a_document_is_previewed_the_same_waiting_and_printed_but_not_while_held() {
    let s = spooler("preview");
    s.add_printer("P:D:O").unwrap();
    let id = queued(&s, "Square", &Options::default());
    let look = |id, page| s.preview_document(&s.document(id).unwrap().unwrap(), page, Fineness::Screen);
    let waiting = look(id, 1).unwrap();
    assert_eq!((waiting.page, waiting.pages, size(&waiting.png)), (1, 1, (1275, 1650)));
    assert!((darkness(&waiting.png) - 0.25 / 93.5).abs() < 1e-4, "{}", darkness(&waiting.png));
    s.change("P:D:O", |x| x.banner = Banner::Suppressed).unwrap();
    s.print(&s.document(id).unwrap().unwrap()).unwrap();
    let printed = look(id, 1).unwrap();
    assert!((darkness(&printed.png) - darkness(&waiting.png)).abs() < 1e-4);
    assert!(matches!(look(id, 2), Err(NoPreview::Missing)));
    let held = queued(&s, "Secret", &Options { release_key: Some(5), ..Options::default() });
    assert!(matches!(look(held, 1), Err(NoPreview::Held)));
}

#[test]
fn every_kind_of_file_a_printer_holds_is_previewed_or_says_why_not() {
    use crate::print::interpress::op::*;
    use crate::print::interpress::writer::Master;
    let s = spooler("preview-files");
    s.add_printer("P:D:O").unwrap();
    let look = |folder, name: &str| s.preview_file("P:D:O", folder, name, 1, (300.0, 400.0));
    for pattern in crate::print::pages::TEST_PATTERNS {
        assert!(darkness(&look(Folder::TestPatterns, pattern).unwrap().png) > 0.001, "{pattern}");
    }
    s.add_data_file("P:D:O", Folder::BreakPages, "Mine", &square()).unwrap();
    assert_eq!(size(&look(Folder::BreakPages, "mine").unwrap().png), (1275, 1650));
    // Forms drawn in units only their documents know, larger than any
    // sheet or a speck on one, fill the picture.
    for (name, side) in [("Large", 4000.0), ("Small", 0.001)] {
        let form = Master::new().op(BEGIN).real(side).real(side).real(2.0 * side).real(side).op(MASKRECTANGLE).op(END).0;
        s.add_data_file("P:D:O", Folder::Forms, name, &form).unwrap();
        let p = look(Folder::Forms, name).unwrap();
        let (w, h) = size(&p.png);
        assert!((f64::from(w) / f64::from(h) - 2.16 / 1.16).abs() < 0.01, "{name}: {w} x {h}");
        assert!(darkness(&p.png) > 0.75, "{name}: {}", darkness(&p.png));
    }
    assert!(matches!(look(Folder::Utilities, "ILF"), Err(NoPreview::Empty(None))));
    let broken = Master::new().op(BEGIN).op(POP).op(POP).op(END).0;
    s.add_data_file("P:D:O", Folder::Logos, "Broken", &broken).unwrap();
    assert!(matches!(look(Folder::Logos, "Broken"), Err(NoPreview::Empty(Some(why))) if why.contains("underflow")));
    assert!(matches!(look(Folder::Logos, "None"), Err(NoPreview::Missing)));
    std::fs::write(s.folder_dir("P:D:O", Folder::Fonts).join("Xerox.XC2.Odd.ip"), b"Interpress/Xerox/3.0 ?").unwrap();
    assert!(matches!(look(Folder::Fonts, "Xerox.XC2.Odd"), Err(NoPreview::UnknownFont)));
}

/// A one-page master whose instructions body leaves the vector `items`.
fn asking(items: impl FnOnce(crate::print::interpress::writer::Master) -> crate::print::interpress::writer::Master) -> Vec<u8> {
    use crate::print::interpress::{op, writer::Master};
    let m = items(Master::new().op(op::LBRACE)).op(op::RBRACE).op(op::BEGIN).op(op::LBRACE).op(op::RBRACE).op(op::LBRACE);
    m.n(0).n(0).r(1, 100).r(1, 100).op(op::MASKRECTANGLE).op(op::RBRACE).op(op::END).0
}

#[test]
fn a_document_that_asks_nothing_in_its_request_is_printed_as_its_master_says() {
    use crate::print::interpress::op::MAKEVEC;
    let s = set("asks", |x| x.papers = vec![Paper::A4]);
    let said = Arc::new(Mutex::new(Vec::new()));
    let to = said.clone();
    *s.log.lock().unwrap() = Some(Box::new(move |l: &str| to.lock().unwrap().push(l.to_string())));
    let master = asking(|m| {
        let m = m.id("copySelect").n(2).n(1).n(2).op(MAKEVEC).id("plex").id("duplex").id("breakPageType").id("none");
        let m = m.id("media").id("mediumName").id("Xerox").id("a4").n(2).op(MAKEVEC).n(2).op(MAKEVEC).n(1).op(MAKEVEC);
        m.id("docStartMessage").string("Load\nblue paper").n(10).op(MAKEVEC)
    });
    let print = |o: &Options, copies| {
        let Submitted::Queued(id) = s.submit_with(P, master.as_slice(), "Memo", "Tom", copies, o).unwrap() else { panic!("the queue is full") };
        let waiting = s.document(id).unwrap().unwrap();
        assert_eq!(s.preview_document(&waiting, 1, Fineness::Screen).unwrap().pages, 1);
        s.print(&waiting).unwrap();
        let d = s.document(id).unwrap().unwrap();
        let pdf = String::from_utf8_lossy(&std::fs::read(s.history_file(&d)).unwrap()).into_owned();
        assert_eq!(d.status, Status::Completed, "{}", d.message);
        (d.copies, d.pages, sheets(&pdf).len(), sheets(&pdf)[0].to_string(), pdf.contains("/DuplexFlipLongEdge"))
    };
    // Two copies, each with a blank back, on A4 and without a break page.
    assert_eq!(print(&Options::default(), None), (Some(2), 1, 4, sheets_of(Paper::A4), true));
    assert_eq!(said.lock().unwrap().as_slice(), ["**P has a message from Memo: Loadblue paper."]);
    // The request comes first.
    let asked = Options { two_sided: Some(false), paper: Some(Paper::LETTER), ..Options::default() };
    assert_eq!(print(&asked, Some(1)), (Some(1), 1, 1, sheets_of(Paper::LETTER), false));
}

/// A sheet as a PDF gives its size.
fn sheets_of(p: Paper) -> String {
    let b = crate::print::pdf::write_sheets("", &[crate::print::pdf::Sheet { paper: p, page: &crate::print::Page::Text { lines: Vec::new(), cpi: 10.0, lpi: 6.0 }, text: &[] }], Plex::Simplex);
    sheets(&String::from_utf8_lossy(&b))[0].to_string()
}

/// Two pages: "Hello" and "there" an inch and more from the left, with no
/// space between them but the room, and one word a page later.
fn words() -> Vec<u8> {
    use crate::print::interpress::{op::*, writer::Master};
    const INCH: f64 = 0.0254;
    let font = |m: Master| m.id("Xerox").id("XC1-1-1").id("Modern").n(3).op(MAKEVEC).op(FINDFONT).real(INCH / 6.0).op(SCALE).op(MODIFYFONT).n(0).op(FSET).n(0).op(SETFONT);
    let word = |m: Master, x: f64, s: &str| m.real(x * INCH).real(10.0 * INCH).op(SETXY).string(s).op(SHOW);
    let m = Master::new().op(BEGIN).op(LBRACE).op(RBRACE);
    let m = word(word(font(m.op(LBRACE)), 1.0, "Hello"), 1.5, "there").op(RBRACE);
    word(font(m.op(LBRACE)), 1.0, "Again").op(RBRACE).op(END).0
}

#[test]
fn a_document_says_the_same_waiting_as_printed_and_its_pdf_keeps_it() {
    let s = spooler("text");
    s.add_printer("P:D:O").unwrap();
    s.change("P:D:O", |x| (x.banner, x.error_page) = (Banner::Suppressed, ErrorPage::Suppressed)).unwrap();
    let id = s.submit("P:D:O", &words(), "Words", "x", 1).unwrap();
    let document = || s.document(id).unwrap().unwrap();
    let said = |page| s.document_text(&document(), page).unwrap();
    let plain = |t: &crate::print::text::Texts| t.texts.iter().map(|p| p.iter().map(|l| l.text.clone()).collect::<Vec<_>>()).collect::<Vec<_>>();
    let waiting = said(1);
    assert_eq!((waiting.pages.len(), plain(&waiting)), (2, vec![vec!["Hello there".to_string()], vec!["Again".to_string()]]));
    let line = waiting.texts[0][0].clone();
    assert_eq!((line.at, line.toward, line.size.round()), ((72.0, 72.0), (1.0, 0.0), 12.0));
    for model in [Model::Laser4045, Model::TrueColor] {
        s.set_model("P:D:O", model).unwrap();
        let id = s.submit("P:D:O", &words(), "Words", "x", 1).unwrap();
        s.print(&s.document(id).unwrap().unwrap()).unwrap();
        let printed = s.document_text(&s.document(id).unwrap().unwrap(), 1).unwrap();
        assert_eq!(plain(&printed), plain(&waiting), "{model:?}");
        let near = |a: &(f32, f32), b: &(f32, f32)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
        assert!(printed.pages.len() == 2 && printed.pages.iter().zip(&waiting.pages).all(|(a, b)| near(a, b)), "{:?} {:?}", printed.pages, waiting.pages);
        let read = &printed.texts[0][0];
        assert!((read.at.0 - line.at.0).abs() < 0.02 && (read.at.1 - line.at.1).abs() < 0.02, "{read:?}");
        assert!(read.ends.iter().zip(&line.ends).all(|(a, b)| (a - b).abs() < 0.1), "{read:?} {line:?}");
    }
    assert_eq!(plain(&said(2)), [["Again"]]);
    assert!([0, 3].iter().all(|n| matches!(s.document_text(&document(), *n), Err(NoPreview::Missing))));
    let held = queued(&s, "Secret", &Options { release_key: Some(5), ..Options::default() });
    assert!(matches!(s.document_text(&s.document(held).unwrap().unwrap(), 1), Err(NoPreview::Held)));
}

#[test]
fn a_page_looked_at_closely_has_every_dot_of_the_printers() {
    let s = spooler("fine");
    s.add_printer("P:D:O").unwrap();
    let id = queued(&s, "Square", &Options::default());
    let look = || size(&s.preview_document(&s.document(id).unwrap().unwrap(), 1, Fineness::Printer).unwrap().png);
    assert_eq!(look(), (2550, 3300));
    s.change("P:D:O", |x| x.banner = Banner::Suppressed).unwrap();
    s.print(&s.document(id).unwrap().unwrap()).unwrap();
    assert_eq!(look().1, 3300);
}
