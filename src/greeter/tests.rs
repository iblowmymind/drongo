use super::*;
use crate::exec::term::Script;
use crate::prefix::Prefix;
use std::io::{Read, Write};
use std::time::Duration;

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

/// A caller who hangs up when a session goes on for too long.
struct Impatient {
    script: Script,
    until: std::time::Instant,
}

impl Term for Impatient {
    fn put(&mut self, s: &str) -> std::io::Result<()> {
        self.script.put(s)
    }

    fn key(&mut self) -> std::io::Result<u8> {
        self.script.key()
    }

    fn put_bytes(&mut self, b: &[u8]) -> std::io::Result<()> {
        self.script.put_bytes(b)
    }

    fn key_within(&mut self, wait: Duration) -> std::io::Result<Option<u8>> {
        if std::time::Instant::now() > self.until {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        self.script.key_within(wait)
    }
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
    assert!(out.starts_with("Services 11.0 Greeter. Type CR to begin.\nServices 11.0 Greeter.  Choose a service type or enter \"Quit\" to disconnect.\nService types are: \n   1  Interactive Terminal Service\n   2  Mesa Executive\n   3  Services Executive\nPlease enter your choice: 3\nPlease specify name of Services Executive: Drongo\nLocating Drongo...Making connection...\n"), "{out}");
    assert!(out.contains("Server Name: Drongo:Drongo:Xerox"), "{out}");
    assert!(out.contains("User name:"), "the Executive's Logon: {out}");
}

#[test]
fn wrong_choices_and_names_are_asked_again_until_the_caller_cancels_and_quits() {
    let srv = server("wrong");
    srv.stop_service(Service::InteractiveTerminal).unwrap();
    let out = greeted(&srv, &dial_in_port("", false), "\rmesa\r1\rNobody\rNobody:Elsewhere\r\rDrongo\r\x03quit\r");
    let asked = "Please specify name of Interactive Terminal Service: ";
    assert!(out.contains("Please enter your choice: mesa\nInvalid choice.  Reenter.\nPlease enter your choice: 1\n"), "the menu is not shown again: {out}");
    assert!(out.contains(&format!("{asked}Nobody\nLocating Nobody...failed.\nName is not registered in Clearinghouse.\nPlease reenter correct name.\n{asked}")), "{out}");
    assert!(out.contains("Locating Nobody:Elsewhere...failed.\nName specified contains an invalid organization or domain name.\nPlease reenter correct name.\n"), "{out}");
    assert!(out.contains("Locating ...failed.\nName is not registered in Clearinghouse.\n"), "{out}");
    // The ITS is not started on a new server.
    assert!(out.contains(&format!("Locating Drongo...Making connection...\nConnection failed. Service is not available at this time.\n{asked}")), "{out}");
    assert!(out.contains("  ...cancelled.\nServices 11.0 Greeter.  Choose"), "{out}");
    assert!(out.ends_with("Please enter your choice: quit\nGreeter disconnecting.\n"), "{out}");
}

#[test]
fn a_name_that_is_no_service_is_refused_and_an_overlong_answer_asked_again() {
    let srv = server("type");
    crate::xns::add_user(&srv.chs, &Name::new("Tom", "Drongo", "Xerox"), "fence", None, "").unwrap();
    let out = greeted(&srv, &dial_in_port("", false), &format!("\r3\r{}\rTom\r\x03quit\r", "x".repeat(81)));
    assert!(out.contains("Input too long.  Reenter.\nPlease specify name of Services Executive: Tom\n"), "{out}");
    assert!(out.contains("Locating Tom...failed.\nName is registered in Clearinghouse, but not as specified service type.\nPlease reenter correct name.\n"), "{out}");
}

#[test]
fn a_port_for_the_local_its_takes_callers_straight_there() {
    let srv = server("auto");
    let out = greeted(&srv, &dial_in_port("", true), "\r");
    assert!(out.starts_with(&format!("{BEGIN}\n\nInteractive Terminal Service")), "{out}");
    srv.stop_service(Service::InteractiveTerminal).unwrap();
    let out = greeted(&srv, &dial_in_port("", true), "\r");
    assert_eq!(out, format!("{BEGIN}\nConnection failed. Service is not available at this time.\n"));
}

#[test]
fn a_caller_lists_the_servers_a_pattern_matches_and_reaches_the_executive_of_another() {
    use crate::prefix::profile::{NETWORK, SERVER};
    let a = server("pattern-a");
    let hub = a.attachment().strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap().to_string();
    let d = std::env::temp_dir().join(format!("drongo-greeter-pattern-b-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set(SERVER, "Server Name", "Brook:Drongo:Xerox").unwrap();
    p.set(SERVER, "Processor Number", "00-00-AA-00-00-B2").unwrap();
    p.set(NETWORK, "Attachment", "Join NetHub").unwrap();
    p.set(NETWORK, "NetHub Address", &hub).unwrap();
    let b = Server::start(p).unwrap();
    let brook = Name::new("Brook", "Drongo", "Xerox");
    let here = b.client.here().unwrap();
    a.chs.enter(&brook, &[]).unwrap();
    crate::xns::enter_service(&a.chs, &brook, Addr { net: here.net, host: here.host, socket: 0 }, property::SERVER, "The other one").unwrap();

    let mut t = Impatient { script: Script { ahead: true, ..Script::typing("\r3\rZ*\rB*\r7\r1\rquit\r") }, until: std::time::Instant::now() + Duration::from_secs(20) };
    let _ = greet(&a, &mut t, &dial_in_port("", false));
    let out = t.script.out.replace('\x07', "");
    assert!(out.contains("Services Executive: Z*\nNo matches found.\nPlease specify name of Services Executive: B*\n   1  Brook -- The other one\nPlease enter your choice: 7\nInvalid choice.  Reenter.\nPlease enter your choice: 1\nMaking connection...\n"), "{out}");
    assert!(out.contains("Server Name: Brook:Drongo:Xerox"), "the other server's Executive: {out}");
    let after = out.split("Server Name: Brook").nth(1).unwrap();
    assert!(after.contains(CHOOSE), "the menu again once that Executive has quit: {out}");
    // It keeps no Interactive Terminal Service started.
    b.stop_service(Service::InteractiveTerminal).ok();
    let out = greeted(&a, &dial_in_port("", false), "\r1\rBrook\r");
    assert!(out.contains("Locating Brook...Making connection...\nConnection failed. Service is not available at this time.\n"), "{out}");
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
