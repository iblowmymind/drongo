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
fn a_no_socket_error_ends_a_connection_and_an_exchange_at_once() {
    // B answers a packet to a socket it does not serve with the Error
    // Protocol's noSocket (Services 11.2 Pilot RouterImpl.15), which ends
    // the connection opening (NetworkStreamImpl.38) and the exchange
    // (PacketExchangeImpl.8) without waiting them out.
    let a = server("nosock-a", "1", "00-00-AA-00-00-1A", None);
    let b = server("nosock-b", "1", "00-00-AA-00-00-1B", Some(&hub(&a)));
    let to = Addr { net: [0, 0, 0, 1], host: [0, 0, 0xAA, 0, 0, 0x1B], socket: 77 };
    let started = std::time::Instant::now();
    assert_eq!(Spp::connect(&a.client, to).err(), Some(Error::NoAnswer));
    assert!(started.elapsed() < Duration::from_secs(3), "not waited out: {:?}", started.elapsed());
    let started = std::time::Instant::now();
    assert!(a.client.exchange(&[to], 2, &[0; 4], Duration::from_secs(5)).is_empty());
    assert!(started.elapsed() < Duration::from_secs(3), "not waited out: {:?}", started.elapsed());
    drop(b);
}

#[test]
fn a_connection_opening_to_a_network_out_of_reach_ends_when_a_router_says_so() {
    for number in [error::DESTINATION_UNREACHABLE, error::HOP_COUNT_EXCEEDED, error::RESOURCE_LIMITS] {
        assert_eq!(end_by(number, true), Some(Error::NoAnswer), "{number:o}");
        // The way there may come back for one that is open.
        assert_eq!(end_by(number, false), None, "{number:o}");
    }
    assert_eq!(end_by(error::NO_SOCKET, false), Some(Error::Lost));
    assert_eq!(end_by(error::PROTOCOL_VIOLATION, true), None);
    assert_eq!(end_by(error::PROTOCOL_VIOLATION, false), Some(Error::Lost));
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
    // A service only network 2's Clearinghouse has is found by the ring.
    let far = Name::new("Far Files", "Drongo", "Xerox");
    b.chs.create_object(&far).unwrap();
    b.chs.add_item(&far, crate::chs::property::ADDRESS_LIST, &[1, 0, 2, 0, 0xAA00, 0x2B, 0]).unwrap();
    let (found, at) = crate::xns::client::clearinghouse::locate(&a.client, &a.chs, &far, None).expect("found on network 2");
    assert_eq!((found, at.net), (far, [0, 0, 0, 2]));
}

#[test]
fn compare_databases_copies_what_each_clearinghouse_lacks_both_ways() {
    let a = server("cmp-a", "1", "00-00-AA-00-00-4A", None);
    let b = server("cmp-b", "1", "00-00-AA-00-00-4B", Some(&hub(&a)));
    let ada = Name::new("Ada", "Drongo", "Xerox");
    let team = Name::new("Team", "Drongo", "Xerox");
    a.chs.create_object(&ada).unwrap();
    a.chs.add_item(&ada, 10000, &[1, 2, 3]).unwrap();
    b.chs.create_object(&team).unwrap();
    b.chs.add_group(&team, 3, std::slice::from_ref(&ada)).unwrap();
    // Both have Shared, with different descriptions.
    let shared = Name::new("Shared", "Drongo", "Xerox");
    for s in [&a, &b] {
        s.chs.create_object(&shared).unwrap();
    }
    a.chs.add_item(&shared, 10005, &[1]).unwrap();
    b.chs.add_item(&shared, 10005, &[2]).unwrap();
    // The comparing administrator is known to the other Clearinghouse.
    let admin = Name::new("Admin", "Drongo", "Xerox");
    crate::xns::add_user(&b.chs, &admin, "secret", None, "Admin").unwrap();
    let who = || Some(Who::new(admin.clone(), "secret"));
    let mut r = crate::xns::client::clearinghouse::Remote::open(&a.client, courier_at([0, 0, 0, 1], [0, 0, 0xAA, 0, 0, 0x4B]), who()).unwrap();
    let o = crate::chs::compare::compare(&a.chs, &mut r).unwrap();
    r.close();
    assert!(o.domains >= 1, "{o:?}");
    assert_eq!(a.chs.retrieve_members(&team, 3).unwrap().1, vec![ada.clone()], "the group came here");
    assert_eq!(b.chs.retrieve_item(&ada, 10000).unwrap().1, vec![1, 2, 3], "the user went there");
    assert_eq!(o.refused, 0, "{o:?}");
    assert_eq!(a.chs.retrieve_item(&shared, 10005).unwrap().1, vec![1], "a differing value is left alone");
    // A second comparison finds only the difference.
    let mut r = crate::xns::client::clearinghouse::Remote::open(&a.client, courier_at([0, 0, 0, 1], [0, 0, 0xAA, 0, 0, 0x4B]), who()).unwrap();
    let again = crate::chs::compare::compare(&a.chs, &mut r).unwrap();
    assert_eq!((again.pulled, again.pushed), (0, 0), "{again:?}");
    assert_eq!(again.differing, o.differing, "only the differences stay: the shared entry and each server's own entry");
}

