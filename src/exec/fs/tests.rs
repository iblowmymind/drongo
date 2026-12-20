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
    let srv = Server::start(p).unwrap();
    // The drawers' owners, which fsadm5 GetValidChsName finds in the
    // Clearinghouse.
    srv.chs.create_organization("Xerox").unwrap();
    srv.chs.create_domain("Xerox", "Drongo").unwrap();
    for user in ["Debbie M. Jansen", "Tom", "Baker"] {
        srv.chs.create_object(&crate::chs::Name::new(user, "Drongo", "Xerox")).unwrap();
    }
    srv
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
    // Laid out as Services 11.2 ServerCmdsImpl entries 29 and 45; a
    // volume in the server's domain is named by its local name.
    assert!(out.contains("Volume name      Used/available (%)     Status\nDrongo           ?                      online\n"), "{out}");
}

#[test]
fn set_column_pads_or_starts_a_new_line_past_it() {
    let mut s = String::from("ab");
    super::to_column(&mut s, 5);
    assert_eq!(s, "ab   ");
    let mut s = String::from("x\nabcdef");
    super::to_column(&mut s, 3);
    assert_eq!(s, "x\nabcdef\n   ");
    let mut s = String::from("abc");
    super::to_column(&mut s, 3);
    assert_eq!(s, "abc");
}

#[test]
fn a_file_drawer_is_added_with_an_access_list_and_listed_as_the_guide_shows() {
    let srv = server("drawer");
    let out = session(
        &srv,
        "file\radd file drawer\rDocumentation\rDebbie M. Jansen\r0\ry\r*\ry\ry\ry\ry\rn\rn\r\
         list file drawers\r*\ry\ry\ry\r",
    );
    assert!(out.contains("Owner's name:  Debbie M. Jansen\nPage limit (type 0 for no limit) (0 .. 2147483647):  0\nDebbie M. Jansen:Drongo:Xerox is granted full access."), "{out}");
    assert!(out.contains("Enter User, Alias, or Group Name:  *\nAdding new name to access list"), "{out}");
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
    assert!(out.contains("The specified desktop name was not found.") && out.contains("Delete Tom Sawyer? (Y/N):  y\nDone."), "{out}");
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
    assert!(out.contains("Container:  Baker\nFile name: ") && out.contains("Delete Baker/Memo!1 (Y/N):  y\n1 file deleted."), "{out}");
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
    assert!(out.contains("Report location:  (Drongo)Reports\nDone."), "{out}");
    let dir = srv.fs.drawer_dir("Drongo:Drongo:Xerox", "Reports");
    let report = std::fs::read_dir(&dir).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with("Disk Usage Report")).unwrap();
    let text = std::fs::read_to_string(report.path()).unwrap();
    assert!(text.starts_with("Volume Drongo:Drongo:Xerox\rDisk Usage Report-") && text.contains("Reports"), "{text}");
}

