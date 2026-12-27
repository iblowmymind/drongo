use super::*;
use crate::prefix::Prefix;
use crate::server::Server;

fn server(tag: &str, processor: &str, hub: Option<&str>) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-diag-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    if hub.is_some() {
        p.set("Network", "Attachment", "Join NetHub").unwrap();
    }
    p.set("Network", "NetHub Address", hub.unwrap_or("127.0.0.1:0")).unwrap();
    p.set("Server", "Processor Number", processor).unwrap();
    Server::start(p).unwrap()
}

fn at(s: &Server) -> Addr {
    Addr { net: s.here().net, host: s.here().host, socket: 0 }
}

fn plan(to: Addr) -> Plan {
    Plan { to, count: 10, duration: Duration::from_secs(60), sizes: (2, 8), pattern: Pattern::Incrementing, pace: Pace::Answered, check: true }
}

/// Wait until `done`, for ten seconds at most.
fn until(mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < end, "it never came");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn an_echo_test_is_asked_for_in_the_eighteen_words_of_services() {
    let to = Addr { net: [0, 0, 0, 35], host: [0, 0, 0xaa, 0, 0, 9], socket: 2 };
    // The Executive's own defaults: 60 s, sizes 2 and 512, incrementing.
    let p = Plan { to, count: 0xffff, duration: Duration::from_secs(60), sizes: (2, 512), pattern: Pattern::Constant(0xaaaa), pace: Pace::Every(Duration::from_millis(100)), check: true };
    let mut w = Writer::default();
    p.write(true, &mut w);
    let mut want = Writer::default();
    want.bytes(&to.bytes()).plain(&[1, 0xffff, 0, 60000, 2, 512, 3, 0xaaaa, 0, 100, 1, 0]);
    let bytes = w.done();
    assert_eq!(bytes, want.done());
    assert_eq!(Plan::read(&mut Reader::new(&bytes)).unwrap(), (p, true));
}

#[test]
fn a_packet_counts_on_from_its_sequence_number_or_repeats_a_word() {
    assert_eq!(data(Pattern::Incrementing, 0xfffe, 4), [0xff, 0xff, 0, 0, 0, 1]);
    assert_eq!(data(Pattern::Constant(170), 5, 3), [0, 170, 0, 170]);
    assert_eq!(data(Pattern::Ones, 5, 1), [0u8; 0], "the smallest packet is its sequence number");
}

#[test]
fn a_test_sends_each_size_in_turn_and_stops_sending_at_its_count() {
    let a = server("turn", "00-00-AA-00-01-1A", None);
    let hub = a.attachment().strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap().to_string();
    let b = server("turn-to", "00-00-AA-00-01-1B", Some(&hub));
    until(|| a.client.echo(at(&b), Duration::from_millis(200)));
    let test = EchoTest::here(&a.client, plan(at(&b)), true).unwrap();
    until(|| test.counts(false).unwrap().good == 10);
    std::thread::sleep(Duration::from_millis(100));
    let c = test.counts(true).unwrap();
    assert_eq!((c.attempted, c.good, c.timed_out, c.late, c.unexpected, c.bad_data), (10, 10, 0, 0, 0, 0));
    assert_eq!(c.delays.iter().sum::<u16>(), 10);
    let marks: String = test.events().into_iter().map(Event::mark).collect();
    assert_eq!(marks, "!!!!:!!!!:!!", "sizes of 1 to 4 words");
}

#[test]
fn a_packet_nobody_answers_is_given_up() {
    let a = server("nobody", "00-00-AA-00-01-2A", None);
    let nobody = Addr { host: [0, 0, 0xaa, 0, 1, 0x2f], ..at(&a) };
    let test = EchoTest::here(&a.client, Plan { count: 1, ..plan(nobody) }, true).unwrap();
    until(|| test.counts(false).unwrap().timed_out == 1);
    assert_eq!(test.events(), [Event::TimedOut]);
    assert_eq!(test.counts(true).unwrap().good, 0);
}

