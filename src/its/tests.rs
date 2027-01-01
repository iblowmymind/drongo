use super::xmodem::{self, Check};
use super::Its;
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

fn drawer(srv: &Arc<Server>) -> String {
    format!("({})John Smith", srv.fs.shares()[0].server)
}

#[test]
fn a_command_is_completed_from_the_start_of_each_word_and_a_wrong_one_is_kept_to_mend() {
    let srv = server("commands");
    let out = run(&srv, "?\rlig\x08\x08\x08set h\r40\rset hight\x17height\r\rl\x08quit\r");
    assert!(out.contains("Type \"?\" and press RETURN to see the list of available commands.\n> ?\nPossible commands or options are: Help, Logon, Quit, Set Height, Set Width, \nSet Padding, Set Terminal, Set Flow Control\n> "), "{out}");
    assert!(out.contains("> lig\\g\\i\\lset height\nNumber of lines per page (2 - 200, 0 for infinity): 24 | 40\n"), "{out}");
    assert!(out.contains("> set hight(hight)height\nNumber of lines per page (2 - 200, 0 for infinity): 40\n"), "{out}");
    let out = run(&srv, "logoff\r\x17quit\r");
    assert!(out.contains("> logoff - This command or option is not available.\n Type \"?\" for help.\n> logoff"), "{out}");
}

#[test]
fn message_sets_take_words_ranges_and_lists_as_its_10_reads_them() {
    use super::mail::{msg, named, parse_set, Item};
    let msgs = [msg(Some("a"), true, false), msg(Some("b"), false, false), msg(None, false, true), msg(None, true, false), msg(Some("e"), false, false)];
    let p = |s: &str| parse_set(s).unwrap().into_iter().map(|i| named(i, &msgs, false)).collect::<Vec<_>>();
    assert_eq!(p("all"), [[1, 2, 3, 4, 5]]);
    assert_eq!(p("-,u"), [vec![3], vec![1, 2, 4, 5]]);
    assert_eq!(p("*, old,x"), [vec![2, 5], vec![1, 4], vec![4]]);
    assert_eq!(p("2to4,4to2,3,4to99"), [vec![2, 4], vec![4, 2], vec![3], vec![4, 5]]);
    assert_eq!(named(Item::Range(1, 5), &msgs, true), [3]);
    assert_eq!(parse_set("C,next"), Ok(vec![Item::Current, Item::Next]));
    assert_eq!(parse_set("1,zz"), Err(vec!["zz is an invalid message set.".into(), " Type \"?\" for help.".into()]));
    assert_eq!(parse_set(","), Err(vec![" - No message specified.".into()]));
    assert_eq!(parse_set(&"1,".repeat(21)), Err(vec![" - Too many message sets, only 20 allowed.".into()]));
}

#[test]
fn a_message_is_sent_listed_shown_and_deleted_at_logoff() {
    let srv = server("mail");
    let out = run(&srv, "logon\rJohn Smith\rsecret\rcreate m\rAnn Admin, Nobody\r\rLunch\rAt noon?\x1b\r\ry\rquit\r");
    assert!(out.contains("Your password: ******\nChecking your mailbox...Your mailbox is empty.\n> create message\nTo: Ann Admin, Nobody\nCopies: \nSubject: Lunch\nText (press ESC to terminate): At noon?\n(Display, Append, Edit, Help, or RETURN to Deliver): \nSend as (Xerox 860, Mail Note, Text): Mail Note\nParsing...sending...\nInvalid recipient(s) found.\nCould not find mailboxes for these name(s): Nobody\nDeliver anyway? (Y/N): y\n...retrying...sending...message sent.\n"), "{out}");
    let out = run(&srv, "logon\rAnn Admin\rboss\rdisplay m\rc\rdelete m\r\rlist m\rall\rquit\r?\ry\r");
    assert!(out.contains("Checking your mailbox...You have new mail.\n  1 *   "), "{out}");
    assert!(out.contains(" John Smith         Lunch (204)\n> display message\nMessage number(s): c\n1 is the current message.\n\nMessage 1:\nDate: "), "{out}");
    assert!(out.contains("\nTo: Ann Admin, Nobody\nFrom: John Smith\nSubject: Lunch\nAnswer to: John Smith\nNote: \nAt noon?\n> "), "{out}");
    assert!(out.contains("Message number(s): 1\nMessage 1 marked for deletion.\n> list mailbox\nMessage number(s): all\n  1  -  "), "{out}");
    assert!(out.contains("1 message will be deleted permanently.\nConfirm end of session? (Y/N): ?Type \"Y\" to end your session.  Type \"N\" \nto continue your session.\n"), "{out}");
    assert!(srv.mail.deliveries("Ann Admin:Drongo:Xerox").unwrap().is_empty(), "deleted at logoff");
}

