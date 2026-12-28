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
    // The drawers' owners, who must be users of the Clearinghouse.
    srv.chs.create_organization("Xerox").unwrap();
    srv.chs.create_domain("Xerox", "Drongo").unwrap();
    for user in ["Debbie M. Jansen", "Tom", "Baker"] {
        let name = srv.chs.create_object(&crate::chs::Name::new(user, "Drongo", "Xerox")).unwrap();
        srv.chs.add_item(&name, crate::chs::property::USER, &[0]).unwrap();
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
    assert!(out.contains("Owner's name:  Debbie M. Jansen\nPage limit (type 0 for no limit) (0 .. 2147483647):  0\x08 \x080\n        Debbie M. Jansen:Drongo:Xerox is granted full access.\n"), "{out}");
    assert!(out.contains("Enter User, Alias, or Group Name:  *\n        Adding new name to access list"), "{out}");
    assert!(out.contains("Total space used by listed file drawers: 0 disk pages\n"), "{out}");
    assert!(out.contains("Documentation\n  owner:  Debbie M. Jansen:Drongo:Xerox\n  size:   0 disk pages\n  access list:\n          Debbie M. Jansen:Drongo:Xerox\n              permission to read, write, add, remove, change access\n          *:Drongo:Xerox\n              permission to read, write, add, remove\n"), "{out}");
    assert!(out.contains("Desktops\n  Not a file drawer.\n"), "{out}");
    // The drawer is a folder the Filing service now serves, beside the
    // volume's desktop directory.
    assert_eq!(srv.fs.shares().len(), 2);
}

#[test]
fn a_volume_taken_offline_serves_no_drawers_until_online_again() {
    let srv = server("offline");
    session(&srv, "file\radd file drawer\rPlans\rTom\r\rn\r");
    let out = session(&srv, "file\roffline volume\r");
    assert!(out.contains("        No active users.\n        Done\n"), "{out}");
    assert!(srv.fs.shares().is_empty());
    let out = session(&srv, "file\ronline volume\r");
    assert!(out.contains("Bringing volume online ...\n        Validating Clearinghouse entry for: Drongo:Drongo:Xerox\n        Done\nVolume online."), "{out}");
    assert_eq!(srv.fs.shares().len(), 2);
}

#[test]
fn desktops_are_listed_and_deleted_and_their_directory_cannot_be() {
    let srv = server("desktops");
    let out = session(&srv, "file\rlist desktops\rdelete file drawer\rDesktops\r");
    assert!(out.contains("        No Desktops\n") && out.contains("Desktops\n        File drawer not found\nFile drawer name:"), "{out}");
    let d = srv.fs.drawer_dir("Drongo:Drongo:Xerox", crate::volumes::DESKTOPS).join("Tom Sawyer");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("x"), [0; 700]).unwrap();
    let out = session(&srv, "file\rlist desktops\rdelete desktop\rNobody\r\rdelete desktop\rtom sawyer\ry\rlist desktops\r");
    assert!(out.contains("Tom Sawyer") && out.contains("Total space used by listed desktops: 2 disk pages\n"), "{out}");
    assert!(out.contains("        Desktop not found\n") && out.contains("Desktop Name:  tom sawyer\nConfirm (Y/N):  Y\x08 \x08y\n        Done\n"), "{out}");
    assert!(!d.exists());
}

#[test]
fn activity_and_statistics_show_the_file_service_connections_and_counts() {
    let srv = server("activity");
    assert!(session(&srv, "file\rshow activity\r").contains("        No active users.\n"));
    srv.filing_activity.opened(1, "Tom Sawyer:Drongo:Xerox".into(), "Drongo:Drongo:Xerox".into());
    srv.filing_activity.called(1, 18);
    let out = session(&srv, "file\rshow activity\rshow statistics\r");
    assert!(out.contains("User Name") && out.contains("\nTom Sawyer:Drongo:Xerox              Drongo           "), "{out}");
    assert!(out.contains("File Service statistics since reset "), "{out}");
    assert!(out.contains("         1 Total connections\n") && out.contains("         1 Total List operations\n"), "{out}");
    let out = session(&srv, "file\rreset statistics\rshow statistics\r");
    assert!(out.contains("Done\n") && out.contains("         0 Total List operations\n"), "{out}");
}

