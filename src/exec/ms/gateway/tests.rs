use super::super::super::term::Script;
use super::super::super::Session;
use crate::chs::Name;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

pub(in crate::exec::ms) fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-mgw-exec-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

pub(in crate::exec::ms) fn run(srv: &Arc<Server>, typed: &str) -> String {
    let mut t = Script::typing(typed);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    t.out.replace('\x07', "")
}

pub(in crate::exec::ms) fn free_address() -> String {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string()
}

#[test]
fn mail_for_a_foreign_domain_is_carried_to_the_foreign_gateway_in_its_calling_interval() {
    // B is the foreign internetwork's gateway; Jim's mailbox is there.
    let b = server("far");
    b.chs.create_domain("Xerox", "Far").unwrap();
    let jim = Name::new("Jim", "Far", "Xerox");
    b.chs.create_object(&jim).unwrap();
    b.mail.add_mailbox("Jim:Far:Xerox").unwrap();
    let phone = free_address();
    let out = run(&b, &format!("mail service\rchange rs232c port\r{phone}\r2\ry\r"));
    assert!(out.contains("Local gateway phone number: ") && out.contains("        Select dialer type\n        1    RS366\n        2    Hayes command set\n") && out.contains("Confirm the above changes (Y/N):  y\nDone.\n"), "{out}");

    let a = server("near");
    let out = run(&a, &format!("mail service\radd foreign gateway\r{phone}\r22:00\r4:00\radd foreign domain\rFar:Xerox\r{phone}\radd foreign domain\rDrongo:Xerox\r{phone}\radd foreign domain\rFar:Xerox\r{phone}\r"));
    assert!(out.contains("Start time of calling interval:  22:00\nLength of calling interval:  4:00\nInterval had to be split in two at midnight.\nDone.\n"), "{out}");
    assert!(out.contains("Foreign Domain name:  Far:Xerox\nForeign Gateway (phone number): "), "{out}");
    assert!(out.contains("ERROR: Message domain is served locally.\n") && out.contains("ERROR: Foreign domain already served by this mail service\n"), "{out}");
    let entry = Name::new("FarXerox", "...", "...");
    assert_eq!(a.chs.retrieve_members(&entry, 20006).unwrap().1, [Name::parse(&a.name(), &Name::default())], "other Mail Services are told");
    let other = Name::new("West Mail", "Drongo", "Xerox");
    crate::mail::gateway::registration::add(&a.chs, "Farther", "Xerox", &other).unwrap();
    let out = run(&a, &format!("mail service\radd foreign domain\rFarther:Xerox\r{phone}\rn\r"));
    assert!(out.contains("Warning: Foreign domain already served by some mail service\nAdd foreign domain.  Confirm (Y/N):  n\nCommand Cancelled\n"), "{out}");
    let out = run(&a, &format!("mail service\rchange foreign gateway\r{phone}\r1\r2:00\r20:00\ry\rlist foreign domains\rshow foreign gateway\r{phone}\r"));
    assert!(out.contains("        Select one of the following\n        1    Add, change or delete calling interval\n        2    Change foreign gateway phone number\n") && out.contains("Add calling interval.  Confirm (Y/N):  y\nDone.\n"), "{out}");
    assert!(out.contains(&format!("Far:Xerox;  Foreign Gateway: {phone}\n")), "{out}");
    assert!(out.contains("Calling intervals:\n        Start time: 00:00;  Length: 02:00\n        Start time: 02:00;  Length: 20:00\n        Start time: 22:00;  Length: 02:00\nForeign Domains:\n        Far:Xerox\nLast attempted transfer: None\nLast Successful Transfer: None\n"), "{out}");

    // A message to Jim goes on A's gateway queue; the call carries it.
    let id = a.mail.post("Ann:Drongo:Xerox", 4, &[], &[(0, b"Hello".to_vec().into())], &[crate::mail::routing::Destination::Gateway("Jim:Far:Xerox".into())]).unwrap();
    assert!(run(&a, "mail service\rshow status\r").contains("\n        Gateway:         1\n"));
    let out = run(&a, "mail service\rshow history\r");
    assert!(out.lines().any(|l| l.starts_with("        Gateway:              1 ")), "the gateway's queue has a history too: {out}");
    assert_eq!(crate::mail::gateway::call(&a, &phone), Ok(1));
    assert!(a.mail.message(id).unwrap().is_none());
    let got = b.mail.deliveries("Jim:Far:Xerox").unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(b.mail.part(&got[0].message, 0).unwrap(), b"Hello");
    let out = run(&a, &format!("mail service\rshow foreign gateway\r{phone}\rshow rs232c port statistics\rshow status\r"));
    assert!(out.contains("Last Successful Transfer: ") && !out.contains("Last Successful Transfer: None"), "{out}");
    assert!(out.contains("Mail Gateway RS232C Port Statistics:\n1 packets sent\n"), "{out}");
    assert!(out.contains("Gateway Status:\n        Last attempted transfer: Succeeded\n        Last Successful Transfer: "), "{out}");
    assert!(run(&a, "show server log\r").contains(&format!("XNS message sent to {phone}")));
    assert!(run(&b, "show server log\r").contains("XNS message received from Ann:Drongo:Xerox"));
}