#[test]
fn a_message_is_new_until_a_logon_lists_it_and_unread_until_it_is_shown() {
    let srv = server("new");
    run(&srv, "logon\rJohn Smith\rsecret\rcreate m\rAnn Admin\r\rLunch\rAt noon?\x1b\r\rquit\r");
    let told = |typed: &str| run(&srv, &format!("logon\rAnn Admin\rboss\r{typed}list m\rall\rquit\r"));
    let (first, second, third) = (told(""), told("display m\r1\r"), told(""));
    assert!(first.contains("...You have new mail.\n  1 *   "), "{first}");
    assert!(second.contains("...You have mail.\n> display"), "{second}");
    assert!(second.contains("Message number(s): all\n  1     "), "{second}");
    assert!(third.contains("...You have mail.\n> list"), "{third}");
    assert!(third.contains("Message number(s): all\n  1     "), "{third}");
}

#[test]
fn a_message_out_of_range_and_what_was_marked_are_told_on_one_line() {
    let srv = server("range");
    run(&srv, "logon\rJohn Smith\rsecret\rcreate m\rAnn Admin\r\rLunch\rAt noon?\x1b\r\rquit\r");
    let out = run(&srv, "logon\rAnn Admin\rboss\rdelete m\r9\rquit\r");
    assert!(out.contains("Failed: 9: message out of range.No messages were marked for deletion.\n"), "{out}");
}

#[test]
fn a_list_to_choose_from_is_shown_again_after_a_wrong_answer() {
    let srv = server("choice");
    let out = run(&srv, "set t\r999\r\x171\rquit\r");
    let first = out.split("> set terminal\n").nth(1).unwrap_or_else(|| panic!("{out}"));
    let title = first.lines().find(|l| !l.is_empty()).unwrap();
    assert_eq!(first.matches(title).count(), 2, "{out}");
}

#[test]
fn a_yes_or_no_answer_ends_with_the_character_it_has_no_room_for() {
    let srv = server("long-answer");
    let out = run(&srv, "logon\rJohn Smith\rsecret\rset flow\rset formatting options\rn\rquit\r");
    assert!(out.contains(": set formatting optio - Invalid option.\nType \"Y\", \"N\", or Control-C to cancel command.\n"), "{out}");
    assert!(!out.contains("maximum length"), "{out}");
}

#[test]
fn a_directory_made_again_is_another_version() {
    let srv = server("dirs");
    let at = drawer(&srv);
    let out = run(&srv, &format!("logon\rJohn Smith\rsecret\rset cu\r{at}\rcreate d\rNotes\rcreate d\rNotes\rlist d\r\rset cu\rNotes\rquit\r"));
    assert_eq!(out.matches("Notes has been created.\n").count(), 2, "{out}");
    assert!(out.contains("Directories:\n      Notes!1\n      Notes!2\n      \n> "), "{out}");
    assert!(out.contains("Current directory set to (Drongo:)John Smith!1/Notes!2\n"), "{out}");
}

#[test]
fn a_file_is_deleted_and_never_a_directory_of_its_name() {
    let srv = server("same-name");
    let at = drawer(&srv);
    let out = run(&srv, &format!("logon\rJohn Smith\rsecret\rset cu\r{at}\rcreate d\rPlan\rcreate f\rPlan\r\x1bText\x1b\r\rdelete f\rPlan\rlist d\r\rquit\r"));
    assert!(out.contains("Plan has been deleted.\n"), "{out}");
    assert!(out.contains("Directories:\n      Plan!1\n"), "{out}");
    assert!(!out.contains("      Plan!2\n"), "{out}");
}

