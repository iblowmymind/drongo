use super::*;

fn db() -> Database {
    let d = Database::memory(Name::new("", "Dev", "Drongo"));
    d.create_organization("Drongo").unwrap();
    d.create_domain("Drongo", "Dev").unwrap();
    d
}

fn n(s: &str) -> Name {
    Name::parse(s, &Name::new("", "Dev", "Drongo"))
}

#[test]
fn objects_are_created_found_by_pattern_and_deleted() {
    let d = db();
    d.create_object(&n("Tom Sawyer")).unwrap();
    d.create_object(&n("Becky Thatcher")).unwrap();
    assert_eq!(d.lookup(&n("tom*")).unwrap(), Name::new("Tom Sawyer", "Dev", "Drongo"));
    assert_eq!(d.list_objects(&n("*"), property::ALL).unwrap(), ["Becky Thatcher", "Tom Sawyer"]);
    assert!(matches!(d.create_object(&n("TOM SAWYER")), Err(Error::Update { problem: UpdateProblem::NoChange, found: true, .. })));
    d.delete_object(&n("Tom Sawyer")).unwrap();
    assert_eq!(d.lookup(&n("Tom*")), Err(Error::Argument(ArgumentProblem::NoSuchObject, Which::First)));
}

#[test]
fn names_outside_the_database_or_badly_formed_are_refused() {
    let d = db();
    assert_eq!(d.lookup(&n("x:Nowhere:Drongo")), Err(Error::Argument(ArgumentProblem::NoSuchDomain, Which::First)));
    assert_eq!(d.lookup(&n("x:Dev:Nobody")), Err(Error::Argument(ArgumentProblem::NoSuchOrganization, Which::First)));
    assert_eq!(d.create_object(&n("a*b")), Err(Error::Argument(ArgumentProblem::IllegalObjectName, Which::First)));
    assert_eq!(d.create_object(&n(&"x".repeat(41))), Err(Error::Argument(ArgumentProblem::IllegalObjectName, Which::First)));
    for name in ["Smith, John", "Room #3", "<Print>"] {
        assert!(d.create_object(&n(name)).is_ok(), "{name}: only * is refused");
    }
}

#[test]
fn an_alias_stands_for_its_object_until_deleted() {
    let d = db();
    d.create_object(&n("Tom Sawyer")).unwrap();
    assert_eq!(d.create_alias(&n("TS"), &n("Tom Sawyer")).unwrap(), Name::new("Tom Sawyer", "Dev", "Drongo"));
    assert_eq!(d.lookup(&n("ts")).unwrap().object, "Tom Sawyer");
    assert_eq!(d.list_aliases(&n("*")).unwrap(), ["TS"]);
    assert_eq!(d.list_objects(&n("*"), property::ALL).unwrap(), ["Tom Sawyer"]);
    assert_eq!(d.aliases_of(&n("TS")).unwrap().1, [Name::new("TS", "Dev", "Drongo")]);
    d.delete_alias(&n("TS")).unwrap();
    assert!(d.lookup(&n("TS")).is_err());
    assert!(d.lookup(&n("Tom Sawyer")).is_ok());
}

#[test]
fn items_are_added_retrieved_changed_and_deleted() {
    let d = db();
    d.create_object(&n("Printer")).unwrap();
    d.add_item(&n("Printer"), property::PRINT_SERVICE, &[1, 2, 3]).unwrap();
    assert_eq!(d.retrieve_item(&n("Printer"), property::PRINT_SERVICE).unwrap().1, [1, 2, 3]);
    assert!(matches!(d.add_item(&n("Printer"), property::PRINT_SERVICE, &[9]), Err(Error::Update { problem: UpdateProblem::NoChange, .. })));
    d.change_item(&n("Printer"), property::PRINT_SERVICE, &[4]).unwrap();
    assert_eq!(d.properties(&n("Printer")).unwrap().1, [property::PRINT_SERVICE]);
    assert_eq!(d.retrieve_members(&n("Printer"), property::PRINT_SERVICE), Err(Error::Property(PropertyProblem::WrongType, n("Printer"))));
    // SDS 14 CHIsMemberClosureImpl reports only noSuchObject and missing
    // from the group's lookup; wrongType (0x15) is no member.
    assert_eq!(d.is_member(&n("Printer"), property::PRINT_SERVICE, property::PRINT_SERVICE, &n("Printer")), Ok((false, n("Printer"))));
    d.delete_property(&n("Printer"), property::PRINT_SERVICE).unwrap();
    assert_eq!(d.retrieve_item(&n("Printer"), property::PRINT_SERVICE), Err(Error::Property(PropertyProblem::Missing, n("Printer"))));
}

