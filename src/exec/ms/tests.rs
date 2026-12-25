use super::super::term::Script;
use super::super::Session;
use crate::chs::{property, Name};
use crate::prefix::Prefix;
use crate::catalog::Service;
use crate::mail::policy::Op;
use crate::server::{Run, Server};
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
        "clearinghouse\radd user\rJames Q.\rThomas\rpw\r\r\r\ry\rn\rmail\radd mailbox\rJames Q. Thomas\rDrongo\rn\rlist mailboxes\r\ry\r",
    );
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    let out = t.out.replace('\x07', "");
    assert!(out.contains("Creating primary mailbox... Mailbox created.\nDone."), "{out}");
    assert!(out.contains("James Q. Thomas:Drongo:Xerox;   Messages: 0  size: 0"), "{out}");
    let out = run(&srv, "mail\rlist mailboxes\r\rn\r");
    assert!(out.contains("James Q. Thomas:Drongo:Xerox;   Messages: 0\n"), "the messages are counted without sizes too: {out}");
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
    srv.mail.post("Jones:Drongo:Xerox", 0, &[0, 0], &[(1, b"hello".to_vec().into())], &["Smith:Drongo:Xerox".into()]).unwrap();
    let out = run(&srv, "mail\rforce backup\rset backup parameters\rDrongo\rMail Backup\rn\ry\rforce backup\ry\r");
    assert!(out.contains("Backup parameters are not set."), "{out}");
    assert!(out.contains("Backup started\nBackup finished"), "{out}");
    srv.mail.delete_mailbox("Smith:Drongo:Xerox").unwrap();
    assert!(!srv.mail.has_mailbox("Smith:Drongo:Xerox"));
    let _ = srv.stop_service(crate::catalog::Service::Mail);
    // The parameters went with the database: it asks for them, and the
    // backup brings them back.
    srv.mail.db().lock().execute("DELETE FROM backup WHERE k IN ('file_service', 'drawer')", []).unwrap();
    let out = run(&srv, "mail\rrestore mail service\r\rDrongo\rMail Backup\ry\r");
    assert_eq!(srv.mail.backup_parameters().map(|p| p.drawer).as_deref(), Some("Mail Backup"), "{out}");
    let out = run(&srv, "mail\rrestore mail service\r\r\r\ry\r");
    assert!(out.contains("Restoring Mail Service database.\nDone."), "{out}");
    let d = srv.mail.deliveries("Smith:Drongo:Xerox").unwrap();
    assert_eq!(d.len(), 1);
    assert_eq!(srv.mail.content(&d[0].message, &[]).unwrap().whole(), b"hello");
    let out = run(&srv, "mail\rshow status\r");
    assert!(out.contains("Last Successful Backup: ") && !out.contains("Last Successful Backup: None"), "{out}");
}

#[test]
fn set_backup_parameters_asks_again_with_the_answers_given_until_they_are_confirmed() {
    let srv = server("backup-ask");
    let volume = srv.fs.volumes().unwrap()[0].name.clone();
    srv.fs.add_drawer(&volume, "Mail Backup", "", 0).unwrap();
    // The answers offered are hour 0 and each day; then those just given.
    let out = run(&srv, "mail\rset backup parameters\rDrongo\rMail Backup\ry\r\r40\r3\rn\r\r\r\r\r\ry\r");
    assert!(out.contains("Number out of range"), "{out}");
    let p = srv.mail.backup_parameters().unwrap_or_else(|| panic!("{out}"));
    assert_eq!((p.drawer.as_str(), p.automatic), ("Mail Backup", Some(crate::mail::backup::Automatic { days: 3, hour: 0 })), "{out}");
}

#[test]
fn show_status_says_since_when_a_backup_is_being_made() {
    let srv = server("backup-now");
    srv.mail.backup.set_started(Some(srv.started));
    let out = run(&srv, "mail\rshow status\r");
    let since = crate::exec::commands::local_date(srv.started);
    assert!(out.contains(&format!("Backup Status:\n        Backup in progress\n        Start Time: {since}\n        Last Attempted Backup: ")), "{out}");
}

