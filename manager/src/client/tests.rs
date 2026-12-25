use super::*;
use std::io::Cursor;
use std::net::TcpListener;

#[test]
fn a_response_is_read_by_content_length_or_by_chunks() {
    let mut r = Cursor::new(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhello".to_vec());
    let got = read_response(&mut r).unwrap();
    assert_eq!((got.status, got.body.as_slice(), got.close), (200, &b"hello"[..], false));
    let mut r = Cursor::new(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n3\r\nabc\r\n2;x\r\nde\r\n0\r\n\r\n".to_vec());
    let got = read_response(&mut r).unwrap();
    assert_eq!((got.body.as_slice(), got.close), (&b"abcde"[..], true));
}

#[test]
fn an_answer_too_long_or_malformed_is_refused_not_read() {
    let big = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", MAX_BODY + 1);
    assert!(read_response(&mut Cursor::new(big.into_bytes())).is_err());
    assert!(read_response(&mut Cursor::new(b"SSH-2.0-OpenSSH\r\n\r\n".to_vec())).is_err());
    let long_line = format!("HTTP/1.1 200 OK\r\nX: {}\r\n\r\n", "a".repeat(MAX_LINE + 10));
    assert!(read_response(&mut Cursor::new(long_line.into_bytes())).is_err());
    let many = format!("HTTP/1.1 200 OK\r\n{}\r\n", "X: y\r\n".repeat(MAX_HEADERS + 2));
    assert!(read_response(&mut Cursor::new(many.into_bytes())).is_err());
}

/// A server that answers each request with `answers` in turn, closing
/// the connection after each when `close`.
fn fake(answers: Vec<String>, close: bool) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        let mut answers = answers.into_iter();
        for conn in l.incoming().flatten() {
            let mut r = BufReader::new(conn.try_clone().unwrap());
            let mut w = conn;
            loop {
                let mut len = 0;
                while let Ok(h) = line(&mut r) {
                    if h.is_empty() {
                        break;
                    }
                    if let Some(v) = h.strip_prefix("Content-Length: ") {
                        len = v.parse().unwrap();
                    }
                }
                let mut body = vec![0; len];
                if r.read_exact(&mut body).is_err() {
                    break;
                }
                let Some(a) = answers.next() else { return };
                let _ = w.write_all(a.as_bytes());
                if close {
                    break;
                }
            }
        }
    });
    addr
}

fn ok(body: &str) -> String {
    format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len())
}

#[test]
fn batch_answers_come_back_in_call_order_whatever_order_the_server_sends() {
    let addr = fake(vec![ok(r#"[{"jsonrpc":"2.0","id":2,"error":{"code":-32003,"message":"needs admin"}},{"jsonrpc":"2.0","id":1,"result":5}]"#)], false);
    let mut c = Client::new(Endpoint { address: addr, token: "t".into() });
    let got = c.batch(&[("a", json!({})), ("b", json!({}))]).unwrap();
    assert_eq!(got[0], Ok(json!(5)));
    assert_eq!(got[1], Err(Error::Fault(Fault { kind: FaultKind::Forbidden, message: "needs admin".into(), field: None })));
}

#[test]
fn an_unknown_token_and_a_closed_port_are_told_apart() {
    let addr = fake(vec!["HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n".into()], false);
    let mut c = Client::new(Endpoint { address: addr, token: "t".into() });
    assert_eq!(c.call("x", json!({})), Err(Error::Unauthorized));
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    let mut c = Client::new(Endpoint { address: closed, token: "t".into() });
    assert!(matches!(c.call("x", json!({})), Err(Error::Unreachable(_))));
}

#[test]
fn a_connection_the_server_closed_is_opened_again_for_the_next_call() {
    let addr = fake(vec![ok(r#"{"jsonrpc":"2.0","id":1,"result":1}"#), ok(r#"{"jsonrpc":"2.0","id":2,"result":2}"#)], true);
    let mut c = Client::new(Endpoint { address: addr, token: "t".into() });
    assert_eq!(c.batch(&[("a", json!({}))]).map(|_| ()), Err(Error::Protocol("a batch was answered with one result".into())));
    assert_eq!(c.call("b", json!({})), Ok(json!(2)));
}

#[test]
fn a_server_not_set_up_and_a_refused_field_are_named_in_the_fault() {
    let addr = fake(
        vec![
            ok(r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32004,"message":"not set up"}}"#),
            ok(r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32602,"message":"no such network number","data":{"field":"network","reason":"x"}}}"#),
        ],
        false,
    );
    let mut c = Client::new(Endpoint { address: addr, token: "t".into() });
    assert!(matches!(c.call("system.methods", json!({})), Err(Error::Fault(Fault { kind: FaultKind::NotSetUp, .. }))));
    let Err(Error::Fault(f)) = c.call("genesis.run", json!({})) else { panic!("a fault") };
    assert_eq!((f.kind, f.field.as_deref()), (FaultKind::InvalidParams, Some("network")));
}

#[test]
fn a_request_that_takes_too_long_is_not_sent_twice_and_its_late_answer_is_no_ones() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = l.local_addr().unwrap().to_string();
    let (asked_tx, asked) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for conn in l.incoming().flatten() {
            let asked = asked_tx.clone();
            std::thread::spawn(move || {
                let mut r = BufReader::new(conn.try_clone().unwrap());
                let mut w = conn;
                loop {
                    let mut len = 0;
                    while let Some(h) = line(&mut r).ok().filter(|h| !h.is_empty()) {
                        len = h.strip_prefix("Content-Length: ").map_or(len, |v| v.parse().unwrap());
                    }
                    let mut body = vec![0; len];
                    if len == 0 || r.read_exact(&mut body).is_err() {
                        return;
                    }
                    let body = String::from_utf8(body).unwrap();
                    asked.send(body.clone()).unwrap();
                    if body == "slow" {
                        std::thread::sleep(Duration::from_millis(400));
                    }
                    let _ = w.write_all(ok(&body).as_bytes());
                }
            });
        }
    });
    let mut c = Client::new(Endpoint { address, token: "t".into() });
    assert_eq!(c.post("first", ANSWER), Ok(b"first".to_vec()));
    assert!(matches!(c.post("slow", Duration::from_millis(100)), Err(Error::Unreachable(_))));
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(c.post("next", ANSWER), Ok(b"next".to_vec()));
    assert_eq!(asked.try_iter().collect::<Vec<_>>(), ["first", "slow", "next"]);
}
