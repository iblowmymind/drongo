use super::*;
use crate::chs::{ArgumentProblem, Which};
use crate::xns::idp::Addr;
use crate::xns::{add_user, register, Offered};
use crate::SERVER_MAC;

/// A directory for Dunnock:Xerox with this server and `users`
/// (name, password), the first a domain administrator.
pub(crate) fn directory_with(users: &[(&str, &str)], offered: Offered) -> Arc<Directory> {
    let db = Arc::new(chs::Database::memory(Name::new("", "Dunnock", "Xerox")));
    let address = Addr { net: [0, 0, 0, 1], host: SERVER_MAC, socket: 5 };
    let server = Name::new("Dunnock", "Dunnock", "Xerox");
    register(&db, &server, address, offered, "Dunnock", "").unwrap();
    for (u, p) in users {
        add_user(&db, &Name::new(u, "Dunnock", "Xerox"), p, None, u).unwrap();
    }
    if let Some((u, _)) = users.first() {
        db.set_acl(&Scope::Domain("Xerox".into(), "Dunnock".into()), AccessList::Administrators, &Name::new(u, "Dunnock", "Xerox"), true).unwrap();
    }
    Arc::new(Directory { db, server, address, clock_offset: 0, shift: crate::time::Shift::NONE, counters: Arc::default() })
}

pub(crate) fn directory() -> Arc<Directory> {
    directory_with(&[("Tom Sawyer", "fence"), ("John Smith", "secret")], Offered::default())
}

/// Simple credentials and verifier for `user` (empty: nobody).
pub(crate) fn agent(w: &mut Writer, user: &str, password: &str) {
    if user.is_empty() {
        w.word(0).word(0).word(0);
        return;
    }
    let mut n = Writer::default();
    Name::new(user, "Dunnock", "Xerox").write(&mut n);
    let b = n.done();
    w.word(0).word((b.len() / 2) as u16).bytes(&b).word(1).word(authentication::hash(password));
}

fn call_as(dir: &Arc<Directory>, procedure: u16, args: impl FnOnce(&mut Writer), user: &str, password: &str) -> Outcome {
    let mut w = Writer::default();
    args(&mut w);
    agent(&mut w, user, password);
    call(dir, AsServer::Services, 3, procedure, &w.done())
}

fn name(o: &str) -> Name {
    Name::new(o, "Dunnock", "Xerox")
}

#[test]
fn a_user_is_looked_up_and_its_items_retrieved() {
    let dir = directory();
    let Outcome::Return(r) = call_as(&dir, 4, |w| Name::new("john*", "", "").write(w), "John Smith", "secret") else { panic!("LookupObject returns") };
    assert_eq!(Name::read(&mut Reader::new(&r)).unwrap(), name("John Smith"));
    let Outcome::Return(r) = call_as(&dir, 16, |w| { name("John Smith").write(w); w.long(property::USER_DATA); }, "", "") else { panic!("RetrieveItem returns") };
    let mut r = Reader::new(&r);
    Name::read(&mut r).unwrap();
    assert_eq!(r.words().unwrap()[0], 5, "the last name starts at byte 5");
}

#[test]
fn a_wrong_password_or_domain_is_refused() {
    let dir = directory();
    let wrong = call_as(&dir, 4, |w| Name::new("John Smith", "", "").write(w), "John Smith", "wrong");
    assert_eq!(wrong, Outcome::Abort { error: AUTHENTICATION_ERROR, args: vec![0, 1] });
    let elsewhere = call_as(&dir, 4, |w| Name::new("John Smith", "Elsewhere", "Xerox").write(w), "", "");
    assert_eq!(elsewhere, error(Error::Argument(ArgumentProblem::NoSuchDomain, Which::First)));
}

#[test]
fn objects_with_a_property_are_listed_to_an_immediate_sink() {
    let dir = directory();
    let out = call_as(&dir, 7, |w| { name("*").write(w); w.long(property::USER).word(1); }, "", "");
    let Outcome::ReturnWithBulk { bulk, results } = out else { panic!("ListObjects sends bulk data") };
    assert!(results.is_empty());
    let mut r = Reader::new(&bulk);
    assert_eq!((r.word().unwrap(), r.word().unwrap()), (LAST_SEGMENT, 2));
    assert_eq!((r.string().unwrap(), r.string().unwrap()), ("John Smith".to_string(), "Tom Sawyer".to_string()));
}

