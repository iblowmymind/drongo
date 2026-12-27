use super::*;
use crate::xns::courier::give_bulk;

fn service(tag: &str) -> Arc<Service> {
    let d = std::env::temp_dir().join(format!("drongo-printing-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let spooler = Spooler::open(&d, Arc::new(crate::prefix::secret::Sealer::from_key([7; 32]))).unwrap();
    spooler.add_printer("Dover:Drongo:Xerox").unwrap();
    Arc::new(Service::new(spooler, "Dover:Drongo:Xerox".into()))
}

/// Print [immediate source, [printObjectName], [copyCount 2]].
fn print_args(name: &str) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(1);
    w.word(1).word(0).string(name);
    w.word(1).word(3).word(2);
    w.done()
}

fn words(b: &[u8]) -> Vec<u16> {
    b.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect()
}

#[test]
fn print_queues_the_master_and_its_request_status_says_pending() {
    let s = service("print");
    let taking = s.call(CanvasPixels::AsSent, Shift::NONE, 3, 0, &print_args("Memo"));
    let Outcome::Return(id) = give_bulk(taking, b"Interpress/Xerox/3.0 ") else { panic!("no request ID") };
    assert_eq!(id.len(), 10);
    let queued = s.spooler.documents("Dover:Drongo:Xerox", false).unwrap();
    assert_eq!((queued[0].name.as_str(), queued[0].copies), ("Memo", Some(2)));
    let Outcome::Return(st) = s.call(CanvasPixels::AsSent, Shift::NONE, 3, 2, &id) else { panic!("status") };
    // [status pending, statusMessage "Service Status: started.  "].
    let text = "Service Status: started.  ";
    let mut want = vec![2, 0, 0, 1, text.len() as u16];
    want.extend(words(text.as_bytes()));
    assert_eq!(words(&st), want);
}

#[test]
fn a_canceled_request_says_when_it_finished() {
    let s = service("finished");
    let taking = s.call(CanvasPixels::AsSent, Shift::NONE, 3, 0, &print_args("Memo"));
    let Outcome::Return(id) = give_bulk(taking, b"Interpress/Xerox/3.0 ") else { panic!("no request ID") };
    let doc = s.spooler.documents("Dover:Drongo:Xerox", false).unwrap()[0].id;
    let status = |s: &Arc<Service>| {
        let Outcome::Return(st) = s.call(CanvasPixels::AsSent, Shift::NONE, 3, 2, &id) else { panic!("status") };
        let w = words(&st);
        let n = w[4] as usize;
        (w[2], String::from_utf8(st[10..10 + n].to_vec()).unwrap())
    };
    s.spooler.cancel(doc).unwrap();
    let (code, message) = status(&s);
    assert_eq!(code, Status::Canceled as u16);
    assert!(message.starts_with("Completion Date: "), "{message}");
}

#[test]
fn a_service_without_its_printer_is_service_unavailable_not_medium_unavailable() {
    let s = Arc::new(Service::new(service("noprinter").spooler.clone(), "Nowhere:Drongo:Xerox".into()));
    assert!(matches!(s.call(CanvasPixels::AsSent, Shift::NONE, 3, 1, &[]), Outcome::Abort { error: 5, .. }));
}

#[test]
fn a_printer_that_stopped_queuing_refuses_print_with_spooling_disabled() {
    let s = service("stopped");
    s.spooler.set_queuing("Dover:Drongo:Xerox", &Switch::Stopped { by: "Tom".into(), reason: "Add toner".into() }).unwrap();
    assert!(matches!(s.call(CanvasPixels::AsSent, Shift::NONE, 3, 0, &print_args("Memo")), Outcome::Abort { error: 6, .. }));
    let Outcome::Return(st) = s.call(CanvasPixels::AsSent, Shift::NONE, 3, 3, &[]) else { panic!("status") };
    // [spooler disabled, formatter available, printer available, media [paper usLetter]].
    assert_eq!(words(&st), vec![4, 0, 2, 1, 0, 2, 0, 3, 1, 0, 1, 1]);
}

#[test]
fn printing_version_two_and_unknown_procedures_are_rejected_and_bad_arguments_never_panic() {
    let s = service("reject");
    assert!(matches!(s.call(CanvasPixels::AsSent, Shift::NONE, 2, 1, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 3, high: 3 })));
    assert!(matches!(s.call(CanvasPixels::AsSent, Shift::NONE, 3, 9, &[]), Outcome::Reject(Reject::NoSuchProcedure)));
    let mut seed = 7u32;
    for _ in 0..500 {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let len = (seed >> 8) as usize % 40;
        let args: Vec<u8> = (0..len).map(|i| (seed >> (i % 24)) as u8).collect();
        for p in 0..4 {
            let _ = s.call(CanvasPixels::AsSent, Shift::NONE, 3, p, &args);
        }
    }
}

