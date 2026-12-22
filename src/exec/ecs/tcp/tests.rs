use super::super::tests::{run, server};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::xns::gap::{Caller, Gate, Refusal};
use std::time::Duration;

const ECS: &str = "external communication service\r";

#[test]
fn tcp_hosts_are_offered_only_once_an_entry_is_set_and_the_service_runs() {
    let srv = server("tcp-entry");
    let open = || srv.services_now().gateway.unwrap().open(Gate::Tcp, Caller::Unnamed("WS"));
    let registered = |n: &str| srv.chs.retrieve_item(&Name::new(n, "Drongo", "Xerox"), property::TCP_IP_SERVICE).map(|(_, i)| crate::chs::item_string(&i).unwrap());
    let _ = srv.run_service(Service::ExternalCommunication);
    let _ = srv.start_service(Service::ExternalCommunication);
    assert!(matches!(open(), Err(Refusal::ServiceNotFound)), "nothing is offered by default");
    let out = run(&srv, &format!("{ECS}show tcp-ip services entry\rset tcp-ip services entry\r"));
    assert!(out.contains("No TCP-IP Services entry.\n"), "{out}");
    assert!(srv.ecs.tcp_entry().unwrap().is_none(), "not while the service runs: {out}");

    srv.stop_service(Service::ExternalCommunication).unwrap();
    let out = run(&srv, &format!("{ECS}set tcp-ip services entry\rInternet\rTCP hosts\ry\rshow tcp-ip services entry\r"));
    assert!(out.contains("Done.  TCP-IP Services entry Internet:Drongo:Xerox has been set."), "{out}");
    assert!(out.contains("Name: Internet:Drongo:Xerox\nDescription: TCP hosts\n"), "{out}");
    assert_eq!(registered("Internet").unwrap(), "TCP hosts");
    for p in [property::RS232C_DATA, property::ADDRESS_LIST] {
        assert!(srv.chs.retrieve_item(&Name::new("Internet", "Drongo", "Xerox"), p).is_ok(), "VP TCP reads property {p} too");
    }
    assert!(matches!(open(), Err(Refusal::ServiceNotFound)), "the service is stopped");
    let at = |i: Vec<u16>| srv.chs.set_item(&Name::new("Internet", "Drongo", "Xerox"), property::ADDRESS_LIST, &i).unwrap();
    at(vec![0; 7]);
    srv.start_service(Service::ExternalCommunication).unwrap();
    let now = srv.chs.retrieve_item(&Name::new("Internet", "Drongo", "Xerox"), property::ADDRESS_LIST).unwrap().1;
    assert_eq!(now, crate::xns::address_item(srv.courier_address()), "it follows the server's address");
    let t = open().unwrap();
    assert_eq!(t.output.recv_timeout(Duration::from_secs(5)).unwrap(), b"Host:  ");

    srv.stop_service(Service::ExternalCommunication).unwrap();
    let out = run(&srv, &format!("{ECS}delete tcp-ip services entry\ry\r"));
    assert!(out.contains("Internet:Drongo:Xerox has been deleted."), "{out}");
    assert!(registered("Internet").is_err());
}

#[test]
fn an_entry_renamed_leaves_its_old_name_and_never_takes_anothers() {
    let srv = server("tcp-rename");
    let _ = srv.stop_service(Service::ExternalCommunication);
    let there = |n: &str| srv.chs.distinguished(&Name::new(n, "Drongo", "Xerox")).is_some();
    srv.chs.create_object(&Name::new("Taken", "Drongo", "Xerox")).unwrap();
    run(&srv, &format!("{ECS}set tcp-ip services entry\rFirst\r\ry\r"));
    let out = run(&srv, &format!("{ECS}set tcp-ip services entry\r{}Taken\r\ry\r", "\x08".repeat(5)));
    assert!(out.contains("Duplicate name.  Try again."), "{out}");
    assert!(there("First"));
    run(&srv, &format!("{ECS}set tcp-ip services entry\r{}Second\r\ry\r", "\x08".repeat(5)));
    assert!(there("Second") && !there("First") && there("Taken"));
    assert_eq!(srv.ecs.tcp_entry().unwrap().unwrap().name, "Second:Drongo:Xerox");
}