#[test]
fn objects_are_listed_by_a_property_number_from_before_services_10() {
    let dir = directory();
    // 14 was the user property before Services 10 made it 10003.
    let out = call_as(&dir, 7, |w| { name("*").write(w); w.long(14).word(1); }, "", "");
    let Outcome::ReturnWithBulk { bulk, .. } = out else { panic!("ListObjects sends bulk data") };
    let mut r = Reader::new(&bulk);
    assert_eq!((r.word().unwrap(), r.word().unwrap()), (LAST_SEGMENT, 2));
    assert_eq!(r.string().unwrap(), "John Smith");
}

#[test]
fn an_administrator_creates_objects_and_items_and_others_may_not() {
    let dir = directory();
    let create = |user: &str, pw: &str| call_as(&dir, 2, |w| name("Printer").write(w), user, pw);
    assert_eq!(create("John Smith", "secret"), denied());
    assert_eq!(create("", ""), denied());
    assert_eq!(create("Tom Sawyer", "fence"), Outcome::Return(Vec::new()));
    let add = call_as(&dir, 13, |w| { name("Printer").write(w); w.long(property::PRINT_SERVICE).words(&chs::string_item("Laser")); }, "Tom Sawyer", "fence");
    assert_eq!(add, Outcome::Return(name_bytes(&name("Printer"))));
    assert_eq!(chs::item_string(&dir.db.retrieve_item(&name("Printer"), property::PRINT_SERVICE).unwrap().1).as_deref(), Some("Laser"));
    let change = call_as(&dir, 17, |w| { name("Printer").write(w); w.long(property::PRINT_SERVICE).words(&[0]); }, "John Smith", "secret");
    assert_eq!(change, denied());
}

#[test]
fn a_group_sent_as_bulk_data_is_added_and_members_add_themselves_by_its_self_list() {
    let dir = directory();
    dir.db.create_object(&name("Readers")).unwrap();
    let mut members = Writer::default();
    members.word(LAST_SEGMENT).word(1);
    name("Tom Sawyer").write(&mut members);
    let out = call_as(&dir, 12, |w| { name("Readers").write(w); w.long(property::MEMBERS).word(1); }, "Tom Sawyer", "fence");
    let Outcome::ReceiveBulk(finish) = out else { panic!("AddGroupProperty takes its members as bulk data") };
    assert_eq!((finish.0)(Ok(members.done())), Outcome::Return(name_bytes(&name("Readers"))));
    let add_self = || call_as(&dir, 20, |w| { name("Readers").write(w); w.long(property::MEMBERS); }, "John Smith", "secret");
    assert_eq!(add_self(), denied());
    dir.db.set_acl(&Scope::Property(name("Readers"), property::MEMBERS), AccessList::SelfControl, &name("*"), true).unwrap();
    assert_eq!(add_self(), Outcome::Return(name_bytes(&name("Readers"))));
    let is = call_as(&dir, 23, |w| { name("Readers").write(w); w.long(property::MEMBERS).long(property::MEMBERS); name("John Smith").write(w); }, "", "");
    let Outcome::Return(r) = is else { panic!("IsMember returns") };
    assert!(Reader::new(&r).bool().unwrap());
}

#[test]
fn domain_administrators_are_listed_and_changed_through_the_acl_program() {
    let dir = directory();
    let mut w = Writer::default();
    w.string("Xerox").string("Dunnock").word(AccessList::Administrators as u16);
    name("John Smith").write(&mut w);
    agent(&mut w, "Tom Sawyer", "fence");
    assert_eq!(call_acl(&dir, 1, 35, &w.done()), Outcome::Return(Vec::new()));
    assert!(dir.db.administers(&name("John Smith"), "Xerox", "Dunnock"));
    let mut w = Writer::default();
    w.string("Xerox").string("Dunnock").word(AccessList::Administrators as u16).word(1);
    agent(&mut w, "", "");
    let Outcome::ReturnWithBulk { bulk, .. } = call_acl(&dir, 1, 34, &w.done()) else { panic!("RetrieveDomainACL streams the list") };
    let mut r = Reader::new(&bulk);
    assert_eq!((r.word().unwrap(), r.word().unwrap()), (LAST_SEGMENT, 2));
}

#[test]
fn a_domain_tells_the_bytes_its_objects_take_as_one_long() {
    let dir = directory();
    let size = |domain: &str| {
        let mut w = Writer::default();
        Name::new("", domain, "Xerox").write(&mut w);
        agent(&mut w, "Tom Sawyer", "fence");
        call_acl(&dir, 1, 42, &w.done())
    };
    let bytes = |o: Outcome| {
        let Outcome::Return(b) = o else { panic!("GetDomainSize returns") };
        let mut r = Reader::new(&b);
        assert_eq!(r.word().unwrap(), 2);
        r.long().unwrap()
    };
    let before = bytes(size("dunnock"));
    dir.db.create_object(&name("Printer")).unwrap();
    // Three strings: a length each, and "Xerox", "Dunnock" and "Printer" made even.
    assert_eq!(bytes(size("Dunnock")), before + 6 + 6 + 8 + 8);
    assert_eq!(size("Nowhere"), error(Error::Argument(chs::ArgumentProblem::NoSuchDomain, chs::Which::First)));
}