#[test]
fn an_older_version_of_a_directory_is_not_taken_for_empty_because_the_newest_is() {
    let srv = server("older-directory");
    let at = drawer(&srv);
    let out = run(&srv, &format!("logon\rJohn Smith\rsecret\rset cu\r{at}\rcreate d\rNotes\rcreate f\rNotes/Plan\r\x1bText\x1b\r\rcreate d\rNotes\rdelete d\rNotes!1\rn\rdelete d\rNotes\rlist d\r\rquit\r"));
    assert_eq!(out.matches("Directory is not empty.  Proceed anyway? (Y/N): ").count(), 1, "{out}");
    assert!(out.contains("Directories:\n      Notes!1\n      \n"), "{out}");
}

#[test]
fn a_message_to_nobody_who_can_get_it_is_not_said_to_be_sent() {
    let srv = server("nobody");
    let out = run(&srv, "logon\rJohn Smith\rsecret\rcreate m\rNo One\r\rLunch\rAt noon?\x1b\r\ry\r\x03y\rquit\r");
    assert!(out.contains("Deliver anyway? (Y/N): "), "{out}");
    assert!(out.contains("There are no recipients of this message. Not sent.\n"), "{out}");
    assert!(!out.contains("message sent."), "{out}");
}

/// A terminal whose keys never stop.
struct Flood(usize);

impl Term for Flood {
    fn put(&mut self, _: &str) -> io::Result<()> {
        Ok(())
    }
    fn key(&mut self) -> io::Result<u8> {
        Ok(b'x')
    }
    fn key_within(&mut self, _: Duration) -> io::Result<Option<u8>> {
        self.0 = self.0.checked_sub(1).ok_or(io::ErrorKind::TimedOut)?;
        Ok(Some(b'x'))
    }
}

#[test]
fn keys_that_never_stop_do_not_hold_up_what_is_written() {
    let srv = server("flood");
    let mut t = Flood(100_000);
    let mut its = Its::new(srv, &mut t);
    for _ in 0..10 {
        assert!(its.say("a line").is_ok());
    }
}

#[test]
fn deletions_are_forgotten_where_the_session_is_cut_off() {
    let srv = server("cut");
    run(&srv, "logon\rJohn Smith\rsecret\rcreate m\rAnn Admin\r\rLunch\rAt noon?\x1b\r\rquit\r");
    run(&srv, "logon\rAnn Admin\rboss\rdelete m\r1\r");
    assert_eq!(srv.mail.deliveries("Ann Admin:Drongo:Xerox").unwrap().len(), 1);
}

#[test]
fn an_answer_goes_where_the_message_asks_with_what_it_answers() {
    let srv = server("answer");
    run(&srv, "logon\rJohn Smith\rsecret\rcreate m\rAnn Admin\r\rBudget\rNumbers?\x1b\r\rquit\r");
    let out = run(&srv, "logon\rAnn Admin\rboss\ranswer\r1\r\rAttached.\x1b\r\rquit\r");
    assert!(out.contains("Copies: Ann Admin\n"), "{out}");
    let got = srv.mail.deliveries("John Smith:Drongo:Xerox").unwrap();
    assert_eq!(got.len(), 1);
    let h = crate::mail::format::Heading::decode(&srv.mail.part(&got[0].message, 0).unwrap());
    assert_eq!((h.subject.as_str(), h.originator.as_deref()), ("Re: Budget", Some("Ann Admin:Drongo:Xerox")));
    let out = run(&srv, "logon\rJohn Smith\rsecret\rdisplay m\r1\rquit\r");
    assert!(out.contains("Copies: Ann Admin\nFrom: Ann Admin\nSubject: Re: Budget\nAnswer to: Ann Admin\nIn reply to: John Smith's message of "), "{out}");
}

