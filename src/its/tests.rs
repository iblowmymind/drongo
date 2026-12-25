use super::mail::{msg, parse_numbers, Pick};
use super::xmodem::{self, Check};
use super::{parse_command, Its, Parsed};
use crate::catalog::Service;
use crate::chs::Name;
use crate::exec::term::{Script, Term};
use crate::prefix::Prefix;
use crate::server::Server;
use std::io;
use std::sync::Arc;
use std::time::Duration;

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-its-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(p).unwrap();
    for (user, password) in [("Ann Admin", "boss"), ("John Smith", "secret")] {
        let n = Name::new(user, "Drongo", "Xerox");
        srv.chs.create_object(&n).unwrap();
        srv.chs.set_password(&n, password).unwrap();
        srv.mail.add_mailbox(&n.to_string()).unwrap();
    }
    let volume = srv.fs.volumes().unwrap()[0].name.clone();
    srv.fs.add_drawer(&volume, "John Smith", "John Smith:Drongo:Xerox", 0).unwrap();
    for s in [Service::Mail, Service::File, Service::Print, Service::InteractiveTerminal] {
        let _ = srv.run_service(s);
    }
    srv
}

fn run(srv: &Arc<Server>, typed: &str) -> String {
    let mut t = Script::typing(typed);
    {
        let mut its = Its::new(srv.clone(), &mut t);
        let _ = its.session();
    }
    t.out
}

#[test]
fn a_command_is_named_by_the_start_of_each_word() {
    let all = super::COMMANDS;
    assert_eq!(parse_command("li ma", all), Parsed::One("list mailbox"));
    assert_eq!(parse_command("set h", all), Parsed::One("set height"));
    assert_eq!(parse_command("q", all), Parsed::One("quit"));
    assert!(matches!(parse_command("set", all), Parsed::Ambiguous(_)));
    assert!(matches!(parse_command("list", all), Parsed::Ambiguous(_)));
    assert_eq!(parse_command("frobnicate", all), Parsed::None);
}

#[test]
fn message_numbers_take_words_ranges_and_lists_as_the_guide_shows() {
    let msgs = vec![msg(Some("a"), true, false), msg(Some("b"), false, false), msg(None, false, true), msg(Some("d"), true, false), msg(Some("e"), false, false)];
    let p = |s: &str, pick| parse_numbers(s, &msgs, Some(1), pick);
    assert_eq!(p("c", Pick::Any), Ok(vec![1]));
    assert_eq!(p("n", Pick::Any), Ok(vec![3]));
    assert_eq!(p("All", Pick::Undeleted), Ok(vec![0, 1, 3, 4]));
    assert_eq!(p("*", Pick::Any), Ok(vec![1, 2, 4]));
    assert_eq!(p("old", Pick::Any), Ok(vec![0, 3]));
    assert_eq!(p("x", Pick::Any), Ok(vec![2]));
    assert_eq!(p("d", Pick::Any), Ok(vec![2]));
    assert_eq!(p("u", Pick::Any), Ok(vec![0, 1, 3, 4]));
    assert_eq!(p("2to4", Pick::Undeleted), Ok(vec![1, 3]));
    assert_eq!(p("4to2", Pick::Any), Ok(vec![3, 2, 1]));
    assert_eq!(p("c,4to5,*", Pick::Undeleted), Ok(vec![1, 3, 4]));
    assert_eq!(p("9", Pick::Any), Err("Failed: 9: message out of range.".into()));
    assert_eq!(p("zz", Pick::Any), Err("Failed: zz: message number reference invalid.".into()));
}

#[test]
fn backspace_and_ctrl_w_echo_what_they_take_back_as_a_teletype_does() {
    let srv = server("edit");
    let out = run(&srv, "?\rlig\x08\x08\x08quit xyz\x17\r");
    assert!(out.contains(">lig\\g\\i\\lquit xyz(xyz)"), "{out}");
    assert!(out.contains("Possible commands are: help, logon, quit, set height"), "{out}");
    assert!(out.contains("Good-bye."), "{out}");
}

