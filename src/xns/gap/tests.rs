use super::*;
use crate::services::Services;
use crate::xns::courier::Session as Courier;
use crate::xns::idp::Packet;
use crate::xns::spp::tests::{from_ws, header};
use crate::xns::spp::{self, Connection};
use crate::xns::{Programs, Xns};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A gateway whose sessions answer each key in capitals and end at `q`;
/// it remembers what was asked for.
#[derive(Default)]
struct Shouting(Mutex<Vec<Gate>>);

impl Gateway for Shouting {
    fn open(&self, gate: Gate, _from: Caller<'_>) -> Result<Terminal, Refusal> {
        self.0.lock().unwrap().push(gate.clone());
        if let Gate::Line(9) = gate {
            return Err(Refusal::TerminalAddressInUse);
        }
        let (keys, key_rx) = std::sync::mpsc::channel::<u8>();
        let (out, output) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            while let Ok(k) = key_rx.recv() {
                if k == b'q' {
                    return;
                }
                let _ = out.send(vec![k.to_ascii_uppercase()]);
            }
        });
        Ok(Terminal::bytes(keys, output))
    }
}

struct Client {
    session: Courier,
    programs: Arc<Programs>,
}

impl spp::Client for Client {
    fn data(&mut self, sst: u8, data: &[u8], eom: bool) -> Vec<Out> {
        self.session.data(sst, data, eom, self.programs.as_ref())
    }
    fn attention(&mut self, byte: u8) -> Vec<Out> {
        self.session.attention(byte)
    }
    fn poll(&mut self) -> Vec<Out> {
        self.session.poll()
    }
}

fn programs(gateway: Arc<Shouting>) -> Arc<Programs> {
    let s = Services { clearinghouse: true, gateway: Some(gateway), ..Default::default() };
    Xns::for_services(&s).unwrap().programs.clone()
}

/// Create's arguments: tty parameters, the transports, a timeout, and
/// (version 3) empty simple credentials.
fn create(version: u16, transports: &[&[u16]]) -> Vec<u8> {
    let mut w = Writer::default();
    if version >= 3 {
        w.word(22).word(3).word(0).word(0).word(0).word(0).word(0).word(0);
    } else {
        w.word(12).word(3).word(0).word(0).word(0);
    }
    w.word(transports.len() as u16);
    for t in transports {
        for &x in *t {
            w.word(x);
        }
    }
    w.word(60);
    if version >= 3 {
        w.word(0).word(0).word(0);
    }
    w.done()
}

/// `sent`, and what follows when the workstation acknowledges it: no more
/// than five packets go without an answer.
fn acknowledged(c: &mut Connection<Client>, mut sent: Vec<Vec<u8>>, now: Duration) -> Vec<Vec<u8>> {
    let mut all = Vec::new();
    while let Some(last) = sent.iter().map(|p| header(p)).filter(|h| h.0 & 0x80 == 0).map(|h| h.3).max() {
        all.append(&mut sent);
        let ack = from_ws(0x80, 0, (0x4321, 0x77), 0, last + 1, last + 20, &[]);
        sent = c.receive(&Packet::parse(&ack).unwrap(), now);
    }
    all.append(&mut sent);
    all
}

/// What the connection sends over the next while, each packet once and in
/// its order: one that went out as `send` was called comes again later.
fn settle(c: &mut Connection<Client>, now: &mut Duration) -> Vec<(u8, u8, Vec<u8>)> {
    let mut got = std::collections::BTreeMap::new();
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(5));
        *now += Duration::from_millis(50);
        let sent = c.tick(*now);
        for p in acknowledged(c, sent, *now) {
            let (cc, sst, _, seq, _, _, data) = header(&p);
            got.entry(seq).or_insert((cc, sst, data));
        }
    }
    got.into_values().collect()
}

/// `got`, and what the connection sends after it until `done`: the terminal
/// runs on its own thread, so its answer may come with the packets a send
/// returns, or well after them.
fn settle_until(c: &mut Connection<Client>, now: &mut Duration, mut got: Vec<(u8, u8, Vec<u8>)>, done: impl Fn(&[(u8, u8, Vec<u8>)]) -> bool) -> Vec<(u8, u8, Vec<u8>)> {
    for _ in 0..50 {
        if done(&got) {
            break;
        }
        got.extend(settle(c, now));
    }
    got
}

