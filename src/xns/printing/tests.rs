use super::*;

fn service(tag: &str) -> Arc<Service> {
    let d = std::env::temp_dir().join(format!("drongo-printing-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let spooler = Spooler::open(&d).unwrap();
    spooler.add_printer("Dover:Drongo:Xerox").unwrap();
    Arc::new(Service { spooler, printer: "Dover:Drongo:Xerox".into() })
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
    let Outcome::ReceiveBulk(f) = s.call(3, 0, &print_args("Memo")) else { panic!("print takes bulk data") };
    let Outcome::Return(id) = (f.0)(Ok(b"Interpress/Xerox/3.0 ".to_vec())) else { panic!("no request ID") };
    assert_eq!(id.len(), 10);
    let queued = s.spooler.documents("Dover:Drongo:Xerox", false).unwrap();
    assert_eq!((queued[0].name.as_str(), queued[0].copies), ("Memo", 2));
    let Outcome::Return(st) = s.call(3, 2, &id) else { panic!("status") };
    // [status pending, statusMessage ""].
    assert_eq!(words(&st), vec![2, 0, 0, 1, 0]);
}

#[test]
fn a_printer_that_stopped_queuing_refuses_print_with_spooling_disabled() {
    let s = service("stopped");
    s.spooler.set_queuing("Dover:Drongo:Xerox", &Switch::Stopped { by: "Tom".into(), reason: "Add toner".into() }).unwrap();
    assert!(matches!(s.call(3, 0, &print_args("Memo")), Outcome::Abort { error: 6, .. }));
    let Outcome::Return(st) = s.call(3, 3, &[]) else { panic!("status") };
    // [spooler disabled, formatter available, printer available, media [paper usLetter]].
    assert_eq!(words(&st), vec![4, 0, 2, 1, 0, 2, 0, 3, 1, 0, 1, 1]);
}

#[test]
fn printing_version_two_and_unknown_procedures_are_rejected_and_bad_arguments_never_panic() {
    let s = service("reject");
    assert!(matches!(s.call(2, 1, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 3, high: 3 })));
    assert!(matches!(s.call(3, 9, &[]), Outcome::Reject(Reject::NoSuchProcedure)));
    let mut seed = 7u32;
    for _ in 0..500 {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let len = (seed >> 8) as usize % 40;
        let args: Vec<u8> = (0..len).map(|i| (seed >> (i % 24)) as u8).collect();
        for p in 0..4 {
            let _ = s.call(3, p, &args);
        }
    }
}