#[test]
fn the_statistics_count_what_was_posted_and_how_long_it_was() {
    let srv = server("stats");
    srv.mail.add_mailbox("Smith:Drongo:Xerox").unwrap();
    srv.mail.post("Jones:Drongo:Xerox", 0, &[0, 0], &[(1, vec![b'x'; 1500].into())], &["Smith:Drongo:Xerox".into()]).unwrap();
    let out = run(&srv, "mail\rshow message lengths\rshow delays\rshow status\rshow activity\rshow usage\rshow history\r");
    assert!(out.contains("1-2 pages:          100%"), "{out}");
    assert!(out.contains(&format!("{:<25}{:<15}{:<15}{}\n", "0-2 min: ", "100%", "0%", "0%")), "{out}");
    assert!(out.contains("Messages Received: 1\nLocal Deliveries: 1"), "{out}");
    assert!(out.contains("None found."), "{out}");
    assert!(out.contains(&format!("{:<30}{:<10}{:<10}{:<10}{}\n{:<30}{:<10}{:<10}{:<10}{}\n", "", "CURR.", "HIGH", "REJECTED", "TOTAL", "Slot Poll: ", 0, 0, 0, 0)), "{out}");
    assert!(out.contains("Interserver Forward"), "{out}");
    assert!(out.contains("Queue History:\n        Input: "), "{out}");
    assert!(out.contains("% Database Used: "), "{out}");
    assert!(out.contains("Backup Status:\n        Last Attempted Backup: None\n        Last Successful Backup: None"), "{out}");
}

#[test]
fn shutdown_says_the_service_stopped_and_shutdown_finished_on_two_lines() {
    // Services 11.2 MSMessageKeysImpl: "Mail Service has stopped." and
    // "MS Shutdown finished.  Reboot and Expunge." are two texts.
    let srv = server("shutdown");
    srv.start_service(Service::Mail).ok();
    srv.mail.add_mailbox("Smith:Drongo:Xerox").unwrap();
    let out = run(&srv, "mail\rshutdown mail service\ry\ry\rn\r");
    assert!(out.contains("Preparing for Mail Service Expunge"), "{out}");
    assert!(out.contains("There are still mailboxes on this server (1 of them)."), "{out}");
    assert!(out.contains("Command Cancelled"), "{out}");
    assert_eq!(srv.state(Service::Mail), Some(Run::Started));
    srv.mail.delete_mailbox("Smith:Drongo:Xerox").unwrap();
    let out = run(&srv, "mail\rshutdown mail service\ry\ry\ry\r");
    assert!(out.contains("The local Clearinghouse will suffer"), "{out}");
    assert!(out.contains("Mail Service has stopped.\nMS Shutdown finished.  Reboot and Expunge."), "{out}");
    assert!(!out.contains("\\n"), "{out}");
    // `InSAModeAndStarted`: there is nothing to shut down now.
    assert!(!run(&srv, "mail\r?").contains("Shutdown"));
}

