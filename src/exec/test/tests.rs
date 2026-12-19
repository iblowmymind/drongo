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
    assert!(out.contains("\nInterval choices:\n1 Statistics since server was booted\n2 Incremental statistics since reset\n3 Reset statistics counters\n"), "{out}");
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
