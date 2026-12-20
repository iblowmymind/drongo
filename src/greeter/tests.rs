use super::*;
use crate::exec::term::Script;
use crate::prefix::Prefix;
use std::io::{Read, Write};

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-greeter-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

fn dial_in_port(dial_in: &str, auto_its: bool) -> Port {
    Port { name: "Dialin:Drongo:Xerox".into(), line: 2, usage: 1, auto_its, dial_in: dial_in.into(), ..Port::default() }
}

fn greeted(srv: &Arc<Server>, port: &Port, keys: &str) -> String {
    let mut t = Script::typing(keys);
    let _ = greet(srv, &mut t, port);
    t.out.replace('\x07', "")
}

#[test]
fn service_types_are_chosen_by_number_or_quit_as_greeter_user_impl_takes_them() {
    assert_eq!(choice("1"), Some(Choice::Type(Kind::Its)));
    assert_eq!(choice("2"), Some(Choice::Type(Kind::MesaExecutive)));
    assert_eq!(choice(" 3 "), Some(Choice::Type(Kind::Executive)));
    assert_eq!(choice("QUIT"), Some(Choice::Quit));
    assert_eq!(choice("0"), None);
    assert_eq!(choice("4"), None);
    assert_eq!(choice("its"), None, "a type is chosen by its number, not its name");
    assert_eq!(choice(""), None);
    assert_eq!(menu(), "Service types are: \n   1  Interactive Terminal Service\n   2  Mesa Executive\n   3  Services Executive\n");
}

#[test]
fn a_caller_is_greeted_chooses_the_services_executive_and_reaches_it() {
    let srv = server("exec");
    let out = greeted(&srv, &dial_in_port("", false), "x\r3\rDrongo\rlogon\r");
    assert!(out.starts_with("Services 11.0 Greeter. Type CR to begin.\n\nServices 11.0 Greeter.  Choose a service type or enter \"Quit\" to disconnect.\nService types are: \n   1  Interactive Terminal Service\n   2  Mesa Executive\n   3  Services Executive\nPlease enter your choice: 3\nPlease specify name of Services Executive: Drongo\nLocating Drongo:Drongo:Xerox...\nMaking connection...\n"), "{out}");
    assert!(out.contains("Server Name: Drongo:Drongo:Xerox"), "{out}");
    assert!(out.contains("User name:"), "the Executive's Logon: {out}");
}

#[test]
fn wrong_choices_and_names_are_answered_with_the_greeters_words_then_quit_disconnects() {
    let srv = server("wrong");
    srv.stop_service(Service::InteractiveTerminal).unwrap();
    let out = greeted(&srv, &dial_in_port("", false), "\rmesa\r1\rNobody\r1\rDrongo\r2\rDrongo\rquit\r");
    assert!(out.contains("Please enter your choice: mesa\nInvalid choice.  Reenter.\n"), "{out}");
    assert!(out.contains("Locating Nobody:Drongo:Xerox...failed.\nName is not registered in Clearinghouse.\nPlease reenter correct name.\n"), "{out}");
    // The ITS is not started on a new server.
    assert!(out.contains("Locating Drongo:Drongo:Xerox...failed.\nService is not available at this time.\nPlease try again later.\n"), "{out}");
    // Drongo is no workstation: its name is not a Mesa Executive's.
    assert!(out.contains("Please specify name of Mesa Executive: Drongo\nLocating Drongo:Drongo:Xerox...failed.\nName is registered in Clearinghouse, but not as specified service type.\n"), "{out}");
    assert!(out.ends_with("Please enter your choice: quit\nGreeter disconnecting.\n"), "{out}");
}

#[test]
fn a_port_for_the_local_its_takes_callers_straight_there() {
    let srv = server("auto");
    let out = greeted(&srv, &dial_in_port("", true), "");
    assert!(!out.contains("Type CR to begin"), "{out}");
    assert!(out.starts_with("Locating Drongo:Drongo:Xerox...\nMaking connection...\nInteractive Terminal Service"), "{out}");
    srv.stop_service(Service::InteractiveTerminal).unwrap();
    let out = greeted(&srv, &dial_in_port("", true), "");
    assert_eq!(out, "Locating Drongo:Drongo:Xerox...failed.\nService is not available at this time.\nPlease try again later.\nGreeter disconnecting.\n");
}

#[test]
fn a_telnet_caller_at_a_dial_in_address_is_greeted_while_the_service_is_started() {
    let srv = server("listen");
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = free.local_addr().unwrap().to_string();
    drop(free);
    srv.put_port(None, &dial_in_port(&addr, false)).unwrap().unwrap();
    srv.stop_service(Service::ExternalCommunication).ok();
    srv.start_service(Service::ExternalCommunication).unwrap();
    let mut c = std::net::TcpStream::connect(&addr).expect("the dial-in address answers");
    c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut got = Vec::new();
    let mut buf = [0u8; 256];
    while !String::from_utf8_lossy(&got).contains("Type CR to begin.") {
        let n = c.read(&mut buf).expect("the greeting");
        assert!(n > 0);
        got.extend(&buf[..n]);
    }
    // A second caller finds the line busy.
    let mut busy = std::net::TcpStream::connect(&addr).unwrap();
    busy.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    assert_eq!(busy.read(&mut buf).unwrap_or(0), 0, "nobody answers a busy line");
    c.write_all(b"\r\nquit\r\n").unwrap();
    while !String::from_utf8_lossy(&got).contains(DISCONNECTING) {
        let n = c.read(&mut buf).unwrap();
        assert!(n > 0, "{}", String::from_utf8_lossy(&got));
        got.extend(&buf[..n]);
    }
    let st = srv.ecs.statistics(2);
    assert_eq!((st.connections.load(Ordering::Relaxed), st.denied.load(Ordering::Relaxed)), (1, 1));
    srv.stop_service(Service::ExternalCommunication).unwrap();
}
