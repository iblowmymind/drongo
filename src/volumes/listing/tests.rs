use super::super::rights::{READ, WRITE};
use super::*;

fn volumes(tag: &str) -> (Volumes, PathBuf) {
    let d = std::env::temp_dir().join(format!("drongo-listing-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let v = Volumes::open(&d).unwrap();
    for (volume, drawer, owner) in [("Slate:D:O", "Memos", "Ada:D:O"), ("Slate:D:O", "Tools", "Ben:D:O"), ("Marble:D:O", "Memos", "Ada:D:O")] {
        v.create(volume).unwrap();
        v.add_drawer(volume, drawer, owner, 0).unwrap();
    }
    v.set_access("Slate:D:O", "Memos", EVERYONE, READ).unwrap();
    v.set_access("Marble:D:O", "Memos", EVERYONE, READ | WRITE).unwrap();
    (v, d)
}

#[test]
fn a_volumes_drawers_are_summed_up_without_their_access_lists() {
    let (v, d) = volumes("summary");
    let s = v.summaries("slate:d:o").unwrap();
    let of = |n: &str| s.iter().find(|x| x.name == n).unwrap();
    assert_eq!((of("Memos").owner.as_str(), of("Memos").entries, of("Memos").everyone), ("Ada:D:O", 2, READ));
    assert_eq!((of("Tools").entries, of("Tools").everyone), (1, 0));
    // The desktop directory every volume has counts too.
    assert_eq!(v.drawer_counts().unwrap()["Slate:D:O"], s.len());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn access_entries_are_found_on_every_volume_by_member_and_by_right() {
    let (v, d) = volumes("entries");
    let find = |e: Entries| v.entries(&Entries { limit: 100, ..e }).unwrap();
    let (total, ada) = find(Entries { member: "ada".into(), ..Default::default() });
    assert_eq!((total, ada.iter().map(|g| g.volume.as_str()).collect::<Vec<_>>()), (2, vec!["Marble:D:O", "Slate:D:O"]));
    let writable = find(Entries { member: EVERYONE.into(), exactly: true, rights: WRITE, ..Default::default() }).1;
    assert_eq!(writable.iter().map(|g| (g.volume.as_str(), g.drawer.as_str())).collect::<Vec<_>>(), [("Marble:D:O", "Memos")]);
    // The desktop directory has two entries of its own.
    let (total, page) = v.entries(&Entries { volume: "Slate:D:O".into(), offset: 1, limit: 1, ..Default::default() }).unwrap();
    assert_eq!((total, page.len()), (5, 1), "a page, and the count of all");
    assert_eq!(v.named("ADA:d:o").unwrap(), (2, 2));
    assert_eq!(v.owned("Ben:D:O").unwrap(), [("Slate:D:O".to_string(), "Tools".to_string())]);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_drawers_pages_are_not_counted_again_within_the_minute() {
    let (v, d) = volumes("pages");
    let file = v.drawer_dir("Slate:D:O", "Memos").join("a");
    std::fs::write(&file, [0; 513]).unwrap();
    assert_eq!(v.pages_lately("Slate:D:O", "Memos"), 2);
    std::fs::write(&file, [0; 5000]).unwrap();
    assert_eq!((v.pages_lately("Slate:D:O", "memos"), v.pages("Slate:D:O", "Memos")), (2, 10));
    let _ = std::fs::remove_dir_all(d);
}
