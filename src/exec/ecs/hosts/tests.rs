use super::super::super::term::Script;
use super::super::super::Session;
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::ecs::hosts::Family;
use crate::prefix::Prefix;
use crate::server::Server;
use crate::xns::gap::{Gate, Keys, Refusal};
use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;

fn run(srv: &Arc<Server>, typed: &str) -> String {
    let mut t = Script::typing(typed);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    t.out.replace('\x07', "")
}

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-hosts-x-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

/// An SDLC/SNA port on local line 3, as the booklet's Form 6 screen
/// adds it: autodialer, nrz, half duplex, 4800 bps.
const SNA_PORT: &str = "add rs232c port\rSna\rSNA line\r4\r1\r3\ry\r1\r2\r2\r11\ry\rn\r";

#[test]
fn an_ibm_3270_host_is_added_on_an_sna_port_as_the_booklets_screens_ask_and_registered() {
    let srv = server("add");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    let out = run(&srv, &format!("external communication service\r{SNA_PORT}"));
    assert!(out.contains("        4    IBM 3270 SNA Emulation\n        5    IBM 3270 BSC Emulation\n        6    Siemens 9750 MSV1 Emulation\n"), "{out}");
    assert!(out.contains("        The equipment connected to this port encodes data using\n        1    nrz\n        2    nrzi\n"), "{out}");
    assert!(out.contains("Done.  RS232C port Sna:Drongo:Xerox has been added."), "{out}");
    let p = srv.ecs.port("Sna:Drongo:Xerox").unwrap().unwrap();
    assert_eq!((p.usage, p.autodialer, p.nrzi, p.idle_flags, p.full_duplex, p.speed), (3, true, false, true, false, 10));

    // Development, through Sna, dialed at 5551212, one controller: XID
    // 054FD, address 193, buffers 265, 4 ports, no access control,
    // English (US).
    let typed = "external communication service\radd ibm 3270 host\rDevelopment\rFirst Floor, Rm 202\r1\ry\r5551212\r054fd\r193\r265\r4\rn\r9\ry\rn\rlocalhost:2323\ry\rn\rlist ibm 3270 hosts\r";
    let out = run(&srv, typed);
    for want in [
        "        Choose the RS232C port name through which the Host is accessed\n        1    Sna\n",
        "Is this a dial-up line? (Y/N)",
        "Enter the phone number to be dialed",
        "Enter Emulated 3276 Controller's XID",
        "Enter the Emulated 3276 Controller's address (1-255)",
        "Enter the size of buffers to IBM 3270 Host (60-512)",
        "Enter the number of ports on the emulated 3276 Controller (1-8)",
        "        Language supported by this Emulated 3276 Controller is\n        1    Austrian\n",
        "9    English (US)\n",
        "27   Japanese (Kanji)\n",
        "Is all the Emulated 3276 Controller information correct? (Y/N)",
        "Add another Emulated 3276 Controller to this IBM 3270 Host? (Y/N)",
        "Confirm this IBM 3270 Host information? (Y/N)",
        "Clearinghouse update complete\nDone.  Development (IBM 3270 Host) added.\n",
        "Add Another IBM 3270 Host? (Y/N)",
        "Name   Development\nDescription   First Floor, Rm 202\nDomain name   Drongo\nOrganization name   Xerox\nRS232C port   Sna\nLink Type   SDLC/SNA\nPhone Number   5551212\n",
        "Controller Address   193\nXID   054FD\nBuffer Size   265\nNumber of Ports on Controller   4\nLanguage   English (US)\n",
    ] {
        assert!(out.contains(want), "{want:?} in {out}");
    }
    let dev = Name::new("Development", "Drongo", "Xerox");
    let item = srv.chs.retrieve_item(&dev, property::IBM3270_HOST).unwrap().1;
    assert_eq!(crate::chs::item_string(&item).as_deref(), Some("First Floor, Rm 202"));
    assert_eq!(srv.ecs.port("Sna:Drongo:Xerox").unwrap().map(|p| crate::ecs::data_item(&p)[1]), Some(5), "the port belongs to ibm3270Host");
}

#[test]
fn a_bsc_host_asks_no_dial_up_and_takes_controller_addresses_up_to_31() {
    let srv = server("bsc");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    // A BSC port: full duplex, 9600; no encoding or dialer questions.
    let out = run(&srv, "external communication service\radd rs232c port\rPort1\rlocal port supporting 3270 BSC to host\r5\r1\r2\r1\r13\ry\rn\r");
    assert!(!out.contains("encodes data using") && !out.contains("autodialer"), "{out}");
    let typed = "external communication service\radd ibm 3270 host\rEngineering\rIBM Host entry for 3270 BSC use\r1\r32\r1\r\r8\ry\rn\rMarketing\rMarketing\rResearch:R&D\r\r\r\r\r\r9\ry\rn\r\ry\rn\rlist ibm 3270 hosts\r";
    let out = run(&srv, typed);
    assert!(!out.contains("dial-up"), "{out}");
    assert!(out.contains("Enter the Emulated 3276 Controller's address (0-31)"), "{out}");
    assert!(out.contains("Size of buffers to IBM 3270 Host (60..512)"), "{out}");
    assert!(out.contains("Enter the name of the group allowed access to port 7"), "{out}");
    assert!(out.contains("Link Type   BSC\n"), "{out}");
    let h = srv.ecs.host(Family::Ibm3270, "Engineering:Drongo:Xerox").unwrap().unwrap();
    assert_eq!((h.controllers[0].address, h.controllers[0].buffer, h.controllers[0].group(2)), (1, 265, "Research:R&D"));
}

