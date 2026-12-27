use super::*;
use crate::mail::forward::Contact;
use crate::mail::policy::Refusal;
use crate::mail::routing::{Destination, Recipient, Report};
use crate::mail::sessions::Session;
use crate::xns::mail::tests::{returned, service, Lines};
use std::sync::Arc;

/// A call by `user` with strong credentials to this server, as a tool
/// makes it.  Tom Sawyer administers the domain; John Smith does not.
fn call(s: &Arc<Service>, user: &str, procedure: u16, args: impl FnOnce(&mut Writer)) -> Outcome {
    call_in(2, s, user, procedure, args)
}

fn call_in(version: u16, s: &Arc<Service>, user: &str, procedure: u16, args: impl FnOnce(&mut Writer)) -> Outcome {
    let me = Name::new(user, "Dunnock", "Xerox");
    let mut w = Writer::default();
    w.bytes(&authentication::own_credentials(&s.dir.db, &me, &s.dir.server, s.dir.address.host, s.dir.clock_offset).unwrap());
    args(&mut w);
    s.call_netmgt(version, procedure, &w.done())
}

fn tom(s: &Arc<Service>, procedure: u16, args: impl FnOnce(&mut Writer)) -> Vec<u8> {
    returned(call(s, "Tom Sawyer", procedure, args))
}

fn name(n: &str) -> Name {
    Name::new(n, "Dunnock", "Xerox")
}

const TOM: &str = "Tom Sawyer:Dunnock:Xerox";
const JOHN: &str = "John Smith:Dunnock:Xerox";

#[test]
fn only_an_administrator_with_strong_credentials_manages_the_mail_service() {
    let s = service("netmgt-who");
    Lines::of(&s);
    s.store.log.set_logging(false);
    let mut w = Writer::default();
    crate::xns::clearinghouse::tests::agent(&mut w, "Tom Sawyer", "fence");
    assert_eq!(s.call_netmgt(2, 10, &w.done()), fail(9), "simple credentials");
    assert_eq!(call(&s, "John Smith", 10, |_| ()), fail(10), "not an administrator");
    assert_eq!(tom(&s, 10, |_| ()), [0, 0], "logging is off");
    assert_eq!(s.call_netmgt(3, 9, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 1, high: 2 }));
    assert_eq!(call(&s, "Tom Sawyer", 13, |_| ()), Outcome::Reject(Reject::NoSuchProcedure));
    assert_eq!(s.call_netmgt(2, 0, &[0, 1]), Outcome::Reject(Reject::InvalidArguments));
}

#[test]
fn get_mailboxes_lists_those_after_a_name_with_their_messages_and_pages() {
    let s = service("netmgt-list");
    s.store.post(TOM, 0, &[0, 0], &[(1, vec![0; 2000].into())], &[JOHN.into()]).unwrap();
    let list = |after: &str, sizes: bool| {
        tom(&s, 0, |w| {
            name("*").write(w);
            name(after).write(w);
            w.bool(sizes);
        })
    };
    let both = list("", true);
    let r = &mut Reader::new(&both);
    assert_eq!(r.word().unwrap(), 2);
    assert!(Name::read(r).unwrap().same(&name("John Smith")));
    assert_eq!((r.word().unwrap(), r.long().unwrap()), (1, 3), "one message, three whole pages");
    assert!(Name::read(r).unwrap().same(&name("Tom Sawyer")));
    assert_eq!((r.word().unwrap(), r.long().unwrap(), r.bool().unwrap()), (0, 0, false), "and no more");
    let rest = list("John Smith", false);
    let r = &mut Reader::new(&rest);
    assert_eq!(r.word().unwrap(), 1);
    assert!(Name::read(r).unwrap().same(&name("Tom Sawyer")));
    assert_eq!((r.word().unwrap(), r.long().unwrap()), (0, SIZE_UNKNOWN), "sizes were not asked for");
}

