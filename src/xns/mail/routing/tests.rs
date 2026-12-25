use super::super::tests::{arrival, service, Lines};
use crate::mail::forward::Contact;
use super::*;
use crate::chs::{AccessList, Scope};
use crate::xns::courier::{Outcome, Writer};

fn name(object: &str) -> Name {
    Name::new(object, "Dunnock", "Xerox")
}

fn to(object: &str, report: Report) -> Recipient {
    Recipient { name: name(object), id: 5, report }
}

fn group(s: &Service, object: &str, prop: u32, members: &[&str]) {
    let _ = s.dir.db.create_object(&name(object));
    s.dir.db.add_group(&name(object), prop, &members.iter().map(|m| name(m)).collect::<Vec<_>>()).unwrap();
}

/// A user, whose mail is kept by `servers`.
fn user(s: &Service, object: &str, servers: &[Name]) {
    let _ = s.dir.db.create_object(&name(object));
    let mut w = Writer::default();
    w.long(0).word(servers.len() as u16);
    for x in servers {
        x.write(&mut w);
    }
    let item: Vec<u16> = w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
    s.dir.db.set_item(&name(object), property::MAILBOXES, &item).unwrap();
}

const PARTS: [(u32, &[u8]); 2] = [(0, &[0, 0]), (5, b"\0\x02Hi")];

/// Tom posts a standard message of a heading and a note.
fn send(s: &Service, optional: &[u8], to: &[Recipient]) -> i64 {
    let tom = name("Tom Sawyer");
    let parts = PARTS.map(|(k, b)| (k, b.to_vec().into()));
    s.router().send(Mail { originator: Some(&tom), return_to: Some(&tom), contents_type: heading::STANDARD_MESSAGE, optional, parts: &parts }, to).unwrap()
}

fn mail_of(s: &Service, object: &str) -> Vec<crate::mail::Message> {
    s.store.deliveries(&name(object).to_string()).unwrap().into_iter().map(|d| d.message).collect()
}

#[derive(Debug, PartialEq, Eq)]
enum Kind {
    List(Name, Vec<(Name, u16)>),
    Other { good: Vec<(Name, u16)>, bad: Vec<(Name, u16, u16)> },
}

/// Read a report as EnvelopeFormat1 lays it out: its fate's words, and what
/// it says.
fn read_report(m: &crate::mail::Message) -> (Vec<u16>, Kind) {
    assert_eq!(m.contents_type, heading::REPORT);
    let b = optional_item(&m.optional, 6).expect("a report item");
    let mut r = Reader::new(&b);
    let items = r.word().unwrap();
    assert!(items >= 6, "the original envelope");
    for _ in 0..items {
        r.long().unwrap();
        r.words().unwrap();
    }
    let rname = |r: &mut Reader| super::super::read_rname(r).unwrap().unwrap();
    let mut fate = vec![r.word().unwrap(), r.word().unwrap()];
    if fate[0] == 1 {
        rname(&mut r);
        fate.extend(r.long().map(|_| 0));
    }
    let kind = if r.word().unwrap() == 0 {
        let list = rname(&mut r);
        let n = r.word().unwrap();
        Kind::List(list, (0..n).map(|_| { let who = rname(&mut r); r.long().unwrap(); (who, r.word().unwrap()) }).collect())
    } else {
        let n = r.word().unwrap();
        let good = (0..n).map(|_| { let who = rname(&mut r); let id = r.word().unwrap(); r.word().unwrap(); r.long().unwrap(); (who, id) }).collect();
        let n = r.word().unwrap();
        let bad = (0..n).map(|_| { let who = rname(&mut r); let id = r.word().unwrap(); r.word().unwrap(); (who, id, r.word().unwrap()) }).collect();
        Kind::Other { good, bad }
    };
    assert!(r.rest().is_empty());
    (fate, kind)
}

/// `BadGroup`: the owners, not the sender, hear of members that are not
/// there, and the rest of the list has the message.
#[test]
fn a_lists_owners_are_told_of_its_bad_members_and_the_others_get_the_mail() {
    let s = service("route-list");
    group(&s, "Crew", property::MEMBERS, &["John Smith", "Ghost", "Nobody Home"]);
    s.dir.db.create_object(&name("Nobody Home")).unwrap();
    user(&s, "Ann", &[]);
    s.store.add_mailbox(&name("Ann").to_string()).unwrap();
    s.dir.db.set_acl(&Scope::Property(name("Crew"), property::MEMBERS), AccessList::Administrators, &name("Ann"), true).unwrap();
    send(&s, &[], &[to("Crew", Report::NonDelivery)]);
    assert_eq!(mail_of(&s, "John Smith").len(), 1);
    assert!(mail_of(&s, "Tom Sawyer").is_empty(), "nothing for the sender to mend");
    let got = mail_of(&s, "Ann");
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].originator, s.dir.server.to_string(), "from the Mail Service");
    assert_eq!(return_to(&got[0]), Some(s.router().postmaster()));
    let shown = items(&super::super::envelope(&s.dir.server, &got[0]));
    assert!(shown.iter().any(|(kind, _)| *kind == RETURN_TO), "readers see where it returns to");
    let about = optional_item(&got[0].optional, report::ITEM).unwrap();
    assert!(items(&about).iter().all(|(kind, _)| *kind != RETURN_TO), "a report's quoted envelope does not say");
    assert!(got[0].parts.is_empty(), "the owners do not see the message");
    let mut bad = vec![(name("Ghost"), 0), (name("Nobody Home"), 1)];
    let (fate, Kind::List(list, mut members)) = read_report(&got[0]) else { panic!("a list's report") };
    bad.sort();
    members.sort();
    assert_eq!((fate, list, members), (vec![0, 1], name("Crew"), bad));
}

