use super::term::Script;
use super::*;
use crate::prefix::Prefix;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-exec-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

/// Type `keys` at a fresh Executive (remote when `remote`) and return the screen.
fn session(srv: &Arc<Server>, keys: &str, remote: bool) -> String {
    let mut t = Script::typing(keys);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), remote);
        s.run();
    }
    screen(&t.out)
}

/// What the terminal shows: each BACKSPACE takes back a character.
fn screen(out: &str) -> String {
    let mut s = String::new();
    for c in out.chars() {
        if c == '\x08' {
            s.pop();
        } else {
            s.push(c);
        }
    }
    s
}

#[test]
fn a_command_is_typed_as_far_as_each_word_is_unique() {
    let srv = server("prefix");
    let out = session(&srv, "li ser\r", false);
    assert!(out.starts_with(">List ser\nDrongo Network Services. Version"), "{out}");
    assert!(out.contains("Server Name: Drongo:Drongo:Xerox"));
}

/// Type `keys` and return what was written, before any BACKSPACE.
fn raw(srv: &Arc<Server>, keys: &str) -> String {
    let mut t = Script::typing(keys);
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), false);
        s.run();
    }
    t.out
}

/// The flashing question mark: shown and taken back four times.
const FLASH: &str = "?\x08 \x08?\x08 \x08?\x08 \x08?\x08 \x08";

#[test]
fn space_completes_a_word_and_escape_the_whole_command() {
    let srv = server("complete");
    // "sh" SPACE is Show; ESC can't finish (Show has several objects), so
    // the question mark flashes and the line stays for Ctrl-C.
    let out = raw(&srv, "sh \x1b\x03");
    assert!(out.starts_with(&format!(">sh\x08 \x08\x08 \x08Show {FLASH}\nCommand Cancelled\n>")), "{out:?}");
    let out = session(&srv, "sh ti\x1b\r", false);
    assert!(out.contains("Show Time\n") && out.contains("(offset from GMT: "), "{out:?}");
    // SPACE with no word begun does nothing.
    let out = raw(&srv, " \x03");
    assert!(out.starts_with(">\nCommand Cancelled"), "{out:?}");
}

#[test]
fn space_on_a_word_several_begin_goes_as_far_as_they_agree() {
    let srv = server("agree");
    // Show Server Log and Show Scavenger Log: "s" agrees no further, so it
    // flashes; "se" is only Server.
    let out = raw(&srv, "sh s \x03");
    assert!(out.starts_with(&format!(">sh\x08 \x08\x08 \x08Show s{FLASH}\n")), "{out:?}");
    let out = session(&srv, "sh se \x03", false);
    assert!(out.starts_with(">Show Server \n"), "{out:?}");
}

#[test]
fn input_the_executive_cannot_take_flashes_a_question_mark_and_stays_to_be_put_right() {
    let srv = server("unknown");
    // RETURN on a line that names no command: the "?" flashes, the line
    // stays; Ctrl-X takes it back to the prompt and RETURN gives a new one.
    let out = raw(&srv, "frobnicate\r\x18\r");
    assert!(out.starts_with(&format!(">frobnicate{FLASH}{}\n>", "\x08 \x08".repeat(10))), "{out:?}");
    // Put right with BACKSPACE, the same line runs.
    let out = session(&srv, "list servicesx\r\x08\r", false);
    assert!(out.starts_with(">List services\nDrongo Network Services. Version"), "{out}");
    // Quit Connection exists only on a remote Executive.
    assert!(raw(&srv, "quit\r").starts_with(&format!(">quit{FLASH}")));
}

#[test]
fn a_question_mark_lists_the_verbs_then_puts_the_prompt_and_the_line_back() {
    let srv = server("help");
    // Nothing typed: the verbs and the contexts' first words, eight in,
    // joined by commas; then the prompt again.
    let out = session(&srv, "?", false);
    assert!(out.starts_with(">?\n        Activate, Add, Change, "), "{out}");
    assert!(out.contains(" Test, Unload, Boot,\n        Clearinghouse, External, File, ") && out.ends_with("Pup, Time\n>"), "{out}");
    // After a letter, each verb's commands on a line: the first in full,
    // the rest by their objects; the line comes back to be finished.
    let out = session(&srv, "l?ist se\r", false);
    assert!(out.starts_with(">l?\n        List Executives, Files, Management Tokens, Scavenger Logs, Services,\n        Software Options, Stations\n        Logon\n>List se\n"), "{out}");
    assert!(out.contains("Drongo Network Services. Version"), "{out}");
    // Nothing matches: so the Executive says.
    let out = session(&srv, "zz?", false);
    assert!(out.starts_with(">zz?\nNo such command available\n>zz"), "{out}");
}