/// Services 5.0's `MSNetMgtCourierImpl` exports version 1 alone.
#[test]
fn version_1_lists_mailboxes_without_sizes_and_statistics_without_a_release() {
    let s = service("netmgt-one");
    s.store.post(TOM, 0, &[0, 0], &[(1, vec![0; 2000].into())], &[JOHN.into()]).unwrap();
    let tom = |procedure, args: &dyn Fn(&mut Writer)| returned(call_in(1, &s, "Tom Sawyer", procedure, |w| args(w)));
    let both = tom(0, &|w| {
        name("*").write(w);
        name("").write(w);
    });
    let r = &mut Reader::new(&both);
    assert_eq!(r.word().unwrap(), 2);
    assert!(Name::read(r).unwrap().same(&name("John Smith")));
    assert_eq!(r.word().unwrap(), 1, "one message");
    assert!(Name::read(r).unwrap().same(&name("Tom Sawyer")));
    assert_eq!((r.word().unwrap(), r.bool().unwrap(), r.rest()), (0, false, &[][..]));
    let figures = tom(4, &|_| ());
    let count = usize::from(u16::from_be_bytes([figures[0], figures[1]]));
    assert_eq!(figures.len(), 2 + 18 * count, "nine words each and no more");
    assert_eq!(call_in(1, &s, "John Smith", 4, |_| ()), fail(10), "not an administrator");
    assert_eq!(call_in(1, &s, "Tom Sawyer", 10, |_| ()), Outcome::Reject(Reject::NoSuchProcedure));
}

#[test]
fn get_mailboxes_says_there_are_more_after_a_hundred() {
    let s = service("netmgt-more");
    for i in 0..120 {
        s.store.add_mailbox(&format!("User {i:03}:Dunnock:Xerox")).unwrap();
    }
    let b = tom(&s, 0, |w| {
        name("User*").write(w);
        name("").write(w);
        w.bool(false);
    });
    assert_eq!((&b[..2], &b[b.len() - 2..]), (&[0u8, 100][..], &[0u8, 1][..]));
}

#[test]
fn set_policy_closes_the_operation_whose_key_get_policy_controls_gave() {
    let s = service("netmgt-policy");
    let set = |k: u16, allowed: bool, limit: u16| {
        call(&s, "Tom Sawyer", 11, |w| {
            w.word(k).bool(allowed).word(limit).word(0).word(0).long(0).long(0);
        })
    };
    assert_eq!(set(408, true, 2), Outcome::Return(Vec::new()));
    assert_eq!((s.store.policy.read(Op::Logon).allowed, s.store.policy.read(Op::Logon).limit), (true, 2));
    let b = tom(&s, 2, |_| ());
    let r = &mut Reader::new(&b);
    let rows: Vec<(u16, bool, u16)> = (0..r.word().unwrap())
        .map(|_| {
            let row = (r.word().unwrap(), r.bool().unwrap(), r.word().unwrap());
            for _ in 0..6 {
                r.word().unwrap();
            }
            row
        })
        .collect();
    assert_eq!(rows.len(), 32);
    assert_eq!((rows[0], rows[7].0, rows[10], rows[22].0, rows[26].0), ((400, true, 25), 426, (408, true, 2), 420, 422));
    assert!(r.rest().is_empty());
    assert_eq!(set(408, true, 128), Outcome::Reject(Reject::InvalidArguments), "at most 127");
    assert_eq!(set(431, true, 1), Outcome::Reject(Reject::InvalidArguments), "no such operation");
    // Closing everything leaves the way to open it again.
    assert_eq!(set(400, false, 25), Outcome::Return(Vec::new()));
    assert_eq!(call(&s, "Tom Sawyer", 1, |_| ()), fail(0), "closed");
    assert_eq!(set(400, true, 25), Outcome::Return(Vec::new()));
    assert_eq!(tom(&s, 1, |_| ()).len(), 2 + 9 * 14);
}

#[test]
fn every_operation_has_its_own_key() {
    let keys: std::collections::BTreeSet<u16> = Op::ALL.into_iter().map(key).collect();
    assert_eq!(keys.len(), Op::ALL.len());
}