#[test]
fn each_filing_call_carries_the_callers_own_verifier() {
    use super::filing::{Filing, Identity};
    use crate::xns::authentication::{check_for, Conversation, Credentials, Freshness};
    // Services 11.2 checks every call's verifier against the credentials
    // of Logon (NSFileCourierServerImpl CheckSessionAndVerifier): what the
    // server returned beside the token would be refused.
    let a = server("verify-a", "1", "00-00-AA-00-00-5A", None);
    let b = server("verify-b", "1", "00-00-AA-00-00-5B", Some(&hub(&a)));
    let host = [0, 0, 0xAA, 0, 0, 0x5B];
    let to = courier_at([0, 0, 0, 1], host);
    let volume = Name::parse(&b.fs.volumes().unwrap()[0].name, &Name::default());
    let ada = Name::new("Ada", "Drongo", "Xerox");
    crate::xns::add_user(&b.chs, &ada, "secret", None, "Ada").unwrap();
    let who = Who::new(ada.clone(), "secret");
    let key = who.key;
    let verifier = |session: Vec<u8>| {
        let mut r = Reader::new(&session);
        r.long().unwrap();
        r.words().unwrap()
    };
    let mut simple = Filing::logon(&a.client, to, &volume, Identity::Simple(Some(who))).unwrap();
    assert_eq!(verifier(simple.session()), [key], "the hashed password");
    simple.logoff();

    let dir = crate::xns::Directory { db: b.chs.clone(), server: volume.clone(), address: to, clock_offset: 0, shift: crate::time::Shift::NONE, counters: Arc::default() };
    let own = Conversation::own(&b.chs, &ada, &volume, host, 0).expect("B keeps its volume's key");
    let mut r = Reader::new(own.credentials());
    r.word().unwrap();
    let value = r.words().unwrap();
    let mut strong = Filing::logon(&a.client, to, &volume, Identity::Strong(Box::new(own))).unwrap();
    let mut last = 0;
    for _ in 0..3 {
        let c = Credentials::Strong { value: value.clone(), verifier: verifier(strong.session()) };
        let agent = check_for(&dir, &c, &volume, Freshness::Around(60)).expect("a verifier of this conversation");
        let stamp = u64::from_be_bytes(agent.stamp.unwrap());
        assert!(stamp > last, "later than the call before");
        last = stamp;
    }
    strong.logoff();
}

