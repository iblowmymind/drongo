use super::*;
use crate::catalog::Service;
use crate::chs::property;
use crate::mail::forward::target;
use crate::prefix::profile::{NETWORK, SERVER};
use crate::prefix::Prefix;
use crate::server::Run;
use std::time::Duration;

/// A server with its Mail Service started, on the NetHub `hub` or hosting
/// its own.
fn server(tag: &str, name: &str, processor: &str, hub: Option<&str>) -> Arc<Server> {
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

/// MailboxesValue naming one server.
fn mailboxes(at: &Name) -> Vec<u16> {
    let mut w = Writer::default();
    w.long(0).word(1);
    at.write(&mut w);
    w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect()
}

/// Mail posted here for a user whose mailbox is on another Mail Service is
/// sent there over the network with ForwardMessage, under this server's
/// own credentials, and arrives as it was posted.
#[test]
fn mail_for_a_mailbox_on_another_mail_service_is_sent_there() {
    let a = server("a", "A:Drongo:Xerox", "00-00-AA-00-00-3A", None);
    let attachment = a.attachment();
    let hub = attachment.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap();
    let b = server("b", "B:Drongo:Xerox", "00-00-AA-00-00-3B", Some(hub));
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

    a.mail.post("Tom Sawyer:Drongo:Xerox", 4, &[], &[(0, vec![0, 0]), (5, b"\0\x02Hi".to_vec())], &[target(&bn.to_string(), &john.to_string())]).unwrap();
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
    assert_eq!(a.mail.contacted(), [(bn.to_string(), crate::mail::forward::Contact::Up)]);
}

/// Only a range that has 2 and not 3 gets version 2
/// (`DoesRemoteWantOldVersion`).
#[test]
fn a_mail_service_with_only_version_2_wants_the_old_version() {
    let range = |low: u16, high: u16| Writer::default().word(low).word(high).done();
    assert!(wants_old_version(&range(2, 2)));
    assert!(!wants_old_version(&range(1, 1)));
    assert!(!wants_old_version(&range(4, 5)));
    assert!(!wants_old_version(&[]));
}
