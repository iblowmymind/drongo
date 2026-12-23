use super::*;
use crate::chs::Name;
use crate::prefix::Prefix;
use std::path::{Path, PathBuf};

fn new_prefix(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("drongo-maintenance-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    for s in p.active() {
        p.set_active(s, false).unwrap();
    }
    d
}

fn start(d: &Path) -> Arc<Server> {
    Server::start(Prefix::open(d).unwrap()).unwrap()
}

/// End a server, and wait until nothing has its databases open.
fn end(s: Arc<Server>) {
    let d = &s.prefix.root.clone();
    s.shut_down();
    let gone = Arc::downgrade(&s);
    drop(s);
    // The threads of its services let go a little later than it does.
    let open = || std::fs::read_dir(d).unwrap().flatten().map(|e| e.path().join("config.db")).any(|p| p.exists() && crate::prefix::release(&p).is_err());
    for _ in 0..500 {
        if gone.strong_count() == 0 && !open() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the server is still held");
}

fn user(n: &str) -> Name {
    Name::new(n, "Drongo", "Xerox")
}

fn has(s: &Server, n: &str) -> bool {
    s.chs.retrieve_item(&user(n), crate::chs::property::USER).is_ok() || s.chs.properties(&user(n)).is_ok()
}

fn failures(s: &Server) -> Vec<String> {
    let c = s.prefix.config.lock();
    let mut q = c.prepare("SELECT message FROM log WHERE source = 'Database Maintenance' AND id IN (SELECT line FROM log_failures)").unwrap();
    let v = q.query_map([], |r| r.get(0)).unwrap().flatten().collect();
    v
}

/// Spoil the middle of a file.
fn spoil(p: &Path) {
    let mut b = std::fs::read(p).unwrap();
    for page in b.chunks_mut(4096).skip(1) {
        page.fill(0x55);
    }
    std::fs::write(p, b).unwrap();
}

/// Give the Server Monitor's database pages a server does not read to start.
fn fill(s: &Server) {
    for i in 0..200 {
        s.sms.db().lock().execute("INSERT INTO meta (key, value) VALUES (?1, ?2)", [format!("filler {i}"), "x".repeat(500)]).unwrap();
    }
}

/// Spoil a page of the filler rows, which a server does not read to start.
fn spoil_rows(p: &Path) {
    crate::prefix::release(p).unwrap();
    let mut b = std::fs::read(p).unwrap();
    let pages: Vec<usize> = b.chunks(4096).enumerate().filter(|(_, x)| x.windows(20).any(|w| w == [b'x'; 20])).map(|(n, _)| n).collect();
    let page = pages[pages.len() / 2];
    b[page * 4096..][..8].fill(0x55);
    std::fs::write(p, b).unwrap();
}

#[test]
fn every_database_of_a_prefix_is_looked_after_and_nothing_is_said_of_it() {
    let d = new_prefix("every");
    let s = start(&d);
    s.librarian.create("Designs").unwrap();
    let set = s.maintain_databases().unwrap().backup.unwrap();
    assert_eq!(s.database_trouble(now_unix()), Trouble::default());
    let said: i64 = s.prefix.config.lock().query_row("SELECT count(*) FROM log WHERE source = 'Database Maintenance'", [], |r| r.get(0)).unwrap();
    assert_eq!(said, 0);
    let mut found = Vec::new();
    let mut folders = vec![d.clone()];
    while let Some(f) = folders.pop() {
        for e in std::fs::read_dir(f).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() && p != d.join("backup") {
                folders.push(p);
            } else if p.extension().is_some_and(|x| x == "db" || x == crate::librarian::FILE_TYPE) {
                found.push(p.strip_prefix(&d).unwrap().to_str().unwrap().replace('\\', "/"));
            }
        }
    }
    let mut saved: Vec<String> = set.databases.iter().map(|x| x.path.clone()).collect();
    found.sort();
    saved.sort();
    assert_eq!(saved, found, "add the new store to Server::each_database");
    for x in &saved {
        check(&set.dir(&d).join(x)).unwrap();
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(d.join("backup")).unwrap().permissions().mode() & 0o777, 0o700, "sealed secrets are the owner's alone");
    }
    end(s);
}

