use super::*;
use crate::mail::routing::Destination;
use crate::xns::mail::routing::Router;
use crate::catalog::Service;
use crate::chs::property;
use crate::prefix::profile::{NETWORK, SERVER};
use crate::prefix::Prefix;
use crate::server::Run;
use std::time::Duration;

/// A server with its Mail Service started, on the NetHub `hub` or hosting
/// its own.
pub(crate) fn server(tag: &str, name: &str, processor: &str, hub: Option<&str>) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-forward-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    match hub {
        Some(addr) => {
            p.set(NETWORK, "Attachment", "Join NetHub").unwrap();
            p.set(NETWORK, "NetHub Address", addr).unwrap();
        }
        None => p.set(NETWORK, "NetHub Address", "127.0.0.1:0").unwrap(),
    }
    p.set(SERVER, "Server Name", name).unwrap();
    p.set(SERVER, "Network Number", "1").unwrap();
    p.set(SERVER, "Processor Number", processor).unwrap();
    let s = Server::start(p).unwrap();
    if s.state(Service::Mail) != Some(Run::Started) {
        s.start_service(Service::Mail).unwrap();
    }
    s
}

fn mailbox_args(user: &Name) -> Vec<u8> {
    let mut w = Writer::default();
    user.write(&mut w);
    w.done()
}

/// MailboxesValue naming one server.
pub(crate) fn mailboxes(at: &Name) -> Vec<u16> {
    let mut w = Writer::default();
    w.long(0).word(1);
    at.write(&mut w);
    w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect()
}

/// Two Mail Services, A and B, on one network, and John Smith, known to
/// both, whose mailbox is on B.
fn john_on_b(tag: &str) -> (Arc<Server>, Arc<Server>, Name) {
    let a = server(&format!("{tag}-a"), "A:Drongo:Xerox", "00-00-AA-00-00-3A", None);
    let attachment = a.attachment();
    let hub = attachment.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap();
    let b = server(&format!("{tag}-b"), "B:Drongo:Xerox", "00-00-AA-00-00-3B", Some(hub));
    let (an, bn) = (Name::parse(&a.name(), &Name::default()), Name::parse(&b.name(), &Name::default()));
    let john = Name::new("John Smith", &an.domain, &an.organization);
    // Both Clearinghouses know John, whose mailbox is on B; A's also knows
    // B, where it is and its key.
    for s in [&a, &b] {
        s.chs.create_object(&john).unwrap();
        s.chs.set_item(&john, property::MAILBOXES, &mailboxes(&bn)).unwrap();
    }
    b.mail.add_mailbox(&john.to_string()).unwrap();
    a.chs.create_object(&bn).unwrap();
    a.chs.set_item(&bn, property::ADDRESS_LIST, &crate::xns::address_item(b.courier_address())).unwrap();
    a.chs.set_strong_key(&bn, b.chs.strong_key(&bn)).unwrap();
    (a, b, john)
}

