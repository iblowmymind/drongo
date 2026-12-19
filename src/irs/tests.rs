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

fn wait_for(what: &str, f: impl Fn() -> bool) {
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
    wait_for("a route to network 2", || a.irs.routes().iter().any(|r| r.net == [0, 0, 0, 2] && r.delay == 2));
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

    // Stopping the circuit takes its routes away.
    a.irs.stop(call);
    assert!(a.irs.routes().is_empty());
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
