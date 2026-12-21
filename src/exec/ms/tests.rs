use super::super::term::Script;
use super::super::Session;
use crate::chs::{property, Name};
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

#[test]
fn add_mailbox_gives_a_user_a_mailbox_and_records_it_in_the_clearinghouse() {
    let d = std::env::temp_dir().join(format!("drongo-ms-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(p).unwrap();
    let mut t = Script::typing(
        "clearinghouse\radd user\rJames Q.\rThomas\rpw\r\r\r\ry\rn\rmail\radd mailbox\rJames Q. Thomas\ry\rlist mailboxes\r\r",
    );
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    let out = t.out.replace('\x07', "");
    assert!(out.contains("Adding Mailbox James Q. Thomas:Drongo:Xerox\nConfirm? (Y/N):  y\nDone"), "{out}");
    assert!(out.contains("James Q. Thomas:Drongo:Xerox  0 message(s), 0 new"), "{out}");
    let u = Name::new("James Q. Thomas", "Drongo", "Xerox");
    assert!(srv.chs.retrieve_item(&u, property::MAILBOXES).is_ok());
    let _: &Arc<Server> = &srv;
}

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-ms-{tag}-{}", std::process::id()));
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
fn a_forced_backup_to_a_drawer_on_this_server_restores_the_mailboxes_it_held() {
    let srv = server("backup");
    let volume = srv.fs.volumes().unwrap()[0].name.clone();
    srv.fs.add_drawer(&volume, "Mail Backup", "", 0).unwrap();
    srv.mail.add_mailbox("Smith:Drongo:Xerox").unwrap();
    srv.mail.post("Jones:Drongo:Xerox", 0, &[0, 0], &[(1, b"hello".to_vec())], &["Smith:Drongo:Xerox".into()]).unwrap();
    let out = run(&srv, "mail\rforce backup\rset backup parameters\rDrongo\rMail Backup\rn\rforce backup\ry\r");
    assert!(out.contains("Backup parameters are not set."), "{out}");
    assert!(out.contains("Backup started\nBackup finished"), "{out}");
    srv.mail.delete_mailbox("Smith:Drongo:Xerox").unwrap();
    assert!(!srv.mail.has_mailbox("Smith:Drongo:Xerox"));
    let _ = srv.stop_service(crate::catalog::Service::Mail);
    let out = run(&srv, "mail\rrestore mail service\ry\r");
    assert!(out.contains("Restoring Mail Service database.\nDone."), "{out}");
    let d = srv.mail.deliveries("Smith:Drongo:Xerox").unwrap();
    assert_eq!(d.len(), 1);
    assert_eq!(srv.mail.content(&d[0].message, &[]).unwrap(), b"hello");
    let out = run(&srv, "mail\rshow status\r");
    assert!(out.contains("Last Successful Backup: ") && !out.contains("Last Successful Backup: None"), "{out}");
}

#[test]
fn the_statistics_count_what_was_posted_and_how_long_it_was() {
    let srv = server("stats");
    srv.mail.add_mailbox("Smith:Drongo:Xerox").unwrap();
    srv.mail.post("Jones:Drongo:Xerox", 0, &[0, 0], &[(1, vec![b'x'; 1500])], &["Smith:Drongo:Xerox".into()]).unwrap();
    let out = run(&srv, "mail\rshow message lengths\rshow delays\rshow status\rshow activity\rshow usage\rshow history\r");
    assert!(out.contains(&format!("{:<18}{:>8}", "1-2 pages: ", "100%")), "{out}");
    assert!(out.contains(&format!("{:<14}{:>11}{:>11}{:>11}", "0-2 min: ", "100%", "0%", "0%")), "{out}");
    assert!(out.contains("Messages Received: 1\nLocal Deliveries: 1"), "{out}");
    assert!(out.contains("Outstanding Mail Service sessions:\n  None"), "{out}");
    assert!(out.contains(&format!("{:<22}{:>10}{:>10}{:>10}{:>10}\n{:<22}{:>10}{:>10}{:>10}{:>10}\n", "", "CURR.", "MAX.", "REJECTED", "TOTAL", "Slot Poll", 0, 0, 0, 0)), "{out}");
    assert!(out.contains("Interserver Forward"), "{out}");
    assert!(out.contains("Queue History:"), "{out}");
}

#[test]
fn shutdown_says_the_service_stopped_and_shutdown_finished_on_two_lines() {
    // Services 11.2 MSMessageKeysImpl: "Mail Service has stopped." and
    // "MS Shutdown finished.  Reboot and Expunge." are two texts.
    let srv = server("shutdown");
    let out = run(&srv, "mail\rshutdown mail service\ry\r");
    assert!(out.contains("Mail Service has stopped.\nMS Shutdown finished.  Reboot and Expunge."), "{out}");
    assert!(!out.contains("\\n"), "{out}");
}