#[test]
fn a_gateway_that_does_not_answer_keeps_the_mail_and_says_why() {
    let a = server("noanswer");
    let phone = free_address();
    a.mail.add_foreign_gateway(&phone, &[crate::mail::gateway::Interval { start: 0, stop: 1440 }]).unwrap().unwrap();
    a.mail.add_foreign_domain("Far:Xerox", &phone).unwrap().unwrap();
    let here = Name::parse(&a.name(), &Name::default());
    let router = crate::xns::mail::routing::Router { store: &a.mail, db: &a.chs, here: &here, network: Some(&a.client) };
    let ann = Name::new("Ann", "Drongo", "Xerox");
    a.chs.create_object(&ann).unwrap();
    a.mail.add_mailbox(&ann.to_string()).unwrap();
    let mail = crate::xns::mail::routing::Mail { originator: Some(&ann), return_to: Some(&ann), contents_type: 4, optional: &[], parts: &[(0, b"x".to_vec().into())] };
    let id = router.send(mail, &["Jim:Far:Xerox".into()]).unwrap();
    assert_eq!(crate::mail::gateway::call(&a, &phone), Err("Connection rejected".to_string()));
    assert!(a.mail.message(id).unwrap().is_some());
    let out = run(&a, &format!("mail service\rshow foreign gateway\r{phone}\rdelete foreign gateway\r{phone}\ry\ry\rlist foreign gateways\r"));
    assert!(out.contains("Outgoing mail queued for transfer.\n") && out.contains("Last attempted transfer failed: Connection rejected\n"), "{out}");
    assert!(out.contains("Warning: Foreign Gateway still has Foreign Domain Attached.\n"), "{out}");
    assert!(out.contains("None found.\n"), "{out}");
    assert_eq!((a.mail.gateway_queue_length(), a.mail.pending_queue_length()), (0, 1), "the deleted gateway's mail is routed anew");
    let now = crate::store::now_unix();
    for p in a.mail.due_pending(now).unwrap() {
        router.retry(&p, now).unwrap();
    }
    assert!(a.mail.message(id).unwrap().is_none());
    assert_eq!(a.mail.deliveries(&ann.to_string()).unwrap().len(), 1, "and its sender hears that nobody has the domain");
}

/// Services 11.2 `MGWXNSQueueReaderImpl` entry 16: a refused message goes to
/// the pending queue and the rest of the queue is sent; what is left when
/// the calling interval ends goes there too.
#[test]
fn a_message_the_foreign_gateway_refuses_does_not_hold_up_the_others() {
    use crate::mail::gateway::{call, Interval};
    use crate::mail::gateway::call::{Call, Verdict};
    let a = server("refuses");
    let far = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let phone = far.local_addr().unwrap().to_string();
    a.mail.add_foreign_gateway(&phone, &[Interval { start: 0, stop: 1440 }]).unwrap().unwrap();
    a.mail.add_foreign_domain("Far:Xerox", &phone).unwrap().unwrap();
    let post = |to: &str| a.mail.post("Ann:Drongo:Xerox", 4, &[], &[(0, b"x".to_vec().into())], &[crate::mail::routing::Destination::Gateway(to.into())]).unwrap();
    let (first, second) = (post("Jim:Far:Xerox"), post("Bob:Far:Xerox"));
    let answering = std::thread::spawn(move || {
        let mut line = Call::answering(far.accept().unwrap().0).unwrap();
        assert!(line.answer(std::time::Instant::now() + std::time::Duration::from_secs(20)).unwrap());
        for (verdict, last) in [(Verdict::Refused, false), (Verdict::Taken, true)] {
            assert_eq!(line.piece().unwrap().map(|p| p.last), Some(last));
            line.tell(verdict).unwrap();
        }
        assert_eq!(line.piece().unwrap(), None);
    });
    assert_eq!(call(&a, &phone), Ok(1));
    answering.join().unwrap();
    assert_eq!((a.mail.gateway_queue_length(), a.mail.pending_queue_length()), (0, 1));
    assert!(a.mail.message(first).unwrap().is_some() && a.mail.message(second).unwrap().is_none());

    // Nobody answers now, and no interval lasts till the next call.
    post("Bob:Far:Xerox");
    a.mail.delete_interval(&phone, 0).unwrap().unwrap();
    assert!(call(&a, &phone).is_err());
    assert_eq!((a.mail.gateway_queue_length(), a.mail.pending_queue_length()), (0, 2));
}