#[test]
fn arbitrary_arguments_never_panic_any_procedure() {
    let dir = directory();
    let mut seed = 0x1234_5678u32;
    for len in 0..200usize {
        let args: Vec<u8> = (0..len)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                (seed >> 24) as u8
            })
            .collect();
        for p in 0..45 {
            let _ = call(&dir, AsServer::Services, 3, p, &args);
            let _ = call_acl(&dir, 1, p, &args);
            let _ = authentication::call(&dir, 2, p, &args);
        }
    }
}

#[test]
fn an_update_reports_a_missing_or_existing_name_before_access_rights() {
    // Services 11.2 (CHADC) looks names up before it checks the caller's
    // rights: John Smith, no administrator, hears what is wrong with the
    // name first and accessRightsInsufficient only for a good one.
    let dir = directory();
    let exists = call_as(&dir, 2, |w| name("Tom Sawyer").write(w), "John Smith", "secret");
    assert!(matches!(exists, Outcome::Abort { error: UPDATE_ERROR, .. }), "CreateObject of an existing name is noChange: {exists:?}");
    let missing = call_as(&dir, 3, |w| name("Nobody").write(w), "John Smith", "secret");
    assert_eq!(missing, error(Error::Argument(ArgumentProblem::NoSuchObject, Which::First)));
    let missing = call_as(&dir, 13, |w| { name("Nobody").write(w); w.long(20000).words(&[1]); }, "John Smith", "secret");
    assert_eq!(missing, error(Error::Argument(ArgumentProblem::NoSuchObject, Which::First)));
    let fresh = call_as(&dir, 2, |w| name("Huck Finn").write(w), "John Smith", "secret");
    assert_eq!(fresh, error(Error::Access));
}

#[test]
fn an_update_naming_property_all_or_all_ones_is_an_illegal_first_property() {
    let dir = directory();
    for prop in [property::ALL, u32::MAX] {
        for procedure in [13u16, 14, 17] {
            let out = call_as(&dir, procedure, |w| {
                name("Tom Sawyer").write(w);
                w.long(prop);
                if procedure != 14 {
                    w.words(&[1]);
                }
            }, "Tom Sawyer", "fence");
            assert_eq!(out, error(Error::Argument(ArgumentProblem::IllegalProperty, Which::First)), "procedure {procedure}, property {prop:#x}");
        }
    }
}

#[test]
fn version_2_lists_property_numbers_low_word_first_and_version_3_high_word_first() {
    let dir = directory();
    let mut w = Writer::default();
    name("Tom Sawyer").write(&mut w);
    let args = w.word(0).word(0).word(0).done();
    let listed = |version| {
        let Outcome::Return(r) = call(&dir, AsServer::Services, version, 15, &args) else { panic!("ListProperties returns") };
        let mut r = Reader::new(&r);
        Name::read(&mut r).unwrap();
        let n = usize::from(r.word().unwrap());
        (0..n).map(|_| (r.word().unwrap(), r.word().unwrap())).collect::<Vec<_>>()
    };
    let user = property::USER as u16;
    assert!(listed(2).contains(&(user, 0)));
    assert!(listed(3).contains(&(0, user)));
}

fn retrieve(dir: &Arc<Directory>, o: &str, prop: u32) -> Vec<u8> {
    let Outcome::Return(r) = call_as(dir, 16, |w| { name(o).write(w); w.long(prop); }, "", "") else { panic!("RetrieveItem returns") };
    let mut r = Reader::new(&r);
    Name::read(&mut r).unwrap();
    r.words().unwrap().iter().flat_map(|w| w.to_be_bytes()).collect()
}

