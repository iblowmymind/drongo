use super::*;
use crate::xns::clearinghouse::tests::{agent, directory};
use crate::xns::courier::{Call, Dispatch};
use std::sync::Arc;

fn at(host: u8) -> Addr {
    Addr { net: [0, 0, 0, 1], host: [0, 0, 0xAA, 0, 0, host], socket: 0x4123 }
}

/// What a Server Monitor sends: its name, privileged 3 (ignored), and its
/// own Courier address.
fn monitor(host: u8) -> Recipient {
    let n = Name::new(&format!("Monitor{host}"), "Dunnock", "Xerox");
    Recipient { name: n.clone(), privileged: 3, server_name: n, address: Addr { socket: 5, ..at(host) } }
}

fn args(user: &str, password: &str, entity: Option<u16>, r: Option<&Recipient>) -> Vec<u8> {
    let mut w = Writer::default();
    agent(&mut w, user, password);
    if let Some(e) = entity {
        w.word(e);
    }
    if let Some(r) = r {
        write_recipient(&mut w, r);
    }
    w.done()
}

fn abort(error: u16, problem: u16) -> Outcome {
    Outcome::Abort { error, args: Writer::default().word(problem).done() }
}

/// ListRecipients as nobody: the recipients, after an empty verifier.
fn listed(dir: &Directory, store: &Store, entity: u16) -> Result<Vec<Recipient>, Outcome> {
    match call(dir, store, None, VERSION, RECIPIENTS, &args("", "", Some(entity), None)) {
        Outcome::Return(b) => {
            let mut r = Reader::new(&b);
            assert!(r.words().unwrap().is_empty(), "no verifier for nobody");
            let n = r.word().unwrap();
            Ok((0..n).map(|_| read_recipient(&mut r).unwrap()).collect())
        }
        other => Err(other),
    }
}

#[test]
fn register_takes_the_callers_address_and_sets_privileged_by_the_administrator_check() {
    let (dir, store) = (directory(), Store::memory().unwrap());
    // Tom Sawyer administers the domain; John Smith does not.
    assert_eq!(call(&dir, &store, Some(at(1)), VERSION, REGISTER, &args("Tom Sawyer", "fence", Some(2), Some(&monitor(9)))), Outcome::Return(Vec::new()));
    assert_eq!(call(&dir, &store, Some(at(2)), VERSION, REGISTER, &args("John Smith", "secret", Some(2), Some(&monitor(2)))), Outcome::Return(Vec::new()));
    let got = listed(&dir, &store, 2).unwrap();
    assert_eq!(got[1], Recipient { privileged: 1, address: Addr { socket: 5, ..at(1) }, ..monitor(9) }, "the connection's net and host, socket 5");
    assert_eq!(got[0], Recipient { privileged: 0, ..monitor(2) });
    let again = call(&dir, &store, Some(at(1)), VERSION, REGISTER, &args("Tom Sawyer", "fence", Some(2), Some(&monitor(1))));
    assert_eq!(again, abort(ESR_ERROR, Problem::AlreadyRegistered as u16));
}

#[test]
fn register_and_unregister_need_good_credentials() {
    let (dir, store) = (directory(), Store::memory().unwrap());
    let bad = call(&dir, &store, Some(at(1)), VERSION, REGISTER, &args("Tom Sawyer", "wrong", Some(2), Some(&monitor(1))));
    assert_eq!(bad, abort(ACCESS_ERROR, Access::CredentialsInvalid as u16));
    let nobody = call(&dir, &store, Some(at(1)), VERSION, REGISTER, &args("", "", Some(2), Some(&monitor(1))));
    assert_eq!(nobody, abort(ACCESS_ERROR, Access::CredentialsInvalid as u16));
    assert_eq!(call(&dir, &store, Some(at(1)), VERSION, REGISTER, &args("John Smith", "secret", Some(0), Some(&monitor(1)))), abort(ESR_ERROR, Problem::InvalidClientEntityId as u16));
    assert_eq!(call(&dir, &store, None, VERSION, REGISTER, &args("John Smith", "secret", Some(2), Some(&monitor(1)))), abort(ESR_ERROR, Problem::InvalidAddress as u16), "no caller's address to keep");
}

