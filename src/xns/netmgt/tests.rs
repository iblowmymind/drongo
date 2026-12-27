use super::*;
use crate::prefix::profile::{NETWORK, SERVER};
use crate::prefix::Prefix;
use crate::server::Server;
use crate::xns::courier::Reader;
use std::sync::Arc;

/// A context started at `started`, `now` a minute later, answering
/// `programs`.
fn cx(started: i64, programs: &[Exported]) -> Context<'_> {
    Context { started, now: started + 60, clock: crate::time::Shift::NONE, programs, host: None }
}

/// A server with two Executives, Ann logged on to the second, the File
/// Service started and the Mail Service stopped; it keeps what is shown
/// on its console.
#[derive(Default)]
struct Fake(std::sync::Mutex<Vec<String>>);

impl Host for Fake {
    fn console(&self, text: &str) {
        self.0.lock().unwrap().push(text.to_string());
    }
    fn executives(&self) -> Vec<Option<LoggedOn>> {
        vec![None, Some(LoggedOn { name: "Ann:Drongo:Xerox".into(), enabled: true })]
    }
    fn services(&self) -> Vec<Listed> {
        [(Service::File, true), (Service::Mail, false)].map(|(service, started)| Listed { service, name: "Svc".into(), started }).to_vec()
    }
    fn logged_on(&self) -> Option<String> {
        Some("Ann:Drongo:Xerox".into())
    }
}

fn with<'a>(host: &'a Fake) -> Context<'a> {
    Context { host: Some(host), ..cx(0, &[]) }
}

fn string_arg(s: &str) -> Vec<u8> {
    Writer::default().string(s).done()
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
    through_services_with(s, procedure, Vec::new())
}

fn through_services_with(s: &crate::services::Services, procedure: u16, args: Vec<u8>) -> Outcome {
    use crate::xns::courier::{Call, Dispatch};
    let x = crate::xns::Xns::for_services(s).unwrap();
    x.programs.call(&Call { tid: 0, program: PROGRAM, version: VERSION, procedure, args })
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
    assert_eq!(numbers, [2, 127, 14, 10, 1500, 3, crate::xns::peers::PROGRAM, 30, 34], "Clearinghouse, CHAccessControl, Authentication, Filing, FilingSubset, GAP, what Drongo servers tell each other, Network Management, AsynMessages; no mail, printing, Librarian or Adobe");
    assert_eq!(listed[3], (10, 2, 6, "Filing".to_string()));
    assert_eq!(listed[7], (30, 0, 0, "Network Management".to_string()));
}

#[test]
fn procedure_18_shows_the_text_on_the_console() {
    let h = Fake::default();
    assert_eq!(call(&with(&h), VERSION, CONSOLE_MESSAGE, &string_arg("Back in five minutes")), Outcome::Return(Vec::new()));
    assert_eq!(*h.0.lock().unwrap(), ["Back in five minutes"]);
    assert_eq!(call(&cx(0, &[]), VERSION, CONSOLE_MESSAGE, &string_arg("nobody")), Outcome::Return(Vec::new()), "no Executive: nowhere to show it, no error");
    assert_eq!(call(&with(&h), VERSION, CONSOLE_MESSAGE, &[]), Outcome::Reject(Reject::InvalidArguments));
}

#[test]
fn procedures_21_to_24_raise_error_4_without_an_executive() {
    for p in [EXECUTIVE_SESSIONS, SERVICES, RUNS_KIND, LOGGED_ON_USER] {
        assert_eq!(call(&cx(0, &[]), VERSION, p, &[0, 1]), Outcome::Abort { error: 4, args: vec![0, 1] }, "procedure {p}");
    }
}

#[test]
fn procedure_21_lists_the_open_executives_with_who_is_logged_on() {
    let h = Fake::default();
    let r = returned(call(&with(&h), VERSION, EXECUTIVE_SESSIONS, &[]));
    let mut r = Reader::new(&r);
    assert_eq!(r.word().unwrap(), 2);
    let session = |r: &mut Reader| ((0..3).map(|_| r.word().unwrap()).collect::<Vec<_>>(), (0..3).map(|_| r.string().unwrap()).collect::<Vec<_>>());
    assert_eq!(session(&mut r), (vec![0, 0, 0], vec![String::new(), String::new(), String::new()]), "nobody logged on: an empty Name");
    assert_eq!(session(&mut r), (vec![1, 1, 1], vec!["Xerox".to_string(), "Drongo".into(), "Ann".into()]), "a Name, organization first");
    assert!(r.rest().is_empty());
}

