use super::term::Script;
use super::*;
use crate::chs::Name;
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

/// Type `keys` at a remote Executive, as over Telnet, and return the screen.
pub(crate) fn run(srv: &Arc<Server>, keys: &str) -> String {
    session(srv, keys, true)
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
    // "li" is List and Librarian Service; "lis" is List alone.
    let out = session(&srv, "lis ser\r", false);
    assert!(out.starts_with(">List Services\nDrongo Network Services. Version"), "{out}");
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
    // "sh" SPACE is Show; ESC with no word begun does nothing.
    let out = raw(&srv, "sh \x1b\x03");
    assert!(out.starts_with(">sh\x08 \x08\x08 \x08Show \nCommand Cancelled\n>"), "{out:?}");
    let out = session(&srv, "sh ti\x1b\r", false);
    assert!(out.contains("Show Time\n") && out.contains("(offset from GMT: "), "{out:?}");
    // NSExecBImpl entry 18: ESC and RETURN go on word by word as far as
    // they can; where several go on, the line waits there.
    let out = raw(&srv, "lis\r\r\x03");
    assert!(out.starts_with(">lis\x08 \x08\x08 \x08\x08 \x08List \nCommand Cancelled"), "{out:?}");
    // RETURN on a letter that a context and commands begin takes neither.
    assert!(raw(&srv, "l\r").starts_with(&format!(">l{FLASH}")));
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
    assert!(out.starts_with(">List Services\nDrongo Network Services. Version"), "{out}");
    // Quit Connection exists only on a remote Executive.
    assert!(raw(&srv, "quit\r").starts_with(&format!(">quit{FLASH}")));
}

#[test]
fn a_key_typed_while_the_question_mark_flashes_stops_it_and_is_taken_at_once() {
    // A change from Services (COVERAGE.md): typing during the flashes ends
    // them, the "?" taken back, and the key counts as typed.
    let srv = server("flash-typed");
    let mut t = Script::typing("frobnicate\r\x18list services\r");
    t.ahead = true;
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), false);
        s.run();
    }
    // One "?" shown and taken back, then Ctrl-X clears the line at once.
    assert!(t.out.starts_with(&format!(">frobnicate?\x08 \x08{}list", "\x08 \x08".repeat(10))), "{:?}", t.out);
    assert!(screen(&t.out).starts_with(">List Services\nDrongo Network Services. Version"), "{}", screen(&t.out));
    // A printable key goes on the line: "l" can't run, "ist se" finishes it.
    let mut t = Script::typing("l\rist se\r");
    t.ahead = true;
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), false);
        s.run();
    }
    assert!(t.out.starts_with(">l?\x08 \x08ist"), "{:?}", t.out);
    assert!(screen(&t.out).starts_with(">List Services\nDrongo Network Services. Version"), "{}", screen(&t.out));
}

#[test]
fn a_question_mark_lists_the_verbs_then_puts_the_prompt_and_the_line_back() {
    let srv = server("help");
    // Nothing typed: the verbs and the contexts' first words, eight in,
    // joined by commas; then the prompt again.
    let out = session(&srv, "?", false);
    assert!(out.starts_with(">?\n        Activate, Change, Copy, "), "{out}");
    assert!(out.contains(" Start, Stop,\n        Store, Unload, Unregister, 850/860, Adobe, Boot, Clearinghouse,\n        Communications, External, File, Interactive, Internetwork, Librarian,\n") && out.ends_with("Mail, Manager, PC, Print, Pup, Remote, Server, Test, Time, Web\n>"), "{out}");
    // A line of all 80 columns is wrapped by the terminal as well, and
    // leaves a blank one (seen in GlobalView for UNIX).
    assert!(out.lines().all(|l| l.len() < 80), "{out}");
    // After a letter, each verb's commands on a line: the first in full,
    // the rest by their objects; the line comes back to be finished.
    let out = session(&srv, "l?ist se\r", false);
    assert!(out.starts_with(">l?\n        List Executives, Files, Remote Files, Scavenger Logs, Services,\n        Stations, Traces\n        Logon\n        Librarian Service\n>List Services\n"), "{out}");
    assert!(out.contains("Drongo Network Services. Version"), "{out}");
    // Nothing matches: so the Executive says.
    let out = session(&srv, "zz?", false);
    // Services 11.2 NSExecBImpl entry 29, NSExecCommon message 59.
    assert!(out.starts_with(">zz?\nNo such command is available\n>zz"), "{out}");
}

#[test]
fn in_a_context_its_verbs_come_first_a_blank_line_then_the_servers_but_not_its_own_name() {
    let srv = server("help-context");
    let out = session(&srv, "clearinghouse\r?", false);
    assert!(out.contains("CHS>?\n        Add, Backup, Change, Compare, Delete, Enable, Join, List, Restore, Show\n\n        Activate, "), "{out}");
    let listing = &out[out.find("CHS>?").unwrap()..];
    assert!(!listing.contains("Clearinghouse"), "{listing}");
    let out = session(&srv, "clearinghouse\rl?", false);
    assert!(out.contains("CHS>l?\n        List Aliases, Boot Services, Clearinghouse Services,\n"), "{out}");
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
    // Services 11.2 NSTTYBImpl entry 6: "(More)" (TextInput message 19),
    // a key, then a new line; "(More)" is not taken back.
    let first = t.out.find("(More)").expect("a (More)");
    assert_eq!(t.out[..first].matches('\n').count(), 5, "{:?}", t.out);
    assert!(t.out.contains("(More)\n") && !t.out.contains("(More)\x08"), "{:?}", t.out);
    assert!(t.out.contains("Command Cancelled\n>"), "{:?}", t.out);
}

/// Services 11.2 NSTTYBImpl entry 1.
#[test]
fn a_line_wider_than_the_terminal_takes_several_lines_of_a_page() {
    let mut t = Script::typing(" ");
    t.page = 3;
    super::Pager::new(&mut t).put(&format!("{}\n{}", "a".repeat(80), "b".repeat(161))).unwrap();
    assert_eq!(t.out, format!("{}\n{}(More)\nb", "a".repeat(80), "b".repeat(160)));
}