#[test]
fn another_server_starts_a_test_reads_its_counts_and_stops_it() {
    let a = server("lend", "00-00-AA-00-01-3A", None);
    let hub = a.attachment().strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap().to_string();
    let b = server("lend-to", "00-00-AA-00-01-3B", Some(&hub));
    until(|| a.client.echo(at(&b), Duration::from_millis(200)));
    let s = a.diagnostics();
    let ask = |procedure, args: &[u8]| call(&s, Some(at(&b)), 0, VERSION, procedure, args);
    // Feedback goes to a caller that doesn't take it: the test goes on.
    let mut w = Writer::default();
    plan(at(&b)).write(true, &mut w);
    let Outcome::Return(test) = ask(START_ECHO, &w.done()) else { panic!("not started") };
    assert_eq!(test.len(), 4);
    let results = |stop: bool| ask(ECHO_RESULTS, &[Writer::default().bool(stop).done(), test.clone()].concat());
    until(|| matches!(results(false), Outcome::Return(r) if Counts::read(&mut Reader::new(&r)).unwrap().good == 10));
    let Outcome::Return(r) = results(true) else { panic!("no results") };
    assert_eq!(r.len(), 2 * (36 + 1 + 52));
    assert_eq!(r[72..78], [0, 26, 0, 5, r[76], r[77]], "the delays, the first up to 5 ms");
    assert_eq!(results(true), refuse(ECHO_ERROR, NO_SUCH_TEST));
    // No more than MAX_TESTS at once.
    let nobody = Plan { count: 1, ..plan(Addr { host: [0, 0, 0xaa, 0, 1, 0x3f], ..at(&a) }) };
    let mut w = Writer::default();
    nobody.write(false, &mut w);
    let args = w.done();
    for _ in 0..MAX_TESTS {
        assert!(matches!(ask(START_ECHO, &args), Outcome::Return(_)));
    }
    assert_eq!(ask(START_ECHO, &args), refuse(ECHO_ERROR, NOT_STARTED));
}

/// Services 5.0's `DiagClient` names no plan and no test.
#[test]
fn a_caller_in_version_0_has_one_test_of_the_servers_own_plan() {
    let a = server("lend-old", "00-00-AA-00-01-3C", None);
    let s = a.diagnostics();
    let nobody = |n: u8| Addr { host: [0, 0, 0xaa, 0, 2, n], ..at(&a) };
    let ask = |from: u8, procedure, args: &[u8]| call(&s, Some(nobody(from)), 0, 0, procedure, args);
    let start = Writer::default().bytes(&nobody(9).bytes()).bool(false).done();
    let (still, stop) = (Writer::default().bool(false).done(), Writer::default().bool(true).done());
    assert_eq!(ask(1, ECHO_RESULTS, &still), refuse(ECHO_ERROR, NO_SUCH_TEST));
    for _ in 0..2 * MAX_TESTS {
        assert_eq!(ask(1, START_ECHO, &start), Outcome::Return(Vec::new()), "in the place of the one before");
    }
    assert_eq!(a.echo_tests.running(), 1);
    until(|| matches!(ask(1, ECHO_RESULTS, &still), Outcome::Return(r) if Counts::read(&mut Reader::new(&r)).unwrap().attempted >= 1));
    assert_eq!(ask(2, ECHO_RESULTS, &stop), refuse(ECHO_ERROR, NO_SUCH_TEST), "another machine has none");
    assert!(matches!(ask(1, ECHO_RESULTS, &stop), Outcome::Return(r) if r.len() == 2 * (36 + 1 + 52)));
    assert_eq!(a.echo_tests.running(), 0);
    assert_eq!(Plan::of_version_0(nobody(9)).words(), (1, 256));
    let after = call(&s, None, 0, 2, ECHO_SERVER, &[]);
    assert_eq!(after, Outcome::Reject(Reject::NoSuchVersion { low: 0, high: 1 }));
}

#[test]
fn the_ethernet_and_echo_counters_are_given_with_the_time() {
    let s = Served { tests: Arc::default(), client: Endpoint::new(), ethernet: Arc::default() };
    s.ethernet.received.store(3, Ordering::Relaxed);
    s.ethernet.words_sent.store(0x1_0002, Ordering::Relaxed);
    s.ethernet.echo(20);
    let ask = |procedure, args: &[u8]| call(&s, None, 5, VERSION, procedure, args);
    let now = (XEROX_EPOCH + 5) as u32;
    assert_eq!(ask(ECHO_SERVER, &[]), Outcome::Return(Writer::default().long(1).long(20).long(now).done()));
    let Outcome::Return(r) = ask(ETHERNET_STATISTICS, &[0, 1]) else { panic!("no counters") };
    assert_eq!(r.len(), 38 * 4);
    let mut r = Reader::new(&r);
    let n: Vec<u32> = (0..38).map(|_| r.long().unwrap()).collect();
    assert_eq!((n[0], n[1], n[2], n[14], n[37]), (1, 20, 3, 0x1_0002, now));
    // There is no auto-dialer and no RS-232-C line to test.
    for p in [DIALER_TEST, START_RS232C, RS232C_RESULTS] {
        assert_eq!(ask(p, &[]), refuse(RS232C_ERROR, NO_HARDWARE));
    }
    assert_eq!(ask(ECHO_EVENT, &[]), Outcome::Reject(Reject::NoSuchProcedure));
    assert_eq!(call(&s, None, 5, 2, ECHO_SERVER, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 0, high: 1 }));
}