/// `CloseDownMS`: no one new logs on, and the service stops when the last
/// session has ended.
#[test]
fn a_service_stopped_in_its_own_time_waits_for_its_sessions() {
    let srv = server("stop-wait");
    srv.start_service(Service::Mail).ok();
    let open = |policy: &Arc<crate::mail::policy::Policy>| {
        let running = policy.begin(Op::Retrieval).unwrap();
        srv.mail.sessions.open(crate::mail::sessions::Session::Retrieve { mailbox: "Smith:Drongo:Xerox".into(), held: None, step: crate::mail::sessions::Step::Ready }, Name::new("Smith", "Drongo", "Xerox"), running).unwrap()
    };
    let token = open(&srv.mail.policy);
    let them = srv.clone();
    let user = std::thread::spawn(move || {
        while them.mail.policy.begin(Op::Logon).is_ok() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(them.state(Service::Mail), Some(Run::Started));
        them.mail.sessions.end(token, |_| true).unwrap();
    });
    let out = run(&srv, "mail\rshutdown mail service\rn\ry\ry\r");
    user.join().unwrap();
    assert!(out.contains("Outstanding Mail Service sessions:\n  Smith:Drongo:Xerox\nSessions ended:\n  Smith:Drongo:Xerox\nStopping the Mail Service processes"), "{out}");
    srv.start_service(Service::Mail).unwrap();
    assert!(srv.mail.policy.begin(Op::Logon).is_ok(), "started again, it takes everyone");
}

/// `OffloadTheMessages`.
#[test]
fn shutdown_sends_the_queued_mail_to_the_mail_service_named() {
    use crate::mail::routing::{Destination, Recipient, Report};
    use crate::xns::mail::forward::tests::{mailboxes, server as on_hub};
    let a = on_hub("offload-a", "A:Drongo:Xerox", "00-00-AA-00-00-5A", None);
    let attachment = a.attachment();
    let hub = attachment.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap();
    let b = on_hub("offload-b", "B:Drongo:Xerox", "00-00-AA-00-00-5B", Some(hub));
    let bn = Name::parse(&b.name(), &Name::default());
    let john = Name::new("John Smith", "Drongo", "Xerox");
    b.chs.create_object(&john).unwrap();
    b.chs.set_item(&john, property::MAILBOXES, &mailboxes(&bn)).unwrap();
    b.mail.add_mailbox(&john.to_string()).unwrap();
    a.chs.create_object(&bn).unwrap();
    a.chs.set_item(&bn, property::ADDRESS_LIST, &crate::xns::address_item(b.courier_address())).unwrap();
    a.chs.set_item(&bn, property::MAIL_SERVICE, &[0]).unwrap();
    a.chs.set_strong_key(&bn, b.chs.strong_key(&bn)).unwrap();
    let to = Recipient { name: john.clone(), id: 0, report: Report::Never };
    for d in [Destination::Elsewhere { server: "Gone:Drongo:Xerox".into(), to: to.clone() }, Destination::Pending(to)] {
        a.mail.post("Jones:Drongo:Xerox", 4, &[], &[(0, vec![0, 0].into())], &[d]).unwrap();
    }
    a.stop_service(Service::Clearinghouse).ok();
    let out = run(&a, "mail\rshutdown mail service\ry\ry\rNowhere\rB\r");
    assert!(out.contains("There are queued messages which must be moved to another MS (2)"), "{out}");
    assert!(out.contains("Not a valid MS name."), "{out}");
    assert!(out.contains("MS Shutdown finished."), "{out}");
    assert_eq!((a.mail.forward_queue_length(), a.mail.pending_queue_length(), a.mail.messages()), (0, 0, 0));
    assert_eq!(b.mail.deliveries(&john.to_string()).unwrap().len(), 2);
}

#[test]
fn deleting_the_mailbox_here_makes_the_secondary_one_primary_and_sends_the_mail_there() {
    let srv = server("secondary");
    let user = Name::new("Smith", "Drongo", "Xerox");
    let here = Name::parse(&srv.name(), &Name::default());
    let other = Name::new("Other Mail", "Drongo", "Xerox");
    srv.chs.create_object(&user).unwrap();
    srv.mail.add_mailbox(&user.to_string()).unwrap();
    crate::mail::registration::record(&srv.mail, &srv.chs, &user, &[here, other.clone()]).unwrap();
    srv.mail.post("Jones:Drongo:Xerox", 0, &[0, 0], &[(1, b"hello".to_vec().into())], &[user.to_string().as_str().into()]).unwrap();
    let out = run(&srv, "mail\rdelete mailbox\rSmith\ry\ry\rn\r");
    assert!(out.contains("Warning: Mailbox not empty; forwarding mail to new mailbox."), "{out}");
    assert!(out.contains("Primary mailbox has been deleted.\nSecondary has been reassigned to primary.\nDone."), "{out}");
    assert!(!srv.mail.has_mailbox(&user.to_string()));
    assert_eq!(srv.mail.forward_queue_length(), 1);
    assert_eq!(crate::mail::registration::servers_of(&srv.chs, &user), [other]);
}