#[test]
fn create_and_delete_mailbox_answer_what_stood_in_the_way() {
    let s = service("netmgt-mailbox");
    let create = |who: &str, user: &str, move_it: bool| {
        returned(call(&s, who, 6, |w| {
            name(user).write(w);
            w.bool(move_it);
        }))
    };
    let delete = |user: &str, only_if_empty: bool| {
        tom(&s, 7, |w| {
            name(user).write(w);
            w.bool(only_if_empty);
        })
    };
    assert_eq!(create("Tom Sawyer", "John Smith", false), [0, 0], "it has one");
    s.store.post(TOM, 0, &[0, 0], &[(1, vec![0; 20].into())], &[JOHN.into()]).unwrap();
    assert_eq!(delete("John Smith", true), [0, 3], "not empty");
    assert_eq!(delete("John Smith", false), [0, 0]);
    assert!(!s.store.has_mailbox(JOHN));
    assert_eq!(delete("John Smith", false), [0, 4], "no such mailbox");
    assert_eq!(create("John Smith", "John Smith", false), [0, 3], "no rights");
    assert_eq!(create("Tom Sawyer", "Huck Finn", false), [0, 4], "no such user");
    let mut item = Writer::default();
    item.long(1).word(1);
    name("Elsewhere").write(&mut item);
    let item: Vec<u16> = item.done().chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
    s.dir.db.set_item(&name("John Smith"), property::MAILBOXES, &item).unwrap();
    assert_eq!(create("Tom Sawyer", "John Smith", false), [0, 1], "it is on another server");
    assert_eq!(create("Tom Sawyer", "John Smith", true), [0, 0], "moved here");
    assert!(s.store.has_mailbox(JOHN));
    assert!(s.router().first_server(&name("John Smith")).unwrap().same(&s.dir.server));
}

#[test]
fn a_mailbox_in_use_gives_no_size() {
    let s = service("netmgt-in-use");
    let running = s.store.policy.begin(Op::Logon).unwrap();
    s.store.sessions.open(Session::Inbasket { mailbox: JOHN.into(), deleted: Default::default() }, name("John Smith"), running).unwrap();
    let b = tom(&s, 0, |w| {
        name("John Smith").write(w);
        name("").write(w);
        w.bool(true);
    });
    assert_eq!(b[b.len() - 6..b.len() - 2], [0xff; 4]);
}

#[test]
fn the_other_servers_the_statistics_and_the_processes_are_told() {
    let s = service("netmgt-rest");
    Lines::of(&s);
    s.store.log.set_logging(false);
    s.store.heard_from("There:Dunnock:Xerox", Contact::Down);
    let b = tom(&s, 3, |_| ());
    assert_eq!((&b[..2], &b[b.len() - 2..]), (&[0u8, 1][..], &[0u8, 1][..]), "one, down");
    s.store.post(TOM, 0, &[0, 0], &[(1, vec![0; 20].into())], &[JOHN.into()]).unwrap();
    s.store.stats.routed(3, 2);
    s.store.stats.queues(0, 5, 6, 0);
    let b = tom(&s, 4, |_| ());
    let r = &mut Reader::new(&b);
    let rows: std::collections::BTreeMap<u16, (bool, bool, u32)> = (0..r.word().unwrap())
        .map(|_| {
            let (k, percent, count) = (r.word().unwrap(), r.bool().unwrap(), r.bool().unwrap());
            r.long().unwrap();
            r.long().unwrap();
            (k, (percent, count, r.long().unwrap()))
        })
        .collect();
    assert_eq!(r.string().unwrap(), "12.2");
    assert_eq!((rows[&105], rows[&106], rows[&107]), ((false, true, 1), (false, false, 2), (false, true, 1)));
    assert_eq!((rows[&203], rows[&204]), ((false, true, 3), (false, true, 2)), "sent on, and bad");
    assert_eq!([110, 111, 112, 101, 103, 104].map(|k| rows[&k].2), [5, 0, 6, 5, 0, 6], "forward, input and pending queue");
    assert_eq!((rows[&60_000].2, rows[&60_001].2, rows[&61_001].2, rows.contains_key(&61_016)), (1, 1, 1, true));
    let b = tom(&s, 5, |_| ());
    assert_eq!(&b[..8], &[0, 10, 2, 38, 0, 0, 0, 100], "every message is 0-1 pages long");
    let wake = |k: u16| tom(&s, 8, |w| {
        w.word(k);
    });
    assert_eq!((wake(425), wake(400)), (vec![0, 1], vec![0, 0]));
    assert_eq!(s.store.backup_due(0, 0), Some(crate::mail::backup::Why::Forced), "a backup was asked for");
    assert_eq!(s.store.backup_due(0, 0), None, "once");
    assert!(tom(&s, 9, |w| {
        w.bool(true);
    })
    .is_empty());
    assert_eq!(tom(&s, 10, |_| ()), [0, 1]);
    assert!(tom(&s, 12, |w| {
        w.word(3);
    })
    .is_empty());
    assert_eq!(s.store.policy.begin(Op::Statistics).err(), None::<Refusal>, "each call's operation ended");
    assert_eq!(s.store.policy.read(Op::Statistics).current, 0);
}

