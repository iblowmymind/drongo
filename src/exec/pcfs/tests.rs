use super::super::term::Script;
use super::super::Session;
use crate::catalog::Service;
use crate::pcfs::Rights;
use crate::prefix::Prefix;
use crate::server::{Run, Server};
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-pcfs-exec-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(p).unwrap();
    srv.fs.add_drawer(&srv.fs.online()[0], "Accounts", "", 0).unwrap();
    srv
}

fn run(srv: &Arc<Server>, typed: &str) -> String {
    let mut t = Script::typing(&format!("pc file service\r{typed}"));
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    t.out.replace('\x07', "")
}

const ADDED: &str = "add net share\rAccounts\r1\rsecret\r5\ry\rn\r";

#[test]
fn a_net_share_is_added_changed_listed_and_removed() {
    let srv = server("shares");
    let out = run(&srv, &format!("{ADDED}list net shares\r\r"));
    assert!(out.contains("        Please enter the directory pathname in Xerox form.\nDirectory pathname:  Accounts\n        What should be used for the network name\n        1    The directory pathname\n        2    A shortname\n"), "{out}");
    assert!(out.contains("Subtree password (enter return for no password):  ******\n        Select subtree permissions\n        1    Read\n        2    Write\n        3    Read, Write\n        4    Write, Create\n        5    Read, Write, Create\n"), "{out}");
    assert!(out.contains("Done.  ACCOUNTS has been added.\nAdd another net share (Y/N):  "), "{out}");
    assert!(out.contains("Network Name:  *\nACCOUNTS\n     Volume name:             "), "{out}");
    assert!(out.contains("\n     Directory pathname:      Accounts!1\n     Access:                  Read, Write, Create\n     Current users:           None\n\n"), "{out}");
    let out = run(&srv, "change net share\raccounts\r\r1\ry\rchange net share\rnone\r");
    assert!(out.contains("Network name not in net share list\n"), "{out}");
    let s = srv.pcfs.shares.named("ACCOUNTS").unwrap();
    assert_eq!((s.password.as_str(), s.rights), ("secret", Rights::Read), "RETURN keeps the password");
    let out = run(&srv, "remove net share\rnone\r\raccounts\r\rlist net shares\r\r");
    assert!(out.contains("Network name not in net share list\nNetwork Name:  ") && out.contains("Done.\n") && out.contains("The net share list is empty.\n"), "{out}");
}

#[test]
fn a_directory_pcs_cannot_name_needs_a_shortname() {
    let srv = server("shortname");
    let out = run(&srv, "add directory\rAccounts/Accounts Receivable\radd net share\rAccounts/Accounts Receivable\rno good name\racctrec\r\r\ry\rn\r");
    assert!(out.contains("Directory pathname:  Accounts/Accounts Receivable\nDone.\n"), "{out}");
    assert!(out.contains("This directory pathname cannot be used for the network name.  Please specify a shortname.\nShortname:  no good name\nInvalid network name\nShortname:  acctrec\n"), "{out}");
    assert!(out.contains("Done.  ACCTREC has been added."), "{out}");
}

#[test]
fn a_directory_is_listed_and_deleted_only_when_confirmed() {
    let srv = server("directories");
    let dir = srv.fs.drawer_dir(&srv.fs.online()[0], "Accounts");
    std::fs::write(dir.join("Report"), b"figures").unwrap();
    let out = run(&srv, &format!("{ADDED}list directory\rAccounts\r\rlist directory\rNone\rdelete directory\rAccounts\rn\rdelete directory\rAccounts\r\r\r"));
    assert!(out.contains("Name                     Version   Size in bytes   Created\nReport                       1              7      "), "{out}");
    assert!(out.contains("Total number of files in directory: 1\n"), "{out}");
    assert!(out.contains("The directory does not exist.\n"), "{out}");
    assert!(out.contains("The directory is not empty. Delete it anyway? (Y/N):  ") && out.contains("\nDirectory not deleted.\n"), "{out}");
    assert!(out.contains("The directory or one of its descendants is currently being offered to the network.\nDelete the directory anyway? (Y/N):  Y\nDone.\n"), "{out}");
    assert!(srv.fs.drawer(&srv.fs.online()[0], "Accounts").unwrap().is_none());
}