#[test]
fn delete_old_versions_asks_as_services_does_and_keeps_the_newest() {
    let srv = server("versions");
    session(&srv, "file\radd file drawer\rBaker\rBaker\r\rn\r");
    let dir = srv.fs.drawer_dir("Drongo:Drongo:Xerox", "Baker");
    for h in ["Memo", "Memo!2"] {
        std::fs::write(dir.join(h), [0; 10]).unwrap();
    }
    std::fs::write(dir.join(crate::xns::filing::tree::SIDECAR), "Memo\tname=Memo\tversion=1\nMemo!2\tname=Memo\tversion=2\n").unwrap();
    let out = session(&srv, "file\rdelete old versions\rBakery\rBaker\r\r\rn\ry\r\rdelete old versions\rBaker\rNotes\r\rn\rn\rdelete old versions\rBaker\r\r\rn\rn\r");
    assert!(out.contains("Container:  Bakery\n        Container not found\nContainer:  "), "{out}");
    assert!(out.contains("\nBaker\nDelete Memo!1? (Y/N):  Y\n        ...deleted\n1 files, 1 disk pages deleted\nDone\n"), "{out}");
    assert!(out.contains("        File name not found\n") && out.contains("        No old versions deleted\nDone\n"), "{out}");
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
    assert!(out.contains("Report location:  (Drongo)Reports\n        Desktops...\n        Reports...\n        Done\n"), "{out}");
    let refused = session(&srv, "file\rreport disk usage\r\r\rReports\rreport disk usage\r\r\r(Drongo)Nowhere\r");
    assert!(refused.contains("Problem with report location:  bad pathname\n") && refused.contains("Problem with report location:  File not found.\n"), "{refused}");
    let dir = srv.fs.drawer_dir("Drongo:Drongo:Xerox", "Reports");
    let report = std::fs::read_dir(&dir).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with("Disk Usage Report")).unwrap();
    let text = std::fs::read_to_string(report.path()).unwrap();
    assert!(text.starts_with("Volume Drongo:Drongo:Xerox\rDisk Usage Report-") && text.ends_with("< Never\rDesktops\r               0        0           0        0         0        0        0        0         0\rReports\r               0        0           0        0         0        0        0        0         0\r"), "{text}");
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
    assert!(out.contains("Backup parameters for volume  Drongo:Drongo:Xerox\nBackup medium               Rigid disk\nBackup volume group         Spare\nBackup file drawer          FSBackup\n") && out.contains("Backup epoch                (not set)\nDays in cycle               7\n"), "{out}");
    let out = session(&srv, "file\rbackup file system\r1\ry\rn\r");
    assert!(out.contains("Backup will be started immediately.") && out.contains("Backup is starting...\nBackup completed normally.\nSource volume Drongo:Drongo:Xerox\n"), "{out}");
    let incs = srv.fs.increments(v);
    assert_eq!(incs.len(), 1);
    assert!(incs[0].complete && incs[0].full && incs[0].files >= 1, "{incs:?}");
    // The next increment, in the background, takes only what changed.
    let _ = session(&srv, "file\rbackup file system\r1\ry\ry\r");
    backed_up(&srv);
    assert_eq!(srv.fs.increments(v)[1].files, 0);
    // The newest is listed first, with the files the one before holds.
    let out = session(&srv, "file\rshow backup index\r\r1\r1,2\r\r");
    assert!(out.contains("Created by incremental Backup (complete)\n") && out.contains("Last Modified On\n"), "{out}");
    assert!(out.contains("Tom!1/\n  Fence!1\n") && out.contains("Tom!1/\n  Fence!1                                         "), "{out}");
    let out = session(&srv, "file\rshow backup index\r\r1\r2\rfen*\r");
    assert!(out.contains("Tom!1/\n  Fence!1  ") && !out.contains("Desktops"), "{out}");
    let out = session(&srv, "file\rdelete obsolete backup increments\r1\r");
    assert!(out.contains("No obsolete increments on this volume."), "{out}");
    std::fs::remove_file(tom.join("Fence")).unwrap();
    let out = session(&srv, "file\rrestore container\r1\rTom\r\r\rn\rn\rn\rn\r");
    assert!(out.contains("Restoring to volume Drongo\n") && out.contains("Restore backup increments in reverse order.\nBackup increment of "), "{out}");
    assert!(out.contains("Increment completed, ready for next increment.\nBackup increment of ") && out.contains("Tom!1/Fence!1\n1 files restored.\n        Done"), "{out}");
    assert_eq!(std::fs::read(tom.join("Fence")).unwrap(), b"whitewash");
}