/// Printing 3's option 7, releaseKey: 177777B (what GlobalView's
/// RemotePrinting always sends) is no key; any other holds the request.
#[test]
fn a_release_key_option_other_than_177777b_holds_the_request() {
    for (key, want) in [(0xffff, None), (0x1234, Some(0x1234))] {
        let mut w = Writer::default();
        w.word(1).word(0).string("Doc");
        w.word(1).word(7).word(key);
        let q = read_request(&mut Reader::new(&w.done())).unwrap().unwrap();
        assert_eq!(q.options.release_key, want);
    }
}

/// A mediumHint of a known paper size the printer doesn't have is
/// MediumUnavailable (4), as SDS 14 `NSPrintImpl.Print` answers; the
/// printer's own size is taken.
#[test]
fn a_medium_hint_for_paper_the_printer_lacks_is_medium_unavailable() {
    let s = service("medium");
    let call = |size: u16| {
        let mut w = Writer::default();
        w.word(1);
        w.word(1).word(0).string("Doc");
        w.word(1).word(5).word(0).word(1).word(size);
        s.call(CanvasPixels::AsSent, Shift::NONE, 3, 0, &w.done())
    };
    let Outcome::Abort { error, .. } = call(7) else { panic!("A4 on a Letter printer") };
    assert_eq!(error, 4);
    assert!(matches!(call(1), Outcome::ReceiveSpool(_)), "Letter is taken");
}

/// priorityHint: low 0 and high 2 are taken; any other value is normal,
/// as SDS 14 `NSPrintImpl.Print` maps it (0x66 low, 0x68 high, else 0x67
/// normal), not InvalidPrintParameters.
#[test]
fn a_priority_hint_other_than_low_or_high_is_normal() {
    for (hint, want) in [(0, Priority::Low), (1, Priority::Normal), (2, Priority::High), (3, Priority::Normal), (0xffff, Priority::Normal)] {
        let mut w = Writer::default();
        w.word(1).word(0).string("Doc");
        w.word(1).word(6).word(hint);
        let q = read_request(&mut Reader::new(&w.done())).unwrap().expect("taken");
        assert_eq!(q.options.priority, want, "hint {hint}");
    }
}

/// At most ten Print calls at once: SDS 14 `NSPrintImpl.IncrementClientCount`
/// answers the eleventh TooManyClients (9); a call's place is given back
/// when it ends, taken or abandoned.
#[test]
fn an_eleventh_print_under_way_is_too_many_clients() {
    let s = service("clients");
    let mut waiting: Vec<Outcome> = (0..10)
        .map(|_| match s.call(CanvasPixels::AsSent, Shift::NONE, 3, 0, &print_args("Doc")) {
            o @ Outcome::ReceiveSpool(_) => o,
            o => panic!("{o:?}"),
        })
        .collect();
    let Outcome::Abort { error, .. } = s.call(CanvasPixels::AsSent, Shift::NONE, 3, 0, &print_args("Doc")) else { panic!("an eleventh") };
    assert_eq!(error, 9);
    // One finishes, one is abandoned (its connection went): two places.
    let Outcome::Return(_) = give_bulk(waiting.pop().unwrap(), b"Interpress/Xerox/3.0 ") else { panic!("queued") };
    drop(waiting.pop());
    for _ in 0..2 {
        assert!(matches!(s.call(CanvasPixels::AsSent, Shift::NONE, 3, 0, &print_args("Doc")), Outcome::ReceiveSpool(_)));
    }
}

