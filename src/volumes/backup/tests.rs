use super::*;
use crate::xns::filing::tree::{parse_sidecar, SIDECAR};
use std::io::Write;

const V: &str = "A:D:O";

struct Disk {
    dir: PathBuf,
    v: Volumes,
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Disk {
    /// A volume with a file drawer, Tom's, of a file `Memo`, version
    /// 3, with attributes and a folder `Notes` with `Fence` in it.
    fn new(name: &str) -> Disk {
        let dir = std::env::temp_dir().join(format!("drongo-backup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let v = Volumes::open(&dir.join("fs")).unwrap();
        v.create(V).unwrap();
        v.add_drawer(V, "Tom", "Tom:D:O", 50).unwrap();
        v.set_access(V, "Tom", "Becky:D:O", 1).unwrap();
        let d = Disk { dir, v };
        d.put("Memo!3", b"first", 1_000);
        std::fs::write(d.tom().join(SIDECAR), "Memo!3\ttype=4353\n").unwrap();
        std::fs::create_dir(d.tom().join("Notes")).unwrap();
        d.put("Notes/Fence", b"whitewash", 1_000);
        d
    }

    fn tom(&self) -> PathBuf {
        self.v.drawer_dir(V, "Tom")
    }

    fn put(&self, path: &str, text: &[u8], modified: i64) {
        store::put_file(&self.tom().join(path), &mut { text }, modified).unwrap();
    }

    fn get(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(self.tom().join(path)).ok()
    }

    fn back_up(&self, archive: &str, cycle: u32) -> Increment {
        let (i, r) = self.v.back_up(&Target::volume(V), &Destination::Archive(self.dir.join(archive)), None, cycle, &Progress::default());
        r.unwrap();
        i
    }

    /// Restore from archives, newest first; the files asked about.
    fn restore(&self, archives: &[&str], container: &str, existing: Existing) -> Vec<String> {
        let mut asked = Vec::new();
        let mut r = Restore::new(&self.v, V, container, existing);
        for a in archives {
            r.from(&Place::Archive(self.dir.join(a)), &Progress::default(), &mut |f| match f {
                Found::File(f) => {
                    asked.push(f.to_string());
                    Verdict::Restore
                }
                Found::Duplicate(_) => Verdict::Skip,
            })
            .unwrap();
        }
        assert_eq!(r.files, asked.len() as u64);
        asked
    }
}

#[test]
fn a_deleted_file_drawer_comes_back_from_an_archive_with_its_owner_access_and_attributes() {
    let d = Disk::new("whole");
    let i = d.back_up("a.tar.gz", 7);
    assert!(i.full && i.complete && i.files == 2, "{i:?}");
    assert!(!d.dir.join(".a.tar.gz.part").exists());
    d.v.delete_drawer(V, "Tom").unwrap();
    assert!(!d.tom().exists());
    assert_eq!(d.restore(&["a.tar.gz"], "", Existing::KeepNewer), ["Tom!1/Memo!3", "Tom!1/Notes!1/Fence!1"]);
    let drawer = d.v.drawer(V, "Tom").unwrap().unwrap();
    assert_eq!((drawer.owner.as_str(), drawer.page_limit), ("Tom:D:O", 50));
    assert!(drawer.access.contains(&("Becky:D:O".to_string(), 1)), "{:?}", drawer.access);
    assert_eq!((d.get("Memo!3").as_deref(), d.get("Notes/Fence").as_deref()), (Some("first"), Some("whitewash")));
    let meta = parse_sidecar(&d.get(SIDECAR).unwrap()).remove("Memo!3").unwrap();
    assert_eq!(meta.file_type, Some(4353));
    let made = std::fs::metadata(d.tom().join("Memo!3")).unwrap().modified().unwrap();
    assert_eq!(made.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs(), 1_000);
}

#[test]
fn an_increment_holds_only_what_changed_and_every_file_again_once_one_before_it_is_gone() {
    let d = Disk::new("chain");
    assert_eq!(d.back_up("1.tar.gz", 7).files, 2);
    d.put("Memo!3", b"second", crate::store::now_unix() + 1);
    let two = d.back_up("2.tar.gz", 7);
    assert!(!two.full && two.files == 1, "{two:?}");
    // Newest first, each file comes back once, as it last was.
    std::fs::remove_dir_all(d.tom().join("Notes")).unwrap();
    std::fs::remove_file(d.tom().join("Memo!3")).unwrap();
    assert_eq!(d.restore(&["2.tar.gz", "1.tar.gz"], "", Existing::KeepNewer).len(), 2);
    assert_eq!((d.get("Memo!3").as_deref(), d.get("Notes/Fence").as_deref()), (Some("second"), Some("whitewash")));
    std::fs::remove_file(d.dir.join("1.tar.gz")).unwrap();
    let three = d.back_up("3.tar.gz", 7);
    assert!(three.full && three.files == 2, "{three:?}");
    assert!(d.back_up("4.tar.gz", 0).full, "a cycle of 0 backs up every file");
}

/// The IDs of files, as their attributes have them.
fn with_ids(d: &Disk, side: &str) {
    std::fs::write(d.tom().join(SIDECAR), side).unwrap();
}

#[test]
fn a_file_deleted_or_moved_before_the_latest_increment_does_not_come_back_from_an_earlier_one() {
    let d = Disk::new("index");
    d.put("Gone", b"old", 1_000);
    d.back_up("1.tar.gz", 7);
    std::fs::remove_file(d.tom().join("Gone")).unwrap();
    std::fs::rename(d.tom().join("Notes/Fence"), d.tom().join("Fence")).unwrap();
    let two = d.back_up("2.tar.gz", 7);
    assert_eq!(two.files, 1, "only the moved file is due");
    let listed = contents(&Place::Archive(d.dir.join("2.tar.gz"))).unwrap();
    let shown: Vec<_> = listed.iter().map(|l| (l.shown.as_str(), l.is_dir, l.modified)).collect();
    assert!(shown.contains(&("Tom!1/Fence!1", false, Some(1_000))) && shown.contains(&("Tom!1/Memo!3", false, None)) && shown.contains(&("Tom!1/Notes!1", true, None)), "{shown:?}");
    d.v.delete_drawer(V, "Tom").unwrap();
    assert_eq!(d.restore(&["2.tar.gz", "1.tar.gz"], "", Existing::AsOf(i64::MAX)), ["Tom!1/Fence!1", "Tom!1/Memo!3"]);
}

#[test]
fn a_restore_through_a_date_undoes_later_changes_and_leaves_moved_files_where_they_are() {
    let d = Disk::new("asof");
    d.put("Plan", b"plan", 1_000);
    d.put("Late", b"late", 3_000);
    d.put("Moved", b"moved", 1_000);
    with_ids(&d, "Moved\tid=00010002000300040005\n");
    d.back_up("1.tar.gz", 0);
    d.put("Plan", b"changed", 5_000);
    std::fs::remove_file(d.tom().join("Notes/Fence")).unwrap();
    std::fs::rename(d.tom().join("Moved"), d.tom().join("Notes/Moved")).unwrap();
    let id = parse_sidecar(&d.get(SIDECAR).unwrap())["Moved"].id;
    assert!(id.is_some());
    std::fs::write(d.tom().join("Notes").join(SIDECAR), "Moved\tid=00010002000300040005\n").unwrap();
    with_ids(&d, "");
    d.put("Late", b"later", 2_500);
    assert_eq!(d.restore(&["1.tar.gz"], "", Existing::AsOf(2_000)), ["Tom!1/Plan!1", "Tom!1/Notes!1/Fence!1"]);
    assert_eq!((d.get("Plan").as_deref(), d.get("Late").as_deref(), d.get("Moved")), (Some("plan"), Some("later"), None));
}

#[test]
#[cfg(unix)]
fn a_file_that_cannot_be_read_is_passed_over_and_stays_due() {
    let d = Disk::new("unread");
    // Following a socket, unlike opening a file without permission, fails
    // for root too.
    let sock = std::os::unix::net::UnixListener::bind(d.tom().join("Busy")).unwrap();
    let p = Progress::default();
    let (i, r) = d.v.back_up(&Target::volume(V), &Destination::Archive(d.dir.join("1.tar.gz")), None, 7, &p);
    r.unwrap();
    assert_eq!((i.complete, i.files, p.unread()), (true, 2, vec!["Tom/Busy".to_string()]));
    drop(sock);
    std::fs::remove_file(d.tom().join("Busy")).unwrap();
    d.put("Busy", b"free", 1_000);
    assert_eq!(d.back_up("2.tar.gz", 7).files, 1);
}

#[test]
fn a_stopped_backup_leaves_no_archive_and_its_files_stay_due() {
    let d = Disk::new("stopped");
    let p = Progress::default();
    p.stop.store(true, Ordering::Relaxed);
    let to = d.dir.join("a.tar.gz");
    let (i, r) = d.v.back_up(&Target::volume(V), &Destination::Archive(to.clone()), None, 7, &p);
    assert!(matches!(r, Err(Stopped::Interrupted)) && !i.complete && i.problem == "stopped", "{i:?}");
    assert!(!to.exists() && !d.dir.join(".a.tar.gz.part").exists());
    assert_eq!(d.back_up("b.tar.gz", 7).files, 2);
}

#[test]
fn a_file_on_the_volume_is_kept_replaced_or_joined_by_a_new_version_as_asked() {
    let d = Disk::new("existing");
    d.back_up("a.tar.gz", 0);
    d.put("Memo!3", b"newer", 2_000);
    assert!(d.restore(&["a.tar.gz"], "", Existing::KeepNewer).is_empty());
    assert_eq!(d.get("Memo!3").as_deref(), Some("newer"));
    assert_eq!(d.restore(&["a.tar.gz"], "", Existing::NewVersion), ["Tom!1/Memo!3"], "a file that is the same is not doubled");
    assert_eq!(parse_sidecar(&d.get(SIDECAR).unwrap())["Memo!4"].file_type, Some(4353));
    assert_eq!((d.get("Memo!3").as_deref(), d.get("Memo!4").as_deref()), (Some("newer"), Some("first")));
    d.restore(&["a.tar.gz"], "Tom/Memo", Existing::Overwrite);
    assert_eq!(d.get("Memo!3").as_deref(), Some("first"));
}

/// Version 1 is found on the volume whether its host name says so, as
/// Drongo and archives write it, or not, as one copied in on the host.
#[test]
fn version_one_comes_back_onto_itself_however_the_host_has_it_named() {
    let d = Disk::new("twins");
    d.put("Plan!5!1", b"plan", 1_000);
    d.put("Letter!1", b"archived", 1_000);
    d.back_up("a.tar.gz", 0);
    std::fs::rename(d.tom().join("Letter!1"), d.tom().join("Letter")).unwrap();
    d.put("Letter", b"newer", 2_000);
    std::fs::remove_file(d.tom().join("Plan!5!1")).unwrap();
    assert_eq!(d.restore(&["a.tar.gz"], "", Existing::KeepNewer), ["Tom!1/Plan!5!1"]);
    assert_eq!((d.get("Letter").as_deref(), d.get("Letter!1")), (Some("newer"), None));
    d.restore(&["a.tar.gz"], "Tom/Letter!1", Existing::Overwrite);
    assert_eq!((d.get("Letter").as_deref(), d.get("Letter!1")), (Some("archived"), None));
    d.put("Letter", b"newer", 2_000);
    d.restore(&["a.tar.gz"], "Tom/Letter", Existing::NewVersion);
    assert_eq!((d.get("Letter").as_deref(), d.get("Letter!2").as_deref()), (Some("newer"), Some("archived")));
}

#[test]
fn a_copied_container_holds_only_itself_and_leaves_the_increments_alone() {
    let d = Disk::new("container");
    let to = d.dir.join("c.tar.gz");
    let copy = |c: &str| d.v.copy_container(V, c, &to, &Progress::default()).unwrap();
    assert_eq!((copy("Nobody"), copy("Tom/Nothing")), (None, None));
    assert_eq!(copy("tom/notes"), Some(1));
    assert_eq!(manifest(&Place::Archive(to.clone())).unwrap().unwrap().files, 1);
    assert!(d.v.increments(V).is_empty());
    std::fs::remove_dir_all(d.tom().join("Notes")).unwrap();
    assert_eq!(d.restore(&["c.tar.gz"], "", Existing::KeepNewer), ["Tom!1/Notes!1/Fence!1"]);
}

#[test]
fn increments_a_cycle_older_than_the_latest_complete_one_are_obsolete() {
    let d = Disk::new("obsolete");
    d.v.create("B:D:O").unwrap();
    d.v.add_drawer("B:D:O", "FSBackup", "", 0).unwrap();
    let to = Destination::Drawer { volume: "B:D:O".into(), drawer: "FSBackup".into() };
    let now = crate::store::now_unix();
    for _ in 0..3 {
        d.v.back_up(&Target::volume(V), &to, None, 7, &Progress::default()).1.unwrap();
    }
    let set = |n: u32, days: i64, cycle: u32| {
        d.v.db.lock().execute("UPDATE backup_log SET started = ?2, cycle = ?3 WHERE number = ?1", params![n, now - days * 86_400, cycle]).unwrap();
    };
    let obsolete = || d.v.obsolete_increments(V).iter().map(|i| i.number).collect::<Vec<_>>();
    set(3, 0, 7);
    // One that began just a cycle before may hold a file 3 left out.
    set(1, 10, 7);
    set(2, 7, 7);
    assert_eq!(obsolete(), [1]);
    // It is the cycle 3 was made with that counts, not today's.
    set(3, 0, 30);
    assert_eq!(obsolete(), [0; 0]);
    // 2 held every file, so 3 needs none before it.
    set(2, 7, 0);
    assert_eq!(obsolete(), [1]);
    set(3, 0, 6);
    assert_eq!(obsolete(), [1, 2]);
    for i in &d.v.obsolete_increments(V) {
        d.v.delete_increment(i).unwrap();
    }
    assert_eq!(d.v.increments(V).len(), 1);
    assert!(!d.v.drawer_dir("B:D:O", "FSBackup").join("A Increment 1").exists());
}

#[test]
fn an_archive_path_must_be_whole_and_never_names_a_file_already_there() {
    let d = Disk::new("path");
    let at = |n: &str| d.dir.join(n).to_string_lossy().into_owned();
    assert!(archive_file("a.tar.gz", 0).unwrap_err().contains("whole path"));
    assert!(archive_file(&at("a.zip"), 0).unwrap_err().contains(".tar.gz"));
    assert!(archive_file(&at("none/a.tar.gz"), 0).unwrap_err().contains("no folder"));
    let noon = 86_400 * 365 + 43_200 - crate::time::host_utc_offset();
    let first = archive_file(&at("fs-{date}.tar.gz"), noon).unwrap();
    assert_eq!(first, d.dir.join("fs-1971-01-01.tar.gz"));
    std::fs::write(&first, b"").unwrap();
    assert_eq!(archive_file(&at("fs-{date}.tar.gz"), noon).unwrap(), d.dir.join("fs-1971-01-01-2.tar.gz"));
}

/// A backup archive holding a file under each of `names`, exactly as
/// given.
fn forged(to: &Path, names: &[&str]) {
    let mut gz = flate2::write::GzEncoder::new(std::fs::File::create(to).unwrap(), flate2::Compression::fast());
    let manifest = br#"{"format":1,"volume":"A:D:O","container":"","started":1,"full":true,"files":1,"drawers":[]}"#;
    let mut add = |name: &str, data: &[u8]| {
        let mut h = tar::Header::new_gnu();
        h.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
        h.set_entry_type(tar::EntryType::Regular);
        h.set_size(data.len() as u64);
        h.set_mtime(1);
        h.set_cksum();
        gz.write_all(h.as_bytes()).unwrap();
        let mut block = data.to_vec();
        block.resize(data.len().next_multiple_of(512), 0);
        gz.write_all(&block).unwrap();
    };
    add("Backup.json", manifest);
    for n in names {
        add(n, b"x");
    }
    gz.write_all(&[0; 1024]).unwrap();
    gz.finish().unwrap();
}

#[test]
fn an_archive_naming_files_outside_the_drawers_puts_none_there() {
    let d = Disk::new("escape");
    forged(&d.dir.join("a.tar.gz"), &["../evil", "Tom/../../evil", "/evil", "Tom/..\\evil", "loose", "Tom/Good"]);
    assert_eq!(d.restore(&["a.tar.gz"], "", Existing::Overwrite), ["Tom!1/Good!1"]);
    let mut found = Vec::new();
    let mut dirs = vec![d.dir.clone()];
    while let Some(p) = dirs.pop() {
        for e in std::fs::read_dir(p).unwrap().flatten() {
            if e.path().is_dir() {
                dirs.push(e.path());
            } else if e.file_name().to_string_lossy().contains("evil") {
                found.push(e.path());
            }
        }
    }
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_damaged_archive_is_an_error_and_what_it_gave_is_whole() {
    let d = Disk::new("damaged");
    d.back_up("a.tar.gz", 0);
    let whole = std::fs::read(d.dir.join("a.tar.gz")).unwrap();
    let bad = d.dir.join("bad.tar.gz");
    let place = Place::Archive(bad.clone());
    for cut in (0..whole.len()).step_by(7) {
        std::fs::write(&bad, &whole[..cut]).unwrap();
        d.put("Memo!3", b"mine", 1);
        let mut r = Restore::new(&d.v, V, "Tom/Memo", Existing::Overwrite);
        let _ = r.from(&place, &Progress::default(), &mut |_| Verdict::Restore);
        assert!(matches!(d.get("Memo!3").as_deref(), Some("mine" | "first")), "{:?}", d.get("Memo!3"));
    }
    for at in (0..whole.len()).step_by(5) {
        let mut b = whole.clone();
        b[at] ^= 0x55;
        std::fs::write(&bad, &b).unwrap();
        let _ = Restore::new(&d.v, V, "", Existing::Overwrite).from(&place, &Progress::default(), &mut |_| Verdict::Restore);
    }
    std::fs::write(&bad, b"not an archive").unwrap();
    assert!(manifest(&place).unwrap_err().to_string().contains("not a Drongo backup archive"));
}

/// Run the tests' side of scripts/parc-mirror.py; false without Python.
fn parc_mirror(args: &[&str]) -> bool {
    let python = |args: &[&str]| std::process::Command::new("python3").current_dir(env!("CARGO_MANIFEST_DIR")).args(args).output();
    if !python(&["--version"]).is_ok_and(|o| o.status.success()) {
        eprintln!("not checked: there is no python3");
        return false;
    }
    let o = python(&[&["scripts/parc_mirror_test.py"], args].concat()).unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    true
}

#[test]
fn the_parc_archive_script_passes_its_own_tests() {
    parc_mirror(&[]);
}

#[test]
fn an_archive_of_the_parc_archive_script_restores_with_names_types_dates_and_authors() {
    let d = Disk::new("parc");
    let archive = d.dir.join("Cyan.tar.gz");
    if !parc_mirror(&["--sample", archive.to_str().unwrap()]) {
        return;
    }
    assert_eq!(d.restore(&["Cyan.tar.gz"], "Cedar6.1/Top", Existing::KeepNewer), ["Cedar6.1!1/Top!1/DLion.germ!9", "Cedar6.1!1/Top!1/Read.me!12", "Cedar6.1!1/Top!1/Old.dm!1_!1/Bravo.State!1"], "a folder of it alone");
    assert_eq!(d.restore(&["Cyan.tar.gz"], "", Existing::NewVersion), ["Cedar6.1!1/.what?!2"], "the rest, beside what is there");
    let dir = d.v.drawer_dir(V, "Cedar6.1");
    let files = |folder: &str| -> Vec<_> {
        let share = crate::store::Share { server: V.into(), volume: "Cedar6.1".into(), dir: dir.join(folder) };
        let tree = crate::xns::filing::tree::Tree::of(share);
        let node = crate::xns::filing::tree::Node::In { share: 0, rel: PathBuf::new() };
        let shown = |c: crate::xns::filing::tree::Child| (String::from_utf8(c.name()).unwrap(), c.version(), c.meta.file_type, c.meta.created_on, c.meta.created_by.map(|u| u[2].clone()));
        tree.children(&node).into_iter().filter(|c| !c.is_dir).map(shown).collect()
    };
    let unix = |t: i64| u32::try_from(t + crate::xns::filing::tree::XEROX_EPOCH).ok();
    assert_eq!(files(""), [(".what?".into(), 2, Some(4102), Some(3650), None)]);
    assert_eq!(files("Top"), [
        ("DLion.germ".into(), 9, Some(4101), unix(519_149_750), Some("Atkinson.pa".into())),
        ("Read.me".into(), 12, Some(2), unix(478_434_567), Some("Murray.PA".into())),
    ]);
    assert_eq!(files("Top/Old.dm!1_")[0].4.as_deref(), Some("A=B"));
    assert_eq!(std::fs::read(dir.join("Top/Read.me!12")).unwrap(), b"text\r");
}