#[test]
fn a_list_without_owners_makes_no_report() {
    let s = service("route-ownerless");
    group(&s, "Crew", property::MEMBERS, &["John Smith", "Ghost"]);
    send(&s, &[], &[to("Crew", Report::NonDelivery)]);
    assert_eq!((mail_of(&s, "John Smith").len(), mail_of(&s, "Tom Sawyer").len()), (1, 0));
}

/// `ProcessModerateDL`.
#[test]
fn a_moderated_group_has_only_its_moderators_mail_and_they_have_the_rest() {
    let s = service("route-moderated");
    user(&s, "Mod", &[]);
    s.store.add_mailbox(&name("Mod").to_string()).unwrap();
    group(&s, "Crew", property::MEMBERS, &["John Smith"]);
    group(&s, "Crew", property::MODERATORS, &["Mod"]);
    send(&s, &[], &[to("Crew", Report::NonDelivery)]);
    assert_eq!((mail_of(&s, "John Smith").len(), mail_of(&s, "Mod").len()), (0, 1), "Tom does not moderate it");
    s.dir.db.add_member(&name("Crew"), property::MODERATORS, &name("Tom Sawyer")).unwrap();
    send(&s, &[], &[to("Crew", Report::NonDelivery)]);
    assert_eq!((mail_of(&s, "John Smith").len(), mail_of(&s, "Mod").len()), (1, 1), "now he does");
    s.dir.db.delete_member(&name("Crew"), property::MODERATORS, &name("Tom Sawyer")).unwrap();
    s.store.add_mailbox(&name("Crew").to_string()).unwrap();
    send(&s, &[], &[to("Crew", Report::NonDelivery)]);
    assert_eq!((mail_of(&s, "Crew").len(), mail_of(&s, "Mod").len()), (1, 1), "a group with a mailbox keeps it there");
}

/// `ExpandWildcards`, and `Deliver`'s refusal of a wildcard elsewhere.
#[test]
fn a_member_pattern_is_everyone_it_matches_who_has_a_mailbox() {
    let s = service("route-wild");
    for u in ["John Smith", "Tom Sawyer"] {
        user(&s, u, &[]);
    }
    s.dir.db.create_object(&name("Jo Ghost")).unwrap();
    group(&s, "Crew", property::MEMBERS, &["Jo*"]);
    s.dir.db.add_member(&name("Crew"), property::MEMBERS, &Name::new("John Smith", "*", "Xerox")).unwrap();
    let routes = s.router().routes(None, &[to("Crew", Report::NonDelivery)]);
    assert_eq!(routes.to, ["John Smith:Dunnock:Xerox".into()]);
    assert_eq!(routes.lists.len(), 1);
    assert_eq!(routes.lists[0].members.iter().map(|b| b.reason).collect::<Vec<_>>(), [Reason::IllegalName], "only the object may be a pattern");
}

#[test]
fn lists_that_contain_each_other_are_expanded_once() {
    let s = service("route-loop");
    group(&s, "A", property::MEMBERS, &["B", "John Smith"]);
    group(&s, "B", property::MEMBERS, &["A", "Tom Sawyer"]);
    let routes = s.router().routes(None, &[to("A", Report::NonDelivery)]);
    assert_eq!((routes.to.len(), routes.lists.len()), (2, 0));
}

/// `MSSiteCacheImpl.GetMBXs`.
#[test]
fn mail_goes_to_a_users_second_server_while_the_first_is_down() {
    let s = service("route-second");
    user(&s, "Bob", &[name("One"), name("Two")]);
    let server = || match s.router().routes(None, &[to("Bob", Report::Never)]).to.as_slice() {
        [Destination::Elsewhere { server, .. }] => server.clone(),
        d => panic!("one server, not {d:?}"),
    };
    assert_eq!(server(), "One:Dunnock:Xerox");
    s.store.heard_from("One:Dunnock:Xerox", Contact::Down);
    assert_eq!(server(), "Two:Dunnock:Xerox");
    s.store.heard_from("Two:Dunnock:Xerox", Contact::Down);
    assert_eq!(s.router().routes(None, &[to("Bob", Report::Never)]).to, [Destination::Pending(to("Bob", Report::Never))], "neither is up: it waits");
}