#[test]
fn typing_a_service_name_sets_its_context_and_reset_context_returns() {
    let srv = server("context");
    let out = session(&srv, "clearinghouse\rreset context\r", false);
    assert!(out.contains("\nCHS>Reset Context\n>"), "{out}");
}

#[test]
fn a_stopped_service_is_started_again_and_list_services_shows_it() {
    let srv = server("stop");
    let out = session(&srv, "stop service\r1\ry\rlist services\r", false);
    assert!(out.contains("        Select choices:\n        1    Clearinghouse Service"), "{out}");
    assert!(out.contains("CHS: Stop immediately? (Y/N):  y\nStopping Clearinghouse Service.\nClearinghouse Service functions are now unavailable to the network.\n"), "{out}");
    // NSExecDImpl entry 31: Y is offered, and N only means not at once:
    // the service still stops.
    let out = session(&srv, "start service\r1\rstop service\r1\r\x08n\rlist services\r", false);
    assert!(out.contains("CHS: Stop immediately? (Y/N):  n\nStopping Clearinghouse Service."), "{out}");
    assert!(out.contains("Clearinghouse Service: Drongo Status: Stopped"), "{out}");
    let out = session(&srv, "start service\r1\r", false);
    assert!(out.contains("Starting Clearinghouse Service.\nClearinghouse Service functions are now available to network.\n"), "{out}");
    assert_eq!(srv.state(Service::Clearinghouse), Some(crate::server::Run::Started));
}

#[test]
fn change_profile_walks_sections_and_entries_and_checks_values() {
    let srv = server("profile");
    let sections = "        Section to be changed\n        1    Clearinghouse Service\n        2    Interactive Terminal Service\n        3    Manager Service\n        4    Network\n        5    Pup Service\n        6    Server\n        7    Time Service\n        8    Web Service\n        Enter choice number: ";
    let out = session(&srv, "change profile\r6\r2\rOur server\r5\r99\r3\r\r\r", false);
    assert!(out.contains(sections), "{out}");
    assert!(out.contains("Server Description:  Our server\n"), "{out}");
    assert!(out.contains("Number of Remote Execs:  99\nInvalid number.\nNumber of Remote Execs:  3\n"), "{out}");
    assert_eq!(srv.profile("Server", "Server Description"), "Our server");
    assert_eq!(srv.profile("Server", "Number of Remote Execs"), "3");
    let out = session(&srv, "show profile\r6\r\r", false);
    assert!(out.contains("[Server]\nServer Version: ") && out.contains("Number of Remote Execs: 3\n") && out.contains("Network Number: 0-001\n"), "{out}");
    assert!(out.contains("\nActive Service: Clearinghouse Service\n") && out.contains("Manager Service\nNumber of Remote Execs: "), "{out}");
    // UserProfileNSExecEditorImpl entry 19: the value is offered; rubbed
    // out, the entry has none.
    let out = session(&srv, "change profile\r6\r2\r\r2\r\x18\r\r\r", false);
    assert!(out.contains("Server Description:  Our server\n") && !out.contains("No changes made."), "{out}");
    assert_eq!(srv.profile("Server", "Server Description"), "");
    assert!(!session(&srv, "show profile\r6\r\r", false).contains("Server Description"), "an entry without a value is not shown");
    let out = session(&srv, "change profile\r6\r8\rlocalhost:4335\r\r\r", false);
    assert!(out.contains("The new Executive Address is used when the server is next started."), "an address the server listens on waits for a restart, and says so: {out}");
}

#[test]
fn set_addresses_moves_the_web_service_and_asks_again_for_one_it_cannot_have() {
    let srv = server("addresses");
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();
    let out = session(&srv, &format!("web service\rset addresses\r127.0.0.1:{port}\r127.0.0.1\r127.0.0.1:0,127.0.0.1:0\r"), false);
    assert!(out.contains("WS>Set Addresses\nAddresses (host:port, ...):  "), "{out}");
    assert!(out.contains(&format!("127.0.0.1:{port}: ")) && out.contains("\nEach address must be host:port.\n"), "{out}");
    assert!(out.contains("Addresses:\n        127.0.0.1:0 (http://127.0.0.1:"), "{out}");
    srv.stop_service(Service::Web).unwrap();
    let out = session(&srv, "web service\rshow addresses\r", false);
    assert!(out.contains("WS>Show Addresses\nAddresses:\n        127.0.0.1:0\nWS>"), "a stopped service is reached nowhere: {out:?}");
}

#[test]
fn set_addresses_moves_the_interactive_terminal_service_too() {
    let srv = server("addresses-its");
    let out = session(&srv, "interactive terminal service\rset addresses\r127.0.0.1:0\rshow addresses\r", false);
    assert_eq!(out.matches("Addresses:\n        127.0.0.1:0 (telnet 127.0.0.1:").count(), 2, "{out}");
}

#[test]
fn letting_xeroxs_servers_join_says_what_it_risks_and_asks_first() {
    let srv = server("admit");
    let allowed = || srv.profile("Clearinghouse Service", "Allow Xerox Servers");
    assert_eq!(allowed(), "No");
    let out = session(&srv, "change profile\r1\r1\r2\rn\r\r\r", false);
    assert!(out.contains("Anyone who knows the keys built into Xerox's servers can then pose as any user on this network."), "{out}");
    assert_eq!(allowed(), "No");
    session(&srv, "change profile\r1\r1\r2\ry\r\r\r", false);
    assert_eq!(allowed(), "Yes");
}

