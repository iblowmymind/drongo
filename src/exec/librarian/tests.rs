use super::super::term::Script;
use super::super::Session;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-ls-exec-{tag}-{}", std::process::id()));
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

#[test]
fn databases_are_created_set_listed_registered_and_destroyed_with_services_11_words() {
    let srv = server("db");
    let out = run(&srv, "librarian service\rcreate database\rbad name\rcreate database\rTools\rcreate database\rtools\r");
    assert!(out.contains("Illegal database name.  Special characters not allowed.\n"), "{out}");
    assert!(out.contains("Creating 'Tools' ... done.\n") && out.contains("Creating 'tools' ... already exists\n"), "{out}");
    let out = run(&srv, "librarian service\rset readers\r1\rCoders\rset authentication level\r1\r1\rlist databases\r\ry\r");
    assert!(out.contains("        Which database?\n        1    Tools\n") && out.contains("   Group allowed to read this data base: "), "{out}");
    assert!(out.contains("Tools: ") && out.contains("  Readers:  Coders:Drongo:Xerox\n  Writers:  *\n  Authentication level:  strong\n  Backup path:  don't backup\n"), "{out}");
    // Without Verbose feedback, names alone.
    assert!(run(&srv, "librarian service\rlist databases\rT*\rn\r").contains("Verbose feedback? (Y/N):  n\nTools\nLS"));
    // As the guide's example: the database registered in full.
    let out = run(&srv, "librarian service\rregister database\rTools\r");
    assert!(out.contains("   Database name:  Tools\nRegistering 'Tools:Drongo:Xerox' ... done.\n"), "{out}");
    let n = crate::chs::Name::parse("Tools:Drongo:Xerox", &crate::chs::Name::default());
    let me = crate::chs::Name::parse("Drongo:Drongo:Xerox", &crate::chs::Name::default());
    let (_, item) = srv.chs.retrieve_item(&n, crate::chs::property::LIBRARIAN_SERVICE).unwrap();
    assert_eq!(item, crate::chs::name_item(&me));
    assert!(srv.chs.is_member(&me, crate::chs::property::LIBRARIAN_SERVICE, crate::chs::property::LIBRARIAN_SERVICE, &n).is_ok_and(|(m, _)| m));
    // Destroy Database waits for the service to be stopped, and does not
    // unregister.
    assert!(!run(&srv, "librarian service\rdestroy database\r1\ry\r").contains("Destroying"));
    srv.stop_service(crate::catalog::Service::Librarian).unwrap();
    let out = run(&srv, "librarian service\rdestroy database\r1\ry\r");
    assert!(out.contains("Destroy Tools.  Confirm (Y/N):  y\nDestroying 'Tools' ... done.\n"), "{out}");
    assert!(srv.chs.distinguished(&n).is_some() && srv.librarian.databases().is_empty());
    let out = run(&srv, "librarian service\rcreate database\rTools\runregister database\rTools\r");
    assert!(out.contains("Unregistering 'Tools:Drongo:Xerox' ... done.\n"), "{out}");
    assert!(srv.chs.distinguished(&n).is_none());
}

#[test]
fn a_database_backs_up_to_a_file_drawer_and_recovers_from_it() {
    let srv = server("backup");
    srv.librarian.create("Src").unwrap();
    srv.librarian.put_libject("Src", "Foo.mesa", b"x").unwrap();
    srv.librarian.check_out("Src", "Foo.mesa", "Ann").unwrap();
    let vol = srv.fs.volumes().unwrap()[0].name.clone();
    srv.fs.add_drawer(&vol, "Libraries", "", 0).unwrap();
    let path = format!("({vol})Libraries");
    let out = run(&srv, &format!("librarian service\rset backup path\r1\r{path}\r\x08\x082\rbackup databases\r"));
    assert!(out.contains("Src: backup started.\nSrc: backup completed.\n"), "{out}");
    // A second backup is a second version; three are kept.
    run(&srv, "librarian service\rbackup databases\r");
    run(&srv, "librarian service\rbackup databases\r");
    let kept = std::fs::read_dir(srv.fs.drawer_dir(&vol, "Libraries")).unwrap().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).count();
    assert_eq!(kept, 2);
    srv.librarian.check_in("Src", "Foo.mesa").unwrap();
    let out = run(&srv, "librarian service\rrecover database\rSrc\r\ry\r");
    assert!(out.contains("Recover will delete existing data base.  Confirm (Y/N): ") && out.contains("Src: recovery completed.\n"), "{out}");
    assert!(srv.librarian.libject("Src", "Foo.mesa").unwrap().unwrap().checked_out_by.is_some());
    let out = run(&srv, "librarian service\rcheckin libject\r1\rFoo.mesa\rcheckin libject\r1\rFoo.mesa\rcheckin libject\r1\rBar\rtoggle tracing\rtoggle tracing\r");
    assert!(out.contains("Checking in Foo.mesa ... done.\n") && out.contains("Not checked out.\n") && out.contains("Not found.\n"), "{out}");
    assert!(out.contains("Tracing now on.\n") && out.contains("No more tracing.\n"), "{out}");
}