/// `MSSiteCacheImpl.GetMBXs`, on the server that has the second mailbox.
#[test]
fn a_second_mailbox_here_gets_mail_only_while_the_first_server_is_down() {
    let s = service("route-second-here");
    user(&s, "Bob", &[name("One"), s.dir.server.clone()]);
    let bob = name("Bob").to_string();
    s.store.add_mailbox(&bob).unwrap();
    let to_bob = [to("Bob", Report::Never)];
    let first = Destination::Elsewhere { server: "One:Dunnock:Xerox".into(), to: to("Bob", Report::Never) };
    assert_eq!(s.router().routes(None, &to_bob).to, [first], "the first is where Bob reads");
    let m = s.store.message(send(&s, &[], &[to("John Smith", Report::Never)])).unwrap().unwrap();
    let content: Vec<u8> = PARTS.iter().flat_map(|(_, b)| b.to_vec()).collect();
    s.accept_forwarded(&arrival(), &super::super::forward::stream(&s.dir.server, &m, &to_bob, &content).into()).unwrap();
    assert_eq!(mail_of(&s, "Bob").len(), 1, "a server that can't reach the first sends it here");
    let lines = Lines::of(&s);
    for how in [Contact::Up, Contact::Down, Contact::Down] {
        s.store.heard_from("One:Dunnock:Xerox", how);
    }
    assert_eq!(lines.take(), ["Down server, Name: One:Dunnock:Xerox"], "told once, when it changes");
    assert_eq!(s.router().routes(None, &to_bob).to, [Destination::Mailbox(bob)]);
    s.store.heard_from("One:Dunnock:Xerox", Contact::Up);
    assert_eq!(lines.take(), ["Up server, Name: One:Dunnock:Xerox"]);
}

/// `MSQueueReaderImpl.Deliver`: the first server did not yet know that
/// Bob's mailbox had moved.
#[test]
fn mail_forwarded_here_after_a_mailbox_moved_follows_it_and_the_sender_is_told() {
    let s = service("route-relay");
    user(&s, "Bob", &[name("Two")]);
    let hour_ago = crate::store::now_unix() - 3600;
    let mut postmark = Writer::default();
    write_rname(&mut postmark, &name("One"));
    let posted = postmark.long(crate::xns::netmgt::xerox_time(hour_ago)).done();
    let optional = super::super::sequence(&[(super::super::POSTMARK, posted)]);
    let m = s.store.message(send(&s, &optional, &[to("John Smith", Report::Never)])).unwrap().unwrap();
    let content: Vec<u8> = PARTS.iter().flat_map(|(_, b)| b.to_vec()).collect();
    let stream: crate::mail::Body = super::super::forward::stream(&s.dir.server, &m, &[to("Bob", Report::NonDelivery)], &content).into();
    s.accept_forwarded(&arrival(), &stream).unwrap();
    let due = s.store.due_to_forward(crate::store::now_unix()).unwrap();
    assert_eq!((due.len(), due[0].server.as_str(), due[0].since), (1, "Two:Dunnock:Xerox", hour_ago), "its time runs from the first posting");
    assert_eq!(s.store.take_stale(), [(name("Elsewhere"), name("Bob"))]);
    // Two servers that each name the other don't pass it round for ever.
    for _ in 0..2 {
        s.accept_forwarded(&arrival(), &stream).unwrap();
    }
    assert!(mail_of(&s, "Tom Sawyer").is_empty());
    s.accept_forwarded(&arrival(), &stream).unwrap();
    assert_eq!(s.store.due_to_forward(crate::store::now_unix()).unwrap().len(), 3);
    assert_eq!(mail_of(&s, "Tom Sawyer").len(), 1, "the sender hears that it can't be delivered");
}

/// `MailboxMgrImpl.LookupMailbox`.
#[test]
fn mail_makes_a_mailbox_the_clearinghouse_has_here_and_the_server_lost() {
    let s = service("route-lost-mailbox");
    user(&s, "Bob", std::slice::from_ref(&s.dir.server));
    assert!(!s.store.has_mailbox(&name("Bob").to_string()));
    send(&s, &[], &[to("Bob", Report::Never)]);
    assert_eq!(mail_of(&s, "Bob").len(), 1);
}

fn transport_options(contents: bool, alternate: bool) -> Vec<u8> {
    Writer::default().word(1).long(11).word(2).bool(contents).bool(alternate).done()
}