/// Rule: every question is put as Services 11.2 TextInputImpl puts it:
/// "prompt:  " with two spaces; numbered choices 8 blanks in with the
/// number padded to five columns; a number out of range answered
/// " Enter a number between 1 and n"; "?" echoed, the list put again and
/// the question asked again.
#[test]
fn questions_and_choices_are_laid_out_as_textinput_puts_them_and_question_mark_asks_again() {
    let srv = server("textinput");
    let list = "        Section to be changed\n        1    Clearinghouse Service\n        2    Interactive Terminal Service\n        3    Manager Service\n        4    Network\n        5    Pup Service\n        6    Server\n        7    Time Service\n        8    Web Service\n";
    let out = session(&srv, "change profile\r9\r?\x03", false);
    let want = format!("{list}        Enter choice number: 9\n Enter a number between 1 and 8\n        Enter choice number: ?\n{list}        Enter choice number: ");
    assert!(out.contains(&want), "{out}");
    let out = session(&srv, "logon\rTo?m\r\x03", false);
    assert!(out.contains("User name:  To?\nUser name:  m\n"), "a question mark ends the line and asks again: {out:?}");
}

/// Services 11.2 TextInputImpl entries 13, 18, 21, 39 and 50.
#[test]
fn an_answer_a_question_cannot_use_is_told_in_textinputs_words_and_asked_again() {
    let srv = server("answers");
    let mut t = Script::typing("\r200\r1-00\r7\r\rno\r\rTom\r31-Feb-85\r4/25/85 1:00 PM\r25:00\r2:30 pm\r3,9\r2-1\r2,\r");
    {
        let mut s = Session::new(srv, &mut t, "test".into(), false);
        assert_eq!(s.ask_number("Copies", 1..=100, None).ok(), Some(7));
        assert_eq!(s.confirm("Go on?").ok(), Some(false));
        assert_eq!(s.ask_needed("Name", "").ok().as_deref(), Some("Tom"));
        let noon = crate::xtime::parse("25-Apr-85 13:00", crate::time::host_utc_offset());
        assert_eq!(s.ask_date("When", None).ok(), Some(noon));
        assert_eq!(s.ask_clock("At", "").ok(), Some(Some(14 * 3600 + 30 * 60)));
        assert_eq!(s.choose_many(&["A".into(), "B".into(), "C".into()]).ok(), Some(vec![1]));
    }
    let out = screen(&t.out);
    for want in [
        "Copies:  \nParameter Required\nCopies:  200\nNumber out of range\nCopies:  1-00\nNumber out of range\nCopies:  7\n",
        "Go on? (Y/N):  \nParameter Required\nGo on? (Y/N):  n\n",
        "Name:  \nMinimum number of characters is 1\nName:  Tom\n",
        "When:  31-Feb-85\nInvalid date\nWhen:  4/25/85 1:00 PM\n",
        "At:  25:00\nInvalid time\nAt:  2:30 pm\n",
        "choices: 3,9\nNumber out of range\n",
        "choices: 2-1\nInvalid Range\n",
    ] {
        assert!(out.contains(want), "{want:?} in {out}");
    }
}

/// Services 11.2 TextInputImpl entries 33, 38 and 42.
#[test]
fn a_name_that_cannot_be_is_told_why_and_a_new_one_has_no_special_characters() {
    let srv = server("names");
    let long = "n".repeat(21);
    let mut t = Script::typing(&format!("\rTom:{long}\rTom:a:{long}\r{long}{long}\r:Acme\rTom*\rTom,Dick\rTom:Acme:Xerox:Inc\rTom:Acme\rTom*\r"));
    {
        let mut s = Session::new(srv, &mut t, "test".into(), false);
        assert_eq!(s.ask_name("Name", Naming::New).ok(), Some(Name::new("Tom", "Acme", "Xerox")));
        assert_eq!(s.ask_name("Name", Naming::Known).ok(), Some(Name::new("Tom*", "Drongo", "Xerox")));
    }
    let special = "Special Characters  * [] <> # , ; : @  not allowed";
    let told: Vec<&str> = t.out.lines().filter(|l| !l.starts_with("Name:")).collect();
    assert_eq!(
        told,
        [
            "Minimum number of characters is 1",
            "Domain part of fully-qualified name too long - 20 characters maximum",
            "Organization part of fully-qualified name too long - 20 characters maximum",
            "Local part of fully-qualified name too long - 40 characters maximum",
            "Must specify name, domain and organization",
            special,
            special,
            special,
        ]
    );
}

#[test]
fn a_key_a_question_cannot_take_flashes_a_question_mark_and_is_left_out() {
    let srv = server("keys");
    let mut t = Script { ahead: true, ..Script::typing("xY\r1a2\r") };
    {
        let mut s = Session::new(srv, &mut t, "test".into(), false);
        assert_eq!(s.confirm("Go on?").ok(), Some(true));
        assert_eq!(s.ask_number("Copies", 1..=100, None).ok(), Some(12));
    }
    assert!(t.out.contains("Go on? (Y/N):  ?\x08 \x08Y\n") && t.out.contains("Copies:  1?\x08 \x082\n"), "{:?}", t.out);
}

#[test]
fn a_password_is_shown_as_stars_and_a_wrong_one_is_refused() {
    let srv = server("logon");
    let out = session(&srv, "logon\rTom Sawyer\rsecret\r", false);
    assert!(out.contains("User name:  Tom Sawyer\nPassword:  ******\n        Invalid name and password.\n"), "{out}");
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
    assert!(out.contains("User name:  Tom\nCommand Cancelled\n>"), "{out:?}");
    // In an answer Ctrl-W stops at the colon.
    let out = session(&srv, "logon\rTom:Office\x17\x03", false);
    assert!(out.contains("User name:  Tom:\nCommand Cancelled\n>"), "{out:?}");
}

