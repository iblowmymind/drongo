use super::super::imap::tests::{connect, letter, Provider, NOON};
use super::super::smtp::tests::{heard, script};
use super::super::{Link, Server as At};
use super::*;
use crate::mail::routing::Report;
use crate::mail::format::note_text;
use crate::prefix::Prefix;
use std::sync::Mutex;

const TOM: &str = "Tom:Drongo:Xerox";
const EVE: &str = "Eve:Drongo:Xerox";

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-internet-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let s = Server::start(p).unwrap();
    for n in [TOM, EVE] {
        s.chs.create_object(&Name::parse(n, &Name::default())).unwrap();
        s.mail.add_mailbox(n).unwrap();
    }
    s.mail.allow_internet(true).unwrap();
    s
}

fn link_to(s: &Server, inbox: Inbox, found: &[u32]) -> Account {
    let at = super::super::Provider { read: At::new("mail.example.com", 993), send: At::new("mail.example.com", 465) };
    let l = Link { address: "tom@example.com".into(), login: "tom".into(), password: "secret".into(), at, days: 30 };
    s.mail.keep_account(&s.prefix.sealer, TOM, &l, inbox, NOON - 30 * super::super::DAY, found).unwrap();
    s.mail.account(TOM).unwrap().unwrap()
}

/// Tom's account, linked when the provider's Inbox was empty.
fn linked(tag: &str) -> (Arc<Server>, Account) {
    let s = server(tag);
    let a = link_to(&s, Inbox { validity: 7, next: 1 }, &[]);
    (s, a)
}

fn again(s: &Server) -> Account {
    s.mail.account(TOM).unwrap().unwrap()
}

fn look(s: &Server, p: &Arc<Mutex<Provider>>, breaks_after: usize) -> imap::Result<()> {
    let a = again(s);
    let mut c = connect(p, breaks_after);
    bring(s, &a, &mut c)?;
    mark(s, &a, &mut c)
}

fn subjects(s: &Server) -> Vec<String> {
    s.mail.deliveries(TOM).unwrap().iter().map(|d| Heading::decode(&s.mail.part(&d.message, 0).unwrap()).subject).collect()
}

fn notes(s: &Server, mailbox: &str) -> Vec<String> {
    s.mail.deliveries(mailbox).unwrap().iter().map(|d| d.message.parts.iter().position(|(k, _)| *k == heading::MULTINATIONAL_NOTE).map_or(String::new(), |n| note_text(&s.mail.part(&d.message, n).unwrap()))).collect()
}

fn flags(p: &Arc<Mutex<Provider>>) -> Vec<Vec<&'static str>> {
    p.lock().unwrap().mail.iter().map(|k| k.flags.clone()).collect()
}

/// What the owner asked for: New Mail takes mail off Drongo, never off the
/// provider, and none comes twice.
#[test]
fn mail_comes_once_and_stays_at_the_provider_when_it_is_deleted_here() {
    let (s, _) = linked("once");
    let p = Provider::with(3);
    let before = p.lock().unwrap().mail.clone();
    look(&s, &p, usize::MAX).unwrap();
    assert_eq!(subjects(&s), ["Letter 1", "Letter 2", "Letter 3"]);
    assert_eq!(s.mail.deliveries(TOM).unwrap()[0].message.posted, NOON, "dated when the provider had it");
    assert_eq!(p.lock().unwrap().mail, before, "copied in, they are still unread there");
    look(&s, &p, usize::MAX).unwrap();
    assert_eq!(subjects(&s).len(), 3);
    // New Mail: read, then deleted here.
    let first = s.mail.deliveries(TOM).unwrap()[0].index;
    s.mail.set_status(TOM, first, None, true).unwrap();
    s.mail.delete(TOM, first, first).unwrap();
    look(&s, &p, usize::MAX).unwrap();
    look(&s, &p, usize::MAX).unwrap();
    assert_eq!(subjects(&s), ["Letter 2", "Letter 3"]);
    assert_eq!(flags(&p), [vec!["\\Seen"], vec![], vec![]]);
    let now = p.lock().unwrap().mail.clone();
    assert!(now.iter().zip(&before).all(|(a, b)| (a.uid, &a.raw) == (b.uid, &b.raw)) && now.len() == 3);
}

/// The line can break after any byte: what came is in the mailbox once,
/// and the rest comes the next time.
#[test]
fn a_connection_that_breaks_anywhere_neither_loses_nor_doubles_mail() {
    let (s, _) = linked("breaks");
    let p = Provider::with(0);
    let (mut n, mut uid) = (0, 0);
    loop {
        uid += 1;
        p.lock().unwrap().receive(uid, letter(uid, ""));
        let whole = look(&s, &p, n).is_ok();
        look(&s, &p, usize::MAX).unwrap();
        let want: Vec<String> = (1..=uid).map(|u| format!("Letter {u}")).collect();
        let mut got = subjects(&s);
        got.sort_by_key(|g| g[7..].parse::<u32>().unwrap());
        assert_eq!(got, want, "broken after {n} bytes");
        if whole {
            break;
        }
        n += 13;
    }
    assert!(n > 500);
}