#[test]
fn unregister_is_for_the_recipients_own_host_or_an_administrator() {
    let (dir, store) = (directory(), Store::memory().unwrap());
    for h in [1, 2] {
        call(&dir, &store, Some(at(h)), VERSION, REGISTER, &args("John Smith", "secret", Some(2), Some(&monitor(h))));
    }
    let elsewhere = call(&dir, &store, Some(at(3)), VERSION, UNREGISTER, &args("John Smith", "secret", Some(2), Some(&monitor(1))));
    assert_eq!(elsewhere, abort(ACCESS_ERROR, Access::AccessRightsInsufficient as u16));
    assert_eq!(call(&dir, &store, Some(at(1)), VERSION, UNREGISTER, &args("John Smith", "secret", Some(2), Some(&monitor(1)))), Outcome::Return(Vec::new()), "from its own host");
    assert_eq!(call(&dir, &store, Some(at(3)), VERSION, UNREGISTER, &args("Tom Sawyer", "fence", Some(2), Some(&monitor(2)))), Outcome::Return(Vec::new()), "by an administrator");
    assert_eq!(call(&dir, &store, Some(at(1)), VERSION, UNREGISTER, &args("Tom Sawyer", "fence", Some(2), Some(&monitor(1)))), abort(ESR_ERROR, Problem::NoSuchEventRecipient as u16));
    assert_eq!(call(&dir, &store, Some(at(1)), VERSION, UNREGISTER, &args("Tom Sawyer", "fence", Some(4), Some(&monitor(1)))), abort(ESR_ERROR, Problem::NoSuchClientEntity as u16));
    assert!(listed(&dir, &store, 2).unwrap().is_empty());
}

/// `ESRRegisterServer` entry 7.
#[test]
fn a_server_takes_itself_off_the_recipients_without_credentials() {
    let (dir, store) = (directory(), Store::memory().unwrap());
    call(&dir, &store, Some(at(1)), VERSION, REGISTER, &args("John Smith", "secret", Some(2), Some(&monitor(1))));
    let bare = args("", "", Some(2), Some(&monitor(1)));
    assert_eq!(call(&dir, &store, Some(at(3)), VERSION, UNREGISTER, &bare), abort(ACCESS_ERROR, Access::CredentialsInvalid as u16), "another host does need them");
    assert_eq!(call(&dir, &store, Some(at(1)), VERSION, UNREGISTER, &bare), Outcome::Return(Vec::new()));
    let unknown = args("John Smith", "secret", Some(2), Some(&monitor(9)));
    assert_eq!(call(&dir, &store, Some(at(3)), VERSION, UNREGISTER, &unknown), abort(ACCESS_ERROR, Access::AccessRightsInsufficient as u16), "who may comes before what is there");
}

#[test]
fn the_lists_take_anyone_and_name_entities_event_types_and_recipients() {
    let (dir, store) = (directory(), Store::memory().unwrap());
    assert_eq!(listed(&dir, &store, 2), Err(abort(ESR_ERROR, Problem::NoSuchClientEntity as u16)));
    assert_eq!(listed(&dir, &store, 7), Err(abort(ESR_ERROR, Problem::InvalidClientEntityId as u16)));
    call(&dir, &store, Some(at(1)), VERSION, REGISTER, &args("John Smith", "secret", Some(2), Some(&monitor(1))));
    let Outcome::Return(b) = call(&dir, &store, None, VERSION, ENTITIES, &args("John Smith", "secret", None, None)) else { panic!("ListEntities returns") };
    assert_eq!(b, Writer::default().word(0).word(1).word(2).done(), "an empty verifier for simple credentials, then [2]");
    let Outcome::Return(b) = call(&dir, &store, None, VERSION, EVENT_TYPES, &args("", "", Some(2), None)) else { panic!("ListEventTypes returns") };
    assert_eq!(b, Writer::default().word(0).word(0).done(), "Drongo reports no event types");
    assert_eq!(call(&dir, &store, None, VERSION, EVENT_TYPES, &args("", "", Some(3), None)), abort(ESR_ERROR, Problem::NoSuchClientEntity as u16));
    assert_eq!(call(&dir, &store, None, VERSION, ENTITIES, &args("Tom Sawyer", "wrong", None, None)), abort(ACCESS_ERROR, Access::CredentialsInvalid as u16));
}

#[test]
fn other_procedures_and_versions_are_rejected() {
    let (dir, store) = (directory(), Store::memory().unwrap());
    assert_eq!(call(&dir, &store, None, VERSION, 5, &[]), Outcome::Reject(Reject::NoSuchProcedure));
    assert_eq!(call(&dir, &store, None, VERSION, 12, &[]), Outcome::Reject(Reject::NoSuchProcedure));
    assert_eq!(call(&dir, &store, None, 1, ENTITIES, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 0, high: 0 }));
}