/// A backup over 64 MB on another server's File Service could be stored
/// and not brought back: what came for an immediate sink was held in
/// memory, and that many bytes at the most.
#[test]
fn a_file_over_64_mb_goes_to_another_server_and_comes_back_whole() {
    use super::filing::{Filing, Identity};
    use crate::xns::filing::attributes::{string_value, Attribute, NAME};
    let a = server("large-a", "1", "00-00-AA-00-00-6A", None);
    let b = server("large-b", "1", "00-00-AA-00-00-6B", Some(&hub(&a)));
    let to = courier_at([0, 0, 0, 1], [0, 0, 0xAA, 0, 0, 0x6B]);
    let volume = b.fs.volumes().unwrap()[0].name.clone();
    let ada = Name::new("Ada", "Drongo", "Xerox");
    crate::xns::add_user(&b.chs, &ada, "secret", None, "Ada").unwrap();
    b.fs.add_drawer(&volume, "Backups", &ada.to_string(), 0).unwrap();
    b.refresh_services();
    let mut f = Filing::logon(&a.client, to, &Name::parse(&volume, &Name::default()), Identity::Simple(Some(Who::new(ada, "secret")))).unwrap();
    let drawer = f.open("Backups").unwrap();
    let data: Vec<u8> = (0..crate::xns::courier::MAX_BULK as u32 + 5).map(|n| (n % 251) as u8).collect();
    let file = f.store(drawer, &[Attribute { kind: NAME, value: string_value(b"Large") }], &data).unwrap();
    let mut back = Spool::create(&std::env::temp_dir()).unwrap();
    f.retrieve_to(file, &mut back).unwrap();
    back.close().unwrap();
    assert!(std::fs::read(back.path()).unwrap() == data, "as it was stored");
    assert_eq!(f.retrieve(file), Err(super::filing::Failure::Net(Error::TooLong)), "too much for memory");
    f.logoff();
}

#[test]
fn the_mail_management_and_filing_subset_programs_are_answered_and_listed() {
    let a = server("programs-a", "1", "00-00-AA-00-00-6A", None);
    let b = server("programs-b", "1", "00-00-AA-00-00-6B", Some(&hub(&a)));
    b.enable_service(crate::catalog::Service::Mail).unwrap();
    let mut c = Courier::open(&a.client, courier_at([0, 0, 0, 1], [0, 0, 0xAA, 0, 0, 0x6B])).unwrap();
    for (program, low, high) in [(135, 2, 2), (1500, 1, 1)] {
        let Reply::Reject { reason: 1, .. } = c.call(program, 9, 0, &[], None).unwrap() else { panic!("{program} is not exported") };
        // And its own version is taken: only the arguments are wanting.
        assert!(!matches!(c.call(program, low, 0, &[], None), Ok(Reply::Reject { reason: 0 | 1, .. })), "{program} version {low}");
        assert_eq!(low, high);
    }
}

/// A Courier server that sends its version pair with its first answer, as
/// GlobalView's and SDS 14's do: every call returns nothing.
struct LateVersions {
    met: bool,
}

impl crate::xns::spp::Client for LateVersions {
    fn data(&mut self, _: u8, data: &[u8], eom: bool) -> Vec<crate::xns::spp::Out> {
        if !eom {
            return Vec::new();
        }
        let call = if self.met { data } else { data.strip_prefix(&[0, 3, 0, 3]).unwrap_or(data) };
        let mut w = Writer::default();
        if !std::mem::replace(&mut self.met, true) {
            w.word(VERSION).word(VERSION);
        }
        w.word(2).bytes(&call[2..4]);
        vec![crate::xns::spp::Out { sst: SST_COURIER, data: w.done(), eom: true, attention: false }]
    }

    fn attention(&mut self, _: u8) -> Vec<crate::xns::spp::Out> {
        Vec::new()
    }
}

