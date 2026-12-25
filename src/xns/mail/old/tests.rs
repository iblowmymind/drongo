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
    post4_of_type(s, to, post_anyway, 0, content)
}

fn post4_of_type(s: &Arc<Service>, to: &[&str], post_anyway: bool, contents_type: u32, content: &[u8]) -> Outcome {
    let mut w = Writer::default();
    agent(&mut w, "Tom Sawyer", "fence");
    w.word(to.len() as u16);
    for n in to {
        Name::new(n, "Dunnock", "Xerox").write(&mut w);
    }
    w.bool(post_anyway).bool(true).long(contents_type).word(0).word(1);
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
    assert_eq!(&b[8..], &[0, 2], "cacheStatus 2, as SDS answers");
    b[..8].to_vec()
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
    assert!(s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().is_empty(), "deleted at once");
    assert_eq!(returned(call1(&s, 6, &ib, &[]))[..2], [0, 1], "it keeps its position while the session lasts");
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
    assert!(matches!(s.call_transport(6, 0, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 1, high: 5 })));
    assert!(matches!(s.call_inbasket(3, 0, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 1, high: 2 })));
}

/// Services 11.0's `MailCourierImpl` describes versions 1 to 4: before 3
/// ServerPoll has credentials alone and Post a name for its envelope,
/// before 4 Post gives no message ID.
#[test]
fn a_client_with_mailtransport_2_or_3_finds_the_service_and_posts() {
    let s = service("transport-2-3");
    let mut nobody = Writer::default();
    nobody.word(0).word(0);
    let b = returned(s.call_transport(2, 0, &nobody.done()));
    assert_eq!((&b[..4], b.len()), (&[0u8, 1, 0, 1][..], 16), "willingness and one address, no more");
    for version in [2, 3] {
        let mut w = Writer::default();
        agent(&mut w, "Tom Sawyer", "fence");
        w.word(1);
        Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
        if version == 2 {
            Name::new("Tom Sawyer", "Dunnock", "Xerox").write(&mut w);
            w.bool(false).long(0).word(1);
        } else {
            w.bool(false).bool(true).long(0).word(0).word(1);
        }
        let Outcome::ReceiveBulk(f) = s.call_transport(version, 1, &w.done()) else { panic!("version {version} takes the content") };
        assert_eq!(returned((f.0)(Ok(lafite_note("John Smith:Dunnock:Xerox", "a", "b")))), [0, 0], "no invalid names and no message ID");
    }
    assert_eq!(s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().len(), 2);
}

/// ViewPoint 2.0 asks by broadcast for a Mail Service to post to, with a
/// verifier for no server in particular, and SDS 14's `ServerPoll` and
/// `MailPoll` never look at it, so the log must not say that
/// the workstation was refused.
#[test]
fn a_poll_with_a_verifier_for_no_server_is_answered_and_not_told_as_refused() {
    let s = service("poll-claim");
    let told = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let t = told.clone();
    s.dir.counters.refusals.set(Arc::new(move |m: &str| t.lock().unwrap().push(m.to_string())));
    let claim = |w: &mut Writer| {
        w.word(1).words(&[7; 20]).words(&[7; 4]);
    };
    let slot = |w: &mut Writer| {
        Name::new("John Smith", "Dunnock", "Xerox").write(w);
    };
    let args = |name_first: bool, named: bool| {
        let mut w = Writer::default();
        if named && name_first {
            slot(&mut w);
        }
        claim(&mut w);
        if named && !name_first {
            slot(&mut w);
        }
        w.done()
    };
    returned(s.call_transport(4, 0, &args(false, false)));
    returned(s.call_transport(4, 7, &args(false, true)));
    returned(s.call_transport(5, 7, &args(true, true)));
    returned(s.call_inbasket(1, 7, &args(false, true)));
    returned(s.call_inbasket(2, 7, &args(true, true)));
    assert_eq!(*told.lock().unwrap(), Vec::<String>::new());
}

