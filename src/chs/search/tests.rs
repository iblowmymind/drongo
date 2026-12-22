use super::*;
use crate::chs::string_item;

fn db() -> Database {
    let d = Database::memory(Name::new("", "Lab", "Xerox"));
    d.create_organization("Xerox").unwrap();
    d.create_organization("Rank").unwrap();
    for (o, n) in [("Xerox", "Lab"), ("Xerox", "Plant"), ("Rank", "Lab")] {
        d.create_domain(o, n).unwrap();
    }
    for (n, kind, text) in [
        ("Maria Reed:Lab:Xerox", property::USER, "Optics"),
        ("Omar Marsh:Plant:Xerox", property::USER, "Toner"),
        ("Marble:Lab:Rank", property::FILE_SERVICE, "Archive"),
        ("Markers:Lab:Xerox", property::USER_GROUP, "Pens"),
        ("Zed:Lab:Xerox", property::USER, ""),
    ] {
        let n = name(n);
        d.create_object(&n).unwrap();
        d.add_item(&n, kind, &string_item(text)).unwrap();
    }
    d.create_object(&name("Thing:Lab:Xerox")).unwrap();
    d.create_alias(&name("Marmot:Lab:Xerox"), &name("Zed:Lab:Xerox")).unwrap();
    d
}

fn name(s: &str) -> Name {
    Name::parse(s, &Name::new("", "Lab", "Xerox"))
}

fn names(p: &Page) -> Vec<String> {
    p.hits.iter().map(|h| h.name.to_string()).collect()
}

fn ask(text: &str) -> Query {
    Query { text: text.into(), limit: 100, ..Query::default() }
}

#[test]
fn a_search_finds_part_of_a_name_or_alias_in_every_domain_and_counts_each_kind() {
    let p = db().search(&ask("mar")).unwrap();
    assert_eq!(names(&p), ["Marble:Lab:Rank", "Maria Reed:Lab:Xerox", "Markers:Lab:Xerox", "Omar Marsh:Plant:Xerox", "Zed:Lab:Xerox"]);
    assert_eq!(p.total, 5);
    assert_eq!(p.kinds, [(Some(property::USER), 3), (Some(property::USER_GROUP), 1), (Some(property::FILE_SERVICE), 1)]);
    assert_eq!(p.hits[1].description.as_deref(), Some("Optics"));
    assert_eq!(p.hits[4].alias, Some(name("Marmot:Lab:Xerox")), "found by its alias");
    assert_eq!(p.hits[0].alias, None);
}

#[test]
fn a_search_narrows_by_kind_domain_and_the_parts_after_a_colon() {
    let d = db();
    let users = Query { kinds: vec![Some(property::USER)], ..ask("mar") };
    assert_eq!(names(&d.search(&users).unwrap()), ["Maria Reed:Lab:Xerox", "Omar Marsh:Plant:Xerox", "Zed:Lab:Xerox"]);
    let lab = Query { organization: "xerox".into(), domain: "LAB".into(), ..ask("") };
    let p = d.search(&lab).unwrap();
    assert_eq!((p.total, p.kinds.last()), (4, Some(&(None, 1))), "an object with no kind is counted too");
    assert_eq!(names(&d.search(&Query { kinds: vec![None], ..lab.clone() }).unwrap()), ["Thing:Lab:Xerox"]);
    let some = d.search(&Query { kinds: vec![Some(property::USER_GROUP), None], ..lab }).unwrap();
    assert_eq!((names(&some), some.total), (vec!["Markers:Lab:Xerox".to_string(), "Thing:Lab:Xerox".to_string()], 2), "several kinds together");
    assert_eq!(names(&d.search(&ask("m*r:plant")).unwrap()), ["Omar Marsh:Plant:Xerox"]);
    assert!(d.search(&ask("%")).unwrap().hits.is_empty(), "% is a character, not a wildcard");
}

#[test]
fn a_search_returns_the_page_asked_for_in_the_order_asked_for() {
    let d = db();
    let second = d.search(&Query { offset: 2, limit: 2, ..ask("") }).unwrap();
    assert_eq!((second.total, names(&second)), (6, vec!["Markers:Lab:Xerox".to_string(), "Omar Marsh:Plant:Xerox".into()]));
    let down = d.search(&Query { order: Order::Domain, descending: true, limit: 1, ..ask("") }).unwrap();
    assert_eq!(names(&down), ["Omar Marsh:Plant:Xerox"]);
}

#[test]
fn each_domain_is_listed_with_how_many_objects_it_holds() {
    let sizes = db().domain_sizes().unwrap();
    assert_eq!(sizes, [("Rank".into(), "Lab".into(), 1), ("Xerox".into(), "Lab".into(), 4), ("Xerox".into(), "Plant".into(), 1)]);
}

#[test]
fn a_names_groups_are_those_is_member_says_it_is_in() {
    let d = db();
    for g in ["Everyone", "Staff", "Readers", "Others", "Loop"] {
        crate::xns::add_group(&d, &name(g), "").unwrap();
    }
    d.add_member(&name("Staff"), property::MEMBERS, &name("Maria Reed")).unwrap();
    d.add_member(&name("Readers"), property::MEMBERS, &name("Staff")).unwrap();
    d.add_member(&name("Everyone"), property::MEMBERS, &name("*:Lab:Xerox")).unwrap();
    d.add_member(&name("Others"), property::MEMBERS, &name("Omar Marsh:Plant:Xerox")).unwrap();
    // Two groups in each other do not go round for ever.
    d.add_member(&name("Loop"), property::MEMBERS, &name("Readers")).unwrap();
    d.add_member(&name("Staff"), property::MEMBERS, &name("Loop")).unwrap();
    let who = name("Maria Reed");
    let mut got: Vec<(String, String)> = d.groups_of(&who).unwrap().into_iter().map(|m| (m.group.object, m.through.object)).collect();
    got.sort();
    let want = [("Everyone", "*"), ("Loop", "Readers"), ("Readers", "Staff"), ("Staff", "Maria Reed")];
    assert_eq!(got, want.map(|(a, b)| (a.to_string(), b.to_string())));
    for g in ["Everyone", "Staff", "Readers", "Others", "Loop"] {
        let is = d.is_member(&name(g), property::MEMBERS, property::MEMBERS, &who).unwrap().0;
        assert_eq!(is, got.iter().any(|(n, _)| n == g), "{g}");
    }
}
