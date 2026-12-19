use super::*;
use crate::prefix::profile::{NETWORK, SERVER};
use crate::prefix::Prefix;
use crate::server::Server;
use crate::xns::clearinghouse;

fn server(tag: &str, net: &str, processor: &str, hub: Option<&str>) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-client-{tag}-{}", std::process::id()));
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
    p.set(SERVER, "Network Number", net).unwrap();
    p.set(SERVER, "Processor Number", processor).unwrap();
    Server::start(p).unwrap()
}

/// The address of the NetHub `s` hosts.
fn hub(s: &Server) -> String {
    let a = s.attachment();
    a.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap().to_string()
}

fn courier_at(net: [u8; 4], host: [u8; 6]) -> Addr {
    Addr { net, host, socket: 5 }
}

#[test]
fn a_server_calls_another_servers_clearinghouse_on_the_same_network() {
    let a = server("same-a", "1", "00-00-AA-00-00-0A", None);
    let b = server("same-b", "1", "00-00-AA-00-00-0B", Some(&hub(&a)));
    let to = courier_at([0, 0, 0, 1], [0, 0, 0xAA, 0, 0, 0x0B]);
    let mut c = Courier::open(&a.client, to).expect("a Courier session with B");
    // RetrieveAddresses: B's own address list.
    let Reply::Return { results, bulk: None } = c.call(clearinghouse::PROGRAM, 3, 0, &[], None).unwrap() else { panic!("not a plain return") };
    let mut r = Reader::new(&results);
    assert_eq!(r.word(), Ok(1), "one address");
    assert_eq!(&results[2..12], &[0, 0, 0, 1, 0, 0, 0xAA, 0, 0, 0x0B]);
    // A procedure B lacks is rejected, and the session goes on.
    assert!(matches!(c.call(clearinghouse::PROGRAM, 3, 99, &[], None).unwrap(), Reply::Reject { reason: 2, .. }));
    assert!(matches!(c.call(clearinghouse::PROGRAM, 3, 0, &[], None).unwrap(), Reply::Return { .. }));
    c.close();
    drop(b);
}

#[test]
fn a_connection_to_nobody_fails_with_no_answer() {
    let a = server("nobody", "1", "00-00-AA-00-00-0C", None);
    let started = std::time::Instant::now();
    let r = Spp::connect(&a.client, courier_at([0, 0, 0, 1], [0, 0, 0xAA, 0, 0, 0x7F]));
    assert_eq!(r.err(), Some(Error::NoAnswer));
    assert!(started.elapsed() >= CONNECT);
}

#[test]
fn a_detached_endpoint_refuses_to_connect() {
    let ep = Endpoint::new();
    assert_eq!(Spp::connect(&ep, courier_at([0, 0, 0, 1], [1; 6])).err(), Some(Error::Detached));
}

#[test]
fn bulk_data_for_an_immediate_sink_comes_back_before_the_results() {
    let a = server("bulk-a", "1", "00-00-AA-00-00-1A", None);
    let b = server("bulk-b", "1", "00-00-AA-00-00-1B", Some(&hub(&a)));
    let to = courier_at([0, 0, 0, 1], [0, 0, 0xAA, 0, 0, 0x1B]);
    let mut c = Courier::open(&a.client, to).unwrap();
    // ListDomainsServed to an immediate sink, with simple credentials
    // for the genesis administrator.
    let admin = Name::new("Ada", "Drongo", "Xerox");
    crate::xns::add_user(&b.chs, &admin, "secret", None, "Ada").unwrap();
    let mut args = Writer::default();
    args.word(1);
    simple_credentials(&mut args, Some(&Who::new(admin.clone(), "secret")));
    let Reply::Return { bulk: Some(bulk), .. } = c.call(clearinghouse::PROGRAM, 3, 1, &args.done(), None).unwrap() else { panic!("no bulk data") };
    assert!(!bulk.is_empty());
    drop(b);
}

#[test]
fn a_server_reaches_a_server_on_another_network_through_a_circuit() {
    use crate::irs::{Circuit, State};
    let a = server("irs-a", "1", "00-00-AA-00-00-2A", None);
    let b = server("irs-b", "2", "00-00-AA-00-00-2B", None);
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let answer = b.irs.put(&Circuit { description: "From A".into(), line: format!(":{port}"), ..Circuit::default() }).unwrap();
    b.irs.start(&b.irs.circuit(answer).unwrap().unwrap()).unwrap();
    let call = a.irs.put(&Circuit { description: "Line to B".into(), line: format!("127.0.0.1:{port}"), ..Circuit::default() }).unwrap();
    a.irs.start(&a.irs.circuit(call).unwrap().unwrap()).unwrap();
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while !(matches!(a.irs.state(call), State::Up { .. }) && a.irs.routes().iter().any(|r| r.net == [0, 0, 0, 2])) {
        assert!(std::time::Instant::now() < end, "no route to network 2");
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut c = Courier::open(&a.client, courier_at([0, 0, 0, 2], [0, 0, 0xAA, 0, 0, 0x2B])).expect("a session across the circuit");
    let Reply::Return { results, .. } = c.call(clearinghouse::PROGRAM, 3, 0, &[], None).unwrap() else { panic!("not a return") };
    assert_eq!(&results[2..6], &[0, 0, 0, 2], "network 2's server answered");
}