#[test]
fn a_message_is_sent_as_an_860_document_or_text_and_forwarded_with_its_heading() {
    use crate::mail::heading;
    let srv = server("formats");
    run(&srv, "logon\rJohn Smith\rsecret\rcreate m\rAnn Admin\r\rDoc\rOne.\r\rTwo.\x1b\rx\rcreate m\rAnn Admin\r\rPlain\rThree.\x1b\rt\rquit\r");
    let kinds: Vec<Vec<u32>> = srv.mail.deliveries("Ann Admin:Drongo:Xerox").unwrap().iter().map(|d| d.message.parts.iter().map(|p| p.0).collect()).collect();
    assert_eq!(kinds, [[heading::HEADING_PART, 0x15], [heading::HEADING_PART, 2]]);
    let out = run(&srv, "logon\rAnn Admin\rboss\rset h\r0\rforward\r1to2\rJohn Smith\r\rSee these.\x1bd\r\r\rquit\r");
    assert!(out.contains("Subject: Forwarding: Doc\nTo: John Smith\nFrom: Ann Admin\nAnswer to: Ann Admin\nText: \nSee these.\n\n------------------\nDate: "), "{out}");
    assert!(out.contains("Subject: Doc\nAnswer to: John Smith\nContent:\n\n\nOne.\n\nTwo.\n\n------------------\nDate: "), "{out}");
    assert!(out.contains("Content:\n\n\nThree.\n\n(Display"), "{out}");
}

#[test]
fn ctrl_c_at_the_deliver_menu_asks_before_the_message_is_dropped() {
    let srv = server("cancel");
    let out = run(&srv, "logon\rJohn Smith\rsecret\rcreate m\r\r\r\rText\x1b\r\x03n\r\x03y\rquit\r");
    assert!(out.contains("No subject specified, cannot deliver.\nNo recipients specified, cannot deliver.\nPlease edit or type Control-C to cancel.\n(Display"), "{out}");
    assert!(out.contains("Cancel command without delivering message? (Y/N): n\n(Display, Append, Edit, Help, or RETURN to Deliver): \nCancel command without delivering message? (Y/N): y Cancelled.\n> quit"), "{out}");
}

#[test]
fn a_note_too_long_for_mail_is_offered_as_a_document() {
    let srv = server("long");
    let out = run(&srv, &format!("logon\rJohn Smith\rsecret\rset h\r0\rcreate m\rAnn Admin\r\rLong\r{}\x1b\r\r\rx\rquit\r", "word ".repeat(1601)));
    assert!(out.contains("Message is 5 characters too long to send as a mail note.\n"), "{out}");
    assert!(out.contains("Send as (Xerox 860, Mail Note, Text): Mail Note\n(Display"), "{out}");
    assert!(out.contains("Mail Note | xerox 860\nParsing...sending...message sent.\n"), "{out}");
}

#[test]
fn files_are_made_listed_shown_copied_and_deleted_in_the_current_directory() {
    let srv = server("files");
    let at = drawer(&srv);
    let out = run(
        &srv,
        &format!("logon\rJohn Smith\rsecret\rset cu\r{at}\rcreate d\rNotes\rset cu\rNotes\rcreate f\rPlan\ra note\x1bFirst line\rSecond\x1b\r\rlist d\r\rdisplay f\rPlan\rcopy f\rPlan\rPlan Copy\rlist f\rPlan Copy\rdelete f\rPlan\rlist d\r\rdisplay f\rPlan\rquit\r"),
    );
    assert!(out.contains("Notes has been created.\n"), "{out}");
    assert!(out.contains("Current directory set to (Drongo:)John Smith!1/Notes!1\n"), "{out}");
    assert!(out.contains("Note (press ESC to terminate): a note\nContent (press ESC to terminate): First line\nSecond\n(Display, Append, Edit, Store): Store\nStore file as a (Text, Xerox 860) file: Text\nPlan has been created.\n"), "{out}");
    assert!(out.contains("Files:\n      Plan!1\n      \n> "), "{out}");
    assert!(out.contains("Note: \na note\n\n\nContent: \nFirst line\nSecond\n"), "{out}");
    assert!(out.contains("Plan has been copied to Plan Copy\n"), "{out}");
    assert!(out.contains("File Name: Plan Copy!1\nFile Type: Text\nContent Size: 17 Bytes\n"), "{out}");
    assert!(out.contains("Plan has been deleted.\n"), "{out}");
    assert!(out.contains("Files:\n      Plan Copy!1\n"), "{out}");
    assert!(out.ends_with("Good-bye.\n"), "{out}");
}

