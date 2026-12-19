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

#[test]
fn space_completes_a_word_and_escape_the_whole_command() {
    let srv = server("complete");
    let out = session(&srv, "sh \x1b\x03", false);
    // "sh" is Show; ESC alone can't finish (Show has several objects): bell.
    assert!(out.starts_with(">Show \x07\nCommand Cancelled"), "{out:?}");
    let out = session(&srv, "sh ti\x1b\r", false);
    assert!(out.contains("Show Time\n") && out.contains("(offset from GMT: "), "{out:?}");
}

#[test]
fn input_the_executive_cannot_take_is_answered_with_a_question_mark() {
    let srv = server("unknown");
    let out = session(&srv, "frobnicate\r", false);
    assert!(out.starts_with(">frobnicate ?\n>"), "{out}");
    // Quit Connection exists only on a remote Executive.
    assert!(session(&srv, "quit\r", false).contains("quit ?"));
}

#[test]
fn a_question_mark_lists_the_verbs_and_after_a_verb_its_objects() {
    let srv = server("help");
    let out = session(&srv, "?", false);
    assert!(out.contains("Activate") && out.contains("Logon") && out.contains("Clearinghouse"), "{out}");
    let out = session(&srv, "list ?", false);
    assert!(out.contains("Executives") && out.contains("Services") && !out.contains("Logon"), "{out}");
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