/// `SendNewReport`: one report of both, with the heading; a sender who
/// wants the contents back gets two, and the contents only when nothing
/// was delivered.
#[test]
fn the_sender_hears_of_deliveries_and_failures_as_asked() {
    let s = service("route-report");
    s.dir.db.create_object(&name("Nobody Home")).unwrap();
    let everyone = [to("John Smith", Report::All), to("Ghost", Report::NonDelivery), to("Nobody Home", Report::Never)];
    let good = vec![(name("John Smith"), 5)];
    let bad = vec![(name("Ghost"), 5, 0)];
    send(&s, &[], &everyone);
    let got = mail_of(&s, "Tom Sawyer");
    assert_eq!(got.len(), 1, "one report");
    assert_eq!(read_report(&got[0]), (vec![0, 1], Kind::Other { good: good.clone(), bad: bad.clone() }));
    assert_eq!(got[0].parts, [(0, 2)], "only the heading comes back");
    send(&s, &transport_options(true, true), &everyone);
    let got = mail_of(&s, "Tom Sawyer");
    assert_eq!(got.len(), 3, "two more");
    assert_eq!(read_report(&got[1]).1, Kind::Other { good, bad: Vec::new() });
    assert_eq!(read_report(&got[2]).1, Kind::Other { good: Vec::new(), bad });
    assert_eq!(got[2].parts, [(0, 2)], "someone has the message");
    send(&s, &transport_options(true, true), &everyone[1..]);
    let got = mail_of(&s, "Tom Sawyer");
    assert_eq!((got.len(), got[3].parts.as_slice()), (4, &[(0, 2), (5, 4)][..]), "the whole message");
    assert_eq!(s.store.part(&got[3], 1).unwrap(), PARTS[1].1);
}

/// `HandleOldReport`: a report whose sender has gone comes back to the
/// dead letter box, saying so, and goes no further.
#[test]
fn a_report_that_cannot_be_delivered_ends_in_the_dead_letter_box() {
    let s = service("route-dead");
    let postmaster = s.router().postmaster();
    s.dir.db.create_object(&postmaster).unwrap();
    s.store.add_mailbox(&postmaster.to_string()).unwrap();
    let gone = name("Gone Away");
    let mail = Mail { originator: Some(&gone), return_to: Some(&gone), contents_type: heading::STANDARD_MESSAGE, optional: &[], parts: &[(0, vec![0, 0].into())] };
    s.router().send(mail, &[to("Ghost", Report::NonDelivery)]).unwrap();
    let got = s.store.deliveries(&postmaster.to_string()).unwrap();
    assert_eq!(got.len(), 1);
    let (fate, kind) = read_report(&got[0].message);
    assert_eq!((fate[0], fate[1]), (1, 0), "not delivered: no such recipient");
    assert!(got[0].message.parts.is_empty(), "without what the report brought");
    assert_eq!(kind, Kind::Other { good: Vec::new(), bad: vec![(name("Ghost"), 5, 0)] });
    s.store.delete_mailbox(&postmaster.to_string()).unwrap();
    s.router().send(mail, &[to("Ghost", Report::NonDelivery)]).unwrap();
}

/// A name in a domain this Clearinghouse does not have is taken, and waits
/// until another can be asked, or its time runs out (`HasTimedOut`).
#[test]
fn a_recipient_nobody_can_be_asked_about_waits_and_is_reported_when_its_time_is_out() {
    let s = service("route-pending");
    let far = Recipient { name: Name::new("Jim", "Far", "Away"), id: 9, report: Report::NonDelivery };
    assert_eq!(s.router().refusal(&name("Tom Sawyer"), &far, false), None);
    let id = send(&s, &[], std::slice::from_ref(&far));
    let now = crate::store::now_unix();
    let due = s.store.due_pending(now).unwrap();
    assert_eq!((due.len(), due[0].message.id, due[0].recipients.as_slice()), (1, id, std::slice::from_ref(&far)));
    s.router().retry(&due[0], now).unwrap();
    assert!(s.store.due_pending(now).unwrap().is_empty(), "tried again later");
    let later = now + 97 * 3600;
    let due = s.store.due_pending(later).unwrap();
    s.router().retry(&due[0], later).unwrap();
    assert_eq!((s.store.pending_queue_length(), s.store.message(id).unwrap()), (0, None));
    let got = mail_of(&s, "Tom Sawyer");
    assert_eq!(read_report(&got[0]).1, Kind::Other { good: Vec::new(), bad: vec![(far.name, 9, 3)] });
}

/// A pending recipient this Clearinghouse has come to know gets the mail.
#[test]
fn a_pending_recipient_gets_the_mail_once_known() {
    let s = service("route-settled");
    let far = Recipient { name: Name::new("Jim", "Far", "Away"), id: 9, report: Report::NonDelivery };
    let id = send(&s, &[], std::slice::from_ref(&far));
    s.dir.db.create_organization("Away").unwrap();
    s.dir.db.create_domain("Away", "Far").unwrap();
    s.dir.db.create_object(&far.name).unwrap();
    s.store.add_mailbox(&far.name.to_string()).unwrap();
    let now = crate::store::now_unix();
    for p in s.store.due_pending(now).unwrap() {
        s.router().retry(&p, now).unwrap();
    }
    assert_eq!((s.store.pending_queue_length(), s.store.deliveries(&far.name.to_string()).unwrap()[0].message.id), (0, id));
}

