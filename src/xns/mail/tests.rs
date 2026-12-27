use super::*;
use crate::xns::clearinghouse::tests::{agent, directory_with};
use crate::xns::courier::{end_bulk, give_bulk};
use crate::xns::Offered;

/// What a ForwardMessage call from another Mail Service says.
pub(super) fn arrival() -> interserver::Arrival {
    interserver::Arrival { from: Name::new("Elsewhere", "Dunnock", "Xerox"), id: vec![0, 8, 0, 1, 0, 2, 0, 3, 0, 4], priority: crate::mail::routing::Priority::Urgent, report_all_bad: false }
}

/// Log a Mail Service's lines, from now on.
#[derive(Clone, Default)]
pub(super) struct Lines(Arc<std::sync::Mutex<(bool, Vec<String>)>>);

impl crate::mail::log::Sink for Lines {
    fn logging(&self) -> bool {
        self.0.lock().unwrap().0
    }
    fn set_logging(&self, on: bool) {
        self.0.lock().unwrap().0 = on;
    }
    fn write(&self, line: &str) {
        self.0.lock().unwrap().1.push(line.into());
    }
}

impl Lines {
    pub fn of(s: &Service) -> Lines {
        let l = Lines::default();
        s.store.log.attach(l.clone());
        s.store.log.set_logging(true);
        l
    }

    /// The lines since last asked.
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap().1)
    }
}