#[test]
fn a_database_is_put_back_when_the_server_next_starts_and_what_it_replaced_is_kept() {
    let d = new_prefix("restore");
    let s = start(&d);
    s.chs.create_object(&user("Before")).unwrap();
    s.prefix.set("Server", "Server Description", "Old").unwrap();
    s.maintain_databases().unwrap().backup.unwrap();
    s.chs.delete_object(&user("Before")).unwrap();
    s.chs.create_object(&user("After")).unwrap();
    s.prefix.set("Server", "Server Description", "New").unwrap();
    assert!(request(&d, "../chs/config.db", 1).is_err() && request(&d, "no.db", 1).is_err());
    let r = request(&d, "chs/config.db", now_unix()).unwrap();
    assert_eq!(requested(&d), Some(r));
    assert_eq!(request(&d, "sms/config.db", now_unix()).unwrap().items.len(), 2, "a second one joins the first");
    assert!(has(&s, "After") && !has(&s, "Before"), "nothing changes while it runs");
    let copy = s.chs.counted().0;
    end(s);

    let s = start(&d);
    assert_eq!(failures(&s), Vec::<String>::new());
    assert!(has(&s, "Before") && !has(&s, "After"));
    assert_eq!(s.profile("Server", "Server Description"), "New", "only the databases asked for went back");
    assert_eq!(requested(&d), None);
    assert_ne!(s.chs.counted().0, copy, "other servers can tell that it went back");
    assert_eq!(s.database_trouble(now_unix()), Trouble::default(), "whoever asked for it knows");
    let kept = sets::list(&d).into_iter().find(|b| b.kind == Kind::BeforeRestore).unwrap();
    assert_eq!(kept.databases.len(), 2);
    for x in &kept.databases {
        check(&kept.dir(&d).join(&x.path)).unwrap();
    }
    end(s);
}

#[test]
fn a_copy_damaged_since_it_was_asked_for_changes_nothing_and_the_log_says_so() {
    let d = new_prefix("refused");
    let s = start(&d);
    let backup = s.maintain_databases().unwrap().backup.unwrap();
    s.chs.create_object(&user("After")).unwrap();
    request(&d, "chs/config.db", now_unix()).unwrap();
    request(&d, "mail/config.db", now_unix()).unwrap();
    end(s);
    spoil(&backup.dir(&d).join("mail/config.db"));
    assert!(request(&d, "mail/config.db", 1).is_err());
    let s = start(&d);
    assert!(has(&s, "After"));
    assert!(failures(&s)[0].starts_with("The databases were not put back: Mail Service: "), "{:?}", failures(&s));
    assert!(!restore_waits(&d) && !d.join("chs/config.db.restoring").exists());
    end(s);
}

#[test]
fn a_database_another_program_has_open_is_not_replaced() {
    let d = new_prefix("busy");
    let s = start(&d);
    s.maintain_databases().unwrap().backup.unwrap();
    request(&d, "sms/config.db", now_unix()).unwrap();
    assert!(matches!(restore(&d).unwrap(), Restored::Refused(..)));
    let e = mend(&d, Error::Damaged("x".into()), now_unix()).unwrap_err();
    assert!(e.to_string().contains("another program"), "{e}");
    end(s);
}