#[test]
fn the_profile_is_kept_between_sessions() {
    let srv = server("profile");
    run(&srv, "logon\rJohn Smith\rsecret\rset width\r60\rset flow\ry\ry\r2400\rquit\r");
    let p = srv.its.profile("John Smith:Drongo:Xerox").unwrap();
    assert_eq!((p.width, p.flow, p.delay), (60, true, (12, 1)));
}

#[test]
fn a_text_file_is_printed_with_the_printing_and_formatting_options() {
    let srv = server("print");
    let printer = srv.spool.printers().unwrap()[0].name.clone();
    let at = drawer(&srv);
    let out = run(&srv, &format!("logon\rJohn Smith\rsecret\rset pri\rNo Such\r{printer}\rHello\rs\r2\r3\r4\ry\rset fo\rh\rj\rpi\rset cu\r{at}\rcreate f\rMemo\r\x1bPrint me\x1b\r\rprint f\rMemo\rquit\r"));
    assert!(out.contains("Printer Name: No Such\nThe printer name specified could not be verified.\nPrinter Name: "), "{out}");
    assert!(out.contains("Starting at: 1 | 2\n Ending at: 32767 | 3\nCopies to be printed: 1 | 4\nPaper size set to: U.S. Letter\nTwo Sided Copying (Y/N): y\n"), "{out}");
    assert!(out.contains("File is being converted to interpress format..sending to printer..sent.\n"), "{out}");
    let docs = srv.spool.documents(&printer, false).unwrap().into_iter().chain(srv.spool.documents(&printer, true).unwrap()).collect::<Vec<_>>();
    let d = docs.iter().find(|d| d.name.starts_with("Memo")).unwrap_or_else(|| panic!("{docs:?}"));
    assert_eq!((d.copies, d.options.pages, d.options.message.as_str(), d.options.two_sided), (Some(4), Some((2, 3)), "Hello", Some(true)));
    let p = srv.its.profile("John Smith:Drongo:Xerox").unwrap();
    assert_eq!((p.vertical, p.justify, p.font), (false, true, 3));
}

#[test]
fn text_is_laid_out_as_the_formatting_options_say() {
    use super::print::{lay_out, typing};
    use super::Profile;
    let words = "alpha beta gamma delta ".repeat(8);
    let p = Profile { justify: false, auto_return: false, ..Profile::default() };
    let plain = lay_out(&format!("{words}\nshort\u{c}\tnext page"), &p);
    assert_eq!(plain.len(), 2);
    assert_eq!(plain[0].iter().map(|l| l[0].1.trim_end().to_string()).collect::<Vec<_>>(), [words.trim_end(), "short"]);
    assert_eq!(plain[1][0], [(0, "       next page".to_string())]);
    // Elite: 12 characters to the inch, so 78 on a Letter line.
    let broken = lay_out(&words, &Profile { auto_return: true, ..p.clone() });
    assert!(broken[0].iter().all(|l| l[0].1.len() <= 78 && !l[0].1.ends_with("alph")), "{broken:?}");
    let spread = lay_out(&words, &Profile { justify: true, ..p.clone() });
    let (x, last) = spread[0][0].last().unwrap();
    assert_eq!(x + 60 * last.len() as i32, typing(&p).line_width(), "the last word ends at the margin");
    assert_eq!(lay_out(&"x\n".repeat(55), &p).len(), 2, "54 lines to a page");
    assert_eq!(lay_out(&"\u{c}".repeat(100_000), &p).len(), 32767, "no more pages than can be asked for");
}