#[test]
fn a_backup_whose_user_is_gone_or_has_another_password_says_which() {
    use crate::volumes::{BackupParams, Medium, Target};
    let srv = server("backupuser");
    srv.fs.create("Spare:Drongo:Xerox").unwrap();
    srv.fs.add_drawer("Spare:Drongo:Xerox", "FSBackup", "", 0).unwrap();
    let refused = |user: &str| {
        let medium = Medium::Rigid { group: "Spare".into(), drawer: "FSBackup".into(), user: user.into(), password: srv.prefix.sealer.seal(b"no such password") };
        let p = BackupParams { medium, epoch: None, cycle: 0, automatic: false, start: String::new(), stop: String::new(), hours: 24, set_on: 0 };
        srv.start_file_backup(&Target::volume(VOLUME), &p, crate::server::file_backups::Kind::Backup).unwrap_err()
    };
    assert_eq!(refused("Nobody"), "Backup cancelled.  The user name is invalid.");
    assert_eq!(refused("Tom"), "Backup cancelled.  The user password is invalid.");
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
    assert!(out.contains("Copy Container is starting...\n        Done"), "{out}");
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
    let srv = server("illegal");
    let out = session(&srv, &format!("file\radd file drawer\rBad#Name\rGood:One\r{}\rDocs\rTom\r0\rn\r", "x".repeat(101)));
    assert_eq!(out.matches("        Illegal character\n").count(), 2, "{out}");
    assert!(out.contains("Maximum number of characters is 100"), "{out}");
    let v = srv.fs.volumes().unwrap()[0].name.clone();
    assert!(srv.fs.drawer(&v, "Docs").unwrap().is_some());
    assert!(srv.fs.drawer(&v, "Bad#Name").unwrap().is_none());
}

#[test]
fn a_drawer_named_with_an_asterisk_is_the_one_changed_or_deleted_not_those_its_name_would_match() {
    let srv = server("asterisk");
    let v = srv.fs.volumes().unwrap()[0].name.clone();
    // The first name the pattern "*STAR Samples" would find is "A STAR Samples".
    let others = ["A STAR Samples", "STAR Samples"];
    for name in others {
        srv.fs.add_drawer(&v, name, "Tom:Drongo:Xerox", 0).unwrap();
    }
    let before: Vec<_> = others.iter().map(|n| srv.fs.drawer(&v, n).unwrap().unwrap()).collect();
    let out = session(&srv, "file\radd file drawer\r*\r**\r*STAR Samples\rTom\r0\rn\r");
    assert_eq!(out.matches("        Illegal character\n").count(), 2, "a name of asterisks alone could not be told from every drawer: {out}");
    let d = srv.fs.drawer(&v, "*STAR Samples").unwrap().unwrap();
    std::fs::write(srv.fs.drawer_dir(&v, &d.name).join("Memo"), b"star").unwrap();
    let out = session(&srv, "file\rlist file drawers\r*STAR Samples\rn\rn\rn\r");
    assert!(out.contains("*STAR Samples\n") && out.contains("A STAR Samples\n"), "a list still takes a pattern: {out}");
    session(&srv, "file\rchange file drawer\r*star samples\r*STAR Forms\rBaker\r70\rn\ry\r");
    let d = srv.fs.drawer(&v, "*STAR Forms").unwrap().unwrap();
    assert_eq!((d.owner.as_str(), d.page_limit), ("Baker:Drongo:Xerox", 70));
    let out = session(&srv, "set remote directory\r(Drongo)*STAR Forms\rlist remote files\r\rset remote directory\r(Drongo)'*STAR Forms\rlist remote files\r\r");
    assert_eq!(out.matches("Memo").count(), 2, "{out}");
    let out = session(&srv, "file\rdelete file drawer\r*STAR Forms\ry\r");
    assert!(!out.contains("Samples") && out.contains("File drawer is not empty."), "{out}");
    assert_eq!(srv.fs.drawer(&v, "*STAR Forms").unwrap(), None);
    assert_eq!(others.iter().map(|n| srv.fs.drawer(&v, n).unwrap().unwrap()).collect::<Vec<_>>(), before);
}