/// RFC 3501: with a new UIDVALIDITY every number is another message.
#[test]
fn mail_the_provider_numbers_anew_does_not_come_again_and_marks_hit_the_right_message() {
    let (s, _) = linked("anew");
    let p = Provider::with(3);
    look(&s, &p, usize::MAX).unwrap();
    let first = s.mail.deliveries(TOM).unwrap()[0].index;
    s.mail.set_status(TOM, first, None, true).unwrap();
    {
        let mut p = p.lock().unwrap();
        p.validity = 8;
        p.mail.reverse();
        p.mail.iter_mut().zip(1..).for_each(|(k, n)| k.uid = n);
        p.receive(4, letter(4, ""));
        p.said.clear();
    }
    look(&s, &p, usize::MAX).unwrap();
    look(&s, &p, usize::MAX).unwrap();
    assert_eq!(subjects(&s), ["Letter 1", "Letter 2", "Letter 3", "Letter 4"]);
    assert_eq!(flags(&p), [vec![], vec![], vec!["\\Seen"], vec![]], "Letter 1 is number 3 now");
    let stores = p.lock().unwrap().said.iter().filter(|c| c.contains("STORE")).count();
    assert_eq!(stores, 1);
}

/// The number is right but another message has it: nothing is marked.
#[test]
fn a_mark_is_not_made_on_a_message_that_is_not_the_one() {
    let (s, _) = linked("other");
    let p = Provider::with(1);
    look(&s, &p, usize::MAX).unwrap();
    let first = s.mail.deliveries(TOM).unwrap()[0].index;
    s.mail.set_status(TOM, first, None, true).unwrap();
    p.lock().unwrap().mail[0].raw = letter(9, "");
    look(&s, &p, usize::MAX).unwrap();
    assert_eq!(flags(&p), [Vec::<&str>::new()]);
}

#[test]
fn a_message_the_provider_cannot_give_does_not_hold_up_the_others_and_is_told_of() {
    let (s, _) = linked("broken");
    let p = Provider::with(3);
    p.lock().unwrap().broken = vec![2];
    for _ in 0..8 {
        look(&s, &p, usize::MAX).unwrap();
    }
    assert_eq!(subjects(&s), ["Letter 1", "Letter 3", "Letter 2"]);
    assert!(notes(&s, TOM)[2].contains("could not be fetched.  It is still at tom@example.com."));
    let last = s.mail.deliveries(TOM).unwrap()[2].index;
    s.mail.set_status(TOM, last, None, true).unwrap();
    look(&s, &p, usize::MAX).unwrap();
    assert_eq!(flags(&p)[1], Vec::<&str>::new(), "nobody has read it");
}

#[test]
fn a_message_opened_in_a_browser_is_marked_as_read_at_the_provider() {
    let (s, _) = linked("opened");
    let p = Provider::with(2);
    look(&s, &p, usize::MAX).unwrap();
    let last = s.mail.deliveries(TOM).unwrap()[1].index;
    s.mail.note_opened(TOM, last).unwrap();
    look(&s, &p, usize::MAX).unwrap();
    assert_eq!(flags(&p), [vec![], vec!["\\Seen"]]);
}

/// One that lost letters here stays unread at the provider.
#[test]
fn a_message_that_did_not_come_whole_is_not_marked_as_read() {
    let (s, _) = linked("whole");
    let p = Provider::with(0);
    p.lock().unwrap().receive(1, "From: a@example.org\r\nSubject: x\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nこんにちは\r\n".as_bytes().to_vec());
    look(&s, &p, usize::MAX).unwrap();
    let first = s.mail.deliveries(TOM).unwrap()[0].index;
    s.mail.set_status(TOM, first, None, true).unwrap();
    look(&s, &p, usize::MAX).unwrap();
    assert_eq!(flags(&p), [Vec::<&str>::new()]);
}

