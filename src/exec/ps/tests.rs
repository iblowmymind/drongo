use super::super::term::Script;
use super::super::Session;
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-ps-{tag}-{}", std::process::id()));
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
    // A default typed over is rubbed out first.
    t.out.replace('\x07', "").replace("Y\x08 \x08", "").replace("N\x08 \x08", "")
}

#[test]
fn queuing_stopped_with_a_reason_is_shown_and_started_again_after_confirming() {
    let srv = server("queuing");
    let out = session(&srv, "print\rstop queuing\rAdd toner\rshow status\r");
    assert!(out.contains("  Please enter reason:  Add toner\n  Stopping Queuing...\n  Done."), "{out}");
    assert!(out.contains("  Print Service \"Drongo\" started\n  Queuing stopped by: System Administrator  Reason: Add toner\n  Printing started\n"), "{out}");
    let out = session(&srv, "print\rstart queuing\r\rshow status\r");
    assert!(out.contains("  Queuing stopped by: System Administrator  Reason: Add toner\nPlease confirm Start Queuing (Y/N):  Y\n  Queuing Started."), "{out}");
    assert!(out.contains("  Queuing started by: System Administrator\n"), "{out}");
}

/// Services 11.0 `PSExecInitAImpl` entries 16, 20, 30, 32, 33 and 38: a
/// command that starts or stops something is there only when it can.
#[test]
fn start_and_stop_are_offered_only_when_there_is_something_to_start_or_stop() {
    let srv = server("offered");
    let offered = |keys: &str| {
        let keys = format!("print\r{keys}");
        let mut t = Script::typing(&keys);
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
        s.context = Some(super::Context::Service(super::Service::Print));
        let now: Vec<&str> = s.available().iter().map(|c| c.words).collect();
        ["Start Printing", "Stop Printing", "Start Queuing", "Stop Queuing", "Wakeup Printer", "Shutdown Printer"].map(|c| now.contains(&c))
    };
    assert_eq!(offered(""), [false, true, false, true, false, true]);
    assert_eq!(offered("stop\rTest\rshutdown printer\r\r"), [true, false, true, false, true, false]);
    assert_eq!(offered("start queuing\r\r"), [true, false, false, true, true, false]);
}

#[test]
fn documents_are_listed_in_columns_and_canceled_by_choice_and_all_together() {
    let srv = server("cancel");
    // Printing stopped, so the documents stay in the queue.
    session(&srv, "print\rstop printing\rTest\r");
    let p = srv.name();
    for name in ["Monthly Status Report", "A name of more than twenty-seven characters", "Memo"] {
        srv.spool.submit(&p, b"Interpress/Xerox/3.0 ", name, "Tom", 1).unwrap();
    }
    let out = session(&srv, "print\rlist documents\r\r");
    assert!(out.contains("Sent By                Document Status         Document Name               Pages\n\nTom                    Queued                  Monthly Status Report\nTom                    Queued                  A name of more than twenty-\n"), "{out}");
    assert!(out.contains("\n3 document(s) listed.\n"), "{out}");
    let out = session(&srv, "print\rcancel document\r1\r\rcancel all documents\r\rcancel document\rlist documents\r3\r");
    assert!(out.contains("Select documents to be canceled\n        1    Monthly Status Report (Queued) sent by Tom\n"), "{out}");
    assert!(out.contains("        4    All of the above\n"), "{out}");
    assert!(out.contains("        Documents to be canceled:\n             Monthly Status Report (Queued) sent by Tom\nPlease confirm (Y/N):  Y\nMonthly Status Report (Canceled in queue)\n1 document(s) canceled."), "{out}");
    assert!(out.contains("Please confirm cancellation of all documents (Y/N):  Y\n") && out.contains("Memo (Canceled in queue)\n2 document(s) canceled."), "{out}");
    assert!(out.contains("There are no documents to cancel.\n") && out.contains("\n3 document(s) listed.\n"), "{out}");
}

