use super::*;

#[test]
fn times_are_read_in_hours_and_minutes_and_midnight_splits_an_interval() {
    assert_eq!(parse_time("1:30"), Some(90));
    assert_eq!(parse_time("24:00"), Some(1440));
    assert_eq!(parse_time("24:01"), None);
    assert_eq!(parse_time("12:60"), None);
    assert_eq!(parse_time("noon"), None);
    assert_eq!(intervals(22 * 60, 2 * 60), Some(vec![Interval { start: 1320, stop: 1440 }, Interval { start: 0, stop: 120 }]));
    assert_eq!(intervals(60, 0), Some(vec![Interval { start: 60, stop: 1440 }]), "a stop of 00:00 is midnight");
    assert_eq!(intervals(60, 60), None);
    assert_eq!(time_text(1440), "24:00");
}

#[test]
fn a_message_crosses_the_line_whole_and_a_damaged_frame_is_refused() {
    let m = Message { clock_offset: 0, id: 1, posted: 0, originator: "Ann:Drongo:Xerox".into(), contents_type: 4, optional: vec![0, 1], parts: vec![(0, 3), (5, 2)] };
    let to = Recipient { id: 7, report: Report::All, .."Jim:Far:Xerox".into() };
    let b = {
        let mut line = Vec::new();
        let size = send(&mut line, &m, std::slice::from_ref(&to), &|n| Ok([b"abc".to_vec(), b"hi".to_vec()][n].clone().into())).unwrap();
        assert_eq!((size as usize + 4, &line[..4]), (line.len(), &(size as u32).to_be_bytes()[..]));
        line.split_off(4)
    };
    let got = decode(&b.clone().into()).unwrap();
    assert_eq!((got.originator, got.contents_type, got.optional, got.to), (m.originator.clone(), 4, vec![0, 1], vec![to]));
    let parts: Vec<_> = got.parts.iter().map(|(t, b)| (*t, b.read().unwrap())).collect();
    assert_eq!(parts, [(0, b"abc".to_vec()), (5, b"hi".to_vec())]);
    for n in 0..b.len() {
        assert!(decode(&b[..n].to_vec().into()).is_none(), "cut at {n}");
    }
}

#[test]
fn a_message_over_64_mb_crosses_the_line_whole() {
    let s = store("large");
    let part: Vec<u8> = (0..(65u32 << 20) / 4).flat_map(u32::to_be_bytes).collect();
    let m = Message { clock_offset: 0, id: 1, posted: 0, originator: "Ann:Drongo:Xerox".into(), contents_type: 4, optional: vec![], parts: vec![(5, part.len() as u32)] };
    let mut line = s.receive().unwrap();
    send(&mut line, &m, &["Jim:Far:Xerox".into()], &|_| Ok(part.clone().into())).unwrap();
    line.close().unwrap();
    let line = Body::from(line);
    let got = decode(&line.slice(4, line.len() - 4).unwrap()).unwrap();
    assert!(matches!(&got.parts[..], [(5, b @ Body::Spooled { .. })] if b.read().unwrap() == part));
    let _ = std::fs::remove_dir_all(s.root());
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
    let night = intervals(22 * 60, 2 * 60).unwrap();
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

/// Services 11.2 `MGWUtilitiesImpl` entry 14 marks a message with each
/// gateway it passed; Drongo passes none on.
#[test]
fn mail_from_one_gateway_for_another_goes_back_to_its_sender() {
    let d = std::env::temp_dir().join(format!("drongo-mgw-between-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = crate::prefix::Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let s = Server::start(p).unwrap();
    s.mail.add_foreign_gateway("127.0.0.1:1", &[Interval { start: 0, stop: 1440 }]).unwrap().unwrap();
    for domain in ["Near:Xerox", "Far:Xerox"] {
        s.mail.add_foreign_domain(domain, "127.0.0.1:1").unwrap().unwrap();
    }
    let to = Recipient { report: Report::NonDelivery, .."Jim:Far:Xerox".into() };
    deliver(&s, &Incoming { originator: "Ann:Near:Xerox".into(), contents_type: 4, optional: Vec::new(), to: vec![to], parts: vec![(0, b"x".to_vec().into())] }).unwrap();
    let waiting = s.mail.waiting("127.0.0.1:1").unwrap();
    let names: Vec<String> = waiting.iter().flat_map(|w| &w.to).map(|r| r.name.to_string()).collect();
    assert_eq!(names, ["Ann:Near:Xerox"], "only the report waits for the gateway");
}