#[test]
fn expunge_mail_gateway_needs_the_mail_service_stopped() {
    let a = server("expunge");
    a.mail.set_local_gateway("127.0.0.1:1", "RS366").unwrap();
    let out = run(&a, "mail service\rexpunge mail gateway\r");
    assert!(!out.contains("Expunge Mail Gateway.  Confirm"), "{out}");
    a.stop_service(crate::catalog::Service::Mail).unwrap();
    let out = run(&a, "mail service\rexpunge mail gateway\ry\r");
    assert!(out.contains("Expunge Mail Gateway.  Confirm (Y/N):  y\n") && !out.contains("expunged"), "{out}");
    assert!(!a.mail.is_gateway());
}

#[test]
fn a_foreign_domain_must_be_a_name_the_clearinghouse_can_hold() {
    let a = server("names");
    for wrong in ["ADomainOfTwentyOneChr:Xerox", "Far:AnOrganizationOf21Chr", "F*:Xerox", "Far:Xerox:More", "Far"] {
        let out = run(&a, &format!("mail service\radd foreign domain\r{wrong}\r"));
        assert!(out.contains("Must be of the form Domain:Organization\n"), "{wrong}: {out}");
    }
    let out = run(&a, "mail service\rdelete foreign domain\rFar:Xerox\ry\r");
    assert!(out.contains("Confirm (Y/N):  y\nERROR: No such foreign domain is served by this mail service.\n"), "{out}");
    let out = run(&a, "mail service\radd foreign domain\rADomainOfTwentyChars:AnOrganizationOf20Ch\r");
    assert!(!out.contains("Must be of the form"), "{out}");
}

/// `MGWExtInterfaceImpl` entry 23: what a start and a length ask for is
/// told by whether an interval starts then and whether the length is 0.
#[test]
fn change_foreign_gateway_adds_changes_and_deletes_an_interval_by_its_start_and_length() {
    let a = server("intervals");
    a.mail.add_foreign_gateway("far:1", &[crate::mail::gateway::Interval { start: 60, stop: 120 }, crate::mail::gateway::Interval { start: 600, stop: 660 }]).unwrap().unwrap();
    let change = |typed: &str| run(&a, &format!("mail service\rchange foreign gateway\rfar:1\r{typed}\r"));
    let kept = || a.mail.foreign_gateway("far:1").unwrap().map(|f| f.intervals.iter().map(|i| (i.start, i.stop)).collect::<Vec<_>>());
    let out = change("1\r1:00\r2:00\ry");
    assert!(out.contains("Change calling interval.  Confirm (Y/N):  y\nDone.\n"), "{out}");
    assert_eq!(kept(), Some(vec![(60, 180), (600, 660)]));
    let out = change("1\r1:00\r9:30\ry");
    assert!(out.contains("ERROR: Calling interval overlaps another interval.\n"), "{out}");
    assert_eq!(kept(), Some(vec![(60, 180), (600, 660)]), "the old one is put back");
    let out = change("1\r1:00\r0:00\ry");
    assert!(out.contains("Delete calling interval.  Confirm (Y/N):  y\nDone.\n"), "{out}");
    assert_eq!(kept(), Some(vec![(600, 660)]));
    let out = change("1\r1:00\r0:00");
    assert!(out.contains("ERROR: No such calling interval exists.\n"), "{out}");
    let out = change("2\r\r");
    assert!(out.contains("New number:  far:1\nNo Change Was Made\n"), "{out}");
    let out = change("2\r!Nowhere\r");
    assert!(out.contains("ERROR: Problem finding address for that name.\n"), "{out}");
}
