use super::super::term::Script;
use super::super::Session;
use crate::prefix::Prefix;
use crate::xns::diagnostics::Counts;
use crate::server::Server;
use std::sync::atomic::Ordering;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

fn session(srv: &Arc<Server>, keys: &str) -> String {
    let mut t = Script { ahead: true, ..Script::typing(keys) };
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), false);
        s.run();
    }
    t.out
}

#[test]
fn the_diagnostics_are_a_context_of_their_own_open_to_anyone() {
    let srv = server("only-after");
    let out = session(&srv, "show eth\r\x18test\rshow eth\r3\rreset context\r");
    assert!(out.contains("Test\nThe Diagnostics commands are now available.\nTest>"), "{out}");
    assert!(out.ends_with("\n>"), "Reset Context leaves it: {out}");
    assert!(!out[..out.find("Test\n").unwrap()].contains("Interval choices"), "{out}");
    assert!(out.contains("\n        Interval choices:\n        1    Statistics since server was booted\n        2    Incremental statistics since reset\n        3    Reset statistics counters\n"), "{out}");
    assert!(out.contains("Statistics counters reset\nDone.\nTest>"), "{out}");
}

#[test]
fn ethernet_statistics_are_laid_out_as_show_ether_stat_impl_lays_them_out() {
    let srv = server("ether");
    srv.ethernet.received.store(100, Ordering::Relaxed);
    srv.ethernet.echoed.store(7, Ordering::Relaxed);
    let out = session(&srv, "test\rshow eth\r2\rshow eth\r3\rshow eth\r1\r");
    // No base yet: the heading, then the message; a reset with no base
    // says so too before it resets.
    let first = &out[out.find("Statistics at ").unwrap()..];
    assert!(first.contains(" since reset\n\nNo statistics first time around--counters don't have a base time\n"), "{first}");
    assert!(out.contains("No statistics first time around--counters don't have a base time\nStatistics counters reset\n"), "{out}");
    let booted = &out[out.rfind(" since server was booted\n\n").unwrap()..];
    assert!(booted.contains(" (since "), "{booted}");
    assert!(booted.contains("         7            Echo server packets echoed\n         0            Echo server bytes echoed\n       100            Packets Received\n"), "{booted}");
    assert!(!booted.contains("Words Received"), "a counter at 0 is left out: {booted}");
    assert!(!booted.contains("Bits per second"), "since boot gives no rates: {booted}");
    assert!(!booted.contains("collisions"), "{booted}");
    // After a reset, the increments start again from nothing.
    srv.ethernet.received.store(105, Ordering::Relaxed);
    let out = session(&srv, "test\rshow eth\r3\rshow eth\r2\r");
    let inc = &out[out.rfind(" since reset").unwrap()..];
    assert!(!inc.contains("Packets Received"), "{inc}");
    assert!(inc.contains("Echo server packets echoed\n"), "{inc}");
}

#[test]
fn elapsed_time_is_said_in_days_hours_minutes_and_seconds() {
    assert_eq!(super::elapsed(0), "");
    assert_eq!(super::elapsed(1), "1 second");
    assert_eq!(super::elapsed(86400 + 2 * 3600 + 60), "1 day, 2 hours, 1 minute");
    assert_eq!(super::elapsed(2 * 86400 + 5), "2 days, 5 seconds");
}

#[test]
fn rates_are_bits_per_second_of_the_increment() {
    let c = crate::net::EtherCount { words_received: 600, words_sent: 60, ..Default::default() };
    let text = super::statistics(Some((c, 0)), 60, " since reset", true);
    assert!(text.contains("       160            Bits per second received\n        16            Bits per second sent\n"), "{text}");
    assert!(text.contains("\n1 minute (since "), "{text}");
}

#[test]
fn tests_of_hardware_drongo_has_not_got_say_so_as_services_does() {
    let srv = server("hardware");
    let ecs = crate::catalog::Service::ExternalCommunication;
    srv.disable_service(ecs).unwrap();
    let out = session(&srv, "test\rdialer\rciu\rrs232c\r");
    assert_eq!(out.matches("The RS232C software is not running. Cannot do test.\n").count(), 3, "without the External Communication Service: {out}");
    assert!(!out.contains("Now manually boot"), "{out}");
    srv.run_service(ecs).unwrap();
    srv.stop_service(ecs).unwrap();
    // The CIU test goes on after the note, and Break ends it early.
    let out = session(&srv, "test\rdialer\rrs232c\rciu\r\x03");
    let note = "NOTE: The External Communication Service's CIU Service is not running. Should run test on local ports only.\n";
    for after in ["No RS232C port with dialer found. Test aborted.\n", "No RS232C port found. Test aborted.\n", "Now manually boot the unit. The test will take 2 minutes.\nPress Break key to abort.\nNo boot request was received within the time limit.\n"] {
        assert!(out.contains(&format!("{note}{after}")), "{after}: {out}");
    }
}

