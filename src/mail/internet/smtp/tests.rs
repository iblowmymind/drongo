use super::*;

/// A server that says these lines, whatever it hears.
pub struct Script {
    says: io::Cursor<Vec<u8>>,
    pub heard: Vec<u8>,
}

impl Read for Script {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.says.read(b)
    }
}

impl Write for Script {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.heard.write(b)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn script(says: &str) -> Client<Script> {
    Client::new(Script { says: io::Cursor::new(says.as_bytes().to_vec()), heard: Vec::new() })
}

pub fn heard(c: Client<Script>) -> String {
    String::from_utf8(c.line.into_inner().heard).unwrap()
}

/// `last` comes when only the end is missing: what fails before it can go
/// again, and what fails after it may have gone.
#[test]
fn a_message_may_have_gone_only_after_its_last_line_was_begun() {
    let send = |says: &str, last: io::Result<()>| {
        let mut c = script(says);
        let r = c.send(b"Hi\r\n", || last);
        (r, heard(c))
    };
    let (r, h) = send("354 Go\r\n250 Mine\r\n", Ok(()));
    assert!(r.is_ok());
    assert_eq!(h, "DATA\r\nHi\r\n.\r\n");
    let (r, h) = send("354 Go\r\n", Err(io::Error::other("the disk is full")));
    assert!(matches!(r, Err(Failure::NotSent(_))));
    assert_eq!(h, "DATA\r\nHi\r\n", "without its end it does not go");
    assert!(matches!(send("", Ok(())).0, Err(Failure::NotSent(_))));
    assert!(matches!(send("354 Go\r\n", Ok(())).0, Err(Failure::Unsure(_))));
    assert!(matches!(send("354 Go\r\nwhat\r\n", Ok(())).0, Err(Failure::Unsure(_))));
    assert!(matches!(send("354 Go\r\n451 Later\r\n", Ok(())).0, Err(Failure::Refused(a)) if a.for_now()));
    assert!(matches!(send("354 Go\r\n552 No\r\n", Ok(())).0, Err(Failure::Refused(a)) if !a.for_now()));
}

#[test]
fn a_line_in_a_message_cannot_pass_for_its_end_or_a_command() {
    let mut c = script("354 Go\r\n250 Mine\r\n");
    c.send(b"a\n.\nRSET\r\n..b\r\n.", || Ok(())).unwrap();
    assert_eq!(heard(c), "DATA\r\na\r\n..\r\nRSET\r\n...b\r\n..\r\n.\r\n");
    for bad in ["a@b.c>\r\nRCPT TO:<x@y.z", "a@b.c\n"] {
        let mut c = script("250 Ok\r\n250 Ok\r\n");
        assert!(matches!(c.offer("me@example.com", &[bad.to_string()]), Err(Failure::NotSent(_))));
        assert_eq!(heard(c), "MAIL FROM:<me@example.com>\r\n");
    }
}

#[test]
fn an_answer_of_many_lines_is_one_and_a_strange_one_is_refused() {
    let a = script("250-First\r\n250-Second\r\n250 Last\r\n").answer().unwrap();
    assert_eq!(a, Answer { code: 250, text: "First Second Last".into() });
    assert!(script("hello\r\n").answer().is_err());
    assert!(script(&"250-x\r\n".repeat(MAX_LINES + 1)).answer().is_err());
    assert!(script(&"2".repeat(10_000)).answer().is_err());
}
