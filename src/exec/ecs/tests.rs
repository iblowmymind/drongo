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
    assert!(out.contains("Type of use for which port is intended\n1 Asynchronous Terminal Emulation\n"), "{out}");
    assert!(out.contains("Done.  RS232C port Vax:Drongo:Xerox has been added."), "{out}");
    assert!(out.contains("Local Ports\nport   name   owning service type   description\n 2,  Vax:Drongo:Xerox,  Asyn OUT,  The VAX"), "{out}");
    assert!(out.contains("Line speed: 9600 bps\n") && out.contains("Flow control: XOff/XOn, XOn: 21, XOff: 23\n"), "{out}");
    let vax = Name::new("Vax", "Drongo", "Xerox");
    let data = srv.chs.retrieve_item(&vax, property::RS232C_DATA).unwrap();
    assert_eq!(data.1[3], 2, "the line number in rs232CData");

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
    let _ = std::fs::remove_dir_all(&d);
}
