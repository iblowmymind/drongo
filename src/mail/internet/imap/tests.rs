use super::*;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// A message at a provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub uid: u32,
    pub raw: Vec<u8>,
    pub came: i64,
    pub flags: Vec<&'static str>,
}

/// A provider's Inbox, which knows the commands Drongo may use and panics
/// at any other.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Provider {
    pub validity: u32,
    pub mail: Vec<Kept>,
    pub said: Vec<String>,
    /// The messages it says it can't give.
    pub broken: Vec<u32>,
}

/// 1996-07-17, noon.
pub const NOON: i64 = 837_604_800;

pub fn letter(n: u32, more: &str) -> Vec<u8> {
    format!("Message-ID: <{n}@example.org>\r\nDate: Wed, 17 Jul 1996 12:00:00 +0000\r\nFrom: Ann <ann@example.org>\r\nTo: tom@example.com\r\nSubject: Letter {n}\r\n{more}\r\nText {n}\r\n").into_bytes()
}

impl Provider {
    /// One with letters numbered from 1.
    pub fn with(n: u32) -> Arc<Mutex<Provider>> {
        let mut p = Provider { validity: 7, ..Provider::default() };
        (1..=n).for_each(|n| p.receive(n, letter(n, "")));
        Arc::new(Mutex::new(p))
    }

    pub fn receive(&mut self, uid: u32, raw: Vec<u8>) {
        self.mail.push(Kept { uid, raw, came: NOON, flags: Vec::new() });
    }

    pub fn next(&self) -> u32 {
        self.mail.iter().map(|k| k.uid).max().unwrap_or(0) + 1
    }

    fn telling(raw: &[u8]) -> Vec<u8> {
        let text = String::from_utf8_lossy(raw).into_owned();
        let head = text.split("\r\n\r\n").next().unwrap_or_default();
        let wanted = |l: &&str| ["message-id:", "date:", "from:", "subject:"].iter().any(|f| l.to_ascii_lowercase().starts_with(f));
        let mut out: String = head.split("\r\n").filter(wanted).map(|l| format!("{l}\r\n")).collect();
        out.push_str("\r\n");
        out.into_bytes()
    }