/// `MailTransportServerInternalImpl` procedure 3, `IsLegal`: the message
/// retrieved stays only for disposition 2, and each is disposed of before
/// the next is asked for.
#[test]
fn a_message_retrieved_with_mailtransport_4_leaves_unless_it_is_to_be_kept() {
    let s = service("retrieval4");
    for subject in ["One", "Two"] {
        returned(post4(&s, &["John Smith"], true, &lafite_note("John Smith:Dunnock:Xerox", subject, "Paint it.")));
    }
    let left = || s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().iter().map(|d| d.index).collect::<Vec<_>>();
    let mut w = Writer::default();
    agent(&mut w, "John Smith", "secret");
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
    let session = returned(s.call_transport(4, 2, &w.done()));
    let call = |procedure: u16, word: Option<u16>| {
        let mut w = Writer::default();
        w.bytes(&session);
        word.into_iter().for_each(|x| {
            w.word(x);
        });
        s.call_transport(4, procedure, &w.done())
    };
    let wrong = abort(transport::SESSION, &[1]);
    assert_eq!((call(4, Some(1)), call(3, Some(0))), (abort(transport::SESSION, &[1]), abort(transport::SESSION, &[1])), "nothing is retrieved yet");
    let first = returned(call(5, None));
    assert_eq!(call(5, None), wrong, "the first is not disposed of");
    assert!(matches!(call(4, Some(1)), Outcome::ReturnWithBulk { .. }));
    assert_eq!(call(4, Some(1)), wrong, "its content is given once");
    returned(call(3, Some(2)));
    assert_eq!(returned(call(5, None)), first, "kept: the same one again");
    returned(call(3, Some(0)));
    assert_ne!(returned(call(5, None)), first);
    assert_eq!(left(), [2], "taken: it left");
    returned(call(3, Some(1)));
    returned(call(6, None));
    assert!(left().is_empty());
    assert_eq!(call(5, None), abort(transport::SESSION, &[0]));
}

/// `InbasketOldServerImpl`: `CheckOut` at Logon, `MakeMap`, `UpdateMap` and
/// `OperateOnRange`.
#[test]
fn an_inbasket_1_session_counts_positions_from_its_own_logon() {
    let s = service("positions");
    let post = |subject: &str| {
        returned(post4(&s, &["John Smith"], true, &lafite_note("John Smith:Dunnock:Xerox", subject, "x")));
    };
    let words = |v: &[u16]| v.iter().fold(Writer::default(), |mut w, x| { w.word(*x); w }).done();
    let bad = |i: u16| abort(inbasket1::INVALID_INDEX, &[i]);
    ["One", "Two", "Three"].into_iter().for_each(post);
    let ib = logon1(&s);
    let mut again = Writer::default();
    agent(&mut again, "John Smith", "secret");
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut again);
    again.word(0).word(0).word(0).word(0).bool(true);
    assert_eq!(s.call_inbasket(1, 5, &again.done()), abort(inbasket1::ACCESS, &[2]), "InbasketInUse");

    for (range, wrong) in [([0, 1], 0), ([4, 4], 4), ([1, 4], 4)] {
        assert_eq!(call1(&s, 1, &ib, &words(&range)), bad(wrong));
    }
    returned(call1(&s, 1, &ib, &words(&[1, 1])));
    assert_eq!(call1(&s, 2, &ib, &words(&[1, 0, 0, 0, 0, 1])), bad(1), "one message, already deleted");
    returned(call1(&s, 1, &ib, &words(&[1, 1])));
    assert_eq!(returned(call1(&s, 3, &ib, &words(&[0]))), [0, 2], "the others keep their positions");

    post("Four");
    assert_eq!(call1(&s, 1, &ib, &words(&[4, 4])), bad(4), "not seen before MailCheck");
    assert_eq!(returned(call1(&s, 6, &ib, &[]))[..2], [0, 4]);
    returned(call1(&s, 0, &ib, &words(&[4, 4, 1])));
    returned(call1(&s, 0, &ib, &words(&[4, 4, 0])));
    assert_eq!(returned(call1(&s, 3, &ib, &words(&[1]))), [0, 4], "a known message is not new again");

    returned(call1(&s, 4, &ib, &[]));
    let ib = logon1(&s);
    assert_eq!(returned(call1(&s, 3, &ib, &words(&[1]))), [0, 3], "the next session counts from 1 again");
}

#[test]
fn an_inbasket_1_list_has_an_empty_item_for_an_attribute_the_message_lacks() {
    let s = service("empties");
    returned(post4(&s, &["John Smith"], true, &lafite_note("John Smith:Dunnock:Xerox", "a", "b")));
    let ib = logon1(&s);
    let mut w = Writer::default();
    w.word(1).word(0).bool(false).bool(false).word(1).long(4999).word(1);
    let Outcome::ReturnWithBulk { bulk, .. } = call1(&s, 2, &ib, &w.done()) else { panic!("List sends a stream") };
    let mut expected = Writer::default();
    expected.word(0).word(1).word(1).word(0).word(0).word(1).long(4999).word(0).word(1).word(0);
    assert_eq!(bulk, expected.done());
}