#[test]
fn an_old_service_property_number_answers_address_then_description() {
    let dir = directory();
    let server = Name::new("Files", "Dunnock", "Xerox");
    dir.db.create_object(&server).unwrap();
    dir.db.set_item(&server, property::FILE_SERVICE, &chs::string_item("Big disk")).unwrap();
    let address = Addr { net: [0, 0, 0, 7], host: [2, 0, 0, 0, 0, 9], socket: 0 };
    dir.db.set_item(&server, property::ADDRESS_LIST, &crate::xns::address_item(address)).unwrap();
    // 10 was the file service property before Services 10.
    let v = retrieve(&dir, "Files", 10);
    assert_eq!(&v[..12], &address.bytes()[..12]);
    assert_eq!(Reader::new(&v[12..]).string().unwrap(), "Big disk");
    dir.db.delete_property(&server, property::ADDRESS_LIST).unwrap();
    assert_eq!(&retrieve(&dir, "Files", 10)[..12], &[0; 12], "no address list: a zero address");
}

#[test]
fn an_old_user_property_number_answers_the_old_user_record() {
    let dir = directory();
    let home = name("Files");
    add_user(&dir.db, &name("Ann Lee"), "pw", Some(&home), "Ann").unwrap();
    let v = retrieve(&dir, "Ann Lee", 14);
    let mut r = Reader::new(&v);
    assert_eq!(r.word().unwrap(), 4, "the last name starts at byte 4");
    assert_eq!(r.string().unwrap(), "");
    assert_eq!(r.word().unwrap(), 0);
    assert_eq!(Name::read(&mut r).unwrap(), home);
    assert_eq!(Name::read(&mut r).unwrap(), home);
    assert_eq!(r.string().unwrap(), "Ann");
    assert_eq!((r.string().unwrap(), r.string().unwrap(), r.word().unwrap()), (String::new(), String::new(), 0));
    assert!(r.rest().is_empty());
}

#[test]
fn an_old_mailboxes_property_number_answers_the_first_mail_service() {
    let dir = directory();
    let ms = name("Post");
    let mut w = Writer::default();
    w.long(1).word(1);
    ms.write(&mut w);
    let item: Vec<u16> = w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
    dir.db.set_item(&name("John Smith"), property::MAILBOXES, &item).unwrap();
    assert_eq!(Name::read(&mut Reader::new(&retrieve(&dir, "John Smith", 30))).unwrap(), ms);
}

#[test]
fn an_old_port_property_number_answers_the_old_port_record() {
    let dir = directory();
    let vax = name("Vax");
    dir.db.create_object(&vax).unwrap();
    dir.db.set_item(&vax, property::RS232C_PORT, &chs::string_item("The VAX")).unwrap();
    let port = crate::ecs::Port { name: "Vax:Dunnock:Xerox".into(), line: 2, flow: Some((0o21, 0o23)), ..Default::default() };
    dir.db.set_item(&vax, property::RS232C_DATA, &crate::ecs::data_item(&port)).unwrap();
    let v = retrieve(&dir, "Vax", 27);
    let mut r = Reader::new(&v);
    assert_eq!(r.string().unwrap(), "The VAX");
    assert_eq!([r.string().unwrap(), r.string().unwrap(), r.string().unwrap()], ["", "", ""]);
    let words: Vec<u16> = (0..15).map(|_| r.word().unwrap()).collect();
    // Terminal emulation (6) on line 2 and its dialer, asynchronous, eight bits, XOn and
    // XOff, 9600 bps.
    assert_eq!(words, [6, 0, 2, 2, 0, 0, 0, 0, 3, 0, 1, 12, 0, 0, 0]);
    assert!(r.long().unwrap() > 0);
    assert!(r.rest().is_empty());
}

#[test]
fn an_old_host_property_number_answers_eight_terminals_for_each_controller() {
    let dir = directory();
    let host = name("IBM");
    dir.db.create_object(&host).unwrap();
    dir.db.set_item(&host, property::IBM3270_HOST, &chs::string_item("The mainframe")).unwrap();
    // One controller at address 3 with one port of terminal type 0.
    let mut item = vec![1, 3, 1, 1, 0, 1, 0];
    item.extend(chs::name_item(&name("Everyone")));
    dir.db.set_item(&host, property::IBM3270_HOST_DATA, &item).unwrap();
    dir.db.set_item(&host, property::IBM3270_HOST_BACK, &chs::name_item(&name("Port1"))).unwrap();
    let v = retrieve(&dir, "IBM", 54);
    let mut r = Reader::new(&v);
    assert_eq!(r.string().unwrap(), "The mainframe");
    assert_eq!([r.word().unwrap(), r.word().unwrap(), r.word().unwrap(), r.word().unwrap()], [1, 3, 1, 1]);
    assert_eq!(Name::read(&mut r).unwrap(), name("Port1"));
    let words: Vec<u16> = (0..9).map(|_| r.word().unwrap()).collect();
    assert_eq!(words, [0, 0, 2, 2, 2, 2, 2, 2, 2]);
    assert!(r.rest().is_empty());
}