#[test]
fn group_membership_follows_patterns_and_nested_groups() {
    let d = db();
    for o in ["Staff", "Admins", "Tom Sawyer", "Huck Finn"] {
        d.create_object(&n(o)).unwrap();
    }
    d.add_group(&n("Admins"), property::MEMBERS, &[n("Tom Sawyer")]).unwrap();
    d.add_group(&n("Staff"), property::MEMBERS, &[n("Admins")]).unwrap();
    assert!(d.is_member(&n("Staff"), property::MEMBERS, property::MEMBERS, &n("Tom Sawyer")).unwrap().0);
    assert!(!d.is_member(&n("Staff"), property::MEMBERS, property::ALL, &n("Tom Sawyer")).unwrap().0, "no secondary property, no nesting");
    assert!(!d.is_member(&n("Staff"), property::MEMBERS, property::MEMBERS, &n("Huck Finn")).unwrap().0);
    d.add_member(&n("Staff"), property::MEMBERS, &n("*:Dev:Drongo")).unwrap();
    assert!(d.is_member(&n("Staff"), property::MEMBERS, property::ALL, &n("Huck Finn")).unwrap().0);
    d.delete_member(&n("Staff"), property::MEMBERS, &n("*")).unwrap();
    assert_eq!(d.retrieve_members(&n("Staff"), property::MEMBERS).unwrap().1, [n("Admins")]);
}

#[test]
fn passwords_are_kept_only_as_sealed_keys_and_checked_by_them() {
    let d = db();
    d.create_object(&n("Tom Sawyer")).unwrap();
    d.set_password(&n("Tom Sawyer"), "Fence").unwrap();
    assert!(d.check_password(&n("tom sawyer"), "fence"));
    assert!(!d.check_password(&n("Tom Sawyer"), "paint"));
    assert_eq!(d.simple_key(&n("Tom Sawyer")), Some(crate::xns::authentication::hash("fence")));
    let raw: Vec<u8> = d.db.lock().query_row("SELECT strong FROM keys", [], |r| r.get(0)).unwrap();
    assert!(!raw.windows(8).any(|w| w == crypto::strong_key("fence")), "the strong key is sealed");
}

#[test]
fn an_item_keeps_the_bytes_of_a_name_with_accented_letters() {
    // "M", a floating diaeresis and "u" as a workstation sends them.
    let sent = "M\u{c8}uller";
    let item = string_item(sent);
    assert_eq!(item, [7, 0x4dc8, 0x756c, 0x6c65, 0x7200]);
    assert_eq!(item_string(&item).as_deref(), Some(sent));
}

#[test]
fn a_name_is_found_in_either_case_of_the_letters_ascii_lacks() {
    let d = db();
    let (capital, little) = (n("\u{e9}rsted"), n("\u{f9}rsted"));
    d.create_object(&capital).unwrap();
    assert_eq!(d.lookup(&little).unwrap(), capital);
    assert!(d.create_object(&little).is_err(), "it is the same name");
    d.set_acl(&Scope::Domain("Drongo".into(), "Dev".into()), AccessList::Administrators, &capital, true).unwrap();
    assert!(d.administers(&little, "Drongo", "Dev"));
    // An accent is not another accent's capital.
    d.create_object(&n("\u{c2}ecole")).unwrap();
    assert!(d.lookup(&n("\u{e2}ecole")).is_err());
}

#[test]
fn genesis_lasts_until_someone_administers_a_domain() {
    let d = db();
    let tom = n("Tom Sawyer");
    assert!(d.genesis() && d.administers(&tom, "Drongo", "Dev"));
    d.set_acl(&Scope::Domain("Drongo".into(), "Dev".into()), AccessList::Administrators, &n("Becky Thatcher"), true).unwrap();
    assert!(!d.genesis());
    assert!(!d.administers(&tom, "Drongo", "Dev"));
    assert!(d.administers(&n("becky thatcher"), "drongo", "dev"));
}

#[test]
fn an_access_list_admits_members_of_its_groups_and_aliases_of_its_names() {
    let d = db();
    for o in ["Tom Sawyer", "Huck Finn", "Admins"] {
        d.create_object(&n(o)).unwrap();
    }
    d.create_alias(&n("Tom"), &n("Tom Sawyer")).unwrap();
    d.add_group(&n("Admins"), property::MEMBERS, &[n("Huck Finn")]).unwrap();
    let dev = Scope::Domain("Drongo".into(), "Dev".into());
    d.set_acl(&dev, AccessList::Administrators, &n("Admins"), true).unwrap();
    d.set_acl(&dev, AccessList::Administrators, &n("Tom Sawyer"), true).unwrap();
    assert!(d.administers(&n("Huck Finn"), "Drongo", "Dev"), "a member of a group on the list");
    assert!(d.administers(&n("Tom"), "Drongo", "Dev"), "an alias of a name on the list");
    assert!(!d.administers(&n("Becky Thatcher"), "Drongo", "Dev"));
}