/// `OldEnvelopeAndContentsToNew`: contents of another type than the
/// standard message's are one part of type -1, not a heading.
#[test]
fn an_old_message_of_another_contents_type_is_one_part_of_no_known_type() {
    let s = service("whole");
    returned(post4_of_type(&s, &["John Smith"], true, 2, &[1, 2, 3, 4]));
    let d = s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().pop().unwrap();
    assert_eq!((d.message.contents_type, d.message.parts), (2, vec![(u32::MAX, 4)]));
}

#[test]
fn an_inbasket_1_retrieve_may_ask_for_any_contents_type() {
    let s = service("any");
    returned(post4(&s, &["John Smith"], true, &lafite_note("John Smith:Dunnock:Xerox", "a", "b")));
    let ib = logon1(&s);
    let mut w = Writer::default();
    w.word(1).long(u32::MAX).word(1);
    assert!(matches!(call1(&s, 8, &ib, &w.done()), Outcome::ReturnWithBulk { .. }));
}

#[test]
fn an_inbasket_1_mailpoll_tells_no_message_when_none_is_new() {
    let s = service("poll1");
    returned(post4(&s, &["John Smith"], true, &lafite_note("John Smith:Dunnock:Xerox", "a", "b")));
    let poll = || {
        let mut w = Writer::default();
        agent(&mut w, "John Smith", "secret");
        Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
        returned(s.call_inbasket(1, 7, &w.done()))
    };
    assert_eq!(poll(), [0, 1, 0, 0, 0, 1, 0, 1]);
    s.store.set_status("John Smith:Dunnock:Xerox", 1, None, true).unwrap();
    assert_eq!(poll(), [0, 0, 0, 0, 0, 1, 0, 1]);
}

/// `DeleteIt`: a message that an old client was given without all its parts
/// must not be lost by its Delete.
#[test]
fn a_message_an_old_client_could_not_read_whole_stays_for_newer_ones_when_it_deletes_it() {
    const MAILBOX: &str = "John Smith:Dunnock:Xerox";
    let s = service("partial");
    let heading = Writer::default().word(0).done();
    let john = Recipient { name: Name::new("John Smith", "Dunnock", "Xerox"), id: 0, report: Report::NonDelivery };
    let tom = Name::new("Tom Sawyer", "Dunnock", "Xerox");
    let post = |parts: &[(u32, crate::mail::Body)]| {
        s.router().post(Mail { originator: Some(&tom), return_to: Some(&tom), contents_type: crate::mail::heading::STANDARD_MESSAGE, optional: &[0, 0], parts }, std::slice::from_ref(&john)).unwrap();
    };
    post(&[(0, heading.clone().into()), (9999, vec![1, 2].into())]);
    post(&[(0, heading.clone().into()), (9999, vec![1, 2].into())]);
    let ib = logon1(&s);
    // The first is retrieved, the second not.
    assert!(matches!(call1(&s, 8, &ib, &Writer::default().word(1).long(0).word(1).done()), Outcome::ReturnWithBulk { .. }));
    returned(call1(&s, 1, &ib, &Writer::default().word(1).word(2).done()));
    assert_eq!(returned(call1(&s, 3, &ib, &[0, 1])), [0, 0], "neither is left in the session");
    let left = s.store.deliveries(MAILBOX).unwrap();
    assert_eq!(left.iter().map(|d| (d.index, d.user_status, d.known)).collect::<Vec<_>>(), [(1, 0x8000, true)]);
    returned(call1(&s, 4, &ib, &[]));
    let ib = logon1(&s);
    assert_eq!(returned(call1(&s, 6, &ib, &[]))[..2], [0, 0], "old clients see it no more");
}

#[test]
fn an_inbasket_1_change_or_delete_whose_range_ends_before_it_starts_is_refused() {
    let s = service("backwards");
    returned(post4(&s, &["John Smith"], true, &lafite_note("John Smith:Dunnock:Xerox", "a", "b")));
    let ib = logon1(&s);
    assert!(matches!(call1(&s, 1, &ib, &[0, 1, 0, 0]), Outcome::Abort { error: 4, args } if args == [0, 0]));
    assert!(matches!(call1(&s, 0, &ib, &[0, 1, 0, 0, 0, 1]), Outcome::Abort { error: 4, args } if args == [0, 0]));
    assert_eq!(s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().len(), 1);
}

