use super::super::term::Script;
use super::super::Session;
use crate::chs::{property, Name};
use crate::cms::Dir;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-cms-exec-{tag}-{}", std::process::id()));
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

const CMS: &str = "communications monitoring service\r";

#[test]
fn the_first_start_names_and_registers_the_service() {
    let srv = server("start");
    let out = run(&srv, &format!("{CMS}stop communications monitoring service\rstart communications monitoring service\rLine Watch\rWatches lines\ry\r"));
    assert!(out.contains("Communications Monitoring Service is stopping.\nCommunications Monitoring Service is stopped.\n"), "{out}");
    assert!(out.contains("  Enter service name:  Line Watch\n  Enter service description:  Watches lines\nConfirm? (Y/N):  y\n        Validating Clearinghouse entry for: Line Watch:Drongo:Xerox\n        A new Clearinghouse entry was created.\n        Done\nCMS: Communications Monitoring Service is started.\n"), "{out}");
    let n = Name::new("Line Watch", "Drongo", "Xerox");
    assert!(srv.chs.retrieve_item(&n, property::COMMUNICATIONS_MONITORING_SERVICE).is_ok());
    assert!(srv.chs.simple_key(&n).is_some(), "the service has credentials of its own for filing logs");
}

#[test]
fn set_monitoring_profile_asks_the_booklets_questions_and_show_monitoring_profile_lists_them() {
    let srv = server("profile");
    let out = run(&srv, &format!("{CMS}set monitoring profile\r3\r40\r100\rChecking out TTY monitoring\r3\r1\r\rn\ry\rshow monitoring profile\r"));
    assert!(out.contains("        Select protocol to be monitored\n        1    SNA\n        2    X.25\n        3    RS-232C\n"), "{out}");
    assert!(out.contains("Amount of data bytes to record per log entry (40 - 600): ") && out.contains("Maximum number of entries (100 - 200): "), "{out}");
    assert!(out.contains("Log file comment:  Checking out TTY monitoring\n        Specify display format\n        1    HEX\n        2    OCTAL\n        3    ASCII\n        4    EBCDIC\n"), "{out}");
    assert!(out.contains("        Choose RS232C port to monitor\n        1    LocalPort, Line # 0\n"), "{out}");
    assert!(out.contains("Log name:  RS232CLog0\nBackup log automatically? (Y/N):  n\nConfirm this monitoring profile? (Y/N):  y\nMonitoring Profile Set.\n"), "{out}");
    assert!(out.contains("Protocol: RS-232C\nData bytes per log entry: 40\nMaximum number of entries: 100\nLog file comment: Checking out TTY monitoring\nDisplay format: ASCII\nLine number: 0\nLog name: RS232CLog0\nBackup log automatically: No\n"), "{out}");
    // SNA asks for its product option and level, and offers only HEX.
    let out = run(&srv, &format!("{CMS}set protocol\r1\r1\r2\ry\rshow monitoring profile\rshow statistics\r"));
    assert!(out.contains("        Possible product option(s)\n        1    3270\n") && out.contains("Protocol information set."), "{out}");
    assert!(out.contains("Protocol: SNA\nProduct option: 3270\nProtocol level: Path Control (LU & PU)\n") && out.contains("Display format: HEX\n"), "{out}");
    assert!(out.contains("SNA software not loaded."), "{out}");
    let out = run(&srv, &format!("{CMS}start logging\r"));
    assert!(out.contains("SNA software not loaded.\nLogging NOT started.\n"), "{out}");
}