/// Wait for a volume's running backup to end.
fn backed_up(srv: &Arc<Server>) {
    for _ in 0..500 {
        if srv.file_backups().is_empty() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the backup did not end");
}

#[test]
fn a_volume_is_backed_up_in_increments_to_a_backup_volume_and_restored_from_them() {
    let srv = server("backup");
    let v = "Drongo:Drongo:Xerox";
    srv.fs.create("Spare:Drongo:Xerox").unwrap();
    srv.fs.add_drawer("Spare:Drongo:Xerox", "FSBackup", "", 0).unwrap();
    srv.fs.add_drawer(v, "Tom", "", 0).unwrap();
    let tom = srv.fs.drawer_dir(v, "Tom");
    std::fs::write(tom.join("Fence"), b"whitewash").unwrap();
    std::fs::File::options().write(true).open(tom.join("Fence")).unwrap().set_modified(std::time::UNIX_EPOCH).unwrap();
    let out = session(&srv, "file\rset backup parameters\r1\r2\rSpare\rFSBackup\r\r\r\r7\rn\rshow backup parameters\r1\r");
    assert!(out.contains("Backup medium: Rigid disk\nBackup volume group: Spare\nBackup file drawer: FSBackup\n"), "{out}");
    let out = session(&srv, "file\rbackup file system\r1\ry\rn\r");
    assert!(out.contains("Backup will be started immediately.") && out.contains("FS: Backup is starting ...\nFS: Backup completed normally.\nFS: Source volume Drongo:Drongo:Xerox\n"), "{out}");
    let incs = srv.fs.increments(v);
    assert_eq!(incs.len(), 1);
    assert!(incs[0].complete && incs[0].full && incs[0].files >= 1, "{incs:?}");
    // The next increment, in the background, takes only what changed.
    let _ = session(&srv, "file\rbackup file system\r1\ry\ry\r");
    backed_up(&srv);
    assert_eq!(srv.fs.increments(v)[1].files, 0);
    let out = session(&srv, "file\rshow backup index\r1\r1\r1\r");
    assert!(out.contains("This increment completed normally.") && out.contains("Tom!1\n  Fence!1"), "{out}");
    std::fs::remove_file(tom.join("Fence")).unwrap();
    let out = session(&srv, "file\rrestore container\r1\rTom\ry\r\rn\rn\rn\r");
    assert!(out.contains("Restore backup increments in reverse order.") && out.contains("Tom!1/Fence!1\n1 files restored.\nDone."), "{out}");
    assert_eq!(std::fs::read(tom.join("Fence")).unwrap(), b"whitewash");
}

#[test]
fn a_container_is_copied_to_an_archive_file_and_restored_from_it() {
    let srv = server("archive");
    let v = "Drongo:Drongo:Xerox";
    srv.fs.add_drawer(v, "Tom", "", 0).unwrap();
    let tom = srv.fs.drawer_dir(v, "Tom");
    std::fs::write(tom.join("Fence"), b"whitewash").unwrap();
    let to = std::env::temp_dir().join(format!("drongo-container-{}.tar.gz", std::process::id()));
    let _ = std::fs::remove_file(&to);
    let out = session(&srv, &format!("file\rcopy container\rTom\rnowhere.zip\r{}\r", to.display()));
    assert!(out.contains("Copy Container is starting...\nDone."), "{out}");
    assert!(srv.fs.increments(v).is_empty(), "a copied container is no backup increment");
    std::fs::remove_file(tom.join("Fence")).unwrap();
    let out = session(&srv, &format!("file\rrestore container\rTom/Fence\rn\r\rn\rn\r1\r{}\r\r", to.display()));
    assert!(out.contains("Please indicate the Backup source.") && out.contains("Tom!1/Fence!1\n"), "{out}");
    assert_eq!(std::fs::read(tom.join("Fence")).unwrap(), b"whitewash");
    assert!(session(&srv, "file\rstop backup\r").contains("Backup is not running."));
    let _ = std::fs::remove_file(&to);
}

#[test]
fn a_new_drawer_name_with_an_illegal_character_is_asked_again() {
    // SDS 14 fsadm5 GetDrawerName: IsIllegalChar refuses # : ; < ' > [ * ] ,
    // in a new drawer's name, says "Illegal character." and asks again.
    let srv = server("illegal");
    let out = session(&srv, &format!("file\radd file drawer\rBad*Name\rGood:One\r{}\rDocs\rTom\r0\rn\r", "x".repeat(101)));
    assert_eq!(out.matches("Illegal character.").count(), 2, "{out}");
    assert!(out.contains("Maximum number of characters is 100"), "{out}");
    let v = srv.fs.volumes().unwrap()[0].name.clone();
    assert!(srv.fs.drawer(&v, "Docs").unwrap().is_some());
    assert!(srv.fs.drawer(&v, "Bad*Name").unwrap().is_none());
}

#[test]
fn owners_and_access_list_names_are_checked_in_the_clearinghouse_as_fsadm5_does() {
    // SDS 14 fsadm5 GetValidChsName: a name with no `*` must be in the
    // Clearinghouse; an owner takes no `*`; an access list's patterns
    // (CheckWildcardValidity) are all-`*` parts, a wild domain only with a
    // wild name, and a named domain must exist.
    let srv = server("chsname");
    let out = session(
        &srv,
        "file\radd file drawer\rPlans\rNobody\rT*m\rTom\r0\ry\r\
         T*:Drongo:Xerox\r*:*:Xerox\ry\ry\rn\rn\rn\ry\r\
         *:Nowhere:Xerox\r*:Drongo:Xerox\ry\rn\rn\rn\rn\rn\r",
    );
    assert!(out.contains("Owner's name:  Nobody\nUser, alias, or group name could not be validated.\n"), "{out}");
    assert!(out.contains("T*m\nIllegal character.\n"), "{out}");
    assert!(out.contains("T*:Drongo:Xerox\nIllegal Name\n"), "{out}");
    assert!(out.contains("*:Nowhere:Xerox\nUser, alias, or group name could not be validated.\n"), "{out}");
    let v = srv.fs.volumes().unwrap()[0].name.clone();
    let d = srv.fs.drawer(&v, "Plans").unwrap().unwrap();
    assert_eq!(d.owner, "Tom:Drongo:Xerox");
    let members: Vec<&str> = d.access.iter().map(|(m, _)| m.as_str()).collect();
    assert_eq!(members, ["Tom:Drongo:Xerox", "*:*:Xerox", "*:Drongo:Xerox"], "{out}");
}
