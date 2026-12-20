use super::super::term::Script;
use super::super::Session;
use crate::prefix::Prefix;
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
    let mut t = Script::typing(keys);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), false);
        s.run();
    }
    t.out
}

#[test]
fn the_diagnostics_are_there_only_after_test() {
    let srv = server("only-after");
    let out = session(&srv, "show eth\r\x18test\rshow eth\r3\r");
    assert!(out.contains("test\nThe Diagnostics commands are now available.\n"), "{out}");
    assert!(!out[..out.find("test\n").unwrap()].contains("Interval choices"), "{out}");
    assert!(out.contains("\n        Interval choices:\n        1    Statistics since server was booted\n        2    Incremental statistics since reset\n        3    Reset statistics counters\n"), "{out}");
    assert!(out.contains("Statistics counters reset\n"), "{out}");
}

#[test]
fn ethernet_statistics_count_frames_since_boot_and_since_a_reset() {
    let srv = server("ether");
    srv.ethernet.received.store(100, Ordering::Relaxed);
    srv.ethernet.echoed.store(7, Ordering::Relaxed);
    let out = session(&srv, "test\rshow eth\r2\rshow eth\r3\rshow eth\r1\r");
    assert!(out.contains("No statistics first time around--counters don't have a base time"), "{out}");
    assert!(out.contains(" since server was booted (since "), "{out}");
    let booted = &out[out.rfind("since server was booted").unwrap()..];
    assert!(booted.contains(&format!("{:<40}{:>12}\n", "Packets Received", 100)), "{booted}");
    assert!(booted.contains(&format!("{:<40}{:>12}\n", "Echo server packets echoed", 7)), "{booted}");
    // After a reset, the increments start again from nothing.
    srv.ethernet.received.store(105, Ordering::Relaxed);
    let out = session(&srv, "test\rshow eth\r3\rshow eth\r2\r");
    let inc = &out[out.find(" since reset").unwrap()..];
    assert!(inc.contains(&format!("{:<40}{:>12}\n", "Packets Received", 0)), "{inc}");
}

#[test]
fn tests_of_hardware_drongo_has_not_got_say_so_as_services_does() {
    let srv = server("hardware");
    let out = session(&srv, "test\rdialer\r");
    assert!(out.contains("No RS232C port with dialer found. Test aborted."), "{out}");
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

#[test]
fn an_echo_test_to_another_server_counts_every_packet_echoed_until_break() {
    let a = server_on("echo-a", "00-00-AA-00-00-5A", None);
    let hub = a.attachment().strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap().to_string();
    let b = server_on("echo-b", "00-00-AA-00-00-5B", Some(&hub));
    // Ten packets (each key typed during the test is one more), then Break.
    let out = session(&a, &format!("test\recho\r\r?1.0AA00005BH\ry\r4\r\r\ry\r{}\x03", "x".repeat(10)));
    assert!(out.contains("Echo destination name or address:  ?\nexamples of name: Ajax\n"), "{out}");
    assert!(out.contains("  Echo Test Parameters\nEcho source is local.\nLocal network Address: 0-001.2-852-126-810.0-000\nEcho destination: 0-001.2-852-126-811.0-000\nData pattern: Incrementing\nThe test will wait for a response before sending the next packet.\nReal-time feedback keys:\n"), "{out}");
    assert!(out.contains("Echo test is started. Press Break key to stop.\n!!!!!!!!!!\nFinal Results\nTotal number of packets attempted = 10\nTotal number of good packets received = 10\nNumber of late packets = 0\nNumber of timed-out packets = 0\nNumber of unexpected packets = 0\n"), "{out}");
    assert!(out.contains("Percent packets transmitted that were received correctly = 100\n"), "{out}");
    drop(b);
}

#[test]
fn an_echo_test_to_this_server_is_not_run() {
    let a = server_on("echo-self", "00-00-AA-00-00-6A", None);
    let out = session(&a, "test\recho\r\r1.0AA00006AH.\r");
    assert!(out.contains("Echo test source and destination identical.  Test not run."), "{out}");
}

#[test]
fn echo_asks_services_questions_in_services_order_with_its_ranges_and_defaults() {
    let a = server_on("echo-ask", "00-00-AA-00-00-7A", None);
    // Local; a destination nobody answers; no feedback; Constant (170);
    // sizes 2 and 512 (1 and 513 refused); no waiting, 100 ms (40000
    // refused); then Break.
    let out = session(&a, "test\recho\r\r1.0AA00007BH\rn\r3\r\r1\r\r513\r\rn\r40000\r\r\x03");
    let mut at = 0;
    for want in [
        "        Echo Source:\n        1    Local\n        2    Remote\n",
        "Echo destination name or address",
        "Display real-time feedback ? (Y/N)",
        "        Data pattern:\n",
        "Enter constant value:  170",
        "Minimum packet size in bytes:  2",
        "1\nPlease try again.\nMinimum packet size in bytes:  2",
        "Maximum packet size in bytes:  512",
        "513\nPlease try again.\nMaximum packet size in bytes:  512",
        "Wait for response before sending next packet (Y/N)",
        "Enter delay between packets in milliseconds:  100",
        "40000\nPlease try again.\n",
        "Echo source is local.\n",
        "Data pattern: Constant\nThe test will NOT wait for a response before sending the next packet: Delay between packets = 100\n",
    ] {
        let Some(i) = out[at..].find(want) else { panic!("{want:?} after {at} in {out}") };
        at += i;
    }
    assert!(!out.contains("Real-time feedback keys"), "{out}");
}

#[test]
fn an_echo_from_a_remote_source_is_not_started_here() {
    let a = server_on("echo-remote", "00-00-AA-00-00-8A", None);
    let out = session(&a, "test\recho\r2\r1.0AA00008BH\r1.0AA00008BH\recho\r2\r1.0AA00008BH\r1.0AA00008CH\r");
    assert!(out.contains("Echo source name or address"), "{out}");
    assert!(out.contains("Echo test source and destination identical.  Test not run."), "{out}");
    assert!(out.contains("Echo source is remote.\nDrongo does not start an echo test on another server.  Test not run."), "{out}");
}

#[test]
fn the_floppy_test_reads_the_inserted_image_and_never_formats_it() {
    let srv = server("floppy");
    let out = session(&srv, "test\rfloppy\r5\r");
    assert!(out.contains("        The floppy is not ready.\n        Make it ready and try again."), "{out}");
    let img = std::env::temp_dir().join(format!("drongo-test-floppy-{}.img", std::process::id()));
    std::fs::write(&img, vec![0u8; 1024]).unwrap();
    *srv.floppy.lock().unwrap() = Some(img.clone());
    let out = session(&srv, "test\rfloppy\r4\rfloppy\r5\rfloppy\r2\r");
    assert!(out.contains("        The floppy is not a diagnostic diskette.\n        Insert a diagnostic diskette and try again."), "{out}");
    assert!(out.contains("        An error was found.\n"), "a blank image is no Pilot floppy: {out}");
    assert_eq!(std::fs::read(&img).unwrap(), vec![0u8; 1024], "the image is untouched");
}

#[test]
fn list_servers_in_test_gives_each_address_in_decimal_octal_and_hexadecimal() {
    let srv = server("list-servers");
    let out = session(&srv, "test\rlist servers\r\r");
    assert!(out.contains("Press Break key to cancel.\nEnquiring Network Servers from Clearinghouse...\nServers in Drongo:Xerox\nDrongo\n    0-001."), "{out}");
    assert!(out.contains("B.") && out.contains("H."), "{out}");
}