#[test]
fn an_old_interface_unit_property_number_answers_its_host_and_networks() {
    let dir = directory();
    let ciu = name("Lab873");
    dir.db.create_object(&ciu).unwrap();
    dir.db.set_item(&ciu, property::COMMUNICATIONS_INTERFACE_UNIT, &chs::string_item("Lab")).unwrap();
    let address = Addr { net: [0, 0, 0, 7], host: [2, 0, 0, 0, 0, 9], socket: 0 };
    dir.db.set_item(&ciu, property::ADDRESS_LIST, &crate::xns::address_item(address)).unwrap();
    let v = retrieve(&dir, "Lab873", 28);
    let mut r = Reader::new(&v);
    assert_eq!((r.string().unwrap(), r.string().unwrap(), r.word().unwrap()), ("Lab".to_string(), String::new(), 0));
    assert!(r.long().unwrap() > 0);
    let words: Vec<u16> = (0..7).map(|_| r.word().unwrap()).collect();
    assert_eq!(words, [0x200, 0, 9, 0, 1, 0, 7]);
    assert!(r.rest().is_empty());
}

#[test]
fn a_cut_off_old_host_record_answers_no_controllers() {
    assert!(old_controllers(&[500, 1, 2], &Name::default()).is_err());
    assert_eq!(old_controllers(&[], &Name::default()).unwrap(), [0]);
}

fn update_problem(o: &Outcome) -> Option<(u16, bool, u16)> {
    let Outcome::Abort { error: UPDATE_ERROR, args } = o else { return None };
    let mut r = Reader::new(args);
    Some((r.word().unwrap(), r.bool().unwrap(), r.word().unwrap()))
}

#[test]
fn a_property_update_reports_a_missing_or_existing_property_before_access_rights() {
    let dir = directory();
    let add = |p: u32, who: &str, key: &str| call_as(&dir, 13, |w| { name("Tom Sawyer").write(w); w.long(p).words(&[7]); }, who, key);
    assert!(matches!(add(21000, "Tom Sawyer", "fence"), Outcome::Return(_)));
    assert_eq!(update_problem(&add(21000, "John Smith", "secret")), Some((chs::UpdateProblem::NoChange as u16, true, Which::First as u16)));
    assert_eq!(add(21001, "John Smith", "secret"), error(Error::Access));
    let missing = error(Error::Property(chs::PropertyProblem::Missing, name("Tom Sawyer")));
    assert_eq!(call_as(&dir, 14, |w| { name("Tom Sawyer").write(w); w.long(21001); }, "John Smith", "secret"), missing);
    assert_eq!(call_as(&dir, 17, |w| { name("Tom Sawyer").write(w); w.long(21001).words(&[1]); }, "John Smith", "secret"), missing);
}

#[test]
fn changing_an_item_to_what_it_already_holds_succeeds() {
    let dir = directory();
    dir.db.add_item(&name("Tom Sawyer"), 21000, &[7]).unwrap();
    let out = call_as(&dir, 17, |w| { name("Tom Sawyer").write(w); w.long(21000).words(&[7]); }, "Tom Sawyer", "fence");
    assert!(matches!(out, Outcome::Return(_)), "{out:?}");
}

#[test]
fn a_group_with_administrators_of_its_own_is_theirs_alone() {
    let dir = directory();
    crate::xns::add_group(&dir.db, &name("Readers"), "").unwrap();
    let add = |member: &str, who: &str, key: &str| call_as(&dir, 19, |w| { name("Readers").write(w); w.long(property::MEMBERS); name(member).write(w); }, who, key);
    assert!(matches!(add("Huck Finn", "Tom Sawyer", "fence"), Outcome::Return(_)), "the domain's administrator, while the group names none");
    dir.db.set_acl(&Scope::Property(name("Readers"), property::MEMBERS), AccessList::Administrators, &name("John Smith"), true).unwrap();
    assert!(matches!(add("Becky", "John Smith", "secret"), Outcome::Return(_)));
    assert_eq!(add("Jim", "Tom Sawyer", "fence"), error(Error::Access));
}

#[test]
fn an_alias_that_exists_is_the_second_name_and_its_missing_object_the_first() {
    let dir = directory();
    let alias = |a: &str, of: &str| call_as(&dir, 10, |w| { name(a).write(w); name(of).write(w); }, "Tom Sawyer", "fence");
    assert_eq!(update_problem(&alias("John Smith", "Tom Sawyer")), Some((chs::UpdateProblem::NoChange as u16, true, Which::Second as u16)));
    assert_eq!(alias("Tommy", "Nobody"), error(Error::Argument(ArgumentProblem::NoSuchObject, Which::First)));
}