#[test]
fn the_list_of_commands_breaks_between_words_at_the_terminal_width() {
    let srv = server("list");
    let out = run(&srv, "?\rquit\r");
    let list: Vec<&str> = out.lines().skip_while(|l| !l.starts_with("Possible commands are:")).take(2).collect();
    assert_eq!(list, ["Possible commands are: help, logon, quit, set height, set width, set padding,", "set terminal, set flow control."], "{out}");
}

#[test]
fn a_logon_shows_new_mail_and_a_message_is_sent_read_and_deleted_at_logoff() {
    let srv = server("mail");
    let out = run(&srv, "logon\rJohn Smith\rsecret\rcreate message\rAnn Admin\r\rLunch\rAt noon?\x1b\r\r\rquit\r");
    assert!(out.contains("Your password: ******"), "{out}");
    assert!(out.contains("Checking your mail box. Your mail box is empty."), "{out}");
    assert!(out.contains("Parsing... sending... message sent."), "{out}");
    let out = run(&srv, "logon\rAnn Admin\rboss\rdisplay message\r\rdelete message\r\rlist mailbox\r\rquit\r");
    assert!(out.contains("You have new mail."), "{out}");
    assert!(out.contains("  1 * "), "{out}");
    assert!(out.contains("John Smith Lunch (8)"), "{out}");
    assert!(out.contains("Message 1:"), "{out}");
    assert!(out.contains("From: John Smith:Drongo:Xerox"), "{out}");
    assert!(out.contains("Subject: Lunch\nNote:\nAt noon?"), "{out}");
    assert!(out.contains("Message 1 marked for deletion."), "{out}");
    assert!(out.contains("  1-  "), "{out}");
    assert!(srv.mail.deliveries("Ann Admin:Drongo:Xerox").unwrap().is_empty(), "deleted at logoff");
}

#[test]
fn an_answer_goes_back_to_the_sender_with_re_before_the_subject() {
    let srv = server("answer");
    let h = crate::mail::format::Heading { originator: Some("John Smith:Drongo:Xerox".into()), to: vec!["Ann Admin:Drongo:Xerox".into()], subject: "Budget".into(), ..Default::default() };
    srv.mail.post_note("John Smith:Drongo:Xerox", &h, crate::mail::heading::MULTINATIONAL_NOTE, "Numbers?", &["Ann Admin:Drongo:Xerox".to_string()]).unwrap();
    let out = run(&srv, "logon\rAnn Admin\rboss\ranswer\r1\r\x08\x08\x08\x08\x08\x08\x08\x08\x08\rAttached.\x1b\r\rquit\r");
    assert!(out.contains("message sent."), "{out}");
    let got = srv.mail.deliveries("John Smith:Drongo:Xerox").unwrap();
    assert_eq!(got.len(), 1);
    let h = crate::mail::format::Heading::decode(&srv.mail.part(&got[0].message, 0).unwrap());
    assert_eq!(h.subject, "Re: Budget");
    assert_eq!(h.originator.as_deref(), Some("Ann Admin:Drongo:Xerox"));
}

#[test]
fn files_are_made_listed_shown_copied_and_deleted_in_the_current_directory() {
    let srv = server("files");
    let fs = srv.fs.shares().first().map(|s| s.server.clone()).unwrap();
    let typed = format!(
        "logon\rJohn Smith\rsecret\rset current directory\r({fs})John Smith\rcreate directory\rNotes\rset current directory\r({fs})John Smith/Notes\rcreate file\rPlan\r\x1bFirst line\rSecond\x1b\r\rlist directory\r\rdisplay file\rPlan\rcopy file\rPlan\rPlan Copy\rlist file attributes\rPlan Copy\rdelete file\rPlan\rlist directory\r\rquit\r"
    );
    let out = run(&srv, &typed);
    assert!(out.contains(&format!("Current Directory set to: ({fs})John Smith/Notes")), "{out}");
    assert!(out.contains("Notes has been created."), "{out}");
    assert!(out.contains("Plan has been created."), "{out}");
    assert!(out.contains("Files:\n  Plan!1"), "{out}");
    assert!(out.contains("First line\nSecond"), "{out}");
    assert!(out.contains("Plan!1 has been copied to"), "{out}");
    assert!(out.contains("File Type: Text"), "{out}");
    assert!(out.contains("Content Size: 17 Bytes"), "{out}");
    assert!(out.contains("Plan!1 has been deleted."), "{out}");
    assert!(out.ends_with("Good-bye.\n"), "{out}");
    assert!(out.contains("Files:\n  Plan Copy!1\n"), "{out}");
}

