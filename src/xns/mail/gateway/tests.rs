use super::super::forward::tests::server;
use super::*;
use crate::chs::property;
use crate::mail::gateway::{call, Interval};
use crate::mail::heading;
use crate::mail::routing::Destination;

const JIM: &str = "Jim:Far:Xerox";

/// Two Mail Services on one network, each the other's foreign gateway, A's
/// for the domain Far:Xerox, where Jim's mailbox on B is.
fn gateways(tag: &str, last: char) -> (Arc<Server>, Arc<Server>, String) {
    let a = server(&format!("mgw-{tag}-a"), "A:Drongo:Xerox", &format!("00-00-AA-00-0{last}-6A"), None);
    let attachment = a.attachment();
    let hub = attachment.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap();
    let b = server(&format!("mgw-{tag}-b"), "B:Drongo:Xerox", &format!("00-00-AA-00-0{last}-6B"), Some(hub));
    let day = [Interval { start: 0, stop: 1440 }];
    for (from, to) in [(&a, &b), (&b, &a)] {
        let name = Name::parse(&to.name(), &Name::default());
        from.chs.create_object(&name).unwrap();
        from.chs.set_item(&name, property::ADDRESS_LIST, &crate::xns::address_item(to.courier_address())).unwrap();
        from.mail.add_foreign_gateway(&number(from, &to.name()), &day).unwrap().unwrap();
    }
    b.chs.create_domain("Xerox", "Far").unwrap();
    b.chs.create_object(&Name::new("Jim", "Far", "Xerox")).unwrap();
    b.mail.add_mailbox(JIM).unwrap();
    let phone = number(&a, "B");
    assert_eq!(phone, "!B:Drongo:Xerox");
    a.mail.add_foreign_domain("Far:Xerox", &phone).unwrap().unwrap();
    (a, b, phone)
}

fn post(s: &Server, text: &[u8]) -> i64 {
    s.mail.post("Ann:Drongo:Xerox", 4, &[], &[(heading::HEADING_PART, vec![0, 0].into()), (heading::MULTINATIONAL_NOTE, text.to_vec().into())], &[Destination::Gateway(JIM.into())]).unwrap()
}

#[test]
fn mail_for_a_gateway_reached_over_the_internetwork_goes_there_in_one_connection() {
    let (a, b, phone) = gateways("goes", '1');
    // Longer than one packet, and one after another.
    for text in [&b"Hello."[..], &b"Longer. ".repeat(400)] {
        post(&a, text);
    }
    assert_eq!(call(&a, &phone), Ok(2));
    assert_eq!(a.mail.gateway_queue_length(), 0);
    let got = b.mail.deliveries(JIM).unwrap();
    assert_eq!(got.len(), 2);
    let m = &got[1].message;
    assert_eq!((m.originator.as_str(), m.contents_type), ("Ann:Drongo:Xerox", 4));
    let long = b"Longer. ".repeat(400);
    assert!((0..m.parts.len()).any(|n| b.mail.part(m, n).unwrap()== long), "{:?}", m.parts);
    assert_eq!(served(&m.optional), [Name::new("Jim", "Far", "Xerox")], "the next gateway would leave Jim out");
}

#[test]
fn a_gateway_that_takes_no_mail_now_refuses_and_the_message_waits_for_another_route() {
    let (a, b, phone) = gateways("refuses", '2');
    b.mail.policy.set(Op::ServerInput, false, 3);
    post(&a, b"Hello.");
    post(&a, b"Again.");
    assert_eq!(call(&a, &phone), Ok(0), "each on a connection of its own");
    assert_eq!((a.mail.gateway_queue_length(), a.mail.pending_queue_length()), (0, 2));
}

/// `MGWQueueReaderImpl` entry 2: "Gateway found zero recipients for".
#[test]
fn two_gateways_that_each_think_the_other_has_a_domain_do_not_send_mail_back_and_forth() {
    let (a, b, phone) = gateways("loop", '3');
    let back = number(&b, "A");
    a.mail.add_foreign_domain("Lost:Xerox", &phone).unwrap().unwrap();
    b.mail.add_foreign_domain("Lost:Xerox", &back).unwrap().unwrap();
    a.mail.post("Ann:Drongo:Xerox", 4, &[], &[(5, b"\0\x02Hi".to_vec().into())], &[Destination::Gateway("Bob:Lost:Xerox".into())]).unwrap();
    assert_eq!(call(&a, &phone), Ok(1));
    assert_eq!(b.mail.gateway_queue_length(), 1, "B sends it on, to A");
    assert_eq!(call(&b, &back), Ok(0));
    assert_eq!((b.mail.gateway_queue_length(), a.mail.gateway_queue_length()), (0, 0));
}

#[test]
fn a_name_nobody_knows_is_no_gateway() {
    let (a, ..) = gateways("nobody", '4');
    assert_eq!(address(&a, "Nowhere").err(), Some("ERROR: Problem finding address for that name."));
    assert_eq!(address(&a, "").err(), Some("ERROR: Problem scanning name or address."));
    assert_eq!(address(&a, "1.5B.").unwrap(), Addr { net: [0, 0, 0, 1], host: [0, 0, 0, 0, 0, 5], socket: SOCKET });
}

#[test]
fn a_damaged_head_is_refused_without_a_panic() {
    let m = Message { clock_offset: 0, id: 1, posted: 0, originator: "Ann:Drongo:Xerox".into(), contents_type: 4, optional: Vec::new(), parts: vec![(5, 4)] };
    let me = Name::new("A", "Drongo", "Xerox");
    let b = head(&me, &m, &[Name::new("Jim", "Far", "Xerox")], 1234);
    let h = read_head(&b).unwrap();
    assert_eq!((h.to, h.size, h.start), (vec![Name::new("Jim", "Far", "Xerox")], 1234, b.len()));
    for n in 0..b.len() {
        assert!(read_head(&b[..n]).is_err(), "cut at {n}");
    }
}

#[test]
fn the_log_tells_of_a_call_between_gateways_in_services_words() {
    assert_eq!(log::gateway(Gateway::Forwarded("1-2"), "!B"), "Gateway forwarded 1-2 to !B");
    assert_eq!(log::gateway(Gateway::Refused("1-2"), "!B"), "Gateway forwarded 1-2 to !B: failed - unknown reason");
    assert_eq!(log::all_served("1-2"), "Gateway found zero recipients for 1-2");
}
