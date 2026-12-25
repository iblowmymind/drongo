use super::*;
use crate::mail::format::{note, Heading};
use crate::mail::Body;
use crate::mail::routing::Report;
use std::path::PathBuf;

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("drongo-foreign-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn message(parts: Vec<(u32, u32)>) -> Message {
    Message { clock_offset: 0, id: 1, posted: 0, originator: "Ann:Drongo:Xerox".into(), contents_type: 4, optional: vec![0, 0], parts }
}

/// Read `bytes` as packets of `size` bring them.
fn read_in(tag: &str, form: Form, bytes: &[u8], size: usize) -> Result<Option<Forwarded>> {
    let mut pieces = bytes.chunks(size).peekable();
    let mut next = || Ok(pieces.next().map(|b| Piece { bytes: b.to_vec(), last: pieces.peek().is_none() }));
    read(form, &mut next, || Spool::create(&dir(tag)))
}

/// Services 11.2 `MGWXNSQueueReaderImpl` entry 4.
#[test]
fn a_message_begins_with_its_mark_and_recipients_and_comes_whole_in_packets_of_any_size() {
    let to = [Recipient { id: 7, report: Report::All, .."Jim:Far:Xerox".into() }, "Bob:Far:Xerox".into()];
    let head = head(&Name::parse("Mail:Drongo:Xerox", &Name::default()), &message(vec![(0, 3), (5, 2)]), &to);
    assert!(head.starts_with(&[&MARK[..], &[0, 2, 0, 3, 0, 0, 0, 5], b"Xerox", &[0, 0, 3], b"Far", &[0, 0, 3], b"Jim", &[0, 0, 7]].concat()));
    let whole = [&head[..], b"abchi"].concat();
    for size in [1, 2, 7, 564, 5000] {
        let got = read_in("whole", Form::New, &whole, size).unwrap().unwrap();
        assert_eq!((got.sender(), got.contents_type, got.to), ("Ann:Drongo:Xerox".into(), 4, to.to_vec()), "{size}");
        let parts: Vec<_> = got.parts.iter().map(|(t, b)| (*t, b.read().unwrap())).collect();
        assert_eq!(parts, [(0, b"abc".to_vec()), (5, b"hi".to_vec())], "{size}");
    }
    for n in 1..whole.len() {
        assert!(read_in("whole", Form::New, &whole[..n], 100).is_err(), "cut at {n}");
    }
    assert!(read_in("whole", Form::New, &[&whole[..], b"more"].concat(), 5000).is_err());
    assert!(read_in("whole", Form::New, &[], 100).unwrap().is_none(), "the call ended");
}

#[test]
fn a_long_message_crosses_whole_and_its_content_is_never_held() {
    let part: Vec<u8> = (0..(2u32 << 20) / 4).flat_map(u32::to_be_bytes).collect();
    let head = head(&Name::default(), &message(vec![(5, part.len() as u32)]), &["Jim:Far:Xerox".into()]);
    let got = read_in("large", Form::New, &[head, part.clone()].concat(), 566).unwrap().unwrap();
    assert!(matches!(&got.parts[..], [(5, b @ Body::Spooled { .. })] if b.read().unwrap() == part));
}

/// Services 11.0, and 11.2 to it (`MGWXNSBCImpl` entries 9 and 10).
#[test]
fn an_older_gateway_is_given_names_alone_and_a_message_in_the_old_form_comes_back_the_same() {
    let db = crate::chs::Database::memory(Name::default());
    let me = Name::parse("Mail:Drongo:Xerox", &Name::default());
    let heading = Heading { originator: Some("Ann:Drongo:Xerox".into()), to: vec!["Jim:Far:Xerox".into()], subject: "Lunch".into(), ..Heading::default() }.encode();
    let text = note("At noon?");
    let m = message(vec![(0, heading.len() as u32), (crate::mail::heading::MULTINATIONAL_NOTE, text.len() as u32)]);
    let whole = old(&db, &me, &m, &["Jim:Far:Xerox".into(), "Bob:Far:Xerox".into()], vec![heading, text.clone()]);
    assert!(whole.starts_with(&[&[0, 2, 0, 5][..], b"Xerox", &[0, 0, 3], b"Far", &[0, 0, 3], b"Jim", &[0, 0, 5]].concat()));
    for size in [1, 7, 564, 5000] {
        let got = read_in("old", Form::Old, &whole, size).unwrap().unwrap();
        let to: Vec<String> = got.to.iter().map(|r| r.name.to_string()).collect();
        assert_eq!((got.sender(), got.contents_type, to), ("Ann:Drongo:Xerox".into(), 4, vec!["Jim:Far:Xerox".into(), "Bob:Far:Xerox".into()]), "{size}");
        assert_eq!(got.parts[1].1.read().unwrap(), text);
    }
    for n in 1..whole.len() {
        assert!(read_in("old", Form::Old, &whole[..n], 100).is_err(), "cut at {n}");
    }
}

/// `MGWQueueMgmtImpl`: two gateways can't send a message back and forth.
#[test]
fn the_old_form_leaves_out_those_a_gateway_has_sent_the_message_to() {
    let me = Name::new("Mail", "Drongo", "Xerox");
    let mut names = Writer::default();
    names.word(1);
    Name::new("Jim", "Far", "Xerox").write(&mut names);
    let served = gateway::served_from_old(&names.done()).unwrap();
    let m = Message { optional: super::super::sequence(&[(gateway::SERVED, served)]), ..message(vec![(0, 3)]) };
    let db = crate::chs::Database::memory(Name::default());
    let whole = old(&db, &me, &m, &["Jim:Far:Xerox".into(), "Bob:Far:Xerox".into()], vec![b"abc".to_vec()]);
    let got = read_in("served", Form::Old, &whole, 566).unwrap().unwrap();
    assert_eq!(got.to.iter().map(|r| r.name.object.as_str()).collect::<Vec<_>>(), ["Bob"]);
}
