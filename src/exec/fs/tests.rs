use super::super::term::Script;
use super::super::Session;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-fs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

fn session(srv: &Arc<Server>, keys: &str) -> String {
    let mut t = Script::typing(keys);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    t.out.replace('\x07', "")
}

#[test]
fn a_new_prefix_serves_one_volume_named_as_the_server() {
    let srv = server("default");
    let out = session(&srv, "file\rlist volumes\r");
    assert!(out.contains("Drongo:Drongo:Xerox  (online)"), "{out}");
}

#[test]
fn a_file_drawer_is_added_with_an_access_list_and_listed_as_the_guide_shows() {
    let srv = server("drawer");
    let out = session(
        &srv,
        "file\radd file drawer\rDocumentation\rDebbie M. Jansen\r0\ry\r*\ry\ry\ry\ry\rn\rn\r\
         list file drawers\r*\ry\ry\ry\r",
    );
    assert!(out.contains("Owner's name: Debbie M. Jansen\nPage limit (type 0 for no limit) (0 .. 2147483647): 0\nDebbie M. Jansen:Drongo:Xerox is granted full access."), "{out}");
    assert!(out.contains("Enter User, Alias, or Group Name: *\nAdding new name to access list"), "{out}");
    assert!(out.contains("Documentation\n   owner: Debbie M. Jansen:Drongo:Xerox\n   size:        0 disk pages\n   access list:\n        Debbie M. Jansen:Drongo:Xerox\n             permission to read, write, add, remove, change access\n        *:Drongo:Xerox\n             permission to read, write, add, remove\n"), "{out}");
    // The drawer is a folder the Filing service now serves.
    assert_eq!(srv.fs.shares().len(), 1);
}

#[test]
fn a_volume_taken_offline_serves_no_drawers_until_online_again() {
    let srv = server("offline");
    session(&srv, "file\radd file drawer\rPlans\rTom\r\rn\r");
    let out = session(&srv, "file\roffline volume\r");
    assert!(out.contains("Volume offline."), "{out}");
    assert!(srv.fs.shares().is_empty());
    let out = session(&srv, "file\ronline volume\r");
    assert!(out.contains("Bringing volume online ...\n    Validating Clearinghouse entry for\n    Drongo:Drongo:Xerox\n    Done\nVolume online."), "{out}");
    assert_eq!(srv.fs.shares().len(), 1);
}
