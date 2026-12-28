use super::super::term::Script;
use super::super::Session;
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::prefix::Prefix;
use crate::server::Server;
use crate::xns::gap::{Caller, Gate, Refusal};
use std::io::{Read, Write};
use std::sync::Arc;

pub(super) fn run(srv: &Arc<Server>, typed: &str) -> String {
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
    assert!(!out.contains("Enter RS-232-C port name"), "{out}");

    srv.stop_service(Service::ExternalCommunication).unwrap();
    // Name, line 2, use 1, description, 8 bits, one stop bit, no parity, no
    // dialer, XOn/XOff, full duplex, 9600, no access control, host, Telnet,
    // a terminal type that is refused and one that is not; confirm; no more.
    let typed = format!("external communication service\radd rs232c port\rVax\r2\r1\rThe VAX\r4\r1\r3\rn\ry\r21\r23\r1\r12\rn\r{host}\r3\rVT 220\rVT220\ry\rn\rlist rs232c ports\rdescribe rs232c port\r1\r");
    let out = run(&srv, &typed);
    assert!(out.contains("        Type of use for which port is intended\n        1    Asynchronous Terminal Emulation\n"), "{out}");
    assert!(out.contains("Clearinghouse update complete\nDone.  RS232C port Vax has been added.\n"), "{out}");
    assert!(out.contains("port   name   owning service type   description\nLocal Ports\n 2,  Vax,  Asyn OUT,  The VAX\n"), "{out}");
    let described = "Name: Vax,  Line Number: 2.\nLine speed: 9600 bps,  Local port: 2.\nDescription: The VAX.\nPort duplex: full duplex,  Synchronous capability: asynchronous.\nPort use: Asynchronous Terminal Emulation.\n\
                     Data bits/character: eight,  Stop bits: one,  Parity: none.\nAutodialer: none.\nAccess control: World.\nPort type: terminal (DTE).\nFlow control: XOff/XOn, XOn: 21B, XOff: 23B.\n";
    assert!(out.contains(described), "{out}");
    assert!(out.contains("        Select protocol of the host\n        1    Automatic\n        2    Raw TCP\n        3    Telnet\n"), "{out}");
    assert!(out.contains("A terminal type is up to 40 characters, with no spaces.\n"), "{out}");
    assert!(out.contains(&format!("Host address: {host}.\nProtocol: Telnet, Terminal type: VT220.\n")), "{out}");
    let vax = Name::new("Vax", "Drongo", "Xerox");
    let data = srv.chs.retrieve_item(&vax, property::RS232C_DATA).unwrap();
    assert_eq!(data.1[3..5], [2, 2], "the line and its dialer's number in rs232CData");
    assert_eq!(data.1[9..12], [1, 0o21, 0o23], "flow control: its type first, then XOn and XOff");

    // Its entry says where the server is now, not where it was.
    let address = || srv.chs.retrieve_item(&vax, property::ADDRESS_LIST).unwrap().1;
    srv.prefix.set("Server", "Processor Number", "00-00-AA-00-00-B7").unwrap();
    let was = address();
    srv.start_service(Service::ExternalCommunication).unwrap();
    assert_ne!(address(), was);
    assert_eq!(address(), crate::xns::address_item(srv.courier_address()));
    srv.stop_service(Service::ExternalCommunication).unwrap();

    // The line is had only while the service runs, and once at a time.
    let gw = srv.services_now().gateway.unwrap();
    assert!(matches!(gw.open(Gate::Line(2), Caller::Unnamed("WS")), Err(Refusal::TransmissionMediumUnavailable)));
    srv.start_service(Service::ExternalCommunication).unwrap();
    assert!(matches!(gw.open(Gate::Line(3), Caller::Unnamed("WS")), Err(Refusal::NoCommunicationHardware)));
    let t = gw.open(Gate::Line(2), Caller::Unnamed("WS")).unwrap();
    let (mut c, _) = l.accept().unwrap();
    let mut offers = [0u8; 12];
    c.read_exact(&mut offers).unwrap();
    assert_eq!(offers[..3], [255, 251, 24], "a Telnet port speaks first");
    assert!(matches!(gw.open(Gate::Line(2), Caller::Unnamed("WS2")), Err(Refusal::TransmissionMediumUnavailable)));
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
    assert!(out.contains("Name: Vax, Description: The VAX.\nCurrent state: in use\nUser: WS. Session Length: 0 minutes\nLine speed: 9600 bps, Data bits/character: eight, Stop bits: one, Parity: none.\nTotal characters sent: 1. Total characters received: 11.\nParity errors: 0. Percentage of characters with parity error: 0%.\nSince boot: Total time: "), "{out}");
    assert!(out.contains(" minutes. Number of connections: 1. Percent utilized: ") && out.contains("Connect time: Total: 0 minutes. Minimum: 0 minutes. Maximum: 0 minutes.\n"), "{out}");
    assert!(!out.contains("denied requests") && !out.contains("Dialing failures"), "{out}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn ports_on_a_communication_interface_unit_are_numbered_by_board_and_listed_under_it() {
    let srv = server("ciu");
    srv.stop_service(Service::ExternalCommunication).ok();
    // No to the confirmation offers the answers again.
    let out = run(&srv, "external communication service\radd communication interface unit\rLab873\rLab CIU\r2\r00-00-AA-00-01-23\rn\r\r\r\r00-00-AA-00-01-23\ry\rn\rlist communication interface units\rlist rs232c ports\r");
    assert!(out.contains("Done.  Communication Interface Unit Lab873 has been added."), "{out}");
    assert!(out.contains(" Lab873  Net 0-001, Processor 2-852-127-011, Lab CIU\n"), "{out}");
    assert!(out.contains("Local Ports\nNone\nPorts on CIU: Lab873\nNone\n"), "{out}");
    // A port on its board B, second port: a modem for dial-in and terminal
    // emulation, always full duplex and no faster than 9600 bps.
    let typed = "external communication service\radd rs232c port\rLabPort\r1\r1\r6\r3\rn\rOn the CIU\r1\r4\r1\r3\ry\r2\rn\r12\rn\rlocalhost:23\r\r\r\ry\rn\rlist rs232c ports\rdescribe rs232c port\r1\rdelete communication interface unit\r1\r";
    let out = run(&srv, typed);
    assert!(out.contains("        Port is connected to\n        1    a Xerox 873 Communication Interface unit\n        2    a Xerox 8000 Processor\n"), "{out}");
    assert!(out.contains("        Select port number\n        1    A1\n        2    A2\n        3    A3\n        4    A4\n        5    B1\n        6    B2\n        7    B3\n        8    B4\n"), "{out}");
    assert!(out.contains("        4    IBM 3270 SNA Emulation\n        Enter choice number:"), "only SNA is reached through a CIU: {out}");
    assert!(out.contains("        1    Racal-Vadic\n        2    Ven-Tel\n        Enter choice number:"), "{out}");
    assert!(!out.contains("The equipment connected to this port is\n") && !out.contains("19200 bps"), "{out}");
    assert!(out.contains("Ports on CIU: Lab873\n B2,  LabPort,  Asyn IN/OUT,  On the CIU\n"), "{out}");
    assert!(out.contains("Line speed: 9600 bps,  CIU port: B2.\n") && out.contains("Port type: modem (DCE).\n") && !out.contains("Flow control:"), "{out}");
    assert!(out.contains("Delete all RS232C ports assigned to Lab873 before deleting Communication Interface Unit."), "{out}");
    let p = srv.ecs.port("LabPort:Drongo:Xerox").unwrap().unwrap();
    assert_eq!((p.line, crate::ecs::ciu_slot(p.line)), (69, Some((0, 5))));
    let data = srv.chs.retrieve_item(&Name::new("LabPort", "Drongo", "Xerox"), property::RS232C_DATA).unwrap().1;
    assert_eq!(data[..7], [1, 2, 1, 69, 69, 0, 3], "a CIU port of the ITS's with preemption allowed and a Ven-Tel");
    let out = run(&srv, "external communication service\rlist all rs232c ports\rdelete rs232c port\r1\rdelete communication interface unit\r1\r");
    assert!(out.contains("Name: LabPort, Description: On the CIU.\nCIU port: B2, Port use: Asynchronous Dial-in, Preemption: allowed.\nLine speed: 9600 bps, Synchronous capability: asynchronous.\nData bits/character: eight, Parity: none, Stop bits: one.\nAccess control: World.\nPort type: modem (DCE), Port duplex: full duplex, Echoing: application.\nAutodialer: Ven-Tel.\nFlow control: none.\n"), "{out}");
    assert!(out.contains("Attempting to Delete RS232C Port entry for LabPort:Drongo:Xerox from Clearinghouse.\nDone.  RS232C port LabPort has been deleted.\n"), "{out}");
    assert!(out.contains("Done.  Communication Interface Unit Lab873 has been deleted."), "{out}");
}

const ECS: &str = "external communication service\r";

#[test]
fn a_port_not_confirmed_is_asked_about_again_with_the_answers_given() {
    let srv = server("again");
    srv.stop_service(Service::ExternalCommunication).ok();
    let out = run(&srv, &format!("{ECS}add rs232c port\rVax\r2\r1\rThe VAX\r3\r2\r1\ry\r3\rn\r2\r8\rn\rhost:23\r2\rn\r\r\r\r\r\r\r\r\r\r\r\r\rn\r\r\ry\rn\r"));
    assert_eq!(out.matches("Enter RS-232-C port name").count(), 2, "{out}");
    assert!(out.contains("        Select parity\n        1    even\n        2    odd\n        3    none\n"), "{out}");
    assert!(out.contains("        Select line speed\n        1    75 bps\n") && out.contains("        13   19200 bps\n        Enter"), "{out}");
    assert!(!out.contains("RS366"), "only port 0 has an RS366: {out}");
    let p = srv.ecs.port("Vax:Drongo:Xerox").unwrap().unwrap();
    assert_eq!((p.data_bits, p.stop_bits, p.parity, p.dialer, p.full_duplex, p.speed, p.flow), (2, 1, 2, crate::ecs::Dialer::V25bis, false, 8, None));
    assert_eq!((p.host.as_str(), p.protocol), ("host:23", crate::ecs::Protocol::Raw));
    assert!(!out.contains("Terminal type given"), "raw TCP has no terminal type: {out}");
    // Change's No only ends the command.
    let out = run(&srv, &format!("{ECS}change rs232c port\r1\rUnix\r\r\r\r\r\r\r\r\r\r\r\rn\r\r\rn\r"));
    assert_eq!(out.matches("Enter RS-232-C port name").count(), 1, "{out}");
    assert!(srv.ecs.port("Unix:Drongo:Xerox").unwrap().is_none());
}

#[test]
fn a_port_for_dial_in_only_or_siemens_has_no_clearinghouse_entry_and_loses_the_one_it_had() {
    let srv = server("unentered");
    srv.stop_service(Service::ExternalCommunication).ok();
    let entered = |n: &str| srv.chs.lookup(&Name::new(n, "Drongo", "Xerox")).is_ok();
    let out = run(&srv, &format!("{ECS}add rs232c port\rMsv\r4\r6\rMSV1\r1\r8\ry\ry\rVax\r2\r1\rThe VAX\r4\r1\r3\rn\rn\r1\r12\rn\r\ry\rn\r"));
    assert!(out.contains("Done.  RS232C port Msv has been added.") && !entered("Msv") && entered("Vax"), "{out}");
    let out = run(&srv, &format!("{ECS}change rs232c port\r1\r\r\r2\ry\r\r\r\r\r\r\r\r\r\ry\r"));
    assert!(out.contains("Done.  RS232C port Vax has been changed.") && !out.contains("Clearinghouse update complete"), "{out}");
    assert!(!entered("Vax"));
    // Deleting it finds nothing to complain about in the Clearinghouse.
    let out = run(&srv, &format!("{ECS}delete rs232c port\r1\r"));
    assert!(!out.contains("MUST") && out.contains("Done.  RS232C port Vax has been deleted."), "{out}");
}

#[test]
fn hosts_reached_through_a_port_are_warned_of_when_it_is_renamed_changed_in_use_or_deleted() {
    let srv = server("warned");
    srv.stop_service(Service::ExternalCommunication).ok();
    run(&srv, &format!("{ECS}add rs232c port\rPort1\r2\r5\rBSC\r1\r8\ry\rn\radd ibm 3270 host\rBlue\rIBM\r1\r3\r2\r1\rn\r9\ry\rn\r\ry\rn\rassign ibm 3270 default host\r1\r1\r"));
    let out = run(&srv, &format!("{ECS}change rs232c port\r1\rPort2\r\r\r\r\r\ry\r"));
    assert!(out.contains("WARNING: IBM 3270 Host, Blue should be changed since it uses the RS232C port Port1 for access and that name just changed to Port2."), "{out}");
    let default = |port: &str| srv.ecs.default_host(port, crate::ecs::hosts::Family::Ibm3270).unwrap();
    assert_eq!((default("Port1:Drongo:Xerox"), default("Port2:Drongo:Xerox").as_deref()), (None, Some("Blue:Drongo:Xerox")), "the default host stays the port's");
    // Named back, then used for another family, which has no default host.
    run(&srv, &format!("{ECS}change rs232c port\r1\rPort1\r\r\r\r\r\ry\r"));
    let out = run(&srv, &format!("{ECS}change rs232c port\r1\r\r\r7\r\r\r\ry\rdescribe rs232c port\r1\rdelete rs232c port\r1\r"));
    assert_eq!(out.matches("WARNING: IBM 3270 Host, Blue should be deleted since it uses this RS232C port for access.").count(), 2, "{out}");
    assert!(out.contains("Port use: Fujitsu6650.\nDefault Host Name: None.\n"), "{out}");
    assert_eq!(default("Port1:Drongo:Xerox"), None);
}

#[test]
fn verify_leaves_the_entries_that_say_what_they_should_unless_all_are_asked_for() {
    let srv = server("verify");
    srv.stop_service(Service::ExternalCommunication).ok();
    run(&srv, &format!("{ECS}add rs232c port\rVax\r2\r1\rThe VAX\r4\r1\r3\rn\rn\r1\r12\rn\r\ry\ry\rDial\r3\r2\rn\rCallers\r4\r1\r3\rn\rn\r1\r12\r\ry\rn\r"));
    let verify = |answer: &str| run(&srv, &format!("{ECS}verify clearinghouse entries\r{answer}\r"));
    let vax = Name::new("Vax", "Drongo", "Xerox");
    let out = verify("n");
    assert!(!out.contains("Attempting") && out.contains("Clearinghouse entry verification complete."), "{out}");
    srv.chs.delete_object(&vax).unwrap();
    let out = verify("n");
    assert!(out.contains("Attempting to update entry for RS232C port, Vax:Drongo:Xerox."), "{out}");
    assert!(srv.chs.lookup(&vax).is_ok());
    let out = verify("y");
    assert!(out.contains("RS232C port, Vax:") && !out.contains("RS232C port, Dial:"), "dial-in ports have no entry: {out}");
}

pub(super) fn server(tag: &str) -> Arc<Server> {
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
    run(&srv, "external communication service\radd rs232c port\rVax\r2\r1\rThe VAX\r4\r1\r3\rn\rn\r1\r12\rn\rlocalhost:23\r\r\ry\rn\r");
    let out = run(&srv, "external communication service\rshow rs232c port statistics\r2\r");
    assert!(out.contains("Name: Vax, Description: The VAX.\nCurrent state: idle\nNo session statistics available.\nSince boot: Total time: "), "{out}");
    assert!(out.contains("Total characters sent: 0. Total characters received: 0.\n        Parity errors: 0. Percentage of characters with parity error: 0%.\n"), "{out}");
}

/// ECSOperator entry 32 deletes the ports, every family's hosts and the
/// Communication Interface Units, with their entries.
#[test]
fn an_expunged_external_communication_service_leaves_no_port_host_or_interface_unit_and_none_of_their_entries() {
    use crate::ecs::hosts::{Family, Host};
    let d = std::env::temp_dir().join(format!("drongo-ecsx-expunge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start_with(p, crate::server::Startup::Interrupted).unwrap();
    let port = crate::ecs::Port { name: "Vax:Drongo:Xerox".into(), line: 2, ..Default::default() };
    srv.put_port(None, &port).unwrap().unwrap();
    let unit = crate::ecs::Ciu { name: "Unit:Drongo:Xerox".into(), boards: 1, ..Default::default() };
    srv.put_ciu(None, &unit).unwrap().unwrap();
    let host = Host { name: "Mainframe:Drongo:Xerox".into(), family: Family::Ibm3270, port: port.name.clone(), description: String::new(), phone: String::new(), controllers: Vec::new(), address: String::new() };
    srv.ecs.put_host(None, &host).unwrap();
    crate::ecs::hosts::register(&srv.chs, &host, true, srv.courier_address()).unwrap();
    let names = ["Vax", "Unit", "Mainframe"].map(|n| Name::new(n, "Drongo", "Xerox"));
    assert!(names.iter().all(|n| srv.chs.lookup(n).is_ok()));

    srv.expunge_service(Service::ExternalCommunication, false).unwrap();
    assert!(srv.ecs.ports().unwrap().is_empty() && srv.ecs.cius().unwrap().is_empty());
    assert!(srv.ecs.hosts(Family::Ibm3270).unwrap().is_empty());
    assert!(names.iter().all(|n| srv.chs.lookup(n).is_err()));
    let _ = std::fs::remove_dir_all(&d);
}