/// What was typed back, without the control bytes and attentions.
fn typed(got: &[(u8, u8, Vec<u8>)]) -> Vec<u8> {
    got.iter().filter(|g| g.1 == control::NONE && g.0 & 0x20 == 0).flat_map(|g| g.2.clone()).collect()
}

#[test]
fn create_for_the_administrator_turns_the_connection_into_a_terminal_session() {
    let gw = Arc::new(Shouting::default());
    let programs = programs(gw.clone());
    let mut now = Duration::ZERO;
    let first = from_ws(0, 0, (0x4321, 0), 0, 0, 20, &[]);
    let mut c = Connection::open(&Packet::parse(&first).unwrap(), super::super::idp::Here { net: [0, 0, 0, 1], host: crate::SERVER_MAC }, 0x77, Client { session: Courier::default(), programs }, now).unwrap();
    let mut seq = 0;
    let mut send = |c: &mut Connection<Client>, cc: u8, sst: u8, data: &[u8]| {
        let p = from_ws(cc, sst, (0x4321, 0x77), seq, 0, 20, data);
        seq += 1;
        let sent = c.receive(&Packet::parse(&p).unwrap(), Duration::ZERO);
        acknowledged(c, sent, Duration::ZERO).iter().map(|p| { let h = header(p); (h.0, h.1, h.6) }).collect::<Vec<_>>()
    };
    let mut msg = Writer::default().word(3).word(3).done();
    msg.extend(Writer::default().word(0).word(5).long(PROGRAM).word(3).word(2).bytes(&create(3, &[&[7, 0, 1], &[2]])).done());
    let out = send(&mut c, 0x10, 0, &msg);
    let data: Vec<u8> = out.iter().filter(|o| o.1 == 0).flat_map(|o| o.2.clone()).collect();
    assert_eq!(data, [0, 3, 0, 3, 0, 2, 0, 5, 0, 0, 0, 1], "versions, then a return with a session handle");
    assert!(out.iter().any(|o| o.0 & 0x20 != 0 && o.2 == [control::MEDIUM_UP]), "medium up as an attention: {out:?}");
    assert_eq!(*gw.0.lock().unwrap(), [Gate::Executive]);

    let sent = send(&mut c, 0, control::NONE, b"hi");
    let got = settle_until(&mut c, &mut now, sent, |got| typed(got).len() >= 2);
    assert_eq!(typed(&got), b"HI");
    let out = send(&mut c, 0x20, control::NONE, &[control::ARE_YOU_THERE]);
    assert!(out.iter().any(|o| o.0 & 0x20 != 0 && o.2 == [control::I_AM_HERE]), "{out:?}");

    // The session ends: cleanup, then the connection's end.
    let sent = send(&mut c, 0, control::NONE, b"q");
    let got = settle_until(&mut c, &mut now, sent, |got| got.iter().any(|g| g.1 == SST_END));
    assert!(got.iter().any(|g| g.0 & 0x20 != 0 && g.2 == [control::CLEANUP]), "{got:?}");
    assert!(got.iter().any(|g| g.1 == SST_END), "{got:?}");
}

