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
    let to = ["Tom:D:O", "Ann:D:O"].map(Destination::from);
    let id = s.post("Ann:D:O", 4, &[], &[(1, b"Subject: Hi".to_vec().into()), (2, b"Body".to_vec().into())], &to).unwrap();
    let tom = s.deliveries("Tom:D:O").unwrap();
    assert_eq!((tom.len(), tom[0].index, tom[0].known), (1, 1, false));
    s.add_mailbox("Zoe:D:O").unwrap();
    assert_eq!(s.mailbox_sizes().unwrap(), [("Ann:D:O".to_string(), 1, 1), ("Tom:D:O".to_string(), 1, 1), ("Zoe:D:O".to_string(), 0, 0)]);
    assert_eq!(tom[0].message.parts, vec![(1, 11), (2, 4)]);
    assert_eq!(s.content(&tom[0].message, &[1]).unwrap().whole(), b"Body");
    assert_eq!(s.content(&tom[0].message, &[]).unwrap().whole(), b"Subject: HiBody");
    s.delete("Tom:D:O", 1, 1).unwrap();
    assert!(s.message(id).unwrap().is_some());
    s.delete_mailbox("Ann:D:O").unwrap();
    assert!(s.message(id).unwrap().is_none());
}

#[test]
fn a_message_the_server_ended_before_placing_is_gone_at_the_next_start() {
    let s = store("unplaced");
    s.add_mailbox("Tom:D:O").unwrap();
    let kept = s.post("x", 4, &[], &[(1, vec![1].into())], &["Tom:D:O".into()]).unwrap();
    let lost = s.create("x", 4, &[], &[(1, vec![2].into())]).unwrap();
    let root = s.root.clone();
    drop(s);
    let s = Store::open(&root).unwrap();
    assert!(s.message(lost.id).unwrap().is_none());
    assert!(!root.join("msg").join(lost.id.to_string()).exists());
    assert_eq!(s.deliveries("Tom:D:O").unwrap()[0].message.id, kept);
}

#[test]
fn indexes_keep_rising_so_a_deleted_message_is_never_named_again() {
    let s = store("index");
    s.add_mailbox("Tom:D:O").unwrap();
    let to = ["Tom:D:O".into()];
    s.post("x", 4, &[], &[(1, vec![1].into())], &to).unwrap();
    s.delete("Tom:D:O", 1, 1).unwrap();
    s.post("x", 4, &[], &[(1, vec![2].into())], &to).unwrap();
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
fn a_restore_brings_back_deleted_body_parts_and_refuses_what_is_no_backup() {
    let s = store("restore-parts");
    let file = std::env::temp_dir().join(format!("drongo-mail-restore-{}", std::process::id()));
    s.add_mailbox("Tom:D:O").unwrap();
    s.post("x", 4, &[], &[(1, vec![1].into()), (2, vec![2].into())], &["Tom:D:O".into()]).unwrap();
    s.delete_parts("Tom:D:O", 1, &BTreeSet::from([1])).unwrap();
    s.write_backup(&file).unwrap();
    s.delete("Tom:D:O", 1, 1).unwrap();
    s.restore_from(&file).unwrap();
    let d = s.deliveries("Tom:D:O").unwrap();
    assert_eq!(d[0].deleted_parts, BTreeSet::from([1]));
    assert_eq!(s.part(&d[0].message, 0).unwrap(), [1]);

    std::fs::write(&file, b"not a database").unwrap();
    assert!(s.restore_from(&file).is_err());
    assert_eq!(s.deliveries("Tom:D:O").unwrap().len(), 1, "what is here stays");
    let _ = std::fs::remove_file(&file);
}

/// Star answers "is an invalid name" to one with an @, and sends nothing.
#[test]
fn an_internet_address_is_also_taken_with_a_percent_sign_as_star_has_no_at_in_a_name() {
    let s = store("percent");
    let address = |n: &str| s.internet_address(&crate::chs::Name::parse(n, &crate::chs::Name::default()));
    assert_eq!(address("joe%example.com:Internet:Internet").as_deref(), Some("joe@example.com"));
    assert_eq!(address("joe@example.com:Home:Chaos").as_deref(), Some("joe@example.com"));
    assert_eq!(address("a%b@example.com:Internet:Internet").as_deref(), Some("a%b@example.com"));
    assert_eq!(address("Half%Off:Home:Chaos"), None);
}