#[test]
fn a_pattern_reads_the_first_object_that_has_the_property() {
    let dir = directory();
    dir.db.add_item(&name("Tom Sawyer"), 21000, &[7]).unwrap();
    // "John Smith" comes first but has no such property.
    assert_eq!(dir.db.retrieve_item(&name("*"), 21000).unwrap(), (name("Tom Sawyer"), vec![7]));
    assert!(matches!(dir.db.retrieve_item(&name("*"), 21009), Err(Error::Property(chs::PropertyProblem::Missing, _))));
}

#[test]
fn a_pattern_that_matches_only_an_alias_of_the_object_with_the_property_reads_it() {
    let dir = directory();
    dir.db.create_object(&name("Stock Room")).unwrap();
    dir.db.create_alias(&name("Sty"), &name("Tom Sawyer")).unwrap();
    dir.db.add_item(&name("Tom Sawyer"), 21000, &[7]).unwrap();
    dir.db.add_group(&name("Tom Sawyer"), 21001, &[name("John Smith")]).unwrap();
    // "Stock Room" comes first but has neither property.
    assert_eq!(dir.db.retrieve_item(&name("St*"), 21000).unwrap(), (name("Tom Sawyer"), vec![7]));
    assert_eq!(dir.db.is_member(&name("St*"), 21001, 21001, &name("John Smith")).unwrap(), (true, name("Tom Sawyer")));
}

#[test]
fn an_answer_spells_all_parts_of_a_name_as_the_object_does() {
    let dir = directory();
    let found = dir.db.lookup(&Name::new("tom sawyer", "DUNNOCK", "xerox")).unwrap();
    assert_eq!(found.to_string(), name("Tom Sawyer").to_string());
}

#[test]
fn a_pattern_in_a_domain_or_organization_is_an_illegal_name() {
    let dir = directory();
    let look = |d: &str, o: &str| call_as(&dir, 4, |w| Name::new("Tom Sawyer", d, o).write(w), "", "");
    assert_eq!(look("Dun*", "Xerox"), error(Error::Argument(ArgumentProblem::IllegalDomainName, Which::First)));
    assert_eq!(look("Dunnock", "X*"), error(Error::Argument(ArgumentProblem::IllegalOrganizationName, Which::First)));
}

#[test]
fn a_name_with_a_part_of_any_length_is_read_and_called_illegal() {
    let dir = directory();
    let look = |n: Name| call_as(&dir, 4, |w| n.write(w), "", "");
    let long = "x".repeat(60);
    assert_eq!(look(name(&long)), error(Error::Argument(ArgumentProblem::IllegalObjectName, Which::First)));
    assert_eq!(look(Name::new("Tom Sawyer", &long, "Xerox")), error(Error::Argument(ArgumentProblem::IllegalDomainName, Which::First)));
}

#[test]
fn deleting_an_object_keeps_the_access_lists_of_names_that_look_like_a_pattern_of_it() {
    let dir = directory();
    for o in ["a_b", "axb"] {
        crate::xns::add_group(&dir.db, &name(o), "").unwrap();
        dir.db.set_acl(&Scope::Property(name(o), property::MEMBERS), AccessList::Administrators, &name("John Smith"), true).unwrap();
    }
    dir.db.delete_object(&name("a_b")).unwrap();
    assert_eq!(dir.db.acl(&Scope::Property(name("axb"), property::MEMBERS), AccessList::Administrators).unwrap().len(), 1);
}

/// A property access-list call by Tom Sawyer.
fn property_acl(dir: &Arc<Directory>, procedure: u16, object: &str, prop: u32, list: AccessList, rest: impl FnOnce(&mut Writer)) -> Outcome {
    let mut w = Writer::default();
    name(object).write(&mut w);
    w.long(prop).word(list as u16);
    rest(&mut w);
    agent(&mut w, "Tom Sawyer", "fence");
    call_acl(dir, 1, procedure, &w.done())
}