#[test]
fn in_a_context_its_verbs_come_first_a_blank_line_then_the_servers_but_not_its_own_name() {
    let srv = server("help-context");
    let out = session(&srv, "clearinghouse\r?", false);
    assert!(out.contains("CHS>?\n        Add, Change, Delete, List, Show\n\n        Activate, "), "{out}");
    let listing = &out[out.find("CHS>?").unwrap()..];
    assert!(!listing.contains("Clearinghouse"), "{listing}");
    let out = session(&srv, "clearinghouse\rl?", false);
    assert!(out.contains("CHS>l?\n        List Aliases, Clearinghouse Services, Domains,\n"), "{out}");
    assert!(out.contains("Workstations\n\n        List Executives, "), "{out}");
}

#[test]
fn a_long_listing_stops_at_more_until_a_key_and_ctrl_c_there_cancels() {
    let srv = server("more");
    let mut t = Script::typing("show profile\r \x03");
    t.page = 5;
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), false);
        s.run();
    }
    let first = t.out.find("(more?)").expect("a (more?)");
    assert_eq!(t.out[..first].matches('\n').count(), 5, "{:?}", t.out);
    assert!(t.out.contains(&format!("(more?){}", "\x08 \x08".repeat(7))), "{:?}", t.out);
    assert!(t.out.contains("Command Cancelled\n>"), "{:?}", t.out);
}

#[test]
fn typing_a_service_name_sets_its_context_and_reset_context_returns() {
    let srv = server("context");
    let out = session(&srv, "clearinghouse\rreset context\r", false);
    assert!(out.contains("\nCHS>Reset context\n>"), "{out}");
}

#[test]
fn a_stopped_service_is_started_again_and_list_services_shows_it() {
    let srv = server("stop");
    let out = session(&srv, "stop service\r1\ry\rlist services\r", false);
    assert!(out.contains("Select choices:\n1 Clearinghouse Service"), "{out}");
    assert!(out.contains("CHS: Stop immediately? (Y/N): y\nStopping Clearinghouse Service."), "{out}");
    assert!(out.contains("Clearinghouse Service: Drongo:Drongo:Xerox Status: Stopped"), "{out}");
    let out = session(&srv, "start service\r1\r", false);
    assert!(out.contains("Starting Clearinghouse Service."), "{out}");
    assert_eq!(srv.state(Service::Clearinghouse), Some(crate::server::Run::Started));
}

#[test]
fn change_profile_walks_sections_and_entries_and_checks_values() {
    let srv = server("profile");
    let sections = "Section to be changed\n1 Boot Service\n2 Network\n3 Pup Service\n4 Server\n5 Time Service\nEnter choice number: ";
    let out = session(&srv, "change profile\r4\r2\rOur server\r5\r99\r3\r\r\r", false);
    assert!(out.contains(sections), "{out}");
    assert!(out.contains("Server Description: Our server\n"), "{out}");
    assert!(out.contains("Number of Remote Execs: 99\nInvalid number.\nNumber of Remote Execs: 3\n"), "{out}");
    assert_eq!(srv.profile("Server", "Server Description"), "Our server");
    assert_eq!(srv.profile("Server", "Number of Remote Execs"), "3");
    let out = session(&srv, "show profile\r4\r\r", false);
    assert!(out.contains("[Server]\nServer Version: ") && out.contains("Number of Remote Execs: 0-003\n"), "{out}");
    assert!(out.contains("Active Service: Clearinghouse Service\n"), "{out}");
}

#[test]
fn a_password_is_shown_as_stars_and_a_wrong_one_is_refused() {
    let srv = server("logon");
    let out = session(&srv, "logon\rTom Sawyer\rsecret\r", false);
    assert!(out.contains("User name: Tom Sawyer\nPassword: ******\nInvalid name and password.\n"), "{out}");
}