#[test]
fn a_restore_cut_short_by_a_crash_is_finished_at_the_next_start() {
    let d = new_prefix("crash");
    let s = start(&d);
    s.maintain_databases().unwrap().backup.unwrap();
    s.chs.create_object(&user("After")).unwrap();
    request(&d, "chs/config.db", now_unix()).unwrap();
    request(&d, "mail/config.db", now_unix()).unwrap();
    let asked = std::fs::read(d.join("backup/restore.json")).unwrap();
    end(s);
    assert!(matches!(restore(&d).unwrap(), Restored::Done(_)));
    // As if the crash came when half were in place and the request stood.
    std::fs::write(d.join("backup/restore.json"), asked).unwrap();
    let kept = sets::list(&d).into_iter().find(|b| b.kind == Kind::BeforeRestore).unwrap();
    std::fs::rename(kept.dir(&d).join("mail/config.db"), d.join("mail/config.db")).unwrap();
    let s = start(&d);
    assert!(!has(&s, "After"));
    end(s);
    for x in &kept.databases {
        check(&kept.dir(&d).join(&x.path)).unwrap();
    }
    std::fs::copy(kept.dir(&d).join("chs/config.db"), d.join("chs/config.db")).unwrap();
    let s = start(&d);
    assert!(has(&s, "After"), "the original was kept, not the half-restored one");
    end(s);
}

#[test]
fn a_server_that_damaged_databases_keep_from_starting_puts_their_last_good_copies_back() {
    let d = new_prefix("mend");
    let s = start(&d);
    s.chs.create_object(&user("Before")).unwrap();
    end(s);
    // Without a backup there is nothing to put back, and nothing is touched.
    let whole = std::fs::read(d.join("chs/config.db")).unwrap();
    std::fs::write(d.join("chs/config.db"), [0x55; 20_000]).unwrap();
    assert!(matches!(Prefix::open(&d).and_then(Server::start), Err(Error::Damaged(_))));
    assert_eq!(std::fs::read(d.join("chs/config.db")).unwrap(), [0x55; 20_000]);
    std::fs::write(d.join("chs/config.db"), whole).unwrap();

    let s = start(&d);
    let made = s.maintain_databases().unwrap().backup.unwrap().made;
    end(s);
    // The server's own database, which the prefix opens, and a service's.
    std::fs::write(d.join("config.db"), [0x55; 20_000]).unwrap();
    let s = start(&d);
    end(s);
    std::fs::write(d.join("chs/config.db"), [0x55; 20_000]).unwrap();
    let s = start(&d);
    assert!(has(&s, "Before"));
    let t = s.database_trouble(now_unix());
    let told: Vec<(&str, i64)> = t.mended.iter().map(|(x, copy)| (x.path.as_str(), *copy)).collect();
    assert_eq!((told, t.damaged.len()), (vec![("chs/config.db", made), ("config.db", made)], 0));
    assert_eq!(failures(&s).len(), 2, "{:?}", failures(&s));
    end(s);
}

#[test]
fn damage_is_told_and_never_pushes_out_a_good_backup() {
    let d = new_prefix("damage");
    let s = start(&d);
    fill(&s);
    let mut good: Vec<String> = (0..=KEEP).map(|_| s.maintain_databases().unwrap().backup.unwrap().id).collect();
    good.remove(0);
    good.reverse();
    let ids = || sets::list(&d).into_iter().map(|b| b.id).collect::<Vec<_>>();
    assert_eq!(ids(), good, "no more than those are kept");
    end(s);
    spoil_rows(&d.join("sms/config.db"));
    let s = start(&d);
    let mut last = String::new();
    for _ in 0..3 {
        let r = s.maintain_databases().unwrap();
        assert_eq!(r.damaged.iter().map(|x| x.path.as_str()).collect::<Vec<_>>(), ["sms/config.db"]);
        last = r.backup.unwrap().id;
    }
    assert_eq!(ids()[0], last);
    assert_eq!(ids()[1..], good, "the good ones stay, and the last of the others");
    assert!(failures(&s)[0].starts_with("Server Monitor Service: the database is damaged"), "{:?}", failures(&s));
    let told = |s: &Server| s.database_trouble(now_unix() + 60).damaged;
    let copy = sets::list(&d)[1].made;
    assert!(matches!(&told(&s)[..], [x] if x.copy == Some(copy) && !x.waits), "{:?}", told(&s));
    request(&d, "sms/config.db", now_unix()).unwrap();
    assert!(told(&s)[0].waits);
    end(s);
    let s = start(&d);
    assert_eq!(s.maintain_databases().unwrap().damaged, [], "and the copy mends it");
    assert_eq!(told(&s), []);
    end(s);
}

