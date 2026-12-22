use super::*;
use crate::catalog::Service;
use crate::chs::property;
use crate::mail::backup::Automatic;
use crate::xns::mail::forward::tests::server;

const PASSWORD: &str = "secret";

/// A user who administers the server's domain, as the Executive knows them.
fn administrator(s: &Server) -> User {
    let here = me(s);
    let n = Name::new("Tom", &here.domain, &here.organization);
    s.chs.create_object(&n).unwrap();
    s.chs.set_password(&n, PASSWORD).unwrap();
    User { name: n.to_string(), admin: true, key: s.chs.simple_key(&n) }
}

/// The Mail Service writes its backup on another server's File Service as
/// itself, keeps only the newest, and a restore brings back the mailboxes,
/// the messages and the queued mail.
#[test]
fn a_backup_on_another_server_brings_back_the_mail_and_the_queues() {
    let a = server("backup-a", "A:Drongo:Xerox", "00-00-AA-00-00-5A", None);
    let attachment = a.attachment();
    let hub = attachment.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap();
    let b = server("backup-b", "B:Drongo:Xerox", "00-00-AA-00-00-5B", Some(hub));
    let _ = b.start_service(Service::File);
    let tom = administrator(&b);
    let user = administrator(&a);
    // A knows B's File Service: its address and its key.
    b.fs.create("Archive:Drongo:Xerox").unwrap();
    b.fs.set_state("Archive:Drongo:Xerox", crate::volumes::State::Online).unwrap();
    let archive = Name::new("Archive", "Drongo", "Xerox");
    let key = [1, 2, 4, 7, 8, 11, 13, 14];
    for s in [&a, &b] {
        let _ = s.chs.create_object(&archive);
        s.chs.set_item(&archive, property::ADDRESS_LIST, &crate::xns::address_item(b.courier_address())).unwrap();
        s.chs.set_strong_key(&archive, Some(key)).unwrap();
    }
    b.fs.add_drawer("Archive:Drongo:Xerox", "Mail Backup", &tom.name, 0).unwrap();
    b.refresh_services();
    let p = Parameters { file_service: "Archive:Drongo:Xerox".into(), drawer: "Mail Backup".into(), automatic: None };

    assert_eq!(admit(&a, Some(&user), &Parameters { drawer: "Nowhere".into(), ..p.clone() }), Err(Problem::NoDrawer));
    admit(&a, Some(&user), &p).unwrap();
    admit(&a, Some(&user), &p).unwrap();
    let Place::Remote { mut filing, dir } = drawer(&a, Caller::User(Some(&user)), &p).unwrap() else { panic!("the drawer is on the other server") };
    let list = filing.attributes(dir, &[ACCESS_LIST]).unwrap();
    filing.logoff();
    let (access, _) = read_access_list(&list[0].value).unwrap();
    assert_eq!(access.iter().filter(|(m, r)| m[0] == "A" && *r == rights::ALL).count(), 1, "{access:?}");

    a.mail.set_backup_parameters(&p).unwrap();
    a.mail.add_mailbox("Smith:Drongo:Xerox").unwrap();
    a.mail.post("Jones:Drongo:Xerox", 0, &[0, 0], &[(1, b"hello".to_vec().into())], &["Smith:Drongo:Xerox".into()]).unwrap();
    a.mail.db().lock().execute("INSERT INTO pending_queue (message, recipient, id, report, due, since) SELECT message, 'Far:Off:Land', 0, 1, 5, 5 FROM deliveries", []).unwrap();
    assert_eq!(back_up(&a, Why::Forced), Some(Ok(())));
    assert_eq!(back_up(&a, Why::Forced), Some(Ok(())));
    let mut place = drawer(&a, Caller::Server, &p).unwrap();
    let names: Vec<_> = place.entries().unwrap().into_iter().map(|e| e.name).collect();
    place.finish();
    assert_eq!(names, ["A:Drongo:Xerox.MSBackup"], "one backup, the newest");

    a.mail.db().lock().execute("DELETE FROM pending_queue", []).unwrap();
    a.mail.delete_mailbox("Smith:Drongo:Xerox").unwrap();
    restore(&a, Some(&user), &me(&a), &p).unwrap();
    let d = a.mail.deliveries("Smith:Drongo:Xerox").unwrap();
    assert_eq!(a.mail.content(&d[0].message, &[]).unwrap().whole(), b"hello");
    let queued: i64 = a.mail.db().lock().query_row("SELECT COUNT(*) FROM pending_queue", [], |r| r.get(0)).unwrap();
    assert_eq!(queued, 1);
}

/// `BackupProcess`: an automatic backup that finds no File Service is
/// tried once more 20 minutes later, and then waits for its hour.
#[test]
fn an_automatic_backup_that_failed_in_passing_is_tried_once_more() {
    let s = server("backup-again", "A:Drongo:Xerox", "00-00-AA-00-00-5C", None);
    let automatic = Automatic { days: 2, hour: 3 };
    s.mail.set_backup_parameters(&Parameters { file_service: "X:Y:Z".into(), drawer: "D".into(), automatic: Some(automatic) }).unwrap();
    let day = 20_000 * 86_400;
    assert_eq!(s.mail.backup_due(day, 0), None, "its hour is worked out first");
    let first = day + 86_400 + 3 * 3600;
    assert_eq!(s.mail.backup_due(first - 1, 0), None, "two days at a time: the first is not today");
    assert_eq!(s.mail.backup_due(first, 0), Some(Why::Automatic));
    let down = Some((Problem::NoAnswer.text(), Problem::NoAnswer.passes()));
    s.mail.backed_up(Why::Automatic, down, first, 0).unwrap();
    assert_eq!(s.mail.backup_due(first + 1199, 0), None);
    assert_eq!(s.mail.backup_due(first + 1200, 0), Some(Why::Automatic));
    s.mail.backed_up(Why::Automatic, down, first + 1200, 0).unwrap();
    assert_eq!(s.mail.backup_due(first + 2400, 0), None);
    assert_eq!(s.mail.backup_due(first + 2 * 86_400, 0), Some(Why::Automatic));
    let gone = Some((Problem::NoDrawer.text(), Problem::NoDrawer.passes()));
    s.mail.backed_up(Why::Automatic, gone, first + 2 * 86_400, 0).unwrap();
    assert_eq!(s.mail.backup_due(first + 2 * 86_400 + 1200, 0), None, "a drawer that is gone stays gone");
    assert_eq!(s.mail.backup_status().failure.as_deref(), Some("File drawer not found."));
}