    fn answer(&mut self, open: &mut Option<Open>, line: &str) -> Vec<u8> {
        let (tag, c) = line.split_once(' ').unwrap_or((line, ""));
        self.said.push(c.to_string());
        let mut out = Vec::new();
        if c == "EXAMINE INBOX" || c == "SELECT INBOX" {
            *open = Some(if c.starts_with('E') { Open::ReadOnly } else { Open::ToMark });
            out.extend(format!("* {} EXISTS\r\n* OK [UIDVALIDITY {}] Fine\r\n* OK [UIDNEXT {}] Next\r\n", self.mail.len(), self.validity, self.next()).bytes());
        } else if let Some(from) = c.strip_prefix("UID SEARCH UID ").and_then(|c| c.strip_suffix(":*")) {
            let from: u32 = from.parse().unwrap();
            let last = self.mail.iter().map(|k| k.uid).max();
            let found: Vec<String> = self.mail.iter().filter(|k| k.uid >= from || Some(k.uid) == last).map(|k| k.uid.to_string()).collect();
            out.extend(format!("* SEARCH {}\r\n", found.join(" ")).bytes());
        } else if c.starts_with("UID SEARCH SINCE ") {
            let found: Vec<String> = self.mail.iter().map(|k| k.uid.to_string()).collect();
            out.extend(format!("* SEARCH {}\r\n", found.join(" ")).bytes());
        } else if let Some(rest) = c.strip_prefix("UID FETCH ") {
            let (uid, what) = rest.split_once(' ').unwrap();
            let uid: u32 = uid.parse().unwrap();
            let whole = match what {
                "(UID BODY.PEEK[])" => true,
                "(UID INTERNALDATE RFC822.SIZE BODY.PEEK[HEADER.FIELDS (MESSAGE-ID DATE FROM SUBJECT)])" => false,
                _ => panic!("Drongo must not say {c}"),
            };
            if whole && self.broken.contains(&uid) {
                return format!("{tag} NO [SERVERBUG] Can't\r\n").into_bytes();
            }
            if let Some(k) = self.mail.iter().find(|k| k.uid == uid) {
                let (words, data) = if whole {
                    ("BODY[]".to_string(), k.raw.clone())
                } else {
                    let d = Day::of(k.came);
                    let date = format!("{:2}-{}-{} {:02}:00:00 +0000", d.day, MONTHS[d.month as usize - 1], d.year, k.came / 3600 % 24);
                    (format!("INTERNALDATE \"{date}\" RFC822.SIZE {} BODY[HEADER.FIELDS (MESSAGE-ID DATE FROM SUBJECT)]", k.raw.len()), Self::telling(&k.raw))
                };
                out.extend(format!("* 1 FETCH (UID {uid} {words} {{{}}}\r\n", data.len()).bytes());
                out.extend(data);
                out.extend(b")\r\n");
            }
        } else if let Some(rest) = c.strip_prefix("UID STORE ") {
            assert_eq!(*open, Some(Open::ToMark));
            let (uid, what) = rest.split_once(' ').unwrap();
            let flag = match what {
                "+FLAGS.SILENT (\\Seen)" => "\\Seen",
                "+FLAGS.SILENT (\\Answered)" => "\\Answered",
                _ => panic!("Drongo must not say {c}"),
            };
            let uid: u32 = uid.parse().unwrap();
            if let Some(k) = self.mail.iter_mut().find(|k| k.uid == uid).filter(|k| !k.flags.contains(&flag)) {
                k.flags.push(flag);
            }
        } else if c != "LOGOUT" {
            panic!("Drongo must not say {c}");
        }
        out.extend(format!("{tag} OK Done\r\n").bytes());
        out
    }
}

/// A connection to a provider, which can break after some bytes.
pub struct Wire {
    at: Arc<Mutex<Provider>>,
    typed: Vec<u8>,
    answers: VecDeque<u8>,
    open: Option<Open>,
    left: usize,
}

pub fn connect(at: &Arc<Mutex<Provider>>, breaks_after: usize) -> Client<Wire> {
    let w = Wire { at: at.clone(), typed: Vec::new(), answers: b"* OK Hello\r\n".to_vec().into(), open: None, left: usize::MAX };
    let mut c = Client::greet(w).unwrap();
    c.line.get_mut().left = breaks_after;
    c
}

impl Read for Wire {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = b.len().min(self.left).min(self.answers.len());
        for (to, from) in b.iter_mut().zip(self.answers.drain(..n)) {
            *to = from;
        }
        self.left -= n;
        Ok(n)
    }
}

