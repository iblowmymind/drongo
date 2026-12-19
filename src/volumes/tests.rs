use super::*;

fn volumes(tag: &str) -> Volumes {
    let d = std::env::temp_dir().join(format!("drongo-volumes-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Volumes::open(&d).unwrap()
}

#[test]
fn a_drawer_is_a_folder_on_its_volume_with_its_owner_granted_full_access() {
    let v = volumes("drawer");
    assert!(v.create("Finance:Unit 3:Acme").unwrap());
    assert!(!v.create("finance:unit 3:acme").unwrap());
    assert!(v.add_drawer("Finance:Unit 3:Acme", "Jansen", "Debbie M. Jansen:Unit 3:Acme", 0).unwrap());
    assert!(v.drawer_dir("Finance:Unit 3:Acme", "Jansen").is_dir());
    // ':' can't be in a host name: it is escaped.
    assert!(v.dir("Finance:Unit 3:Acme").ends_with("Finance%3AUnit 3%3AAcme"));
    let d = v.drawer("Finance:Unit 3:Acme", "jansen").unwrap().unwrap();
    assert_eq!(d.access, vec![("Debbie M. Jansen:Unit 3:Acme".to_string(), rights::ALL)]);
    // Only an online volume is served.
    assert!(v.shares().is_empty());
    v.set_state("Finance:Unit 3:Acme", State::Online).unwrap();
    assert_eq!(v.shares().len(), 1);
}

#[test]
fn renaming_a_drawer_moves_its_folder_and_keeps_its_access_list() {
    let v = volumes("rename");
    v.create("F:D:O").unwrap();
    v.add_drawer("F:D:O", "Documentation 1987", "Jim:D:O", 0).unwrap();
    v.set_access("F:D:O", "Documentation 1987", "*:D:O", rights::READ).unwrap();
    std::fs::write(v.drawer_dir("F:D:O", "Documentation 1987").join("a"), [0; 600]).unwrap();
    v.change_drawer("F:D:O", "Documentation 1987", "Documentation 1988", "Jim:D:O", 100).unwrap();
    let d = v.drawer("F:D:O", "Documentation 1988").unwrap().unwrap();
    assert_eq!((d.page_limit, d.access.len()), (100, 2));
    assert_eq!(v.pages("F:D:O", "Documentation 1988"), 2);
    v.delete_drawer("F:D:O", "Documentation 1988").unwrap();
    assert!(v.drawers("F:D:O").unwrap().is_empty() && !v.drawer_dir("F:D:O", "Documentation 1988").exists());
}