#[test]
fn a_3270_device_session_reaches_the_hosts_tn3270_server_while_emulation_runs() {
    let srv = server("session");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let tn = l.local_addr().unwrap().to_string();
    run(&srv, &format!("external communication service\r{SNA_PORT}"));
    let typed = format!("external communication service\radd ibm 3270 host\rDevelopment\rDev\r1\rn\r193\r265\r2\rn\r9\ry\rn\r{tn}\ry\rn\rassign ibm 3270 default host\r1\r1\r");
    let out = run(&srv, &typed);
    assert!(out.contains("        Possible IBM 3270 Hosts are\n        1    Development\n") && out.contains("        1    Development\n        Enter choice number: 1\nDone.\n"), "{out}");
    assert_eq!(srv.ecs.default_host("Sna:Drongo:Xerox", Family::Ibm3270).unwrap().as_deref(), Some("Development:Drongo:Xerox"));

    let gw = srv.services_now().gateway.unwrap();
    let dev = |a| Gate::Device { controller: "Development".into(), address: a };
    srv.start_service(Service::ExternalCommunication).unwrap();
    assert!(matches!(gw.open(dev(0), "WS"), Err(Refusal::TransmissionMediumUnavailable)), "emulation not started");
    let out = run(&srv, "external communication service\rstart ibm 3270 emulation\radd ibm 3270 host\r");
    assert!(out.contains("IBM 3270 Emulation is started."), "{out}");
    assert!(!out.contains("Name:"), "hosts are not changed while emulation runs: {out}");
    assert!(matches!(gw.open(Gate::Device { controller: "Nowhere".into(), address: 0 }, "WS"), Err(Refusal::ControllerDoesNotExist)));
    assert!(matches!(gw.open(dev(2), "WS"), Err(Refusal::TerminalAddressInvalid)));

    let t = gw.open(dev(1), "WS").unwrap();
    let (mut c, _) = l.accept().unwrap();
    assert!(matches!(gw.open(dev(1), "WS2"), Err(Refusal::TerminalAddressInUse)));
    c.write_all(&[0xF5, 0xC3, 0xFF, 0xEF]).unwrap();
    assert_eq!(t.output.recv_timeout(Duration::from_secs(3)).unwrap(), [0xF5, 0xC3]);
    let Keys::Records(keys) = &t.keys else { panic!("a 3270 device takes records") };
    keys.send(vec![0x7D, 0x40, 0x40]).unwrap();
    let mut b = [0u8; 5];
    c.read_exact(&mut b).unwrap();
    assert_eq!(b, [0x7D, 0x40, 0x40, 0xFF, 0xEF]);

    let out = run(&srv, "external communication service\rstop ibm 3270 emulation\ry\r");
    assert!(out.contains("IBM 3270 Emulation is stopped."), "{out}");
    while t.output.recv_timeout(Duration::from_secs(3)).is_ok() {}
    assert!(matches!(gw.open(dev(1), "WS"), Err(Refusal::TransmissionMediumUnavailable)));

    let out = run(&srv, "external communication service\rdelete ibm 3270 host\rDevelopment\ry\r");
    assert!(out.contains("Warning: Development is the default host for a port. Delete it? (Y/N)"), "{out}");
    assert!(out.contains("The IBM 3270 Host named Development has been deleted."), "{out}");
    assert!(srv.chs.lookup(&Name::new("Development", "Drongo", "Xerox")).is_err());
}

#[test]
fn every_family_has_its_own_commands_and_the_later_ones_keep_their_words() {
    let srv = server("families");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    let out = run(&srv, "external communication service\radd rs232c port\rNecLine\rNEC\r9\r1\r4\rn\r1\r1\r1\r13\ry\rn\radd nec 6300 host\rTokyo\rNEC host\r1\rn\r5\r100\r2\rn\r9\ry\rn\ry\rn\rlist nec 6300 host\rlist siemens 9750 hosts\rdelete nec 6300 host\rOsaka\rdelete nec 6300 host\rTokyo\r");
    for want in [
        "Language supported by this Emulated 6300 Controller\n",
        "Add Another Emurated 6300 Controller to this NEC 6300 Host? (Y/N)",
        "Done.  Tokyo (NEC 6300 Host) added.",
        "Name   Tokyo\n",
        "No Siemens 9750 Hosts found.",
        "A NEC 6300 Host entry for Osaka cannot be found in configuration data file.",
        "The NEC 6300 Host named Tokyo has been deleted\n",
    ] {
        assert!(out.contains(want), "{want:?} in {out}");
    }
    assert!(!out.contains("Clearinghouse update complete"), "no CHEntries property for NEC hosts: {out}");
}