#[test]
fn an_installed_font_is_listed_with_dots_and_deleted_only_when_asked() {
    let srv = server("fonts");
    let dir = srv.spool.folder_dir(&srv.name(), crate::print::spooler::Folder::Fonts);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Xerox.XC1-1-1.Classic.ip"), [0u8; 1000]).unwrap();
    let out = session(&srv, "print\rlist fonts\rdelete font\r\rdelete font\ry\r");
    assert!(out.contains("  Xerox.XC1-1-1.Classic (2 disk pages, created ") && out.contains(")\n1 files, 2 disk pages listed."), "{out}");
    assert!(out.contains("Delete Xerox.XC1-1-1.Classic? (Y/N):  N\n0 files, 0 disk pages deleted."), "{out}");
    assert!(out.contains("Delete Xerox.XC1-1-1.Classic? (Y/N):  y\n        Deleting Xerox.XC1-1-1.Classic ...Done.\n1 files, 2 disk pages deleted."), "{out}");
}

/// Services 11.0 `PSExecEImpl` entries 13 and 14: a file older than the one
/// on the printer is skipped, a newer one installed.
#[test]
fn fonts_and_test_patterns_of_a_directory_are_installed_unless_older() {
    let srv = server("installboth");
    let host = std::env::temp_dir().join(format!("drongo-ps-both-{}", std::process::id()));
    std::fs::create_dir_all(&host).unwrap();
    let write = |day: u64| {
        let f = std::fs::File::create(host.join("Grid.ip")).unwrap();
        std::io::Write::write_all(&mut &f, b"Interpress/Xerox/3.0 ").unwrap();
        f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(day * 86_400)).unwrap();
    };
    std::fs::write(host.join("Notes.txt"), b"plain text").unwrap();
    let install = |confirm: &str| session(&srv, &format!("print\rinstall fonts and test patterns\r1\r{}\r\r{confirm}", host.display()));
    write(6000);
    let out = install("n\r");
    assert!(out.contains("Grid.ip ... installed (new file).\n1 files, 1 disk pages installed."), "{out}");
    write(5000);
    assert!(install("n\r").contains("Grid.ip ... skipped (older file).\n0 files, 0 disk pages installed."));
    let out = install("\r\r");
    assert!(out.contains("Grid.ip ... file of ") && out.contains("found on server disk.\nInstall Grid.ip of ") && out.contains("(Y/N):  N\n0 files"), "{out}");
    write(7000);
    assert!(install("n\r").contains("Grid.ip ... installed (newer file).\n1 files"));
    let _ = std::fs::remove_dir_all(&host);
}

#[test]
fn the_default_substitution_font_changes_only_while_printing_is_stopped() {
    let srv = server("substitution");
    let out = session(&srv, "print\rset default substitution font\rstop printing\rTest\rset default substitution font\r2\r");
    assert!(out.contains("Please Stop Printing to Set Default Substitution Font and Start Printing when done.\n"), "{out}");
    assert!(out.contains("Default substitution font = Classic\n"), "{out}");
}

#[test]
fn the_print_service_commands_of_the_booklet_set_the_banner_power_and_statistics() {
    let srv = server("booklet");
    let out = session(&srv, "print\rlist test patterns\rset banner\r3\rshutdown printer\r\rshow status\rwakeup printer\rstart diagnostic\rreset statistics\r\rstop\rfor fonts\rstart\r\r");
    assert!(out.contains("Alignment Grid") && out.contains("Font Sample"), "{out}");
    assert!(out.contains("    Banner = Suppressed\n"), "{out}");
    assert!(out.contains("  Printer Idle; Status: Low power mode\n  Operational parameters: \n      Paper size = "), "{out}");
    assert!(out.contains("      Banner = Suppressed\n  Documents printed: 0;  Total since reset: 0\n"), "{out}");
    assert!(out.contains("The printer is warming up."), "{out}");
    assert!(out.contains("Interface test passed."), "{out}");
    assert!(out.contains("Please confirm (Y/N):  Y\n  Done."), "{out}");
    assert!(out.contains("  Queuing Started.\n  Starting Printing...\n  Done."), "{out}");
}