/// A held request (one with a release key) reads held (8) with no message,
/// as SDS 14 `NSPrintImpl.InternalGetRequestStatus` answers holding.
#[test]
fn a_held_request_reads_held_with_no_message() {
    let s = service("held");
    let mut w = Writer::default();
    w.word(1);
    w.word(1).word(0).string("Doc");
    w.word(1).word(7).word(0x1234);
    let taking = s.call(CanvasPixels::AsSent, Shift::NONE, 3, 0, &w.done());
    let Outcome::Return(id) = give_bulk(taking, b"Interpress/Xerox/3.0 ") else { panic!("no request ID") };
    let Outcome::Return(st) = s.call(CanvasPixels::AsSent, Shift::NONE, 3, 2, &id) else { panic!("status") };
    assert_eq!(words(&st), [2, 0, 8, 1, 0]);
}

/// A Formatting Print Service sends a document on with what its request
/// asked, not the copies alone: its target prints the same pages, at the
/// same priority, for the same sender, and its banner says when the
/// document was made.
#[test]
fn a_document_sent_on_to_a_target_keeps_what_its_request_asked() {
    let s = service("forwarded");
    let mut w = Writer::default();
    w.word(1);
    w.word(3).word(0).string("Memo").word(1).long(3_000_000_000).word(2).string("Tom Sawyer");
    w.word(7).word(1).string("Becky Thatcher").word(2).string("Read this first").word(3).word(4);
    w.word(4).word(2).word(5).word(6).word(2).word(8).bool(true).word(9).bool(true);
    let taking = s.call(CanvasPixels::AsSent, Shift::NONE, 3, 0, &w.done());
    assert!(matches!(give_bulk(taking, b"Interpress/Xerox/3.0 "), Outcome::Return(_)));
    let d = s.spooler.documents("Dover:Drongo:Xerox", false).unwrap().remove(0);
    let args = crate::xns::client::printing::print_args(&d);
    let mut r = Reader::new(&args);
    r.bulk().unwrap();
    let q = read_request(&mut r).unwrap().unwrap();
    assert_eq!((q.name.as_str(), q.sender.as_str(), q.copies), ("Memo", "Tom Sawyer", Some(4)));
    assert_eq!(q.options, d.options);
    let o = q.options;
    assert_eq!(o.created, Some(3_000_000_000));
    assert_eq!((o.recipient.as_str(), o.message.as_str(), o.pages, o.priority, o.staple, o.two_sided), ("Becky Thatcher", "Read this first", Some((2, 5)), Priority::High, true, Some(true)));
}

#[test]
fn a_target_s_refusals_are_named_by_the_errors_this_service_gives() {
    use crate::print::spooler::forwarding_text;
    use crate::xns::client::printing::Failure;
    assert_eq!(forwarding_text(&Failure::Remote(MEDIUM_UNAVAILABLE)), "Requested paper size unavailable.");
    assert_eq!(forwarding_text(&Failure::Remote(SERVICE_UNAVAILABLE)), "Target Print Service unavailable.");
    assert_eq!(Failure::Remote(MEDIUM_UNAVAILABLE).text(), "medium unavailable");
    assert_eq!(Failure::Remote(SERVICE_UNAVAILABLE).text(), "service unavailable");
}

/// Print [immediate source, [], [mediumHint paper]].
fn on_paper(paper: &[u16]) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(1).word(0).word(1).word(5).word(0);
    for &x in paper {
        w.word(x);
    }
    w.done()
}