#[test]
fn a_domain_made_again_does_not_have_the_group_administrators_of_the_deleted_one() {
    let d = db();
    let crew = Scope::Property(n("Crew"), property::MEMBERS);
    let make = || {
        d.create_object(&n("Crew")).unwrap();
        d.add_group(&n("Crew"), property::MEMBERS, &[]).unwrap();
    };
    make();
    d.set_acl(&crew, AccessList::Administrators, &n("Tom Sawyer"), true).unwrap();
    d.delete_domain("Drongo", "Dev").unwrap();
    d.create_organization("Drongo").unwrap();
    d.create_domain("Drongo", "Dev").unwrap();
    make();
    assert_eq!(d.acl(&crew, AccessList::Administrators).unwrap(), []);
}

#[test]
fn deleting_the_last_domain_takes_its_organization_and_objects() {
    let d = db();
    d.create_object(&n("Tom Sawyer")).unwrap();
    d.delete_domain("Drongo", "Dev").unwrap();
    assert!(!d.organization_exists("Drongo"));
    assert!(d.organizations("*").unwrap().is_empty());
}

/// SDS 14 GVDS `CHIsMemberClosureImpl.IsMemberClosure` looks into every
/// member group once, breadth first through its name tree, with no limit
/// on how many: a member 80 groups down is found.
#[test]
fn is_member_finds_a_member_however_deep_the_groups_nest() {
    let d = db();
    d.create_object(&n("Tom Sawyer")).unwrap();
    for i in 0..80 {
        d.create_object(&n(&format!("G{i}"))).unwrap();
    }
    for i in 0..80 {
        let member = if i == 79 { n("Tom Sawyer") } else { n(&format!("G{}", i + 1)) };
        d.add_group(&n(&format!("G{i}")), property::MEMBERS, &[member]).unwrap();
    }
    // A loop back to the top does not stop the search.
    d.add_member(&n("G40"), property::MEMBERS, &n("G0")).unwrap();
    assert!(d.is_member(&n("G0"), property::MEMBERS, property::MEMBERS, &n("Tom Sawyer")).unwrap().0);
    assert!(!d.is_member(&n("G0"), property::MEMBERS, property::MEMBERS, &n("Huck Finn")).unwrap().0);
}

/// `XPatternsImpl.MatchPart`; a name's 40 characters of `*a` would keep a
/// matcher that tries every split busy for hours.
#[test]
fn a_pattern_matches_any_run_for_each_star_and_many_stars_take_no_longer() {
    for (p, s, is) in [("*", "", true), ("a*", "A", true), ("*b*d", "abcd", true), ("*b*d", "abdc", false), ("a*b", "acbcb", true), ("", "x", false), ("**x", "x", true), ("a", "ab", false)] {
        assert_eq!(matches(p, s), is, "{p} {s}");
    }
    let start = std::time::Instant::now();
    assert!(!matches(&format!("{}*b", "*a".repeat(19)), &"a".repeat(40)));
    assert!(start.elapsed().as_secs() < 5);
}

/// As the store of Services 11.2 does (`Writer`: an object's new version
/// takes the old one's place in one step): a change that fails halfway
/// leaves everything as it was.
#[test]
fn an_update_that_fails_halfway_changes_nothing() {
    let d = db();
    for o in ["Gang", "Tom Sawyer"] {
        d.create_object(&n(o)).unwrap();
    }
    d.db.lock()
        .execute_batch(
            "CREATE TRIGGER broken_acl BEFORE DELETE ON acl BEGIN SELECT RAISE(ABORT, 'disk'); END;
             CREATE TRIGGER broken_member BEFORE INSERT ON members WHEN NEW.name = 'Huck Finn' BEGIN SELECT RAISE(ABORT, 'disk'); END;",
        )
        .unwrap();
    let gang = n("Gang");
    assert!(d.add_group(&gang, property::MEMBERS, &[n("Tom Sawyer"), n("Huck Finn")]).is_err());
    assert_eq!(d.properties(&gang).unwrap().1, Vec::<u32>::new());
    d.add_group(&gang, property::MEMBERS, &[n("Tom Sawyer")]).unwrap();
    let p = Scope::Property(gang.clone(), property::MEMBERS);
    d.set_acl(&p, AccessList::Administrators, &n("Tom Sawyer"), true).unwrap();
    assert!(d.delete_property(&gang, property::MEMBERS).is_err());
    assert!(d.delete_object(&gang).is_err());
    assert!(d.delete_domain(&gang.organization, &gang.domain).is_err());
    assert_eq!(d.retrieve_members(&gang, property::MEMBERS).unwrap().1, [n("Tom Sawyer")]);
}

#[test]
fn a_password_a_client_changed_no_longer_opens_grapevine_with_the_old_one() {
    let d = db();
    let tom = n("Tom Sawyer");
    d.create_object(&tom).unwrap();
    d.set_password(&tom, "Fence").unwrap();
    d.set_strong_key(&tom, Some(crypto::strong_key("Fence"))).unwrap();
    assert!(d.grapevine_key(&tom).is_some());
    d.set_strong_key(&tom, Some(crypto::strong_key("Paint"))).unwrap();
    assert_eq!(d.grapevine_key(&tom), None);
}