#[test]
fn owners_are_individuals_and_access_list_names_are_ones_the_clearinghouse_has() {
    let srv = server("chsname");
    srv.chs.create_object(&crate::chs::Name::new("Writers", "Drongo", "Xerox")).unwrap();
    let out = session(&srv, "file\radd file drawer\rPlans\rNobody\r");
    assert!(out.contains("Owner's name:  Nobody\nNobody:Drongo:Xerox  Name not found in that domain.\nFS"), "{out}");
    let out = session(
        &srv,
        "file\radd file drawer\rPlans\rT*m\rWriters\rTom\r0\ry\r\
         T*:Drongo:Xerox\r*:*:Xerox\ry\ry\rn\rn\rn\ry\r\
         Tom:*:Xerox\r*:Drongo:*\r*:Drongo:Nowhere\r*:Nowhere:Xerox\rNobody\r*:Drongo:Xerox\ry\rn\rn\rn\rn\rn\r",
    );
    assert!(out.contains("T*m\n        Illegal character\n") && out.contains("Writers\n        Name must be an individual\n"), "{out}");
    assert!(out.contains("T*:Drongo:Xerox\n        Illegal character\n"), "{out}");
    assert!(out.contains("Tom:*:Xerox\nIllegal domain name.\n") && out.contains("*:Drongo:*\nIllegal organization name.\n"), "{out}");
    assert!(out.contains("*:Drongo:Nowhere\nThe organization name was not found.\n") && out.contains("*:Nowhere:Xerox\nThe domain name was not found.\n"), "{out}");
    assert!(out.contains("Name:  Nobody\nNobody:Drongo:Xerox  Name not found in that domain.\n"), "{out}");
    let v = srv.fs.volumes().unwrap()[0].name.clone();
    let d = srv.fs.drawer(&v, "Plans").unwrap().unwrap();
    assert_eq!(d.owner, "Tom:Drongo:Xerox");
    let members: Vec<&str> = d.access.iter().map(|(m, _)| m.as_str()).collect();
    assert_eq!(members, ["Tom:Drongo:Xerox", "*:*:Xerox", "*:Drongo:Xerox"], "{out}");
}

const VOLUME: &str = "Drongo:Drongo:Xerox";

/// A session of a user who is logged on but not enabled.
fn logged_on(srv: &Arc<Server>, user: &str, keys: &str) -> String {
    let domain = crate::chs::Scope::Domain("Xerox".into(), "Drongo".into());
    srv.chs.set_acl(&domain, crate::chs::AccessList::Administrators, &crate::chs::Name::new("Debbie M. Jansen", "Drongo", "Xerox"), true).unwrap();
    let mut t = Script::typing(keys);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.logon = super::super::Logon::On(super::super::User { name: user.into(), admin: false, key: None });
        s.run();
    }
    t.out.replace('\x07', "")
}

#[test]
fn drawer_commands_look_only_at_open_and_online_volumes() {
    let srv = server("closed");
    session(&srv, "file\roffline volume\rclose volume\r");
    let out = session(&srv, "file\rlist file drawers\roffline volume\ronline volume\r");
    assert!(out.contains("No open or online volumes.") && out.contains("No online volumes.") && out.contains("All open volumes are already online."), "{out}");
}