/// `ValidateRecipients`.
#[test]
fn a_post_refuses_patterns_and_reports_of_every_delivery_to_a_list() {
    let s = service("route-refuse");
    group(&s, "Crew", property::MEMBERS, &["John Smith"]);
    let r = |object: &str, report, lists| s.router().refusal(&name("Tom Sawyer"), &to(object, report), lists);
    assert_eq!(r("Jo*", Report::Never, true), Some(Invalid::IllegalName));
    assert_eq!(r("Crew", Report::NonDelivery, false), Some(Invalid::NoDLsAllowed));
    assert_eq!(r("Crew", Report::All, true), Some(Invalid::ReportNotAllowed));
    assert_eq!(r("Crew", Report::NonDelivery, true), None);
    assert_eq!(r("John Smith", Report::All, false), None);
    // With nobody left to send to, the post is OtherError malformedMessage.
    let mut w = Writer::default();
    w.word(1).word(0);
    name("Ghost").write(&mut w);
    w.word(1).word(0).long(4).long(5).word(0).bool(true).bool(true).word(0);
    crate::xns::clearinghouse::tests::agent(&mut w, "Tom Sawyer", "fence");
    assert!(matches!(s.call_transport(5, 1, &w.done()), Outcome::Abort { error: 6, args } if args == [0, 1]));
}

/// The workstation says so before the message is gone.
#[test]
fn a_post_refuses_an_internet_address_from_a_user_without_a_linked_account() {
    let s = service("route-internet");
    assert_eq!(s.router().refusal(&name("Tom Sawyer"), &to("ann@example.org", Report::NonDelivery), true), Some(Invalid::NoSuchRecipient));
}

/// `MSSiteCacheInternalImpl.LookUpName`: the call was rejected as
/// InvalidArguments, and GVWin said "Courier error: noError".
#[test]
fn a_post_to_a_name_too_long_for_a_clearinghouse_says_there_is_no_such_recipient() {
    let s = service("route-too-long");
    let long = "x".repeat(41);
    let mut w = Writer::default();
    w.word(2);
    for (id, object) in [(1, "John Smith"), (2, long.as_str())] {
        w.word(0);
        name(object).write(&mut w);
        w.word(id).word(0);
    }
    w.long(4).long(5).word(0).bool(false).bool(true).word(0);
    crate::xns::clearinghouse::tests::agent(&mut w, "Tom Sawyer", "fence");
    let refused = Writer::default().word(1).word(2).word(Invalid::NoSuchRecipient as u16).done();
    assert_eq!(s.call_transport(5, 1, &w.done()), Outcome::Abort { error: 3, args: refused });
    let abroad = Recipient { name: Name::new("Tom Sawyer", &long, "Xerox"), ..to("Tom Sawyer", Report::Never) };
    assert_eq!(s.router().refusal(&name("Tom Sawyer"), &abroad, true), Some(Invalid::NoSuchRecipient));
}

/// Mail another server forwards for someone who is not here is taken, and
/// its sender told.
#[test]
fn forwarded_mail_for_nobody_here_is_reported_to_its_sender() {
    let s = service("route-forwarded");
    let me = s.dir.server.clone();
    let id = send(&s, &[], &[to("John Smith", Report::Never)]);
    let m = s.store.message(id).unwrap().unwrap();
    let content: Vec<u8> = PARTS.iter().flat_map(|(_, b)| b.to_vec()).collect();
    s.accept_forwarded(&arrival(), &super::super::forward::stream(&me, &m, &[to("Ghost", Report::NonDelivery)], &content).into()).unwrap();
    let got = mail_of(&s, "Tom Sawyer");
    assert_eq!(read_report(&got[0]).1, Kind::Other { good: Vec::new(), bad: vec![(name("Ghost"), 5, 0)] });
    assert_eq!(s.store.stats.snapshot().bad, 1);
}

/// `MakeBad`: the last word of version 3's SLInfo.
#[test]
fn forwarded_mail_that_says_to_report_every_failure_is_reported_whatever_its_recipients_ask() {
    let s = service("route-report-all-bad");
    let me = s.dir.server.clone();
    let m = s.store.message(send(&s, &[], &[to("John Smith", Report::Never)])).unwrap().unwrap();
    let content: Vec<u8> = PARTS.iter().flat_map(|(_, b)| b.to_vec()).collect();
    let stream: crate::mail::Body = super::super::forward::stream(&me, &m, &[to("Ghost", Report::Never)], &content).into();
    s.accept_forwarded(&arrival(), &stream).unwrap();
    assert!(mail_of(&s, "Tom Sawyer").is_empty(), "nobody asked");
    s.accept_forwarded(&crate::xns::mail::interserver::Arrival { report_all_bad: true, ..arrival() }, &stream).unwrap();
    assert_eq!(mail_of(&s, "Tom Sawyer").len(), 1);
}