fn server_on(tag: &str, processor: &str, hub: Option<&str>) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    match hub {
        Some(a) => {
            p.set("Network", "Attachment", "Join NetHub").unwrap();
            p.set("Network", "NetHub Address", a).unwrap();
        }
        None => p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap(),
    }
    p.set("Server", "Processor Number", processor).unwrap();
    Server::start(p).unwrap()
}

/// The hub address of a server that hosts one.
fn hub(s: &Server) -> String {
    s.attachment().strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap().to_string()
}

#[test]
fn an_echo_test_to_another_server_shows_its_parameters_its_marks_and_its_results() {
    let a = server_on("echo-a", "00-00-AA-00-00-5A", None);
    let _b = server_on("echo-b", "00-00-AA-00-00-5B", Some(&hub(&a)));
    // Local, feedback, All 0's, sizes from 2 to 4, waiting; some keys that
    // do nothing, then Break.
    let out = session(&a, &format!("test\recho\r\r?1.0AA00005BH.\r\x18y\r\x182\r\r\x184\r\r{}\x03", "x".repeat(5)));
    assert!(out.contains("Echo destination name or address:  ?\nexamples of name: Ajax\n"), "{out}");
    let here = "    = 0-001.2-852-126-810. = 1B.25200000132B. = 1H.0AA00005AH.\n";
    let there = "    = 0-001.2-852-126-811. = 1B.25200000133B. = 1H.0AA00005BH.\n";
    let name = a.name();
    let want = format!("\n  Echo Test Parameters\n\nLocal network Address: {name}\n{here}Echo Source: {name}\n{here}Echo source is local.\nEcho destination: 1.0AA00005BH.\n{there}Data pattern: All 0's\nMinimum packet size in bytes: 2\nMaximum packet size in bytes: 4\nThe test will wait for a response before sending the next packet.\nReal-time feedback keys:\n        Each '!' represents a successful echo operation.\n");
    assert!(out.contains(&want), "{want}\nin {out}");
    let shown = &out[out.find("Echo test is started. Press Break key to stop.\n").expect("started")..];
    assert!(shown.contains("!!:!!:"), "{shown}");
    assert!(shown.matches('!').count() > 10, "packets go without a key typed: {shown}");
    assert!(shown.contains("\nFinal Results\n\n"), "{shown}");
    assert!(shown.contains("Percent packets transmitted that were received correctly\nDone.\n"), "{shown}");
}

#[test]
fn echo_results_leave_out_what_did_not_happen_and_give_the_averages_at_the_end() {
    let c = Counts { attempted: 200, good: 150, timed_out: 50, late: 0, average_delay: 7, ..Counts::default() };
    let line = |n: u32, name: &str| format!("{n:>10}{:12}{name}\n", "");
    let counts = line(200, "Total number of packets attempted") + &line(150, "Total number of good packets received") + &line(50, "Number of timed-out packets");
    assert_eq!(super::echo_results(&c, false), format!("\nIntermediate Results\n\n{counts}"));
    let end = line(7, "Average round trip delay in milliseconds") + &line(75, "Percent packets transmitted that were received correctly");
    assert_eq!(super::echo_results(&c, true), format!("\nFinal Results\n\n{counts}{end}"));
}

#[test]
fn an_echo_test_to_this_server_is_not_run() {
    let a = server_on("echo-self", "00-00-AA-00-00-6A", None);
    let out = session(&a, "test\recho\r\r1.0AA00006AH.\r\r\r\r\r\r");
    assert!(out.contains("  Echo Test Parameters\n"), "{out}");
    assert!(out.contains("Echo test source and destination identical.  Test not run.\nTest>"), "{out}");
}