#[test]
fn create_reports_what_it_cannot_give_by_the_versions_error_numbers() {
    let gw = Arc::new(Shouting::default());
    let programs = programs(gw.clone());
    let dir = &programs.dir;
    // Version 2: an RS-232C line, direct, reserve needed, line 9 (in use).
    let line9: &[u16] = &[0, 0, 2, 12, 0, 0, 0, 0, 1, 9];
    match call(dir, Some(gw.as_ref()), 2, 2, &create(2, &[line9, &[2]])) {
        Outcome::Abort { error, .. } => assert_eq!(error, 15),
        o => panic!("{o:?}"),
    }
    // Version 2 has no number for a service there is none of, nor for who
    // may not: Services says unimplemented and inconsistentParams.
    match call(dir, Some(gw.as_ref()), 2, 2, &create(2, &[&[0, 0, 2, 12, 0, 0, 0, 0, 1, 32009], &[2]])) {
        Outcome::Abort { error, .. } => assert_eq!(error, 0),
        o => panic!("{o:?}"),
    }
    assert_eq!([Refusal::UserNotAuthenticated, Refusal::UserNotAuthorized].map(|r| (r.number(2), r.number(3))), [(8, 18), (8, 19)]);
    // Version 3: line 4 as a direct connection.
    let line4: &[u16] = &[0, 0, 0, 2, 12, 0, 0, 0, 1, 4];
    assert!(matches!(call(dir, Some(gw.as_ref()), 3, 2, &create(3, &[line4, &[2]])), Outcome::Stream { .. }));
    assert_eq!(gw.0.lock().unwrap().last(), Some(&Gate::Line(4)));
    // VP TCP's terminal names Telnet's port as its service.
    let _ = call(dir, Some(gw.as_ref()), 3, 2, &create(3, &[&[7, 0, 23], &[2]]));
    assert_eq!(gw.0.lock().unwrap().last(), Some(&Gate::Tcp));
    // The Interactive Terminal Service (service 3) is a gate of its own;
    // a service type there is none of is serviceNotFound; a lone
    // teletype is an illegal transport.
    assert!(matches!(call(dir, Some(gw.as_ref()), 3, 2, &create(3, &[&[7, 0, 3], &[2]])), Outcome::Stream { .. }));
    assert_eq!(gw.0.lock().unwrap().last(), Some(&Gate::Its));
    match call(dir, Some(gw.as_ref()), 3, 2, &create(3, &[&[7, 0, 9], &[2]])) {
        Outcome::Abort { error, .. } => assert_eq!(error, 20),
        o => panic!("{o:?}"),
    }
    match call(dir, Some(gw.as_ref()), 3, 2, &create(3, &[&[2]])) {
        Outcome::Abort { error, .. } => assert_eq!(error, 2),
        o => panic!("{o:?}"),
    }
    // Garbage arguments are refused, not a panic.
    for n in 0..40 {
        let junk: Vec<u8> = (0..n).map(|i| (i * 37 + n) as u8).collect();
        let _ = call(dir, Some(gw.as_ref()), 3, 2, &junk);
    }
}

/// GlobalView's Network Management Terminal Emulator asks for RS-232-C
/// line 32001; Services takes a line 32000 + K as service K, so that is
/// the Executive (Remote System Administration), and 32003 the ITS.
#[test]
fn rs232c_line_32001_reaches_the_executive_as_service_1_does() {
    let gw = Arc::new(Shouting::default());
    let programs = programs(gw.clone());
    let dir = &programs.dir;
    let line = |n: u16| -> Vec<u16> { vec![0, 0, 0, 2, 12, 0, 0, 0, 1, n] };
    assert!(matches!(call(dir, Some(gw.as_ref()), 3, 2, &create(3, &[&line(32001), &[2]])), Outcome::Stream { .. }));
    assert_eq!(gw.0.lock().unwrap().last(), Some(&Gate::Executive));
    assert!(matches!(call(dir, Some(gw.as_ref()), 3, 2, &create(3, &[&line(32003), &[2]])), Outcome::Stream { .. }));
    assert_eq!(gw.0.lock().unwrap().last(), Some(&Gate::Its));
    match call(dir, Some(gw.as_ref()), 3, 2, &create(3, &[&line(32009), &[2]])) {
        Outcome::Abort { error, .. } => assert_eq!(error, 20),
        o => panic!("{o:?}"),
    }
}