/// `SendNewReport` tells returnToName, not the originator.
#[test]
fn mail_forwarded_without_a_name_to_return_to_is_reported_to_nobody() {
    let s = service("route-no-return");
    let tom = name("Tom Sawyer");
    let mail = Mail { originator: Some(&tom), return_to: None, contents_type: heading::STANDARD_MESSAGE, optional: &[], parts: &[(0, vec![0, 0].into())] };
    s.router().send(mail, &[to("Ghost", Report::NonDelivery)]).unwrap();
    let john = name("John Smith");
    s.router().send(Mail { return_to: Some(&john), ..mail }, &[to("Ghost", Report::NonDelivery)]).unwrap();
    assert_eq!((mail_of(&s, "Tom Sawyer").len(), mail_of(&s, "John Smith").len()), (0, 1));
}

/// `ValidateOptions`.
#[test]
fn a_post_may_not_give_the_mail_services_own_envelope_items() {
    let s = service("route-options");
    let post = |items: &[(u32, Vec<u8>)]| {
        let mut w = Writer::default();
        w.word(1).word(0);
        name("John Smith").write(&mut w);
        w.word(1).word(0).long(4).long(5).word(0).bool(true).bool(true).bytes(&super::super::sequence(items));
        crate::xns::clearinghouse::tests::agent(&mut w, "Tom Sawyer", "fence");
        s.call_transport(5, 1, &w.done())
    };
    let report = |inner: &[(u32, Vec<u8>)]| (report::ITEM, super::super::sequence(inner));
    for refused in [(0, vec![0, 0]), (5, vec![0, 0]), (7, vec![0, 0]), (13, vec![0, 0]), report(&[report(&[])])] {
        assert!(matches!(post(std::slice::from_ref(&refused)), Outcome::Abort { error: 6, args } if args == [0, 1]), "item {}", refused.0);
    }
    for taken in [(14, vec![0, 2]), (100, vec![1, 2]), report(&[(2, vec![0, 0, 0, 4])])] {
        assert!(matches!(post(std::slice::from_ref(&taken)), Outcome::Return(_)), "item {}", taken.0);
    }
}

/// `HandleOldReport`'s fates: one not delivered already stays as it is,
/// and one that brought contents the sender asked for says they are gone.
#[test]
fn a_returned_reports_fate_says_whether_it_or_only_its_contents_were_lost() {
    let here = name("Mail");
    let report = |contents: bool, fate: &[u16]| {
        let mut w = Writer::default();
        w.bytes(&super::super::sequence(&[(11, Writer::default().bool(contents).bool(true).done())]));
        for x in fate {
            w.word(*x);
        }
        if fate[0] == 1 {
            super::super::write_rname(&mut w, &here);
            w.long(7);
        }
        w.word(1).word(0).word(0).done()
    };
    let fate_of = |report: Vec<u8>| {
        let m = crate::mail::Message { clock_offset: 0, id: 1, posted: 0, originator: here.to_string(), contents_type: heading::REPORT, optional: super::super::sequence(&[(report::ITEM, report)]), parts: Vec::new() };
        let new = report::returned(&here, &m, Reason::NoMailbox);
        let item = optional_item(&new.optional, report::ITEM).unwrap();
        // Past the one item, [count, type, length, two words].
        (u16::from_be_bytes([item[12], item[13]]), u16::from_be_bytes([item[14], item[15]]))
    };
    assert_eq!(fate_of(report(false, &[0, 1])), (1, 1), "not delivered: no mailbox");
    assert_eq!(fate_of(report(true, &[0, 1])), (0, 0), "contents truncated");
    assert_eq!(fate_of(report(true, &[0, 0])), (1, 1));
    assert_eq!(fate_of(report(false, &[1, 0])), (1, 0), "as it was");
}

/// `ConvertReportToProblem`: MailTransport 4 and Inbasket 1 have no
/// reports, but a TransportProblem in the envelope.
#[test]
fn an_old_client_sees_a_report_as_a_problem_with_the_messages_old_envelope() {
    let s = service("route-old-problem");
    s.dir.db.create_object(&name("No Box")).unwrap();
    let id = send(&s, &[], &[to("No Box", Report::NonDelivery)]);
    let m = &mail_of(&s, "Tom Sawyer")[0];
    let old = items(&super::super::old::envelope(&s.dir.server, m, 0));
    assert_eq!(old.iter().map(|(k, _)| *k).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 6, 7]);
    assert_eq!(old[2].1, [0, 0, 0, 0], "the contents type of the message it is about, a standard one");
    let mut r = Reader::new(&old[5].1);
    assert_eq!((r.word().unwrap(), r.word().unwrap(), Name::read(&mut r).unwrap()), (1, 0, name("No Box")), "no mailbox is no such recipient");
    let about = items(r.rest());
    assert_eq!(about.iter().map(|(k, _)| *k).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    let words = super::super::message_id(&s.dir.server, id);
    assert_eq!(about[1].1, words.iter().flat_map(|w| w.to_be_bytes()).collect::<Vec<_>>());
    assert_eq!(Name::read(&mut Reader::new(&about[4].1)).unwrap(), name("Tom Sawyer"));
}