#[test]
fn an_inbasket_1_list_has_empty_items_for_contents_that_are_not_a_standard_message() {
    let s = service("other-contents");
    let john = Recipient { name: Name::new("John Smith", "Dunnock", "Xerox"), id: 0, report: Report::NonDelivery };
    s.router().post(Mail { originator: None, return_to: None, contents_type: 77, optional: &[0, 0], parts: &[(0, vec![1, 2].into())] }, &[john]).unwrap();
    let ib = logon1(&s);
    let mut w = Writer::default();
    w.word(1).word(0).bool(false).bool(false).word(1).long(9).word(1);
    let Outcome::ReturnWithBulk { bulk, .. } = call1(&s, 2, &ib, &w.done()) else { panic!("List sends a stream") };
    assert_eq!(bulk, Writer::default().word(0).word(1).word(1).word(0).word(0).word(1).long(9).word(0).word(1).word(0).done());
}

#[test]
fn an_inbasket_1_mailpoll_does_not_ask_who_asks() {
    let s = service("poll1-anyone");
    let mut w = Writer::default();
    agent(&mut w, "Tom Sawyer", "not it");
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
    assert_eq!(returned(s.call_inbasket(1, 7, &w.done())), [0, 0, 0, 0, 0, 1, 0, 1]);
}

#[test]
fn an_inbasket_1_list_for_too_many_attributes_is_refused() {
    let s = service("too-many");
    let ib = logon1(&s);
    let ask = |n: u16| {
        let mut w = Writer::default();
        w.word(1).word(0).bool(false).bool(false).word(n);
        for _ in 0..n {
            w.long(9);
        }
        w.word(0);
        call1(&s, 2, &ib, &w.done())
    };
    assert!(matches!(ask(500), Outcome::Abort { error: 4, .. }), "an empty mailbox has no message 1");
    assert_eq!(ask(501), Outcome::Reject(Reject::InvalidArguments));
}

/// `FillInCommonEnvelopeFields`, `ConvertToXName`.
#[test]
fn an_old_client_is_told_a_gateways_sender_by_a_clearinghouse_name() {
    let mut sender = Writer::default();
    crate::mail::rname::tests::write_gateway(&mut sender);
    let sender = sender.done();
    let postmark = [sender.clone(), vec![0, 0, 0, 7]].concat();
    let mut name = Writer::default();
    Name::new("Lee", "Acme%R:D", "US%ATT").write(&mut name);
    let name = name.done();
    let items = old_items(&[(0, postmark), (5, sender)], 0);
    assert_eq!(items, [(0, [name.clone(), vec![0, 0, 0, 7]].concat()), (2, vec![0; 4]), (4, name)]);
}

/// ViewPoint 2.0 asks for message 1 first and crashes when there is none.
#[test]
fn an_inbasket_1_session_numbers_the_messages_from_1_whatever_was_deleted_before() {
    let s = service("numbers");
    let note = |t: &str| lafite_note("John Smith:Dunnock:Xerox", t, "b");
    for t in ["first", "second", "third"] {
        returned(post4(&s, &["John Smith"], true, &note(t)));
    }
    s.store.delete("John Smith:Dunnock:Xerox", 1, 1).unwrap();
    let ib = logon1(&s);
    let last = |s: &Arc<Service>| returned(call1(s, 6, &ib, &[]))[..2].to_vec();
    let subject = |i: u8| match call1(&s, 8, &ib, &[0, i, 0xff, 0xff, 0xff, 0xff, 0, 1]) {
        Outcome::ReturnWithBulk { bulk, .. } => {
            let tree = crate::mail::old::read_file(&bulk).unwrap();
            tree.attributes.iter().find(|a| a.0 == 9).map(|a| Reader::new(&a.1).string().unwrap())
        }
        Outcome::Abort { error: 4, args } if args == [0, i] => None,
        o => panic!("{o:?}"),
    };
    assert_eq!(last(&s), [0, 2]);
    assert_eq!((subject(1).as_deref(), subject(2).as_deref(), subject(3)), (Some("second"), Some("third"), None));
    // A message deleted in the session leaves its number empty, and mail
    // that comes meanwhile takes the next one at the next MailCheck.
    returned(call1(&s, 1, &ib, &[0, 1, 0, 1]));
    returned(post4(&s, &["John Smith"], true, &note("fourth")));
    assert_eq!(subject(3), None);
    assert_eq!(last(&s), [0, 3]);
    assert_eq!((subject(1), subject(2).as_deref(), subject(3).as_deref()), (None, Some("third"), Some("fourth")));
    assert_eq!(returned(call1(&s, 3, &ib, &[0, 0])), [0, 2], "Locate NEW passes over the deleted one");
}
