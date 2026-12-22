use super::super::term::Script;
use super::super::Session;
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-gws-exec-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

fn run(srv: &Arc<Server>, typed: &str) -> String {
    let mut t = Script::typing(typed);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    t.out.replace('\x07', "")
}

#[test]
fn configuring_then_restarting_shows_the_maintenance_guides_screens() {
    let srv = server("config");
    let addr = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    let out = run(
        &srv,
        &format!("850/860 gateway service\radd configuration\rMike Jones\r\r\r2\r4\r{addr}\rstop\ry\rstart\rStar Gate\rPasadena gateway\ry\rlist configuration\r"),
    );
    assert!(out.contains("Enter mail clerk name:  Mike Jones\nEnter mail clerk domain:  Drongo\nEnter mail clerk organization:  Xerox\n        The equipment connected to this port is\n        1    full duplex\n        2    half duplex\n"), "{out}");
    assert!(out.contains("        Select line speed\n        1    300 bps\n        2    600 bps\n        3    1200 bps\n        4    2400 bps\n"), "{out}");
    assert!(out.contains("Done.\nGWS:Gateway Service is stopped.\n"), "{out}");
    assert!(out.contains("Gateway Service is starting\n        Service name and description unknown.\n"), "{out}");
    assert!(out.contains("Validating Clearinghouse entry for: Star Gate:Drongo:Xerox\n        A new Clearinghouse entry was created.\n        Done\nGateway Service is started.\n"), "{out}");
    assert!(out.contains("Local port: 0, Line speed: 2400 bps, Port duplex: half duplex.\nThis Gateway Service is using Mail Clerk Mike Jones:Drongo:Xerox\n"), "{out}");
    assert!(out.contains("The RS232C port is awaiting incoming calls\n0 total sessions\n0 total blocks sent\n0 good data blocks received\nDone.\n"), "{out}");
    srv.gws.stop(true);
    let n = Name::new("Star Gate", "Drongo", "Xerox");
    assert!(srv.chs.retrieve_item(&n, property::GATEWAY_SERVICE).is_ok());
    assert_eq!(srv.state(Service::Gateway), Some(crate::server::Run::Started));
}

#[test]
fn a_port_held_by_the_remote_batch_service_is_refused() {
    let srv = server("taken");
    srv.rbs.set_port(Some(&crate::rbs::Port { name: "RBSport".into(), ..crate::rbs::Port::default() })).unwrap();
    let out = run(&srv, "850/860 gateway service\radd configuration\r");
    assert!(out.contains("There is already an active entry assigned to this RS-232C port.\n"), "{out}");
}