#[test]
fn the_profile_is_kept_between_sessions() {
    let srv = server("profile");
    run(&srv, "logon\rJohn Smith\rsecret\rset width\r\x0860\rquit\r");
    assert_eq!(srv.its.profile("John Smith:Drongo:Xerox").get("width"), Some("60"));
}

#[test]
fn a_text_file_is_printed_after_conversion_to_interpress() {
    let srv = server("print");
    let printer = srv.spool.printers().unwrap()[0].name.clone();
    let fs = srv.fs.shares().first().map(|s| s.server.clone()).unwrap();
    let typed = format!("logon\rJohn Smith\rsecret\rset printing options\r{printer}\rHello\r\r\rset current directory\r({fs})John Smith\rcreate file\rMemo\r\x1bPrint me\x1b\r\rprint file\rMemo\rquit\r");
    let out = run(&srv, &typed);
    assert!(out.contains("File is being converted to Interpress format... sending to printer... sent."), "{out}");
    let docs = srv.spool.documents(&printer, false).unwrap().into_iter().chain(srv.spool.documents(&printer, true).unwrap()).collect::<Vec<_>>();
    assert!(docs.iter().any(|d| d.name.starts_with("Memo")), "{docs:?}");
}

/// A terminal whose far end is an XModem program, fed from a script.
struct Wire {
    input: std::collections::VecDeque<u8>,
    sent: Vec<u8>,
}

impl Term for Wire {
    fn put(&mut self, s: &str) -> io::Result<()> {
        self.sent.extend_from_slice(s.as_bytes());
        Ok(())
    }
    fn key(&mut self) -> io::Result<u8> {
        self.input.pop_front().ok_or_else(|| io::ErrorKind::UnexpectedEof.into())
    }
    fn put_bytes(&mut self, b: &[u8]) -> io::Result<()> {
        self.sent.extend_from_slice(b);
        Ok(())
    }
    fn byte_within(&mut self, _wait: Duration) -> io::Result<Option<u8>> {
        Ok(self.input.pop_front())
    }
}

#[test]
fn xmodem_takes_crc_blocks_drops_a_repeated_one_and_ends_at_eot() {
    let srv = server("xmodem");
    let a = xmodem::block(1, b"hello", Check::Crc);
    let b = xmodem::block(2, &[7u8; 128], Check::Crc);
    let mut bad = b.clone();
    bad[10] ^= 1;
    let input: Vec<u8> = [a.clone(), a, bad, b, vec![xmodem::EOT]].concat();
    let mut w = Wire { input: input.into(), sent: Vec::new() };
    let got = {
        let mut its = Its::new(srv, &mut w);
        xmodem::receive(&mut its, Check::Crc, 1 << 20).unwrap()
    };
    assert_eq!(&got[..5], b"hello");
    assert_eq!(got.len(), 256);
    assert_eq!(w.sent, [b'C', xmodem::ACK, xmodem::ACK, xmodem::NAK, xmodem::ACK, xmodem::ACK]);
}