#[test]
fn offline_volume_lists_its_users_and_disconnects_them_only_when_told_to() {
    let srv = server("disconnect");
    srv.filing_activity.opened(1, "Tom:Drongo:Xerox".into(), VOLUME.into());
    let out = session(&srv, "file\roffline volume\rn\r");
    assert!(out.contains("\nTom:Drongo:Xerox                     Drongo ") && out.contains("Disconnect active users (Y/N):  n\n        Volume remains online.\n"), "{out}");
    assert_eq!((srv.fs.shares().len(), srv.filing_activity.connections().len()), (1, 1));
    let out = session(&srv, "file\roffline volume\ry\r");
    assert!(out.contains("y\n        Done\n"), "{out}");
    assert!(srv.fs.shares().is_empty() && srv.filing_activity.connections().is_empty());
}

#[test]
fn a_drawer_renamed_to_anothers_name_is_left_as_it_was() {
    let srv = server("rename");
    session(&srv, "file\radd file drawer\rPlans\rTom\r0\rn\radd file drawer\rNotes\rTom\r0\rn\r");
    let out = session(&srv, "file\rchange file drawer\rPlans\rNotes\r\r\rn\ry\rchange file drawer\rPlans\rSchemes\r\r\rn\ry\r");
    assert!(out.contains("        File drawer already exists\n        No changes made.\n") && out.contains("New owner's name:  Tom:Drongo:Xerox\n"), "{out}");
    assert!(srv.fs.drawer(VOLUME, "Schemes").unwrap().is_some() && srv.fs.drawer(VOLUME, "Notes").unwrap().is_some());
    let out = session(&srv, "file\rchange file drawer\rNotes\r\r\r\rn\r");
    assert!(out.contains("No changes made."), "{out}");
    let out = session(&srv, "file\rchange file drawer\rDesktops\r");
    assert!(out.contains("        File drawer not found\nFile drawer name:"), "{out}");
}

#[test]
fn an_access_list_is_changed_only_once_confirmed_and_a_deleted_users_entry_can_go() {
    let srv = server("accesscopy");
    srv.fs.add_drawer(VOLUME, "Plans", "Tom:Drongo:Xerox", 0).unwrap();
    srv.fs.set_access(VOLUME, "Plans", "Gone:Drongo:Xerox", crate::volumes::rights::READ).unwrap();
    let keys = |confirm: &str| format!("file\rchange file drawer\rPlans\r\r\r\ry\rGone\rn\r\r\r\r\rn\r{confirm}\r");
    let out = session(&srv, &keys("n"));
    assert!(out.contains("    Permission to read? (Y/N):  Y") && out.contains("Permission to write? (Y/N):  N\n") && out.contains("        Deleting name from access list\n") && out.contains("No changes made."), "{out}");
    assert_eq!(srv.fs.drawer(VOLUME, "Plans").unwrap().unwrap().access.len(), 2);
    session(&srv, &keys("y"));
    assert_eq!(srv.fs.drawer(VOLUME, "Plans").unwrap().unwrap().access, [("Tom:Drongo:Xerox".to_string(), crate::volumes::rights::ALL)]);
}

#[test]
fn a_logged_on_user_changes_only_the_access_list_of_a_drawer_that_lets_them() {
    let srv = server("loggedon");
    srv.fs.add_drawer(VOLUME, "Plans", "Tom:Drongo:Xerox", 0).unwrap();
    let out = logged_on(&srv, "Baker:Drongo:Xerox", "file\rchange file drawer\rPlans\r");
    assert!(out.contains("Insufficient access."), "{out}");
    let out = logged_on(&srv, "Tom:Drongo:Xerox", "file\rchange file drawer\rPlans\ry\rBaker\ry\rn\rn\rn\rn\rn\ry\r");
    assert!(!out.contains("New file drawer name") && out.contains("Done"), "{out}");
    assert!(srv.fs.drawer(VOLUME, "Plans").unwrap().unwrap().access.contains(&("Baker:Drongo:Xerox".to_string(), crate::volumes::rights::READ)));
    // Baker may read, not remove: the old versions are not theirs to delete.
    let out = logged_on(&srv, "Baker:Drongo:Xerox", "file\rdelete old versions\rPlans\r\r1\rn\rn\r");
    assert!(out.contains("Insufficient access."), "{out}");
    // Nor may they put a report there.
    let out = logged_on(&srv, "Baker:Drongo:Xerox", "file\rreport disk usage\r\r\r(Drongo)Plans\r");
    assert!(out.contains("Problem with report location:  Insufficient access."), "{out}");
}

