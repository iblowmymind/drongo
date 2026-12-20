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
    assert!(out.contains("Added but register failed. Server does not have event reporting service, but SMS will monitor it."), "{out}");
    assert!(out.contains("Drongo:Drongo:Xerox (Net "), "{out}");
    assert_eq!(srv.sms.server("Drongo:Drongo:Xerox").unwrap().rate, 10);
    let out = run(&srv, "server monitor\radd user notification\rDrongo\rAnn Admin\rn\rn\rshow server monitor configuration\r");
    assert!(out.contains("User's name: Ann Admin:Drongo:Xerox"), "{out}");
    let out = run(&srv, "server monitor\rremove monitored server\rDrongo\ry\rlist monitored servers\r");
    assert!(out.contains("This Server Monitor does not have a configuration of servers to monitor."), "{out}");
    assert!(srv.sms.notifications("Drongo:Drongo:Xerox").unwrap().is_empty());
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
