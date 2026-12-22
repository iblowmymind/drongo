use super::super::super::term::Script;
use super::super::super::Session;
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::ecs::hosts::Family;
use crate::prefix::Prefix;
use crate::server::Server;
use crate::xns::gap::{Caller, Gate, Keys, Link, Refusal};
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
const SNA_PORT: &str = "add rs232c port\rSna\r3\r4\rSNA line\ry\r1\r2\r6\ry\rn\r";

#[test]
fn an_ibm_3270_host_is_added_on_an_sna_port_as_the_booklets_screens_ask_and_registered() {
    let srv = server("add");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    let out = run(&srv, &format!("external communication service\r{SNA_PORT}"));
    assert!(out.contains("        4    IBM 3270 SNA Emulation\n        5    IBM 3270 BSC Emulation\n        6    Siemens 9750 MSV1 Emulation\n"), "{out}");
    assert!(out.contains("        The equipment connected to this port encodes data using\n        1    nrz\n        2    nrzi\n"), "{out}");
    assert!(!out.contains("idles using") && !out.contains("Autodialer type is"), "a line idles with flags and dials by RS366: {out}");
    assert!(out.contains("Clearinghouse update complete\nDone.  RS232C port Sna has been added."), "{out}");
    let p = srv.ecs.port("Sna:Drongo:Xerox").unwrap().unwrap();
    assert_eq!((p.usage, p.dialer, p.nrzi, p.idle_flags, p.full_duplex, p.speed), (3, crate::ecs::Dialer::Rs366, false, true, false, 10));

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
        "Clearinghouse update complete\n        Done.  Development (IBM 3270 Host) added.\n",
        "Add Another IBM 3270 Host? (Y/N)",
        "Development   First Floor, Rm 202\n",
    ] {
        assert!(out.contains(want), "{want:?} in {out}");
    }
    let dev = Name::new("Development", "Drongo", "Xerox");
    let item = srv.chs.retrieve_item(&dev, property::IBM3270_HOST).unwrap().1;
    assert_eq!(crate::chs::item_string(&item).as_deref(), Some("First Floor, Rm 202"));
    // ibm3270HostData: one controller at 193 with 4 ports, SDLC (0),
    // English (US) as Services numbers it (0), every port 2 and open.
    let data = srv.chs.retrieve_item(&dev, property::IBM3270_HOST_DATA).unwrap().1;
    assert_eq!(data, [1, 193, 4, 0, 0, 4, 2, 0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0]);
    assert_eq!(srv.chs.retrieve_item(&dev, property::IBM3270_HOST_BACK).unwrap().1, crate::chs::name_item(&Name::new("Sna", "Drongo", "Xerox")));
    assert_eq!(srv.ecs.port("Sna:Drongo:Xerox").unwrap().map(|p| crate::ecs::data_item(&p)[1]), Some(5), "the port belongs to ibm3270Host");
}

