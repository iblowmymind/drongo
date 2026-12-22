use super::super::term::Script;
use super::super::Session;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-adobe-exec-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

fn run(srv: &Arc<Server>, typed: &str) -> String {
    let mut t = Script::typing(typed);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    t.out.replace('\x07', "")
}

/// The system as it is described and registered, and as it is kept.
const FULL: &str = "Personnel Records:Drongo:Xerox";
const SYSTEM: &str = "Personnel Records";

/// The guide's Personnel Records, kept on this server's File Service in
/// a drawer `Personnel`, its description in the working directory; and
/// two ARs.
fn personnel(srv: &Arc<Server>) -> String {
    let vol = srv.fs.volumes().unwrap()[0].name.clone();
    srv.fs.add_drawer(&vol, "Personnel", "", 0).unwrap();
    let text = crate::adobe::tests::PERSONNEL.replace("Personnel Records:Domain:Organization", FULL).replace("FS:Domain:Organization", &vol).replace("PersonnelRecords/ARs", "Personnel");
    srv.boot.put("Personnel.desc", text.as_bytes()).unwrap();
    let mut place = super::super::remote::resolve_for(srv, None, &format!("({vol})Personnel")).unwrap();
    for (n, ar) in [(1, "Number: 1\r\rLast Name: Smith\r\rSection: Services Software\r\rOther Notes: none\r\r"), (2, "Number: 2\r\rLast Name: Jones\r\rSection: Other\r\r")] {
        place.store_version(&crate::adobe::ar_file(n), ar.as_bytes(), crate::xns::filing::tree::now(0), None, 0).unwrap();
    }
    place.finish();
    vol
}

fn ar_text(srv: &Arc<Server>, vol: &str, n: u32) -> String {
    let mut place = super::super::remote::resolve_for(srv, None, &format!("({vol})Personnel")).unwrap();
    let e = place.highest(&crate::adobe::ar_file(n)).unwrap();
    let data = place.read(&e).unwrap();
    place.finish();
    String::from_utf8(data).unwrap()
}

#[test]
fn a_system_is_put_listed_shown_and_registered_with_the_services_words() {
    let srv = server("put");
    let vol = personnel(&srv);
    let out = run(&srv, "adobe service\rput system description\rPersonnel.desc\ry\r");
    assert!(out.contains("Parse Only (Y/N):  y\n        Parsing Description... ok.\nDone.\n"), "{out}");
    assert!(srv.adobe.systems().is_empty(), "parsed only");
    let out = run(&srv, "adobe service\rput system description\rPersonnel.desc\rn\rput system description\rPersonnel.desc\rn\rlist systems\r");
    assert!(out.contains("        Storing Description ... ok.\nDone.\n") && out.contains("Storing Description ... Adobe system already exists.\nAdobe>"), "{out}");
    assert!(out.contains("Systems\n        Personnel Records\nAdobe>"), "{out}");
    let out = run(&srv, "adobe service\rset start time\r1\r23:00\rset stop time\r1\r4:00\rset stop time\r1\r25:00\rput submit number\r1\r22\ry\rshow system parameters\r2\r1\r");
    assert!(out.contains("Adobe systems\n        1. Personnel Records\nEnter System number:  1\n        Enter Start Time:  23:00\n"), "{out}");
    assert!(out.contains("Invalid Time Entered!\n"), "{out}");
    assert!(out.contains("System Parameters for Personnel Records: \n        Host: ") && out.contains("        Version: 1\n        Next Submit Number: 22\n        Start Time: 23:00:00\n        Stop Time: 04:00:00\n"), "{out}");
    let service = crate::chs::Name::new("Drongo Adobe", "Drongo", "Xerox");
    crate::exec::databases::Keeper::Adobe.give(&srv, &service.to_string(), "").unwrap();
    srv.chs.create_object(&service).unwrap();
    srv.chs.add_item(&service, crate::chs::property::ADOBE_SERVICE, &crate::chs::string_item("")).unwrap();
    let out = run(&srv, &format!("adobe service\rregister system\rPersonnel Records\rregister system\r{FULL}\ry\rfind database/service\r{FULL}\rfind database/service\rDrongo Adobe:Drongo:Xerox\rshow client activity\r"));
    assert!(out.contains("Name not entered in proper format\n"), "{out}");
    assert!(out.contains(&format!("Registering {FULL}\nConfirm (Y/N):  y\nDone.\n")), "{out}");
    assert!(out.contains(&format!("Service Name:  {FULL}\nDrongo Adobe:Drongo:Xerox\n")), "{out}");
    assert!(out.contains(&format!("Service Name:  Drongo Adobe:Drongo:Xerox\n{FULL}\n")), "{out}");
    assert!(out.contains("        Client Count: 0\n"), "{out}");
    assert!(srv.adobe.system(SYSTEM).unwrap().registered);
    let out = run(&srv, &format!("adobe service\runregister system\r{FULL}\ry\rfind database/service\r{FULL}\r"));
    assert!(out.contains(&format!("Unregistering {FULL}\nConfirm (Y/N):  y\nDone.\n")) && out.contains(" DataBase/Service does not exist\n"), "{out}");
    // A description file may be on a File Service; a folder is none.
    let mut place = super::super::remote::resolve_for(&srv, None, &format!("({vol})Personnel")).unwrap();
    place.store_version("Bad.desc", b"[Params]\rSystemName: Bugs\r", 0, None, 0).unwrap();
    place.make_dir("Folder", None).unwrap();
    place.finish();
    let out = run(&srv, &format!("adobe service\rput system description\r({vol})Personnel/Bad.desc\ry\rput system description\r({vol})Personnel/Folder\rput system description\rNone.desc\ry\r"));
    assert!(out.contains("Parsing Description... \nError - Missing or bad attribute  Host in Params\n"), "{out}");
    assert!(out.contains("Invalid description file specified.\n") && out.contains("Error - File not found!\n"), "{out}");
}

