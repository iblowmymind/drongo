use super::super::term::Script;
use super::super::Session;
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::prefix::Prefix;
use crate::server::Server;
use crate::xns::gap::{Gate, Refusal};
use std::io::{Read, Write};
use std::sync::Arc;

fn run(srv: &Arc<Server>, typed: &str) -> String {
    let mut t = Script::typing(typed);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    t.out.replace('\x07', "")
}

#[test]
fn a_port_added_while_stopped_is_registered_and_its_line_reaches_its_host() {
    let d = std::env::temp_dir().join(format!("drongo-ecsx-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(p).unwrap();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let host = l.local_addr().unwrap().to_string();

    let out = run(&srv, "external communication service\radd rs232c port\r");
    assert!(out.contains("Can't change configuration data file while External Communication Service is running."), "{out}");

    srv.stop_service(Service::ExternalCommunication).unwrap();
    // Name, description, use 1, connected to 1, line 2, 8 bits, no parity,
    // one stop bit, 9600, full duplex, XOn/XOff (defaults), DTE, no
    // dialer, no access control, host; confirm; no more.
    let typed = format!("external communication service\radd rs232c port\rVax\rThe VAX\r1\r1\r2\r4\r1\r1\r13\r1\ry\r\r\r2\rn\rn\r{host}\ry\rn\rlist rs232c ports\rdescribe rs232c port\r1\r");
    let out = run(&srv, &typed);
    assert!(out.contains("        Type of use for which port is intended\n        1    Asynchronous Terminal Emulation\n"), "{out}");
    assert!(out.contains("Done.  RS232C port Vax:Drongo:Xerox has been added."), "{out}");
    assert!(out.contains("Local Ports\nport   name   owning service type   description\n 2,  Vax:Drongo:Xerox,  Asyn OUT,  The VAX"), "{out}");
    assert!(out.contains("Line speed: 9600 bps\n") && out.contains("Flow control: XOff/XOn, XOn: 21, XOff: 23\n"), "{out}");
    let vax = Name::new("Vax", "Drongo", "Xerox");
    let data = srv.chs.retrieve_item(&vax, property::RS232C_DATA).unwrap();
    assert_eq!(data.1[3], 2, "the line number in rs232CData");
    assert_eq!(data.1[9..12], [1, 0o21, 0o23], "flow control: its type first, then XOn and XOff");

    // The line is had only while the service runs, and once at a time.
    let gw = srv.services_now().gateway.unwrap();
    assert!(matches!(gw.open(Gate::Line(2), "WS"), Err(Refusal::TransmissionMediumUnavailable)));
    srv.start_service(Service::ExternalCommunication).unwrap();
    assert!(matches!(gw.open(Gate::Line(3), "WS"), Err(Refusal::NoCommunicationHardware)));
    let t = gw.open(Gate::Line(2), "WS").unwrap();
    let (mut c, _) = l.accept().unwrap();
    assert!(matches!(gw.open(Gate::Line(2), "WS2"), Err(Refusal::TerminalAddressInUse)));
    c.write_all(b"VMS login: ").unwrap();
    let shown = t.output.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
    assert_eq!(shown, b"VMS login: ");
    t.keys.send(b'x').unwrap();
    let mut b = [0u8; 1];
    c.read_exact(&mut b).unwrap();
    assert_eq!(&b, b"x");

    // Its statistics, as Services gives an asynchronous line: the state,
    // the session, then the use since boot; "All ports" is offered last.
    let out = run(&srv, "external communication service\rshow rs232c port statistics\r1\r");
    assert!(out.contains("        Which port\n        1    Vax\n        2    All ports\n"), "{out}");
    assert!(out.contains("Current state: in use\nUser: WS. Session Length: 0 minutes\nTotal characters sent: 1. Total characters received: 11.\nParity errors: 0. Percentage of characters with parity error: 0%.\nSince boot: Total time: "), "{out}");
    assert!(out.contains(" minutes. Number of connections: 1. Percent utilized: ") && out.contains("Connect time: Total: 0 minutes. Minimum: 0 minutes. Maximum: 0 minutes.\n"), "{out}");
    assert!(!out.contains("denied requests") && !out.contains("Dialing failures"), "{out}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn ports_on_a_communication_interface_unit_are_numbered_by_board_and_listed_under_it() {
    let srv = server("ciu");
    srv.stop_service(Service::ExternalCommunication).ok();
    let out = run(&srv, "external communication service\radd communication interface unit\rLab873\rLab CIU\r2\r00-00-AA-00-01-23\ry\rn\rlist communication interface units\r");
    assert!(out.contains("Done.  Communication Interface Unit Lab873:Drongo:Xerox has been added."), "{out}");
    assert!(out.contains(" Lab873:Drongo:Xerox  Net 0-001, Processor 2-852-127-011, Lab CIU"), "{out}");
    // A port on its board B, second port.
    let typed = "external communication service\radd rs232c port\rLabPort\rOn the CIU\r1\r2\r1\r6\r4\r1\r1\r13\r1\rn\r2\rn\rn\rn\rlocalhost:23\ry\rn\rlist rs232c ports\rdescribe rs232c port\r1\rdelete communication interface unit\r1\r";
    let out = run(&srv, typed);
    assert!(out.contains("        Select port number\n        1    A1\n        2    A2\n        3    A3\n        4    A4\n        5    B1\n        6    B2\n        7    B3\n        8    B4\n"), "{out}");
    assert!(out.contains("Ports on CIU: Lab873:Drongo:Xerox\nport   name   owning service type   description\n B2,  LabPort:Drongo:Xerox,  Asyn OUT,  On the CIU"), "{out}");
    assert!(out.contains("CIU port: Lab873:Drongo:Xerox B2"), "{out}");
    assert!(out.contains("Delete all RS232C ports assigned to Lab873:Drongo:Xerox before deleting Communication Interface Unit."), "{out}");
    let p = srv.ecs.port("LabPort:Drongo:Xerox").unwrap().unwrap();
    assert_eq!(crate::ecs::ciu_slot(p.line), Some((0, 5)));
    let data = srv.chs.retrieve_item(&Name::new("LabPort", "Drongo", "Xerox"), property::RS232C_DATA).unwrap().1;
    assert_eq!(data[0], 1, "registered as a CIU port");
    let out = run(&srv, "external communication service\rlist all rs232c ports\rdelete any rs232c port\r1\ry\rdelete communication interface unit\r1\ry\r");
    assert!(out.contains(" B2,  LabPort:Drongo:Xerox,  Asyn OUT,  On the CIU"), "{out}");
    assert!(out.contains("Done.  RS232C port LabPort:Drongo:Xerox has been deleted."), "{out}");
    assert!(out.contains("Done.  Communication Interface Unit Lab873:Drongo:Xerox has been deleted."), "{out}");
}

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-ecs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

#[test]
fn an_unused_line_has_no_session_statistics_and_all_ports_shows_each() {
    let srv = server("stats");
    srv.stop_service(Service::ExternalCommunication).ok();
    run(&srv, "external communication service\radd rs232c port\rVax\rThe VAX\r1\r1\r2\r4\r1\r1\r13\r1\ry\r\r\r2\rn\rn\rlocalhost:23\ry\rn\r");
    let out = run(&srv, "external communication service\rshow rs232c port statistics\r2\r");
    assert!(out.contains("Name: Vax:Drongo:Xerox\nCurrent state: idle\nNo session statistics available.\nSince boot: Total time: "), "{out}");
    assert!(out.contains("Total characters sent: 0. Total characters received: 0.\nParity errors: 0. Percentage of characters with parity error: 0%.\n"), "{out}");
}
