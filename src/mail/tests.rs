use super::*;

fn store(tag: &str) -> Store {
    let d = std::env::temp_dir().join(format!("drongo-mail-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Store::open(&d).unwrap()
}

#[test]
fn a_message_posted_to_two_mailboxes_stays_until_both_delete_it() {
    let s = store("post");
    s.add_mailbox("Tom:D:O").unwrap();
    s.add_mailbox("Ann:D:O").unwrap();
    let to = vec!["Tom:D:O".to_string(), "Ann:D:O".to_string(), "Nobody:D:O".to_string()];
    let id = s.post("Ann:D:O", 4, &[], &[(1, b"Subject: Hi".to_vec()), (2, b"Body".to_vec())], &to).unwrap();
    let tom = s.deliveries("Tom:D:O").unwrap();
    assert_eq!((tom.len(), tom[0].index, tom[0].known), (1, 1, false));
    s.add_mailbox("Zoe:D:O").unwrap();
    assert_eq!(s.mailbox_sizes().unwrap(), [("Ann:D:O".to_string(), 1, 1), ("Tom:D:O".to_string(), 1, 1), ("Zoe:D:O".to_string(), 0, 0)]);
    assert_eq!(tom[0].message.parts, vec![(1, 11), (2, 4)]);
    assert_eq!(s.content(&tom[0].message, &[1]).unwrap(), b"Body");
    assert_eq!(s.content(&tom[0].message, &[]).unwrap(), b"Subject: HiBody");
    s.delete("Tom:D:O", 1, 1).unwrap();
    assert!(s.message(id).unwrap().is_some());
    s.delete_mailbox("Ann:D:O").unwrap();
    assert!(s.message(id).unwrap().is_none());
}

#[test]
fn indexes_keep_rising_so_a_deleted_message_is_never_named_again() {
    let s = store("index");
    s.add_mailbox("Tom:D:O").unwrap();
    let to = vec!["Tom:D:O".to_string()];
    s.post("x", 4, &[], &[(1, vec![1])], &to).unwrap();
    s.delete("Tom:D:O", 1, 1).unwrap();
    s.post("x", 4, &[], &[(1, vec![2])], &to).unwrap();
    assert_eq!(s.deliveries("Tom:D:O").unwrap()[0].index, 2);
}

#[test]
fn a_heading_writes_names_as_clearinghouse_records_organization_first() {
    let h = format::Heading { originator: Some("Tom Sawyer:Dunnock:Xerox".into()), to: vec!["John Smith:Dunnock:Xerox".into()], ..format::Heading::default() };
    let b = h.encode();
    let mut w = crate::xns::courier::Writer::default();
    w.word(0);
    crate::chs::Name::new("Tom Sawyer", "Dunnock", "Xerox").write(&mut w);
    let name = w.done();
    assert!(b.windows(name.len()).any(|x| x == name), "the originator is a Name record");
    assert_eq!(format::Heading::decode(&b), h);
}

#[test]
fn a_restore_brings_back_deleted_body_parts_and_takes_a_backup_made_before_they_were_kept() {
    let s = store("restore-parts");
    let drawer = std::env::temp_dir().join(format!("drongo-mail-restore-drawer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&drawer);
    std::fs::create_dir_all(&drawer).unwrap();
    s.add_mailbox("Tom:D:O").unwrap();
    s.post("x", 4, &[], &[(1, vec![1]), (2, vec![2])], &["Tom:D:O".to_string()]).unwrap();
    s.delete_parts("Tom:D:O", 1, &BTreeSet::from([1])).unwrap();
    s.backup_to(&drawer).unwrap();
    s.delete("Tom:D:O", 1, 1).unwrap();
    s.restore_from(&drawer).unwrap();
    assert_eq!(s.deliveries("Tom:D:O").unwrap()[0].deleted_parts, BTreeSet::from([1]));

    let old = rusqlite::Connection::open(drawer.join(backup::FOLDER).join("config.db")).unwrap();
    old.execute_batch("DROP TABLE deleted_parts;").unwrap();
    drop(old);
    s.restore_from(&drawer).unwrap();
    let d = s.deliveries("Tom:D:O").unwrap();
    assert!(d.len() == 1 && d[0].deleted_parts.is_empty());
}
