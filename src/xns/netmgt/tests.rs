use super::*;
use crate::prefix::profile::{NETWORK, SERVER};
use crate::prefix::Prefix;
use crate::server::Server;
use crate::xns::courier::Reader;
use std::sync::Arc;

/// A context started at `started`, `now` a minute later, answering
/// `programs`.
fn cx(started: i64, programs: &[Exported]) -> Context<'_> {
    Context { started, now: started + 60, programs }
}

fn returned(o: Outcome) -> Vec<u8> {
    match o {
        Outcome::Return(r) => r,
        other => panic!("not a return: {other:?}"),
    }
}

#[test]
fn procedure_1_answers_the_boot_time_then_the_current_time_in_xerox_time() {
    let Outcome::Return(r) = call(&cx(1_000_000, &[]), VERSION, TIMES, &[]) else { panic!("procedure 1 returns") };
    let mut r = Reader::new(&r);
    assert_eq!(r.long().unwrap(), (1_000_000 + XEROX_EPOCH) as u32);
    assert_eq!(r.long().unwrap(), (1_000_060 + XEROX_EPOCH) as u32);
    assert!(r.rest().is_empty());
}

#[test]
fn procedures_drongo_does_not_serve_and_other_versions_are_rejected() {
    let c = cx(0, &[]);
    assert_eq!(call(&c, VERSION, 0, &[]), Outcome::Reject(Reject::NoSuchProcedure));
    for p in [9, 10, 11, 12, 13, 14, 15, 16, 17, 19, 20, 25, 31, 32, 39] {
        assert_eq!(call(&c, VERSION, p, &[0; 40]), Outcome::Reject(Reject::NoSuchProcedure), "procedure {p}");
    }
    assert_eq!(call(&c, 1, TIMES, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 0, high: 0 }));
}

#[test]
fn procedure_3_answers_real_memory_in_k_words_rounded_up_to_64k_words() {
    assert_eq!(memory_kwords(Some(1 << 20)), 512, "1 MB is 512K words");
    assert_eq!(memory_kwords(Some((1 << 20) + 512)), 576, "a page more is the next 64K-word step");
    assert_eq!(memory_kwords(Some(1)), 64);
    assert_eq!(memory_kwords(Some(16 << 30)), MEMORY_CAP, "a modern host is past a CARDINAL");
    assert_eq!(memory_kwords(None), MEMORY_CAP);
    let r = returned(call(&cx(0, &[]), VERSION, MEMORY_SIZE, &[]));
    assert_eq!(r.len(), 2, "one CARDINAL");
    assert_eq!(u16::from_be_bytes([r[0], r[1]]) % 64, 0);
}

#[test]
fn procedure_4_answers_the_version_record_in_the_services_layout() {
    let r = returned(call(&cx(1_000_000, &[]), VERSION, SOFTWARE_VERSION, &[]));
    let mut r = Reader::new(&r);
    assert_eq!((r.word().unwrap(), r.word().unwrap()), (2, 3));
    assert_eq!(r.string().unwrap(), format!("Drongo Version {}", env!("CARGO_PKG_VERSION")));
    assert_eq!(r.long().unwrap(), 0x7E05_9280, "the null time");
    assert_eq!(r.long().unwrap(), (1_000_000 + XEROX_EPOCH) as u32, "the start time procedure 1 gives");
    assert!(r.rest().is_empty());
}

#[test]
fn procedure_5_lists_the_courier_programs_the_server_answers() {
    let list = [Exported { program: 2, low: 2, high: 3, name: "Clearinghouse" }, Exported { program: PROGRAM, low: 0, high: 0, name: "Network Management" }];
    let r = returned(call(&cx(0, &list), VERSION, PROGRAMS, &[]));
    let mut r = Reader::new(&r);
    assert_eq!(r.word().unwrap(), 2);
    for (program, low, high, name) in [(2, 2, 3, "Clearinghouse"), (30, 0, 0, "Network Management")] {
        assert_eq!((r.long().unwrap(), r.word().unwrap(), r.word().unwrap()), (program, low, high));
        assert_eq!(r.string().unwrap(), name);
        assert_eq!(r.long().unwrap(), 0);
    }
    assert!(r.rest().is_empty());
}