#[test]
fn a_3270_terminal_transport_names_a_device_of_a_host_controller() {
    let gw = Arc::new(Shouting::default());
    let programs = programs(gw.clone());
    let dir = &programs.dir;
    // sdlcTerminal (6): hostControllerName "Dev", terminal address 3; and
    // version 2's polledBSCTerminal (4) the same.
    let sdlc: &[u16] = &[6, 3, 0x4465, 0x7600, 3];
    assert!(matches!(call(dir, Some(gw.as_ref()), 3, 2, &create(3, &[sdlc])), Outcome::Stream { .. }));
    assert_eq!(gw.0.lock().unwrap().last(), Some(&Gate::Device { controller: "Dev".into(), address: 3, link: Link::Sdlc }));
    assert!(matches!(call(dir, Some(gw.as_ref()), 2, 2, &create(2, &[sdlc])), Outcome::Stream { .. }));
    assert_eq!(gw.0.lock().unwrap().last(), Some(&Gate::Device { controller: "Dev".into(), address: 3, link: Link::SdlcVersion2 }));
    let bsc: &[u16] = &[4, 3, 0x4465, 0x7600, 0];
    assert!(matches!(call(dir, Some(gw.as_ref()), 2, 2, &create(2, &[bsc])), Outcome::Stream { .. }));
    assert_eq!(gw.0.lock().unwrap().last(), Some(&Gate::Device { controller: "Dev".into(), address: 0, link: Link::Bsc }));
    // A controller is what the workstation would be, not what a server
    // gives: illegal transport.
    match call(dir, Some(gw.as_ref()), 3, 2, &create(3, &[&[5, 3, 0x4465, 0x7600, 1, 8]])) {
        Outcome::Abort { error, .. } => assert_eq!(error, 2),
        o => panic!("{o:?}"),
    }
}

#[test]
fn a_3270_session_marks_the_hosts_commands_and_takes_only_marked_read_modified_data() {
    let (keys, records) = std::sync::mpsc::channel();
    let (host, output) = std::sync::mpsc::channel();
    let mut s = Session { version: 3, term: Terminal { keys: Keys::Records { host: keys, bind: None }, output }, record: None, started: true, ended: false };
    host.send(vec![0x27, 0xF5, 0xC3]).unwrap();
    let sent: Vec<_> = s.poll().into_iter().map(|o| (o.sst, o.data, o.eom)).collect();
    assert_eq!(sent, [(control::UNCHAINED_3270, vec![], false), (control::NONE, vec![0x27, 0xF5, 0xC3], true)]);
    // The mark in its own packet, or on the data; a status is not data.
    s.data(control::READ_MODIFIED_3270, &[], false);
    s.data(control::NONE, &[0x7D], false);
    s.data(control::NONE, &[0x40, 0x40], true);
    s.data(0o337, &[], false);
    s.data(control::NONE, &[0x01], true);
    s.data(control::READ_MODIFIED_3270, &[0x6D], true);
    assert_eq!(records.try_iter().collect::<Vec<_>>(), [vec![0x7D, 0x40, 0x40], vec![0x6D]]);
}

/// The XWS 3.2 emulator, which asks for an sdlcTerminal, dropped every
/// command until it was given the host's BIND.
#[test]
fn an_sna_3270_session_is_active_and_bound_before_its_first_command() {
    // Version 3 says an active LU with 347B, version 2 with 370B.
    for (version, active) in [(3, 0o347), (2, 0o370)] {
        let (keys, _records) = std::sync::mpsc::channel();
        let (host, output) = std::sync::mpsc::channel();
        let mut s = Session { version, term: Terminal { keys: Keys::Records { host: keys, bind: Some([24, 80, 32, 80]) }, output }, record: None, started: false, ended: false };
        host.send(vec![0xF5, 0xC3]).unwrap();
        let sent: Vec<_> = s.poll().into_iter().map(|o| (o.attention, o.sst, o.data, o.eom)).collect();
        let none = control::NONE;
        let want = [
            (true, none, vec![control::MEDIUM_UP], false),
            (true, none, vec![active], false),
            (false, control::BIND_3270, vec![], false),
            (false, none, vec![0, 1, 0, 0, 0, 24, 0, 80, 0, 32, 0, 80], true),
            (false, control::UNCHAINED_3270, vec![], false),
            (false, none, vec![0xF5, 0xC3], true),
        ];
        assert_eq!(sent, want);
    }
}

/// A gateway that has no lines and remembers what it refused.
#[derive(Default)]
struct NoLines(Mutex<Vec<String>>);

impl Gateway for NoLines {
    fn open(&self, _gate: Gate, _from: Caller<'_>) -> Result<Terminal, Refusal> {
        Err(Refusal::NoCommunicationHardware)
    }
    fn refused(&self, asked: &str, why: Refusal) {
        self.0.lock().unwrap().push(format!("{}: {asked}", why.name()));
    }
}

