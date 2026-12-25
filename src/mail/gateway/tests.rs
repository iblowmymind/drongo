use super::*;

#[test]
fn an_interval_is_a_start_and_a_length_and_midnight_splits_it() {
    assert_eq!(intervals(22 * 60, 4 * 60), Some(vec![Interval { start: 1320, stop: 1440 }, Interval { start: 0, stop: 120 }]));
    assert_eq!(intervals(60, 23 * 60), Some(vec![Interval { start: 60, stop: 1440 }]));
    assert_eq!((intervals(60, 0), intervals(1440, 60), intervals(0, 1441)), (None, None, None));
    assert_eq!(intervals(0, 0), Some(vec![Interval { start: 0, stop: 1440 }]), "the whole day");
    assert_eq!(time_text(1440), "24:00");
}

pub(super) fn store(tag: &str) -> Store {
    let d = std::env::temp_dir().join(format!("drongo-mgw-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Store::open(&d).unwrap()
}

/// Services 11.2 `MGWXNSPolicyImpl` entry 3 joins the intervals on both
/// sides of midnight.
#[test]
fn a_calling_interval_past_midnight_ends_in_the_morning() {
    let night = intervals(22 * 60, 4 * 60).unwrap();
    let last = |h: u32, m: u32| last_call(&night, h * 60 + m);
    assert_eq!([last(22, 0), last(23, 50), last(1, 44), last(1, 45), last(12, 0)], [false, false, false, true, true]);
    let day = [Interval { start: 0, stop: 1440 }];
    assert!(!last_call(&day, 12 * 60) && last_call(&day, 23 * 60 + 50), "one that is the whole day ends each midnight");
}

#[test]
fn mail_for_a_foreign_domain_waits_on_the_gateway_queue_and_is_kept_until_sent() {
    let s = store("queue");
    s.add_foreign_gateway("far:1", &[Interval { start: 0, stop: 1440 }]).unwrap().unwrap();
    assert_eq!(s.add_foreign_domain("Far:Xerox", "nowhere:2").unwrap(), Err(Refused::UnknownGateway));
    s.add_foreign_domain("Far:Xerox", "far:1").unwrap().unwrap();
    assert_eq!(s.add_foreign_domain("far:xerox", "far:1").unwrap(), Err(Refused::DomainServed));
    let id = s.post("Ann:Drongo:Xerox", 4, &[], &[(0, b"x".to_vec().into())], &[crate::mail::routing::Destination::Gateway("Jim:Far:Xerox".into()), crate::mail::routing::Destination::Gateway("Bob:Near:Xerox".into())]).unwrap();
    assert_eq!((s.gateway_queue_length(), s.pending_queue_length()), (1, 1), "a domain that is not foreign is routed anew");
    s.off_pending_queue(id, &"Bob:Near:Xerox".into()).unwrap();
    assert!(s.message(id).unwrap().is_some(), "the queue keeps the message");
    let w = s.waiting("far:1").unwrap();
    assert_eq!((w.len(), w[0].to.clone()), (1, vec!["Jim:Far:Xerox".into()]));
    s.sent("far:1", id).unwrap();
    assert!(s.message(id).unwrap().is_none(), "sent and held by nobody, it goes");
}

#[test]
fn overlapping_intervals_are_refused_and_a_renumbered_gateway_keeps_its_domains() {
    let s = store("intervals");
    s.add_foreign_gateway("far:1", &[Interval { start: 60, stop: 120 }]).unwrap().unwrap();
    assert_eq!(s.add_intervals("far:1", &[Interval { start: 90, stop: 200 }]).unwrap(), Err(Refused::Overlaps));
    s.add_intervals("far:1", &[Interval { start: 120, stop: 200 }]).unwrap().unwrap();
    assert_eq!(s.delete_interval("far:1", 61).unwrap(), Err(Refused::NoSuchInterval));
    s.add_foreign_domain("Far:Xerox", "far:1").unwrap().unwrap();
    s.renumber_foreign_gateway("far:1", "far:2").unwrap().unwrap();
    assert_eq!(s.foreign_domain("Far:Xerox").as_deref(), Some("far:2"));
    assert_eq!(s.foreign_gateway("far:2").unwrap().unwrap().intervals.len(), 2);
    s.expunge_gateway().unwrap();
    assert!(s.foreign_gateways().unwrap().is_empty() && s.foreign_domains().unwrap().is_empty() && !s.is_gateway());
}

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-mgw-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = crate::prefix::Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

/// `MGWXNSBCImpl` entry 9; `CheckForDeliveryReport`.
#[test]
fn an_older_gateway_is_sent_mail_in_its_own_form_and_no_report_of_deliveries() {
    use crate::xns::mail::report::{self, Delivered};
    let s = server("older");
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let phone = l.local_addr().unwrap().to_string();
    let older = std::thread::spawn(move || {
        let soon = Duration::from_secs(20);
        let mut line = link::Link::answering(l.accept().unwrap().0).unwrap();
        assert!(line.answer(Instant::now() + soon).unwrap());
        let _number = line.receive(soon).unwrap();
        let mut mail = Vec::new();
        // To each, the probe first: taken, as one that knows no greeting.
        while let Some(packet) = line.receive(soon).unwrap() {
            line.send(&[0, 1, 1]).unwrap();
            assert_eq!(line.receive(soon).unwrap(), Some(Vec::new()));
            mail.push(packet);
        }
        mail.split_off(1)
    });
    s.mail.add_foreign_gateway(&phone, &[Interval { start: 0, stop: 1440 }]).unwrap().unwrap();
    let to = [crate::mail::routing::Destination::Gateway("Jim:Far:Xerox".into())];
    s.mail.add_foreign_domain("Far:Xerox", &phone).unwrap().unwrap();
    let heading = crate::mail::format::Heading { subject: "Lunch".into(), ..Default::default() }.encode();
    let id = s.mail.post("Ann:Drongo:Xerox", 4, &[], &[(0, heading.into())], &to).unwrap();
    let m = s.mail.message(id).unwrap().unwrap();
    let good = [Delivered { recipient: "Ann:Drongo:Xerox".into(), at: 0 }];
    for r in report::of_message(&Name::new("Mail", "Drongo", "Xerox"), &m, &good, &[], |n| s.mail.part(&m, n)).unwrap() {
        s.mail.post("", crate::mail::heading::REPORT, &r.optional, &r.parts, &to).unwrap();
    }
    assert_eq!(s.mail.waiting(&phone).unwrap().len(), 2);
    assert_eq!(call(&s, &phone), Ok(1));
    let mail = older.join().unwrap();
    assert_eq!(mail.len(), 1);
    assert!(mail[0].starts_with(&[&[0, 1, 0, 1, 0, 5][..], b"Xerox", &[0, 0, 3], b"Far", &[0, 0, 3], b"Jim"].concat()));
    assert!(s.mail.waiting(&phone).unwrap().is_empty());
}

/// Services 11.2 `MGWUtilitiesImpl` entry 14 marks a message with each
/// gateway it passed; Drongo passes none on.
#[test]
fn mail_from_one_gateway_for_another_goes_back_to_its_sender() {
    let s = server("between");
    s.mail.add_foreign_gateway("127.0.0.1:1", &[Interval { start: 0, stop: 1440 }]).unwrap().unwrap();
    for domain in ["Near:Xerox", "Far:Xerox"] {
        s.mail.add_foreign_domain(domain, "127.0.0.1:1").unwrap().unwrap();
    }
    let to = Recipient { report: Report::NonDelivery, .."Jim:Far:Xerox".into() };
    deliver(&s, &Forwarded { originator: Some(Name::new("Ann", "Near", "Xerox")), return_to: None, contents_type: 4, optional: Vec::new(), to: vec![to], parts: vec![(0, b"x".to_vec().into())] }).unwrap();
    let waiting = s.mail.waiting("127.0.0.1:1").unwrap();
    let names: Vec<String> = waiting.iter().flat_map(|w| &w.to).map(|r| r.name.to_string()).collect();
    assert_eq!(names, ["Ann:Near:Xerox"], "only the report waits for the gateway");
}