#[test]
fn backups_that_fail_are_told_once_the_last_one_is_old() {
    let d = new_prefix("unsaved");
    let s = start(&d);
    let made = s.maintain_databases().unwrap().backup.unwrap().made;
    // Not a folder, so it can't be swept away as one.
    std::fs::write(d.join("backup/x.partial"), "").unwrap();
    assert!(s.maintain_databases().unwrap().backup.is_err());
    assert_eq!(failures(&s).len(), 1);
    assert_eq!(s.database_trouble(made + 86_400), Trouble::default(), "one bad night is no alarm");
    let t = s.database_trouble(made + 3 * 86_400);
    assert_eq!(t.unsaved.unwrap().last, Some(made));
    end(s);
}

#[test]
fn restored_mail_leaves_out_what_was_deleted_since_and_gives_out_no_message_id_twice() {
    use crate::mail::routing::Destination;
    let d = new_prefix("mail");
    let s = start(&d);
    let me = user("Me").to_string();
    s.mail.add_mailbox(&me).unwrap();
    let post = |s: &Server, text: &str| s.mail.post("Drongo", 0, &[], &[(1, text.as_bytes().to_vec().into())], &[Destination::Mailbox(me.clone())]).unwrap();
    post(&s, "deleted later");
    let kept = post(&s, "kept");
    s.maintain_databases().unwrap().backup.unwrap();
    let first = s.mail.deliveries(&me).unwrap()[0].index;
    s.mail.delete(&me, first, first).unwrap();
    let newer = post(&s, "came later");
    request(&d, "mail/config.db", now_unix()).unwrap();
    end(s);

    let s = start(&d);
    assert_eq!(s.mail.deliveries(&me).unwrap().iter().map(|x| x.message.id).collect::<Vec<_>>(), [kept]);
    assert!(post(&s, "newest") > newer);
    s.maintain_databases().unwrap();
    assert!(d.join("mail/msg").join(newer.to_string()).exists(), "what the restore replaced refers to it");
    end(s);
}

#[test]
fn a_message_folder_nothing_refers_to_is_cleaned_up() {
    let d = new_prefix("stray");
    let s = start(&d);
    std::fs::create_dir_all(d.join("mail/msg/12")).unwrap();
    s.maintain_databases().unwrap().backup.unwrap();
    assert!(!d.join("mail/msg/12").exists());
    end(s);
}

#[test]
fn maintenance_ends_with_the_server_and_does_not_start_again() {
    let d = new_prefix("stop");
    let s = start(&d);
    s.maintenance.stop();
    assert_eq!(s.maintain_databases(), None);
    assert_eq!(sets::list(&d), []);
    end(s);
}

#[test]
fn maintenance_is_due_once_a_night_and_soon_when_one_was_missed() {
    const HOUR: i64 = 3600;
    let three = 100 * 24 * HOUR + 3 * HOUR - crate::time::host_utc_offset();
    assert!(due(None, three - HOUR), "a server never looked after is at once");
    assert!(due(Some(three - 24 * HOUR), three) && !due(Some(three - 24 * HOUR), three - 60));
    assert!(!due(Some(three), three + 23 * HOUR));
    assert!(due(Some(three - 24 * HOUR), three + 9 * HOUR), "it did not run at three");
    assert!(due(Some(three + 9 * HOUR), three + 24 * HOUR), "and that does not move the next");
}

#[test]
fn a_manifest_names_no_file_outside_the_prefix() {
    let with = |path: &str| format!(r#"{{"made":1,"kind":"maintenance","databases":[{{"title":"T","path":"{path}"}}],"damaged":[]}}"#);
    assert!(sets::parse("a".into(), with("chs/config.db").as_bytes()).is_some());
    for p in ["", "/etc/passwd", "../x.db", "chs/../../x.db", "chs\\\\x.db"] {
        assert_eq!(sets::parse("a".into(), with(p).as_bytes()), None, "{p}");
    }
}