#[test]
fn the_server_serves_program_139_with_the_connections_address() {
    let mut s = crate::services::Services {
        clearinghouse: true,
        xns_organization: "Xerox".into(),
        xns_domain: "Dunnock".into(),
        accounts: vec![crate::services::Account { on: true, user: "John Smith".into(), password: "secret".into() }],
        ..Default::default()
    };
    let without = crate::xns::Xns::for_services(&s).unwrap();
    let list = Call { tid: 1, program: REGISTRATION, version: VERSION, procedure: ENTITIES, args: args("", "", None, None) };
    assert_eq!(without.programs.call(&list), Outcome::Reject(Reject::NoSuchProgram), "no store, no program");
    let store = Arc::new(Store::memory().unwrap());
    s.esr = Some(store.clone());
    let x = crate::xns::Xns::for_services(&s).unwrap();
    let register = Call { tid: 2, program: REGISTRATION, version: VERSION, procedure: REGISTER, args: args("John Smith", "secret", Some(2), Some(&monitor(9))) };
    let caller = crate::xns::Caller { programs: x.programs.as_ref(), from: at(4), to: crate::SERVER_MAC };
    assert_eq!(caller.call(&register), Outcome::Return(Vec::new()));
    // Nobody administers this database yet (Genesis), so anyone is privileged.
    assert_eq!(store.recipients(2).unwrap(), vec![Recipient { privileged: 1, address: Addr { socket: 5, ..at(4) }, ..monitor(9) }]);
    assert!(matches!(caller.call(&list), Outcome::Return(_)));
}

/// Events that take every notice and keep it.
#[derive(Default)]
struct Notices(std::sync::Mutex<Vec<(Option<Addr>, String, String)>>);

impl crate::xns::Events for Notices {
    fn message(&self, _: Option<Addr>, _: &str, _: Option<&Name>) {}

    fn event_notice(&self, from: Option<Addr>, line: &str, short: &str) -> bool {
        self.0.lock().unwrap().push((from, line.to_string(), short.to_string()));
        true
    }
}

fn irs(state: u16) -> IrsChange {
    IrsChange { first: 1, time: crate::xns::netmgt::xerox_time(0), state, name: Name::new("Lark", "Dunnock", "Xerox"), circuit: "Palo Alto".into(), rest: [0, 1, 2, 3, 4], other: "x".into() }
}

fn report(entity: u16, code: u16, data: Vec<u16>) -> Vec<u8> {
    let mut w = Writer::default();
    Report { source: Name::new("Lark", "Dunnock", "Xerox"), time: 7, entity, code, data }.write(&mut w);
    w.done()
}

#[test]
fn an_irs_change_reads_back_and_makes_the_server_monitors_lines() {
    let c = irs(1);
    let words = c.write();
    let t = crate::xns::netmgt::xerox_time(0);
    assert_eq!(&words[..4], &[1, (t >> 16) as u16, t as u16, 1], "word 0, the time, the state");
    assert_eq!(IrsChange::read(&words).unwrap(), c);
    let when = crate::exec::format::local_date(0);
    assert_eq!(irs(0).lines(), (format!("Lark:Dunnock:Xerox {when}: IRS circuit \"Palo Alto\"--UP."), "Lark:Dunnock:Xerox: IRS circuit is UP.".to_string()));
    assert_eq!(irs(1).lines().1, "Lark:Dunnock:Xerox: IRS circuit is DOWN.");
    assert!(irs(7).lines().0.ends_with("--UNDEFINED."));
    assert_eq!(irs(7).lines().1, "Lark:Dunnock:Xerox: IRS circuit is DOWN.", "any state but 0 is down");
}