#[test]
fn xmodem_sends_checksum_blocks_when_the_receiver_asks_with_nak() {
    let srv = server("xsend");
    let input = vec![xmodem::NAK, xmodem::ACK, xmodem::NAK, xmodem::ACK, xmodem::ACK];
    let mut w = Wire { input: input.into(), sent: Vec::new() };
    {
        let mut its = Its::new(srv, &mut w);
        xmodem::send(&mut its, &[1u8; 200]).unwrap();
    }
    let one = xmodem::block(1, &[1u8; 128], Check::Sum);
    let two = xmodem::block(2, &[1u8; 72], Check::Sum);
    assert_eq!(w.sent, [one, two.clone(), two, vec![xmodem::EOT]].concat());
}

#[test]
fn crc16_matches_the_xmodem_check_value() {
    assert_eq!(xmodem::crc16(b"123456789"), 0x31c3);
}

#[test]
fn the_profile_goes_in_the_its_user_profiles_drawer_of_the_home_file_service() {
    let srv = server("drawer");
    let volume = srv.fs.volumes().unwrap()[0].name.clone();
    let fs = srv.fs.shares().first().map(|s| s.server.clone()).unwrap();
    srv.fs.add_drawer(&volume, super::profile::DRAWER, "Ann Admin:Drongo:Xerox", 0).unwrap();
    // The guide's access for the service's users.
    use crate::volumes::rights;
    srv.fs.set_access(&volume, super::profile::DRAWER, "*:Drongo:Xerox", rights::READ | rights::WRITE | rights::ADD).unwrap();
    let user = Name::new("John Smith", "Drongo", "Xerox");
    let mut data = vec![0u16];
    data.extend(crate::chs::name_item(&Name::parse(&fs, &Name::default())));
    srv.chs.set_item(&user, crate::chs::property::USER_DATA, &data).unwrap();
    run(&srv, "logon\rJohn Smith\rsecret\rset height\r\x0840\rlogoff\rquit\r");
    let file = srv.fs.drawer_dir(&volume, super::profile::DRAWER).join("John Smith!1");
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    assert!(text.contains("height=40"), "{text}");
    assert!(srv.its.profile("John Smith:Drongo:Xerox").get("height").is_none(), "not kept in the prefix as well");
    let out = run(&srv, "logon\rJohn Smith\rsecret\rset height\r\rquit\r");
    assert!(out.contains("Lines per page (2 to 200, or 0): 40"), "{out}");
    // Kept again without the right to remove files: written over.
    run(&srv, "logon\rJohn Smith\rsecret\rset height\r\x08\x0850\rlogoff\rquit\r");
    assert!(std::fs::read_to_string(&file).unwrap().contains("height=50"));
    let kept = std::fs::read_dir(file.parent().unwrap()).unwrap().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).count();
    assert_eq!(kept, 1);
    assert!(srv.its.profile("John Smith:Drongo:Xerox").get("height").is_none());
}