#[test]
fn a_full_mailbox_leaves_mail_at_the_provider_until_there_is_room() {
    let (s, _) = linked("full");
    let p = Provider::with(2);
    s.mail.delete_mailbox(EVE).unwrap();
    {
        let c = s.mail.db.lock();
        c.execute("INSERT INTO messages (id, originator, contents_type, posted, optional, parts) SELECT 1000000, '', 4, 0, x'', ''", []).unwrap_or(0);
    }
    s.mail.post(TOM, 4, &[], &[], &[TOM.into()]).unwrap();
    let id = s.mail.deliveries(TOM).unwrap()[0].message.id;
    s.mail.db.lock().execute("WITH RECURSIVE n(i) AS (SELECT 100000 UNION ALL SELECT i + 1 FROM n LIMIT ?1) INSERT INTO deliveries (mailbox, idx, message) SELECT ?2, i, ?3 FROM n", rusqlite::params![crate::mail::MAX_MESSAGES as i64 - 1, TOM, id]).unwrap();
    for _ in 0..15 {
        assert!(matches!(look(&s, &p, usize::MAX), Err(imap::Failure::Here(_))));
    }
    s.mail.db.lock().execute("DELETE FROM deliveries", []).unwrap();
    look(&s, &p, usize::MAX).unwrap();
    assert_eq!(subjects(&s), ["Letter 1", "Letter 2"], "themselves, not word that they could not be fetched");
}

