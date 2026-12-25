use super::call::Connection;
use super::http::{self, Bad};
use super::sessions::{Guesses, Sessions, IDLE_HEADER};
use super::*;
use std::io::{Read, Write};
use std::net::IpAddr;

/// Says what it was asked, and with what body.
struct Echo;

impl App for Echo {
    fn answer(&self, req: &mut Request) -> io::Result<Answer> {
        let body = match req.whole(100)? {
            Ok(b) => b,
            Err(bad) => return Ok(Answer::refusal(bad.status(), bad.status().1)),
        };
        Ok(Answer::new(Status::OK, "text/plain", format!("{} {} {}", req.head.method, req.head.path, String::from_utf8_lossy(&body)).into_bytes()))
    }
}

fn echo() -> Listening {
    serve("test", TcpListener::bind("127.0.0.1:0").unwrap(), Arc::new(Echo)).unwrap()
}

/// All that comes back for `request` until the server closes.
fn raw(at: SocketAddr, request: &str) -> String {
    let mut c = TcpStream::connect(at).unwrap();
    c.write_all(request.as_bytes()).unwrap();
    let mut out = String::new();
    c.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn a_connection_carries_one_request_after_another() {
    let l = echo();
    let out = raw(l.addr, "POST /a HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\nhiGET /b HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
    assert!(out.contains("POST /a hi") && out.ends_with("GET /b "), "{out}");
}

#[test]
fn a_request_sent_by_a_page_of_another_origin_is_refused() {
    let l = echo();
    let ask = |origin: &str| raw(l.addr, &format!("POST /a HTTP/1.1\r\nHost: drongo:3337\r\nOrigin: {origin}\r\nConnection: close\r\n\r\n"));
    assert!(ask("http://drongo:3337").starts_with("HTTP/1.1 200 "));
    assert!(ask("https://drongo:3337").starts_with("HTTP/1.1 200 "), "through a proxy with TLS");
    for other in ["http://drongo:3338", "http://elsewhere", "null"] {
        assert!(ask(other).starts_with("HTTP/1.1 403 "), "{other}");
    }
}

#[test]
fn a_dropped_app_frees_its_address() {
    let l = echo();
    let at = l.addr;
    drop(l);
    TcpListener::bind(at).unwrap();
}

#[test]
fn a_call_to_another_server_is_answered_on_the_connection_it_keeps() {
    let l = echo();
    let mut c = Connection::default();
    for body in ["one", "two"] {
        let a = c.post(&l.addr.to_string(), "/rpc", &[], body.as_bytes(), Duration::from_secs(5)).unwrap();
        assert_eq!((a.status, String::from_utf8(a.body).unwrap()), (200, format!("POST /rpc {body}")));
    }
}

#[test]
fn requests_are_read_within_their_bounds_whatever_arrives() {
    let read = |b: &[u8]| http::read(&mut BufReader::new(b)).map_err(|e| e.kind());
    let head = read(b"POST /rpc HTTP/1.1\r\nCookie: a=1; b=2\r\nContent-Length: 2\r\n\r\n{}").unwrap().unwrap().unwrap();
    assert_eq!((head.method.as_str(), head.path.as_str(), head.cookie("b"), head.cookie("c")), ("POST", "/rpc", Some("2"), None));
    assert!(matches!(read(b""), Ok(Ok(None))));
    let bad = |b: &[u8]| read(b).unwrap().err();
    assert_eq!(bad(format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(http::MAX_HEAD)).as_bytes()), Some(Bad::HeadTooLarge));
    assert_eq!(bad(b"POST /rpc HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n"), Some(Bad::LengthRequired));
    assert_eq!(bad(b"GARBAGE\r\n\r\n"), Some(Bad::Malformed));
    let l = echo();
    let out = raw(l.addr, "POST /rpc HTTP/1.1\r\nHost: x\r\nContent-Length: 99999999\r\nConnection: close\r\n\r\n");
    assert!(out.starts_with("HTTP/1.1 413 "), "{out}");
    let alphabet = b"GETPOST /rpc HTTP/1.1\r\n:Content-Length 0123456789\xff";
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    for _ in 0..2000 {
        let mut b = Vec::new();
        for _ in 0..seed % 200 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            b.push(alphabet[(seed % alphabet.len() as u64) as usize]);
        }
        let _ = read(&b);
        seed = seed.wrapping_add(1);
    }
}

fn head(cookie: &str, more: &str) -> http::Head {
    http::read(&mut BufReader::new(format!("POST /rpc HTTP/1.1\r\nCookie: {cookie}\r\n{more}\r\n").as_bytes())).unwrap().unwrap().unwrap()
}

#[test]
fn a_session_is_its_cookie_alone_and_ends_for_good() {
    let s = Sessions::new("app");
    let secret = s.open("Ada", "127.0.0.1".into()).unwrap();
    let mine = head(&format!("other=1; app={secret}"), "");
    let id = s.of(&mine).unwrap().id;
    assert_eq!(s.of(&mine).unwrap().person, "Ada");
    assert!(s.of(&head(&format!("other={secret}"), "")).is_none(), "another app's cookie");
    assert!(s.of(&head(&format!("app={}0", &secret[1..]), "")).is_none());
    let set = s.set_cookie(&mine, &secret);
    assert!(set.contains("; HttpOnly; SameSite=Strict") && !set.contains("Secure"), "{set}");
    let encrypted = head("", "Host: a\r\nOrigin: https://a\r\n");
    assert!(s.set_cookie(&encrypted, &secret).ends_with("; Secure"));
    assert!(s.end(id) && !s.end(id));
    assert!(s.of(&mine).is_none());
}

#[test]
fn a_page_nobody_has_touched_for_half_a_day_is_logged_off() {
    let s = Sessions::new("app");
    let secret = s.open((), String::new()).unwrap();
    let idle = |seconds: u32| s.of(&head(&format!("app={secret}"), &format!("{IDLE_HEADER}: {seconds}\r\n"))).is_some();
    assert!(idle(0) && idle(11 * 3600));
    assert!(!idle(12 * 3600));
    assert!(!idle(0), "and stays so");
}

#[test]
fn guessing_passwords_gets_slower_for_that_computer_alone() {
    let g = Guesses::default();
    let (one, other): (IpAddr, IpAddr) = ("10.0.0.1".parse().unwrap(), "10.0.0.2".parse().unwrap());
    for _ in 0..2 {
        g.wrong(one);
        assert_eq!(g.wait(one), None);
    }
    for _ in 0..4 {
        g.wrong(one);
    }
    assert!(g.wait(one).unwrap() > Duration::from_secs(4));
    for _ in 0..60 {
        g.wrong(one);
    }
    assert!(g.wait(one).unwrap() <= Duration::from_secs(60));
    assert_eq!(g.wait(other), None);
    g.right(one);
    assert_eq!(g.wait(one), None);
}