/// Rule: nothing waits for the other end's version pair before a call.
#[test]
fn a_courier_server_that_sends_its_versions_with_its_first_answer_is_called() {
    use std::io::{Read, Write};
    const HOST: [u8; 6] = [2, 0, 0xAA, 0, 0, 0x3B];
    let a = server("late", "1", "00-00-AA-00-00-3A", None);
    let mut wire = std::net::TcpStream::connect(hub(&a)).unwrap();
    std::thread::spawn(move || {
        let here = Here { net: [0, 0, 0, 1], host: HOST };
        let mut open: Option<crate::xns::spp::Connection<LateVersions>> = None;
        let mut len = [0; 2];
        while wire.read_exact(&mut len).is_ok() {
            let mut f = vec![0; usize::from(u16::from_be_bytes(len))];
            wire.read_exact(&mut f).unwrap();
            let Some(p) = f.get(14..).and_then(Packet::parse).filter(|p| p.dst.host == HOST) else { continue };
            if open.is_none() {
                open = crate::xns::spp::Connection::open(&p, here, 9, LateVersions { met: false }, Duration::ZERO);
            }
            for idp in open.iter_mut().flat_map(|c| c.receive(&p, Duration::ZERO)) {
                let frame = [&f[6..12], &HOST[..], &ET_XNS[..], &idp[..]].concat();
                wire.write_all(&(frame.len() as u16).to_be_bytes()).unwrap();
                wire.write_all(&frame).unwrap();
            }
        }
    });
    let mut c = Courier::open(&a.client, courier_at([0, 0, 0, 1], HOST)).expect("a session");
    for _ in 0..2 {
        assert_eq!(c.call(1421, 1, 1, &[0; 4], None), Ok(Reply::Return { results: Vec::new(), bulk: None }));
    }
}

#[test]
fn a_routing_response_from_beyond_a_router_is_not_learned() {
    let ep = Endpoint::new();
    let here = Here { net: [0, 0, 0, 1], host: [0, 0, 0xAA, 0, 0, 0x1A] };
    let router = [0, 0, 0xAA, 0, 0, 0x1B];
    let told = |hops: u8, net: u8| {
        let src = Addr { net: here.net, host: router, socket: rip::SOCKET };
        let mut pkt = rip::responses(here, src, &[([0, 0, 0, net], 1)]).remove(0);
        pkt[4] = hops;
        ep.receive(here, &[&here.host[..], &router, &crate::ET_XNS, &pkt].concat());
    };
    told(1, 8);
    told(0, 9);
    let nets: Vec<_> = lock(&ep.routers).routes().iter().map(|r| r.net).collect();
    assert_eq!(nets, [[0, 0, 0, 9]]);
}

#[test]
fn a_network_no_router_has_told_of_is_asked_for_and_reached_at_once() {
    use std::io::{Read, Write};
    const ROUTER: [u8; 6] = [2, 0, 0xAA, 0, 0, 0x4B];
    let far = Addr { net: [0, 0, 0, 9], host: [2, 0, 0xAA, 0, 0, 0x4C], socket: 0 };
    let a = server("ask-router", "1", "00-00-AA-00-00-4A", None);
    let mut wire = std::net::TcpStream::connect(hub(&a)).unwrap();
    // A router that announces nothing: it answers a request for network 9
    // and echoes for the host there.
    std::thread::spawn(move || {
        let here = Here { net: [0, 0, 0, 1], host: ROUTER };
        let mut len = [0; 2];
        while wire.read_exact(&mut len).is_ok() {
            let mut f = vec![0; usize::from(u16::from_be_bytes(len))];
            wire.read_exact(&mut f).unwrap();
            let Some(p) = f.get(14..).and_then(Packet::parse) else { continue };
            let answer = if p.ptype == idp::ROUTING && p.data == [0, 1, 0, 0, 0, 9, 0, 16] {
                rip::answer(&f[14..], here, &[(far.net, 1)]).unwrap().remove(0)
            } else if p.ptype == crate::IDP_ECHO && f[..6] == ROUTER && p.dst.host == far.host {
                idp::build(crate::IDP_ECHO, p.src, p.dst, &[&[0, 2], &p.data[2..]].concat())
            } else {
                continue;
            };
            let frame = [&f[6..12], &ROUTER[..], &ET_XNS[..], &answer[..]].concat();
            wire.write_all(&(frame.len() as u16).to_be_bytes()).unwrap();
            wire.write_all(&frame).unwrap();
        }
    });
    // The hub has the router once it hears it: until then nobody answers.
    assert!((0..20).any(|_| a.client.echo(far, Duration::from_millis(200))));
}
