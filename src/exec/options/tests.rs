use super::super::term::Script;
use super::super::{Logon, Session, User};
use crate::catalog::Service;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-options-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

fn enabled(srv: &Arc<Server>, keys: &str) -> String {
    let mut t = Script::typing(keys);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), false);
        s.logon = Logon::Enabled(User { name: "Admin:Drongo:Xerox".into(), admin: true });
        s.run();
    }
    t.out
}

#[test]
fn every_option_is_on_in_a_new_prefix_and_listed_with_serial_and_processor_numbers() {
    let srv = server("list");
    let out = enabled(&srv, "list software options\r");
    assert!(out.contains("The Software Serial Numbers for this machine are:\n   Services Group I: "), "{out}");
    assert!(out.contains("The processor number is "), "{out}");
    assert!(out.contains("\nServices Group I\n   Standard Services Software\n"), "{out}");
    assert!(!out.contains("Software locked on"), "{out}");
}

#[test]
fn an_option_set_off_keeps_its_service_from_being_activated_and_run() {
    let srv = server("set");
    // Group I only; every option yes but the Boot Service.
    let mut keys = "set software options\ry\r1\rpw\r".to_string();
    for o in crate::prefix::options::GROUPS[0].options {
        keys.push_str(if *o == "Boot Service" { "n\r" } else { "y\r" });
    }
    keys.push_str("y\r");
    let out = enabled(&srv, &keys);
    assert!(out.contains("One password is required to configure options in that product group.\nEnter password for Services Group I: **\n"), "{out}");
    assert!(out.contains("Locking...\nConfiguration completed."), "{out}");
    assert!(!srv.prefix.licensed(Service::Boot) && srv.prefix.licensed(Service::File));
    let out = enabled(&srv, "list software options\r");
    assert!(out.contains("Software locked on ") && !out.contains("   Boot Service\n"), "{out}");
    srv.prefix.set_active(Service::Boot, false).unwrap();
    let out = enabled(&srv, "activate service\r");
    assert!(!out.contains("Boot Service activated."), "{out}");
}