#[test]
fn backspace_ctrl_w_and_ctrl_x_edit_the_line_and_ctrl_c_cancels_a_prompt() {
    let srv = server("edit");
    let out = session(&srv, "show tx\x08ime\r", false);
    assert!(out.contains("(offset from GMT"), "{out:?}");
    let out = session(&srv, "list junk\x17services\r", false);
    assert!(out.contains("Installed services"), "{out:?}");
    let out = session(&srv, "junk\x18show time\r", false);
    assert!(out.contains("(offset from GMT"), "{out:?}");
    let out = session(&srv, "logon\rTom\x03", false);
    assert!(out.contains("User name: Tom\nCommand Cancelled\n>"), "{out:?}");
}

#[test]
fn remote_executives_quit_and_are_listed_while_open() {
    let srv = server("remote");
    let out = session(&srv, "list executives\rquit connection\rshow time\r", true);
    assert!(out.contains("User: None\nStatus: Not logged on\nHost address: test\nExecutive created: "), "{out}");
    assert!(!out.contains("offset from GMT"), "nothing runs after Quit Connection: {out}");
}

#[test]
fn choices_are_read_as_lists_and_ranges() {
    assert_eq!(parse_choices("1 3", 4), Some(vec![0, 2]));
    assert_eq!(parse_choices("2-4,1", 4), Some(vec![1, 2, 3, 0]));
    assert_eq!(parse_choices("5", 4), None);
    assert_eq!(parse_choices("", 4), Some(vec![]));
}

#[test]
fn an_unloaded_service_is_not_run_and_stays_off_the_active_list() {
    let srv = server("unload");
    let out = session(&srv, "unload service\r1\ry\rlist services\r", false);
    assert!(out.contains("CHS: Unload? It will not run until activated and run again. (Y/N): y\nClearinghouse Service unloaded."), "{out}");
    assert_eq!(srv.state(Service::Clearinghouse), None);
    assert!(!srv.prefix.active().contains(&Service::Clearinghouse));
    let out = session(&srv, "activate service\r1\rrun service\r1\r", false);
    assert!(out.contains("Clearinghouse Service activated.") && out.contains("Clearinghouse Service run."), "{out}");
    assert_eq!(srv.state(Service::Clearinghouse), Some(crate::server::Run::Started));
}



#[test]
fn at_the_interrupt_a_service_is_expunged_with_its_data_proceed_runs_the_rest_and_install_puts_it_back() {
    let d = std::env::temp_dir().join(format!("drongo-exec-expunge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start_with(p, crate::server::Startup::Interrupted).unwrap();
    assert!(srv.contexts().is_empty(), "nothing runs before Proceed");
    assert!(!srv.spool.printers().unwrap().is_empty());
    // Before the interrupt is left, Expunge Service lists every service.
    let out = session(&srv, "expunge service\r3\ry\ry\r", false);
    assert!(out.contains("Select choices:\n1 Clearinghouse Service\n2 File Service\n3 Print Service"), "{out}");
    assert!(out.contains("PS: Confirm? (Y/N): y\nReady to delete all Print Service data, INCLUDING font files? (Y/N): y\nExpunging Print Service.\nPrint Service expunged."), "{out}");
    assert!(srv.spool.printers().unwrap().is_empty(), "the printers, queues and fonts are gone");
    assert!(!srv.prefix.installed(Service::Print) && !srv.prefix.active().contains(&Service::Print));
    let out = session(&srv, "proceed\r", false);
    assert!(out.contains("Clearinghouse Service run.") && !out.contains("Print Service run."), "{out}");
    assert!(!srv.held() && srv.state(Service::Print).is_none());
    // After Proceed there is no Expunge Service, and Print cannot be run.
    let out = session(&srv, "e?\x03run service\r", false);
    assert!(out.contains("Eject Floppy\n        Enable\n") && !out.contains("Expunge"), "{out}");
    assert!(!out.contains("Print Service"), "{out}");
    let out = session(&srv, "install service\r1\ry\rrun service\r1\r", false);
    assert!(out.contains("Installation choices:\n1 Print Service\n"), "{out}");
    assert!(out.contains("Installing Print Service... done.\nPrint Service: Activate? (Y/N): y\nPrint Service activated."), "{out}");
    assert!(out.contains("Print Service run."), "{out}");
    let out = session(&srv, "install service\r", false);
    assert!(out.contains("No services were found on this floppy."), "{out}");
}