#[test]
fn a_bsc_host_asks_no_dial_up_and_takes_controller_addresses_up_to_31() {
    let srv = server("bsc");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    // A BSC port: full duplex, 9600; no encoding or dialer questions.
    let out = run(&srv, "external communication service\radd rs232c port\rPort1\r2\r5\rlocal port supporting 3270 BSC to host\r1\r8\ry\rn\r");
    assert!(!out.contains("encodes data using") && !out.contains("autodialer"), "{out}");
    let typed = "external communication service\radd ibm 3270 host\rEngineering\rIBM Host entry for 3270 BSC use\r1\r32\r1\r2\r8\ry\rn\rMarketing\rMarketing\rResearch:R&D\r\r\r\r\r\r9\ry\rn\r\ry\rn\rlist ibm 3270 hosts\r";
    let out = run(&srv, typed);
    assert!(!out.contains("dial-up"), "{out}");
    assert!(out.contains("Enter the Emulated 3276 Controller's address (0-31)"), "{out}");
    // BSC buffers are a choice of three sizes, not a number.
    assert!(out.contains("        Size of buffers to IBM 3270 Host\n        1    128\n        2    256\n        3    512\n        Enter choice number: "), "{out}");
    assert!(out.contains("Enter the name of the group allowed access to port 7"), "{out}");
    assert!(out.contains("Engineering   IBM Host entry for 3270 BSC use\n"), "{out}");
    let h = srv.ecs.host(Family::Ibm3270, "Engineering:Drongo:Xerox").unwrap().unwrap();
    assert_eq!((h.controllers[0].address, h.controllers[0].buffer, h.controllers[0].group(2)), (1, 256, "Research:R&D"));
    // ibm3270HostData: link type 1 (BSC), English (US) as Services' 0.
    let data = srv.chs.retrieve_item(&Name::new("Engineering", "Drongo", "Xerox"), property::IBM3270_HOST_DATA).unwrap().1;
    assert_eq!(data[..6], [1, 1, 8, 1, 0, 8], "{data:?}");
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
    assert!(out.contains("        Possible IBM 3270 Hosts are\n        1    Development\n") && out.contains("        1    Development\n        Enter choice number: 1\n        Done\n"), "{out}");
    assert_eq!(srv.ecs.default_host("Sna:Drongo:Xerox", Family::Ibm3270).unwrap().as_deref(), Some("Development:Drongo:Xerox"));

    let gw = srv.services_now().gateway.unwrap();
    let dev = |a| Gate::Device { controller: "Development".into(), address: a, link: Link::Bsc };
    srv.start_service(Service::ExternalCommunication).unwrap();
    assert!(matches!(gw.open(dev(0), Caller::Unnamed("WS")), Err(Refusal::TransmissionMediumUnavailable)), "emulation not started");
    let out = run(&srv, "external communication service\rstart ibm 3270 emulation\radd ibm 3270 host\r");
    assert!(out.contains("IBM 3270 Emulation is started."), "{out}");
    assert!(!out.contains("Name:"), "hosts are not changed while emulation runs: {out}");
    assert!(matches!(gw.open(Gate::Device { controller: "Nowhere".into(), address: 0, link: Link::Bsc }, Caller::Unnamed("WS")), Err(Refusal::ControllerDoesNotExist)));
    assert!(matches!(gw.open(dev(2), Caller::Unnamed("WS")), Err(Refusal::TerminalAddressInvalid)));

    let t = gw.open(dev(1), Caller::Unnamed("WS")).unwrap();
    let (mut c, _) = l.accept().unwrap();
    assert!(matches!(gw.open(dev(1), Caller::Unnamed("WS2")), Err(Refusal::TerminalAddressInUse)));
    // The port's statistics are the controller's and its devices', not an
    // asynchronous line's.
    let out = run(&srv, "external communication service\rshow rs232c port statistics\r1\r");
    assert!(out.contains("        Which port\n        1    Sna\n        2    All ports\n"), "{out}");
    assert!(out.contains("Name: Sna, Description: SNA line.\nController: Total time: 0 minutes. Current number of users: 1. Percent utilized: 12%\n        Errors: 0, Percent transmission errors 0%.\nDevice 1: Display. User: WS. Current state: in use\nTotal session time: 0 minutes. Number of busy rejects: 1\n"), "{out}");
    assert!(!out.contains("Total characters sent"), "{out}");
    c.write_all(&[0xF5, 0xC3, 0xFF, 0xEF]).unwrap();
    assert_eq!(t.output.recv_timeout(Duration::from_secs(3)).unwrap(), [0x27, 0xF5, 0xC3]);
    let Keys::Records { host: keys, bind: None } = &t.keys else { panic!("a 3270 device takes records") };
    keys.send(vec![0x7D, 0x40, 0x40]).unwrap();
    let mut b = [0u8; 5];
    c.read_exact(&mut b).unwrap();
    assert_eq!(b, [0x7D, 0x40, 0x40, 0xFF, 0xEF]);

    // As a real workstation names it: controller 193, any terminal (Star
    // writes 65535, XWS 255 below its screen's number).
    let named = |c: &str, a| gw.open(Gate::Device { controller: c.into(), address: a, link: Link::Bsc }, Caller::Unnamed("WS")).map(|_| ());
    assert_eq!(named("Development#302B", 0xFFFF).unwrap_err(), Refusal::ControllerDoesNotExist);
    assert_eq!(named("Development#301B", 2).unwrap_err(), Refusal::TerminalAddressInvalid);
    let any = Gate::Device { controller: "Development#301B".into(), address: 0xFFFF, link: Link::Bsc };
    let _first = gw.open(any.clone(), Caller::Unnamed("WS")).unwrap();
    let _line = l.accept().unwrap();
    assert!(matches!(gw.open(any, Caller::Unnamed("WS3")), Err(Refusal::TerminalAddressInUse)), "no terminal is free");
    assert_eq!(named("Development#301B", 0x05FF).unwrap_err(), Refusal::TerminalAddressInUse);
    assert_eq!(named("Development#301B", 0x0501).unwrap_err(), Refusal::TerminalAddressInUse);
    assert_eq!(named("Development#301B", 0x0502).unwrap_err(), Refusal::TerminalAddressInvalid);

    let out = run(&srv, "external communication service\rstop ibm 3270 emulation\ry\r");
    assert!(out.contains("IBM 3270 Emulation is stopped."), "{out}");
    while t.output.recv_timeout(Duration::from_secs(3)).is_ok() {}
    // Hosts can be deleted once the last session has gone, which is just
    // after its output ends.
    let gone = std::time::Instant::now() + Duration::from_secs(5);
    while srv.ecs.sessions(Family::Ibm3270).active() > 0 && std::time::Instant::now() < gone {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(matches!(gw.open(dev(1), Caller::Unnamed("WS")), Err(Refusal::TransmissionMediumUnavailable)));

    let out = run(&srv, "external communication service\rdelete ibm 3270 host\r1\ry\r");
    assert!(out.contains("Warning: Development is the default host for a port. Delete it? (Y/N)"), "{out}");
    assert!(out.contains("The IBM 3270 Host named Development has been deleted."), "{out}");
    assert!(srv.chs.lookup(&Name::new("Development", "Drongo", "Xerox")).is_err());
}

#[test]
fn every_family_has_its_own_commands_and_the_later_ones_keep_their_words() {
    let srv = server("families");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    let out = run(&srv, "external communication service\radd rs232c port\rNecLine\r4\r9\rNEC\r1\r8\ry\rn\radd nec 6300 host\rTokyo\rNEC host\r1\r5\r2\r2\rn\r9\ry\rn\ry\rn\rlist nec 6300 host\rlist siemens 9750 hosts\rdelete nec 6300 host\r1\ry\r");
    for want in [
        "Language supported by this Emulated 6300 Controller\n",
        "Add Another Emurated 6300 Controller to this NEC 6300 Host? (Y/N)",
        "Done.  Tokyo (NEC 6300 Host) added.",
        "Tokyo   NEC host\nECS>",
        "Hosts\n        None\n",
        "The NEC 6300 Host named Tokyo has been deleted\n",
    ] {
        assert!(out.contains(want), "{want:?} in {out}");
    }
    assert!(out.contains("Clearinghouse update complete\n        Done.  Tokyo (NEC 6300 Host) added."), "{out}");
    assert!(srv.chs.lookup(&Name::new("Tokyo", "Drongo", "Xerox")).is_err(), "deleted from the Clearinghouse too");
    // Fujitsu's text alone among the later families' ends with a period.
    let out = run(&srv, "external communication service\radd rs232c port\rFujLine\r5\r7\rFuji\r1\r8\ry\rn\radd fujitsu 6650 host\rKobe\r\r1\r\r\r\rn\r\ry\r\ry\rn\rdelete fujitsu 6650 host\r1\ry\r");
    assert!(out.contains("The Fujitsu 6650 Host named Kobe has been deleted.\n"), "{out}");
}

/// A Siemens 9750 MSV1 port on local line 4, a BSC line: full duplex,
/// 9600 bps.
const MSV_PORT: &str = "add rs232c port\rMsv\r4\r6\rMSV1 line\r1\r8\ry\rn\r";

#[test]
fn a_siemens_9750_host_takes_addresses_0_to_7_one_buffer_size_and_is_registered_with_its_controllers() {
    let srv = server("siemens");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    run(&srv, &format!("external communication service\r{MSV_PORT}"));
    // Munich, through Msv, leased: a controller at 5 (9 refused, 0
    // offered), 3 ports, Marketing on port 0, German as offered; no second
    // controller is asked for.
    let typed = "external communication service\radd siemens 9750 host\rMunich\rBS2000\r1\r9\r5\r\r3\ry\r\rMarketing\r\r\r\ry\ry\rn\rlist siemens 9750 hosts\rassign siemens 9750 default host\r1\r1\rdescribe rs232c port\r1\r";
    let out = run(&srv, typed);
    for want in [
        "9\nNumber out of range\nEnter the Emulated 8171 Controller's address (0-7):",
        "        Size of buffers to Siemens 9750 Host\n        1    256\n        Enter choice number: 1\n",
        "Clearinghouse update complete\n        Done.  Munich (Siemens 9750 Host) added.\n",
        "Munich   BS2000\n",
        "Name: Msv,  Line Number: 4.\nLine speed: 9600 bps,  Local port: 4.\nDescription: MSV1 line.\nPort duplex: full duplex,  Synchronous capability: byte synchronous.\nPort use: Siemens9750.\n",
        "Default Host Name: Munich.\nDefault Host Description: BS2000.\nController Address: 5,  Number of Ports on Controller: 3.\nLanguage: German,   RS232C port: Msv.\nLink Type: Siemens 8171 Emulation Protocol,       Buffer Size: 256.\nAccess control: .\n    for port 0:   Marketing:Drongo:Xerox.\n    for port 1:   World.\n    for port 2:   World.\n",
        "Controller's address (0-7):  0\x08 \x089\n",
        "Is access control desired? (Y/N):  N\x08 \x08y\n",
        "        26   Swedish (Alternate)\n        Enter choice number: 13\n",
    ] {
        assert!(out.contains(want), "{want:?} in {out}");
    }
    assert!(!out.contains("XID") && !out.contains("(60-512)") && !out.contains("dial-up") && !out.contains("Add another Emulated"), "{out}");
    let h = srv.ecs.host(Family::Siemens9750, "Munich:Drongo:Xerox").unwrap().unwrap();
    assert_eq!((h.controllers.len(), h.controllers[0].address, h.controllers[0].buffer), (1, 5, 256));

    // siemens9750HostData: one controller, its address, ports, link type
    // 0FFFFH, language in Services' numbering (German 3), then each
    // port's word and group.
    let mut w = crate::xns::courier::Writer::default();
    w.word(1).word(5).word(3).word(0xffff).word(3).word(3);
    w.word(2);
    Name::new("Marketing", "Drongo", "Xerox").write(&mut w);
    for _ in 0..2 {
        w.word(2);
        Name::default().write(&mut w);
    }
    let want: Vec<u16> = w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
    let munich = Name::new("Munich", "Drongo", "Xerox");
    assert_eq!(srv.chs.retrieve_item(&munich, property::SIEMENS_9750_HOST_DATA).unwrap().1, want);
    assert_eq!(crate::chs::item_string(&srv.chs.retrieve_item(&munich, property::SIEMENS_9750_HOST).unwrap().1).as_deref(), Some("BS2000"));
}

#[test]
fn delete_chooses_the_host_from_the_list_and_takes_its_clearinghouse_entry_before_asking_about_a_default_host() {
    let srv = server("delete");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    run(&srv, &format!("external communication service\r{SNA_PORT}"));
    // No hosts yet: IBM says so; Siemens, as its catch phrase does, says
    // there are no ports.
    let out = run(&srv, "external communication service\rdelete ibm 3270 host\rdelete siemens 9750 host\r");
    assert!(out.contains("        No IBM 3270 Hosts found.\n") && out.contains("        No RS232C ports found.\n"), "{out}");
    let typed = "external communication service\radd ibm 3270 host\rDevelopment\rDev\r1\rn\r193\r265\r2\rn\r9\ry\rn\r\ry\rn\rassign ibm 3270 default host\r1\r1\r";
    run(&srv, typed);
    // Delete offers the hosts as Change does, and never asks for a name;
    // the Clearinghouse entry is gone before the default host is asked
    // about, so a No keeps the configuration's entry only.
    let out = run(&srv, "external communication service\rdelete ibm 3270 host\r1\rn\r");
    assert!(out.contains("        Possible IBM 3270 Hosts are\n        1    Development\n"), "{out}");
    assert!(!out.contains("Enter the name of the IBM 3270 Host to delete"), "{out}");
    assert!(out.contains("Warning: Development is the default host for a port. Delete it? (Y/N)"), "{out}");
    assert!(srv.chs.lookup(&Name::new("Development", "Drongo", "Xerox")).is_err(), "the Clearinghouse entry goes first");
    assert!(srv.ecs.host(Family::Ibm3270, "Development:Drongo:Xerox").unwrap().is_some());
}

#[test]
fn change_chooses_the_host_keeps_its_name_and_starts_over_when_not_confirmed() {
    let srv = server("change");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    run(&srv, &format!("external communication service\r{SNA_PORT}"));
    run(&srv, "external communication service\radd ibm 3270 host\rDevelopment\rDev\r1\rn\r193\r265\r2\rn\r9\ry\rn\r\ry\rn\r");
    // First pass: a new description, then No to the confirmation, which
    // starts over at the list; second pass: another description, kept.
    let pass = |d: &str, yes: &str| format!("1\r{d}\r\rn\r\r\r\rn\r\ry\rn\r\r{yes}\r");
    let typed = format!("external communication service\rchange ibm 3270 host\r{}{}", pass("First", "n"), pass("Second", "y"));
    let out = run(&srv, &typed);
    assert_eq!(out.matches("        Possible IBM 3270 Hosts are\n        1    Development\n").count(), 2, "{out}");
    assert!(!out.contains("Name"), "Change never asks for a name: {out}");
    assert!(out.contains("Done.  Development (IBM 3270 Host) changed."), "{out}");
    let h = srv.ecs.host(Family::Ibm3270, "Development:Drongo:Xerox").unwrap().unwrap();
    assert_eq!(h.description, "Second");
    // Add, too, starts over at the name when its information is not
    // confirmed.
    let out = run(&srv, "external communication service\radd ibm 3270 host\rTest\rT\r1\rn\r1\r265\r1\rn\r9\ry\rn\r\rn\r");
    assert_eq!(out.matches("Name:").count(), 2, "{out}");
    assert!(srv.ecs.host(Family::Ibm3270, "Test:Drongo:Xerox").unwrap().is_none());
}

#[test]
fn the_later_families_ports_are_bsc_lines_and_their_hosts_ask_the_bsc_questions() {
    // Services 11.2 ECSOperatorCommandImpl2 entry 3 gives the Fujitsu,
    // Hitachi, NEC and Univac uses the BSC line type (word 15 = 3), as
    // IBM 3270 BSC: Add RS232C Port asks no autodialer, encoding or idle,
    // and Add ... Host asks no dial-up line, a BSC address and a BSC
    // buffer size (FujiHostPrivateImpl entry 7).
    let srv = server("univac");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    // A Univac 50 port on local line 4 (full duplex, 9600), then a host:
    // address 3, buffers 512, 2 ports.
    let typed = "external communication service\radd rs232c port\rUniLine\r4\r10\rUnivac\r1\r8\ry\rn\radd univac 50 host\rSperry\rUnivac host\r1\r3\r3\r2\rn\r9\ry\rn\ry\rn\r";
    let out = run(&srv, typed);
    for want in [
        "Enter the Emulated 50 Controller's address (0-31)",
        "Size of buffers to Univac 50 Host",
        "Enter the number of ports on the emulated 50 Controller (1-8)",
        "Done.  Sperry (Univac 50 Host) added.",
    ] {
        assert!(out.contains(want), "{want:?} in {out}");
    }
    for unwanted in ["autodialer", "encodes data using", "idles using", "dial-up", "XID"] {
        assert!(!out.contains(unwanted), "{unwanted:?} in {out}");
    }
    let h = srv.ecs.host(Family::Univac50, "Sperry:Drongo:Xerox").unwrap().unwrap();
    assert_eq!((h.controllers[0].xid.as_str(), h.controllers[0].address, h.controllers[0].buffer), ("", 3, 512));
}

#[test]
fn the_later_families_say_their_commands_words_and_a_quiescing_emulation_can_only_be_stopped() {
    let srv = server("quiesce");
    let out = run(&srv, "external communication service\rstart nec 6300 emulation\rstop nec 6300 emulation\rn\r");
    assert!(out.contains("Start NEC 6300 Emulation\n"), "{out}");
    // No users on: quiescing is said all the same, then the stop.
    assert!(out.contains("NEC 6300 Emulation is quiescing.\nStop NEC 6300 Emulation\n"), "{out}");
    assert!(!out.contains("is started") && !out.contains("is stopped"), "{out}");

    // A user on and No to disconnecting: quiescing until the user is off;
    // only Stop is offered meanwhile, and Yes then disconnects.
    run(&srv, "external communication service\rstart nec 6300 emulation\r");
    let sessions = srv.ecs.sessions(Family::Nec6300);
    let user = sessions.take("Tokyo:Drongo:Xerox", 0, "WS", 0).unwrap();
    let out = run(&srv, "external communication service\rstop nec 6300 emulation\rn\r");
    assert!(out.contains("NEC 6300 Emulation is quiescing.\n") && !out.contains("Stop NEC 6300 Emulation\n"), "{out}");
    let out = run(&srv, "external communication service\rstart nec 6300 emulation\radd nec 6300 host\r");
    assert!(!out.contains("Start NEC 6300 Emulation\n") && !out.contains("Name:"), "{out}");
    let out = run(&srv, "external communication service\rstop nec 6300 emulation\ry\r");
    assert!(out.contains("Stop NEC 6300 Emulation\n"), "{out}");
    assert!(user.load(std::sync::atomic::Ordering::Relaxed), "the user is disconnected");
    sessions.give_back("Tokyo:Drongo:Xerox", 0, 0);
    let out = run(&srv, "external communication service\rstart nec 6300 emulation\r");
    assert!(out.contains("Start NEC 6300 Emulation\n"), "{out}");
}

#[test]
fn the_later_families_hosts_are_registered_with_their_type_and_property_60_but_not_verified() {
    let srv = server("fujich");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    // A Hitachi 560 port (a BSC line) and host: address 5, buffers 128,
    // 2 ports, Marketing on both, English (US).
    let typed = "external communication service\radd rs232c port\rHitLine\r4\r8\rHitachi\r1\r8\ry\rn\radd hitachi 560 host\rOsaka\rHitachi host\r1\r5\r1\r2\ry\ry\rMarketing\r9\ry\rn\ry\rn\r";
    let out = run(&srv, typed);
    assert!(out.contains("Clearinghouse update complete\n        Done.  Osaka (Hitachi 560 Host) added."), "{out}");
    let osaka = Name::new("Osaka", "Drongo", "Xerox");
    let desc = srv.chs.retrieve_item(&osaka, property::HITACHI_560_HOST).unwrap().1;
    assert_eq!(crate::chs::item_string(&desc).as_deref(), Some("Hitachi host"));
    // Property 60: ibm3270HostData's layout, one controller at 5 with 2
    // ports, BSC (1), English (US) as Services numbers it (0).
    let data = srv.chs.retrieve_item(&osaka, property::FUJI_HOST_DATA).unwrap().1;
    let mut w = crate::xns::courier::Writer::default();
    w.word(1).word(5).word(2).word(1).word(0).word(2);
    for _ in 0..2 {
        w.word(2);
        Name::new("Marketing", "Drongo", "Xerox").write(&mut w);
    }
    let want: Vec<u16> = w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
    assert_eq!(data, want);
    // Verify Clearinghouse Entries leaves the later families alone.
    srv.chs.delete_object(&osaka).unwrap();
    let out = run(&srv, "external communication service\rverify clearinghouse entries\ry\r");
    assert!(!out.contains("Osaka"), "{out}");
    assert!(srv.chs.lookup(&osaka).is_err());
}

/// Two controllers on a dialed line: XIDs 054FD and 11111, addresses 193
/// and 194.
const DIALED: &str = "add ibm 3270 host\rDevelopment\rDev\r1\ry\r5551212\r054fd\r193\r\r4\rn\r\ry\ry\r1\r11111\r194\r\r\rn\r\ry\r\ry\rn\r";

#[test]
fn a_new_controller_is_offered_services_answers_and_a_host_has_two_at_most() {
    let srv = server("offered");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    let out = run(&srv, &format!("external communication service\r{SNA_PORT}{DIALED}"));
    for want in [
        "Controller's address (1-255):  1\x08 \x08193\n",
        "Enter the size of buffers to IBM 3270 Host (60-512):  265\n",
        "Enter the number of ports on the emulated 3276 Controller (1-8):  8\x08 \x084\n",
        "Is access control desired? (Y/N):  Y\x08 \x08n\n",
        "        Enter choice number: 9\n",
        // An XID is five digits.
        "Enter Emulated 3276 Controller's XID:  1\n        Illegal XID. Only Hex digits are allowed.\nEnter Emulated 3276 Controller's XID:  11111\n",
    ] {
        assert!(out.contains(want), "{want:?} in {out}");
    }
    assert_eq!(out.matches("Add another Emulated 3276 Controller to this IBM 3270 Host? (Y/N):  N").count(), 1, "{out}");
    let h = srv.ecs.host(Family::Ibm3270, "Development:Drongo:Xerox").unwrap().unwrap();
    let kept: Vec<_> = h.controllers.iter().map(|c| (c.xid.as_str(), c.address, c.buffer, c.ports, c.language)).collect();
    assert_eq!(kept, [("054FD", 193, 265, 4, 8), ("11111", 194, 265, 8, 8)]);
}

#[test]
fn a_changed_hosts_controllers_are_offered_again_and_one_ignored_leaves_the_rest_as_they_were() {
    let srv = server("ignored");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    run(&srv, &format!("external communication service\r{SNA_PORT}{DIALED}"));
    // The first controller's answers kept but not correct, and ignored:
    // the second is not asked about; no other is added.
    let out = run(&srv, "external communication service\rchange ibm 3270 host\r1\r\r\r\r\r\r\r\r\rn\r\rn\ry\r\r\ry\r");
    for want in ["Is this a dial-up line? (Y/N):  Y\n", "dialed:  5551212\n", "XID:  054FD\n", "(1-255):  193\n", "Do you wish to ignore this Emulated 3276 Controller information altogether? (Y/N):  y\nAdd another Emulated 3276 Controller"] {
        assert!(out.contains(want), "{want:?} in {out}");
    }
    assert!(out.contains("Done.  Development (IBM 3270 Host) changed."), "{out}");
    let h = srv.ecs.host(Family::Ibm3270, "Development:Drongo:Xerox").unwrap().unwrap();
    assert_eq!((h.controllers.len(), h.controllers[0].xid.as_str(), h.phone.as_str()), (1, "11111", "5551212"));
}

#[test]
fn assign_lists_the_hosts_that_name_the_port_or_any_of_a_later_familys() {
    let srv = server("assign");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    // Two NEC ports, a host on the first.
    let nec = |name: &str, line: u8| format!("add rs232c port\r{name}\r{line}\r9\rNEC\r1\r8\ry\rn\r");
    let typed = format!("external communication service\r{SNA_PORT}{}{}assign ibm 3270 default host\r1\rassign nec 6300 host\r2\radd nec 6300 host\rTokyo\rNEC host\r1\r5\r2\r2\rn\r\ry\r\ry\rn\rassign nec 6300 host\r2\r1\r", nec("NecOne", 4), nec("NecTwo", 5));
    let out = run(&srv, &typed);
    assert!(out.contains("No IBM 3270 Host lists Sna as the RS232C port through which it is accessed.\n"), "{out}");
    assert!(out.contains("No NEC 6300 Hosts found.\n"), "{out}");
    assert!(out.ends_with("Done\nECS>") || out.contains("Enter choice number: 1\nDone\n"), "{out}");
    assert_eq!(srv.ecs.default_host("NecTwo:Drongo:Xerox", Family::Nec6300).unwrap().as_deref(), Some("Tokyo:Drongo:Xerox"));
}

#[test]
fn a_name_the_clearinghouse_has_for_something_else_is_refused_but_a_host_of_this_server_may_be_added_again() {
    let srv = server("taken");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    let at = crate::xns::address_item(srv.courier_address());
    let enter = |name: &str, items: &[(u32, Vec<u16>)]| srv.chs.enter(&Name::new(name, "Drongo", "Xerox"), items).unwrap();
    let text = crate::chs::string_item("x");
    enter("Printer", &[(property::PRINT_SERVICE, text.clone()), (property::ADDRESS_LIST, at.clone())]);
    enter("Both", &[(property::IBM3270_HOST, text.clone()), (property::PRINT_SERVICE, text.clone()), (property::ADDRESS_LIST, at.clone())]);
    enter("Away", &[(property::IBM3270_HOST, text.clone()), (property::ADDRESS_LIST, crate::xns::address_item(crate::xns::idp::Addr { host: [9; 6], ..srv.courier_address() }))]);
    enter("Back", &[(property::IBM3270_HOST, text), (property::ADDRESS_LIST, at)]);
    let out = run(&srv, &format!("external communication service\r{SNA_PORT}add ibm 3270 host\rPrinter\rBoth\rAway\rBack\rAgain\r1\rn\r\r\r\rn\r\ry\r\r\ry\rn\r"));
    let why = |why: &str| format!("Name could not be updated in Clearinghouse: Name Validation Procedure reports {why}\nName:");
    assert_eq!(out.matches(&why("Name has been appropriated for another use")).count(), 2, "{out}");
    assert_eq!(out.matches(&why("Clearinghouse entry for name is illegal")).count(), 1, "{out}");
    assert!(out.contains("Done.  Back (IBM 3270 Host) added."), "{out}");
    // A port's name is checked the same way, and is then a duplicate.
    let out = run(&srv, "external communication service\radd rs232c port\rPrinter\r");
    assert!(out.contains("reports Name has been appropriated for another use\nDuplicate name.  Try again.\n"), "{out}");
}

/// Services 11.2 GateTeletype and SNALUExecImpl: a port's access group was
/// asked for and shown, but anyone could use an asynchronous line.
#[test]
fn a_line_and_a_terminal_with_an_access_group_are_only_for_its_members() {
    use crate::ecs::{hosts, Port};
    let srv = server("access");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = l.local_addr().unwrap().to_string();
    let n = |o: &str| Name::new(o, "Drongo", "Xerox");
    for o in ["Staff", "Ann", "Bob"] {
        srv.chs.create_object(&n(o)).unwrap();
    }
    srv.chs.add_group(&n("Staff"), property::MEMBERS, &[n("Ann")]).unwrap();
    let staff = n("Staff").to_string();
    let port = |name: &str, line, access: &str| Port { name: n(name).to_string(), line, usage: 0, host: address.clone(), access: access.into(), ..Port::default() };
    srv.ecs.put(None, &port("Vax", 2, &staff)).unwrap();
    srv.ecs.put(None, &port("Lost", 3, "Nobody:Drongo:Xerox")).unwrap();
    let controller = hosts::Controller { ports: 2, access: vec![String::new(), staff], ..hosts::Controller::offered(Family::Ibm3270, false) };
    let host = hosts::Host { family: Family::Ibm3270, name: n("Dev").to_string(), description: String::new(), port: n("Vax").to_string(), phone: String::new(), controllers: vec![controller], address: address.clone() };
    srv.ecs.put_host(None, &host).unwrap();
    srv.start_service(Service::ExternalCommunication).unwrap();
    run(&srv, "external communication service\rstart ibm 3270 emulation\r");

    let gw = srv.services_now().gateway.unwrap();
    let (ann, bob) = (n("Ann").to_string(), n("Bob").to_string());
    let (ann, bob, nobody) = (Caller::User(&ann), Caller::User(&bob), Caller::Unnamed("GAP"));
    let device = |a| Gate::Device { controller: "Dev".into(), address: a, link: Link::Sdlc };
    let any = 0xFF;
    let why = |gate: Gate, who| gw.open(gate, who).map(|_| ()).unwrap_err();
    assert_eq!(why(Gate::Line(2), nobody), Refusal::UserNotAuthenticated);
    assert_eq!(why(Gate::Line(2), bob), Refusal::UserNotAuthorized);
    assert_eq!(why(Gate::Line(3), ann), Refusal::UserNotAuthenticated, "its group can't be looked up");
    assert_eq!(why(device(1), nobody), Refusal::UserNotAuthenticated);
    assert_eq!(why(device(1), bob), Refusal::UserNotAuthorized);
    assert_eq!(srv.ecs.statistics(2).denied.load(std::sync::atomic::Ordering::Relaxed), 1, "who was known and is no member is counted");

    let _line = gw.open(Gate::Line(2), ann).unwrap();
    // Any terminal: Bob gets the open one, and then none; Ann the other.
    let _open = gw.open(device(any), bob).unwrap();
    assert_eq!(why(device(any), bob), Refusal::UserNotAuthorized, "the last terminal's refusal");
    let _staff = gw.open(device(any), ann).unwrap();
    assert_eq!(why(device(any), bob), Refusal::TerminalAddressInUse);
}