/// `MailboxMgrImpl.LogMailboxChange`.
#[test]
fn the_log_tells_when_a_mailbox_is_made_goes_and_is_gone() {
    use crate::mail::registration::{empty, Left};
    let s = service("netmgt-log");
    let lines = Lines::of(&s);
    let (here, john) = (&s.dir.server, name("John Smith"));
    empty(&s.store, here, &john, &Left::Lost).unwrap();
    assert_eq!(lines.take(), [format!("Destroyed mailbox {JOHN}"), format!("Removed mailbox {JOHN}")]);
    empty(&s.store, here, &john, &Left::Lost).unwrap();
    assert_eq!(lines.take(), [""; 0], "it is gone already");
    assert!(s.store.add_mailbox(JOHN).unwrap());
    assert!(!s.store.add_mailbox(JOHN).unwrap());
    assert_eq!(lines.take(), [format!("Created mailbox {JOHN}")]);
    empty(&s.store, here, &john, &Left::Forwarded(name("There"))).unwrap();
    assert_eq!(lines.take(), [format!("Remailed mailbox {JOHN}"), format!("Removed mailbox {JOHN}")]);
}

/// `NetMgtFlushCHUpdates`: only what Clearinghouse servers mailed each
/// other goes, and only from the queue asked for.
#[test]
fn clearinghouse_updates_are_taken_off_the_queue_asked_for() {
    let s = service("netmgt-flush");
    let update = |n: &str| Recipient { name: Name::new(n, "CHServers", "CHServers"), id: 0, report: Report::NonDelivery };
    let person = Recipient { name: name("Ghost"), id: 1, report: Report::NonDelivery };
    let id = s.store.post(TOM, 0, &[0, 0], &[(1, vec![0; 20].into())], &[JOHN.into()]).unwrap();
    let m = s.store.message(id).unwrap().unwrap();
    let there = |to: Recipient| Destination::Elsewhere { server: "There:Dunnock:Xerox".into(), to };
    s.store.place(&m, &[there(update("One")), Destination::Pending(update("Two")), Destination::Pending(person.clone())]).unwrap();
    let flush = |queue: u16| {
        tom(&s, 12, |w| {
            w.word(queue);
        })
    };
    assert!(flush(1).is_empty());
    assert_eq!((s.store.forward_queue_length(), s.store.due_pending(i64::MAX).unwrap()[0].recipients.len()), (1, 2), "nothing waits to be read");
    flush(0);
    assert_eq!((s.store.forward_queue_length(), s.store.due_pending(i64::MAX).unwrap()[0].recipients.len()), (0, 2));
    flush(3);
    assert_eq!(s.store.due_pending(i64::MAX).unwrap()[0].recipients, [person]);
    assert_eq!(call(&s, "Tom Sawyer", 12, |w| {
        w.word(4);
    }), Outcome::Reject(Reject::InvalidArguments));
}