/// A server on network 1 with processor `processor`, joining the NetHub
/// at `hub` or hosting its own.
fn server_on(tag: &str, processor: &str, hub: Option<&str>) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-ps-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    match hub {
        Some(a) => {
            p.set("Network", "Attachment", "Join NetHub").unwrap();
            p.set("Network", "NetHub Address", a).unwrap();
        }
        None => p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap(),
    }
    p.set("Server", "Network Number", "1").unwrap();
    p.set("Server", "Processor Number", processor).unwrap();
    Server::start(p).unwrap()
}

#[test]
fn target_addresses_are_taken_in_decimal_octal_and_hexadecimal() {
    use super::parse_address;
    assert_eq!(parse_address("1-345.64-128-241."), Some((1345, [0, 0, 0x03, 0xD2, 0x84, 0xF1])));
    assert_eq!(parse_address("0-065.2-852-132-894.0"), None, "a socket is not part of it");
    assert_eq!(parse_address("25018B.1."), None, "8 is not octal");
    assert_eq!(parse_address("2501B.3645023B."), Some((0o2501, [0, 0, 0, 0x0F, 0x4A, 0x13])));
    assert_eq!(parse_address("541H.30284F1H."), Some((0x541, [0, 0, 0x03, 0x02, 0x84, 0xF1])));
    assert_eq!(parse_address("541H.AA00002BH."), None, "a hexadecimal number starts with a numeral");
    assert_eq!(parse_address("1.0AA00002BH"), Some((1, [0, 0, 0xAA, 0, 0, 0x2B])));
    assert_eq!(parse_address("Target9700:Home Office:ABC Company"), None);
    assert_eq!(parse_address("1.281474976710656."), None, "a host is 48 bits");
}

