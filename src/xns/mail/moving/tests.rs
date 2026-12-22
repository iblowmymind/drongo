use super::super::forward::{send_due, tests::server};
use super::*;
use crate::chs::property;
use crate::mail::routing::{Destination, Recipient, Report};
use std::time::Duration;

const JOHN: &str = "John Smith:Drongo:Xerox";

/// Two Mail Services whose Clearinghouses know each other, and John.
fn two(tag: &str, last: char) -> (Arc<Server>, Arc<Server>, Name, Name) {
    let a = server(&format!("{tag}-a"), "A:Drongo:Xerox", &format!("00-00-AA-00-0{last}-0A"), None);
    let attachment = a.attachment();
    let hub = attachment.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap();
    let b = server(&format!("{tag}-b"), "B:Drongo:Xerox", &format!("00-00-AA-00-0{last}-0B"), Some(hub));
    let [an, bn] = [&a, &b].map(|s| Name::parse(&s.name(), &Name::default()));
    for (s, own, other, on) in [(&a, &an, &b, &bn), (&b, &bn, &a, &an)] {
        s.chs.create_object(&john()).unwrap();
        let _ = s.chs.create_object(on);
        s.chs.set_item(on, property::ADDRESS_LIST, &crate::xns::address_item(other.courier_address())).unwrap();
        s.chs.set_item(on, property::MAIL_SERVICE, &[0]).unwrap();
        // Each knows both servers' keys, as one Clearinghouse would.
        for n in [own, on] {
            s.chs.set_strong_key(n, Some([1, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF])).unwrap();
        }
    }
    (a, b, an, bn)
}

fn john() -> Name {
    Name::parse(JOHN, &Name::default())
}