#[test]
fn a_file_from_the_terminal_is_printed_without_the_transfers_filler() {
    let srv = server("print-local");
    let printer = srv.spool.printers().unwrap()[0].name.clone();
    let typed = format!("logon\rJohn Smith\rsecret\rset pri\r{printer}\r\r\r\rn\rprint l\rt\r");
    let block = xmodem::block(1, b"From my computer\r\n", Check::Sum);
    let mut w = Wire { input: [typed.as_bytes(), &block, &[xmodem::EOT], b"\rquit\r"].concat().into(), sent: Vec::new() };
    {
        let mut its = Its::new(srv.clone(), &mut w);
        let _ = its.session();
    }
    let out = String::from_utf8_lossy(&w.sent).into_owned();
    assert!(out.contains("Ready to transfer file, start sender."), "{out}");
    assert!(out.contains("File transferred.\nFile is being converted to interpress format..sending to printer..sent.\n"), "{out}");
}

#[test]
fn logoff_leaves_the_terminal_for_another_session_and_quit_disconnects() {
    let srv = server("again");
    assert!(srv.its.trace(1));
    let mut t = Script::typing("logon\rJohn Smith\rsecret\rlogoff\rquit\r");
    super::run(srv.clone(), &mut t);
    assert_eq!(t.out.matches("Interactive Terminal Service ").count(), 2, "{}", t.out);
    let told: Vec<String> = srv.its.take_trace(1).iter().map(|l| l.split_once(" Session ").unwrap().1.to_string()).collect();
    assert_eq!(told, ["0 created.", "0 John Smith:Drongo:Xerox logged on.", "0 John Smith:Drongo:Xerox logged off.", "0 John Smith:Drongo:Xerox ended.", "0 created.", "0 ended."]);
    assert!(srv.its.sessions().is_empty());
}

/// What an Executive or ITS makes of a refusal.
fn told<T>(r: Result<T, crate::exec::remote::Why>) -> Result<(), String> {
    r.map(|_| ()).map_err(String::from)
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
    run(&srv, "logon\rJohn Smith\rsecret\rset height\r40\rlogoff\rquit\r");
    let file = srv.fs.drawer_dir(&volume, super::profile::DRAWER).join("John Smith%3ADrongo%3AXerox!1");
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    assert_eq!(super::Profile::parse(&text).height, 40, "{text}");
    assert!(srv.its.profile("John Smith:Drongo:Xerox").is_none(), "not kept in the prefix as well");
    let out = run(&srv, "logon\rJohn Smith\rsecret\rset height\r\rquit\r");
    assert!(out.contains("Number of lines per page (2 - 200, 0 for infinity): 40\n"), "{out}");
    // Kept again without the right to remove files: written over.
    run(&srv, "logon\rJohn Smith\rsecret\rset height\r50\rlogoff\rquit\r");
    assert_eq!(super::Profile::parse(&std::fs::read_to_string(&file).unwrap()).height, 50);
    let kept = std::fs::read_dir(file.parent().unwrap()).unwrap().flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).count();
    assert_eq!(kept, 1);
    assert!(srv.its.profile("John Smith:Drongo:Xerox").is_none());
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
    assert_eq!(told(john.entries()), refused);
    assert_eq!(told(john.read(file)), refused);
    assert_eq!(told(john.serialize(folder)), refused);
    assert_eq!(told(john.delete(file)), refused);
    assert_eq!(told(john.delete_dir(folder)), refused);
    assert_eq!(told(john.make_dir("Mine", None)), refused);
    assert_eq!(told(john.store_typed("Note", b"x", 0, None, None)), refused);
    assert!(dir.join("Salaries").is_file() && dir.join("Old/1986").is_file() && !dir.join("Mine").exists() && !dir.join("Note").exists());

    // One who may only add can store there without being able to look.
    srv.fs.set_access(&volume, "Payroll", "John Smith:Drongo:Xerox", rights::ADD).unwrap();
    assert!(reach("John Smith:Drongo:Xerox").store_typed("Note", b"x", 0, None, None).is_ok());
    assert!(ann.delete(file).is_ok());
    assert!(ann.delete_dir(folder).is_ok());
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
        assert_eq!(told(root.delete_dir(&drawer)), Err("Access rights insufficient.".into()));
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
    let out = run(&srv, "logon\rAnn Admin\rboss\ranswer\r1\r\rAttached.\x1b\r\rquit\r");
    assert!(out.contains("message sent."), "{out}");
    assert_eq!(srv.mail.deliveries("John Smith:Drongo:Xerox").unwrap().len(), 1);
}