#[test]
fn a_formatting_print_service_forwards_documents_to_its_target_print_service() {
    let target = server_on("fps-target", "00-00-AA-00-00-2B", None);
    let hub = target.attachment().strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap().to_string();
    let fps = server_on("fps", "00-00-AA-00-00-2A", Some(&hub));
    // The target prints nothing, so the forwarded document stays queued there.
    session(&target, "print\rstop printing\rTest\rset parameters\r1\r7\r3\r");
    let out = session(&fps, "print\rset target print service\r1.0AA00002BH\rshow status\r");
    assert!(out.contains("Enter Clearinghouse name or network address:  1.0AA00002BH\nDone."), "{out}");
    assert!(out.contains("  Printing option: Formatting Print Service\n  Target Print Service: 0-001.2-852-126-763.0\n      Paper size = A4\n      Two-sided copy = available\n      Stapling = unavailable\n  Forwarding activity: "), "{out}");
    let id = fps.spool.submit(&fps.name(), b"Interpress/Xerox/3.0 ", "Quarterly Plan", "Ada", 2).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while fps.spool.document(id).unwrap().unwrap().status != crate::print::spooler::Status::Completed {
        assert!(std::time::Instant::now() < deadline, "not forwarded: {:?}", fps.spool.document(id));
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(fps.spool.document(id).unwrap().unwrap().message, "Forwarded.");
    let there = target.spool.documents(&target.name(), false).unwrap();
    assert_eq!(there.len(), 1, "{there:?}");
    assert_eq!((there[0].name.as_str(), there[0].sender.as_str(), there[0].copies), ("Quarterly Plan", "Ada", Some(2)));
    let out = session(&fps, "print\rquery target print service\r");
    assert!(out.contains("Network address: 0-001.2-852-126-763.0\nSpooler: available\nFormatter: disabled\nPrinter: disabled\nPaper size = A4\n"), "{out}");
}

#[test]
fn a_target_print_service_that_does_not_answer_leaves_the_document_queued_with_the_reason() {
    let fps = server_on("fps-alone", "00-00-AA-00-00-3A", None);
    let out = session(&fps, "print\rset target print service\r1.0AA00003BH.\r");
    assert!(out.contains("Warning: Target Print Service unavailable."), "{out}");
    assert!(out.ends_with("Done.\nPS> ") || out.contains("Done."), "{out}");
    let id = fps.spool.submit(&fps.name(), b"Interpress/Xerox/3.0 ", "Memo", "Ada", 1).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while fps.spool.document(id).unwrap().unwrap().message.is_empty() {
        assert!(std::time::Instant::now() < deadline, "never tried");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let d = fps.spool.document(id).unwrap().unwrap();
    assert_eq!((d.status, d.message.as_str()), (crate::print::spooler::Status::Pending, "Target Print Service not responding."));
    let out = session(&fps, "print\rlist documents\r\rshow status\r");
    assert!(out.contains("Ada                    Being forwarded         Memo\n"), "{out}");
    assert!(out.contains("Status = Target Print Service not responding."), "{out}");
}

#[test]
fn a_print_service_run_with_no_printer_is_named_first_and_its_printer_made_under_that_name() {
    let d = std::env::temp_dir().join(format!("drongo-ps-unnamed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    p.set("Server", "Network Number", "1").unwrap();
    p.set("Server", "Server Name", "Drongo:Drongo:Xerox").unwrap();
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(p).unwrap();
    assert!(srv.spool.printers().unwrap().is_empty(), "a new server has no printer");
    assert_eq!(srv.contexts(), [crate::catalog::Service::Manager], "and runs no other service");
    let out = session(&srv, "run service\r4\r\rLaser\rSecond floor\ry\r");
    assert!(out.contains("PS: Normal startup? (Y/N):  Y\nRunning Print Service.\n        Service name and description unknown.\n"), "{out}");
    assert!(out.contains("Validating Clearinghouse entry for: Laser:Drongo:Xerox\n        Done\nPrint Service run.\n\n>"), "{out}");
    assert_eq!(srv.spool.printers().unwrap().iter().map(|p| p.name.clone()).collect::<Vec<_>>(), ["Laser:Drongo:Xerox"]);
}

/// Print Test Pattern takes from 1 to 100 copies, as SDS 14
/// `PSExecTestPatternImpl.PrintTestPattern` asks for them (`GetReal`
/// from 1 to 100, default 1).
#[test]
fn a_test_pattern_prints_up_to_a_hundred_copies() {
    let srv = server("tpcopies");
    session(&srv, "print\rstop printing\rTest\r");
    let out = session(&srv, "print\rprint test pattern\r1\r101\r100\r");
    assert!(out.contains("Number out of range"), "{out}");
    assert!(out.contains("  Test Pattern queued for printing."), "{out}");
    let docs = srv.spool.documents(&srv.name(), true).unwrap();
    assert!(docs.iter().any(|d| d.sender == "Test Pattern" && d.copies == Some(100)), "{docs:?}");
}

fn description(srv: &Server, name: &str) -> Option<String> {
    crate::xns::service_description(&srv.chs, &crate::chs::Name::parse(name, &crate::chs::Name::default()), crate::chs::property::PRINT_SERVICE)
}

/// The description typed when a Print Service is first run stays in its
/// Clearinghouse entry; a start puts nothing in its place.
#[test]
fn a_print_service_keeps_its_description_when_restarted_and_renamed() {
    let srv = server("described");
    srv.spool.delete_printer(&srv.name()).unwrap();
    let out = session(&srv, "print\rstop service\r4\ry\rstart service\r1\rLaser\rSecond floor\ry\r");
    assert_eq!(description(&srv, "Laser:Drongo:Xerox").as_deref(), Some("Second floor"), "{out}");
    srv.refresh_services();
    assert_eq!(description(&srv, "Laser:Drongo:Xerox").as_deref(), Some("Second floor"), "after a restart");
    let out = session(&srv, "print\rstop service\r4\ry\rrename print service\rDover\ry\r");
    assert!(out.contains("Done."), "{out}");
    assert_eq!(description(&srv, "Dover:Drongo:Xerox").as_deref(), Some("Second floor"), "{out}");
    assert_eq!(description(&srv, "Laser:Drongo:Xerox"), None);
}

/// SDS 14 `PSExecAImpl.RenameService` refuses the name it has already,
/// and not because another service has it.
#[test]
fn renaming_a_print_service_to_its_own_name_says_it_is_the_same() {
    let srv = server("samename");
    let out = session(&srv, "print\rstop service\r4\ry\rrename print service\rDRONGO\r");
    assert!(out.contains("The new service name is the same as the current name."), "{out}");
    assert!(!out.contains("already exists"), "{out}");
}

#[test]
fn interpress_parameters_are_asked_in_order_and_shown_in_the_service_profile() {
    let srv = server("parameters");
    // Classic; A4 (the seventh paper); printed per copy,
    // terse, on the document's paper; error page suppressed; Local Only.
    let out = session(&srv, "print\rchange interpress parameters\r2\r7\r1\r2\r1\r1\r2\r1\rchange service profile\rn\rshow service profile\r");
    assert!(out.contains("Interpress parameters changed."), "{out}");
    assert!(out.contains("The service will not start after running."), "{out}");
    assert!(out.contains("Substitution Font = Classic\nSubstitution Medium = A4\n"), "{out}");
    assert!(out.contains("Break Page = Printed, Per Copy, Terse\nError Page = Suppressed\nPrinter Data Directory = Local Only\n"), "{out}");
}

#[test]
fn a_remote_directory_with_a_wrong_password_is_refused_and_the_other_parameters_are_changed() {
    let srv = server("parameters-password");
    let user = crate::chs::Name::new("Tom", "Drongo", "Xerox");
    srv.chs.create_object(&user).unwrap();
    srv.chs.set_password(&user, "Fence").unwrap();
    // Classic; A4; no break page and no error page; Remote Alternate.
    let set = |who: &str| session(&srv, &format!("print\rchange interpress parameters\r2\r7\r2\r2\r2\r(Files)Fonts\r{who}\rshow service profile\r"));
    let before = srv.spool.printers().unwrap().remove(0);
    for (who, why) in [
        ("Tom\rwrong", "the password is invalid."),
        ("Tom\r", "the password field is empty."),
        ("Nobody\rwrong", "the user is not registered in the Clearinghouse."),
    ] {
        let out = set(who);
        assert!(out.contains(&format!("Unable to create credentials because {why}")), "{out}");
        assert!(out.contains("Interpress parameters changed."), "{out}");
        assert!(out.contains("Substitution Medium = A4\n") && out.contains("Printer Data Directory = Local Only\n"), "{out}");
        assert_eq!(srv.spool.remote_directory(&before.name).unwrap(), None);
    }
}

#[test]
fn data_files_are_added_to_a_folder_from_the_host_listed_and_deleted() {
    let srv = server("datafiles");
    let host = std::env::temp_dir().join(format!("drongo-ps-forms-{}", std::process::id()));
    std::fs::create_dir_all(&host).unwrap();
    std::fs::write(host.join("Invoice.ip"), b"Interpress/Xerox/3.0 ").unwrap();
    std::fs::write(host.join("Notes.txt"), b"plain text").unwrap();
    // FRM (Forms) is the third folder.
    let out = session(&srv, &format!("print\radd data files\r3\r1\r{}\r\rlist data files\r3\r\rdelete data files\r3\rinv*\r1\ry\rlist data files\r3\r\r", host.display()));
    let _ = std::fs::remove_dir_all(&host);
    assert!(out.contains("Adding Invoice.ip ... done\nAdding Notes.txt ... failed.  \"Notes.txt\" is not an Interpress master."), "{out}");
    assert!(out.contains("Listing of the FRM (Forms) directory.\nInvoice (1 disk pages, created "), "{out}");
    assert!(out.contains("Deleting Invoice ... done\n") && out.contains("No file found."), "{out}");
}

#[test]
fn jobs_are_listed_reordered_canceled_and_deleted_as_sds_14_words_it() {
    let srv = server("jobs");
    session(&srv, "print\rstop printing\rTest\r");
    for name in ["First", "Second"] {
        srv.spool.submit(&srv.name(), b"Interpress/Xerox/3.0 ", name, "Tom", 1).unwrap();
    }
    let out = session(&srv, "print\rchange job priority\r2\r5\rlist jobs\r4\r2\rcancel all jobs\ry\rdelete job\r1\ry\rdelete all jobs\ry\rdelete job\r");
    assert!(out.contains("The job priority for Second has been changed to SAHigh."), "{out}");
    assert!(out.contains("Second\t(Sender: Tom\tStatus: Queued\tPriority: SAHigh)\nFirst\t(Sender: Tom\tStatus: Queued\tPriority: Normal)\n\n2 job(s) listed."), "{out}");
    assert!(out.contains("First is being canceled.\nSecond is being canceled."), "{out}");
    assert!(out.contains("First is being deleted.") && out.contains("Second is being deleted.") && out.contains("There are no jobs to delete."), "{out}");
}

/// A Printing call names no printer, so each printer has an address of its
/// own: that alone says which one a document is for.
#[test]
fn each_printer_is_in_the_clearinghouse_and_takes_the_documents_sent_to_its_entry() {
    use crate::xns::client::printing;
    let srv = server_on("several", "00-00-AA-00-00-4B", None);
    let hub = srv.attachment().strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap().to_string();
    let other = server_on("several-from", "00-00-AA-00-00-4A", Some(&hub));
    // One before the server's own printer by name, one after.
    let names = [srv.name(), "Aspen:Drongo:Xerox".to_string(), "Willow:Drongo:Xerox".to_string()];
    for n in &names[1..] {
        srv.add_printer(n, "").unwrap();
    }
    for n in &names {
        srv.spool.set_printing(n, &crate::print::spooler::Switch::Stopped { by: "Test".into(), reason: "Test".into() }).unwrap();
    }
    let id = other.spool.submit(&other.name(), b"Interpress/Xerox/3.0 ", "Memo", "Ada", 1).unwrap();
    let memo = other.spool.document(id).unwrap().unwrap();
    let mut addresses = Vec::new();
    for (i, n) in names.iter().enumerate() {
        let name = crate::chs::Name::parse(n, &crate::chs::Name::default());
        let (_, item) = srv.chs.retrieve_item(&name, crate::chs::property::ADDRESS_LIST).unwrap();
        let at = crate::xns::idp::Addr { socket: crate::xns::COURIER_SOCKET, ..crate::xns::client::clearinghouse::read_addresses(&item)[0] };
        printing::properties(&other.client, at).unwrap();
        printing::print(&other.client, at, &mut b"Interpress/Xerox/3.0 ".to_vec().into(), &memo).unwrap();
        let queued: Vec<usize> = names.iter().map(|n| srv.spool.documents(n, false).unwrap().len()).collect();
        assert_eq!(queued, (0..names.len()).map(|k| usize::from(k <= i)).collect::<Vec<_>>(), "after printing on {n}");
        addresses.push(at.host);
    }
    assert_eq!(addresses[0], srv.processor(), "the oldest printer is at the server's own address");
    // Another printer coming or going moves nobody.
    srv.delete_printer("Aspen:Drongo:Xerox").unwrap();
    let willow = crate::chs::Name::parse("Willow:Drongo:Xerox", &crate::chs::Name::default());
    assert_eq!(srv.service_address(&willow, crate::chs::property::PRINT_SERVICE).host, addresses[2]);
}