pub(super) fn service(tag: &str) -> Arc<Service> {
    let d = std::env::temp_dir().join(format!("drongo-xmail-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let store = Arc::new(Store::open(&d).unwrap());
    let dir = directory_with(&[("Tom Sawyer", "fence"), ("John Smith", "secret")], Offered::default());
    for u in ["Tom Sawyer:Dunnock:Xerox", "John Smith:Dunnock:Xerox"] {
        store.add_mailbox(u).unwrap();
    }
    Arc::new(Service::new(store, dir))
}

pub(super) fn returned(o: Outcome) -> Vec<u8> {
    match o {
        Outcome::Return(b) => b,
        o => panic!("expected a return, got {o:?}"),
    }
}

fn wants(name: &Name, id: u16, report: Report) -> Recipient {
    Recipient { name: name.clone(), id, report }
}

/// BeginPost to `to` (with recipient IDs 1, 2, ...), as Tom.
fn begin_post(s: &Arc<Service>, to: &[&str], post_anyway: bool) -> Outcome {
    let mut w = Writer::default();
    w.word(to.len() as u16);
    for (i, n) in to.iter().enumerate() {
        w.word(0);
        Name::new(n, "Dunnock", "Xerox").write(&mut w);
        w.word(i as u16 + 1).word(0);
    }
    w.long(4).long(5).word(1).long(1);
    w.bool(post_anyway).bool(true).word(0);
    agent(&mut w, "Tom Sawyer", "fence");
    s.call_transport(5, 1, &w.done())
}

/// PostOneBodyPart.
pub(super) fn post_part(s: &Arc<Service>, sess: &[u8], kind: u32, data: &[u8]) -> Outcome {
    let mut w = Writer::default();
    w.bytes(sess).long(kind).word(1);
    match s.call_transport(5, 8, &w.done()) {
        o @ Outcome::ReceiveSpool(_) => give_bulk(o, data),
        o => o,
    }
}

pub(super) fn end_post(s: &Arc<Service>, sess: &[u8], abort: bool) -> Outcome {
    let mut w = Writer::default();
    w.bytes(sess).bool(abort);
    s.call_transport(5, 9, &w.done())
}

/// Tom posts "Hello" to `to`.
fn post_hello(s: &Arc<Service>, to: &[&str]) {
    let sess = session_of(&returned(begin_post(s, to, false)));
    returned(post_part(s, &sess, 1, b"Hello"));
    returned(end_post(s, &sess, false));
}

pub(super) fn session_of(b: &[u8]) -> Vec<u8> {
    let mut w = Writer::default();
    w.bytes(&b[..4]).word(0);
    w.done()
}

#[test]
fn a_posted_message_reaches_the_inbasket_with_its_envelope_and_body() {
    let s = service("post");
    let b = returned(begin_post(&s, &["John Smith"], false));
    let sess = session_of(&b);
    let mut w = Writer::default();
    w.bytes(&sess).long(1).word(1);
    let taking = s.call_transport(5, 8, &w.done());
    returned(give_bulk(taking, b"Hello"));
    let mut w = Writer::default();
    w.bytes(&sess).bool(false);
    let id = returned(s.call_transport(5, 9, &w.done()));
    assert_eq!(&id[..2], &[0x4d, 0x53]);

    // Inbasket: Logon as John, one new message.
    let mut w = Writer::default();
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
    agent(&mut w, "John Smith", "secret");
    let logon = returned(s.call_inbasket(2, 5, &w.done()));
    assert_eq!(&logon[8..12], &[0, 1, 0, 1], "state: one new, one in all");
    let ib = session_of(&logon);
    let mut w = Writer::default();
    w.long(0).word(1).bytes(&ib);
    let env = returned(s.call_inbasket(2, 2, &w.done()));
    // The envelope names Tom as originator somewhere in it.
    assert!(env.windows(10).any(|x| x == b"Tom Sawyer"));
    let mut w = Writer::default();
    w.long(1).word(1).word(0).word(1).bytes(&ib);
    let Outcome::ReturnWithFile { source, .. } = s.call_inbasket(2, 8, &w.done()) else { panic!("body parts") };
    assert_eq!(source.whole(), b"Hello");
    // Reading it leaves it new; ChangeMessageStatus makes it known.
    let check = || returned(s.call_inbasket(2, 6, &Writer::default().bytes(&ib).done()));
    assert_eq!(check(), vec![0, 1, 0, 1]);
    returned(s.call_inbasket(2, 0, &Writer::default().long(1).long(1).bool(false).word(0).bytes(&ib).done()));
    assert_eq!(check(), vec![0, 0, 0, 1]);
    // After Logoff the session is gone: MailCheck is a session error.
    let mut w = Writer::default();
    w.bytes(&ib);
    returned(s.call_inbasket(2, 4, &w.done()));
    let mut w = Writer::default();
    w.bytes(&ib);
    assert!(matches!(s.call_inbasket(2, 6, &w.done()), Outcome::Abort { .. }));
}

/// GetSize is procedure 9 to SDS 14's server and GlobalView's client
/// (InbasketServerImpl.Dispatch, InbasketImpl.GetSize), 10 in Inbasket2.cr:
/// both answer the mailbox's size.
#[test]
fn get_size_answers_as_procedure_9_and_10() {
    let s = service("getsize");
    post_hello(&s, &["John Smith"]);
    for procedure in [9, 10] {
        let mut w = Writer::default();
        Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
        agent(&mut w, "John Smith", "secret");
        assert_eq!(returned(s.call_inbasket(2, procedure, &w.done())), vec![0, 0, 0, 5], "procedure {procedure}");
    }
}

#[test]
fn an_inbasket_poll_or_size_does_not_ask_who_asks_and_the_size_needs_the_mailbox_free() {
    let s = service("inbasket-poll");
    post_hello(&s, &["John Smith"]);
    let ask = |inbox: &str, procedure: u16, who: &str, password: &str| {
        let mut w = Writer::default();
        Name::new(inbox, "Dunnock", "Xerox").write(&mut w);
        agent(&mut w, who, password);
        s.call_inbasket(2, procedure, &w.done())
    };
    assert_eq!(returned(ask("John Smith", 7, "Tom Sawyer", "not it")), [0, 1, 0, 1]);
    assert_eq!(returned(ask("John Smith", 9, "Tom Sawyer", "not it")), [0, 0, 0, 5]);
    assert_eq!(ask("Nobody", 7, "Tom Sawyer", "fence"), Outcome::Abort { error: inbasket::ACCESS, args: vec![0, 2] });
    returned(ask("John Smith", 5, "John Smith", "secret"));
    assert_eq!(returned(ask("John Smith", 7, "John Smith", "secret")), [0, 1, 0, 1], "a poll does not mind the session");
    assert!(matches!(ask("John Smith", 9, "John Smith", "secret"), Outcome::Abort { error: inbasket::IN_USE, .. }));
}

/// Show Delays: a message is read when it stops being new
/// (`InbasketServerImpl.ChangeMessageStatus`, `Delete`), not when its
/// contents are fetched.
#[test]
fn a_message_counts_as_read_once_when_it_becomes_known_or_is_deleted_new() {
    const MAILBOX: &str = "John Smith:Dunnock:Xerox";
    let s = service("read-counts");
    post_hello(&s, &["John Smith"]);
    post_hello(&s, &["John Smith"]);
    let counts = || s.store.stats.snapshot().delays.map(|f| f.iter().sum::<u64>());
    let first = s.store.deliveries(MAILBOX).unwrap().remove(0);
    s.store.content(&first.message, &[]).unwrap();
    assert_eq!(counts(), [2, 0, 0], "delivered, read, deleted");
    s.store.set_status(MAILBOX, 1, None, true).unwrap();
    s.store.set_status(MAILBOX, 1, Some(5), true).unwrap();
    assert_eq!(counts(), [2, 1, 0]);
    s.store.delete(MAILBOX, 1, 2).unwrap();
    assert_eq!(counts(), [2, 2, 2]);
}

/// GlobalView's New Mail: Logon, RetrieveEnvelopes for the next message,
/// RetrieveBodyParts, ChangeBodyPartsStatus deleting every body part, then
/// RetrieveEnvelopes again until an empty envelope says there is no more.
/// The message must leave the mailbox, or every New Mail fetches it again.
#[test]
fn retrieved_mail_leaves_the_mailbox_when_its_body_parts_are_deleted_and_the_end_is_an_empty_envelope() {
    let s = service("retrieve");
    post_hello(&s, &["John Smith"]);

    let mut w = Writer::default();
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
    agent(&mut w, "John Smith", "secret");
    let ib = session_of(&returned(s.call_inbasket(2, 5, &w.done())));
    let mut w = Writer::default();
    w.long(0).word(1).bytes(&ib);
    let env = returned(s.call_inbasket(2, 2, &w.done()));
    let index = u32::from_be_bytes(env[env.len() - 4..].try_into().unwrap());
    assert_eq!(index, 1);

    // A body part past the last is invalidBodyPartIndex; keeping the one
    // part keeps the message.
    let mut w = Writer::default();
    w.long(index).word(1).word(1).bool(false).bytes(&ib);
    assert!(matches!(s.call_inbasket(2, 3, &w.done()), Outcome::Abort { error: inbasket::INDEX, ref args } if args == &[0, 1]));
    let mut w = Writer::default();
    w.long(index).word(1).word(0).bool(true).bytes(&ib);
    assert_eq!(returned(s.call_inbasket(2, 3, &w.done())), vec![0, 0], "kept: not deleted");
    assert_eq!(s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().len(), 1);

    let mut w = Writer::default();
    w.long(index).word(1).word(0).bool(false).bytes(&ib);
    assert_eq!(returned(s.call_inbasket(2, 3, &w.done())), vec![0, 1], "every body part deleted: the message is deleted");

    let mut w = Writer::default();
    w.long(index).word(1).bytes(&ib);
    assert_eq!(returned(s.call_inbasket(2, 2, &w.done())), vec![0; 12], "no next message: an empty envelope and index 0, not IndexError");

    // The deletion is the session's until Logoff: the mailbox still holds
    // the message (and no other session may open it meanwhile).
    assert_eq!(s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().len(), 1, "not yet permanent");
    let mut w = Writer::default();
    w.bytes(&ib);
    returned(s.call_inbasket(2, 4, &w.done()));
    assert!(s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().is_empty(), "Logoff makes it permanent");
}

/// SDS's ChangeBodyPartsStatus counts the parts deleted by earlier
/// changes, in this session or another, and RetrieveEnvelopes tells them.
#[test]
fn a_body_part_deleted_while_another_is_kept_is_remembered_and_counts_at_the_next_change() {
    let s = service("parts-remembered");
    let me = "John Smith:Dunnock:Xerox";
    s.store.post(me, 4, &[], &[(0, b"Heading".to_vec().into()), (2, b"Body".to_vec().into())], &[me.into()]).unwrap();
    let logon = || {
        let mut w = Writer::default();
        Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
        agent(&mut w, "John Smith", "secret");
        session_of(&returned(s.call_inbasket(2, 5, &w.done())))
    };
    let change = |ib: &[u8], part: u16, keep: bool| {
        let mut w = Writer::default();
        w.long(1).word(1).word(part).bool(keep).bytes(ib);
        returned(s.call_inbasket(2, 3, &w.done()))
    };
    // [userDefinedStatus, known, bodyPartsStatus, next]
    let status = |ib: &[u8]| {
        let mut w = Writer::default();
        w.long(0).word(1).bytes(ib);
        let env = returned(s.call_inbasket(2, 2, &w.done()));
        env[env.len() - 14..].to_vec()
    };
    let ib = logon();
    assert_eq!(status(&ib), vec![0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 1]);
    assert_eq!(change(&ib, 1, false), vec![0, 0], "the heading is kept");
    let mut w = Writer::default();
    w.bytes(&ib);
    returned(s.call_inbasket(2, 4, &w.done()));

    let ib = logon();
    assert_eq!(change(&ib, 1, true), vec![0, 0], "keep does not bring the part back");
    assert_eq!(status(&ib), vec![0, 0, 0, 1, 0, 2, 0, 0, 0, 1, 0, 0, 0, 1], "known, and the second part deleted");
    assert_eq!(change(&ib, 0, false), vec![0, 1], "the last part left: the message is deleted");
    let mut w = Writer::default();
    w.bytes(&ib);
    returned(s.call_inbasket(2, 4, &w.done()));
    assert!(s.store.deliveries(me).unwrap().is_empty());
}

/// Delete takes effect at Logoff; until then the session no longer sees
/// the messages.
#[test]
fn deleted_messages_leave_the_mailbox_at_logoff() {
    let s = service("permanent");
    for _ in 0..2 {
        post_hello(&s, &["John Smith"]);
    }
    let mut w = Writer::default();
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
    agent(&mut w, "John Smith", "secret");
    let ib = session_of(&returned(s.call_inbasket(2, 5, &w.done())));
    let mut w = Writer::default();
    w.long(1).long(1).bytes(&ib);
    returned(s.call_inbasket(2, 1, &w.done()));
    let mut w = Writer::default();
    w.bytes(&ib);
    assert_eq!(returned(s.call_inbasket(2, 6, &w.done())), vec![0, 1, 0, 1], "the session sees one message left");
    assert_eq!(s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().len(), 2, "the mailbox still holds both");
    let mut w = Writer::default();
    w.bytes(&ib);
    returned(s.call_inbasket(2, 4, &w.done()));
    let left: Vec<u32> = s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().iter().map(|d| d.index).collect();
    assert_eq!(left, vec![2]);
}

/// No released protocol has a MakePermanent: 9 is GetSize in every server
/// read, so a session given to it deletes nothing.
#[test]
fn procedure_9_with_a_session_is_refused_and_makes_no_deletion_permanent() {
    let s = service("no-make-permanent");
    post_hello(&s, &["John Smith"]);
    let ib = session_of(&returned(logon(&s, "John Smith", "secret")));
    let mut w = Writer::default();
    w.long(1).long(1).bytes(&ib);
    returned(s.call_inbasket(2, 1, &w.done()));
    assert_eq!(s.call_inbasket(2, 9, &ib), Outcome::Reject(Reject::InvalidArguments));
    assert_eq!(s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().len(), 1, "still there until Logoff");
    returned(s.call_inbasket(2, 4, &ib));
    assert!(s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().is_empty());
}

#[test]
fn an_unknown_recipient_is_refused_unless_the_poster_posts_anyway() {
    let s = service("invalid");
    match begin_post(&s, &["John Smith", "Nobody"], false) {
        // InvalidRecipients [[id 2, noSuchRecipient]].
        Outcome::Abort { error: 3, args } => assert_eq!(args, vec![0, 1, 0, 2, 0, 0]),
        o => panic!("{o:?}"),
    }
    let b = returned(begin_post(&s, &["John Smith", "Nobody"], true));
    assert_eq!(&b[8..], &[0, 1, 0, 2, 0, 0]);
}

#[test]
fn a_user_may_not_open_another_users_inbasket() {
    let s = service("access");
    let mut w = Writer::default();
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
    agent(&mut w, "Tom Sawyer", "fence");
    assert!(matches!(s.call_inbasket(2, 5, &w.done()), Outcome::Abort { error: 0, .. }));
}

#[test]
fn mail_calls_with_random_arguments_never_panic() {
    let s = service("random");
    let mut seed = 99u32;
    for _ in 0..400 {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let args: Vec<u8> = (0..(seed >> 8) % 48).map(|i| (seed >> (i % 24)) as u8).collect();
        for p in 0..11 {
            let _ = s.call_transport(5, p, &args);
            let _ = s.call_inbasket(2, p, &args);
        }
    }
}

#[test]
fn a_recipient_in_a_foreign_domain_is_accepted_and_put_on_the_gateway_queue() {
    let s = service("foreign");
    s.store.add_foreign_gateway("far:1", &[crate::mail::gateway::Interval { start: 0, stop: 1440 }]).unwrap().unwrap();
    s.store.add_foreign_domain("Far:Xerox", "far:1").unwrap().unwrap();
    let mut w = Writer::default();
    w.word(1).word(0);
    Name::new("Jim", "Far", "Xerox").write(&mut w);
    w.word(1).word(0);
    w.long(4).long(5).word(1).long(1);
    w.bool(false).bool(true).word(0);
    agent(&mut w, "Tom Sawyer", "fence");
    let b = returned(s.call_transport(5, 1, &w.done()));
    assert_eq!(&b[8..], &[0, 0], "no invalid recipients");
    returned(post_part(&s, &session_of(&b), 1, b"Hello"));
    returned(end_post(&s, &session_of(&b), false));
    assert_eq!(s.store.gateway_queue_length(), 1);
}

#[test]
fn members_of_a_group_may_open_its_mailbox_and_others_may_not() {
    let s = service("group");
    let group = Name::new("Fence Crew", "Dunnock", "Xerox");
    s.dir.db.create_object(&group).unwrap();
    s.dir.db.add_group(&group, crate::chs::property::MEMBERS, &[Name::new("John Smith", "Dunnock", "Xerox")]).unwrap();
    s.store.add_mailbox("Fence Crew:Dunnock:Xerox").unwrap();
    let logon = |user: &str, password: &str| {
        let mut w = Writer::default();
        group.write(&mut w);
        agent(&mut w, user, password);
        s.call_inbasket(2, 5, &w.done())
    };
    assert!(matches!(logon("John Smith", "secret"), Outcome::Return(_)), "a member opens it");
    assert!(matches!(logon("Tom Sawyer", "fence"), Outcome::Abort { error: 0, .. }), "a non-member may not");
}

#[test]
fn mail_poll_says_whether_a_slot_has_mail_without_asking_who_asks() {
    let s = service("poll");
    returned(begin_post(&s, &["John Smith"], false));
    let ask = |procedure: u16| {
        let mut w = Writer::default();
        Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
        agent(&mut w, "Tom Sawyer", "fence");
        s.call_transport(5, procedure, &w.done())
    };
    assert_eq!(returned(ask(7)), [0, 0], "nothing posted yet: BeginPost alone delivers nothing");
    assert!(matches!(ask(2), Outcome::Abort { error: 0, .. }), "BeginRetrieval still needs the owner");
    let wrong = |version: u16, procedure: u16| {
        let slot = { let mut w = Writer::default(); Name::new("John Smith", "Dunnock", "Xerox").write(&mut w); w.done() };
        let mut who = Writer::default();
        agent(&mut who, "Tom Sawyer", "not it");
        let who = who.done();
        s.call_transport(version, procedure, &if version < 5 { [who, slot] } else { [slot, who] }.concat())
    };
    assert_eq!(returned(wrong(5, 7)), [0, 0], "a wrong password is not looked at");
    assert_eq!(returned(wrong(4, 7)), [0, 0, 0, 1], "nor in version 4");
    for version in 1..=5 {
        aborts(wrong(version, 2), transport::AUTHENTICATION, 1);
    }
}

fn interserver_name(w: &mut Writer, n: &Name) {
    n.write(w);
}

/// Program 126 (SDS 14 `MSInterserverImpl`): QueryUp answers TRUE for
/// this server's name and FALSE for another's, in version 3 [server,
/// asker, BOOLEAN] and version 2 [server]; SendCacheFlush returns; a
/// procedure past the version's last is noSuchProcedure
/// (`ValidProcedureNumber`: 0-3 in version 3, 0-2 in version 2).
#[test]
fn interserver_query_up_answers_for_this_mail_service_only() {
    let s = service("isq");
    let me = s.dir.server.clone();
    let other = Name::new("Elsewhere", "Dunnock", "Xerox");
    for (n, want) in [(&me, 1), (&other, 0)] {
        let mut w = Writer::default();
        interserver_name(&mut w, n);
        interserver_name(&mut w, &other);
        w.bool(false);
        assert_eq!(returned(s.call_interserver(3, 0, &w.done())), [0, want]);
        let mut w = Writer::default();
        interserver_name(&mut w, n);
        assert_eq!(returned(s.call_interserver(2, 0, &w.done())), [0, want]);
    }
    let mut w = Writer::default();
    interserver_name(&mut w, &other);
    let flush = w.done();
    assert_eq!(returned(s.call_interserver(3, 1, &flush)), [0, 0]);
    assert_eq!(returned(s.call_interserver(2, 1, &flush)), Vec::<u8>::new());
    assert_eq!(s.call_interserver(3, 4, &flush), Outcome::Reject(Reject::NoSuchProcedure));
    assert_eq!(s.call_interserver(2, 3, &flush), Outcome::Reject(Reject::NoSuchProcedure));
    assert_eq!(s.call_interserver(4, 0, &flush), Outcome::Reject(Reject::NoSuchVersion { low: 1, high: 3 }));
    // ForwardMessage to another server's name: 10 (`DoForwardMessage`).
    assert_eq!(returned(s.call_interserver(3, 2, &forward_args(&other, 10))), [0, 10]);
    let me = s.dir.server.clone();
    assert_eq!(returned(s.call_interserver(3, 2, &forward_args(&me, crate::mail::MAX_MESSAGE as u32 + 1))), [0, 23], "a length hint past the limit");
}

/// RemoteCreateMailbox is procedure 3 (the client `RemoteCreateMailbox`
/// calls 3, `DescribeArguments` 3 is [Name, NetworkAddress, AuthPair]).
/// `DoRemoteCreateMailbox` answers what `Mailbox.RemoteCreateMailbox`
/// (Mailbox item 14) does: an individual whose first or second mailbox
/// server is this one gets the mailbox (0); bad credentials, or mailboxes
/// only on other servers (a third one here is not looked at), are 1; a
/// group or an unknown name is 2.
#[test]
fn interserver_remote_create_mailbox_makes_the_mailbox_the_clearinghouse_names() {
    let s = service("isc");
    let me = s.dir.server.clone();
    let other = Name::new("Elsewhere", "Dunnock", "Xerox");
    let third = Name::new("Third", "Dunnock", "Xerox");
    let tom = Name::new("Tom Sawyer", "Dunnock", "Xerox");
    let set_mailboxes = |servers: &[&Name]| {
        let mut item = Writer::default();
        item.long(0).word(servers.len() as u16);
        for n in servers {
            n.write(&mut item);
        }
        let item: Vec<u16> = item.done().chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        s.dir.db.set_item(&tom, crate::chs::property::MAILBOXES, &item).unwrap();
    };
    set_mailboxes(&[&other, &me]);
    s.store.delete_mailbox("Tom Sawyer:Dunnock:Xerox").unwrap();
    let call = |who: &Name, pw: &str| {
        let mut w = Writer::default();
        who.write(&mut w);
        w.long(0).word(0).word(0).word(0).word(26);
        agent(&mut w, "John Smith", pw);
        s.call_interserver(3, 3, &w.done())
    };
    assert_eq!(returned(call(&tom, "wrong")), [0, 1], "bad credentials");
    assert!(!s.store.has_mailbox("Tom Sawyer:Dunnock:Xerox"));
    assert_eq!(returned(call(&tom, "secret")), [0, 0]);
    assert!(s.store.has_mailbox("Tom Sawyer:Dunnock:Xerox"));
    assert_eq!(returned(call(&tom, "secret")), [0, 0], "again: the mailbox is there");
    set_mailboxes(&[&other, &third, &me]);
    s.store.delete_mailbox("Tom Sawyer:Dunnock:Xerox").unwrap();
    assert_eq!(returned(call(&tom, "secret")), [0, 1], "this server is only the third");
    assert!(!s.store.has_mailbox("Tom Sawyer:Dunnock:Xerox"));
    let group = Name::new("Fence Crew", "Dunnock", "Xerox");
    s.dir.db.create_object(&group).unwrap();
    s.dir.db.add_group(&group, crate::chs::property::MEMBERS, std::slice::from_ref(&tom)).unwrap();
    assert_eq!(returned(call(&group, "secret")), [0, 2], "a group");
    assert_eq!(returned(call(&Name::new("Nobody", "Dunnock", "Xerox"), "secret")), [0, 2], "an unknown name");
}

/// ForwardMessage version 3's arguments: [server, SLInfo [Name, length
/// hint, Postmark [RName, Time], MessageID (five words), CARDINAL,
/// enumeration, BOOLEAN], AuthPair, immediate source].
fn forward_args(server: &Name, hint: u32) -> Vec<u8> {
    let mut w = Writer::default();
    server.write(&mut w);
    Name::new("Other Mail", "Dunnock", "Xerox").write(&mut w);
    w.long(hint);
    w.word(0);
    Name::new("Other Mail", "Dunnock", "Xerox").write(&mut w);
    w.long(0x9d00_0000);
    for x in [0x4D53, 0, 0, 0, 7] {
        w.word(x);
    }
    w.word(0xffff).word(1).bool(false);
    agent(&mut w, "Tom Sawyer", "fence");
    w.word(1);
    w.done()
}

/// SLInfo's fourth field is a MessageID, five words (`DescribeSLInfo`
/// +0x14 takes MailTransportCourier item 5, `DescribeMessageID`, in a
/// 12-byte slot; a Recipient takes 16): a Mail Service's ForwardMessage
/// whose message ID starts with "MS" is read and answered.
#[test]
fn interserver_forward_message_reads_slinfo_with_a_message_id() {
    let s = service("isid");
    let me = s.dir.server.clone();
    assert!(matches!(s.call_interserver(3, 2, &forward_args(&me, 100)), Outcome::ReceiveSpool(_)));
    let other = Name::new("Elsewhere", "Dunnock", "Xerox");
    assert_eq!(returned(s.call_interserver(3, 2, &forward_args(&other, 100))), [0, 10]);
}

/// ForwardMessage version 2's arguments (`MSInterserverBC.DescribeArguments`
/// 0x22): [AuthPair, sender's server, server, length hint, postmark
/// server, postmark time, MessageID, old encoded list, source].
fn forward2_args(server: &Name, hint: u32, source: bool) -> Vec<u8> {
    forward_old_args("fence", Some((server, hint)), source)
}

/// The same, or without the server and the length hint, which version 1
/// has not got (`MailCourierImpl` entry 17).
fn forward_old_args(password: &str, to: Option<(&Name, u32)>, source: bool) -> Vec<u8> {
    let mut w = Writer::default();
    agent(&mut w, "Tom Sawyer", password);
    Name::new("Other Mail", "Dunnock", "Xerox").write(&mut w);
    if let Some((server, hint)) = to {
        server.write(&mut w);
        w.long(hint);
    }
    Name::new("Other Mail", "Dunnock", "Xerox").write(&mut w);
    w.long(0x9d00_0000);
    for x in [0x4D53, 0, 0, 0, 7] {
        w.word(x);
    }
    // The inbasket envelope `ForwardMsgToOldServer` sends: [1000: [0]].
    w.word(1).long(1000).word(1).word(0);
    if source {
        w.word(1);
    }
    w.done()
}

/// Version 2 ForwardMessage: another server's name is 10, a length hint
/// past the limit 23 (`MSInterserverBCImpl`'s `DoForwardMessage` checks
/// both as version 3 does); arguments that stop short are invalid.
#[test]
fn interserver_version_2_forward_message_answers_a_wrong_server_and_a_long_message() {
    let s = service("isf2");
    let me = s.dir.server.clone();
    let other = Name::new("Elsewhere", "Dunnock", "Xerox");
    assert_eq!(returned(s.call_interserver(2, 2, &forward2_args(&other, 100, true))), [0, 10]);
    assert_eq!(returned(s.call_interserver(2, 2, &forward2_args(&me, crate::mail::MAX_MESSAGE as u32 + 1, true))), [0, 23]);
    assert_eq!(s.call_interserver(2, 2, &forward2_args(&me, 100, false)), Outcome::Reject(Reject::InvalidArguments));
}

/// The ENABLE clauses of `DoForwardMessage`: what went wrong has its own
/// answer, so the sender's log can say it.
#[test]
fn forward_message_says_what_went_wrong() {
    let s = service("iswrong");
    let me = s.dir.server.clone();
    let start = |password: &str| {
        let mut w = Writer::default();
        agent(&mut w, "Tom Sawyer", password);
        w.bytes(&forward2_args(&me, 100, true)[{
            let mut own = Writer::default();
            agent(&mut own, "Tom Sawyer", "fence");
            own.done().len()
        }..]);
        s.call_interserver(2, 2, &w.done())
    };
    let bad = returned(start("wrong"));
    assert!(bad == [0, 11] || bad == [0, 30], "{bad:?}");
    let taking = start("fence");
    assert_eq!(returned(end_bulk(taking, Err(crate::xns::courier::Incomplete::Aborted))), [0, 1], "the sender stopped");
}

/// An Inbasket logon is in the log.
#[test]
fn the_log_says_who_is_retrieving() {
    let s = service("retrieving");
    let lines = Lines::of(&s);
    returned(logon(&s, "John Smith", "secret"));
    assert_eq!(lines.take(), ["John Smith:Dunnock:Xerox is retrieving."]);
}

/// Version 2's stream (`MSInterserverBC.SendData`, `CopyData`): the
/// recipients' names cut into segments, each after its length (a segment
/// may end inside a name), a length of 0, the old envelope and the old
/// standard message, which arrives as MailFormat body parts.
#[test]
fn interserver_version_2_forward_message_delivers_the_counted_names_and_the_old_message() {
    let s = service("isf2d");
    let me = s.dir.server.clone();
    let stream = |cut: usize| {
        let mut names = Writer::default();
        Name::new("John Smith", "Dunnock", "Xerox").write(&mut names);
        Name::new("Tom Sawyer", "Dunnock", "Xerox").write(&mut names);
        let names = names.done();
        let mut w = Writer::default();
        for segment in [&names[..cut], &names[cut..]] {
            w.word(segment.len() as u16).bytes(segment);
        }
        w.word(0);
        let mut from = Writer::default();
        Name::new("Huck Finn", "Dunnock", "Xerox").write(&mut from);
        let from = from.done();
        w.word(2);
        w.long(2).word(2).long(0);
        w.long(4).word((from.len() / 2) as u16).bytes(&from);
        let subject = Writer::default().string("Raft").done();
        let old = crate::mail::old::Tree { attributes: vec![(crate::mail::old::attr::SUBJECT, subject)], ..Default::default() };
        w.bytes(&crate::mail::old::write_file(&old));
        w.done()
    };
    let send = |data: Vec<u8>| {
        let taking = s.call_interserver(2, 2, &forward2_args(&me, 100, true));
        returned(give_bulk(taking, &data))
    };
    assert_eq!(send(stream(9)), [0, 0]);
    for who in ["John Smith", "Tom Sawyer"] {
        let got = s.store.deliveries(&format!("{who}:Dunnock:Xerox")).unwrap();
        assert_eq!(got.len(), 1, "{who}");
        let m = &got[0].message;
        assert_eq!((m.originator.as_str(), m.contents_type), ("Huck Finn:Dunnock:Xerox", 4));
        let heading = s.store.part(m, 0).unwrap();
        assert!(heading.windows(4).any(|w| w == b"Raft"), "the subject is in the new heading");
    }
    assert_eq!(send(vec![0, 200, 1, 2]), [0, 20], "a segment that stops short is damage");

    // Version 1, of Services before 5.0: the same stream; nothing answered
    // when it is taken, an error when not.
    let old = |data: &[u8]| give_bulk(s.call_interserver(1, 2, &forward_old_args("fence", None, true)), data);
    assert_eq!(old(&stream(9)), Outcome::Return(Vec::new()));
    assert_eq!(s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().len(), 2);
    let error = |error, problem| Outcome::Abort { error, args: vec![0, problem] };
    assert_eq!(old(&[0, 200, 1, 2]), error(3, 0));
    assert_eq!(s.call_interserver(1, 2, &forward_old_args("wrong", None, true)), error(3, 0));
    let taking = s.call_interserver(1, 2, &forward_old_args("fence", None, true));
    assert_eq!(end_bulk(taking, Err(crate::xns::courier::Incomplete::Aborted)), error(2, 0), "the sender stopped");
    s.store.policy.set(crate::mail::policy::Op::ServerInput, false, 5);
    assert_eq!(s.call_interserver(1, 2, &forward_old_args("fence", None, true)), error(1, 2), "closed");
    assert_eq!(returned(s.call_interserver(1, 0, &[])), [0, 0], "and not up for another");
    s.store.policy.set(crate::mail::policy::Op::ServerInput, true, 5);
    assert_eq!(returned(s.call_interserver(1, 0, &[])), [0, 1]);
    assert_eq!(s.call_interserver(1, 3, &[]), Outcome::Reject(Reject::NoSuchProcedure));
}

/// A user whose mailboxes property names another Mail Service gets their
/// mail put on the forward queue with that server, a message another
/// server forwarded here for them too (`MSInterserverImpl.Accept` puts it
/// on the queue like one posted here).
#[test]
fn mail_for_a_mailbox_elsewhere_waits_on_the_forward_queue_also_when_it_was_forwarded_here() {
    let s = service("elsewhere");
    let bob = Name::new("Bob", "Dunnock", "Xerox");
    let other = Name::new("Other Mail", "Dunnock", "Xerox");
    s.dir.db.create_object(&bob).unwrap();
    let mut w = Writer::default();
    w.long(0).word(1);
    other.write(&mut w);
    let item: Vec<u16> = w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
    s.dir.db.set_item(&bob, crate::chs::property::MAILBOXES, &item).unwrap();
    post_hello(&s, &["Bob"]);
    let due = s.store.due_to_forward(0).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!((due[0].server.as_str(), due[0].recipients.as_slice()), ("Other Mail:Dunnock:Xerox", &[wants(&bob, 1, Report::Never)][..]));

    let taking = s.call_interserver(3, 2, &forward_args(&s.dir.server.clone(), 100));
    let m = &due[0].message;
    let content: Vec<u8> = (0..m.parts.len()).flat_map(|n| s.store.part(m, n).unwrap()).collect();
    let stream = super::forward::stream(&other, m, &[wants(&bob, 1, Report::Never)], &content);
    assert_eq!(returned(give_bulk(taking, &stream)), [0, 0]);
    assert_eq!(s.store.forward_queue_length(), 2);
}

/// What Drongo sends an older Mail Service, Drongo's own version 2 reads.
#[test]
fn the_version_2_stream_sent_is_the_one_read() {
    let s = service("old-sent");
    let id = s.store.post("Huck Finn:Dunnock:Xerox", 4, &[], &[(5, vec![0, 2, b'H', b'i'].into())], &["Tom Sawyer:Dunnock:Xerox".into()]).unwrap();
    let m = s.store.message(id).unwrap().unwrap();
    let stream = super::forward::old_stream(&s.dir.server, &m, &[wants(&Name::new("John Smith", "Dunnock", "Xerox"), 0, Report::Never)], &super::old::content(&s.dir.db, &m, vec![vec![0, 2, b'H', b'i']]).file);
    let taking = s.call_interserver(2, 2, &forward2_args(&s.dir.server.clone(), 100, true));
    assert_eq!(returned(give_bulk(taking, &stream)), [0, 0]);
    let got = s.store.deliveries("John Smith:Dunnock:Xerox").unwrap();
    assert_eq!((got.len(), got[0].message.originator.as_str(), got[0].message.contents_type), (1, "Huck Finn:Dunnock:Xerox", 4));
}

/// Any prefix or damage of a forwarded stream is an answer, not a panic.
#[test]
fn a_damaged_forwarded_stream_is_refused_without_a_panic() {
    let s = service("isfuzz");
    let mut n: u32 = 0x1234_5678;
    for len in 0..400usize {
        let data: Vec<u8> = (0..len)
            .map(|_| {
                n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                if n & 0x300 == 0 { (n >> 24) as u8 } else { (n >> 29) as u8 }
            })
            .collect();
        let data = data.into();
        let _ = s.accept_forwarded(&arrival(), &data);
        let _ = s.accept_forwarded_old(&arrival(), &data);
    }
}

/// `ReceiveForwardedMsg`, `CopyStream`: the forwarded stream is the
/// recipients as `SLName`s up to an empty one, the encoded envelope, then
/// the content; the message reaches the recipients' mailboxes here with
/// the forwarded originator and body parts.
#[test]
fn interserver_forward_message_delivers_the_forwarded_stream_here() {
    let s = service("isf");
    let me = s.dir.server.clone();
    let taking = s.call_interserver(3, 2, &forward_args(&me, 100));
    let mut w = Writer::default();
    // One SLName: tag 1 (a LONG), Recipient [RName, id, report], the LONG.
    w.word(1).word(0);
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
    w.word(1).word(0).long(7);
    // The empty SLName that ends them.
    w.word(0).word(0).string("").string("").string("").word(0).word(0).word(0).string("").string("").string("");
    // The envelope: contents type 4, table of contents [heading 2 bytes,
    // note 4 bytes], originator Tom.
    w.word(3);
    w.long(2).word(2).long(4);
    w.long(3).word(9).word(2).long(0).long(2).long(5).long(4);
    let mut o = Writer::default();
    o.word(0);
    Name::new("Tom Sawyer", "Dunnock", "Xerox").write(&mut o);
    let o = o.done();
    w.long(5).word((o.len() / 2) as u16).bytes(&o);
    w.bytes(&[0, 0]).bytes(&[0, 2, b'H', b'i']);
    assert_eq!(returned(give_bulk(taking, &w.done())), [0, 0]);
    let got = s.store.deliveries("John Smith:Dunnock:Xerox").unwrap();
    assert_eq!(got.len(), 1);
    let m = &got[0].message;
    assert_eq!((m.originator.as_str(), m.contents_type, m.parts.as_slice()), ("Tom Sawyer:Dunnock:Xerox", 4, &[(0, 2), (5, 4)][..]));
}

/// A second Logon to a mailbox another Inbasket session holds is
/// InbasketInUse [user] with the holder's name (SDS 14
/// InbasketServerImpl.Logon checks the mailbox out); after Logoff the
/// mailbox is free again.
#[test]
fn a_second_logon_to_a_mailbox_in_use_is_inbasket_in_use_with_the_holder() {
    let s = service("inuse");
    let logon = |s: &std::sync::Arc<Service>| {
        let mut w = Writer::default();
        Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
        agent(&mut w, "John Smith", "secret");
        s.call_inbasket(2, 5, &w.done())
    };
    let ib = session_of(&returned(logon(&s)));
    let Outcome::Abort { error, args } = logon(&s) else { panic!("the mailbox is in use") };
    assert_eq!(error, 10);
    let mut holder = Writer::default();
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut holder);
    assert_eq!(args, holder.done());
    // MailTransport's BeginRetrieval checks the same mailbox out:
    // AccessError deliverySlotInUse (2) while the Inbasket session holds it.
    let begin = |s: &std::sync::Arc<Service>| {
        let mut w = Writer::default();
        Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
        agent(&mut w, "John Smith", "secret");
        s.call_transport(5, 2, &w.done())
    };
    let Outcome::Abort { error, args } = begin(&s) else { panic!("the delivery slot is in use") };
    assert_eq!((error, args), (0, vec![0, 2]));
    let mut w = Writer::default();
    w.bytes(&ib);
    returned(s.call_inbasket(2, 4, &w.done()));
    let mt = session_of(&returned(begin(&s)));
    assert!(matches!(logon(&s), Outcome::Abort { error: 10, .. }), "a retrieval holds it too");
    let mut w = Writer::default();
    w.bytes(&mt);
    returned(s.call_transport(5, 6, &w.done()));
    returned(logon(&s));
}

fn logon(s: &Arc<Service>, user: &str, password: &str) -> Outcome {
    let mut w = Writer::default();
    Name::new(user, "Dunnock", "Xerox").write(&mut w);
    agent(&mut w, user, password);
    s.call_inbasket(2, 5, &w.done())
}

/// As SDS (`NewSession` in each of the three servers).  A Xerox 860 takes
/// four words for its session whatever the verifier's length says, so with
/// none its next call was garbled, and refused.
#[test]
fn a_mail_session_carries_the_callers_simple_verifier() {
    let s = service("verifier");
    let verifier = |user, password| {
        let mut w = Writer::default();
        agent(&mut w, user, password);
        let all = w.done();
        all[all.len() - 4..].to_vec()
    };
    let inbasket = returned(logon(&s, "John Smith", "secret"));
    assert_eq!(inbasket[4..8], verifier("John Smith", "secret"));
    let post = returned(begin_post(&s, &["John Smith"], false));
    assert_eq!(post[4..8], verifier("Tom Sawyer", "fence"));
}

/// MSPolicyImpl's timers: 300 s for Inbasket, 120 s for posting and
/// retrieval.
#[test]
fn a_session_ends_when_it_has_been_idle_its_time() {
    let s = service("idle");
    let ib = session_of(&returned(logon(&s, "John Smith", "secret")));
    let post = session_of(&returned(begin_post(&s, &["John Smith"], false)));
    let seconds = std::time::Duration::from_secs;
    s.store.sessions.age(seconds(119));
    let mut w = Writer::default();
    w.bytes(&post).long(1).word(1);
    let taking = s.call_transport(5, 8, &w.done());
    s.store.sessions.age(seconds(150));
    returned(give_bulk(taking, b"Slowly"));
    assert_eq!(s.store.sessions.active().len(), 2, "a session is not idle while its contents come");
    s.store.sessions.age(seconds(121));
    let mut w = Writer::default();
    w.bytes(&post).bool(false);
    assert_eq!(s.call_transport(5, 9, &w.done()), abort(transport::SESSION, &[0]), "the post was given up");
    assert_eq!(s.call_inbasket(2, 6, &ib), abort(inbasket::SESSION, &[0]), "and the Inbasket session");
    assert_eq!((s.store.policy.read(Op::Logon).current, s.store.policy.read(Op::ClientInput).current), (0, 0), "neither counts any more");
    returned(logon(&s, "John Smith", "secret"));
}

#[test]
fn a_procedure_the_policy_refuses_is_a_service_error() {
    let s = service("policy");
    let sessions: Vec<Vec<u8>> = (0..4).map(|_| session_of(&returned(begin_post(&s, &["John Smith"], false)))).collect();
    assert_eq!(begin_post(&s, &["John Smith"], false), abort(transport::SERVICE, &[1]), "four post at once");
    assert_eq!(s.call_transport(5, 0, &[]), abort(transport::SERVICE, &[1]), "ServerPoll says so");
    let mut w = Writer::default();
    w.bytes(&sessions[0]).bool(true);
    returned(s.call_transport(5, 9, &w.done()));
    returned(s.call_transport(5, 0, &[]));
    s.store.policy.set(Op::Logon, false, 8);
    assert_eq!(logon(&s, "John Smith", "secret"), abort(inbasket::SERVICE, &[2]), "logging on is closed");
}

#[test]
fn a_session_of_another_kind_is_left_as_it_is() {
    let s = service("kinds");
    let ib = session_of(&returned(logon(&s, "John Smith", "secret")));
    let mut w = Writer::default();
    w.bytes(&ib).bool(false);
    assert_eq!(s.call_transport(5, 9, &w.done()), abort(transport::SESSION, &[0]));
    returned(s.call_inbasket(2, 6, &ib));
}

fn aborts(o: Outcome, error: u16, problem: u16) {
    assert!(matches!(&o, Outcome::Abort { error: e, args } if *e == error && args[..] == problem.to_be_bytes()), "{o:?} is not error {error}, problem {problem}");
}

/// BeginPost's own checks: nobody to send to, and more than the medium
/// holds.
#[test]
fn a_post_to_nobody_is_malformed_and_one_too_large_finds_the_medium_full() {
    let s = service("begin-checks");
    aborts(begin_post(&s, &[], false), transport::OTHER, MALFORMED);
    let post = |size: u32| {
        let mut w = Writer::default();
        w.word(1).word(0);
        Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
        w.word(1).word(0).long(4).long(size).word(0).bool(false).bool(true).word(0);
        agent(&mut w, "Tom Sawyer", "fence");
        s.call_transport(5, 1, &w.done())
    };
    aborts(post(crate::mail::MAX_MESSAGE as u32 + 1), transport::SERVICE, MEDIUM_FULL);
    returned(post(u32::MAX));
}

/// `PostOneBodyPart` and `EndPost` hold a post to the types and the size
/// that BeginPost declared.
#[test]
fn a_post_must_bring_the_body_parts_and_the_size_it_declared() {
    let s = service("declared");
    let begin = || session_of(&returned(begin_post(&s, &["John Smith"], false)));
    let sess = begin();
    aborts(post_part(&s, &sess, 2, b"Hello"), transport::OTHER, MALFORMED);
    aborts(post_part(&s, &sess, 1, b""), transport::OTHER, MALFORMED);
    returned(post_part(&s, &sess, 1, b"Hello"));
    aborts(post_part(&s, &sess, 1, b"Hello"), transport::OTHER, MALFORMED);
    returned(end_post(&s, &sess, false));

    for (length, taken) in [(4, false), (5, true), (5 + SIZE_ERROR, true), (6 + SIZE_ERROR, false)] {
        let sess = begin();
        returned(post_part(&s, &sess, 1, &vec![b'x'; length as usize]));
        let o = end_post(&s, &sess, false);
        if taken {
            returned(o);
        } else {
            aborts(o, transport::OTHER, INCORRECT_SIZE);
        }
    }
    assert_eq!(returned(end_post(&s, &begin(), true)), [0; 10], "an aborted post has no message ID");
    assert_eq!(s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().len(), 3);
}

/// A MailTransport retrieval session holds one message at a time
/// (`MailTransportServerImpl`): it leaves the mailbox when the next one is
/// asked for or the session ends, and AbortRetrieval lets go of it.
#[test]
fn a_retrieved_message_leaves_when_the_next_is_asked_for_and_stays_after_an_abort() {
    let s = service("retrieval");
    for _ in 0..3 {
        post_hello(&s, &["John Smith"]);
    }
    let left = || s.store.deliveries("John Smith:Dunnock:Xerox").unwrap().iter().map(|d| d.index).collect::<Vec<_>>();
    let mut w = Writer::default();
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
    agent(&mut w, "John Smith", "secret");
    let sess = session_of(&returned(s.call_transport(5, 2, &w.done())));
    let content = || {
        let mut w = Writer::default();
        w.word(1).bytes(&sess);
        s.call_transport(5, 4, &w.done())
    };
    aborts(content(), transport::SESSION, 1);
    let first = returned(s.call_transport(5, 5, &sess));
    assert!(matches!(content(), Outcome::ReturnWithFile { .. }));
    returned(s.call_transport(5, 3, &sess));
    assert_eq!(left(), [1, 2, 3], "let go of");
    aborts(content(), transport::SESSION, 1);
    assert_eq!(returned(s.call_transport(5, 5, &sess)), first, "the same one again");
    assert_ne!(returned(s.call_transport(5, 5, &sess)), first);
    assert_eq!(left(), [2, 3], "the first has been retrieved");
    returned(s.call_transport(5, 6, &sess));
    assert_eq!(left(), [3]);
    aborts(s.call_transport(5, 5, &sess), transport::SESSION, 0);
}

/// `InbasketServerImpl`: a range with a message that is not there, or that
/// runs backwards, is an IndexError and changes nothing; so is asking for
/// the envelope of one message that is not there.
#[test]
fn a_range_with_a_missing_message_is_an_index_error_and_changes_nothing() {
    let s = service("range");
    post_hello(&s, &["John Smith"]);
    post_hello(&s, &["John Smith"]);
    let ib = session_of(&returned(logon(&s, "John Smith", "secret")));
    for (low, high) in [(1, 3), (0, 1), (2, 1), (0, u32::MAX)] {
        let delete = Writer::default().long(low).long(high).bytes(&ib).done();
        aborts(s.call_inbasket(2, 1, &delete), inbasket::INDEX, 0);
        let change = Writer::default().long(low).long(high).bool(false).word(0).bytes(&ib).done();
        aborts(s.call_inbasket(2, 0, &change), inbasket::INDEX, 0);
    }
    assert_eq!(returned(s.call_inbasket(2, 6, &Writer::default().bytes(&ib).done())), [0, 2, 0, 2]);
    aborts(s.call_inbasket(2, 2, &Writer::default().long(7).word(0).bytes(&ib).done()), inbasket::INDEX, 0);
}

/// Two servers' first messages do not have the same ID, or a mailbox that
/// remembers what it took would drop the second.
#[test]
fn message_ids_of_two_mail_services_differ() {
    let [a, b] = ["A", "B"].map(|n| message_id(&Name::new(n, "Dunnock", "Xerox"), 1));
    assert_ne!(a, b);
}

/// The describers of `MailTransportCourierImpl` and `MTBCImpl` refuse a
/// sequence that is too long; the rest of the call must not be read out of
/// step behind the part of it that would fit.
#[test]
fn a_post_with_too_many_items_or_body_parts_is_refused_and_not_misread() {
    let s = service("too-many");
    let post = |parts: u16, items: u16| {
        let mut w = Writer::default();
        w.word(1).word(0);
        Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
        w.word(1).word(0).long(4).long(u32::MAX).word(parts);
        for _ in 0..parts {
            w.long(0);
        }
        w.bool(false).bool(true).word(items);
        for _ in 0..items {
            w.long(1000).word(0);
        }
        agent(&mut w, "Tom Sawyer", "fence");
        s.call_transport(5, 1, &w.done())
    };
    returned(post(500, 100));
    for o in [post(501, 0), post(0, 101)] {
        assert!(matches!(o, Outcome::Reject(Reject::InvalidArguments)), "{o:?}");
    }
}

/// A post may name as many recipients as a sequence holds.
#[test]
fn a_post_takes_more_than_two_thousand_recipients() {
    let s = service("many");
    let to = vec!["John Smith"; 2500];
    returned(begin_post(&s, &to, false));
}

#[test]
fn mail_is_postmarked_by_the_clock_workstations_take_from_the_server() {
    // With a Clock Offset of 28 years back, Star listed a message posted a
    // moment ago with a date 28 years later.
    let offset = -28 * 365 * 86_400;
    let s = service("postmark-clock");
    s.store.set_clock_offset(offset);
    let sess = session_of(&returned(begin_post(&s, &["John Smith"], false)));
    returned(post_part(&s, &sess, 1, b"Hello"));
    returned(end_post(&s, &sess, false));
    let got = s.store.deliveries("John Smith:Dunnock:Xerox").unwrap();
    let (kind, postmark) = envelope_items(&s.dir.server, &got[0].message).swap_remove(0);
    let mut r = Reader::new(&postmark);
    read_rname(&mut r).unwrap();
    assert_eq!(kind, POSTMARK);
    assert!(r.long().unwrap().abs_diff(crate::xns::filing::tree::now(offset)) < 60);
}

/// A message has no limit in memory: one over 64 MB is posted, kept and
/// retrieved, as SDS 14 takes one up to a quarter of its mail database
/// (`MSPolicyImpl.SetDatabaseSizes`).
#[test]
fn a_message_over_64_mb_is_posted_and_retrieved_a_piece_at_a_time() {
    use crate::xns::courier::{call_over_session, Call, Dispatch, MAX_BULK};
    struct Mail(Arc<Service>);
    impl Dispatch for Mail {
        fn call(&self, c: &Call) -> Outcome {
            match c.program {
                17 => self.0.call_transport(c.version, c.procedure, &c.args),
                _ => self.0.call_inbasket(c.version, c.procedure, &c.args),
            }
        }
    }
    let s = service("large");
    let to = Mail(s.clone());
    let total = MAX_BULK as u64 + (1 << 20) + 3;
    let mut w = Writer::default();
    w.word(1).word(0);
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
    w.word(1).word(0).long(4).long(total as u32).word(1).long(1).bool(false).bool(true).word(0);
    agent(&mut w, "Tom Sawyer", "fence");
    let sess = session_of(&returned(s.call_transport(5, 1, &w.done())));
    let args = Writer::default().bytes(&sess).long(1).word(1).done();
    let got = call_over_session(&Call { tid: 1, program: 17, version: 5, procedure: 8, args }, Some(total), &to);
    assert_eq!((got.kind, got.reply), (2, Vec::new()), "PostOneBodyPart returns");
    returned(end_post(&s, &sess, false));
    let left: Vec<_> = std::fs::read_dir(s.store.root().join("msg")).unwrap().flatten().map(|e| e.file_name()).filter(|n| n.to_string_lossy().starts_with(crate::xns::spool::PREFIX)).collect();
    assert!(left.is_empty(), "{left:?}");

    let mut w = Writer::default();
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
    agent(&mut w, "John Smith", "secret");
    let ib = session_of(&returned(s.call_inbasket(2, 5, &w.done())));
    let args = Writer::default().long(1).word(1).word(0).word(1).bytes(&ib).done();
    let got = call_over_session(&Call { tid: 2, program: 18, version: 2, procedure: 8, args }, None, &to);
    assert_eq!((got.kind, got.bulk), (2, total), "RetrieveBodyParts returns all of it");
    assert!(got.largest < 1 << 20, "in pieces, the largest {} bytes", got.largest);
}