#[test]
fn remote_executives_quit_and_are_listed_while_open() {
    let srv = server("remote");
    let out = session(&srv, "list executives\rquit connection\rshow time\r", true);
    // ServerCmdsImpl entry 48: no User or Status lines for an Executive
    // nobody is logged on to.
    assert!(out.contains(">List Executives\n\nHost address: test\nExecutive created: "), "{out}");
    assert!(!out.contains("User:"), "{out}");
    // Entry 17: Quit Connection says so before the connection ends.
    assert!(out.contains(">Quit Connection\nExecutive disconnected.\n"), "{out}");
    assert!(!out.contains("offset from GMT"), "nothing runs after Quit Connection: {out}");
}

#[test]
fn list_executives_shows_who_is_logged_on_and_leaves_out_the_servers_own_terminal() {
    let srv = server("list-execs");
    tom_administers(&srv);
    let mut t = Script::typing("logon\rTom Sawyer\rfence\renable\rlist executives\r");
    {
        let mut s = Session::new(srv.clone(), &mut t, crate::server::LOCAL.into(), false);
        s.run();
    }
    let out = screen(&t.out);
    // ServerCmdsImpl entry 48: "User:  " (two blanks), the status without
    // ", Enabled", no host address for the server's own terminal, and a
    // blank line after each Executive.
    assert!(out.contains("!List Executives\n\nUser:  Tom Sawyer:Drongo:Xerox\nStatus: System Administrator\nExecutive created: "), "{out}");
    assert!(!out.contains("Host address"), "{out}");
    assert!(out.contains("Last activity: ") && out.ends_with("\n\n!"), "{out:?}");
}

#[test]
fn show_logged_on_user_is_indented_and_gives_the_status_of_an_enabled_administrator() {
    let srv = server("logged-on");
    tom_administers(&srv);
    let huck = crate::chs::Name::new("Huck Finn", "Drongo", "Xerox");
    crate::xns::add_user(&srv.chs, &huck, "raft", None, "Huck").unwrap();
    let out = session(&srv, "show logged on user\rlogon\rTom Sawyer\rfence\rshow logged on user\renable\rshow logged on user\r", false);
    // ServerCmdsImpl entry 19: eight blanks, "User:  ", the name or None;
    // the privileges, and so the status line, come with Enable.
    assert!(out.contains(">Show Logged On User\n        User:  None\n>"), "{out}");
    assert!(out.contains(">Show Logged On User\n        User:  Tom Sawyer:Drongo:Xerox\n>"), "{out}");
    assert!(out.contains("!Show Logged On User\n        User:  Tom Sawyer:Drongo:Xerox\n        Status: System Administrator, Enabled\n!"), "{out}");
    // No status line for anyone else.
    let out = session(&srv, "logon\rHuck Finn\rraft\rshow logged on user\r", false);
    assert!(out.contains(">Show Logged On User\n        User:  Huck Finn:Drongo:Xerox\n>"), "{out}");
}

#[test]
fn enable_goes_by_who_administers_the_domain_now_not_at_logon() {
    let srv = server("enable-now");
    tom_administers(&srv);
    let huck = crate::chs::Name::new("Huck Finn", "Drongo", "Xerox");
    crate::xns::add_user(&srv.chs, &huck, "raft", None, "Huck").unwrap();
    let domain = crate::chs::Scope::Domain("Xerox".into(), "Drongo".into());
    let mut t = Script::typing("enable\renable\r");
    let mut s = Session::new(srv.clone(), &mut t, "test".into(), false);
    s.logon = Logon::On(srv.logon("Huck Finn", "raft").unwrap());
    s.command().unwrap();
    assert!(matches!(&s.logon, Logon::On(u) if !u.admin));
    srv.chs.set_acl(&domain, crate::chs::AccessList::Administrators, &huck, true).unwrap();
    s.command().unwrap();
    assert!(matches!(&s.logon, Logon::Enabled(u) if u.admin));
}

/// Tom Sawyer (password "fence") is a domain administrator.
pub(super) fn tom_administers(srv: &Arc<Server>) {
    let tom = crate::chs::Name::new("Tom Sawyer", "Drongo", "Xerox");
    crate::xns::add_user(&srv.chs, &tom, "fence", None, "Tom").unwrap();
    srv.chs.set_acl(&crate::chs::Scope::Domain("Xerox".into(), "Drongo".into()), crate::chs::AccessList::Administrators, &tom, true).unwrap();
}

#[test]
fn choices_are_read_as_lists_and_ranges() {
    assert_eq!(parse_choices("1,3", 4), Ok(vec![0, 2]));
    assert_eq!(parse_choices("2-4,1", 4), Ok(vec![1, 2, 3, 0]));
    assert_eq!(parse_choices("5", 4), Err("Number out of range"));
    assert_eq!(parse_choices("", 4), Ok(vec![]));
    assert_eq!(parse_choices("4-2", 4), Err("Invalid Range"));
    assert_eq!(parse_choices("1-", 4), Err("Invalid Choices"));
}

#[test]
fn an_unloaded_service_is_not_run_and_stays_off_the_active_list() {
    let srv = server("unload");
    let out = session(&srv, "unload service\r1\ry\rlist services\r", false);
    assert!(out.contains("CHS: Unload? It will not run until activated and run again. (Y/N):  y\nClearinghouse Service unloaded."), "{out}");
    assert_eq!(srv.state(Service::Clearinghouse), None);
    assert!(!srv.prefix.active().contains(&Service::Clearinghouse));
    let out = session(&srv, "activate service\r1\rrun service\r1\r\r", false);
    assert!(out.contains("Clearinghouse Service activated.") && out.contains("Clearinghouse Service run."), "{out}");
    assert_eq!(srv.state(Service::Clearinghouse), Some(crate::server::Run::Started));
}