#[test]
fn deleting_the_only_mailbox_with_mail_in_it_is_confirmed_again() {
    let srv = server("only");
    let user = Name::new("Smith", "Drongo", "Xerox");
    let here = Name::parse(&srv.name(), &Name::default());
    srv.chs.create_object(&user).unwrap();
    crate::mail::registration::give(&srv.mail, &srv.chs, &here, &user).unwrap();
    srv.mail.post("Jones:Drongo:Xerox", 0, &[0, 0], &[(1, b"hello".to_vec().into())], &[user.to_string().as_str().into()]).unwrap();
    let out = run(&srv, "mail\rdelete mailbox\rSmith\ry\ry\rn\r");
    assert!(out.contains("Warning: Mailbox not empty; mail will be lost."), "{out}");
    assert!(srv.mail.has_mailbox(&user.to_string()));
    let out = run(&srv, "mail\rdelete mailbox\rSmith\ry\ry\ry\r");
    assert!(out.contains("Primary mailbox has been deleted."), "{out}");
    assert!(!srv.mail.has_mailbox(&user.to_string()));
}

/// `IsAUserMailbox` and `IsADLMailbox`: a mailbox is a user's or a user
/// group's, not any object's.
#[test]
fn a_mailbox_is_added_for_a_user_group_but_not_for_a_printer() {
    let srv = server("whose");
    srv.start_service(Service::Mail).ok();
    let [group, printer] = ["Everyone", "Printer"].map(|n| Name::new(n, "Drongo", "Xerox"));
    for (n, p) in [(&group, property::USER_GROUP), (&printer, property::PRINT_SERVICE)] {
        srv.chs.create_object(n).unwrap();
        srv.chs.set_item(n, p, &[0]).unwrap();
    }
    let out = run(&srv, "mail\radd mailbox\rPrinter\radd mailbox\rEveryone\r\r\r");
    assert!(out.contains("Problem: No such user in Clearinghouse."), "{out}");
    assert!(!srv.mail.has_mailbox(&printer.to_string()), "{out}");
    // RETURN alone: this Mail Service, and no secondary mailbox.
    assert!(srv.mail.has_mailbox(&group.to_string()), "{out}");
}

/// `IsAdmin`: the mailbox would be made by another Mail Service, whose
/// domain has administrators of its own.
#[test]
fn a_mailbox_on_a_mail_service_of_another_domain_takes_its_administrator() {
    let srv = server("remote-admin");
    srv.start_service(Service::Mail).ok();
    let user = Name::new("Smith", "Drongo", "Xerox");
    let theirs = Name::new("Their Mail", "Far", "Xerox");
    srv.chs.create_domain("Xerox", "Far").unwrap();
    for (n, p) in [(&user, property::USER), (&theirs, property::MAIL_SERVICE)] {
        srv.chs.create_object(n).unwrap();
        srv.chs.set_item(n, p, &[0]).unwrap();
    }
    crate::exec::tests::tom_administers(&srv);
    let out = run(&srv, "logon\rTom Sawyer\rfence\renable\rmail\radd mailbox\rSmith\rTheir Mail:Far\r");
    assert!(out.contains("Problem: You are not a domain administrator for the remote Mail Service"), "{out}");
    assert!(crate::mail::registration::servers_of(&srv.chs, &user).is_empty());
}

