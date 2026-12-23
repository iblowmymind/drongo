use super::*;
use crate::catalog::Service;
use crate::prefix::profile::SERVER;
use crate::prefix::Prefix;
use crate::server::Server;

fn server(tag: &str, net: &str, processor: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-irs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    p.set(SERVER, "Network Number", net).unwrap();
    p.set(SERVER, "Processor Number", processor).unwrap();
    let s = Server::start(p).unwrap();
    assert_eq!(s.state(Service::InternetworkRouting), Some(crate::server::Run::Started));
    s
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !f() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn circuits_keep_their_settings_and_phone_lists() {
    let d = std::env::temp_dir().join(format!("drongo-irs-config-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let r = Router::open(&d).unwrap();
    let c = Circuit { description: "Outside line".into(), kind: Kind::AutoDialed, speed: 2, phones: vec![("hq:4000".into(), "Bldg 2017".into())], ..Circuit::default() };
    let id = r.put(&c).unwrap();
    let got = r.circuit(id).unwrap().unwrap();
    assert_eq!(got, Circuit { id, ..c });
    assert_eq!((got.label().as_str(), got.bps(), got.calls()), ("Auto-dialed Outside line", 3600, vec!["hq:4000".to_string()]));
    assert!(r.delete(id).unwrap());
    assert!(valid_line(":4000") && valid_line("host:23") && !valid_line("host") && !valid_line(":0"));
}

#[test]
fn a_workstation_reaches_a_server_on_another_network_through_a_circuit() {
    let a = server("a", "1", "00-00-AA-00-00-0A");
    let b = server("b", "2", "00-00-AA-00-00-0B");
    let port = free_port();
    let answer = b.irs.put(&Circuit { description: "From A".into(), line: format!(":{port}"), ..Circuit::default() }).unwrap();
    b.irs.start(&b.irs.circuit(answer).unwrap().unwrap()).unwrap();
    let call = a.irs.put(&Circuit { description: "Line to B".into(), line: format!("127.0.0.1:{port}"), ..Circuit::default() }).unwrap();
    a.irs.start(&a.irs.circuit(call).unwrap().unwrap()).unwrap();
    wait_for("the circuit", || matches!(a.irs.state(call), State::Up { .. }));
    wait_for("a route to network 2", || a.irs.routes().iter().any(|r| r.net == [0, 0, 0, 2] && r.hops == 1));
    let State::Up { name, net, .. } = a.irs.state(call) else { unreachable!() };
    assert_eq!((name.as_str(), net), ("Drongo:Drongo:Xerox", [0, 0, 0, 2]));

    // A workstation on network 1 asks network 2's server the time,
    // sending to its own router.
    let ws = [0, 0, 0xAA, 0, 0, 0x77];
    let mut st = a.attach("WS", ws).unwrap();
    let me = idp::Addr { net: [0, 0, 0, 1], host: ws, socket: 0x0BB9 };
    let to = idp::Addr { net: [0, 0, 0, 2], host: [0, 0, 0xAA, 0, 0, 0x0B], socket: 8 };
    let mut f = vec![0, 0, 0xAA, 0, 0, 0x0A];
    f.extend(ws);
    f.extend(crate::ET_XNS);
    f.extend(idp::build(idp::PEX, to, me, &[0, 0, 0, 9, 0, 1, 0, 2, 0, 1]));
    st.send(&f);
    let end = Instant::now() + Duration::from_secs(5);
    let reply = loop {
        assert!(Instant::now() < end, "no time reply came back");
        if let Some(r) = st.poll() {
            let p = idp::Packet::parse(&r[14..]).unwrap();
            if p.src.net == [0, 0, 0, 2] {
                break r;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let p = idp::Packet::parse(&reply[14..]).unwrap();
    assert_eq!((p.dst, p.src.socket), (me, 8));
    assert_eq!(reply[14 + 4] & 0x0f, 1, "the reply crossed one router");
    let len = usize::from(u16::from_be_bytes([reply[16], reply[17]]));
    assert_eq!(crate::xns_checksum(&reply[16..14 + len]), u16::from_be_bytes([reply[14], reply[15]]), "the router fixed the checksum");
    assert!(a.irs.counters(call).snapshot().packets_sent >= 1);

    // Stopping the circuit takes its routes away, and the workstations
    // hear at once that network 2 is out of reach.
    while st.poll().is_some() {}
    a.irs.stop(call);
    assert!(a.irs.routes().is_empty());
    wait_for("word that network 2 is out of reach", || {
        std::iter::from_fn(|| st.poll()).any(|f| {
            let p = idp::Packet::parse(&f[14..]).unwrap();
            p.ptype == idp::ROUTING && p.data == [0, 2, 0, 0, 0, 2, 0, 16]
        })
    });
    b.irs.stop(answer);
}

#[test]
fn add_circuit_at_the_executive_asks_the_booklets_questions_and_list_circuits_shows_it() {
    let s = server("exec", "1", "00-00-AA-00-00-0C");
    let secret = crate::api::tokens::create(&s.prefix.config, "T", crate::api::tokens::Scope::Admin).unwrap();
    let t = crate::api::tokens::check(&s.prefix.config, &secret).unwrap();
    let input = "internetwork routing service\nadd circuit\n4\ny\n3\n1\nhq.example:4100\nLine into HQ\ny\n1-044\ny\nlist circuits\n";
    let out = crate::api::methods::dispatch(&s, &t, "executive.run", &serde_json::json!({ "input": input })).unwrap();
    let out = out["output"].as_str().unwrap();
    assert!(out.contains("Circuit added to clusternet number 1-044."), "{out}");
    assert!(out.contains("Line into HQ (Dedicated, line to hq.example:4100)\n   Circuit is full duplex, 3600bps.\n   Circuit is auto-started.\n"), "{out}");
    assert!(out.contains("   Status: stopped.\nDone."), "{out}");
    let c = &s.irs.circuits().unwrap()[0];
    assert_eq!((c.clusternet, c.kind, c.speed), (Some(1044), Kind::Dedicated, 2));
}

fn exec(s: &Arc<Server>, input: &str) -> String {
    let secret = crate::api::tokens::create(&s.prefix.config, &format!("T{}", input.len()), crate::api::tokens::Scope::Admin).unwrap();
    let t = crate::api::tokens::check(&s.prefix.config, &secret).unwrap();
    let out = crate::api::methods::dispatch(s, &t, "executive.run", &serde_json::json!({ "input": input })).unwrap();
    out["output"].as_str().unwrap().to_string()
}

/// The booklet's Form IRS1 screen: port 0, not autostarted, 9600 bps,
/// local address 4150005, timeout 6, 30 retransmissions, 7 frames,
/// Telenet, protocol FFFFFFFF, SVCs 2 to 4, "My X.25 network".
const X25_NETWORK: &str = "add x.25 network\n0\nn\n6\n4150005\n6\n30\n7\n2\nFFFFFFFF\n2\n4\nMy X.25 network\ny\n";

#[test]
fn an_x25_network_is_defined_once_and_kept_until_its_svcs_are_gone() {
    let s = server("x25", "1", "00-00-AA-00-00-0D");
    let out = exec(&s, "internetwork routing service\nadd circuit\n1\nlist x.25 network\n");
    assert!(out.matches("No X.25 network has been defined.").count() == 2, "{out}");

    let out = exec(&s, &format!("internetwork routing service\n{X25_NETWORK}{X25_NETWORK}list x.25 network\n"));
    for want in [
        "Enter local port number (0-63)",
        "        Select line speed\n        1    1200 bps\n        2    2400 bps\n        3    3600 bps\n        4    4800 bps\n        5    7200 bps\n        6    9600 bps\n        Enter choice number",
        "Retransmission timeout (3...20)",
        "        Network types\n        1    Tymnet, Uninet\n        2    Telenet\n        3    DDX\n        4    International DDX\n",
        "Switch virtual circuit range\n",
        "Confirm X25 network information (Y/N)",
        "The X.25 network already is defined.",
        "X.25 network: My X.25 network\n   Local port: 0\n   Line is full duplex, 9600 bps.\n   Local address: 4150005\n",
        "   Network type: Telenet\n   Protocol ID: FFFFFFFF\n   Switch virtual circuit range: 2 - 4\n   Status: stopped.\n",
    ] {
        assert!(out.contains(want), "{want:?} in {out}");
    }
    let n = s.irs.x25().unwrap().unwrap();
    assert_eq!((n.speed, n.timeout, n.retransmissions, n.outstanding, n.network_type, n.svc_start, n.svc_stop), (5, 6, 30, 7, 1, 2, 4));

    // An SVC, as the booklet's circuit type 1 screen adds it.
    let out = exec(&s, "internetwork routing service\nadd circuit\n1\n004152344455\nsd.example:4100\nn\nLink to San Diego\ny\nlist circuits\nchange x.25 network\ndelete x.25 network\n");
    assert!(out.contains("X25 network address of remote host"), "{out}");
    assert!(out.contains("Link to San Diego (X.25 SVC to 004152344455, line to sd.example:4100)\n   Circuit is full duplex, 9600bps.\n"), "{out}");
    assert!(out.contains("Cannot change X.25 network; there are still X.25 SVCs defined."), "{out}");
    assert!(out.contains("Cannot delete X.25 network, there are still X.25 SVCs defined."), "{out}");

    let out = exec(&s, "internetwork routing service\ndelete circuit\n1\ny\ndelete x.25 network\ny\nlist x.25 network\n");
    assert!(out.contains("Confirm deletion of X.25 network (Y/N):  \nDone.\nIRS!\nNo X.25 network has been defined."), "{out}");
    assert!(s.irs.x25().unwrap().is_none());
}

#[test]
fn x25_svcs_connect_two_routing_services_and_say_their_calls() {
    let a = server("x25a", "1", "00-00-AA-00-00-0E");
    let b = server("x25b", "2", "00-00-AA-00-00-0F");
    let port = free_port();
    for (s, line, remote) in [(&b, format!(":{port}"), "4150005"), (&a, format!("127.0.0.1:{port}"), "4150006")] {
        exec(s, &format!("internetwork routing service\n{X25_NETWORK}add circuit\n1\n{remote}\n{line}\nn\nSVC\ny\n"));
    }
    let out = exec(&b, "internetwork routing service\nstart circuit\n1\n");
    assert!(out.contains("X.25 SVC call to 4150005 has been started."), "{out}");
    exec(&a, "internetwork routing service\nstart circuit\n1\n");
    let id = a.irs.svcs()[0].id;
    wait_for("the SVC to come up", || matches!(a.irs.state(id), State::Up { .. }));
    let out = exec(&a, "internetwork routing service\nlist x.25 network\nshow statistics\n1\nstop circuit\n1\n");
    assert!(out.contains("   Status: connection established with the PSDN.\n"), "{out}");
    assert!(out.contains("SVC (X.25 SVC, X.25 network \"My X.25 network\").\n"), "{out}");
    assert!(out.contains("Statistics for X.25 network: My X.25 network.\n"), "{out}");
    assert!(out.contains("X.25 SVC call to 4150006 has been stopped. Circuit: SVC"), "{out}");
}

#[test]
fn a_packet_the_router_cannot_take_on_goes_back_as_an_error() {
    // Services 11.2 INRImpl.8: no route, destinationUnreachable (1002B);
    // past 15 routers, hopCountExceeded (1003B); each from the router's
    // error socket to the packet's source.
    let a = server("unreach", "1", "00-00-AA-00-00-0C");
    let ws = [0, 0, 0xAA, 0, 0, 0x78];
    let mut st = a.attach("WS", ws).unwrap();
    let me = idp::Addr { net: [0, 0, 0, 1], host: ws, socket: 0x0BB9 };
    let send = |st: &mut crate::net::Station, hops: u8| -> Vec<u8> {
        let to = idp::Addr { net: [0, 0, 0, 9], host: [0, 0, 0xAA, 0, 0, 0x99], socket: 8 };
        let mut pkt = idp::build(idp::PEX, to, me, &[0, 0, 0, 9, 0, 1]);
        pkt[4] = hops;
        let len = usize::from(u16::from_be_bytes([pkt[2], pkt[3]]));
        let cs = crate::xns_checksum(&pkt[2..len]);
        pkt[0..2].copy_from_slice(&cs.to_be_bytes());
        let mut f = vec![0, 0, 0xAA, 0, 0, 0x0C];
        f.extend(ws);
        f.extend(crate::ET_XNS);
        f.extend(&pkt);
        st.send(&f);
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            assert!(Instant::now() < end, "no error came back");
            if let Some(r) = st.poll() {
                if r[14 + 5] == crate::xns::error::ERROR {
                    return r[14..].to_vec();
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    for (hops, code) in [(0u8, 0o1002u16), (15, 0o1003)] {
        let e = send(&mut st, hops);
        let p = idp::Packet::parse(&e).unwrap();
        assert_eq!((p.dst, p.src.host, p.src.socket), (me, [0, 0, 0xAA, 0, 0, 0x0C], 3));
        assert_eq!(u16::from_be_bytes([p.data[0], p.data[1]]), code);
    }
}

#[test]
fn a_packet_sent_on_keeps_a_right_checksum_over_its_filler_byte() {
    let at = idp::Addr { net: [0, 0, 0, 2], host: [0, 0, 0xAA, 0, 0, 0x78], socket: 5 };
    let mut pkt = idp::build(idp::SPP, at, at, b"odd");
    // A workstation's filler is whatever was in its buffer.
    *pkt.last_mut().unwrap() = 0x5a;
    let cs = crate::xns_checksum(&pkt[2..]);
    pkt[..2].copy_from_slice(&cs.to_be_bytes());
    let out = one_hop_on(&pkt);
    assert_eq!((out[4], out.len()), (1, pkt.len()));
    assert!(crate::xns_checksum_ok(&out));
}

#[test]
fn a_routing_response_that_crossed_a_router_is_not_learned_from_a_circuit() {
    let a = server("beyond", "1", "00-00-AA-00-00-0D");
    let (here, _) = a.irs.here();
    let all = idp::Addr { net: [0; 4], host: [0xff; 6], socket: rip::SOCKET };
    let counters = Counters::default();
    for (hops, net) in [(1, 8), (0, 9)] {
        let mut pkt = rip::responses(here, all, &[([0, 0, 0, net], 1)]).remove(0);
        pkt[4] = hops;
        a.irs.arrived(1, &pkt, &counters);
    }
    let nets: Vec<_> = a.irs.routes().iter().map(|r| r.net).collect();
    assert_eq!(nets, [[0, 0, 0, 9]]);
}

/// A remote workstation's end of a clusternet's line.
struct Remote {
    line: TcpStream,
    frames: Frames,
}

const REMOTE: [u8; 6] = [0, 0, 0xAA, 0x20, 0x20, 0x20];

impl Remote {
    fn call(port: u16) -> Remote {
        let line = TcpStream::connect(("127.0.0.1", port)).unwrap();
        line.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
        let mut r = Remote { line, frames: Frames::default() };
        r.agree();
        r
    }

    fn agree(&mut self) {
        self.send(&[&[0, 10, 3, 2][..], &REMOTE, &[3, 2, 0x58]].concat());
        assert_eq!(self.next()[..2], [0, 11]);
        let theirs = self.next();
        self.send(&[&[0, 11][..], &theirs[4..10]].concat());
    }

    fn send(&mut self, frame: &[u8]) {
        lines::send(&mut self.line, frame).unwrap();
    }

    fn next(&mut self) -> Vec<u8> {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            assert!(Instant::now() < end, "nothing came over the line");
            if let Some(f) = self.frames.next(&mut self.line).unwrap() {
                return f;
            }
        }
    }

    /// The next XNS packet of this type.
    fn packet(&mut self, ptype: u8) -> Vec<u8> {
        loop {
            let f = self.next();
            if f[0] == 12 && f[2 + 5] == ptype {
                return f[2..].to_vec();
            }
        }
    }

    fn exchange(&mut self, to: idp::Addr, from: idp::Addr, ptype: u8, data: &[u8]) -> Vec<u8> {
        let p = idp::build(ptype, to, from, data);
        self.send(&clusternet::data(&p));
        self.packet(ptype)
    }
}

const TIME: [u8; 10] = [0, 0, 0, 9, 0, 1, 0, 2, 0, 1];

#[test]
fn a_remote_workstation_learns_its_network_and_reaches_the_servers_over_a_clusternet_circuit() {
    let s = server("remote", "1", "00-00-AA-00-00-1A");
    let port = free_port();
    let id = s.irs.put(&Circuit { description: "Dial-in".into(), line: format!(":{port}"), clusternet: Some(1045), ..Circuit::default() }).unwrap();
    s.irs.start(&s.irs.circuit(id).unwrap().unwrap()).unwrap();
    let clusternet = 1045u32.to_be_bytes();
    let mut ws = Remote::call(port);
    wait_for("the workstation", || matches!(s.irs.state(id), State::Up { .. }));
    let State::Up { name, net, .. } = s.irs.state(id) else { unreachable!() };
    assert_eq!((name.as_str(), net), ("workstation 00-00-AA-20-20-20", clusternet));

    // It asks every router on its network, which it can't name yet.
    let nowhere = |host, socket| idp::Addr { net: [0; 4], host, socket };
    let ask = [&[0u8, 1][..], &[0xff; 4], &[0, 16]].concat();
    let r = ws.exchange(nowhere(EVERYONE, rip::SOCKET), nowhere(REMOTE, rip::SOCKET), idp::ROUTING, &ask);
    let p = idp::Packet::parse(&r).unwrap();
    assert_eq!((p.src.net, p.src.host), (clusternet, [0, 0, 0xAA, 0, 0, 0x1A]));
    assert!(p.data.windows(6).any(|t| t == [0, 0, 0, 1, 0, 1]), "the server's network is one hop away: {:?}", p.data);

    // The time, asked of everyone near and of the server on its network.
    for to in [nowhere(EVERYONE, 8), idp::Addr { net: [0, 0, 0, 1], host: [0, 0, 0xAA, 0, 0, 0x1A], socket: 8 }] {
        let r = ws.exchange(to, nowhere(REMOTE, 0x0BB9), idp::PEX, &TIME);
        let p = idp::Packet::parse(&r).unwrap();
        assert_eq!(p.dst, idp::Addr { net: clusternet, host: REMOTE, socket: 0x0BB9 });
        assert!(crate::xns_checksum_ok(&r));
    }

    // Hanging up in order leaves the circuit waiting for the next call.
    ws.send(&[0, 2]);
    while ws.next() != [0, 3] {}
    wait_for("the line to be free", || s.irs.state(id) == State::Acquired);
    ws.agree();
    wait_for("the workstation again", || matches!(s.irs.state(id), State::Up { .. }));
    s.irs.stop(id);
    assert!(crate::services::Router::routes(&*s.irs).is_empty());
}

#[test]
fn a_clusternet_is_known_to_the_local_network_while_a_circuit_of_it_is_started() {
    let s = server("told", "1", "00-00-AA-00-00-1B");
    let mut st = s.attach("WS", [0, 0, 0xAA, 0, 0, 0x79]).unwrap();
    let mut told = |delay: u8| {
        wait_for("word of the clusternet", || {
            std::iter::from_fn(|| st.poll()).any(|f| {
                let p = idp::Packet::parse(&f[14..]).unwrap();
                p.ptype == idp::ROUTING && p.data.ends_with(&[0, 0, 4, 0x15, 0, delay])
            })
        });
    };
    let id = s.irs.put(&Circuit { description: "Dial-in".into(), line: format!(":{}", free_port()), clusternet: Some(1045), ..Circuit::default() }).unwrap();
    s.irs.start(&s.irs.circuit(id).unwrap().unwrap()).unwrap();
    told(1);
    s.irs.stop(id);
    told(16);

    // Its number cannot be the local network's, and is one for all.
    let c = Circuit { description: "Second".into(), line: format!(":{}", free_port()), clusternet: Some(1), ..Circuit::default() };
    let second = s.irs.put(&c).unwrap();
    assert_eq!(s.irs.start(&s.irs.circuit(second).unwrap().unwrap()).unwrap_err(), "A clusternet needs a network number of its own.");
    assert_eq!(s.irs.circuit(id).unwrap().unwrap().clusternet, Some(1));
}

#[test]
fn a_second_circuit_of_the_clusternet_gets_its_number_without_being_asked() {
    let s = server("second", "1", "00-00-AA-00-00-1C");
    let out = exec(&s, "internetwork routing service\nadd circuit\n3\nn\n2\n1\n:4100\nTesting\ny\n1-045\ny\nadd circuit\n4\nn\n2\n1\n:4101\nMore\ny\ny\n");
    assert_eq!((out.matches("Clusternet number").count(), out.matches("Circuit added to clusternet number 1-045.").count()), (1, 2), "{out}");
    let nets: Vec<_> = s.irs.circuits().unwrap().iter().map(|c| c.clusternet).collect();
    assert_eq!(nets, [Some(1045); 2]);
}