#[test]
fn a_users_file_commands_obey_the_access_lists_of_this_servers_own_drawers() {
    use crate::volumes::rights;
    let srv = server("access");
    let volume = srv.fs.volumes().unwrap()[0].name.clone();
    let at = volume.split(':').next().unwrap().to_string();
    srv.fs.add_drawer(&volume, "Payroll", "Ann Admin:Drongo:Xerox", 0).unwrap();
    for (member, _) in srv.fs.drawer(&volume, "Payroll").unwrap().unwrap().access {
        srv.fs.set_access(&volume, "Payroll", &member, 0).unwrap();
    }
    srv.fs.set_access(&volume, "Payroll", "Ann Admin:Drongo:Xerox", rights::ALL).unwrap();
    let dir = srv.fs.drawer_dir(&volume, "Payroll");
    std::fs::write(dir.join("Salaries"), b"all of them").unwrap();
    std::fs::create_dir(dir.join("Old")).unwrap();
    std::fs::write(dir.join("Old/1986"), b"those too").unwrap();

    let user = |name: &str| crate::exec::User { name: name.into(), admin: false, key: None };
    let reach = |name: &str| crate::exec::remote::resolve_for(&srv, Some(&user(name)), &format!("({at})Payroll")).unwrap();
    let refused = Err("Access rights insufficient.".to_string());

    let mut ann = reach("Ann Admin:Drongo:Xerox");
    let all = ann.entries().unwrap();
    let file = all.iter().find(|e| e.name == "Salaries").unwrap();
    let folder = all.iter().find(|e| e.is_dir).unwrap();
    assert_eq!(ann.read(file).unwrap(), b"all of them");

    let mut john = reach("John Smith:Drongo:Xerox");
    assert_eq!(john.entries().map(|_| ()), refused);
    assert_eq!(john.read(file).map(|_| ()), refused);
    assert_eq!(john.serialize(folder).map(|_| ()), refused);
    assert_eq!(john.delete(file), refused);
    assert_eq!(john.delete_dir(folder), refused);
    assert_eq!(john.make_dir("Mine", None), refused);
    assert_eq!(john.store_typed("Note", b"x", 0, None, None), refused);
    assert!(dir.join("Salaries").is_file() && dir.join("Old/1986").is_file() && !dir.join("Mine").exists() && !dir.join("Note").exists());

    // One who may only add can store there without being able to look.
    srv.fs.set_access(&volume, "Payroll", "John Smith:Drongo:Xerox", rights::ADD).unwrap();
    assert_eq!(reach("John Smith:Drongo:Xerox").store_typed("Note", b"x", 0, None, None), Ok(()));
    assert_eq!(ann.delete(file), Ok(()));
    assert_eq!(ann.delete_dir(folder), Ok(()));
    assert!(!dir.join("Salaries").exists() && !dir.join("Old").exists());
    drop((ann, john));
    assert!(srv.filing_activity.connections().is_empty(), "the sessions end with the commands");
}

#[test]
fn a_drawer_of_a_host_folder_keeps_the_folder_when_its_directory_is_deleted() {
    let srv = server("host-drawer");
    let volume = srv.fs.volumes().unwrap()[0].name.clone();
    let at = volume.split(':').next().unwrap().to_string();
    let host = std::env::temp_dir().join(format!("drongo-its-host-folder-{}", std::process::id()));
    std::fs::create_dir_all(&host).unwrap();
    std::fs::write(host.join("Kept"), b"kept").unwrap();
    srv.fs.add_host_drawer(&volume, "Archive", "", &host).unwrap();
    for by in [None, Some(crate::exec::User { name: "John Smith:Drongo:Xerox".into(), admin: false, key: None })] {
        let mut root = crate::exec::remote::resolve_for(&srv, by.as_ref(), &format!("({at})")).unwrap();
        let drawer = root.entries().unwrap().into_iter().find(|e| e.name == "Archive").unwrap();
        assert_eq!(root.delete_dir(&drawer), Err("Access rights insufficient.".into()));
    }
    assert!(host.join("Kept").is_file());
    let _ = std::fs::remove_dir_all(&host);
}

#[test]
fn an_answer_to_a_group_reaches_its_members() {
    let srv = server("answer-group");
    let crew = crate::chs::Name::new("Crew", "Drongo", "Xerox");
    srv.chs.create_object(&crew).unwrap();
    srv.chs.add_group(&crew, crate::chs::property::MEMBERS, &[crate::chs::Name::new("John Smith", "Drongo", "Xerox")]).unwrap();
    let h = crate::mail::format::Heading { originator: Some(crew.to_string()), to: vec!["Ann Admin:Drongo:Xerox".into()], subject: "Budget".into(), ..Default::default() };
    srv.mail.post_note(&crew.to_string(), &h, crate::mail::heading::MULTINATIONAL_NOTE, "Numbers?", &["Ann Admin:Drongo:Xerox".to_string()]).unwrap();
    let out = run(&srv, "logon\rAnn Admin\rboss\ranswer\r1\r\x08\x08\x08\x08\x08\x08\x08\x08\x08\rAttached.\x1b\r\rquit\r");
    assert!(out.contains("message sent."), "{out}");
    assert_eq!(srv.mail.deliveries("John Smith:Drongo:Xerox").unwrap().len(), 1);
}