#[test]
fn the_names_pcs_see_are_shown_both_ways() {
    let srv = server("names");
    let dir = srv.fs.drawer_dir(&srv.fs.online()[0], "Accounts");
    std::fs::create_dir(dir.join("Accounts Receivable")).unwrap();
    std::fs::write(dir.join("Accounts Receivable").join("Quarterly Report"), b"figures").unwrap();
    let out = run(&srv, &format!("{ADDED}show name translation\r1\rREPORT.TXT\r\rshow name translation\r2\raccounts\rAccounts Receivable/Quarterly Report\r"));
    assert!(out.contains("The translated name is REPORT.TXT\n"), "{out}");
    let path = out.rsplit("The translated name is ").next().unwrap().lines().next().unwrap().to_string();
    assert!(path.starts_with("ACCOUNTS.") && path.contains("\\QUARTERL."), "{path}");
    let out = run(&srv, &format!("show name translation\r3\raccounts\r{path}\rshow name translation\r3\raccounts\rNONE\r"));
    assert!(out.contains("The pathnames matching this translated pathname are:\nAccounts Receivable!1/Quarterly Report!1\n"), "{out}");
    assert!(out.contains("No pathnames match this translated pathname.\n"), "{out}");
}

#[test]
fn starting_asks_for_what_the_service_lacks() {
    let srv = server("start");
    srv.stop_service(Service::PcFile).unwrap();
    let mut t = Script::typing("start service\r1\rPCS*\rPCS\r\r");
    Session::new(srv.clone(), &mut t, "test".into(), true).run();
    let out = t.out.replace('\x07', "");
    assert!(out.contains("PC File Service starting...\nService name not found or invalid.\nEnter service name:  PCS*\nInvalid character(s) in string\nEnter service name:  PCS\nRemote session limit not found or invalid.\nEnter remote session limit (1 .. 20):  15\nAdding Net Shares...\n"), "{out}");
    assert_eq!(srv.state(Service::PcFile), Some(Run::Started));
    assert_eq!(srv.pcfs.running().unwrap().name, "PCS");
}

#[test]
fn a_start_given_up_leaves_the_service_stopped() {
    let srv = server("given-up");
    srv.stop_service(Service::PcFile).unwrap();
    let mut t = Script::typing("start service\r1\r\x03");
    Session::new(srv.clone(), &mut t, "test".into(), true).run();
    assert!(t.out.contains("PC File Service not started\n"), "{}", t.out);
    assert_eq!(srv.state(Service::PcFile), Some(Run::Stopped));
}

#[test]
fn nothing_open_and_nobody_there_is_said_so() {
    let srv = server("idle");
    let out = run(&srv, "list open files\rshow activity\rclose file\rAccounts/None\rshow statistics\r1\rreset statistics\r1\r\r");
    assert!(out.contains("No files are open.\n") && out.contains("        No active users.\n") && out.contains("The file does not exist.\n"), "{out}");
    assert!(out.contains("PC File Service statistics for all volumes since reset ") && out.contains("\n         0 Average session duration (seconds)\n\n         0 Start Connection operations\n         0 Open operations\n"), "{out}");
    assert!(out.contains("Confirm (Y/N):  Y\n        Done\n"), "{out}");
}

#[test]
fn the_file_services_backup_commands_are_offered_here_too() {
    let srv = server("backup");
    let out = run(&srv, "show backup parameters\rcopy container\r\x03add file drawer\r");
    assert!(out.contains("Backup parameters") && out.contains("Enter full container name") && !out.contains("Add File Drawer"), "{out}");
}

#[test]
fn a_renamed_volume_keeps_its_net_shares_and_a_deleted_one_loses_them() {
    let srv = server("volumes");
    run(&srv, ADDED);
    let volume = srv.fs.online()[0].clone();
    srv.volume_offline(&volume, crate::volumes::State::Closed).unwrap();
    assert!(srv.rename_volume(&volume, "Finance:Drongo:Xerox").unwrap());
    assert_eq!(srv.pcfs.shares.list().unwrap()[0].volume, "Finance:Drongo:Xerox");
    srv.delete_volume("Finance:Drongo:Xerox").unwrap();
    assert!(srv.pcfs.shares.list().unwrap().is_empty());
}
