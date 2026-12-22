use super::super::term::Script;
use super::super::Session;
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::prefix::Prefix;
use crate::rbs::{Bid, Device, Interp, LineUsage, Partner, Peer, StationType};
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-rbs-exec-{tag}-{}", std::process::id()));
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
fn the_first_run_names_the_service_registers_it_and_waits_for_a_port_and_partner() {
    let srv = server("init");
    // The server runs every service as it starts: an unnamed RBS idles
    // until an Executive starts it.
    let _ = srv.stop_service(Service::RemoteBatch);
    let out = run(&srv, "start service\r1\rPasadena\rWestern region RBS\ry\r");
    assert!(
        out.contains("Initializing Remote Batch Service.\n        Service name and description unknown.\n")
            && out.contains("Validating Clearinghouse entry for: Pasadena:Drongo:Xerox\n        A new Clearinghouse entry was created.\n        Done\n")
            && out.contains("RBS: 4000 disk pages of scratch file space was available.\nRBS: Failed: no RS232C port entry in profile file.\nFailed - no communication partner entry in profile file.\nRBS: Remote Batch Service needs profile information.\nRBS: Remote Batch Service is idle.\n"),
        "{out}"
    );
    let n = Name::new("Pasadena", "Drongo", "Xerox");
    assert!(srv.chs.retrieve_item(&n, property::REMOTE_BATCH_SERVICE).is_ok());
    assert!(srv.chs.retrieve_item(&n, property::ADDRESS_LIST).is_ok());
}

fn started(tag: &str) -> Arc<Server> {
    let srv = server(tag);
    srv.rbs.set_name("Pasadena:Drongo:Xerox", "Western region RBS").unwrap();
    let _ = srv.run_service(Service::RemoteBatch);
    srv
}

/// The answers of the Setup Guide's Add Partner example.
const MELROSE: &str = "Melrose\r2770/2780/3780 document interchange\rFS:California:USA\rInput Bin\r1\rOutput Bin\r2\ry\r18:00\r07:15\r5\r15\ry\r60\r127*0*0*1*3780\ry\rTID\rUSID\r2\r3\r1\r1\ry\r/*SIGNON REMOTE 23\r/*SIGNOFF\r2\r4\r1\ry\r2\r3\rn\rn\r";

#[test]
fn add_partner_asks_the_setup_guides_questions_in_order() {
    let srv = started("add");
    let out = run(&srv, &format!("remote batch\radd partner\r{MELROSE}"));
    for prompt in [
        "Enter name of communication partner:  ",
        "Enter minutes between checks of job submission file drawer (1 .. 59):  ",
        "        Select line usage\n        1    dedicated\n        2    automatic dialing\n        3    manual dialing\n        4    answer only\n        Enter choice number: ",
        "Restrict hours of operation? (Y/N):  ",
        "Re-create connection when how many jobs are waiting (1 .. 32767):  ",
        "Terminate connection if inactive for specified period? (Y/N):  ",
        "Enter phone number to dial:  ",
        "Specify terminal and user security identification? (Y/N):  ",
        "        Select station type\n        1    primary\n        2    secondary\n",
        "        Select device being emulated\n        1    2770\n        2    2780\n        3    3780\n",
        "        Select device with which we are communicating\n        1    mainframe\n        2    word processor\n        3    IBM 5520 Processor\n",
        "        Select mainframe spooling program\n        1    JES (MVS)\n        2    POWER (DOS/VSE)\n        3    RSCS (VM/370)\n        4    Other\n",
        "Send SIGNON and SIGNOFF? (Y/N):  ",
        "        Select initial bid response\n        1    NAK/ACK\n        2    WACK/ACK\n",
        "        Select default interpretation of data received\n        1    interpret as DP\n        2    interpret as WP\n        3    interpret as XNS\n        4    uninterpreted (unknown format)\n",
        "        Select File Type for file received\n        1    Text (tText)\n",
        "Expect component selection code (DCn) to precede data received? (Y/N):  ",
        "        Select interpretation of punch (DC2) data\n",
        "Allow to insert ETX at end of each sending file? (Y/N):  ",
        "Default partner option? (Y/N):  ",
        "RBS: ... Done\n",
    ] {
        assert!(out.contains(prompt), "{prompt}\n{out}");
    }
    let p = srv.rbs.partner("Melrose").unwrap();
    assert_eq!((p.usage, p.hours, p.recreate, p.inactivity), (LineUsage::AutomaticDialing, Some((1080, 435)), (5, 15), Some(60)));
    assert_eq!((p.station, p.device, p.peer, p.bid, p.block), (StationType::Secondary, Device::D3780, Peer::Mainframe, Bid::WackAck, 512));
    assert_eq!(p.signon, Some(("/*SIGNON REMOTE 23".into(), "/*SIGNOFF".into())));
    assert_eq!(p.interpretation.default, Interp::Uninterpreted);
    assert_eq!(p.interpretation.dcn, Some((Interp::Wp, Interp::Xns)));
    assert!(!p.default_option);
}

