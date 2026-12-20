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
fn a_snapshot_recovers_the_libjects_and_their_checkouts() {
    let s = store("snap");
    s.create("Src").unwrap();
    s.put_libject("Src", "Foo.mesa", b"DIRECTORY").unwrap();
    s.check_out("Src", "Foo.mesa", "Ann:D:O").unwrap();
    let snap = s.snapshot("Src").unwrap();
    s.check_in("Src", "Foo.mesa").unwrap();
    s.recover("Src", &snap).unwrap();
    assert_eq!(s.libject("Src", "foo.mesa").unwrap().unwrap().checked_out_by.as_deref(), Some("Ann:D:O"));
    assert!(s.recover("Src", b"junk").is_err());
}

#[test]
fn database_names_are_letters_and_digits() {
    assert!(name_ok("Tools2"));
    assert!(!name_ok("") && !name_ok("a b") && !name_ok("a:b") && !name_ok(&"x".repeat(MAX_NAME + 1)));
}

#[test]
fn automatic_backups_come_a_day_apart_and_half_an_hour_after_a_failure() {
    let s = store("due");
    s.create("A").unwrap();
    s.create("B").unwrap();
    s.set_backup("A", "(FS)Backups", 3).unwrap();
    assert!(s.backups_due(1000).is_empty());
    let due = s.backups_due(1000 + BACKUP_EVERY);
    assert_eq!(due.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["A"]);
    s.backed_up("A", false, 1000 + BACKUP_EVERY);
    assert!(s.backups_due(1000 + BACKUP_EVERY + BACKUP_RETRY - 1).is_empty());
    assert_eq!(s.backups_due(1000 + BACKUP_EVERY + BACKUP_RETRY).len(), 1);
}