#[test]
fn what_a_user_does_to_a_service_is_one_line_of_the_log_under_their_name() {
    let srv = server("told");
    tom_administers(&srv);
    let from: i64 = srv.prefix.config.lock().query_row("SELECT max(id) FROM log", [], |r| r.get(0)).unwrap();
    let out = session(&srv, "logon\rTom Sawyer\rfence\renable\rstop service\r1\ry\r", false);
    let c = srv.prefix.config.lock();
    let mut q = c.prepare("SELECT message FROM log WHERE id > ? ORDER BY id").unwrap();
    let log: Vec<String> = q.query_map([from], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    assert_eq!(log, ["logged on.", "stopped Clearinghouse Service.", "logged off."].map(|did| format!("Tom Sawyer:Drongo:Xerox {did}")), "{out}");
}

#[test]
fn at_the_interrupt_a_service_is_expunged_with_its_data_proceed_runs_the_rest_and_install_puts_it_back() {
    let d = std::env::temp_dir().join(format!("drongo-exec-expunge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start_with(p, crate::server::Startup::Interrupted).unwrap();
    assert_eq!(srv.contexts(), [Service::Manager], "nothing else runs before Proceed");
    assert!(!srv.spool.printers().unwrap().is_empty());
    // Before the interrupt is left, Expunge Service lists every service.
    let out = session(&srv, "expunge service\r4\ry\ry\r", false);
    assert!(out.contains("        Select choices:\n        1    Clearinghouse Service\n        2    File Service\n        3    PC File Service\n        4    Print Service"), "{out}");
    assert!(out.contains("PS: Confirm (Y/N):  y\nReady to delete all Print Service data, INCLUDING font files? (Y/N):  y\nExpunging Print Service.\nPrint Service expunged.\n\n"), "{out}");
    assert!(srv.spool.printers().unwrap().is_empty(), "the printers, queues and fonts are gone");
    assert!(!srv.prefix.installed(Service::Print) && !srv.prefix.active().contains(&Service::Print));
    let out = session(&srv, "proceed\r", false);
    assert!(out.contains("Clearinghouse Service run.") && !out.contains("Print Service run."), "{out}");
    assert!(!srv.held() && srv.state(Service::Print).is_none());
    // After Proceed there is no Expunge Service, and Print cannot be run.
    let out = session(&srv, "e?\x03run service\r", false);
    assert!(out.contains("        Enable\n") && !out.contains("Expunge") && !out.contains("Floppy"), "{out}");
    assert!(!out.contains("Print Service"), "{out}");
    // NSExecEImpl entry 15: once a service has been run, nothing can be
    // installed.
    let out = session(&srv, "install service\r", false);
    assert!(out.contains("        Cannot install any services.\n        One or more services have already been run or loaded.\n        Please re-boot the server and attempt installation\n        before running any services.\n"), "{out}");
}

/// `MSRestartImpl.Expunge` deletes the whole database: queued mail and the
/// backup parameters with the mailboxes.
#[test]
fn an_expunged_mail_service_leaves_no_queued_mail_and_no_backup_parameters() {
    use crate::mail::routing::{Destination, Recipient, Report};
    let d = std::env::temp_dir().join(format!("drongo-exec-expunge-mail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start_with(p, crate::server::Startup::Interrupted).unwrap();
    srv.mail.add_mailbox("Smith:Drongo:Xerox").unwrap();
    let id = srv.mail.post("Jones:Drongo:Xerox", 0, &[0, 0], &[(1, b"hello".to_vec().into())], &["Smith:Drongo:Xerox".into(), Destination::Pending(Recipient { name: Name::new("Gone", "Drongo", "Xerox"), id: 0, report: Report::Never })]).unwrap();
    srv.mail.set_backup_parameters(&crate::mail::backup::Parameters { file_service: "FS:Drongo:Xerox".into(), drawer: "Backup".into(), automatic: None }).unwrap();
    assert_eq!(srv.mail.pending_queue_length(), 1);
    let listed = session(&srv, "expunge service\r", false);
    let n = listed.lines().find(|l| l.ends_with("Mail Service")).and_then(|l| l.split_whitespace().next()).unwrap().to_string();
    let out = session(&srv, &format!("expunge service\r{n}\ry\r"), false);
    assert!(out.contains("Expunging Mail Service.\nMail Service expunged."), "{out}");
    assert!(srv.mail.mailboxes().unwrap().is_empty());
    assert_eq!(srv.mail.pending_queue_length(), 0);
    assert_eq!(srv.mail.backup_parameters(), None);
    assert!(!srv.prefix.path("mail").join("msg").join(id.to_string()).exists());
}

#[test]
fn install_service_at_the_interrupt_puts_an_expunged_service_back() {
    let d = std::env::temp_dir().join(format!("drongo-exec-install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start_with(p, crate::server::Startup::Interrupted).unwrap();
    let _ = session(&srv, "expunge service\r4\ry\ry\r", false);
    let out = session(&srv, "install service\r1\r\rproceed\rPCS\r\rLaser\r\ry\r", false);
    assert!(out.contains("        Installation choices:\n        1    Print Service\n"), "{out}");
    // NSExecEImpl entry 19: "Installing <1>..." then "done"; "Activate?"
    // with Y offered.
    assert!(out.contains("Installing Print Service...done\nPrint Service: Activate? (Y/N):  Y\nPrint Service activated."), "{out}");
    assert!(out.contains("        Done\nPrint Service run.\n\n"), "{out}");
    let out = session(&srv, "install service\r", false);
    assert!(out.contains("Cannot install any services."), "{out}");
}

#[test]
fn files_go_to_and_from_a_remote_directory_on_a_coresident_file_service() {
    let srv = server("remote-directory");
    let vol = srv.fs.volumes().unwrap()[0].name.clone();
    srv.fs.add_drawer(&vol, "Stats", "", 0).unwrap();
    std::fs::create_dir_all(srv.fs.drawer_dir(&vol, "Stats").join("July 87")).unwrap();
    srv.boot.put("Notes.txt", b"one\rtwo").unwrap();
    // Nothing works until the remote directory is set.
    let out = session(&srv, "list remote files\r", false);
    assert!(out.contains("Remote directory not set."), "{out}");
    let out = session(&srv, "set remote directory\r(Nowhere)Stats\rset remote directory\r(Drongo)Stats/June\r", false);
    assert!(out.contains("Name not found in that domain.") && out.contains("File not found."), "{out}");
    let out = session(
        &srv,
        "set remote directory\r(Drongo)Stats/July 87\rstore files\rNotes.txt\rstore files\rNotes.txt\rlist remote files\r\rdelete files\rNotes.txt\rretrieve files\rnotes.txt\rshow files\rNotes.txt\rdelete remote files\rNotes.txt\rlist remote files\r\rdelete remote files\r*.x, notes.txt\rlist remote files\r\r",
        false,
    );
    assert_eq!(out.matches("Notes.txt ... stored").count(), 2, "{out}");
    assert!(out.contains("\nNotes.txt!1                        ") && out.contains("\nNotes.txt!2                        "), "two versions are listed: {out}");
    assert!(out.contains("Notes.txt ... retrieved") && out.contains("Notes.txt ... \none\ntwo\n"), "{out}");
    // Delete Remote Files takes the oldest version, one each time.
    assert_eq!(out.matches("\nNotes.txt!1 ").count(), 1, "{out}");
    assert_eq!(out.matches("\nNotes.txt!2 ").count(), 2, "{out}");
    assert!(out.contains("File List:  *.x, notes.txt\n        *.x not found on (Drongo)Stats/July 87\nNotes.txt ... deleted"), "{out}");
    assert!(out.contains("Notes.txt ... deleted") && out.ends_with("        * not found on (Drongo)Stats/July 87\n>"), "{out}");
}

#[test]
fn a_service_run_without_a_normal_startup_waits_to_be_started() {
    let srv = server("non-normal");
    let out = session(&srv, "unload service\r1\ry\rrun service\r1\r\x08n\r", false);
    assert!(out.contains("CHS: Normal startup? (Y/N):  n\nRunning Clearinghouse Service.\nDone.  Clearinghouse database open.\nClearinghouse Service run.\n\n"), "{out}");
    assert_eq!(srv.state(Service::Clearinghouse), Some(crate::server::Run::Stopped));
}

#[test]
fn register_server_validates_the_servers_entry_and_puts_a_damaged_one_right() {
    let srv = server("register");
    let out = session(&srv, "register server\r", false);
    assert!(out.contains("Server Name: Drongo:Drongo:Xerox\nServer Description: "), "{out}");
    assert!(out.contains("Validating server registration... Server entry validated\n"), "{out}");
    let me = crate::chs::Name::parse(&srv.name(), &crate::chs::Name::default());
    srv.chs.delete_property(&me, crate::chs::property::ADDRESS_LIST).unwrap();
    let out = session(&srv, "register server\rregister server\r", false);
    assert!(out.contains("Validating server registration... Server registered\n") && out.contains("Server entry validated"), "{out}");
    // The server's name turned into an alias of someone else's entry.
    let other = crate::chs::Name { object: "Somebody".into(), ..me.clone() };
    srv.chs.delete_object(&me).unwrap();
    srv.chs.create_object(&other).unwrap();
    srv.chs.create_alias(&me, &other).unwrap();
    let out = session(&srv, "register server\rBrook\rA new one\r", false);
    assert!(out.contains("Server Name: Drongo:Drongo:Xerox\nServer Description: "), "{out}");
    // NSExecAImpl entry 75: a new name and description are asked for.
    assert!(out.contains("Server Name: Brook:Drongo:Xerox\nServer Description: A new one\nValidating server registration... Server entry validated\n"), "{out}");
    assert_eq!(srv.name(), "Brook:Drongo:Xerox");
    assert!(out.contains("Validating server registration... \n        Server name already exists as alias\n"), "{out}");
    assert!(srv.chs.retrieve_item(&other, crate::chs::property::ADDRESS_LIST).is_err(), "the other's entry is untouched");
}

#[test]
fn scavenge_puts_a_damaged_volume_right_and_its_log_names_each_problem() {
    let srv = server("scavenge");
    let vol = srv.fs.volumes().unwrap()[0].name.clone();
    let out = session(&srv, "scavenge\r", false);
    assert!(out.contains("No open volumes."), "an online volume is not scavenged: {out}");
    srv.fs.set_state(&vol, crate::volumes::State::Open).unwrap();
    srv.fs.add_drawer(&vol, "Tom", "", 0).unwrap();
    srv.fs.add_drawer(&vol, "Gone", "", 0).unwrap();
    let tom = srv.fs.drawer_dir(&vol, "Tom");
    std::fs::write(tom.join("Here"), b"x").unwrap();
    std::fs::write(tom.join("Here2"), b"y").unwrap();
    std::fs::write(tom.join(crate::xns::filing::tree::SIDECAR), format!("Here\tversion=2\nMissing\tversion=1\n%ZZbad\tversion=1\nHere2\tname={}\n", "N".repeat(120))).unwrap();
    std::fs::remove_dir_all(srv.fs.drawer_dir(&vol, "Gone")).unwrap();
    std::fs::create_dir_all(srv.fs.dir(&vol).join("Stray")).unwrap();
    let out = session(&srv, "scavenge\r\x08n\r2\r\r", false);
    // NSFileSupportAImpl entries 24, 9 and 25: what will be done, then "Confirm" with Y offered.
    assert!(!out.contains("Select Volume"), "there is only one: {out}");
    assert!(out.contains("The File System will be scavenged.\nThe page-level scavenge option will be applied during this scavenge.\nConfirm (Y/N):  Y\nScavenge started "), "{out}");
    assert!(out.contains("        Additional scavenge option(s) to be applied:\n        1    Extended scavenge\n        2    Page-level scavenge\n"), "{out}");
    assert!(out.contains("Scavenging each page...done\nScavenging directories...done\nBuilding data structures...done\nRebuilding directories...done\nWriting log...done\n") && out.contains(" files found.  \nTotal elapsed time for scavenge: ") && out.contains(" seconds\nSee scavenger log for problems found.\n"), "{out}");
    assert!(srv.fs.drawer_dir(&vol, "Gone").is_dir(), "the drawer's folder is made again");
    let side = std::fs::read_to_string(tom.join(crate::xns::filing::tree::SIDECAR)).unwrap();
    assert!(side.contains("Here") && !side.contains("Missing") && !side.contains("ZZbad") && side.contains(&format!("name={}\n", "N".repeat(100))), "{side}");
    let orphans = srv.fs.drawers(&vol).unwrap().into_iter().find(|d| d.name.starts_with("Scavenge of ")).expect("an orphan drawer");
    assert!(srv.fs.drawer_dir(&vol, &orphans.name).join("Stray").is_dir());
    let out = session(&srv, "list scavenger logs\rshow scavenger log\r\r", false);
    assert!(out.contains("        Select Scavenger Log\n"), "{out}");
    assert!(out.contains(&format!("Scavenge of {vol} ")) && out.contains("A page-level scavenge was requested."), "{out}");
    for line in ["\nGone\nType: fileDrawer\nTotal problems: 1\nError 16 - missing pages", "Error 8 - invalid attribute value", "Error 31 - wrong number of children\n  Old count: 3\n  New count: 2", "Error 27 - string is too long\n  attribute type: name", "Error 38 - orphan directory created", "Error 17 - orphan file"] {
        assert!(out.contains(line), "{line}: {out}");
    }
    // A second scavenge finds the volume sound.
    let out = session(&srv, "scavenge\r\r\rshow scavenger log\r\rdelete scavenger log\r\x081\rlist scavenger logs\r", false);
    assert!(out.contains("No problems found.\n>") && !out.contains("End of log."), "{out}");
    assert!(!out.contains("No scavenger logs exist."), "one log is left: {out}");
}

#[test]
fn copy_volume_makes_the_destination_a_copy_of_the_source() {
    let srv = server("copy-volume");
    let a = srv.fs.volumes().unwrap()[0].name.clone();
    srv.fs.set_state(&a, crate::volumes::State::Open).unwrap();
    srv.fs.create("Spare:Drongo:Xerox").unwrap();
    srv.fs.add_drawer("Spare:Drongo:Xerox", "Old", "", 0).unwrap();
    srv.fs.add_drawer(&a, "Tom", "Tom Sawyer:Drongo:Xerox", 100).unwrap();
    std::fs::write(srv.fs.drawer_dir(&a, "Tom").join("Fence"), vec![7u8; 600]).unwrap();
    // ServerCmdsImpl entry 28: the same destination is refused and asked
    // again; "Confirm" (Y offered) and then "Are you sure?"; a no to
    // either is "Command Cancelled".
    let out = session(&srv, "copy volume\r1\r1\r\x03copy volume\r1\r2\r\rn\r", false);
    assert!(out.contains("        Destination must differ from source.\n"), "{out}");
    assert!(out.contains("Confirm (Y/N):  Y\nAre you sure? (Y/N):  n\nCommand Cancelled\n"), "{out}");
    let out = session(&srv, "copy volume\r1\r2\r\ry\r", false);
    assert!(out.contains("WARNING: This operation will destroy all previous contents of the destination volume.\nConfirm (Y/N):  Y\nAre you sure? (Y/N):  y\nCopy Volume started at "), "{out}");
    assert!(out.contains("Copying...done\n"), "{out}");
    assert!(out.contains("1 files copied.   2 total pages.   Elapsed time to complete copy: ") && out.contains(" seconds\nCopy volume finished"), "{out}");
    let names: Vec<String> = srv.fs.drawers("Spare:Drongo:Xerox").unwrap().into_iter().map(|d| d.name).collect();
    assert!(names.contains(&"Tom".to_string()) && !names.contains(&"Old".to_string()), "{names:?}");
    let tom = srv.fs.drawer("Spare:Drongo:Xerox", "Tom").unwrap().unwrap();
    assert_eq!((tom.owner.as_str(), tom.page_limit), ("Tom Sawyer:Drongo:Xerox", 100));
    assert_eq!(std::fs::read(srv.fs.drawer_dir("Spare:Drongo:Xerox", "Tom").join("Fence")).unwrap().len(), 600);
}

#[test]
fn connection_statistics_list_every_executive_since_boot_with_who_logged_on() {
    let srv = server("connections");
    let _ = session(&srv, "show time\r", true);
    let out = session(&srv, "show connection statistics\r", false);
    assert!(out.contains("Host address: test\nExecutive created: ") && out.contains("Executive disconnected: ") && out.contains("Last activity: "), "{out}");
    assert!(out.contains("Users: None"), "{out}");
}

#[test]
fn files_go_to_and_from_a_remote_directory_on_another_servers_file_service() {
    use crate::prefix::profile::{NETWORK, SERVER};
    let a = server("remote-other-a");
    let hub = a.attachment().strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap().to_string();
    let d = std::env::temp_dir().join(format!("drongo-exec-remote-other-b-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set(SERVER, "Server Name", "Brook:Drongo:Xerox").unwrap();
    crate::volumes::Volumes::open(&p.path("fs")).unwrap().rename("Drongo:Drongo:Xerox", "Brook:Drongo:Xerox").unwrap();
    p.set(SERVER, "Processor Number", "00-00-AA-00-00-B1").unwrap();
    p.set(NETWORK, "Attachment", "Join NetHub").unwrap();
    p.set(NETWORK, "NetHub Address", &hub).unwrap();
    let b = Server::start(p).unwrap();
    // The same user on both servers' Clearinghouses.
    let tom = crate::chs::Name::new("Tom Sawyer", "Drongo", "Xerox");
    for s in [&a, &b] {
        crate::xns::add_user(&s.chs, &tom, "fence", None, "Tom").unwrap();
    }
    a.chs.set_acl(&crate::chs::Scope::Domain("Xerox".into(), "Drongo".into()), crate::chs::AccessList::Administrators, &tom, true).unwrap();
    let vol = b.fs.volumes().unwrap()[0].name.clone();
    b.fs.add_drawer(&vol, "Stats", "Tom Sawyer:Drongo:Xerox", 0).unwrap();
    b.refresh_services();
    a.boot.put("Notes.txt", b"one\rtwo").unwrap();
    let object = vol.split(':').next().unwrap().to_string();
    let logon = "logon\rTom Sawyer\rfence\renable\r";
    let out = session(&a, &format!("{logon}set remote directory\r(Nowhere)Stats\rset remote directory\r({object})Stats/June\r"), false);
    assert!(out.contains("Name not found in that domain.") && out.contains("File not found."), "{out}");
    let out = session(
        &a,
        &format!("{logon}set remote directory\r({object})Stats\rstore files\rNotes.txt\rstore files\rNotes.txt\rlist remote files\r\rdelete files\rNotes.txt\rretrieve files\rnotes.txt\rshow files\rNotes.txt\rdelete remote files\rNotes.txt\rlist remote files\r\rdelete remote files\r*.x, notes.txt\rlist remote files\r\r"),
        false,
    );
    assert_eq!(out.matches("Notes.txt ... stored").count(), 2, "{out}");
    assert!(out.contains("\nNotes.txt!1                        ") && out.contains("\nNotes.txt!2                        "), "two versions are listed: {out}");
    assert!(out.contains("Notes.txt ... retrieved") && out.contains("Notes.txt ... \none\ntwo\n"), "{out}");
    assert!(out.contains("Notes.txt ... deleted") && out.ends_with(&format!("        * not found on ({object})Stats\n!")), "{out}");
    // A file there is written over, still its only version.
    let user = crate::exec::User { name: tom.to_string(), admin: false, key: a.chs.simple_key(&tom) };
    let mut place = crate::exec::remote::resolve_for(&a, Some(&user), &format!("({object})Stats")).unwrap();
    place.store_typed("Totals", b"1", 0, None, None).unwrap();
    let made = place.highest("Totals").unwrap();
    place.replace(&made, b"22").unwrap();
    let all = place.entries().unwrap();
    assert_eq!((all.len(), all[0].version, place.read(&all[0]).unwrap()), (1, made.version, b"22".to_vec()));
    place.delete(&all[0]).unwrap();
    place.finish();
    assert!(std::fs::read_dir(b.fs.drawer_dir(&vol, "Stats")).unwrap().filter_map(Result::ok).all(|e| e.file_name().to_string_lossy().starts_with('.')), "B's drawer is empty again");
}

#[test]
fn show_server_log_gives_each_event_as_the_one_line_drongo_prints() {
    let srv = server("log-lines");
    let lines = Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = lines.clone();
    srv.prefix.watch_log(move |time, source, message| kept.lock().unwrap().push(format::log_line(time, source, message)));
    srv.log("Network Management", "one\rtwo\n\u{1b}[2Jthree\u{9b}\r\n");
    let printed = lines.lock().unwrap().concat();
    assert!(printed.ends_with("  Network Management: one two  [2Jthree"), "{printed:?}");
    let out = session(&srv, "show server log\r", false);
    assert!(out.contains(&format!("{printed}\nEnd of log.\n")), "{out:?}");
}

#[test]
fn show_backstop_log_says_there_is_none_and_ends_with_done() {
    let srv = server("backstop");
    let out = session(&srv, "show backstop log\r", false);
    assert!(out.contains("No Backstop log exists.\ndone\n"), "{out}");
}

#[test]
fn list_services_says_after_a_blank_line_that_none_is_running() {
    let srv = server("none-running");
    for _ in 0..srv.contexts().len() {
        session(&srv, "unload service\r1\ry\r", false);
    }
    let out = session(&srv, "list services\r", false);
    assert!(srv.contexts().is_empty() && out.contains("\n\nNo services running\n"), "{out}");
}

#[test]
fn list_services_shows_each_service_by_its_own_name() {
    let srv = server("own-names");
    for svc in [Service::InteractiveTerminal, Service::ExternalCommunication, Service::Mail, Service::Print, Service::File, Service::ServerMonitor, Service::InternetworkRouting] {
        if srv.state(svc).is_none() {
            srv.run_service(svc).unwrap();
        }
    }
    srv.its.set_name("Mercedes:Los Angeles:GemSysCo", "").unwrap();
    for p in ["Laser:Drongo:Xerox", "Color:Drongo:Xerox"] {
        srv.spool.add_printer(p).unwrap();
    }
    let volumes = srv.fs.online().join(" ");
    let out = session(&srv, "list services\r", false);
    for line in [
        "Clearinghouse Service: Drongo Status: Started",
        "External Communication Service: Drongo Status: Started",
        "Interactive Terminal Service: Mercedes:Los Angeles:GemSysCo Status: Started",
        "Mail Service: Drongo:Drongo:Xerox Status: Started",
        "Server Monitor Service: Server Monitor Service Status: Started",
        "Internetwork Routing Service: Drongo Status: Started",
        &format!("File Service: {volumes} Status: Started"),
    ] {
        assert!(out.contains(&format!("\n{line}\n")), "{line} in {out}");
    }
    let print = out.lines().find(|l| l.starts_with("Print Service: ")).expect("a print service");
    assert!(print.contains("Laser") && print.contains("Color") && !print.contains(":Drongo"), "{print}");
}

#[test]
fn a_date_typed_at_a_workstation_with_a_clock_offset_is_by_its_clock() {
    let srv = server("star-answers");
    let mut t = Script::typing("4/25/85 1:00 PM\r");
    let typed = super::format::for_clock(crate::time::Shift::seconds(-86_400), || Session::new(srv, &mut t, "test".into(), false).ask_date("When", None).ok());
    let there = crate::xtime::parse("25-Apr-85 13:00", crate::time::host_utc_offset()).unwrap();
    assert_eq!(typed, Some(Some(there + 86_400)));
}
