use super::*;
use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

/// A session at a terminal: its keys, and what it shows.
fn terminal() -> (Sender<u8>, Receiver<Vec<u8>>, std::thread::JoinHandle<Option<String>>) {
    let (keys, key_rx) = std::sync::mpsc::channel();
    let (out, output) = std::sync::mpsc::sync_channel(crate::xns::gap::MAX_WAITING);
    let t = std::thread::spawn(move || {
        let mut host = None;
        run(Channels { keys: key_rx, out }, |h| host = Some(h.to_string()));
        host
    });
    (keys, output, t)
}

fn type_in(keys: &Sender<u8>, text: &str) {
    text.bytes().for_each(|b| keys.send(b).unwrap());
}

fn shown_until(output: &Receiver<Vec<u8>>, end: &str) -> String {
    let mut shown = String::new();
    while !shown.ends_with(end) {
        shown.push_str(&String::from_utf8_lossy(&output.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|e| panic!("{e}: {shown}"))));
    }
    shown
}

#[test]
fn a_host_is_a_name_or_an_address_on_telnets_port_unless_another_is_given() {
    let cases = [
        ("vax", Some("vax:23")),
        ("vax.example.com:2323", Some("vax.example.com:2323")),
        ("10.0.0.1", Some("10.0.0.1:23")),
        ("::1", Some("[::1]:23")),
        ("[::1]:7", Some("[::1]:7")),
        ("vax:0", None),
        ("vax:99999", None),
        (":23", None),
        ("two words", None),
        ("a:b:c", None),
    ];
    for (typed, host) in cases {
        assert_eq!(address(typed).as_deref(), host, "{typed}");
    }
    assert_eq!(address(&"a".repeat(MAX_HOST + 1)), None);
}

#[test]
fn the_terminal_asks_again_until_a_host_answers_and_then_is_its_terminal() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = l.local_addr().unwrap().to_string();
    let (keys, output, t) = terminal();
    assert_eq!(shown_until(&output, "Host:  "), "Host:  ");
    type_in(&keys, "no such/host\r");
    assert!(shown_until(&output, "\r\nHost:  ").contains("Invalid host name."));
    type_in(&keys, "127.0.0.1:1\r");
    assert!(shown_until(&output, "\r\nHost:  ").contains("Host does not answer."));
    type_in(&keys, &format!("{at}\r"));
    let (mut host, _) = l.accept().unwrap();
    host.write_all(b"login:").unwrap();
    assert!(shown_until(&output, "login:").contains(&format!("Connecting to {at}...")));
    type_in(&keys, "me\r");
    let mut got = [0u8; 3];
    host.read_exact(&mut got).unwrap();
    assert_eq!(&got, b"me\r");
    drop(host);
    drop(keys);
    assert_eq!(t.join().unwrap(), Some(at));
}

#[test]
fn a_terminal_that_goes_away_at_the_question_ends_the_session() {
    let (keys, output, t) = terminal();
    shown_until(&output, "Host:  ");
    drop(keys);
    assert_eq!(t.join().unwrap(), None);
}
