use super::super::term::Script;
use super::super::Session;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-sms-exec-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

fn run(srv: &Arc<Server>, typed: &str) -> String {
    let mut t = Script::typing(typed);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    t.out.replace('\x07', "")
}

#[test]
fn a_server_found_in_the_clearinghouse_is_monitored_listed_and_removed() {
    let srv = server("add");
    let out = run(&srv, "server monitor\radd monitored server\rNowhere\ry\rDrongo\r10\rn\rlist monitored servers\r");
    assert!(out.contains("Cannot find \"Nowhere:Drongo:Xerox\" in the Clearinghouse."), "{out}");
    assert!(!out.contains("register failed"), "{out}");
    assert!(out.contains("Drongo:Drongo:Xerox (Net "), "{out}");
    // Monitoring itself, the server registered with its own ESR.
    let mine = srv.esr.recipients(2).unwrap();
    assert_eq!(mine.len(), 1);
    assert_eq!((mine[0].server_name.to_string(), mine[0].address), ("Drongo:Drongo:Xerox".to_string(), srv.courier_address()));
    let out = run(&srv, "server monitor\rlist remote server's event recipients\rDrongo\r");
    assert!(out.contains(&format!("Drongo:Drongo:Xerox (Net 0-001,  Processor {})", crate::exec::format::processor(srv.courier_address().host))), "{out}");
    assert!(out.contains("Total SMS Event Recipients: 1"), "{out}");
    assert_eq!(srv.sms.server("Drongo:Drongo:Xerox").unwrap().rate, 10);
    let out = run(&srv, "server monitor\radd user notification\rDrongo\rAnn Admin\rn\rn\rshow server monitor configuration\r");
    assert!(out.contains("User's name: Ann Admin:Drongo:Xerox"), "{out}");
    let out = run(&srv, "server monitor\rremove monitored server\rDrongo\ry\rlist monitored servers\r");
    assert!(out.contains("This Server Monitor does not have a configuration of servers to monitor."), "{out}");
    assert!(srv.sms.notifications("Drongo:Drongo:Xerox").unwrap().is_empty());
    assert!(srv.esr.recipients(2).unwrap().is_empty(), "removing unregisters");
}

#[test]
fn a_change_of_state_is_mailed_to_the_users_with_a_mailbox() {
    let srv = server("mail");
    srv.mail.add_mailbox("Ann Admin:Drongo:Xerox").unwrap();
    let w = crate::sms::Watched { name: "Lark:Drongo:Xerox".into(), net: 1, host: [0, 0, 0xAA, 0, 0, 1], rate: 1 };
    srv.sms.add(&w, 0).unwrap();
    srv.sms.add_notification(&crate::sms::Notification { server: w.name.clone(), user: "Ann Admin:Drongo:Xerox".into(), workstation: String::new() }).unwrap();
    srv.sms.polled(&w.name, Some(0), 0);
    srv.sms.polled(&w.name, None, 60);
    let c = srv.sms.polled(&w.name, None, 120).unwrap();
    srv.notify_monitor_change(&c);
    let got = srv.mail.deliveries("Ann Admin:Drongo:Xerox").unwrap();
    assert_eq!(got.len(), 1);
    let m = &got[0].message;
    assert_eq!(m.contents_type, crate::mail::heading::STANDARD_MESSAGE);
    let body = srv.mail.content(m, &[1]).unwrap();
    assert!(String::from_utf8_lossy(&body).contains("Server state: not responding"));
}

fn on_hub(tag: &str, name: &str, processor: &str, hub: Option<&str>) -> Arc<Server> {
    use crate::prefix::profile::{NETWORK, SERVER};
    let d = std::env::temp_dir().join(format!("drongo-sms-esr-{tag}-{}", std::process::id()));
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
    p.set(SERVER, "Server Name", name).unwrap();
    p.set(SERVER, "Processor Number", processor).unwrap();
    Server::start(p).unwrap()
}