#[test]
fn anyone_sees_the_systems_and_the_rest_waits_for_enable() {
    let srv = server("access");
    let offered = |words: &str| super::COMMANDS.iter().find(|c| c.words == words).map(|c| c.access).unwrap();
    use super::Access;
    for words in ["Examine UpdateList", "List Systems", "Show Accelerator Activity", "Show Client Activity", "Show System Parameters"] {
        assert_eq!(offered(words), Access::Anyone, "{words}");
    }
    assert_eq!((offered("Find DataBase/Service"), offered("Backup Systems")), (Access::LoggedOn, Access::Enabled));
    srv.stop_service(crate::catalog::Service::Adobe).unwrap();
    assert!(!run(&srv, "adobe service\rbackup systems\r").contains("Unknown System"), "Backup Systems waits for the service to run");
}

#[test]
fn accelerators_come_from_the_ar_files_and_field_changes_edit_them() {
    use crate::adobe::Value;
    let srv = server("ars");
    let vol = personnel(&srv);
    run(&srv, "adobe service\rput system description\rPersonnel.desc\rn\rput submit number\r1\r4\ry\r");
    let out = run(&srv, "adobe service\rmake accelerator file\r1\r12\rmake accelerator file\r1\r2\r");
    assert!(out.contains("No accelerator file for this field because it is an unbounded string\n"), "{out}");
    assert!(out.contains("        Making Accelerator file for Last Name: 1..2\n"), "{out}");
    let x = srv.adobe.system(SYSTEM).unwrap();
    assert_eq!(srv.adobe.value(&x, 2, "Last Name"), Some(Value::Bounded("Jones".into())));

    // The updater reads listed ARs, and empties the values of ARs with no
    // file.
    srv.adobe.set_value(SYSTEM, 3, "Last Name", Some(&Value::Bounded("Gone".into()))).unwrap();
    let out = run(&srv, "adobe service\rupdate specified ARs\r1\r1\r3\rexamine updatelist\r1\r");
    assert!(out.contains("Enter a range of AR numbers.\n") && out.contains("        Update List contains: 1 - 3\n"), "{out}");
    super::update(&srv, crate::store::now_unix());
    assert!(srv.adobe.update_list(SYSTEM).is_empty());
    assert_eq!(srv.adobe.value(&x, 1, "Section"), Some(Value::Enumerated(2)));
    assert_eq!((srv.adobe.value(&x, 1, "Number"), srv.adobe.value(&x, 3, "Last Name")), (Some(Value::Ar(1)), None));

    // Renaming a field edits every AR and moves its accelerator.
    let out = run(&srv, "adobe service\rchange fieldlist\r1\r1\r2\rSurname\r\r\r\r\r\r\r\ry\r");
    assert!(out.contains("Type of change?\n        1. Modify\n        2. Add\n        3. Remove\nEnter number:  "), "{out}");
    assert!(out.contains("MaxLength:  30") && out.contains("        Editing ARs: 1..2\n        Surname modified.\n"), "{out}");
    assert!(ar_text(&srv, &vol, 1).contains("\r\rSurname: Smith\r\r"));
    let x = srv.adobe.system(SYSTEM).unwrap();
    assert_eq!((x.version, srv.adobe.value(&x, 1, "Surname")), (2, Some(Value::Bounded("Smith".into()))));
    // Removing one takes it out of every AR; the ARId field stays.
    let out = run(&srv, "adobe service\rchange fieldlist\r1\r3\r12\ry\rchange fieldlist\r1\r3\r1\rchange fieldlist\r1\r3\r7\r");
    assert!(out.contains("Remove Other Notes? (Y/N):  y\n        Editing ARs: 1..2\n        Other Notes removed.\n"), "{out}");
    assert!(out.contains("        Can't delete arId field\n") && out.contains("Can't delete field because it is depended on by Area\n"), "{out}");
    assert!(!ar_text(&srv, &vol, 1).contains("Other Notes"));
    // Adding an independent enumerated field.
    let out = run(&srv, "adobe service\rchange fieldlist\r1\r2\r4\rPriority\r0\rHigh\rLow\r\r\r\r\r\r\r\ry\r");
    assert!(out.contains("Field Type?") && out.contains("        Independent EnumeratedItems\nEnumeratedItem:  High\nEnumeratedItem:  Low\nEnumeratedItem:  \n"), "{out}");
    assert!(out.contains("        Priority added.\n"), "{out}");
    let x = srv.adobe.system(SYSTEM).unwrap();
    assert_eq!(x.field("Priority").unwrap().kind.items().map(|i| (i.name.as_str(), i.key)).collect::<Vec<_>>(), [("High", 63), ("Low", 64)], "keys after the highest");
}