#[test]
fn notify_hands_an_irs_change_on_and_says_what_is_wrong_with_other_events() {
    let n = Notices::default();
    assert_eq!(notify(Some(&n), Some(at(1)), Shift::NONE, VERSION, NOTIFY, &report(2, 101, irs(0).write())), Outcome::Return(Vec::new()), "no results");
    let got = n.0.lock().unwrap().clone();
    assert_eq!(got, vec![(Some(at(1)), irs(0).lines().0, irs(0).lines().1)]);
    assert_eq!(notify(Some(&n), None, Shift::NONE, VERSION, NOTIFY, &report(2, 102, vec![])), abort(NOTIFY_ERROR, NotifyProblem::NoSuchEventType as u16));
    assert_eq!(notify(Some(&n), None, Shift::NONE, VERSION, NOTIFY, &report(3, 101, irs(0).write())), abort(NOTIFY_ERROR, NotifyProblem::NoSuchClientEntity as u16));
    assert_eq!(notify(Some(&n), None, Shift::NONE, VERSION, NOTIFY, &report(7, 101, vec![])), abort(NOTIFY_ERROR, NotifyProblem::InvalidClientEntityId as u16));
    assert_eq!(notify(Some(&n), None, Shift::NONE, VERSION, NOTIFY, &report(2, 0, vec![])), abort(NOTIFY_ERROR, NotifyProblem::InvalidEventTypeId as u16));
    assert_eq!(notify(Some(&n), None, Shift::NONE, VERSION, NOTIFY, &report(2, 101, vec![1, 2])), abort(NOTIFY_ERROR, NotifyProblem::Unreadable as u16));
    assert_eq!(notify(None, None, Shift::NONE, VERSION, NOTIFY, &report(2, 101, irs(0).write())), abort(NOTIFY_ERROR, NotifyProblem::NoSuchClientEntity as u16), "nobody here takes it");
    assert_eq!(notify(Some(&n), None, Shift::NONE, VERSION, 1, &[]), Outcome::Reject(Reject::NoSuchProcedure));
    assert_eq!(notify(Some(&n), None, Shift::NONE, 1, NOTIFY, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 0, high: 0 }));
}

#[test]
fn the_server_serves_program_140() {
    let n = Arc::new(Notices::default());
    let s = crate::services::Services { clearinghouse: true, esr: Some(Arc::new(Store::memory().unwrap())), events: Some(n.clone()), ..Default::default() };
    let x = crate::xns::Xns::for_services(&s).unwrap();
    let caller = crate::xns::Caller { programs: x.programs.as_ref(), from: at(3), to: crate::SERVER_MAC };
    let out = caller.call(&Call { tid: 1, program: NOTIFICATION, version: VERSION, procedure: NOTIFY, args: report(2, 101, irs(1).write()) });
    assert_eq!(out, Outcome::Return(Vec::new()));
    assert_eq!(n.0.lock().unwrap()[0].0, Some(at(3)));
}

#[test]
fn a_running_server_monitor_mails_an_irs_change_to_the_monitored_servers_users() {
    let d = std::env::temp_dir().join(format!("drongo-esr-notice-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = crate::prefix::Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = crate::server::Server::start(p).unwrap();
    let events = srv.services_now().events.unwrap();
    let _ = srv.stop_service(crate::catalog::Service::ServerMonitor);
    assert!(!events.event_notice(Some(at(1)), "line", "short"), "no Server Monitor running, nothing takes it");
    srv.start_service(crate::catalog::Service::ServerMonitor).unwrap();
    srv.chs.create_object(&Name::new("Ann Admin", "Drongo", "Xerox")).unwrap();
    srv.mail.add_mailbox("Ann Admin:Drongo:Xerox").unwrap();
    let w = crate::sms::Watched { name: "Lark:Drongo:Xerox".into(), net: 1, host: at(1).host, rate: 15 };
    srv.sms.add(&w).unwrap();
    srv.sms.add_notification(&crate::sms::Notification { server: w.name.clone(), user: "Ann Admin:Drongo:Xerox".into(), workstation: None }).unwrap();
    let (line, short) = irs(1).lines();
    assert!(events.event_notice(Some(at(1)), &line, &short));
    let got = srv.mail.deliveries("Ann Admin:Drongo:Xerox").unwrap();
    assert_eq!(got.len(), 1);
    let body = srv.mail.content(&got[0].message, &[1]).unwrap().whole();
    assert!(String::from_utf8_lossy(&body).contains(&line), "{}", String::from_utf8_lossy(&body));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_irs_change_from_a_machine_with_a_clock_offset_is_logged_by_the_servers_clock() {
    let n = Notices::default();
    let c = IrsChange { time: crate::xns::netmgt::xerox_time(1_000_000 - 86_400), ..irs(0) };
    notify(Some(&n), None, Shift::seconds(-86_400), VERSION, NOTIFY, &report(2, 101, c.write()));
    let want = IrsChange { time: crate::xns::netmgt::xerox_time(1_000_000), ..irs(0) }.lines().0;
    assert_eq!(n.0.lock().unwrap()[0].1, want);
}
