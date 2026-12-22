use super::*;
use crate::catalog::Service;
use crate::chs::Name;
use crate::prefix::Prefix;
use crate::rbs::bsc::{read_frame, Received, DLE, RECEIVE};
use crate::rbs::{Interpretation, Port};
use crate::xns::filing::attributes::T_TEXT;

#[test]
fn instructions_lines_name_the_transmission_type_and_document() {
    let v = instructions("DP: Payroll Data\r\rwp:Memo\nXNS: Archive Folder\rForeign: Raw\r").unwrap();
    assert_eq!(v, vec![(Interp::Dp, "Payroll Data".into()), (Interp::Wp, "Memo".into()), (Interp::Xns, "Archive Folder".into()), (Interp::Uninterpreted, "Raw".into())]);
    assert!(instructions("Telex: X").unwrap_err().contains("Unknown transmission type"));
    assert!(instructions("DP Payroll").is_err());
    assert!(instructions("DP:   ").is_err());
    assert!(instructions("\r\r").is_err());
}

#[test]
fn a_phone_number_is_host_and_port_or_hercules_dial_digits() {
    assert_eq!(dial_address("127*0*0*1*3780").as_deref(), Some("127.0.0.1:3780"));
    assert_eq!(dial_address("mvs.example:3780").as_deref(), Some("mvs.example:3780"));
    assert_eq!(dial_address("7929234"), None);
    assert_eq!(dial_address("300*0*0*1*3780"), None);
    assert_eq!(dial_address(":3780"), None);
}

#[test]
fn a_received_file_names_itself_with_its_length_in_parentheses() {
    assert_eq!(received_name(b"(6) Report and more").as_deref(), Some("Report"));
    assert_eq!(received_name(b" Weekly Totals ").as_deref(), Some("Weekly Totals"));
    assert_eq!(received_name(b"(x) A/B").as_deref(), Some("AB"));
    assert_eq!(received_name(b"(3)   "), None);
}

fn ebcdic(s: &str) -> Vec<u8> {
    s.bytes().map(ebcdic::to_ebcdic).collect()
}

/// A task is sent and taken from the drawer, a broken one goes to the
/// error folder, and what the host sends back is filed by the name it
/// gives itself.
#[test]
fn tasks_go_to_the_host_and_its_output_comes_back_to_the_output_drawer() {
    let d = std::env::temp_dir().join(format!("drongo-rbs-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let pf = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&pf);
    pf.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(pf).unwrap();
    let john = Name::new("John Smith", "Drongo", "Xerox");
    srv.chs.create_object(&john).unwrap();
    srv.mail.add_mailbox(&john.to_string()).unwrap();
    for s in [Service::File, Service::Mail] {
        let _ = srv.run_service(s);
    }
    let volume = srv.fs.volumes().unwrap()[0].name.clone();
    for drawer in ["Input Bin", "Output Bin"] {
        srv.fs.add_drawer(&volume, drawer, "John Smith:Drongo:Xerox", 0).unwrap();
    }
    let who = Some(["Xerox".to_string(), "Drongo".to_string(), "John Smith".to_string()]);
    let at = |p: &str| resolve_for(&srv, None, &format!("({volume}){p}")).unwrap();
    let now = crate::xns::filing::tree::now(0);
    let mut bin = at("Input Bin");
    bin.make_dir("Payroll", who.clone()).unwrap();
    bin.make_dir("Broken", who.clone()).unwrap();
    let mut task = at("Input Bin/Payroll");
    task.store_typed("Instructions", b"DP: Data\rFOREIGN: Raw\r", now, who.clone(), Some(T_TEXT)).unwrap();
    task.store_typed("Data", b"HELLO WORLD\rLINE     TWO\r", now, who.clone(), Some(T_TEXT)).unwrap();
    task.store_typed("Raw", &[1, 2, 3, DLE], now, who.clone(), None).unwrap();

    let host = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = Port { name: "RBSport".into(), address: host.local_addr().unwrap().to_string(), ..Port::default() };
    srv.rbs.set_port(Some(&port)).unwrap();
    let p = Partner {
        name: "Hawthorne".into(),
        file_service: volume.clone(),
        submission: "Input Bin".into(),
        output: "Output Bin".into(),
        interpretation: Interpretation { etx: true, ..Interpretation::default() },
        ..Partner::default()
    };
    let job = std::thread::spawn(move || {
        let (mut line, _) = host.accept().unwrap();
        let mut st = Station { line: &mut line, primary: false, counts: bsc::Counts::default() };
        loop {
            match read_frame(st.line, RECEIVE).unwrap() {
                Some(Frame::Enq) => break,
                Some(_) => {}
                None => panic!("no bid"),
            }
        }
        let files: Vec<Received> = st.receive().unwrap();
        // The job's output: a print file naming itself.
        st.bid().unwrap();
        let out = bsc::blocks(&[ebcdic("RBSRECEIVEDFILENAME:(6) Report"), ebcdic("TOTAL 42")], 512);
        st.send_blocks(&out).unwrap();
        st.end().unwrap();
        files
    });
    srv.rbs.begin(srv.clone(), p);
    let files = job.join().unwrap();
    assert_eq!(files.len(), 2);
    let (_, recs) = bsc::records(&files[0].blocks);
    assert_eq!(recs, vec![ebcdic("HELLO WORLD"), ebcdic("LINE     TWO")]);
    assert_eq!(files[1].blocks.concat(), vec![1, 2, 3, DLE]);
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let report = loop {
        let mut out = at("Output Bin");
        if let Some(e) = out.highest("Report") {
            break out.read(&e).unwrap();
        }
        assert!(std::time::Instant::now() < deadline, "nothing filed");
        std::thread::sleep(Duration::from_millis(50));
    };
    srv.rbs.end(true);
    assert_eq!(report, b"RBSRECEIVEDFILENAME:(6) Report\rTOTAL 42");
    let names: Vec<String> = at("Input Bin").entries().unwrap().into_iter().map(|e| e.name).collect();
    assert_eq!(names, vec![ERROR_FOLDER.to_string()]);
    let failed: Vec<String> = at(&format!("Input Bin/{ERROR_FOLDER}")).entries().unwrap().into_iter().map(|e| e.name).collect();
    assert_eq!(failed, vec!["Broken".to_string()]);
    assert_eq!(srv.mail.deliveries(&john.to_string()).unwrap().len(), 1);
    let c = srv.rbs.stats().counts;
    assert_eq!((c.jobs_sent, c.dp_sent, c.raw_sent, c.jobs_received, c.dp_received, c.aborted_user), (2, 1, 1, 1, 1, 1));
}