#[test]
fn the_file_service_says_who_uses_it_as_it_stops_and_that_it_is_started_again() {
    let srv = server("stops");
    srv.filing_activity.opened(7, "Tom Sawyer:Drongo:Xerox".into(), VOLUME.into());
    let list = session(&srv, "stop service\r\x7f");
    let i = list.lines().find(|l| l.ends_with("File Service")).and_then(|l| l.split_whitespace().next()).unwrap().to_string();
    let out = session(&srv, &format!("stop service\r{i}\r\r"));
    assert!(out.contains("Stopping File Service.\nUser Name ") && out.contains("\nTom Sawyer:Drongo:Xerox ") && out.contains("\nFile Service is stopped.\n\n"), "{out}");
    let out = session(&srv, "start service\r1\r");
    assert!(out.contains("Starting File Service.\n        File Service is started.\n\n"), "{out}");
    let out = session(&srv, &format!("stop service\r{i}\r\r"));
    assert!(out.contains("Stopping File Service.\n        No active users.\nFile Service is stopped.\n"), "{out}");
}

#[test]
fn a_desktop_pattern_asks_for_each_desktop_and_a_user_may_delete_only_their_own() {
    let srv = server("patterns");
    let dir = srv.fs.drawer_dir(VOLUME, crate::volumes::DESKTOPS);
    let add = |n: &str| std::fs::create_dir_all(dir.join(crate::xns::filing::tree::host_name(n.as_bytes()))).unwrap();
    for n in ["Tom Drongo Xerox", "Baker Drongo Xerox"] {
        add(n);
    }
    let out = logged_on(&srv, "Tom Drongo Xerox:Drongo:Xerox", "file\rdelete desktop\r*\ry\ry\r");
    assert!(out.contains("Delete Baker Drongo Xerox? (Y/N):  y\n        Insufficient access.\n        Desktop not deleted\nDelete Tom Drongo Xerox? (Y/N):  y\n        Done"), "{out}");
    assert_eq!(srv.fs.desktops(VOLUME).iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Baker Drongo Xerox"]);
}

#[test]
fn a_renamed_volumes_old_clearinghouse_entry_goes_and_another_objects_name_is_no_volume() {
    let srv = server("registration");
    let name = |n: &str| crate::chs::Name::new(n, "Drongo", "Xerox");
    session(&srv, "file\rcreate volume\rSpare\ronline volume\roffline volume\r2\r");
    assert!(srv.chs.retrieve_item(&name("Spare"), crate::chs::property::FILE_SERVICE).is_ok());
    session(&srv, "file\rchange volume\rTom\ry\r");
    assert!(srv.chs.distinguished(&name("Spare")).is_none());
    let out = session(&srv, "file\ronline volume\r");
    assert!(out.contains("The specified volume name is not a file service.  Please change the volume name."), "{out}");
    assert!(srv.chs.retrieve_item(&name("Tom"), crate::chs::property::FILE_SERVICE).is_err());
    let out = session(&srv, "file\rchange volume\rtom\r");
    assert!(out.contains("No changes made."), "{out}");
    let out = session(&srv, "file\rcreate volume\rBad*Name\rDrongo\r");
    assert!(out.contains("Illegal character.") && out.contains("The specified volume already exists."), "{out}");
}

/// Workstations list every entry that is a file service, and would show the
/// server as one more, with no drawers.
#[test]
fn a_server_whose_volumes_have_other_names_is_no_file_service_itself() {
    let srv = server("own-entry");
    let files = |n: &str| srv.chs.retrieve_item(&crate::chs::Name::new(n, "Drongo", "Xerox"), crate::chs::property::FILE_SERVICE).is_ok();
    assert!(files("Drongo"));
    session(&srv, "file\rcreate volume\rSpare\ronline volume\r");
    assert!(files("Spare") && files("Drongo"));
    session(&srv, "file\roffline volume\r1\rchange volume\rFiles\ry\ronline volume\r");
    assert!(files("Files") && !files("Drongo"), "{:?}", srv.fs.volumes().unwrap().iter().map(|v| v.name.clone()).collect::<Vec<_>>());
}
