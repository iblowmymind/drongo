use super::super::term::Script;
use super::super::Session;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-fs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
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
    // The drawer is a folder the Filing service now serves, beside the
    // volume's desktop directory.
    assert_eq!(srv.fs.shares().len(), 2);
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
    assert_eq!(srv.fs.shares().len(), 2);
}

#[test]
fn desktops_are_listed_and_deleted_and_their_directory_cannot_be() {
    let srv = server("desktops");
    let out = session(&srv, "file\rlist desktops\rdelete file drawer\rDesktops\r");
    assert!(out.contains("No desktops.") && out.contains("Desktops cannot be deleted."), "{out}");
    let d = srv.fs.drawer_dir("Drongo:Drongo:Xerox", crate::volumes::DESKTOPS).join("Tom Sawyer");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("x"), [0; 700]).unwrap();
    let out = session(&srv, "file\rlist desktops\rdelete desktop\rNobody\rdelete desktop\rtom sawyer\ry\rlist desktops\r");
    assert!(out.contains("Tom Sawyer") && out.contains("Total space used by listed desktops: 2 disk pages"), "{out}");
    assert!(out.contains("The specified desktop name was not found.") && out.contains("Delete Tom Sawyer? (Y/N): y\nDone."), "{out}");
    assert!(!d.exists());
}

#[test]
fn activity_and_statistics_show_the_file_service_connections_and_counts() {
    let srv = server("activity");
    assert!(session(&srv, "file\rshow activity\r").contains("No Activity."));
    srv.filing_activity.opened(1, "Tom Sawyer:Drongo:Xerox".into(), "Drongo:Drongo:Xerox".into());
    srv.filing_activity.called(1, 18);
    let out = session(&srv, "file\rshow activity\rshow statistics\r");
    assert!(out.contains("User Name") && out.contains("Tom Sawyer:Drongo:Xerox  Drongo:Drongo:Xerox"), "{out}");
    assert!(out.contains("Total number of connections: 1\n") && out.contains("Number of List operations: 1\n"), "{out}");
    let out = session(&srv, "file\rreset statistics\ry\rshow statistics\r");
    assert!(out.contains("Number of List operations: 0\n"), "{out}");
}

#[test]
fn delete_old_versions_asks_as_the_booklet_shows_and_keeps_the_newest() {
    let srv = server("versions");
    session(&srv, "file\radd file drawer\rBaker\rBaker\r\rn\r");
    let dir = srv.fs.drawer_dir("Drongo:Drongo:Xerox", "Baker");
    for h in ["Memo", "Memo!2"] {
        std::fs::write(dir.join(h), [0; 10]).unwrap();
    }
    std::fs::write(dir.join(crate::xns::filing::tree::SIDECAR), "Memo\tname=Memo\tversion=1\nMemo!2\tname=Memo\tversion=2\n").unwrap();
    let out = session(&srv, "file\rdelete old versions\rBaker\r\r1\rn\ry\ry\r");
    assert!(out.contains("Container: Baker\nFile name: ") && out.contains("Delete Baker/Memo!1 (Y/N): y\n1 file deleted."), "{out}");
    assert!(!dir.join("Memo").exists() && dir.join("Memo!2").exists());
}

#[test]
fn a_volume_is_renamed_when_offline_and_deleted_once_confirmed() {
    let srv = server("volumes");
    session(&srv, "file\rcreate volume\rSpare\r");
    let out = session(&srv, "file\rchange volume\rExtra\ry\r");
    assert!(out.contains("Done."), "{out}");
    assert!(srv.fs.volume("Extra:Drongo:Xerox").unwrap().is_some());
    let out = session(&srv, "file\rdelete volume\r1\ry\r");
    assert!(out.contains("Volume deleted."), "{out}");
    assert!(srv.fs.volume("Extra:Drongo:Xerox").unwrap().is_none());
}

#[test]
fn a_disk_usage_report_is_stored_as_a_document_in_the_location_given() {
    let srv = server("usage");
    session(&srv, "file\radd file drawer\rReports\rTom\r\rn\r");
    let out = session(&srv, "file\rreport disk usage\r*\r0\r(Drongo)Reports\r");
    assert!(out.contains("Report location: (Drongo)Reports\nDone."), "{out}");
    let dir = srv.fs.drawer_dir("Drongo:Drongo:Xerox", "Reports");
    let report = std::fs::read_dir(&dir).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with("Disk Usage Report")).unwrap();
    let text = std::fs::read_to_string(report.path()).unwrap();
    assert!(text.starts_with("Volume Drongo:Drongo:Xerox\rDisk Usage Report-") && text.contains("Reports"), "{text}");
}