/// Mail posted here for a user whose mailbox is on another Mail Service is
/// sent there over the network with ForwardMessage, under this server's
/// own credentials, and arrives as it was posted.
#[test]
fn mail_for_a_mailbox_on_another_mail_service_is_sent_there() {
    let (a, b, john) = john_on_b("a");
    let (an, bn) = (Name::parse(&a.name(), &Name::default()), Name::parse(&b.name(), &Name::default()));

    a.mail.post("Tom Sawyer:Drongo:Xerox", 4, &[], &[(0, vec![0, 0].into()), (5, b"\0\x02Hi".to_vec().into())], &[Destination::Elsewhere { server: bn.to_string(), to: Recipient { name: john.clone(), id: 3, report: Report::NonDelivery } }]).unwrap();
    assert!(a.mail.deliveries(&john.to_string()).unwrap().is_empty());
    let end = std::time::Instant::now() + Duration::from_secs(20);
    let mut now = crate::store::now_unix();
    while a.mail.forward_queue_length() > 0 {
        assert!(std::time::Instant::now() < end, "the message did not go");
        now += 7200;
        send_due(&a, now);
        std::thread::sleep(Duration::from_millis(20));
    }
    let got = b.mail.deliveries(&john.to_string()).unwrap();
    assert_eq!(got.len(), 1, "it arrived once");
    let m = &got[0].message;
    assert_eq!((m.originator.as_str(), m.contents_type, m.parts.as_slice()), ("Tom Sawyer:Drongo:Xerox", 4, &[(0, 2), (5, 4)][..]));
    assert_eq!(b.mail.part(m, 1).unwrap(), b"\0\x02Hi");
    assert_eq!(a.mail.contacted(), [(bn.to_string(), Contact::Up)]);

    // B may be told to forget where John's mailbox is.
    assert_eq!(ask(&a, &bn, SEND_CACHE_FLUSH, |_| (mailbox_args(&john), mailbox_args(&john))), Some(vec![0, 0]));

    // B stops taking mail: a QueryUp says so, and what is posted for it
    // waits until another says it is up.
    assert!(is_up(&a, &bn.to_string()));
    b.mail.policy.set(Op::ServerInput, false, 3);
    assert!(!is_up(&a, &bn.to_string()));
    a.mail.heard_from(&bn.to_string(), Contact::Down);
    let here = Router { store: &a.mail, db: &a.chs, here: &an, network: None };
    let mail = super::super::Mail { originator: None, return_to: None, contents_type: 4, optional: &[], parts: &[(0, vec![0, 0].into())] };
    here.send(mail, &[Recipient { name: john.clone(), id: 3, report: Report::Never }]).unwrap();
    assert_eq!((a.mail.pending_queue_length(), a.mail.forward_queue_length()), (1, 0));
    b.mail.policy.set(Op::ServerInput, true, 3);
    let end = std::time::Instant::now() + Duration::from_secs(20);
    while b.mail.deliveries(&john.to_string()).unwrap().len() < 2 {
        // Asked each time round: a loaded machine may miss an answer.
        a.mail.forward.ask_next.store(1, Ordering::Relaxed);
        assert!(std::time::Instant::now() < end, "the message did not go once B was up");
        let now = crate::store::now_unix();
        ask_due(&a, now);
        super::super::routing::retry_pending(&a, now);
        send_due(&a, now);
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A message over 64 MB goes to another Mail Service as any other, read
/// from its files as the network takes it and written to B's as it comes.
#[test]
fn a_message_over_64_mb_is_sent_to_another_mail_service_whole() {
    let (a, b, john) = john_on_b("large");
    let total = crate::xns::courier::MAX_BULK as u64 + (1 << 20) + 3;
    let mut part = a.mail.receive().unwrap();
    let piece: Vec<u8> = (0..1u32 << 20).map(|n| (n % 251) as u8).collect();
    while part.len() < total {
        let n = (total - part.len()).min(piece.len() as u64);
        part.write(&piece[..n as usize]).unwrap();
    }
    part.close().unwrap();
    let sent = std::fs::read(part.path()).unwrap();
    let to = Destination::Elsewhere { server: b.name(), to: Recipient { name: john.clone(), id: 3, report: Report::NonDelivery } };
    a.mail.post("Tom Sawyer:Drongo:Xerox", 4, &[], &[(5, part.into())], &[to]).unwrap();
    let end = std::time::Instant::now() + Duration::from_secs(120);
    while a.mail.forward_queue_length() > 0 {
        assert!(std::time::Instant::now() < end, "the message did not go");
        send_due(&a, crate::store::now_unix());
        std::thread::sleep(Duration::from_millis(20));
    }
    let got = b.mail.deliveries(&john.to_string()).unwrap();
    assert_eq!(got[0].message.parts, [(5, total as u32)]);
    assert!(b.mail.part(&got[0].message, 0).unwrap() == sent, "as it was sent");
}

/// A recipient only another Clearinghouse knows is asked about there; one
/// it does not know either is reported to the sender.
#[test]
fn a_recipient_only_another_clearinghouse_knows_is_found_there() {
    let a = server("far-a", "A:Drongo:Xerox", "00-00-AA-00-00-4A", None);
    let attachment = a.attachment();
    let hub = attachment.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap();
    let b = server("far-b", "B:Drongo:Xerox", "00-00-AA-00-00-4B", Some(hub));
    let bn = Name::parse(&b.name(), &Name::default());
    b.chs.create_domain(&bn.organization, "Far").unwrap();
    let far = |n: &str| Name::new(n, "Far", &bn.organization);
    b.chs.create_object(&far("Bob")).unwrap();
    b.chs.set_item(&far("Bob"), property::MAILBOXES, &mailboxes(&bn)).unwrap();
    b.chs.create_object(&far("Crew")).unwrap();
    b.chs.add_group(&far("Crew"), property::MEMBERS, &[far("B*")]).unwrap();
    let tom = Name::new("Tom Sawyer", &bn.domain, &bn.organization);
    a.chs.create_object(&tom).unwrap();
    a.mail.add_mailbox(&tom.to_string()).unwrap();
    let wants = |n: &str| Recipient { name: far(n), id: 1, report: Report::NonDelivery };
    let here = Name::parse(&a.name(), &Name::default());
    let at_once = Router { store: &a.mail, db: &a.chs, here: &here, network: None };
    let mail = super::super::Mail { originator: Some(&tom), return_to: Some(&tom), contents_type: 4, optional: &[], parts: &[(0, vec![0, 0].into())] };
    at_once.send(mail, &[wants("Bob"), wants("Crew"), wants("Ghost")]).unwrap();
    assert_eq!((a.mail.pending_queue_length(), a.mail.forward_queue_length()), (1, 0));
    let router = Router { network: Some(&a.client), ..at_once };
    let end = std::time::Instant::now() + Duration::from_secs(20);
    let mut now = crate::store::now_unix();
    while a.mail.pending_queue_length() > 0 {
        assert!(std::time::Instant::now() < end, "the names were not found");
        for p in a.mail.due_pending(now).unwrap() {
            router.retry(&p, now).unwrap();
        }
        now += 3600;
    }
    let due = a.mail.due_to_forward(now).unwrap();
    assert_eq!(due.iter().map(|w| (w.server.clone(), w.recipients.clone())).collect::<Vec<_>>(), [(bn.to_string(), vec![wants("Bob")])], "Bob himself and as one of the crew");
    let got = a.mail.deliveries(&tom.to_string()).unwrap();
    assert_eq!((got.len(), got[0].message.contents_type), (1, 6), "the ghost is reported");
}

/// Any range with 2 in it gets version 2 (`DoesRemoteWantOldVersion`);
/// Services 11.0 offers 1 to 2.
#[test]
fn a_mail_service_with_version_2_and_not_3_wants_the_old_version() {
    let range = |low: u16, high: u16| Writer::default().word(low).word(high).done();
    assert!(wants_old_version(&range(2, 2)));
    assert!(wants_old_version(&range(1, 2)));
    assert!(!wants_old_version(&range(1, 1)));
    assert!(!wants_old_version(&range(4, 5)));
    assert!(!wants_old_version(&[]));
}