/// Network Management's call `procedure` answered by the services `s`
/// put on the network.
fn through_services(s: &crate::services::Services, procedure: u16) -> Outcome {
    use crate::xns::courier::{Call, Dispatch};
    let x = crate::xns::Xns::for_services(s).unwrap();
    x.programs.call(&Call { tid: 0, program: PROGRAM, version: VERSION, procedure, args: Vec::new() })
}

#[test]
fn procedure_5_lists_what_the_server_dispatches() {
    let s = crate::services::Services { clearinghouse: true, xns_filing: true, ..Default::default() };
    let r = returned(through_services(&s, PROGRAMS));
    let mut r = Reader::new(&r);
    let mut listed = Vec::new();
    for _ in 0..r.word().unwrap() {
        let (program, low, high, name, _) = (r.long().unwrap(), r.word().unwrap(), r.word().unwrap(), r.string().unwrap(), r.long().unwrap());
        listed.push((program, low, high, name));
    }
    let numbers: Vec<u32> = listed.iter().map(|l| l.0).collect();
    assert_eq!(numbers, [2, 127, 14, 10, 3, 30], "Clearinghouse, CHAccessControl, Authentication, Filing, GAP, Network Management; no mail, printing, Librarian or Adobe");
    assert_eq!(listed[3], (10, 4, 6, "Filing".to_string()));
    assert_eq!(listed[5], (30, 0, 0, "Network Management".to_string()));
}

#[test]
fn procedures_6_to_8_answer_as_a_diskless_server() {
    let c = cx(0, &[]);
    assert_eq!(returned(call(&c, VERSION, NEXT_DRIVE, &[0xFF, 0xFF, 0, 0])), [0, 0, 0xFF, 0xFF], "no drive after the first index");
    let volume = returned(call(&c, VERSION, NEXT_VOLUME, &[0; 10]));
    assert_eq!(volume, [0; 24], "the 13-word record all zero (12 words on the wire, the empty label one): no volume, a null ID");
    let boot = returned(call(&c, VERSION, NEXT_BOOT_FILES, &[0; 10]));
    let mut r = Reader::new(&boot);
    assert_eq!((0..5).map(|_| r.word().unwrap()).collect::<Vec<_>>(), [0; 5], "a null next volume");
    for _ in 0..4 {
        assert_eq!((r.string().unwrap(), r.word().unwrap(), r.word().unwrap()), (String::new(), 0, 0));
    }
    assert!(r.rest().is_empty());
    for p in [NEXT_DRIVE, NEXT_VOLUME, NEXT_BOOT_FILES] {
        assert_eq!(call(&c, VERSION, p, &[0, 0]), Outcome::Reject(Reject::InvalidArguments), "procedure {p} without its arguments");
    }
}

fn server(tag: &str, processor: &str, hub: Option<&str>) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-netmgt-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    match hub {
        Some(addr) => {
            p.set(NETWORK, "Attachment", "Join NetHub").unwrap();
            p.set(NETWORK, "NetHub Address", addr).unwrap();
        }
        None => p.set(NETWORK, "NetHub Address", "127.0.0.1:0").unwrap(),
    }
    p.set(SERVER, "Network Number", "1").unwrap();
    p.set(SERVER, "Processor Number", processor).unwrap();
    Server::start(p).unwrap()
}

#[test]
fn a_server_monitor_polls_another_server_for_its_boot_time() {
    let a = server("a", "00-00-AA-00-00-1A", None);
    let attachment = a.attachment();
    let hub = attachment.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap();
    let b = server("b", "00-00-AA-00-00-1B", Some(hub));
    let watched = crate::sms::Watched { name: "B:Drongo:Xerox".into(), net: 1, host: [0, 0, 0xAA, 0, 0, 0x1B], rate: 1 };
    assert_eq!(a.poll(&watched), Some(b.started));
    let nobody = crate::sms::Watched { host: [0, 0, 0xAA, 0, 0, 0x1C], ..watched };
    assert_eq!(a.poll(&nobody), None, "a server that is not there does not answer");
}
