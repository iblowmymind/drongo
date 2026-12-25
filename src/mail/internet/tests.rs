use super::*;
use std::io::{self, Cursor, Read, Write};

/// A server that says one thing and hears nothing.
pub struct Heard(Cursor<Vec<u8>>);

impl Heard {
    pub fn saying(b: &[u8]) -> Heard {
        Heard(Cursor::new(b.to_vec()))
    }
}

impl Read for Heard {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.0.read(b)
    }
}

impl Write for Heard {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Plain;

impl incoming::Names for Plain {
    fn name(&mut self, address: &str) -> String {
        format!("{address}:{DOMAIN}:{DOMAIN}")
    }
}

/// Make a message of any bytes.
pub fn made_of(b: &[u8]) {
    let made = incoming::make(b, "Tom:Dunnock:Xerox", &mut Plain);
    assert!(!made.parts.is_empty());
}

#[test]
fn an_address_is_one_mail_can_go_to_and_nothing_that_ends_a_line() {
    for good in ["joe@example.com", "j.o-e+x@mail.example.co.uk", "o'neil@example.org"] {
        assert!(is_address(good), "{good}");
    }
    for bad in ["", "joe", "@example.com", "joe@localhost", "joe@example..com", "joe@-x.com", "a b@example.com", "joe@example.com\r\nX: y", "joe>@example.com", ".joe@example.com", "jo\u{e9}@example.com"] {
        assert!(!is_address(bad), "{bad}");
    }
    assert_eq!(Server::parse("mail.Example.org:1143", 993), Some(Server::new("mail.example.org", 1143)));
    assert_eq!(Server::parse("mail.example.org", 993), Some(Server::new("mail.example.org", 993)));
    for bad in ["", "a b", "x:0", "x:99999", "x/y"] {
        assert_eq!(Server::parse(bad, 993), None, "{bad}");
    }
}

/// Google shows an app password in four groups of letters.
#[test]
fn an_app_password_is_taken_with_its_blanks_and_the_address_is_the_name() {
    let l = Link { address: " tom@gmail.com ".into(), login: String::new(), password: "abcd efgh ijkl mnop".into(), at: provider("tom@gmail.com").unwrap(), days: 0 };
    let l = l.tidy().ok().unwrap();
    assert_eq!((l.address.as_str(), l.login.as_str(), l.password.as_str()), ("tom@gmail.com", "tom@gmail.com", "abcdefghijklmnop"));
    assert!(matches!(Link { days: MAX_DAYS + 1, ..l.clone() }.tidy(), Err(Wrong::Days)));
    assert!(matches!(Link { password: String::new(), ..l }.tidy(), Err(Wrong::Login)));
}

#[test]
fn a_message_is_told_by_its_fields_in_whatever_order_and_folds() {
    let a = telling(b"Message-ID: <1@x>\r\nSubject: A\r\n long one\r\n\r\n");
    assert_eq!(a, telling(b"SUBJECT:  A\r\n\tlong one\r\nMessage-Id: <1@x>\r\n\r\n"));
    assert_ne!(a, telling(b"Message-ID: <1@x>\r\nSubject: Another\r\n\r\n"), "a program that uses one ID for all");
}

#[test]
fn a_conversation_is_told_by_its_subject_without_what_replies_add() {
    assert_eq!(bare(" Re: RE: Fwd: Lunch"), "Lunch");
    assert_eq!(bare("Regarding lunch"), "Regarding lunch");
}