/// Send what waits until nothing does.
fn send_all(s: &Arc<Server>) {
    let end = std::time::Instant::now() + Duration::from_secs(20);
    let mut now = crate::store::now_unix();
    while s.mail.forward_queue_length() > 0 {
        assert!(std::time::Instant::now() < end, "the mail did not go");
        now += 7200;
        send_due(s, now);
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_mailbox_moved_to_another_mail_service_is_made_there_and_its_mail_follows() {
    let (a, b, an, bn) = two("move", '5');
    registration::give(&a.mail, &a.chs, &an, &john()).unwrap();
    a.mail.post("Tom:Drongo:Xerox", 4, &[], &[(5, b"\0\x02Hi".to_vec().into())], &[JOHN.into()]).unwrap();
    let was = registration::servers_of(&a.chs, &john());
    for s in [&a, &b] {
        registration::record(&s.mail, &s.chs, &john(), std::slice::from_ref(&bn)).unwrap();
    }
    assert_eq!(create_elsewhere(&a, &bn, &john()), Ok(()));
    assert!(b.mail.has_mailbox(JOHN));
    registration::moved(&a.mail, &a.chs, &an, &john(), &was).unwrap();
    assert!(!a.mail.has_mailbox(JOHN));
    send_all(&a);
    let got = b.mail.deliveries(JOHN).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(b.mail.part(&got[0].message, 0).unwrap(), b"\0\x02Hi");
}

/// SDS 14 `MSSiteCacheImpl` asks `MGWCH.SiteFromRName` for a name no
/// Clearinghouse knows.
#[test]
fn mail_for_a_foreign_domain_goes_to_the_mail_service_registered_as_its_gateway() {
    use crate::mail::gateway::{registration, Interval};
    let (a, b, an, bn) = two("gateway", '8');
    a.mail.add_foreign_gateway("far:1", &[Interval { start: 0, stop: 1 }]).unwrap().unwrap();
    a.mail.add_foreign_domain("Far:Away", "far:1").unwrap().unwrap();
    registration::add(&a.chs, "Far", "Away", &an).unwrap();
    let router = Router { store: &b.mail, db: &b.chs, here: &bn, network: Some(&b.client) };
    let to = |s: &str| Recipient { name: Name::parse(s, &Name::default()), id: 0, report: Report::NonDelivery };
    let routes = router.routes(None, &[to("Jim:Far:Away"), to("Jim:Nowhere:Away")]);
    assert_eq!(routes.to, [Destination::Elsewhere { server: an.to_string(), to: to("Jim:Far:Away") }]);
    assert_eq!(routes.bad.len(), 1, "a domain nobody is the gateway to");
    b.mail.post("Tom:Drongo:Xerox", 4, &[], &[(5, b"\0\x02Hi".to_vec().into())], &routes.to).unwrap();
    send_all(&b);
    assert_eq!(a.mail.gateway_queue_length(), 1);
}

#[test]
fn a_mail_service_told_that_a_mailbox_moved_sends_on_what_it_holds() {
    let (a, b, an, bn) = two("told", '6');
    registration::give(&a.mail, &a.chs, &an, &john()).unwrap();
    a.mail.post("Tom:Drongo:Xerox", 4, &[], &[(5, b"\0\x02Hi".to_vec().into())], &[JOHN.into()]).unwrap();
    registration::record(&b.mail, &b.chs, &john(), std::slice::from_ref(&an)).unwrap();
    registration::record(&a.mail, &a.chs, &john(), std::slice::from_ref(&bn)).unwrap();
    // Added at B, whose Clearinghouse still names A: B tells A.
    registration::give(&b.mail, &b.chs, &bn, &john()).unwrap();
    send_all(&b);
    assert!(!a.mail.has_mailbox(JOHN), "A was told");
    send_all(&a);
    assert_eq!(b.mail.deliveries(JOHN).unwrap().len(), 1);
}

#[test]
fn a_mail_service_that_cannot_be_reached_is_told_apart_from_one_that_refuses() {
    let (a, b, _, bn) = two("refuse", '7');
    // B's Clearinghouse gives John no mailbox.
    assert_eq!(create_elsewhere(&a, &bn, &john()), Err(NotMade::Refused));
    assert!(!b.mail.has_mailbox(JOHN));
    assert_eq!(create_elsewhere(&a, &Name::new("Nowhere", "Drongo", "Xerox"), &john()), Err(NotMade::Unreachable));
}

#[test]
fn the_daily_check_keeps_mailboxes_named_here_or_holding_mail_and_removes_the_empty_rest() {
    let a = server("check", "A:Drongo:Xerox", "00-00-AA-00-08-0A", None);
    let here = Name::parse(&a.name(), &Name::default());
    let router = Router { store: &a.mail, db: &a.chs, here: &here, network: None };
    a.chs.create_object(&john()).unwrap();
    registration::give(&a.mail, &a.chs, &here, &john()).unwrap();
    assert_eq!(router.check_mailbox(JOHN).unwrap(), Checked::Stays);
    // His property goes: the mailbox stays while it holds a message.
    a.chs.delete_property(&john(), property::MAILBOXES).unwrap();
    let id = a.mail.post("Tom:Drongo:Xerox", 4, &[], &[(5, b"Hi".to_vec().into())], &[JOHN.into()]);
    assert!(id.is_ok());
    assert_eq!(router.check_mailbox(JOHN).unwrap(), Checked::Stays);
    assert!(a.mail.has_mailbox(JOHN));
    a.mail.add_mailbox("Nobody:Drongo:Xerox").unwrap();
    assert_eq!(router.check_mailbox("Nobody:Drongo:Xerox").unwrap(), Checked::Removed);
    // A domain this Clearinghouse does not have can't be asked about now.
    a.mail.add_mailbox("Bob:Far:Xerox").unwrap();
    assert_eq!(router.check_mailbox("Bob:Far:Xerox").unwrap(), Checked::Stays);
}

/// `CreateMailbox` leaves the property alone when it names this server first.
#[test]
fn making_a_lost_primary_mailbox_again_keeps_the_secondary_one() {
    let a = server("again", "A:Drongo:Xerox", "00-00-AA-00-0B-0A", None);
    let [here, there] = [a.name(), "There:Drongo:Xerox".into()].map(|n| Name::parse(&n, &Name::default()));
    a.chs.create_object(&john()).unwrap();
    registration::record(&a.mail, &a.chs, &john(), &[here.clone(), there.clone()]).unwrap();
    registration::give(&a.mail, &a.chs, &here, &john()).unwrap();
    assert!(a.mail.has_mailbox(JOHN));
    assert_eq!(registration::servers_of(&a.chs, &john()), [here, there]);
    assert_eq!(a.mail.forward_queue_length(), 0, "the other Mail Service is told nothing");
}

#[test]
fn the_next_check_is_at_eleven_in_the_evening_local_time() {
    let day = 20_000 * DAY;
    assert_eq!(next_check(day, 0), day + 23 * 3600);
    assert_eq!(next_check(day + 23 * 3600, 0), day + DAY + 23 * 3600);
    assert_eq!(next_check(day, 2 * 3600), day + 21 * 3600);
}

#[test]
fn a_damaged_mailbox_update_is_refused_without_a_panic() {
    let mut w = Writer::default();
    w.word(0).long(7);
    john().write(&mut w);
    let good = w.done();
    assert!(registration::read_update(&good).unwrap().unwrap().same(&john()));
    for n in 0..good.len() {
        assert!(registration::read_update(&good[..n]).is_err(), "{n} bytes");
        let mut bad = good.clone();
        bad[n] ^= 0xFF;
        let _ = registration::read_update(&bad);
    }
}