#[test]
fn an_empty_access_list_is_read_as_the_one_it_takes_after() {
    let dir = directory();
    crate::xns::add_group(&dir.db, &name("Readers"), "").unwrap();
    let names = |list| {
        let Outcome::ReturnWithBulk { bulk, .. } = property_acl(&dir, 30, "Readers", property::MEMBERS, list, |w| { w.word(1); }) else { panic!("RetrievePropertyACL streams the list") };
        read_names(&bulk).unwrap()
    };
    assert_eq!(names(AccessList::Read), [Name::new("*", "*", "*")]);
    assert_eq!(names(AccessList::Administrators), [name("Tom Sawyer")]);
    assert_eq!(names(AccessList::SelfControl), [name("Tom Sawyer")]);
    let is = property_acl(&dir, 33, "Readers", property::MEMBERS, AccessList::SelfControl, |w| { w.long(u32::MAX); name("Tom Sawyer").write(w); });
    let Outcome::Return(r) = is else { panic!("IsInPropertyACL returns") };
    assert!(Reader::new(&r).bool().unwrap());
}

#[test]
fn an_access_list_update_that_changes_nothing_or_cannot_be_says_so() {
    let dir = directory();
    crate::xns::add_group(&dir.db, &name("Readers"), "").unwrap();
    dir.db.add_item(&name("Tom Sawyer"), 21000, &[7]).unwrap();
    let john = |w: &mut Writer| name("John Smith").write(w);
    let change = |procedure, object, prop, list| property_acl(&dir, procedure, object, prop, list, john);
    let no_change = |found| Some((chs::UpdateProblem::NoChange as u16, found, Which::Second as u16));
    assert!(matches!(change(31, "Readers", property::MEMBERS, AccessList::SelfControl), Outcome::Return(_)));
    assert_eq!(update_problem(&change(31, "Readers", property::MEMBERS, AccessList::SelfControl)), no_change(true));
    assert_eq!(update_problem(&change(32, "Readers", property::MEMBERS, AccessList::Administrators)), no_change(false));
    let other = error(Error::Other(String::new()));
    assert_eq!(change(31, "Readers", property::MEMBERS, AccessList::Read), other);
    assert_eq!(change(31, "Tom Sawyer", 21000, AccessList::SelfControl), other);
    assert_eq!(change(31, "Tom Sawyer", 21001, AccessList::Administrators), error(Error::Property(chs::PropertyProblem::Missing, name("Tom Sawyer"))));
}

#[test]
fn an_alias_lets_nobody_delete_an_object_of_a_domain_they_do_not_administer() {
    let dir = directory();
    dir.db.create_domain("Xerox", "Elsewhere").unwrap();
    let alias = Name::new("Tommy", "Elsewhere", "Xerox");
    dir.db.create_alias(&alias, &name("Tom Sawyer")).unwrap();
    dir.db.set_acl(&Scope::Domain("Xerox".into(), "Elsewhere".into()), AccessList::Administrators, &name("John Smith"), true).unwrap();
    assert_eq!(call_as(&dir, 3, |w| alias.write(w), "John Smith", "secret"), error(Error::Access));
    assert!(dir.db.lookup(&name("Tom Sawyer")).is_ok());
}

#[test]
fn an_alias_is_deleted_only_after_the_callers_rights_are_checked() {
    let dir = directory();
    let delete = |alias: &str, who: &str, key: &str| call_as(&dir, 11, |w| name(alias).write(w), who, key);
    assert_eq!(delete("Nobody", "John Smith", "secret"), error(Error::Access));
    assert_eq!(delete("Nobody", "Tom Sawyer", "fence"), error(Error::Argument(ArgumentProblem::NoSuchObject, Which::First)));
    assert_eq!(delete("No*", "John Smith", "secret"), error(Error::Argument(ArgumentProblem::IllegalObjectName, Which::First)));
}

#[test]
fn who_changes_members_without_a_name_hears_their_credentials_are_invalid() {
    let dir = directory();
    crate::xns::add_group(&dir.db, &name("Readers"), "").unwrap();
    for procedure in [19, 20, 21, 22] {
        let out = call_as(&dir, procedure, |w| {
            name("Readers").write(w);
            w.long(property::MEMBERS);
            if procedure % 2 == 1 {
                name("John Smith").write(w);
            }
        }, "", "");
        assert_eq!(out, nobody(), "{procedure}");
    }
    let mut w = Writer::default();
    w.string("Xerox").string("Dunnock").word(AccessList::Administrators as u16);
    name("John Smith").write(&mut w);
    agent(&mut w, "", "");
    assert_eq!(call_acl(&dir, 1, 35, &w.done()), nobody());
    // Any other update is denied for want of rights.
    assert_eq!(call_as(&dir, 2, |w| name("Jim").write(w), "", ""), error(Error::Access));
}

