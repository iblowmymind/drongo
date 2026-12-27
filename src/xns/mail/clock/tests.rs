use super::*;
use crate::chs::Name;
use crate::xns::clearinghouse::tests::agent;
use crate::xns::courier::{Outcome, Writer};
use crate::xns::filing::attributes::{long_value, string_value, write_sequence, Attribute, CREATED_ON, NAME};
use crate::xns::mail::tests::{end_post, post_part, returned, service, session_of};
use crate::xns::Directory;
use std::sync::Arc;

/// 28 years, as the Star of these tests is set back.
const YEARS: i64 = 10_227 * 86_400;
const STAR: Shift = Shift::seconds(-YEARS);
/// 14 June 1997 and 2025, in seconds since 1901.
const IN_1997: u32 = 866_246_400 + 2_177_452_800;
const IN_2025: u32 = IN_1997 + YEARS as u32;
const MAILBOX: &str = "John Smith:Dunnock:Xerox";

fn star(s: &Arc<Service>) -> Arc<Service> {
    s.for_caller(&Arc::new(Directory { shift: STAR, ..Directory::clone(&s.dir) }))
}

fn items(all: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(all.len() as u16);
    for (kind, v) in all {
        w.long(*kind).word((v.len() / 2) as u16).bytes(v);
    }
    w.done()
}

fn postmark(t: u32) -> (u32, Vec<u8>) {
    let mut w = Writer::default();
    // An RName that is a Clearinghouse name.
    w.word(0);
    Name::new("Post", "Dunnock", "Xerox").write(&mut w);
    (POSTMARK, w.long(t).done())
}

/// A heading that expires at `t`, with a message forwarded in it that was
/// posted at `t` and expired then.
fn heading(t: u32) -> Vec<u8> {
    let expires = (HEADING_TIMES[0], t.to_be_bytes().to_vec());
    let mut f = Writer::default();
    f.word(1).bytes(&items(&[postmark(t)])).bytes(&items(std::slice::from_ref(&expires))).word(1).word(1).word(0);
    items(&[(HEADING_TIMES[1], t.to_be_bytes().to_vec()), expires, (FORWARDED_HEADINGS, f.done()), (99, t.to_be_bytes().to_vec())])
}

/// A file of `t` as Filing serializes it, holding `t` as its text.
fn file(t: u32) -> Vec<u8> {
    let mut w = Writer::default();
    w.long(3);
    write_sequence(&mut w, &[Attribute { kind: NAME, value: string_value(b"Memo") }, Attribute { kind: CREATED_ON, value: long_value(t) }]);
    serial::write_stream(&mut w, &long_value(IN_1997));
    w.bool(true).word(0);
    w.done()
}

#[test]
fn every_time_of_an_envelope_a_heading_and_a_file_is_moved_and_nothing_else() {
    assert_eq!(envelope_back(STAR, items(&[postmark(IN_1997)])), items(&[postmark(IN_2025)]));
    // The item with a number no heading has keeps its words, times or not.
    let mut want = heading(IN_2025);
    let end = want.len() - 4;
    want[end..].copy_from_slice(&IN_1997.to_be_bytes());
    assert_eq!(part_back(STAR, HEADING_PART, heading(IN_1997)), want);
    assert_eq!(part_back(STAR, 4, file(IN_1997)), file(IN_2025), "the file's own text stays");
    assert_eq!(part_back(STAR, 1, b"14-Jun-97 is a date in a note".to_vec()), b"14-Jun-97 is a date in a note");
    assert_eq!(part_back(Shift::NONE, 4, file(IN_1997)), file(IN_1997));
}

#[test]
fn a_reports_times_are_moved_those_of_the_envelope_it_quotes_too() {
    // [envelope, delivered to nobody (0), TRUE, one delivered: name, ID, time].
    let report = |t: u32| {
        let mut w = Writer::default();
        w.bytes(&items(&[postmark(t)])).word(0).word(0).word(1).word(1).word(0);
        Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
        w.word(7).word(0).long(t);
        items(&[postmark(t), (report::ITEM, w.done())])
    };
    assert_eq!(envelope_back(STAR, report(IN_1997)), report(IN_2025));
}

