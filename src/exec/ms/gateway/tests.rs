use super::super::super::term::Script;
use super::super::super::Session;
use crate::chs::Name;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-mgw-exec-{tag}-{}", std::process::id()));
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

fn free_address() -> String {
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
    let out = run(&a, &format!("mail service\radd foreign gateway\r{phone}\r22:00\r2:00\ry\radd foreign domain\rFar:Xerox\r{phone}\ry\radd foreign domain\rDrongo:Xerox\r"));
    assert!(out.contains("Start time of calling interval:  22:00\nStop time of calling interval:  2:00\nInterval had to be split in two at midnight.\nConfirm (Y/N):  y\nDone.\n"), "{out}");
    assert!(out.contains("Foreign Domain name:  Far:Xerox\nForeign Gateway (phone number): "), "{out}");
    assert!(out.contains("Message domain is served locally.\n"), "{out}");
    let entry = Name::new("FarXerox", "...", "...");
    assert_eq!(a.chs.retrieve_members(&entry, 20006).unwrap().1, [Name::parse(&a.name(), &Name::default())], "other Mail Services are told");
    let other = Name::new("West Mail", "Drongo", "Xerox");
    crate::mail::gateway::registration::add(&a.chs, "Farther", "Xerox", &other).unwrap();
    let out = run(&a, "mail service\radd foreign domain\rFarther:Xerox\r");
    assert!(out.contains("Message domain already served by some mail service.\n"), "{out}");
    let out = run(&a, &format!("mail service\rchange foreign gateway\r{phone}\r1\r2:00\r22:00\ry\rlist foreign domains\rshow foreign gateway\r{phone}\r"));
    assert!(out.contains("        Select one of the following\n        1    Add calling interval\n        2    Change calling interval\n        3    Delete calling interval\n        4    Change foreign gateway phone number\n"), "{out}");
    assert!(out.contains(&format!("Foreign Domains:\n        Far:Xerox  Phone number: {phone}\n")), "{out}");
    assert!(out.contains("Calling intervals:\nStart time: 00:00;  Stop time: 02:00\nStart time: 02:00;  Stop time: 22:00\nStart time: 22:00;  Stop time: 24:00\n"), "{out}");
    assert!(out.contains("Last attempted transfer: None\nLast successful transfer: None\n"), "{out}");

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
    let out = run(&a, &format!("mail service\rshow foreign gateway\r{phone}\rshow rs232c port statistics\r1\r"));
    assert!(out.contains("Last successful transfer: ") && !out.contains("Last successful transfer: None"), "{out}");
    assert!(out.contains("1 messages sent\n"), "{out}");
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
    assert!(out.contains(" Last attempted transfer failed: ") && out.contains("Failure reason: Connection rejected\n"), "{out}");
    assert!(out.contains("Warning: 1 foreign domain(s) are reached through this gateway and will be deleted.\n"), "{out}");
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
    use std::io::{Read, Write};
    let a = server("refuses");
    let far = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let phone = far.local_addr().unwrap().to_string();
    a.mail.add_foreign_gateway(&phone, &[Interval { start: 0, stop: 1440 }]).unwrap().unwrap();
    a.mail.add_foreign_domain("Far:Xerox", &phone).unwrap().unwrap();
    let post = |to: &str| a.mail.post("Ann:Drongo:Xerox", 4, &[], &[(0, b"x".to_vec().into())], &[crate::mail::routing::Destination::Gateway(to.into())]).unwrap();
    let (first, second) = (post("Jim:Far:Xerox"), post("Bob:Far:Xerox"));
    let answering = std::thread::spawn(move || {
        let (mut c, _) = far.accept().unwrap();
        c.read_exact(&mut [0; 8]).unwrap();
        for answer in [b"N", b"A"] {
            let mut n = [0; 4];
            c.read_exact(&mut n).unwrap();
            c.read_exact(&mut vec![0; u32::from_be_bytes(n) as usize]).unwrap();
            c.write_all(answer).unwrap();
        }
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
    assert!(out.contains("Expunge Mail Gateway.  Confirm (Y/N):  y\nThe local gateway has been expunged.\n"), "{out}");
    assert!(!a.mail.is_gateway());
}

#[test]
fn a_foreign_domain_must_be_a_name_the_clearinghouse_can_hold() {
    let a = server("names");
    for wrong in ["ADomainOfTwentyOneChr:Xerox", "Far:AnOrganizationOf21Chr", "F*:Xerox", "Far:Xerox:More", "Far"] {
        let out = run(&a, &format!("mail service\radd foreign domain\r{wrong}\r"));
        assert!(out.contains("Must be of the form Domain:Organization\n"), "{wrong}: {out}");
    }
    let out = run(&a, "mail service\radd foreign domain\rADomainOfTwentyChars:AnOrganizationOf20Ch\r");
    assert!(!out.contains("Must be of the form"), "{out}");
}
