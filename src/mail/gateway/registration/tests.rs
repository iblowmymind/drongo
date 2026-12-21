use super::*;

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