/// A damaged report item is sent back as it was, and shown to an old client
/// without a problem.
#[test]
fn a_report_with_a_damaged_item_is_returned_without_a_panic() {
    let s = service("route-fuzz");
    let mut n: u32 = 0x0BAD_CAFE;
    for len in 0..200u16 {
        let mut w = Writer::default();
        w.word(1).long(report::ITEM).word(len);
        for _ in 0..len {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            w.word((n >> 28) as u16);
        }
        let id = send(&s, &w.done(), &[to("Ghost", Report::NonDelivery), to("John Smith", Report::Never)]);
        let mut m = s.store.message(id).unwrap().unwrap();
        m.contents_type = heading::REPORT;
        super::super::old::envelope(&s.dir.server, &m, 0);
    }
}

/// Mail another Mail Service forwards keeps the postmark and message ID it
/// was posted with, for its readers and for the next server.
#[test]
fn forwarded_mail_keeps_its_postmark_and_message_id() {
    let s = service("route-origin");
    let there = name("Other Mail");
    let id = send(&s, &[], &[to("Ghost", Report::Never), to("John Smith", Report::Never)]);
    let mut m = s.store.message(id).unwrap().unwrap();
    m.posted -= 1000;
    m.id = 0x1234;
    let content: Vec<u8> = PARTS.iter().flat_map(|(_, b)| b.to_vec()).collect();
    let sent = super::super::envelope_items(&there, &m);
    s.accept_forwarded(&arrival(), &super::super::forward::stream(&there, &m, &[to("John Smith", Report::NonDelivery)], &content).into()).unwrap();
    // Sent again, as when its answer was lost, it is not put in twice.
    s.accept_forwarded(&arrival(), &super::super::forward::stream(&there, &m, &[to("John Smith", Report::NonDelivery)], &content).into()).unwrap();
    assert_eq!(mail_of(&s, "John Smith").len(), 2);
    assert_eq!(super::super::envelope_items(&s.dir.server, &mail_of(&s, "John Smith")[1])[..2], sent[..2]);
    m.id = 0x1235;
    let sent = super::super::envelope_items(&there, &m);
    let old = super::super::old::content(&s.dir.db, &m, PARTS.iter().map(|(_, b)| b.to_vec()).collect()).file;
    s.accept_forwarded_old(&arrival(), &super::super::forward::old_stream(&there, &m, &[to("John Smith", Report::NonDelivery)], &old).into()).unwrap();
    let got = mail_of(&s, "John Smith");
    assert_eq!(got.len(), 3);
    assert_eq!(super::super::envelope_items(&s.dir.server, &got[2])[..2], sent[..2]);
}

/// `FillInNewEnvelopeFields`: an old Mail Service's report is a message
/// with a TransportProblem; its other mail lets the contents come back.
#[test]
fn an_old_mail_services_problem_arrives_as_a_report() {
    let s = service("route-old-report");
    send(&s, &[], &[to("Ghost", Report::NonDelivery)]);
    let m = mail_of(&s, "Tom Sawyer").remove(0);
    let parts = (0..m.parts.len()).map(|n| s.store.part(&m, n).unwrap()).collect();
    let stream: crate::mail::Body = super::super::forward::old_stream(&s.dir.server, &m, &[to("John Smith", Report::Never)], &super::super::old::content(&s.dir.db, &m, parts).file).into();
    s.accept_forwarded_old(&arrival(), &stream).unwrap();
    let got = mail_of(&s, "John Smith").remove(0);
    assert_eq!(read_report(&got).1, Kind::Other { good: Vec::new(), bad: vec![(name("Ghost"), 0, 0)] });
    assert_eq!(return_to(&got), return_to(&m));
    let heading = crate::mail::format::Heading::decode(&s.store.part(&got, 0).unwrap());
    assert_eq!(heading.subject, "Undeliverable Mail");

    let id = send(&s, &[], &[to("John Smith", Report::Never)]);
    let m = s.store.message(id).unwrap().unwrap();
    let old = super::super::old::content(&s.dir.db, &m, PARTS.iter().map(|(_, b)| b.to_vec()).collect()).file;
    s.accept_forwarded_old(&arrival(), &super::super::forward::old_stream(&s.dir.server, &m, &[to("John Smith", Report::Never)], &old).into()).unwrap();
    let got = mail_of(&s, "John Smith").pop().unwrap();
    assert_eq!((got.contents_type, optional_item(&got.optional, report::TRANSPORT_OPTIONS)), (heading::STANDARD_MESSAGE, Some(vec![0, 1, 0, 1])));
}

/// A message's ID as the log has it.
fn id_of(s: &Service, m: &crate::mail::Message) -> String {
    log::id(&super::super::envelope_items(&s.dir.server, m)[1].1)
}