#[test]
fn logged_data_is_shown_and_a_full_working_log_goes_to_the_local_log_file() {
    let srv = server("logging");
    run(&srv, &format!("{CMS}set monitoring profile\r3\r40\r100\rhello\r3\r1\r\rn\ry\r"));
    let out = run(&srv, &format!("{CMS}show active log\rstart logging\rshow active log\r"));
    assert!(out.contains("No log has been used since the server was started.\n"), "{out}");
    assert!(out.contains("Log # 1 started at ") && out.contains("Log # 1 is active.\n"), "{out}");
    srv.cms.capture(0, Dir::Get, b"og\r");
    let out = run(&srv, &format!("{CMS}show log\r1\r3\rshow active log\r"));
    assert!(out.contains("Data Collected from RS232C LocalPort ") && out.contains("[length = 3] <ogCR>\n"), "{out}");
    assert!(out.contains("Log # 1 is not active.\n"), "Show Log stops logging: {out}");
    // 100 entries fill Log # 2; the 101st goes to Log # 1 and the full
    // log is written to the working directory.
    run(&srv, &format!("{CMS}start logging\r"));
    for _ in 0..101 {
        srv.cms.capture(0, Dir::Put, &[b'x'; 40]);
    }
    assert_eq!(srv.cms.active(), Some((0, true)));
    let local = std::fs::read_to_string(srv.boot.dir().join("RS232CLog0")).unwrap();
    assert!(local.starts_with(&crate::server::version()) && local.contains("\nhello\n"), "{local}");
    assert_eq!(local.matches("RS232C Transducer Put").count(), 100);
    let out = run(&srv, &format!("{CMS}stop logging\r"));
    assert!(out.contains("Logging Stopped.\n"), "{out}");
}

#[test]
fn save_log_stores_a_working_log_in_a_remote_directory_under_a_time_stamp() {
    let srv = server("save");
    let vol = srv.fs.volumes().unwrap()[0].name.clone();
    srv.fs.add_drawer(&vol, "Logs", "", 0).unwrap();
    // The guide: the service must have full access rights to the directory.
    srv.fs.set_access(&vol, "Logs", "Line Watch:Drongo:Xerox", crate::volumes::rights::ALL).unwrap();
    run(&srv, &format!("{CMS}stop communications monitoring service\rstart communications monitoring service\rLine Watch\rWatches lines\ry\r"));
    run(&srv, &format!("{CMS}start logging\r"));
    srv.cms.capture(0, Dir::Get, b"\x01\x02");
    let out = run(&srv, &format!("{CMS}save log\r({vol})Logs\rSaved by hand\r1\r"));
    assert!(out.contains("Remote Directory:  (") && out.contains("Log file comment: ") && out.contains("        1    Log # 1\n        2    Log # 2\n"), "{out}");
    assert!(out.contains("RS232CLog0") && out.contains("... stored.\n"), "{out}");
    let saved: Vec<_> = std::fs::read_dir(srv.fs.drawer_dir(&vol, "Logs")).unwrap().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).collect();
    assert_eq!(saved.len(), 1);
    let text = std::fs::read_to_string(saved[0].path()).unwrap();
    assert!(text.contains("Line Watch:Drongo:Xerox RS232C monitor log of:") && text.contains("\nSaved by hand\n") && text.contains("<0102>"), "{text}");
    let out = run(&srv, &format!("{CMS}save log\r(Nowhere)Logs\r\r1\r"));
    assert!(out.contains("Name not found in that domain."), "{out}");
}

#[test]
fn auto_logging_copies_local_log_files_until_the_filing_threshold() {
    let srv = server("auto");
    let vol = srv.fs.volumes().unwrap()[0].name.clone();
    srv.fs.add_drawer(&vol, "Logs", "", 0).unwrap();
    // The guide: the service must have full access rights to the directory.
    srv.fs.set_access(&vol, "Logs", "Line Watch:Drongo:Xerox", crate::volumes::rights::ALL).unwrap();
    run(&srv, &format!("{CMS}stop communications monitoring service\rstart communications monitoring service\rLine Watch\rWatches lines\ry\r"));
    let out = run(&srv, &format!("{CMS}set monitoring profile\r3\r40\r100\r\r1\r1\r\ry\r({vol})Logs\r1\r1\ry\rstart logging\r"));
    assert!(out.contains("Remote Directory: ") && out.contains("Maximum number of logs stored: ") && out.contains("Store every Nth log: "), "{out}");
    let fill = || {
        for _ in 0..100 {
            srv.cms.capture(0, Dir::Put, &[0x55; 40]);
        }
    };
    fill();
    fill();
    srv.cms.complete_filing();
    fill();
    srv.cms.complete_filing();
    let stored = std::fs::read_dir(srv.fs.drawer_dir(&vol, "Logs")).unwrap().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).count();
    assert_eq!(stored, 1, "the threshold of one log stops auto-logging");
    let out = run(&srv, &format!("{CMS}show monitoring profile\r"));
    assert!(out.contains("Logs stored: 1\nFiling Threshold Reached: Yes\n"), "{out}");
}
