use super::super::term::Script;
use super::super::Session;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-sds-exec-{tag}-{}", std::process::id()));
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
fn traces_start_list_stop_and_delete_as_sds_14_scripts_do() {
    let srv = server("trace");
    let out = run(&srv, "list traces\r");
    assert!(out.contains("Installed Traces:\nCOURIER:\tstopped -- Courier calls answered\nEXEC:\tstopped -- Executive commands\n"), "{out}");
    // Stopped traces are offered with their comments; choice 2 is EXEC.
    let out = run(&srv, "start trace\r\x08\x082\r");
    assert!(out.contains("   Select choice\n   1   COURIER\t-- Courier calls answered\n   2   EXEC\t-- Executive commands\n"), "{out}");
    assert!(out.contains("Starting EXEC ... done.\n"), "{out}");
    // A started trace writes what is typed to EXEC_<process>.
    run(&srv, "list traces\r");
    let file = srv.prefix.path("trace").join(format!("EXEC_{}", std::process::id()));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains(": List Traces"), "{text}");
    // Started traces are offered by name alone, as StopTrace does.
    let out = run(&srv, "stop trace\r\r");
    assert!(out.contains("   1   EXEC\n") && out.contains("Stopping EXEC trace ... done.\n"), "{out}");
    let out = run(&srv, "delete trace\r\x08\x082\r");
    assert!(out.contains("Deleting EXEC trace(s) ... done.\n"), "{out}");
    assert!(!file.exists());
    assert!(run(&srv, "list traces\r").contains("EXEC:\tstopped -- Executive commands\n"));
}

#[test]
fn with_no_trace_to_offer_the_commands_say_so() {
    let srv = server("notrace");
    assert!(run(&srv, "stop trace\r").contains("   No traces are available to stop.\n"));
    run(&srv, "start trace\r\r");
    run(&srv, "start trace\r\r");
    assert!(run(&srv, "start trace\r").contains("   No traces are available to start.\n"));
    assert!(run(&srv, "delete trace\r").contains("   No stopped traces are available to delete.\n"));
}

#[test]
fn show_server_lists_the_entry_and_unregister_server_takes_it_out() {
    let srv = server("show");
    let out = run(&srv, "show server\r");
    assert!(out.contains("Full Name: Drongo:Drongo:Xerox\nDescription: Drongo Clearinghouse\nNetwork Number: "), "{out}");
    assert!(out.contains("Processor Number: ") && out.contains("Simple Authentication Supported: TRUE\nStrong Authentication Supported: TRUE\n"), "{out}");
    let out = run(&srv, "unregister server\rn\r");
    assert!(out.contains("Unregistering Drongo:Drongo:Xerox \nUnregistering the server may affect other XNS services running on this machine.\nConfirm? (Y/N): "), "{out}");
    assert!(srv.chs.distinguished(&crate::chs::Name::parse("Drongo:Drongo:Xerox", &crate::chs::Name::default())).is_some());
    let out = run(&srv, "unregister server\ry\r");
    assert!(out.contains("Server Drongo:Drongo:Xerox is unregistered.\n"), "{out}");
    assert!(run(&srv, "show server\r").contains("   No Server named Drongo:Drongo:Xerox is registered.\n"));
    assert!(run(&srv, "unregister server\ry\r").contains("   No Server named  Drongo:Drongo:Xerox is registered.\n"));
    // Register Server puts it back.
    run(&srv, "register server\r");
    assert!(run(&srv, "show server\r").contains("Full Name: Drongo:Drongo:Xerox\n"));
}