#[test]
fn a_value_deleted_from_an_enumerated_field_is_taken_out_of_the_ars() {
    use crate::adobe::Value;
    let srv = server("values");
    let vol = personnel(&srv);
    run(&srv, "adobe service\rput system description\rPersonnel.desc\rn\rput submit number\r1\r3\ry\rupdate all ARs\r1\r");
    super::update(&srv, crate::store::now_unix());
    // Section's "Services Software" has Areas depending on it; "System
    // Software" does not.  Then "Tools" is added.
    let out = run(&srv, "adobe service\rchange fieldlist\r1\r1\r7\rSection\r0\r2\r2\r2\r3\r1\rTools\r3\r\r\r\r\r\r\ry\r");
    assert!(out.contains("          Independent EnumeratedItems are:\n        1. Advanced Development\n"), "{out}");
    assert!(out.contains("Cannot delete this enumerated because Area has values depedent on it\n"), "{out}");
    assert!(out.contains("        Section modified.\n"), "{out}");
    let x = srv.adobe.system(SYSTEM).unwrap();
    assert_eq!(x.fields[6].kind.items().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Advanced Development", "Services Software", "Workstation Software", "Other", "Tools"]);
    // With its Areas gone the value can go, from AR 1 as well.
    let mut fields = x.fields.clone();
    fields.remove(7);
    srv.adobe.set_fields(SYSTEM, &fields).unwrap();
    let out = run(&srv, "adobe service\rchange fieldlist\r1\r1\r7\rSection\r0\r2\r2\r3\r\r\r\r\r\r\ry\r");
    assert!(out.contains("Section modified.\n"), "{out}");
    assert!(ar_text(&srv, &vol, 1).contains("Section: \r\r") && ar_text(&srv, &vol, 2).contains("Section: Other\r\r"));
    let x = srv.adobe.system(SYSTEM).unwrap();
    assert_eq!((srv.adobe.value(&x, 1, "Section"), srv.adobe.value(&x, 2, "Section")), (None, Some(Value::Enumerated(5))));
}

#[test]
fn between_its_start_and_stop_times_a_system_is_updated_round_and_round() {
    let srv = server("round");
    personnel(&srv);
    run(&srv, "adobe service\rput system description\rPersonnel.desc\rn\rput submit number\r1\r3\ry\r");
    let x = srv.adobe.system(SYSTEM).unwrap();
    let now = crate::store::now_unix();
    super::update(&srv, now);
    assert_eq!(srv.adobe.value(&x, 1, "Last Name"), None, "no hours, no round");
    srv.adobe.set_time(SYSTEM, true, 1).unwrap();
    srv.adobe.set_time(SYSTEM, false, 0).unwrap();
    // Not at midnight itself, the one second outside these hours.
    let clock = now + crate::time::host_utc_offset();
    let noon = clock - clock.rem_euclid(86_400) + 43_200 - crate::time::host_utc_offset();
    for _ in 0..2 {
        srv.adobe.set_value(SYSTEM, 1, "Last Name", None).unwrap();
        super::update(&srv, noon);
        assert!(srv.adobe.value(&x, 1, "Last Name").is_some());
    }
}

#[test]
fn a_system_backed_up_and_destroyed_is_restored_whole() {
    let srv = server("backup");
    let vol = personnel(&srv);
    srv.fs.add_drawer(&vol, "Backup", "", 0).unwrap();
    run(&srv, "adobe service\rput system description\rPersonnel.desc\rn\rput submit number\r1\r30\ry\rmake accelerator file\r1\r2\r");
    srv.boot.put("Personnel.user", b"Adobe.InitialTool: Query\n").unwrap();
    // The folder is made.
    let path = format!("({vol})Backup/Adobe");
    let out = run(&srv, &format!("adobe service\rbackup systems\r1\r{path}\ry\r"));
    assert!(out.contains(&format!("Backup path is set to: {path}\nConfirm (Y/N):  y\n")), "{out}");
    assert!(out.contains("        Storing System Description... Done.\n        Storing .user file... Done.\n        Storing ...Updater Backing... Done.\n        Storing ...Accelerator Files... Done.\n"), "{out}");
    // These wait for the service to be stopped.
    assert!(!run(&srv, "adobe service\rdestroy AR system\r").contains("Name of system to delete"));
    srv.stop_service(crate::catalog::Service::Adobe).unwrap();
    let out = run(&srv, "adobe service\rput default user file\rNo.user\rput default user file\rPersonnel.user\rpersonnel records\ry\r");
    assert!(out.contains("file must be local.\n") && out.contains("Adobe Systems: \n        Personnel Records\nAdobe System:  personnel records\nConfirm (Y/N):  y\nDone.\n"), "{out}");
    let out = run(&srv, &format!("adobe service\rdestroy AR system\rNobody\rdestroy AR system\rPersonnel Records\rn\ry\rn\rdestroy AR system\rPersonnel Records\ry\r{path}\ry\rn\ry\rn\rn\ry\ry\r"));
    assert!(out.contains("        No AR system by that name!\n") && out.contains("Are you sure (Y/N):  n\nDelete request canceled.\n"), "{out}");
    assert!(out.contains("Save Accelerator File (Y/N):  n\nGo ahead with Destroy (Y/N):  y\nAre you sure (Y/N):  y\nAdobe>"), "{out}");
    assert!(srv.adobe.systems().is_empty());
    srv.start_service(crate::catalog::Service::Adobe).unwrap();
    let out = run(&srv, &format!("adobe service\rrestore AR system\rPersonnel Records\r{path}\ry\ry\ry\ry\ry\rrestore AR system\rPersonnel Records\r{path}\ry\r"));
    assert!(out.contains("            (file service:domain:xerox)file drawer/file folder \n        Restore From: "), "{out}");
    assert!(out.contains("Restore Accelerator Files (Y/N):  y\nAdobe>") && out.contains("this system already exists\n"), "{out}");
    let x = srv.adobe.system(SYSTEM).unwrap();
    assert_eq!((x.fields.len(), x.next_submit), (14, 30));
    assert_eq!(srv.adobe.value(&x, 1, "Last Name"), Some(crate::adobe::Value::Bounded("Smith".into())));
    assert_eq!(srv.adobe.default_user(SYSTEM).unwrap(), b"Adobe.InitialTool: Query\n");
    let out = run(&srv, "adobe service\rget default user file\r1\rget default user file\r1\r");
    assert!(out.contains("PersonnelRecords.user already exists on working directory.\n"), "{out}");
    assert_eq!(std::fs::read(srv.boot.dir().join("PersonnelRecords.user")).unwrap(), b"Adobe.InitialTool: Query\n");
}