#[test]
fn a_group_with_an_illegal_first_member_is_not_added() {
    let dir = directory();
    let long = "x".repeat(41);
    assert!(matches!(dir.db.add_group(&name("Tom Sawyer"), 21000, &[name("John Smith"), name(&long)]), Err(Error::Other(_))));
    assert!(matches!(dir.db.retrieve_members(&name("Tom Sawyer"), 21000), Err(Error::Property(chs::PropertyProblem::Missing, _))));
}

/// Rule: a service's icon in GlobalView opens as forms when the server has
/// salientServer (10066) and as a terminal otherwise, so the property is
/// there only for the workstations that ask for it.
#[test]
fn the_salient_server_property_is_there_only_for_a_workstation_advertised_to_as_salient() {
    let dir = directory();
    let ask = |as_server, procedure, object: &str, prop: Option<u32>| {
        let mut w = Writer::default();
        name(object).write(&mut w);
        if let Some(p) = prop {
            w.long(p);
        }
        if procedure == 7 {
            w.word(1);
        }
        agent(&mut w, "Tom Sawyer", "fence");
        call(&dir, as_server, 3, procedure, &w.done())
    };
    const SALIENT: u32 = property::SALIENT_SERVER;
    let Outcome::Return(b) = ask(AsServer::Salient, 16, "Dunnock", Some(SALIENT)) else { panic!("the server is a Salient one") };
    let mut r = Reader::new(&b);
    assert_eq!(Name::read(&mut r).unwrap(), name("Dunnock"));
    assert_eq!(chs::item_string(&r.words().unwrap()).as_deref(), Some("SalientServer"));
    for (as_server, object) in [(AsServer::Services, "Dunnock"), (AsServer::Salient, "Tom Sawyer")] {
        assert!(matches!(ask(as_server, 16, object, Some(SALIENT)), Outcome::Abort { .. }), "{object}");
    }
    let Outcome::ReturnWithBulk { bulk, .. } = ask(AsServer::Salient, 7, "*", Some(SALIENT)) else { panic!("a list comes as bulk data") };
    assert!(bulk.windows(7).any(|w| w == b"Dunnock"), "{bulk:?}");
    let has = |as_server| {
        let Outcome::Return(b) = ask(as_server, 15, "Dunnock", None) else { panic!("ListProperties returns") };
        b.chunks(2).collect::<Vec<_>>().windows(2).any(|w| w == [&[0, 0][..], &SALIENT.to_be_bytes()[2..]])
    };
    assert!(has(AsServer::Salient) && !has(AsServer::Services));
}

#[test]
fn a_mailbox_items_time_is_the_callers_and_kept_by_the_servers_clock() {
    const YEARS: u32 = 10_227 * 86_400;
    let dir = directory();
    let star = Arc::new(Directory { shift: crate::time::Shift::seconds(-i64::from(YEARS)), ..Directory::clone(&dir) });
    let item = |t: u32| {
        let mut w = Writer::default();
        w.long(t).word(1);
        name("Post").write(&mut w);
        w.done().chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<u16>>()
    };
    let t = 866_246_400 + 2_177_452_800;
    let o = call_as(&star, 13, |w| { name("John Smith").write(w); w.long(property::MAILBOXES).words(&item(t)); }, "Tom Sawyer", "fence");
    assert!(matches!(o, Outcome::Return(_)), "{o:?}");
    assert_eq!(dir.db.retrieve_item(&name("John Smith"), property::MAILBOXES).unwrap().1, item(t + YEARS));
    let told = |dir: &Arc<Directory>| {
        let v = retrieve(dir, "John Smith", property::MAILBOXES);
        u32::from_be_bytes(v[..4].try_into().unwrap())
    };
    assert_eq!((told(&star), told(&dir)), (t, t + YEARS));
}

#[test]
fn the_time_in_an_old_port_record_is_the_callers() {
    let dir = directory();
    let star = Arc::new(Directory { shift: crate::time::Shift::seconds(-86_400), ..Directory::clone(&dir) });
    dir.db.create_object(&name("Vax")).unwrap();
    dir.db.set_item(&name("Vax"), property::RS232C_PORT, &chs::string_item("")).unwrap();
    let now = (crate::store::now_unix() + crate::xns::filing::tree::XEROX_EPOCH) as u32;
    let near = |v: &[u8], t: u32| v.chunks(2).collect::<Vec<_>>().windows(2).any(|w| u32::from_be_bytes([w[0][0], w[0][1], w[1][0], w[1][1]]).abs_diff(t) < 60);
    let (there, here) = (retrieve(&star, "Vax", 27), retrieve(&dir, "Vax", 27));
    assert!(near(&here, now) && !near(&here, now - 86_400));
    assert!(near(&there, now - 86_400) && !near(&there, now));
}
