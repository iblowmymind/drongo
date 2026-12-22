use super::*;

#[test]
fn a_foreign_domain_with_an_accented_name_is_found_in_either_case() {
    let db = Database::memory(Name::new("", "Drongo", "Xerox"));
    let east = Name::new("East Mail", "Drongo", "Xerox");
    add(&db, "S\u{e9}r", "Xerox", &east).unwrap();
    assert_eq!(gateways(&db, "S\u{f9}r", "xerox"), Some(vec![east]));
    let s = crate::mail::gateway::tests::store("accented");
    s.add_foreign_gateway("far:1", &[]).unwrap().unwrap();
    s.add_foreign_domain("S\u{e9}r:Xerox", "far:1").unwrap().unwrap();
    assert_eq!(s.foreign_domain("S\u{f9}r:xerox").as_deref(), Some("far:1"));
}

#[test]
fn a_foreign_domain_is_registered_as_sds_lays_it_out() {
    let db = Database::memory(Name::new("", "Drongo", "Xerox"));
    let (east, west) = (Name::new("East Mail", "Drongo", "Xerox"), Name::new("West Mail", "Drongo", "Xerox"));
    add(&db, "Far", "Xerox", &east).unwrap();
    add(&db, "Far", "Xerox", &east).unwrap();
    add(&db, "Far", "Xerox", &west).unwrap();
    let e = Name::new("FarXerox", "...", "...");
    assert_eq!(chs::item_string(&db.retrieve_item(&e, 10011).unwrap().1).as_deref(), Some("Mail Gateway to Far:Xerox"));
    assert_eq!(db.retrieve_members(&e, 20006).unwrap().1, [east.clone(), west.clone()]);
    assert_eq!(db.retrieve_item(&e, 20007).unwrap().1, name_item(&Name::new("", "Far", "Xerox")));
    assert_eq!(gateways(&db, "far", "xerox"), Some(vec![east.clone(), west.clone()]));
    assert_eq!(gateways(&db, "Fa", "rXerox"), None, "another domain cut to the same entry");
    delete(&db, "Far", "Xerox", &east).unwrap();
    assert_eq!(gateways(&db, "Far", "Xerox"), Some(vec![west.clone()]));
    delete(&db, "Far", "Xerox", &west).unwrap();
    assert!(db.lookup(&e).is_err(), "the entry goes with the last gateway");
    assert_eq!(entry(&"d".repeat(20), &"o".repeat(30)).object.len(), 40);
}
