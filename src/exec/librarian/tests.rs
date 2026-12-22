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

/// The names of what a drawer holds.
fn drawer(srv: &Server, volume: &str, name: &str) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(srv.fs.drawer_dir(volume, name)).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
    all.sort();
    all
}

/// Wait for what the service does by itself.
fn until(what: impl Fn() -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !what() {
        assert!(std::time::Instant::now() < end, "it never came");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn databases_are_created_set_listed_registered_and_destroyed_with_services_11_words() {
    let srv = server("db");
    let out = run(&srv, "librarian service\rcreate database\rbad:name\rcreate database\rTools\rcreate database\rtools\r");
    assert!(out.contains("Illegal database name.  Special characters not allowed.  Command cancelled.\n"), "{out}");
    assert!(out.contains("Creating 'Tools' ... done.\n") && out.contains("Creating 'tools' ... already exists\n"), "{out}");
    let out = run(&srv, "librarian service\rset readers\r1\rCoders\rset authentication level\r1\r1\rlist databases\r\ry\r");
    assert!(out.contains("        Which database?\n        1    Tools\n") && out.contains("Group allowed to read this data base: "), "{out}");
    assert!(out.contains("\nTools\n  .LibDB  ") && out.contains("  Readers:  Coders:Drongo:Xerox\n  Writers:  *\n  Authentication level:  strong\n  Backup path:  don't backup\n\n"), "{out}");
    let file: Vec<&str> = out.lines().find_map(|l| l.strip_prefix("  .LibDB")).unwrap().split("    ").collect();
    let (date, size) = (file[file.len() - 1], file[file.len() - 2].trim().parse::<u64>());
    assert!(size.is_ok_and(|n| n > 0) && crate::xtime::parse(date, 0).is_some(), "bytes, then the date: {out}");
    // `*` where the server is stands for anyone.
    run(&srv, "librarian service\rset readers\r1\r*\r");
    assert_eq!(srv.librarian.database("Tools").unwrap().readers, "*");
    // Without Verbose feedback, names alone; none that match, nothing.
    let out = run(&srv, "librarian service\rlist databases\rT*\rn\r");
    assert!(out.contains("n\nTools\nLS"), "{out}");
    let out = run(&srv, "librarian service\rlist databases\rX*\rn\r");
    assert!(out.contains("n\nLS"), "{out}");
}

#[test]
fn a_registered_database_has_an_entry_that_names_its_librarian_and_the_librarian_one_that_names_it() {
    use crate::chs::{property, Name};
    let srv = server("register");
    srv.librarian.create("Tools").unwrap();
    let service = super::super::databases::Keeper::Librarian.name(&srv);
    let out = run(&srv, "librarian service\rregister database\rTools\rregister database\rTools\rregister database\rNone\r");
    assert!(out.contains("Database name:  Tools\nRegistering 'Tools' ... done.\n"), "{out}");
    assert!(out.contains("Registering 'Tools' ... \n        CH entry already existed"), "{out}");
    assert!(out.contains("Registering 'None' ... No such database.\n"), "{out}");
    let n = Name::parse("Tools:Drongo:Xerox", &Name::default());
    assert!(srv.chs.retrieve_item(&n, property::LIBRARIAN_DATABASE).is_ok());
    let member = |of: &Name, who: &Name| srv.chs.is_member(of, property::MEMBERS, property::MEMBERS, who).is_ok_and(|(m, _)| m);
    assert!(member(&n, &service) && member(&service, &n));
    // Destroy Database waits for the service to be stopped, and does not
    // unregister.
    assert!(!run(&srv, "librarian service\rdestroy database\r1\ry\r").contains("Destroying"));
    srv.stop_service(crate::catalog::Service::Librarian).unwrap();
    let out = run(&srv, "librarian service\rdestroy database\r1\ry\r");
    assert!(out.contains("Destroy Tools.  Confirm (Y/N):  y\nDestroying 'Tools' ... done.\n"), "{out}");
    assert!(srv.chs.distinguished(&n).is_some() && srv.librarian.databases().is_empty());
    srv.start_service(crate::catalog::Service::Librarian).unwrap();
    let out = run(&srv, "librarian service\runregister database\rTools\r");
    assert!(out.contains("Unregistering 'Tools' ... done.\n"), "{out}");
    assert!(srv.chs.distinguished(&n).is_none() && !member(&service, &n));
    // An entry another service keeps too stays, with that service alone.
    let keeper = super::super::databases::Keeper::Librarian;
    keeper.register(&srv, &n).unwrap();
    let other = Name::new("Other Library", "Drongo", "Xerox");
    srv.chs.create_object(&other).unwrap();
    srv.chs.add_member(&n, property::MEMBERS, &other).unwrap();
    keeper.unregister(&srv, &n).unwrap();
    assert!(srv.chs.distinguished(&n).is_some() && member(&n, &other) && !member(&n, &service));
}

#[test]
fn a_database_backs_up_to_a_file_drawer_and_recovers_from_it() {
    let srv = server("backup");
    srv.librarian.create("Src").unwrap();
    srv.librarian.create_libject("Src", "Foo.mesa", b"", "Ann:Drongo:Xerox").unwrap();
    let vol = srv.fs.volumes().unwrap()[0].name.clone();
    srv.fs.add_drawer(&vol, "Libraries", "", 0).unwrap();
    let out = run(&srv, &format!("librarian service\rset backup path\r1\r({vol})Libraries\r\x082\rbackup databases\r"));
    assert_eq!(srv.librarian.database("Src").map(|d| (d.backup_path, d.versions)), Some((format!("({vol})Libraries/"), 2)));
    assert!(!out.contains("backup started"), "the service's log tells of backups, not the Executive: {out}");
    until(|| drawer(&srv, &vol, "Libraries").len() == 1);
    // Later backups are later versions; two are kept.
    let d = srv.librarian.database("Src").unwrap();
    super::back_up(&srv, &d).unwrap();
    super::back_up(&srv, &d).unwrap();
    assert_eq!(drawer(&srv, &vol, "Libraries").len(), 2);
    let who = || srv.librarian.libject("Src", "Foo.mesa").unwrap().unwrap().checked_out_by;
    let out = run(&srv, "librarian service\rcheckin libject\r1\rFoo.mesa\rcheckin libject\r1\rFoo.mesa\rcheckin libject\r1\rBar\r");
    assert!(out.contains("Checking in Foo.mesa ... done.\n") && out.contains("Checking in Foo.mesa ... Not checked out.  Command cancelled.\n") && out.contains("Checking in Bar ... Not found.  Command cancelled.\n"), "{out}");
    assert_eq!(who(), None);
    let out = run(&srv, "librarian service\rrecover database\r1\r\ry\rtoggle tracing\rtoggle tracing\r");
    assert!(out.contains("Recover will delete existing data base.  Confirm (Y/N): ") && !out.contains("recovery"), "{out}");
    assert_eq!(who().as_deref(), Some("Ann:Drongo:Xerox"));
    assert!(out.contains("        Tracing now on.\n") && out.contains("        No more tracing.\n"), "{out}");
    // One that can't be had leaves the database alone.
    run(&srv, &format!("librarian service\rrecover database\r1\r\x08\x08\x08({vol})Nowhere/\ry\r"));
    assert!(who().is_some());
}

#[test]
fn expunging_the_librarian_asks_twice_and_takes_its_databases_and_entries_with_it() {
    use super::super::databases::Keeper;
    let d = std::env::temp_dir().join(format!("drongo-ls-exec-expunge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start_with(p, crate::server::Startup::Interrupted).unwrap();
    let names = ["Drongo Library", "Tools"].map(|n| crate::chs::Name::new(n, "Drongo", "Xerox"));
    srv.librarian.create("Tools").unwrap();
    Keeper::Librarian.give(&srv, &names[0].to_string(), "").unwrap();
    srv.chs.create_object(&names[0]).unwrap();
    Keeper::Librarian.register(&srv, &names[1]).unwrap();
    let installed = |s: &crate::catalog::Service| srv.prefix.installed(*s);
    let choice = 1 + crate::catalog::Service::ALL.iter().filter(|s| installed(s)).position(|s| *s == crate::catalog::Service::Librarian).unwrap();
    let out = run(&srv, &format!("expunge service\r{choice}\ry\ry\rn\r"));
    assert!(out.contains("Expunge service will delete all databases.  Confirm (Y/N): ") && out.contains("Are you sure? (Y/N): "), "{out}");
    assert_eq!(srv.librarian.databases().len(), 1);
    let out = run(&srv, &format!("expunge service\r{choice}\ry\ry\ry\r"));
    assert!(out.contains("Librarian Service expunged."), "{out}");
    assert!(srv.librarian.databases().is_empty());
    assert!(names.iter().all(|n| srv.chs.distinguished(n).is_none()));
}