#[test]
fn a_mailbox_on_a_mail_service_of_another_domain_is_deleted_by_its_administrator() {
    let srv = server("remote-delete");
    srv.start_service(Service::Mail).ok();
    let user = Name::new("Smith", "Drongo", "Xerox");
    let theirs = Name::new("Their Mail", "Far", "Xerox");
    srv.chs.create_domain("Xerox", "Far").unwrap();
    srv.chs.create_object(&user).unwrap();
    srv.chs.set_item(&user, property::USER, &[0]).unwrap();
    crate::mail::registration::record(&srv.mail, &srv.chs, &user, std::slice::from_ref(&theirs)).unwrap();
    crate::exec::tests::tom_administers(&srv);
    let out = run(&srv, "logon\rTom Sawyer\rfence\renable\rmail\rdelete mailbox\rSmith\ry\r\r");
    assert!(out.contains("Problem: You are not a domain administrator for the primary Mail Service"), "{out}");
    assert_eq!(crate::mail::registration::servers_of(&srv.chs, &user), [theirs]);
}

#[test]
fn starting_the_mail_service_says_so() {
    let srv = server("start");
    srv.stop_service(Service::Mail).ok();
    let i = srv.contexts().iter().filter(|x| srv.state(**x) == Some(Run::Stopped)).position(|x| *x == Service::Mail).unwrap() + 1;
    let out = run(&srv, &format!("start service\r{i}\r"));
    assert!(out.contains("Starting Mail Service.\nMail Service name is Drongo:Drongo:Xerox.\nMail Service started.\n"), "{out}");
}

#[test]
fn show_activity_puts_the_times_under_their_heads() {
    let srv = server("activity");
    srv.start_service(Service::Mail).ok();
    let running = srv.mail.policy.begin(Op::Retrieval).unwrap();
    srv.mail.sessions.open(crate::mail::sessions::Session::Retrieve { mailbox: "Smith:Drongo:Xerox".into(), held: None, step: crate::mail::sessions::Step::Ready }, Name::new("Smith", "Drongo", "Xerox"), running).unwrap();
    let out = run(&srv, "mail\rshow activity\r");
    let lines: Vec<&str> = out.lines().skip_while(|l| !l.starts_with("User Name")).collect();
    assert_eq!((lines[0].find("Start Time"), lines[0].find("Last Action")), (Some(44), Some(57)), "{out}");
    let (start, last) = (lines[1][44..57].trim_end(), &lines[1][57..]);
    assert!(lines[1].starts_with("Smith:Drongo:Xerox  ") && [start, last].iter().all(|t| crate::xtime::parse_clock(t).is_some()), "{out}");
}

#[test]
fn an_internet_account_is_linked_only_when_allowed_and_only_after_it_was_tried() {
    let srv = server("internet");
    srv.mail.add_mailbox("Smith:Drongo:Xerox").unwrap();
    let out = run(&srv, "mail\rlist internet accounts\rlink internet account\r");
    assert!(out.contains("Internet mail is not allowed.") && out.contains("No internet accounts are linked."), "{out}");
    assert!(!srv.mail.internet_allowed() && !out.contains("Email address"), "off until an administrator turns it on: {out}");
    // Nothing listens at port 1 of this computer.
    let out = run(&srv, "mail\rset internet mail\ry\rlink internet account\rSmith\rsmith@example.com\r127.0.0.1:1\r127.0.0.1:1\r\rsecret\r\rlist internet accounts\rlink internet account\rNobody\runlink internet account\rSmith\r");
    assert!(srv.mail.internet_allowed(), "{out}");
    assert!(out.contains("Trying the account...") && out.contains("No internet accounts are linked."), "an account that does not answer is not linked: {out}");
    assert!(!out.contains("secret"), "the password is not shown: {out}");
    assert!(out.contains("Problem: No such mailbox exists.") && out.contains("Problem: No internet account is linked."), "{out}");
}