/// Unlinking says nothing to the provider, and linking again does not bring
/// the same mail.
#[test]
fn an_account_linked_again_goes_on_where_it_was() {
    let (s, _) = linked("again");
    let p = Provider::with(2);
    look(&s, &p, usize::MAX).unwrap();
    assert!(s.mail.unlink(TOM).unwrap());
    assert_eq!(s.mail.db.lock().query_row("SELECT COUNT(*) FROM internet_accounts", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    p.lock().unwrap().receive(3, letter(3, ""));
    link_to(&s, Inbox { validity: 7, next: 4 }, &[1, 2, 3]);
    look(&s, &p, usize::MAX).unwrap();
    assert_eq!(subjects(&s), ["Letter 1", "Letter 2", "Letter 3"]);
}

#[test]
fn a_password_is_not_kept_as_it_was_typed() {
    let (s, a) = linked("sealed");
    let kept: Vec<u8> = s.mail.db.lock().query_row("SELECT password FROM internet_accounts", [], |r| r.get(0)).unwrap();
    assert!(!kept.windows(6).any(|w| w == b"secret"));
    assert_eq!(s.mail.password(&s.prefix.sealer, &a).as_deref(), Some("secret"));
    assert!(!format!("{a:?}").contains("secret"));
}

fn at(address: &str) -> Recipient {
    Recipient { name: Name::new(address, "Drongo", "Xerox"), id: 1, report: Report::NonDelivery }
}

fn post(s: &Server, from: &str, subject: &str, to: &[Recipient]) -> i64 {
    let here = Name::parse(&s.name(), &Name::default());
    let from = Name::parse(from, &Name::default());
    let h = Heading { originator: Some(from.to_string()), to: to.iter().map(|r| r.name.to_string()).collect(), subject: subject.into(), ..Heading::default() };
    let parts = [(heading::HEADING_PART, h.encode().into()), (heading::MULTINATIONAL_NOTE, crate::mail::format::note("Hello\r.\rBye").into())];
    let r = Router { store: &s.mail, db: &s.chs, here: &here, network: None };
    r.post(crate::xns::mail::routing::Mail { originator: Some(&from), return_to: Some(&from), contents_type: heading::STANDARD_MESSAGE, optional: &[0, 0], parts: &parts }, to).unwrap()
}

const GO: &str = "250 Ok\r\n250 Ok\r\n354 Go\r\n250 Mine\r\n";

/// Hand over what waits of Tom's to a server that says this; what it heard.
fn hand(s: &Server, says: &str) -> String {
    let now = now_unix();
    let l = s.mail.leaving(TOM, false, now).unwrap().remove(0);
    let mut c = script(says);
    hand_over(s, &again(s), &l, &mut c, now).unwrap();
    heard(c)
}

#[test]
fn a_reply_goes_out_in_its_conversation_and_marks_the_original_as_answered() {
    let (s, _) = linked("reply");
    let p = Provider::with(2);
    look(&s, &p, usize::MAX).unwrap();
    post(&s, TOM, "Re: Letter 2", &[at("ann@example.org")]);
    let said = hand(&s, GO);
    assert!(said.starts_with("MAIL FROM:<tom@example.com>\r\nRCPT TO:<ann@example.org>\r\nDATA\r\n"), "{said}");
    for has in ["In-Reply-To: <2@example.org>", "References: <2@example.org>", "Subject: Re: Letter 2", "ann@example.org", "Hello\r\n..\r\nBye"] {
        assert!(said.contains(has), "{has} in {said}");
    }
    assert_eq!(s.mail.internet_queue_length(), 0);
    look(&s, &p, usize::MAX).unwrap();
    assert_eq!(flags(&p), [vec![], vec!["\\Answered"]]);
}

/// The answer to the last line never came: it is not sent again, and its
/// sender is told.
#[test]
fn a_message_that_may_have_gone_is_not_sent_again_and_its_sender_is_told() {
    let (s, _) = linked("unsure");
    post(&s, TOM, "Hi", &[at("ann@example.org")]);
    hand(&s, "250 Ok\r\n250 Ok\r\n354 Go\r\n");
    assert_eq!(s.mail.leaving(TOM, false, i64::MAX).unwrap().len(), 0);
    send_waiting(&s, TOM, now_unix());
    let told = notes(&s, TOM);
    assert!(told.len() == 1 && told[0].contains("It may or may not have gone.  It was not sent again."), "{told:?}");
    assert_eq!(s.mail.internet_queue_length(), 0);
}

/// Up to there it certainly did not go, and waits.
#[test]
fn a_message_that_did_not_go_waits_and_goes_once() {
    let (s, _) = linked("waits");
    post(&s, TOM, "Hi", &[at("ann@example.org")]);
    for says in ["", "250 Ok\r\n", "451 Busy\r\n", "250 Ok\r\n250 Ok\r\n", "250 Ok\r\n250 Ok\r\n354 Go\r\n451 Later\r\n"] {
        hand(&s, says);
        assert_eq!(s.mail.internet_queue_length(), 1, "{says}");
        assert!(s.mail.leaving(TOM, false, now_unix()).unwrap().is_empty(), "not at once");
        s.mail.db.lock().execute("UPDATE internet_queue SET due = 0", []).unwrap();
    }
    hand(&s, GO);
    assert_eq!((s.mail.internet_queue_length(), notes(&s, TOM).len()), (0, 0));
}

#[test]
fn an_address_the_server_refuses_is_reported_and_the_others_get_the_message() {
    let (s, _) = linked("refused");
    post(&s, TOM, "Hi", &[at("ann@example.org"), at("nobody@example.org")]);
    let said = hand(&s, "250 Ok\r\n250 Ok\r\n550 Who\r\n354 Go\r\n250 Mine\r\n");
    assert!(said.contains("DATA"));
    assert_eq!(s.mail.internet_queue_length(), 0);
    let got = s.mail.deliveries(TOM).unwrap();
    assert_eq!((got.len(), got[0].message.contents_type), (1, heading::REPORT));
}

/// Only what a user with an account posted here goes out.
#[test]
fn nobody_can_send_mail_to_the_internet_through_someone_elses_account_or_this_server() {
    let (s, _) = linked("relay");
    let here = Name::parse(&s.name(), &Name::default());
    let r = Router { store: &s.mail, db: &s.chs, here: &here, network: None };
    let tom = Name::parse(TOM, &Name::default());
    let out = at("ann@example.org");
    assert!(s.mail.may_send_out(TOM));
    assert!(!s.mail.may_send_out(EVE));
    post(&s, EVE, "Hi", std::slice::from_ref(&out));
    // As from another server, with Tom's name on it.
    let mail = crate::xns::mail::routing::Mail { originator: Some(&tom), return_to: Some(&tom), contents_type: heading::STANDARD_MESSAGE, optional: &[0, 0], parts: &[(heading::HEADING_PART, vec![0, 0].into())] };
    r.send(mail, std::slice::from_ref(&out)).unwrap();
    assert_eq!(s.mail.internet_queue_length(), 0);
    s.mail.allow_internet(false).unwrap();
    assert!(!s.mail.may_send_out(TOM), "it is off");
}

/// After a crash or a restored backup the queue is as `sending` left it.
#[test]
fn what_waited_in_a_backup_is_not_sent_a_second_time() {
    let (s, _) = linked("restored");
    post(&s, TOM, "Hi", &[at("ann@example.org")]);
    s.mail.db.lock().execute("INSERT INTO meta (key, value) VALUES ('restored', '1')", []).unwrap();
    s.mail.after_restore().unwrap();
    assert!(s.mail.leaving(TOM, false, i64::MAX).unwrap().is_empty());
    assert_eq!(s.mail.leaving(TOM, true, i64::MAX).unwrap().len(), 1);
}

#[test]
fn a_user_whose_entry_has_the_very_name_gets_the_mail_here() {
    let (s, _) = linked("local");
    let odd = Name::new("ann@example.org", "Drongo", "Xerox");
    s.chs.create_object(&odd).unwrap();
    s.mail.add_mailbox(&odd.to_string()).unwrap();
    post(&s, TOM, "Hi", &[at("ann@example.org")]);
    assert_eq!(s.mail.internet_queue_length(), 0);
    assert_eq!(notes(&s, &odd.to_string()).len(), 1);
}