impl Write for Wire {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.typed.extend(b);
        while let Some(end) = self.typed.windows(2).position(|w| w == b"\r\n") {
            let line: Vec<u8> = self.typed.drain(..end + 2).collect();
            let line = String::from_utf8(line[..end].to_vec()).unwrap();
            let answer = self.at.lock().unwrap().answer(&mut self.open, &line);
            self.answers.extend(answer);
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Every command there is, in full.  Whoever adds one has to add it here,
/// and it must not be able to remove, move or change mail.
#[test]
fn nothing_that_can_be_said_to_a_provider_deletes_moves_or_adds_mail() {
    let every = |c: Command| match c {
        Command::LogOn => "AUTHENTICATE PLAIN",
        Command::Inbox(Open::ReadOnly) => "EXAMINE INBOX",
        Command::Inbox(Open::ToMark) => "SELECT INBOX",
        Command::SearchFrom(_) => "UID SEARCH UID 5:*",
        Command::SearchSince(_) => "UID SEARCH SINCE 9-Feb-2026",
        Command::Look(_) => "UID FETCH 5 (UID INTERNALDATE RFC822.SIZE BODY.PEEK[HEADER.FIELDS (MESSAGE-ID DATE FROM SUBJECT)])",
        Command::Fetch(_) => "UID FETCH 5 (UID BODY.PEEK[])",
        Command::Mark(_, Flag::Seen) => "UID STORE 5 +FLAGS.SILENT (\\Seen)",
        Command::Mark(_, Flag::Answered) => "UID STORE 5 +FLAGS.SILENT (\\Answered)",
        Command::LogOut => "LOGOUT",
    };
    let day = Day { year: 2026, month: 2, day: 9 };
    let all = [
        Command::LogOn,
        Command::Inbox(Open::ReadOnly),
        Command::Inbox(Open::ToMark),
        Command::SearchFrom(5),
        Command::SearchSince(day),
        Command::Look(5),
        Command::Fetch(5),
        Command::Mark(5, Flag::Seen),
        Command::Mark(5, Flag::Answered),
        Command::LogOut,
    ];
    for c in all {
        assert_eq!(c.to_string(), every(c));
        let said = c.to_string().to_ascii_uppercase();
        for never in ["DELETE", "EXPUNGE", "CLOSE", "MOVE", "COPY", "APPEND", "RENAME", "CREATE", "X-GM", "-FLAGS", " FLAGS"] {
            assert!(!said.contains(never), "{said} has {never}");
        }
    }
}

/// A line that breaks off, or an answer that makes no sense, is a failure
/// and not an empty answer.
#[test]
fn an_answer_that_breaks_off_anywhere_is_a_failure() {
    let p = Provider::with(1);
    let whole = {
        let mut c = connect(&p, usize::MAX);
        let got = c.fetch(1).unwrap().unwrap();
        assert_eq!(got, letter(1, ""));
        got.len() + 40
    };
    for n in 0..whole {
        assert!(matches!(connect(&p, n).fetch(1), Err(Failure::Line(_) | Failure::Confused)), "{n}");
    }
}

fn read(answer: &str) -> Client<crate::mail::internet::Heard> {
    Client::greet(crate::mail::internet::Heard::saying(format!("* OK Hi\r\n{answer}").as_bytes())).unwrap()
}

/// Flags of others, brackets, quotes and literals, as Gmail and Dovecot
/// send them.
#[test]
fn an_answer_is_read_whatever_order_and_form_it_has() {
    let line = Line { text: b"* 12 FETCH (FLAGS (\\Seen $X) BODY[HEADER.FIELDS (DATE)] \0 UID 5 X \"a \\\"b\\\\\")".to_vec(), literals: vec![b"Date: x".to_vec()] };
    let v = values(&line).unwrap();
    let Some(Value::List(items)) = v.last() else { panic!("{v:?}") };
    assert_eq!(item(items, "uid").and_then(Value::number), Some(5));
    assert_eq!(body(items), Some(b"Date: x".to_vec()));
    assert_eq!(item(items, "X"), Some(&Value::Text(b"a \"b\\".to_vec())));
    assert_eq!(internal_date("17-Jul-1996 02:44:25 -0700"), Some(NOON - 12 * 3600 + 9 * 3600 + 44 * 60 + 25));
    assert_eq!(internal_date("17-Foo-1996 02:44:25 -0700"), None);
    assert_eq!(literal(b"* 1 FETCH (BODY[] {12}"), Some((18, 12)));
    assert_eq!(literal(b"no {} here"), None);
}

/// A line without end, too many literals and lists without end don't take
/// the server down.
#[test]
fn an_answer_too_large_or_too_deep_is_refused() {
    let line = |text: String| Line { text: text.into_bytes(), literals: Vec::new() };
    assert_eq!(values(&line("(".repeat(100_000))), None);
    assert_eq!(values(&line("(a".into())), None);
    let mut c = read(&format!("* X {{{}}}\r\n", MAX_LITERAL + 1));
    assert!(matches!(c.read(), Err(Failure::Confused)));
    let mut c = read(&"x".repeat(MAX_LINE + 10));
    assert!(matches!(c.read(), Err(Failure::Confused)));
}