#[test]
fn a_printer_lists_every_paper_it_holds_and_a_request_prints_on_the_one_it_asks_for() {
    let s = service("papers");
    let p = "Dover:Drongo:Xerox";
    let own = Paper::other(100.0, 215.9).unwrap();
    s.spooler.change(p, |x| x.papers = vec![Paper::A4, own]).unwrap();
    let Outcome::Return(r) = s.call(CanvasPixels::AsSent, Shift::NONE, 3, 1, &[]) else { panic!("properties") };
    // [media [usLetter, a4, other 100 by 216], staple FALSE, twoSided TRUE].
    assert_eq!(words(&r), [3, 0, 3, 0, 1, 1, 0, 1, 7, 0, 2, 100, 216, 1, 0, 2, 1]);
    let asked = |paper: &[u16]| {
        let taking = s.call(CanvasPixels::AsSent, Shift::NONE, 3, 0, &on_paper(paper));
        if !matches!(taking, Outcome::ReceiveSpool(_)) {
            return None;
        }
        assert!(matches!(give_bulk(taking, b"Interpress/Xerox/3.0 "), Outcome::Return(_)));
        Some(s.spooler.documents(p, false).unwrap().pop().unwrap().options.paper)
    };
    assert_eq!(asked(&[1, 7]), Some(Some(Paper::A4)));
    assert_eq!(asked(&[2, 100, 216]).unwrap().map(|p| p.code()), Some("100x215.9".into()));
    assert_eq!(asked(&[0]), Some(None));
    assert_eq!(asked(&[1, 2]), None, "a known size it doesn't hold is refused");
}

/// A master has no limit in memory: one over 64 MB is printed, as SDS 14
/// writes it to the spool as it comes.
#[test]
fn a_master_over_64_mb_is_queued_whole() {
    use crate::xns::courier::{call_over_session, Call, Dispatch, MAX_BULK};
    struct Printing(Arc<Service>);
    impl Dispatch for Printing {
        fn call(&self, c: &Call) -> Outcome {
            self.0.call(CanvasPixels::AsSent, Shift::NONE, c.version, c.procedure, &c.args)
        }
    }
    let s = service("large");
    let total = MAX_BULK as u64 + (1 << 20) + 3;
    let got = call_over_session(&Call { tid: 1, program: PROGRAM, version: 3, procedure: 0, args: print_args("Large") }, Some(total), &Printing(s.clone()));
    assert_eq!(got.kind, 2, "Print returns: {:?}", got.reply);
    let d = s.spooler.documents("Dover:Drongo:Xerox", false).unwrap().pop().unwrap();
    assert_eq!(std::fs::metadata(s.spooler.spool_file(&d)).unwrap().len(), total);
}

#[test]
fn a_request_from_a_workstation_with_a_clock_offset_is_dated_by_its_clock() {
    let s = service("star-clock");
    let star = Shift::seconds(-10_227 * 86_400);
    // [immediate source, [printObjectName "Memo", printObjectCreateDate], []].
    let created: u32 = 866_246_400 + 2_177_452_800;
    let args = Writer::default().word(1).word(2).word(0).string("Memo").word(1).long(created).word(0).done();
    let Outcome::Return(id) = give_bulk(s.call(CanvasPixels::AsSent, star, 3, 0, &args), b"Interpress/Xerox/3.0 ") else { panic!("no request ID") };
    let doc = s.spooler.documents("Dover:Drongo:Xerox", false).unwrap().remove(0);
    assert_eq!(doc.options.clock, star, "for the banner");
    assert_eq!(doc.options.created, Some(created + 10_227 * 86_400));
    assert!((doc.submitted - crate::store::now_unix()).abs() < 60, "kept by the server's clock");
    s.spooler.cancel(doc.id).unwrap();
    let message = |clock| {
        let Outcome::Return(st) = s.call(CanvasPixels::AsSent, clock, 3, 2, &id) else { panic!("status") };
        String::from_utf8_lossy(&st[10..]).into_owned()
    };
    let now = crate::store::now_unix();
    let day = |unix| crate::exec::format::kept_date(unix)[..9].to_string();
    assert!(message(Shift::NONE).contains(&day(now)), "{}", message(Shift::NONE));
    assert!(message(star).contains(&day(star.unix_out(now))), "{}", message(star));
}