/// `LogInputProcessed`, `LogReturn`, `LogTimeout`: each message's way is in
/// the log by its message ID, while the service is logging.
#[test]
fn the_log_says_what_became_of_each_message() {
    let s = service("route-log");
    let lines = Lines::of(&s);
    let tom = name("Tom Sawyer");
    let mail = Mail { originator: Some(&tom), return_to: Some(&tom), contents_type: heading::STANDARD_MESSAGE, optional: &[], parts: &[(0, vec![0, 0].into())] };
    let id = s.router().post(mail, &[to("John Smith", Report::NonDelivery), to("Ghost", Report::NonDelivery)]).unwrap();
    let id = id_of(&s, &s.store.message(id).unwrap().unwrap());
    assert_eq!(id.split('-').count(), 5, "five words: {id}");
    let report = id_of(&s, &mail_of(&s, "Tom Sawyer")[0]);
    assert_eq!(
        lines.take(),
        [
            format!("Received  {id} sender: {tom}, 2 recipients, 2 bytes, priority: unspecified."),
            format!("Delivered {id} - 1 local, 1 bad"),
            format!("Returned {id} to {tom}: 0 good, 1 bad"),
            format!("Delivered {report} - 1 local"),
        ]
    );
    let nobody = Mail { return_to: None, ..mail };
    s.router().send(nobody, &[to("Ghost", Report::NonDelivery)]).unwrap();
    assert_eq!(lines.take().len(), 1, "only that it had a bad recipient");
    s.router().send(Mail { contents_type: heading::REPORT, ..nobody }, &[to("Ghost", Report::NonDelivery)]).unwrap();
    assert!(lines.take()[1].starts_with("Deleted dead letter: "), "a report, by its message ID");

    let far = Recipient { name: Name::new("Jim", "Far", "Away"), id: 9, report: Report::Never };
    let id = send(&s, &[], std::slice::from_ref(&far));
    let id = id_of(&s, &s.store.message(id).unwrap().unwrap());
    let later = crate::store::now_unix() + 97 * 3600;
    s.router().retry(&s.store.due_pending(later).unwrap()[0], later).unwrap();
    assert_eq!(lines.take(), [format!("Delivered {id} - 1 pending"), format!("Timeout on {id}, priority: unspecified")]);

    s.store.log.set_logging(false);
    send(&s, &[], &[to("John Smith", Report::Never)]);
    assert!(lines.take().is_empty(), "nothing while it is not logging");
}

/// `LogReceivedInternal`, `LogBad`: mail from another server is logged by
/// what its ForwardMessage said of it.
#[test]
fn the_log_says_what_other_mail_services_forward() {
    let s = service("route-log-in");
    let id = send(&s, &[], &[to("John Smith", Report::Never)]);
    let m = s.store.message(id).unwrap().unwrap();
    let content = PARTS.map(|(_, b)| b).concat();
    let stream: crate::mail::Body = super::super::forward::stream(&name("Elsewhere"), &m, &[to("John Smith", Report::NonDelivery)], &content).into();
    let lines = Lines::of(&s);
    s.accept_forwarded(&arrival(), &stream).unwrap();
    assert_eq!(lines.take()[0], "Received 10-1-2-3-4 from Elsewhere:Dunnock:Xerox: 6 bytes, priority: urgent");
    assert_eq!(s.accept_forwarded(&arrival(), &stream.slice(0, 9).unwrap()), Err(20));
    assert_eq!(lines.take(), ["Illegal mail input request from host Elsewhere:Dunnock:Xerox"]);
}

/// `CheckForDeliveryReport`, `GenerateReportForTooComplex`: an old Mail
/// Service is not sent a report of deliveries, and whoever sent a message
/// it can't be given hears reason 8.
#[test]
fn what_an_old_mail_service_has_no_form_for_goes_back_to_its_sender() {
    let s = service("route-complex");
    send(&s, &transport_options(true, true), &[to("John Smith", Report::All), to("Ghost", Report::NonDelivery)]);
    let reports = mail_of(&s, "Tom Sawyer");
    let old = super::super::old::reports_deliveries;
    assert_eq!((old(&reports[0]), old(&reports[1])), (true, false), "of John's delivery, and of the ghost");
    let m = &mail_of(&s, "John Smith")[0];
    assert!(!old(m));
    s.router().give_up(m, &[to("John Smith", Report::NonDelivery)], Reason::TooComplex).unwrap();
    let got = mail_of(&s, "Tom Sawyer").pop().unwrap();
    assert_eq!(read_report(&got).1, Kind::Other { good: Vec::new(), bad: vec![(name("John Smith"), 5, 8)] });
}

/// `EncodeReport` quotes the envelope without the internal items, which a
/// poster may have given.
#[test]
fn a_report_quotes_no_items_that_are_only_for_mail_services() {
    let m = crate::mail::Message { clock_offset: 0, id: 1, posted: 0, originator: name("Tom Sawyer").to_string(), contents_type: 4, optional: super::super::sequence(&[7, 8, 12, 14].map(|kind| (kind, vec![0, 0]))), parts: Vec::new() };
    let quoted = super::super::quoted_envelope(&name("Mail"), &m);
    let kinds: Vec<u32> = items(&quoted).into_iter().map(|(kind, _)| kind).collect();
    assert_eq!(kinds, [0, 1, 2, 3, 4, 5, 14]);
}