#[test]
fn verify_registers_with_the_monitored_servers_event_site_registration_and_remove_unregisters() {
    let a = on_hub("a", "Drongo:Drongo:Xerox", "00-00-AA-00-00-2A", None);
    let attachment = a.attachment();
    let hub = attachment.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap();
    let b = on_hub("b", "Lark:Drongo:Xerox", "00-00-AA-00-00-2B", Some(hub));
    let lark = crate::chs::Name::new("Lark", "Drongo", "Xerox");
    let w = crate::sms::Watched { name: lark.to_string(), net: 1, host: [0, 0, 0xAA, 0, 0, 0x2B], rate: 60 };
    a.sms.add(&w, 0).unwrap();
    let verify = "server monitor\rverify monitored server\r2\rLark\r";
    // A's Clearinghouse has no key for Lark and nobody is logged on: no credentials Lark takes.
    let out = run(&a, verify);
    assert!(out.contains("Verify Lark:Drongo:Xerox failed. Credentials invalid."), "{out}");
    // Once it keeps Lark's key, A calls as itself with strong credentials.
    a.chs.create_object(&lark).unwrap();
    a.chs.set_strong_key(&lark, b.chs.strong_key(&lark)).unwrap();
    let out = run(&a, verify);
    assert!(out.contains("Verified Lark:Drongo:Xerox."), "{out}");
    let got = b.esr.recipients(2).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].name.to_string(), got[0].privileged, got[0].address), ("Drongo:Drongo:Xerox".to_string(), 1, a.courier_address()), "privileged: Lark is in Genesis");
    let out = run(&a, verify);
    assert!(out.contains("Server is already verified."), "{out}");
    let out = run(&a, "server monitor\rlist remote server's event recipients\rLark\r");
    assert!(out.contains(&format!("Drongo:Drongo:Xerox (Net 0-001,  Processor {})", crate::exec::format::processor(a.courier_address().host))), "{out}");
    assert!(out.contains("Total SMS Event Recipients: 1"), "{out}");
    let out = run(&a, "server monitor\rdelete remote server's event recipient\rLark\r1\ry\r");
    assert!(out.contains("Done"), "{out}");
    assert!(b.esr.recipients(2).unwrap().is_empty());
    let out = run(&a, "server monitor\rlist remote server's event recipients\rLark\r");
    assert!(out.contains("There are no SMS Event Recipients."), "{out}");
    run(&a, verify);
    assert_eq!(b.esr.recipients(2).unwrap().len(), 1);
    let out = run(&a, "server monitor\rremove monitored server\rLark\ry\r");
    assert!(!out.contains("unregister failed"), "{out}");
    assert!(b.esr.recipients(2).unwrap().is_empty(), "removing unregisters");
}

#[test]
fn a_failed_call_says_what_the_server_monitor_says() {
    use crate::xns::esr::Failure;
    assert_eq!(super::failure_text(&Failure::Error { error: 1, problem: 4 }), "Too many event recipients.");
    assert_eq!(super::failure_text(&Failure::Error { error: 3, problem: 1 }), "Access rights insufficient.");
    assert_eq!(super::failure_text(&Failure::Error { error: 2, problem: 3 }), "Strong key does not exist.");
    assert_eq!(super::failure_text(&Failure::Error { error: 2, problem: 12 }), "Other error reason.");
    assert_eq!(super::failure_text(&Failure::Rejected(1)), "Protocol version mismatch.");
    assert_eq!(super::failure_text(&Failure::Call(crate::xns::client::Error::NoAnswer)), "Unknown error reason.");
}

#[test]
fn a_part_too_long_is_said_with_the_kind_of_name_as_sm_operator_support_says_it() {
    let srv = server("too-long");
    let long = "x".repeat(41);
    let out = run(&srv, &format!("server monitor\radd monitored server\r{long}\r\r"));
    assert!(out.contains("Failed. Server local name is too long."), "{out}");
    assert!(!out.contains(&format!("Failed. {long}")), "{out}");
    let out = run(&srv, &format!("server monitor\radd monitored server\rDrongo:{}\r\r", "d".repeat(21)));
    assert!(out.contains("Failed. Server domain name is too long."), "{out}");
}
