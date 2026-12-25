use super::*;
use crate::xns::filing::tree;

fn volumes(tag: &str) -> Volumes {
    let d = std::env::temp_dir().join(format!("drongo-volumes-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Volumes::open(&d).unwrap()
}

#[test]
fn a_drawer_is_a_folder_on_its_volume_with_its_owner_granted_full_access() {
    let v = volumes("drawer");
    assert_eq!(v.create("Finance:Unit 3:Acme").unwrap(), Added::Yes);
    assert_eq!(v.create("finance:unit 3:acme").unwrap(), Added::Exists);
    assert_eq!(v.add_drawer("Finance:Unit 3:Acme", "Jansen", "Debbie M. Jansen:Unit 3:Acme", 0).unwrap(), Added::Yes);
    assert!(v.drawer_dir("Finance:Unit 3:Acme", "Jansen").is_dir());
    // ':' can't be in a host name: it is escaped.
    assert!(v.dir("Finance:Unit 3:Acme").ends_with("Finance%3AUnit 3%3AAcme"));
    let d = v.drawer("Finance:Unit 3:Acme", "jansen").unwrap().unwrap();
    assert_eq!(d.access, vec![("Debbie M. Jansen:Unit 3:Acme".to_string(), rights::ALL)]);
    // Only an online volume is served.
    assert!(v.shares().is_empty());
    v.set_state("Finance:Unit 3:Acme", State::Online).unwrap();
    // Jansen's drawer and the volume's desktop directory.
    assert_eq!(v.shares().len(), 2);
}

#[test]
fn renaming_a_drawer_moves_its_folder_and_keeps_its_access_list() {
    let v = volumes("rename");
    v.create("F:D:O").unwrap();
    v.add_drawer("F:D:O", "Documentation 1987", "Jim:D:O", 0).unwrap();
    v.set_access("F:D:O", "Documentation 1987", "*:D:O", rights::READ).unwrap();
    std::fs::write(v.drawer_dir("F:D:O", "Documentation 1987").join("a"), [0; 600]).unwrap();
    let old = v.drawer("F:D:O", "Documentation 1987").unwrap().unwrap();
    assert!(v.change_drawer("F:D:O", "Documentation 1987", &Drawer { name: "Documentation 1988".into(), owner: "Jim:D:O".into(), page_limit: 100, ..old }).unwrap());
    let d = v.drawer("F:D:O", "Documentation 1988").unwrap().unwrap();
    assert_eq!((d.page_limit, d.access.len()), (100, 2));
    assert_eq!(v.pages("F:D:O", "Documentation 1988"), 2);
    v.delete_drawer("F:D:O", "Documentation 1988").unwrap();
    assert!(v.drawers("F:D:O").unwrap().iter().all(|d| d.name == DESKTOPS) && !v.drawer_dir("F:D:O", "Documentation 1988").exists());
}

#[test]
fn a_host_drawer_serves_an_outside_folder_in_place_and_deleting_it_leaves_the_folder() {
    let v = volumes("host");
    let outside = std::env::temp_dir().join(format!("drongo-mirror-{}", std::process::id()));
    std::fs::create_dir_all(outside.join("Cedar")).unwrap();
    std::fs::write(outside.join("Cedar").join("Readme.tioga"), b"hi").unwrap();
    v.create("Indigo:PARC:Xerox").unwrap();
    v.set_state("Indigo:PARC:Xerox", State::Online).unwrap();
    assert_eq!(v.add_host_drawer("Indigo:PARC:Xerox", "Cedar", "Smith:PARC:Xerox", &outside.join("Cedar")).unwrap(), Added::Yes);
    assert!(v.add_host_drawer("Indigo:PARC:Xerox", "Nowhere", "Smith:PARC:Xerox", &outside.join("missing")).is_err());
    let share = v.shares().into_iter().find(|s| s.volume == "Cedar").unwrap();
    assert!(share.dir.join("Readme.tioga").is_file());
    assert_eq!(v.drawer("Indigo:PARC:Xerox", "Cedar").unwrap().unwrap().host, Some(outside.join("Cedar").canonicalize().unwrap()));
    let old = v.drawer("Indigo:PARC:Xerox", "Cedar").unwrap().unwrap();
    assert!(v.change_drawer("Indigo:PARC:Xerox", "Cedar", &Drawer { name: "Cedar 5.3".into(), ..old }).unwrap());
    assert!(outside.join("Cedar").join("Readme.tioga").is_file());
    v.delete_drawer("Indigo:PARC:Xerox", "Cedar 5.3").unwrap();
    assert!(outside.join("Cedar").join("Readme.tioga").is_file());
    assert!(v.drawer("Indigo:PARC:Xerox", "Cedar 5.3").unwrap().is_none());
    let _ = std::fs::remove_dir_all(&outside);
}

#[test]
fn every_volume_has_a_desktop_directory_anyone_may_add_to_and_renaming_or_deleting_the_volume_carries_it() {
    let v = volumes("desktops");
    v.create("F:D:O").unwrap();
    let d = v.drawer("F:D:O", "Desktops").unwrap().unwrap();
    assert_eq!(d.owner, DESKTOPS_OWNER);
    assert!(d.access.contains(&("*:*:*".to_string(), rights::READ | rights::ADD | rights::REMOVE)), "{:?}", d.access);
    assert!(v.is_empty("F:D:O"));
    std::fs::write(v.drawer_dir("F:D:O", "Desktops").join("Jim"), [1; 10]).unwrap();
    assert!(!v.is_empty("F:D:O"));
    assert!(v.rename("F:D:O", "G:D:O").unwrap());
    assert!(v.drawer_dir("G:D:O", "Desktops").join("Jim").is_file());
    assert!(v.volume("F:D:O").unwrap().is_none());
    v.delete("G:D:O").unwrap();
    assert!(v.volumes().unwrap().is_empty() && !v.dir("G:D:O").exists());
}

#[test]
fn a_drawer_given_anothers_name_is_left_as_it_was() {
    let v = volumes("rename-taken");
    v.create("F:D:O").unwrap();
    for d in ["Plans", "Notes"] {
        v.add_drawer("F:D:O", d, "Jim:D:O", 0).unwrap();
        std::fs::write(v.drawer_dir("F:D:O", d).join(d), b"x").unwrap();
    }
    let old = v.drawer("F:D:O", "Plans").unwrap().unwrap();
    assert!(!v.change_drawer("F:D:O", "Plans", &Drawer { name: "notes".into(), owner: "Tom:D:O".into(), ..old.clone() }).unwrap());
    assert_eq!(v.drawer("F:D:O", "Plans").unwrap(), Some(old));
    assert!(v.drawer_dir("F:D:O", "Plans").join("Plans").is_file() && v.drawer_dir("F:D:O", "Notes").join("Notes").is_file());
}

#[test]
fn a_volume_name_is_checked_as_the_sds_administration_commands_check_it() {
    assert_eq!(volume_name_problem("Finance:Unit 3:Acme"), None);
    for (bad, why) in [
        ("Fin*ance:D:O", "Illegal character."),
        ("Fin\u{e9}:D:O", "Volume names must only contain printable ASCII text characters."),
        (":D:O", "Minimum number of characters is 1"),
    ] {
        assert_eq!(volume_name_problem(bad).as_deref(), Some(why), "{bad}");
    }
    assert!(volume_name_problem(&format!("{}:D:O", "x".repeat(41))).is_some_and(|w| w.ends_with("40")));
}

#[test]
fn a_volume_past_the_most_there_can_be_is_refused_as_that_not_as_a_name_taken() {
    let v = volumes("full");
    for i in 0..MAX_VOLUMES {
        assert_eq!(v.create(&format!("V{i}:D:O")).unwrap(), Added::Yes);
    }
    assert_eq!(v.create("One More:D:O").unwrap(), Added::Full);
}

#[test]
fn a_scavenge_deletes_temporary_files_and_nothing_outside_the_directory() {
    let v = volumes("temporary");
    v.create("Vol").unwrap();
    v.add_drawer("Vol", "Memos", "", 0).unwrap();
    let dir = v.drawer_dir("Vol", "Memos");
    for f in ["Draft", "Kept", "../Beside"] {
        std::fs::write(dir.join(f), b"one").unwrap();
    }
    let mut side = tree::Sidecar::default();
    for (host, temporary) in [("Draft", true), ("Kept", false), ("../Beside", true)] {
        side.insert(host.to_string(), tree::Meta { temporary, ..tree::Meta::default() });
    }
    std::fs::write(dir.join(tree::SIDECAR), tree::format_sidecar(&side)).unwrap();
    v.scavenge("Vol", false, false, &|_| "today".to_string()).unwrap();
    assert!(!dir.join("Draft").exists(), "a temporary file nobody has open");
    assert!(dir.join("Kept").exists());
    let beside = |d: &std::path::Path| d.join("Beside").exists();
    let root = dir.parent().unwrap();
    let moved = std::fs::read_dir(root).unwrap().flatten().any(|e| beside(&e.path()));
    assert!(beside(root) || moved, "a line that names a file elsewhere deletes nothing");
}

#[test]
fn a_scavenge_gives_two_files_of_one_name_and_version_versions_of_their_own() {
    let v = volumes("same-version");
    v.create("Vol").unwrap();
    v.add_drawer("Vol", "Memos", "", 0).unwrap();
    let dir = v.drawer_dir("Vol", "Memos");
    std::fs::write(dir.join("Plan"), b"one").unwrap();
    std::fs::write(dir.join("Plan copy"), b"two").unwrap();
    let side = tree::parse_sidecar("Plan copy\tname=plan");
    std::fs::write(dir.join(tree::SIDECAR), tree::format_sidecar(&side)).unwrap();
    let date = |_: i64| "today".to_string();
    let faults = |r: scavenge::Report| r.problems.into_iter().map(|p| (p.name, p.faults)).collect::<Vec<_>>();
    assert_eq!(faults(v.scavenge("Vol", false, false, &date).unwrap()), [("Memos/Plan copy!2".to_string(), vec![scavenge::Fault::VersionTaken])]);
    let side = tree::parse_sidecar(&std::fs::read_to_string(dir.join(tree::SIDECAR)).unwrap());
    assert_eq!(side["Plan copy!2"].name.as_deref(), Some(&b"plan"[..]));
    assert_eq!(std::fs::read(dir.join("Plan copy!2")).unwrap(), b"two");
    assert_eq!(faults(v.scavenge("Vol", false, false, &date).unwrap()), []);
    // `Re%3A` was copied in on the host: it is Re:, as the other one is.
    std::fs::write(dir.join("Re%3A"), b"one").unwrap();
    std::fs::write(dir.join("Zeta"), b"two").unwrap();
    let side = tree::parse_sidecar("Zeta\tname=re:");
    std::fs::write(dir.join(tree::SIDECAR), tree::format_sidecar(&side)).unwrap();
    let faults = faults(v.scavenge("Vol", false, false, &date).unwrap());
    assert!(faults.contains(&("Memos/Zeta!2".to_string(), vec![scavenge::Fault::VersionTaken])), "{faults:?}");
}

#[cfg(unix)]
#[test]
fn a_scavenge_does_not_follow_a_link_out_of_the_volume() {
    let v = volumes("link");
    v.create("Vol").unwrap();
    v.add_drawer("Vol", "Memos", "", 0).unwrap();
    let outside = v.drawer_dir("Vol", "Memos").parent().unwrap().parent().unwrap().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("Draft"), b"one").unwrap();
    let mut side = tree::Sidecar::default();
    side.insert("Draft".to_string(), tree::Meta { temporary: true, ..tree::Meta::default() });
    std::fs::write(outside.join(tree::SIDECAR), tree::format_sidecar(&side)).unwrap();
    std::os::unix::fs::symlink(&outside, v.drawer_dir("Vol", "Memos").join("Link")).unwrap();
    v.scavenge("Vol", false, false, &|_| "today".to_string()).unwrap();
    assert!(outside.join("Draft").exists());
}
