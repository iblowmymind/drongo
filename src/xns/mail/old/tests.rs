use super::*;
use crate::mail::old::tests::lafite_note;
use crate::xns::clearinghouse::tests::{agent, directory_with};
use crate::xns::Offered;

fn service(tag: &str) -> Arc<Service> {
    let d = std::env::temp_dir().join(format!("drongo-xmail-old-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let store = Arc::new(Store::open(&d).unwrap());
    let dir = directory_with(&[("Tom Sawyer", "fence"), ("John Smith", "secret")], Offered::default());
    for u in ["Tom Sawyer:Dunnock:Xerox", "John Smith:Dunnock:Xerox"] {
        store.add_mailbox(u).unwrap();
    }
    Arc::new(Service::new(store, dir))
}

fn returned(o: Outcome) -> Vec<u8> {
    match o {
        Outcome::Return(b) => b,
        o => panic!("expected a return, got {o:?}"),
    }
}

/// Lafite's MAILTRANSPORT POST as Tom: plain names, post if invalid,
/// lists allowed, contents type 0, no envelope, immediate content.
fn post4(s: &Arc<Service>, to: &[&str], post_anyway: bool, content: &[u8]) -> Outcome {
    let mut w = Writer::default();
    agent(&mut w, "Tom Sawyer", "fence");
    w.word(to.len() as u16);
    for n in to {
        Name::new(n, "Dunnock", "Xerox").write(&mut w);
    }
    w.bool(post_anyway).bool(true).long(0).word(0).word(1);
    match s.call_transport(4, 1, &w.done()) {
        Outcome::ReceiveBulk(f) => (f.0)(Ok(content.to_vec())),
        o => o,
    }
}

/// Inbasket 1 Logon as John: the session record.
fn logon1(s: &Arc<Service>) -> Vec<u8> {
    let mut w = Writer::default();
    agent(&mut w, "John Smith", "secret");
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
    w.word(0).word(0).word(0).word(0).bool(true);
    let b = returned(s.call_inbasket(1, 5, &w.done()));
    assert_eq!(&b[6..], &[0, 2], "cacheStatus 2, as SDS answers");
    b[..6].to_vec()
}

fn call1(s: &Arc<Service>, procedure: u16, session: &[u8], args: &[u8]) -> Outcome {
    let mut w = Writer::default();
    w.bytes(session).bytes(args);
    s.call_inbasket(1, procedure, &w.done())
}

#[test]
fn lafite_posts_with_mailtransport_4_and_reads_with_inbasket_1() {
    let s = service("lafite");
    let b = returned(post4(&s, &["John Smith"], true, &lafite_note("John Smith:Dunnock:Xerox", "Fence", "Paint it.")));
    assert_eq!(&b[..4], &[0, 0, 0x4d, 0x53], "no invalid names, then the message ID");
    // A reply names the message by its unique string: a date to read.
    let posted = s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().remove(0).message;
    let heading = s.store.part(&posted, 0).unwrap();
    assert!(String::from_utf8_lossy(&heading).contains(" GMT"), "{heading:?}");

    let ib = logon1(&s);
    // MailCheck: last index 1, new count 0 (as SDS), primary and up, then
    // the continuance.
    assert_eq!(returned(call1(&s, 6, &ib, &[])), [0, 1, 0, 0, 0, 1, 0, 1, 0x01, 0x2c]);
    // Locate NEW finds message 1.
    assert_eq!(returned(call1(&s, 3, &ib, &[0, 0])), [0, 1]);
    // List 1..1 with BodyType: one element, then the last segment.
    let mut w = Writer::default();
    w.word(1).word(1).bool(true).bool(true).word(1).long(17).word(1);
    let Outcome::ReturnWithBulk { bulk, .. } = call1(&s, 2, &ib, &w.done()) else { panic!("List sends a stream") };
    assert_eq!(&bulk[..6], &[0, 0, 0, 1, 0, 1], "next segment of one, index 1");
    assert!(bulk.ends_with(&[0, 1, 0, 0, 0, 17, 0, 2, 0, 0, 0, 4, 0, 1, 0, 0]), "BodyType 4, then the last segment");
    // Retrieve 1 as contents type 0: the old serialized file.
    let mut w = Writer::default();
    w.word(1).long(0).word(1);
    let Outcome::ReturnWithBulk { bulk, results } = call1(&s, 8, &ib, &w.done()) else { panic!("Retrieve sends the content") };
    let tree = crate::mail::old::read_file(&bulk).unwrap();
    let text = |t: u32| tree.attributes.iter().find(|a| a.0 == t).map(|a| Reader::new(&a.1).string().unwrap());
    assert_eq!((text(9).as_deref(), text(4687).as_deref()), (Some("Fence"), Some("Paint it.")));
    assert!(results.windows(10).any(|x| x == b"Tom Sawyer"), "the envelope's originator");
    // Mark it known: nothing new is left; then delete it.
    let mut w = Writer::default();
    w.word(1).word(1).word(1);
    returned(call1(&s, 0, &ib, &w.done()));
    assert_eq!(returned(call1(&s, 3, &ib, &[0, 0])), [0, 0]);
    returned(call1(&s, 1, &ib, &[0, 1, 0, 1]));
    assert_eq!(returned(call1(&s, 6, &ib, &[]))[..2], [0, 0]);
    assert_eq!(returned(call1(&s, 4, &ib, &[])), [0; 8], "Logoff gives back a cache verifier");
    assert!(matches!(call1(&s, 6, &ib, &[]), Outcome::Abort { error: 5, .. }), "the session is gone");
}

#[test]
fn an_old_client_reads_mail_posted_by_a_new_one() {
    let s = service("cross");
    let h = crate::mail::format::Heading { originator: Some("Tom Sawyer:Dunnock:Xerox".into()), to: vec!["John Smith:Dunnock:Xerox".into()], subject: "Hi".into(), ..Default::default() };
    s.store.post_note("Tom Sawyer:Dunnock:Xerox", &h, crate::mail::heading::MULTINATIONAL_NOTE, "From ViewPoint 2", &["John Smith:Dunnock:Xerox".into()]).unwrap();
    let ib = logon1(&s);
    let mut w = Writer::default();
    w.word(1).long(0).word(1);
    let Outcome::ReturnWithBulk { bulk, .. } = call1(&s, 8, &ib, &w.done()) else { panic!("content") };
    let tree = crate::mail::old::read_file(&bulk).unwrap();
    let find = |t: u32| tree.attributes.iter().find(|a| a.0 == t).map(|a| a.1.clone()).unwrap();
    assert_eq!(Reader::new(&find(4687)).string().unwrap(), "From ViewPoint 2");
    let mut from = Writer::default();
    from.word(1);
    Name::new("Tom Sawyer", "Dunnock", "Xerox").write(&mut from);
    assert_eq!(find(4672), from.done(), "From is the originator as a plain name list");
}

#[test]
fn an_unknown_recipient_comes_back_with_its_old_reason_and_name() {
    let s = service("invalid");
    let note = lafite_note("Nobody:Dunnock:Xerox", "x", "y");
    let Outcome::Abort { error: 3, args } = post4(&s, &["Nobody"], false, &note) else { panic!("InvalidRecipients") };
    let mut w = Writer::default();
    w.word(1).word(0);
    Name::new("Nobody", "Dunnock", "Xerox").write(&mut w);
    assert_eq!(args, w.done());
}

#[test]
fn a_retrieve_for_the_wrong_contents_type_says_the_right_one() {
    let s = service("mismatch");
    returned(post4(&s, &["John Smith"], true, &lafite_note("John Smith:Dunnock:Xerox", "a", "b")));
    let ib = logon1(&s);
    let mut w = Writer::default();
    w.word(1).long(3).word(1);
    assert!(matches!(call1(&s, 8, &ib, &w.done()), Outcome::Abort { error: 3, args } if args == [0, 0, 0, 0]));
    assert!(matches!(call1(&s, 8, &ib, &[0, 9, 0, 0, 0, 0, 0, 1]), Outcome::Abort { error: 4, .. }), "no message 9");
}

#[test]
fn version_4_server_poll_gives_one_willingness_from_version_5s() {
    let s = service("poll");
    let mut w = Writer::default();
    agent(&mut w, "Tom Sawyer", "fence");
    let b = returned(s.call_transport(4, 0, &w.done()));
    assert_eq!(&b[..4], &[0, 1, 0, 1], "willingness 11 - 10, then one address");
    assert!(matches!(s.call_transport(3, 0, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 4, high: 5 })));
    assert!(matches!(s.call_inbasket(3, 0, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 1, high: 2 })));
}