#[test]
fn a_cut_or_damaged_part_never_panics() {
    for whole in [heading(IN_1997), file(IN_1997), items(&[postmark(IN_1997)])] {
        for n in 0..whole.len() {
            for kind in [HEADING_PART, 4] {
                assert_eq!(part_back(STAR, kind, whole[..n].to_vec()).len(), n);
            }
            assert_eq!(envelope_back(STAR, whole[..n].to_vec()).len(), n);
        }
    }
}

/// Post `parts` to John, as Tom.
fn post(s: &Arc<Service>, parts: &[(u32, Vec<u8>)]) {
    let mut w = Writer::default();
    w.word(1).word(0);
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
    w.word(1).word(0);
    w.long(4).long(parts.iter().map(|p| p.1.len() as u32).sum()).word(parts.len() as u16);
    for (kind, _) in parts {
        w.long(*kind);
    }
    w.bool(false).bool(true).word(0);
    agent(&mut w, "Tom Sawyer", "fence");
    let sess = session_of(&returned(s.call_transport(5, 1, &w.done())));
    for (kind, data) in parts {
        returned(post_part(s, &sess, *kind, data));
    }
    returned(end_post(s, &sess, false));
}

/// John's first message: its postmark's time, and its body parts together.
fn retrieved(s: &Arc<Service>) -> (u32, Vec<u8>) {
    let mut w = Writer::default();
    Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
    agent(&mut w, "John Smith", "secret");
    let ib = session_of(&returned(s.call_inbasket(2, 5, &w.done())));
    let env = returned(s.call_inbasket(2, 2, &Writer::default().long(0).word(1).bytes(&ib).done()));
    let mut at = Vec::new();
    Walk::new(&env, 0).envelope(0, &mut at).unwrap();
    let Outcome::ReturnWithFile { source, .. } = s.call_inbasket(2, 8, &Writer::default().long(1).word(2).word(0).word(1).word(1).bytes(&ib).done()) else { panic!("body parts") };
    let body = source.read_all(usize::MAX).unwrap();
    returned(s.call_inbasket(2, 4, &Writer::default().bytes(&ib).done()));
    (at[0].1, body)
}

#[test]
fn mail_from_a_star_is_kept_by_the_servers_clock_and_read_by_each_readers_own() {
    let s = service("star-clock");
    let star = star(&s);
    post(&star, &[(HEADING_PART, heading(IN_1997)), (4, file(IN_1997))]);
    let now = crate::xns::filing::tree::now(0);
    let kept = s.store.deliveries(MAILBOX).unwrap().remove(0).message;
    assert_eq!(s.store.part(&kept, 1).unwrap(), file(IN_2025));
    let (posted, body) = retrieved(&s);
    assert!(posted.abs_diff(now) < 60);
    assert_eq!(body, [part_back(STAR, HEADING_PART, heading(IN_1997)), file(IN_2025)].concat());
    let (posted, body) = retrieved(&star);
    assert!(posted.abs_diff(now - YEARS as u32) < 60);
    assert_eq!(body, [heading(IN_1997), file(IN_1997)].concat(), "as it was sent");
}

#[test]
fn a_large_file_in_mail_is_moved_where_it_is_on_disk() {
    let s = service("star-spool");
    let mut w = Writer::default();
    w.long(3);
    write_sequence(&mut w, &[Attribute { kind: NAME, value: string_value(b"Large") }, Attribute { kind: CREATED_ON, value: long_value(IN_1997) }]);
    serial::write_stream(&mut w, &vec![0x5555; 200_000]);
    w.bool(true).word(0);
    let large = w.done();
    post(&star(&s), &[(HEADING_PART, items(&[])), (4, large.clone())]);
    let has = |b: &[u8], t: u32| b[..200].windows(4).any(|x| x == t.to_be_bytes());
    let (_, body) = retrieved(&s);
    assert!(has(&body, IN_2025) && !has(&body, IN_1997));
    assert_eq!(body.len(), 2 + large.len());
    assert_eq!(retrieved(&star(&s)).1[2..], large);
}