#[test]
fn echo_asks_services_questions_in_services_order_with_its_ranges_and_defaults() {
    let a = server_on("echo-ask", "00-00-AA-00-00-7A", None);
    // Local; a destination nobody answers; no feedback; Constant (170);
    // sizes 2 and 512 (1 and 513 refused); no waiting, 100 ms (40000
    // refused); then Break.
    let out = session(&a, "test\recho\r\r1.0AA00007BH.\r\r\x184\r\r\x181\r\r\x18513\r\r\x18n\r\x1840000\r\r\x03");
    let mut at = 0;
    for want in [
        "        Echo Source:\n        1    Local\n        2    Remote\n",
        "Echo destination name or address",
        "Display real-time feedback ? (Y/N)",
        "        Data pattern:\n        1    Incrementing\n        2    All 0's\n        3    All 1's\n        4    Constant\n",
        "Enter constant value:  170",
        "Minimum packet size in bytes:  2",
        "1\nNumber out of range\nMinimum packet size in bytes:  2",
        "Maximum packet size in bytes:  512",
        "513\nNumber out of range\nMaximum packet size in bytes:  512",
        "Wait for response before sending next packet (Y/N)",
        "Enter delay between packets in milliseconds:  100",
        "40000\nNumber out of range\n",
        "Echo source is local.\n",
        "Data pattern: Constant = 170\nMinimum packet size in bytes: 2\nMaximum packet size in bytes: 512\nThe test will NOT wait for a response before sending the next packet: Delay between packets = 100\n",
    ] {
        let Some(i) = out[at..].find(want) else { panic!("{want:?} after {at} in {out}") };
        at += i;
    }
    assert!(!out.contains("Real-time feedback keys"), "{out}");
}

#[test]
fn an_echo_from_a_remote_source_is_run_by_that_server() {
    let a = server_on("echo-from", "00-00-AA-00-00-8A", None);
    let b = server_on("echo-at", "00-00-AA-00-00-8B", Some(&hub(&a)));
    let _c = server_on("echo-to", "00-00-AA-00-00-8C", Some(&hub(&a)));
    let sent = |s: &Server| s.ethernet.read().sent;
    let before = sent(&b);
    let out = session(&a, &format!("test\recho\r\x182\r1.0AA00008BH.\r1.0AA00008CH.\r\r\r\r\r{}\x03", "x".repeat(5)));
    assert!(out.contains("Echo source name or address"), "{out}");
    assert!(!out.contains("Display real-time feedback"), "{out}");
    assert!(out.contains("Echo Source: 1.0AA00008BH.\n") && out.contains("\nEcho source is remote.\n"), "{out}");
    assert!(out.contains("Echo test is started. Press Break key to stop.\n\nFinal Results\n\n"), "{out}");
    assert!(out.contains("Total number of good packets received\n") && out.contains("received correctly\nDone.\n"), "{out}");
    assert!(sent(&b) > before + 20, "the source sent: {before} {}", sent(&b));
    assert_eq!(b.echo_tests.running(), 0, "and has forgotten the test");
}

#[test]
fn list_servers_in_test_gives_each_ones_description_and_address_and_offers_the_first_to_echo() {
    let srv = server("list-servers");
    let out = session(&srv, "test\rlist servers\r\x18a:b:c:d\r\recho\r\r\r\r\r\r\r\r");
    assert!(out.contains("Error: There are more than 2 \":\"s in name. Please try again.\nPattern:  *"), "{out}");
    let name = srv.name();
    let (d, o) = srv.domain();
    let want = format!("Servers matching \"*:{d}:{o}\"\n\nPress Break key to cancel.\nEnquiring Network Servers from Clearinghouse...\n\nServers in {d}:{o}\n");
    assert!(out.contains(&want), "{want}\nin {out}");
    assert!(out.contains("\n    = 0-001.") && out.contains("H.\nDone.\nTest>"), "{out}");
    assert!(out.contains(&format!("Echo destination name or address:  {name}")), "{out}");
    let out = session(&srv, "test\rlist servers\r\x18Zz*\r");
    assert!(out.contains("Enquiring Network Servers from Clearinghouse...\nNo servers found.\nDone.\n"), "{out}");
}

#[test]
fn an_echo_partner_that_cannot_be_reached_by_what_was_typed_is_asked_for_again() {
    let a = server_on("echo-wrong", "00-00-AA-00-00-9A", None);
    let out = session(&a, "test\recho\r\r1.0AA00009BH\rx.1.\r1.2.x\rNobody\rNobody:Nowhere\rme\r\r\r\r\r\r");
    for why in ["! invalid host number format.", "! invalid net number format.", "! invalid socket number format.", "Name not found in that domain.", "No such domain."] {
        assert!(out.contains(&format!("{why}\nPlease try again.\n")), "{why}: {out}");
    }
    assert!(out.contains("Echo test source and destination identical.  Test not run."), "{out}");
}
