use super::super::term::Script;
use super::super::Session;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-ps-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

fn session(srv: &Arc<Server>, keys: &str) -> String {
    let mut t = Script::typing(keys);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    t.out.replace('\x07', "")
}

#[test]
fn queuing_stopped_with_a_reason_is_shown_and_started_again_after_confirming() {
    let srv = server("queuing");
    let out = session(&srv, "print\rstop queuing\rAdd toner\rshow status\r");
    assert!(out.contains("Please enter reason: Add toner\nStopping queuing ...\nDone."), "{out}");
    assert!(out.contains("Print Service \"Drongo\" started\nQueuing stopped by: System Administrator     Reason: Add toner\nPrinting started"), "{out}");
    let out = session(&srv, "print\rstart queuing\ry\r");
    assert!(out.contains("Queuing stopped by: System Administrator     Reason: Add toner\nPlease confirm Start Queuing (Y/N): y\nQueuing started."), "{out}");
}

#[test]
fn a_queued_document_is_listed_and_canceled() {
    let srv = server("cancel");
    // Printing stopped, so the document stays in the queue.
    session(&srv, "print\rstop printing\rTest\r");
    let p = srv.name();
    srv.spool.submit(&p, b"Interpress/Xerox/3.0 ", "Monthly Status Report", "Tom", 1).unwrap();
    let out = session(&srv, "print\rlist documents\rcancel document\r1\ry\r");
    assert!(out.contains("Monthly Status Report (Queued)  sent by Tom"), "{out}");
    assert!(out.contains("Monthly Status Report (Canceled)\n1 document(s) canceled."), "{out}");
}

#[test]
fn an_installed_font_is_listed_with_dots_and_deleted() {
    let srv = server("fonts");
    let dir = srv.spool.fonts_dir(&srv.name());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Xerox.XC1-1-1.Classic.ip"), [0u8; 1000]).unwrap();
    let out = session(&srv, "print\rlist fonts\rdelete font\ry\r");
    assert!(out.contains("Xerox.XC1-1-1.Classic\n"), "{out}");
    assert!(out.contains("Delete Xerox.XC1-1-1.Classic? (Y/N): y\nDeleting Xerox.XC1-1-1.Classic ... done\n1 file, 2 disk pages deleted."), "{out}");
}

#[test]
fn the_print_service_commands_of_the_booklet_set_the_banner_power_and_statistics() {
    let srv = server("booklet");
    let out = session(&srv, "print\rlist test patterns\rset banner\r3\rshutdown printer\ry\rshow status\rwakeup printer\rstart diagnostic\rreset statistics\ry\rstop\rfor fonts\rstart\ry\r");
    assert!(out.contains("Alignment Grid") && out.contains("Font Sample"), "{out}");
    assert!(out.contains("Banner page: Suppressed\n"), "{out}");
    assert!(out.contains("Printer is in low power mode."), "{out}");
    assert!(out.contains("Documents Purged at Recovery"), "{out}");
    assert!(out.contains("The printer is warming up."), "{out}");
    assert!(out.contains("Interface test passed."), "{out}");
    assert!(out.contains("Statistics reset."), "{out}");
    assert!(out.contains("Printing and queuing started."), "{out}");
}