#[test]
fn show_partner_lists_the_maintenance_guides_lines_and_hides_signon_from_others() {
    let mut p = Partner { name: "Melrose".into(), file_service: "FS:California:USA".into(), submission: "Input Bin".into(), output: "Output Bin".into(), ..Partner::default() };
    p.usage = LineUsage::AutomaticDialing;
    p.phone = "7929234".into();
    p.hours = Some((1080, 435));
    p.recreate = (5, 15);
    p.inactivity = Some(60);
    p.signon = Some(("/*SIGNON".into(), "/*SIGNOFF".into()));
    let t = super::partner_text(&p, false);
    for line in [
        "Communication Partner: Melrose\n",
        "      Start time: 18:00.             End time: 7:15.\n",
        "Communicating with mainframe in 3780 mode.\n",
        "      Station type: primary          Initial bid response: NAK/ACK\n",
        "Line usage: automatic dialing Phone number: 7929234.\n",
        "           created if at least 5 jobs are waiting to be transmitted.\n",
        "           terminated by service if it is inactive for 60 seconds.\n",
        "Mainframe spooling program: JES (MVS).\n",
        "      Only server administrators allowed to see SIGNON statement\n",
        "      SIGNOFF statement: /*SIGNOFF\n",
        "Default interpretation of data received: interpret as DP\n",
    ] {
        assert!(t.contains(line), "{line}\n{t}");
    }
    assert!(super::partner_text(&p, true).contains("      SIGNON statement: /*SIGNON\n"));
}

#[test]
fn port_commands_add_show_and_delete_the_one_port() {
    let srv = started("port");
    let out = run(&srv, "remote batch\radd port\rRBSport\r2780 document interchange\r2\ry\r4\ry\r127.0.0.1:3780\rshow port\rdelete port\r");
    assert!(out.contains("        The equipment connected to this port is\n        1    full duplex\n        2    half duplex\n"), "{out}");
    assert!(out.contains("        Select line speed\n        1    1200 bps\n        2    2400 bps\n        3    3600 bps\n        4    4800 bps\n        5    7200 bps\n        6    9600 bps\n"), "{out}");
    assert!(out.contains("Name: RBSport\n    Description: 2780 document interchange\n          Port use: RBS, Autostarted: Yes.\n          Port duplex: half duplex, Line speed: 4800 bps.\n          Autodialer: RS366\n"), "{out}");
    assert!(srv.rbs.port().is_none());
}

#[test]
fn start_runs_the_default_partner_when_the_answer_is_yes() {
    let srv = started("start");
    srv.rbs.set_port(Some(&crate::rbs::Port { name: "RBSport".into(), address: "127.0.0.1:9".into(), ..crate::rbs::Port::default() })).unwrap();
    for (name, default_option) in [("Hawthorne", true), ("Melrose", false)] {
        srv.rbs.put_partner(None, &Partner { name: name.into(), file_service: "FS".into(), submission: "In".into(), output: "Out".into(), default_option, ..Partner::default() }).unwrap();
    }
    let _ = srv.stop_service(Service::RemoteBatch);
    let out = run(&srv, "start service\r1\ry\r");
    srv.rbs.end(true);
    assert!(out.contains("Validating Clearinghouse entry for: Pasadena:Drongo:Xerox\n        Done\nRBS: 4000 disk pages of scratch file space was available.\nWARNING - The port is not dedicated to RBS, conflicts may arise\nDefault partner option:YES\nCommunication partner: Hawthorne\nCommunicating with IBM mainframe in 3780 mode.\nDefault partner option (answer within 30 sec.)? (Y/N): "), "{out}");
    assert!(out.contains("File drawer for output retrieval: Out\nRBS: Deleting temporary files from local file system\nRBS: Remote Batch Service is started.\n"), "{out}");
}

#[test]
fn set_interpretation_lasts_until_the_service_stops() {
    let srv = started("interp");
    srv.rbs.put_partner(None, &Partner { name: "Melrose".into(), ..Partner::default() }).unwrap();
    let out = run(&srv, "remote batch\rset interpretation\r2\ry\r2\r3\rn\rshow interpretation\r");
    assert!(out.contains("Default interpretation of data received: interpret as WP\nInterpretation of print (DC1) data: interpret as WP\nInterpretation of punch (DC2) data: interpret as XNS\nAllow to insert ETX at end of each sending file: NO\nRBS: ... Done\n"), "{out}");
    let _ = srv.stop_service(Service::RemoteBatch);
    let _ = srv.start_service(Service::RemoteBatch);
    assert_eq!(srv.rbs.interpretation(), None);
}

#[test]
fn show_statistics_prints_every_section_of_the_report() {
    let srv = started("stats");
    srv.rbs.stats().counts.blocks_sent = 40;
    let out = run(&srv, "remote batch\rshow statistics\r1\r");
    for line in ["REMOTE BATCH SERVICE STATISTICS\nThe service was started ", "JOB PROCESSING\n0 total jobs were sent\n", "COMMUNICATIONS\n", "40 total blocks sent\n", "REMOTE FILING AND CODE CONVERSION\n", "RESOURCE USAGE\n", "SERVICE PROFILE\n", "seconds were spent converting and storing output\nDone.\n"] {
        assert!(out.contains(line), "{line}\n{out}");
    }
}

#[test]
fn rename_service_moves_the_clearinghouse_entry() {
    let srv = started("rename");
    let out = run(&srv, "remote batch\rrename service\rSoPasadena\rOld Pasadena RBS\ry\r");
    assert!(out.contains("Deleting Clearinghouse entry for: Pasadena:Drongo:Xerox\n        Done\n        Service name and description unknown.\n"), "{out}");
    assert!(out.contains("Confirm? (Y/N):  y\n        Validating Clearinghouse entry for: SoPasadena:Drongo:Xerox\n        A new Clearinghouse entry was created.\n        Done\n"), "{out}");
    assert_eq!(srv.rbs.name().map(|n| n.0), Some("SoPasadena:Drongo:Xerox".into()));
}