#[test]
fn a_refused_create_tells_the_gateway_what_it_asked_for() {
    let gw = NoLines::default();
    let dir = crate::xns::clearinghouse::tests::directory_with(&[], crate::xns::Offered::default());
    // rs232c: directConn, duplex, line type, speed, two preempts, phone "", reserveNeeded line 4.
    let line: &[u16] = &[0, 0, 0, 2, 12, 0, 0, 0, 1, 4];
    let _ = call(&dir, Some(&gw), 3, 2, &create(3, &[line, &[2]]));
    let _ = call(&dir, Some(&gw), 3, 2, &create(3, &[&[7, 0, 9], &[2]]));
    let got = gw.0.lock().unwrap().clone();
    assert_eq!(got, ["noCommunicationHardware: session type 22, RS-232-C line 4, teletype", "serviceNotFound: session type 22, service 9, teletype"]);
}

/// A Create for the Executive on a new connection, the medium-up read.
fn opened() -> (Connection<Client>, Arc<Shouting>, Duration) {
    let gw = Arc::new(Shouting::default());
    let programs = programs(gw.clone());
    let now = Duration::ZERO;
    let first = from_ws(0, 0, (0x4321, 0), 0, 0, 20, &[]);
    let mut c = Connection::open(&Packet::parse(&first).unwrap(), super::super::idp::Here { net: [0, 0, 0, 1], host: crate::SERVER_MAC }, 0x77, Client { session: Courier::default(), programs }, now).unwrap();
    let mut msg = Writer::default().word(3).word(3).done();
    msg.extend(Writer::default().word(0).word(5).long(PROGRAM).word(3).word(2).bytes(&create(3, &[&[7, 0, 1], &[2]])).done());
    let p = from_ws(0x10, 0, (0x4321, 0x77), 0, 0, 20, &msg);
    let out = c.receive(&Packet::parse(&p).unwrap(), Duration::ZERO);
    assert!(out.iter().any(|p| header(p).6 == [control::MEDIUM_UP]));
    (c, gw, now)
}

#[test]
fn a_workstations_cleanup_is_answered_with_a_cleanup_and_its_end_with_the_end_reply() {
    // SDS 14 p3.v3: an attention cleanup from the workstation gets a
    // cleanup back; the workstation then ends the connection.
    let (mut c, _gw, mut now) = opened();
    let p = from_ws(0x20, control::NONE, (0x4321, 0x77), 1, 0, 20, &[control::CLEANUP]);
    let mut got: Vec<_> = c.receive(&Packet::parse(&p).unwrap(), Duration::ZERO).iter().map(|p| { let h = header(p); (h.0, h.1, h.6) }).collect();
    got.extend(settle(&mut c, &mut now));
    assert!(got.iter().any(|g| g.0 & 0x20 != 0 && g.2 == [control::CLEANUP]), "{got:?}");
    assert!(!got.iter().any(|g| g.1 == SST_END), "the workstation, which began the ending, sends the end: {got:?}");
    let p = from_ws(0, SST_END, (0x4321, 0x77), 2, 0, 20, &[]);
    let out = c.receive(&Packet::parse(&p).unwrap(), now);
    assert!(out.iter().any(|p| header(p).1 == spp::SST_END_REPLY), "end reply");
}

#[test]
fn medium_down_from_the_workstation_ends_the_session() {
    let (mut c, _gw, mut now) = opened();
    let p = from_ws(0x20, control::NONE, (0x4321, 0x77), 1, 0, 20, &[control::MEDIUM_DOWN]);
    let mut got: Vec<_> = c.receive(&Packet::parse(&p).unwrap(), Duration::ZERO).iter().map(|p| { let h = header(p); (h.0, h.1, h.6) }).collect();
    got.extend(settle(&mut c, &mut now));
    assert!(got.iter().any(|g| g.0 & 0x20 != 0 && g.2 == [control::CLEANUP]), "{got:?}");
    assert!(got.iter().any(|g| g.1 == SST_END), "{got:?}");
}