/// `NetMgtServiceImplE` entry 3 with what the Clearinghouse Service gives
/// it (`ChSvcTop` entries 100, 92 and 82): its object's name, "CHS", 46 and
/// 10021, when it was made, and Show Status's state.
#[test]
fn procedure_22_lists_the_services_run_by_name_acronym_kind_and_state() {
    let h = Fake::default();
    let r = returned(call(&with(&h), VERSION, SERVICES, &[]));
    let mut r = Reader::new(&r);
    assert_eq!(r.word().unwrap(), 2);
    let made = xerox_time(build_time(0));
    for (acronym, kind, property, made, state) in [("FS", UNREGISTERED, 0, 0, 1), ("MS", 50, 10004, made, 3)] {
        assert_eq!((r.string().unwrap(), r.string().unwrap()), ("Svc".to_string(), acronym.to_string()));
        assert_eq!((r.word().unwrap(), r.long().unwrap()), (kind, property));
        assert_eq!((r.word().unwrap(), r.word().unwrap()), (made as u16, (made >> 16) as u16), "low word first");
        assert_eq!((r.bool().unwrap(), r.word().unwrap(), r.string().unwrap()), (true, state, String::new()));
    }
    assert!(r.rest().is_empty());
}

#[test]
fn procedure_23_says_whether_a_service_of_a_kind_runs() {
    let h = Fake::default();
    let runs = |kind: u16| returned(call(&with(&h), VERSION, RUNS_KIND, &kind.to_be_bytes()));
    assert_eq!(runs(50), [0, 1], "the Mail Service, stopped or not");
    assert_eq!(runs(46), [0, 0], "no Clearinghouse Service");
    assert_eq!(runs(UNREGISTERED), [0, 0], "only what registered is looked at");
    assert_eq!(call(&with(&h), VERSION, RUNS_KIND, &[]), Outcome::Reject(Reject::InvalidArguments));
}

#[test]
fn procedure_24_answers_the_user_logged_on_at_the_executive() {
    let h = Fake::default();
    let r = returned(call(&with(&h), VERSION, LOGGED_ON_USER, &[]));
    let mut r = Reader::new(&r);
    assert_eq!((0..3).map(|_| r.string().unwrap()).collect::<Vec<_>>(), ["Xerox", "Drongo", "Ann"]);
    assert!(r.rest().is_empty());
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
        assert_eq!((r.string().unwrap(), r.word().unwrap()), (String::new(), 0));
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

#[test]
fn a_servers_executives_services_and_log_answer_network_management() {
    let a = server("exec", "00-00-AA-00-00-2A", None);
    let remote = a.executive_opened("10.0.0.9:4000".into());
    remote.set_user(Some(crate::exec::User { name: "Bob:Drongo:Xerox".into(), admin: false, key: None }), false);
    let local = a.executive_opened(crate::server::LOCAL.into());
    let services = a.services_now();

    let user = || {
        let r = returned(through_services(&services, LOGGED_ON_USER));
        let mut r = Reader::new(&r);
        (0..3).map(|_| r.string().unwrap()).collect::<Vec<_>>()
    };
    assert_eq!(user(), ["Xerox", "Drongo", "Bob"], "nobody at the local Executive: the remote one's user");
    local.set_user(Some(crate::exec::User { name: "Ann:Drongo:Xerox".into(), admin: true, key: None }), true);
    assert_eq!(user(), ["Xerox", "Drongo", "Ann"], "the local Executive's user first");

    let r = returned(through_services(&services, EXECUTIVE_SESSIONS));
    assert_eq!(u16::from_be_bytes([r[0], r[1]]), 2, "both open Executives");
    local.close();
    let r = returned(through_services(&services, EXECUTIVE_SESSIONS));
    assert_eq!(u16::from_be_bytes([r[0], r[1]]), 1, "a closed one is not listed");

    let r = returned(through_services(&services, SERVICES));
    let mut r = Reader::new(&r);
    let mut listed = Vec::new();
    for _ in 0..r.word().unwrap() {
        let (name, acronym) = (r.string().unwrap(), r.string().unwrap());
        let _ = (r.word(), r.long(), r.long(), r.word());
        let state = r.word().unwrap();
        r.string().unwrap();
        listed.push((name, acronym, state));
    }
    let object = a.name().split(':').next().unwrap().to_string();
    let run: Vec<(String, String, u16)> = a.contexts().into_iter().map(|s| (object.clone(), s.acronym().to_string(), if a.state(s) == Some(crate::server::Run::Started) { STARTED } else { STOPPED })).collect();
    assert!(!run.is_empty(), "the test server runs services");
    assert_eq!(listed, run);

    assert_eq!(through_services_with(&services, CONSOLE_MESSAGE, Writer::default().string("Shutting down at noon").done()), Outcome::Return(Vec::new()));
    let logged: Vec<(String, String)> = {
        let c = a.prefix.config.lock();
        let mut q = c.prepare("SELECT source, message FROM log ORDER BY id DESC LIMIT 1").unwrap();
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().flatten().collect()
    };
    assert_eq!(logged, [("Network Management".to_string(), "Shutting down at noon".to_string())], "Show Server Log shows it");
}

#[test]
fn a_workstation_with_a_clock_offset_is_told_the_times_by_it() {
    let cx = Context { clock: crate::time::Shift::seconds(-86_400), ..cx(1_000_000, &[]) };
    let Outcome::Return(r) = call(&cx, VERSION, TIMES, &[]) else { panic!("procedure 1 returns") };
    let mut r = Reader::new(&r);
    assert_eq!((r.long().unwrap(), r.long().unwrap()), (xerox_time(1_000_000 - 86_400), xerox_time(1_000_060 - 86_400)));
}
