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

const SYSTEM: &str = "Personnel Records:Drongo:Xerox";

/// The guide's Personnel Records, kept on this server's File Service in
/// a drawer `Personnel`, its description in the working directory; and
/// two ARs.
fn personnel(srv: &Arc<Server>) -> String {
    let vol = srv.fs.volumes().unwrap()[0].name.clone();
    srv.fs.add_drawer(&vol, "Personnel", "", 0).unwrap();
    let text = crate::adobe::tests::PERSONNEL.replace("Personnel Records:Domain:Organization", SYSTEM).replace("FS:Domain:Organization", &vol).replace("PersonnelRecords/ARs", "Personnel");
    srv.boot.put("Personnel.desc", text.as_bytes()).unwrap();
    let mut place = super::super::remote::resolve_for(srv, None, &format!("({vol})Personnel")).unwrap();
    for (n, ar) in [(1, "Number: 1\rLast Name: Smith\rSection: Services Software\rOther Notes: none\r"), (2, "Number: 2\rLast Name: Jones\rSection: Other\r")] {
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
fn a_system_is_put_listed_shown_and_registered_with_the_guides_words() {
    let srv = server("put");
    personnel(&srv);
    let out = run(&srv, "adobe service\rput system description\rPersonnel.desc\ry\r");
    assert!(out.contains("Parse Only? (Y/N):  y\nParsing Description... OK.\n"), "{out}");
    assert!(srv.adobe.systems().is_empty(), "parsed only");
    let out = run(&srv, "adobe service\rput system description\rPersonnel.desc\rn\rput system description\rPersonnel.desc\rn\rlist systems\r");
    assert!(out.contains("Storing Description ... ok.\nDone.\n") && out.contains("Storing Description ... Adobe system already exists.\n"), "{out}");
    assert!(out.contains(&format!("Systems\n{SYSTEM}\nAdobe>")), "{out}");
    let out = run(&srv, "adobe service\rset start time\r1\r23:00\rset stop time\r1\r4:00\rset stop time\r1\r25:00\rput submit number\r1\r22\ry\rshow system parameters\r1\r");
    assert!(out.contains("Adobe systems\n        1. Personnel Records:Drongo:Xerox\nEnter System number (1..1):  1\n"), "{out}");
    assert!(out.contains("Invalid Time Entered!\n"), "{out}");
    assert!(out.contains("System Parameters for Personnel Records:Drongo:Xerox\n        Host: ") && out.contains("        Version: 1\n        Next Submit Number: 22\n        Start Time: 23:00:00\n        Stop Time: 04:00:00\n"), "{out}");
    let service = crate::chs::Name::new("Drongo Adobe", "Drongo", "Xerox");
    crate::exec::databases::Keeper::Adobe.give(&srv, &service.to_string(), "").unwrap();
    srv.chs.create_object(&service).unwrap();
    srv.chs.add_item(&service, crate::chs::property::ADOBE_SERVICE, &crate::chs::string_item("")).unwrap();
    let out = run(&srv, &format!("adobe service\rregister system\rPersonnel Records\rregister system\r{SYSTEM}\ry\rfind database/service\r{SYSTEM}\rfind database/service\rDrongo Adobe:Drongo:Xerox\rshow client activity\r"));
    assert!(out.contains("Name not entered in proper format\n"), "{out}");
    assert!(out.contains(&format!("Registering {SYSTEM}\nConfirm (Y/N):  y\nDone.\n")), "{out}");
    assert!(out.contains(&format!("Service Name:  {SYSTEM}\nDrongo Adobe:Drongo:Xerox\n")), "{out}");
    assert!(out.contains(&format!("Service Name:  Drongo Adobe:Drongo:Xerox\n{SYSTEM}\n")), "{out}");
    assert!(out.contains("        Client Count: 0\n"), "{out}");
    assert!(srv.adobe.system(SYSTEM).unwrap().registered);
    let out = run(&srv, &format!("adobe service\runregister system\r{SYSTEM}\ry\rfind database/service\r{SYSTEM}\r"));
    assert!(out.contains(&format!("Unregistering {SYSTEM}\nConfirm (Y/N):  y\nDone.\n")) && out.contains("DataBase/Service does not exist\n"), "{out}");
}

#[test]
fn accelerators_come_from_the_ar_files_and_field_changes_edit_them() {
    let srv = server("ars");
    let vol = personnel(&srv);
    run(&srv, "adobe service\rput system description\rPersonnel.desc\rn\r");
    let out = run(&srv, "adobe service\rmake accelerator file\r1\r12\rmake accelerator file\r1\r2\r");
    assert!(out.contains("No accelerator file for this field because it is an unbounded string\n"), "{out}");
    assert!(out.contains("Making Accelerator file for Last Name: 1.. 2\n"), "{out}");
    let x = srv.adobe.system(SYSTEM).unwrap();
    assert_eq!(srv.adobe.value(&x, 2, "Last Name"), Some(crate::adobe::Value::Bounded("Jones".into())));

    // The updater reads listed ARs, and drops ARs with no file.
    let out = run(&srv, "adobe service\rupdate specified ARs\r1\r1\r3\rexamine updatelist\r1\r");
    assert!(out.contains("Enter a range of AR numbers.\n") && out.contains("Update List contains: 1-3\n"), "{out}");
    super::update(&srv, crate::store::now_unix());
    assert!(srv.adobe.update_list(SYSTEM).is_empty());
    assert_eq!(srv.adobe.value(&x, 1, "Section"), Some(crate::adobe::Value::Enumerated(2)));

    // Renaming a field edits every AR and moves its accelerator.
    let out = run(&srv, "adobe service\rchange fieldlist\r1\r1\r2\rSurname\r\r\r\r\r\r\r\ry\r");
    assert!(out.contains("Type of change?\n        1. Modify\n        2. Add\n        3. Remove\n"), "{out}");
    assert!(out.contains("MaxLength (1..512):  30") && out.contains("Editing ARs: 1.. 2\nSurname modified.\n"), "{out}");
    assert!(ar_text(&srv, &vol, 1).contains("Surname: Smith\r"));
    let x = srv.adobe.system(SYSTEM).unwrap();
    assert_eq!((x.version, srv.adobe.value(&x, 1, "Surname")), (2, Some(crate::adobe::Value::Bounded("Smith".into()))));
    // Removing one takes it out of every AR; the ARId field stays.
    let out = run(&srv, "adobe service\rchange fieldlist\r1\r3\r12\ry\rchange fieldlist\r1\r3\r1\rchange fieldlist\r1\r3\r7\r");
    assert!(out.contains("Remove Other Notes? (Y/N):  y\nEditing ARs: 1.. 2\nOther Notes removed.\n"), "{out}");
    assert!(out.contains("Can't delete arId field\n") && out.contains("Can't delete field because it is depended on by Area\n"), "{out}");
    assert!(!ar_text(&srv, &vol, 1).contains("Other Notes"));
    // Adding an independent enumerated field.
    let out = run(&srv, "adobe service\rchange fieldlist\r1\r2\r4\rPriority\r0\rHigh\rLow\r\r\r\r\r\r\r\ry\r");
    assert!(out.contains("Field Type?\n        1. DateTime\n") && out.contains("Independent EnumeratedItems\nEnumeratedItem:  High\nEnumeratedItem:  Low\nEnumeratedItem:  \n"), "{out}");
    assert!(out.contains("Priority added.\n"), "{out}");
    let x = srv.adobe.system(SYSTEM).unwrap();
    assert_eq!(x.field("Priority").unwrap().kind.items().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["High", "Low"]);
}

#[test]
fn a_system_backed_up_and_destroyed_is_restored_whole() {
    let srv = server("backup");
    let vol = personnel(&srv);
    srv.fs.add_drawer(&vol, "Backup", "", 0).unwrap();
    run(&srv, "adobe service\rput system description\rPersonnel.desc\rn\rmake accelerator file\r1\r2\r");
    srv.adobe.set_default_user(SYSTEM, b"Adobe.InitialTool: Query\n").unwrap();
    let out = run(&srv, &format!("adobe service\rbackup systems\r1\r({vol})Backup\ry\r"));
    assert!(out.contains(&format!("Backup path is set to: ({vol})Backup\nConfirm (Y/N):  y\n")), "{out}");
    assert!(out.contains("Storing System Description... Done\nStoring .user file... Done\nStoring ...Updater Backing... Done\nStoring ...Accelerator Files... Done\n"), "{out}");
    // Destroy AR System waits for the service to be stopped.
    assert!(!run(&srv, "adobe service\rdestroy AR system\r").contains("Name of system to delete"));
    srv.stop_service(crate::catalog::Service::Adobe).unwrap();
    let out = run(&srv, "adobe service\rdestroy AR system\rNobody\rdestroy AR system\rPersonnel Records\rn\ry\r");
    assert!(out.contains("No AR system by that name!\n") && out.contains("Go ahead with Destroy? (Y/N):  y\nDone.\n"), "{out}");
    assert!(srv.adobe.systems().is_empty());
    srv.start_service(crate::catalog::Service::Adobe).unwrap();
    let out = run(&srv, &format!("adobe service\rrestore AR system\rPersonnel Records\r({vol})Backup\ry\ry\ry\ry\r"));
    assert!(out.contains("    (file service:domain:xerox)file drawer/file folder \nRestore From: ") && out.ends_with("Done.\nAdobe>"), "{out}");
    let x = srv.adobe.system(SYSTEM).unwrap();
    assert_eq!(x.fields.len(), 14);
    assert_eq!(srv.adobe.value(&x, 1, "Last Name"), Some(crate::adobe::Value::Bounded("Smith".into())));
    assert_eq!(srv.adobe.default_user(SYSTEM).unwrap(), b"Adobe.InitialTool: Query\n");
    let out = run(&srv, "adobe service\rget default user file\r1\rget default user file\r1\r");
    assert!(out.contains("Done.\n") && out.contains("Personnel Records.user already exists on working directory.\n"), "{out}");
}
