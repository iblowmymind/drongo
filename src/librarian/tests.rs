use super::*;

fn store(tag: &str) -> Store {
    let d = std::env::temp_dir().join(format!("drongo-lib-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Store::open(&d).unwrap()
}

#[test]
fn a_database_is_created_once_and_keeps_its_settings() {
    let s = store("create");
    assert!(s.create("Tools").unwrap());
    assert!(!s.create("tools").unwrap());
    s.set_readers("Tools", "Readers:D:O").unwrap();
    s.set_strong("Tools", true).unwrap();
    s.set_backup("Tools", "(FS)Backups", 500).unwrap();
    let d = s.database("TOOLS").unwrap();
    assert_eq!((d.readers.as_str(), d.writers.as_str(), d.strong, d.versions), ("Readers:D:O", "*", true, MAX_VERSIONS));
    s.destroy("Tools").unwrap();
    assert!(s.database("Tools").is_none() && !s.file("Tools").exists());
}

#[test]
fn a_snapshot_recovers_the_libjects_and_a_bad_one_leaves_them() {
    let s = store("snap");
    s.create("Src").unwrap();
    assert!(s.create_libject("Src", "Foo.mesa", b"", "Ann:D:O").unwrap());
    let snap = s.snapshot("Src").unwrap();
    s.set_properties("Src", "Foo.mesa", b"", None).unwrap();
    let who = || s.libject("Src", "foo.mesa").unwrap().unwrap().checked_out_by;
    assert!(s.recover("Src", b"junk").is_err());
    let mut torn = snap.clone();
    torn.truncate(200);
    assert!(s.recover("Src", &torn).is_err());
    assert_eq!(who(), None);
    s.recover("Src", &snap).unwrap();
    assert_eq!(who().as_deref(), Some("Ann:D:O"));
}

#[test]
fn a_database_may_have_any_name_without_the_eight_special_characters() {
    assert!(name_ok("Tools2") && name_ok("Mesa-Sources 5.0"));
    for c in SPECIAL {
        assert!(!name_ok(&format!("a{c}b")));
    }
    assert!(!name_ok("") && !name_ok(" ") && !name_ok(&"x".repeat(MAX_NAME + 1)));
    // Its file is never the service's own, nor outside its folder.
    let s = store("names");
    for n in ["config", "..", "a\\b"] {
        assert!(s.create(n).unwrap(), "{n}");
        assert_eq!(s.file(n).parent(), s.file("Tools").parent());
    }
    assert_eq!(s.databases().len(), 3);
}

#[test]
fn backups_come_once_the_day_changes_and_again_half_an_hour_after_a_failure() {
    const DAY: i64 = 24 * 3600;
    let s = store("due");
    s.create("A").unwrap();
    s.create("B").unwrap();
    s.set_backup("A", "(FS)Backups/", 3).unwrap();
    // Two hours east of Greenwich the day changes at 22:00.
    let now = 10 * DAY + 21 * 3600;
    assert!(!s.begin_round(now, 7200), "not on the day the server starts");
    assert!(!s.begin_round(now + 3599, 7200));
    assert!(s.begin_round(now + 3600, 7200));
    assert!(!s.begin_round(now + 3600, 7200), "one at a time");
    assert_eq!(s.to_back_up().iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["A"]);
    s.round_ended(false, now + 3600, 7200);
    assert!(!s.begin_round(now + 3600 + BACKUP_RETRY - 1, 7200));
    assert!(s.begin_round(now + 3600 + BACKUP_RETRY, 7200));
    s.backed_up("A", crate::store::now_unix() + 1).unwrap();
    s.round_ended(true, now + 3600 + BACKUP_RETRY, 7200);
    assert!(s.to_back_up().is_empty(), "nothing has changed since");
    // Backup Databases asks for one at once.
    s.ask_round(now + 7200);
    assert!(s.begin_round(now + 7200, 7200));
}
