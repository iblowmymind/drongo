use super::*;
use crate::prefix::profile::{NETWORK, SERVER};
use crate::prefix::Prefix;
use crate::server::Server;

/// 20-Dec-26 10:00:00 UTC.
const T0: i64 = 1_797_760_800;

/// A server log in memory, and the watchers' callbacks, which it keeps
/// and answers with `answer`.
struct Fake {
    w: Arc<Watchers>,
    lines: Mutex<Vec<Line>>,
    calls: Mutex<Vec<(Addr, Vec<u8>)>>,
    answer: Mutex<Result<bool, CallFailed>>,
    senders: Mutex<Vec<Sender>>,
    /// The time the next line is written at.
    now: Mutex<i64>,
}

impl Fake {
    fn new() -> Arc<Fake> {
        Arc::new(Fake { w: Arc::default(), lines: Mutex::default(), calls: Mutex::default(), answer: Mutex::new(Ok(false)), senders: Mutex::default(), now: Mutex::new(T0) })
    }

    fn served(self: &Arc<Fake>) -> Served {
        Served { watchers: self.w.clone(), host: self.clone() }
    }

    fn messages(&self, source: &str) -> Vec<String> {
        self.lines.lock().unwrap().iter().filter(|l| l.source == source).map(|l| l.message.clone()).collect()
    }

    fn sender(&self) -> Sender {
        self.senders.lock().unwrap().pop().expect("a sender was started")
    }

    /// The callbacks so far, read: (to, id, evenBytes, caughtUp, text).
    fn called(&self) -> Vec<(Addr, u32, bool, bool, Vec<u8>)> {
        self.calls.lock().unwrap().iter().map(|(to, a)| {
            let mut r = Reader::new(a);
            let (id, even, caught_up) = (r.long().unwrap(), r.bool().unwrap(), r.bool().unwrap());
            let mut text: Vec<u8> = r.words().unwrap().iter().flat_map(|w| w.to_be_bytes()).collect();
            if !even {
                text.pop();
            }
            assert!(r.rest().is_empty());
            (*to, id, even, caught_up, text)
        }).collect()
    }
}

impl Host for Fake {
    fn lines_after(&self, after: i64, limit: usize) -> Option<Vec<Line>> {
        Some(self.lines.lock().unwrap().iter().filter(|l| l.id > after).take(limit).cloned().collect())
    }
    fn last_id(&self) -> i64 {
        self.lines.lock().unwrap().last().map_or(0, |l| l.id)
    }
    fn newest(&self, source: &str, limit: usize) -> Vec<Line> {
        let v: Vec<Line> = self.lines.lock().unwrap().iter().filter(|l| l.source == source).cloned().collect();
        v[v.len().saturating_sub(limit)..].to_vec()
    }
    fn log(&self, source: &str, message: &str) {
        if self.w.keeps(source) {
            let mut lines = self.lines.lock().unwrap();
            let id = lines.len() as i64 + 1;
            let time = *self.now.lock().unwrap();
            lines.push(Line { id, time, source: source.into(), message: message.into() });
            drop(lines);
            self.w.written();
        }
    }
    fn utc_offset(&self) -> i64 {
        0
    }
    fn call_back(&self, to: Addr, args: &[u8]) -> Result<bool, CallFailed> {
        self.calls.lock().unwrap().push((to, args.to_vec()));
        *self.answer.lock().unwrap()
    }
    fn start(&self, sender: Sender) {
        self.senders.lock().unwrap().push(sender);
    }
}

fn ws(last: u8) -> Addr {
    Addr { net: [0, 0, 0, 1], host: [2, 0, 0, 0, 0, last], socket: 0x8001 }
}

const CH: u16 = 1;
const CH_SOURCE: &str = "Clearinghouse Service";

fn auth(w: &mut Writer) -> &mut Writer {
    w.word(0).words(&[]).words(&[])
}

fn start_args(log: u16, kind: u16, pages: u16) -> Vec<u8> {
    auth(&mut Writer::default()).word(log).word(kind).word(pages).done()
}

fn logging_args(log: u16, on: bool) -> Vec<u8> {
    auth(&mut Writer::default()).word(log).bool(on).done()
}

fn returned(o: Outcome) -> Vec<u8> {
    match o {
        Outcome::Return(r) => r,
        other => panic!("not a return: {other:?}"),
    }
}

/// StartWatcher from `from`: [status, id].
fn start(s: &Served, from: Addr, log: u16, kind: u16, pages: u16, mail: bool) -> (u16, u32) {
    let r = returned(call(s, Some(from), Shift::NONE, mail, 1, START_WATCHER, &start_args(log, kind, pages)));
    assert_eq!(r.len(), 6, "an enumeration and a LONG");
    let mut r = Reader::new(&r);
    (r.word().unwrap(), r.long().unwrap())
}

fn stop(s: &Served, from: Addr, kind: u16, id: u32) {
    assert_eq!(call(s, Some(from), Shift::NONE, false, 1, STOP_WATCHER, &Writer::default().word(kind).long(id).done()), Outcome::Return(Vec::new()), "no results");
}

fn words(r: &[u8]) -> Vec<u16> {
    r.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect()
}

#[test]
fn versions_0_and_1_take_procedures_1_to_6_and_charscallback_is_refused_here() {
    let f = Fake::new();
    let s = f.served();
    assert_eq!(call(&s, Some(ws(1)), Shift::NONE, false, 2, CHECK_MY_ADDR, &[]), Outcome::Reject(Reject::NoSuchVersion { low: 0, high: 1 }));
    for p in [0, 7, 8] {
        assert_eq!(call(&s, Some(ws(1)), Shift::NONE, false, 1, p, &[]), Outcome::Reject(Reject::NoSuchProcedure), "procedure {p}");
    }
    assert_eq!(call(&s, Some(ws(1)), Shift::NONE, false, 0, CHECK_MY_ADDR, &[]), Outcome::Return(vec![0, 0, 0, 0]), "version 0 is the same");
    let back = chars_args(7, b"hi", true);
    assert_eq!(call(&s, Some(ws(1)), Shift::NONE, false, 1, CHARS_CALL_BACK, &back), Outcome::Abort { error: NOT_WATCHING, args: Vec::new() }, "a server that watches nothing: remote error 0");
}

#[test]
fn startwatcher_answers_one_watcher_for_a_host_log_and_kind() {
    let f = Fake::new();
    let s = f.served();
    let (status, id) = start(&s, ws(1), CH, TEXT, 0, false);
    assert_eq!((status, id != 0), (DONE, true));
    assert_eq!(start(&s, Addr { socket: 0x9000, ..ws(1) }, CH, TEXT, 0, false), (DONE, id), "the same host on another connection: the same watcher");
    let other_host = start(&s, ws(2), CH, TEXT, 0, false);
    let other_log = start(&s, ws(1), 2, TEXT, 0, false);
    let other_kind = start(&s, ws(1), CH, CHARACTERS, 0, false);
    let ids = [id, other_host.1, other_log.1, other_kind.1];
    assert!(ids.iter().enumerate().all(|(i, a)| ids[i + 1..].iter().all(|b| a != b)), "four watchers: {ids:?}");
    assert_eq!(f.w.list().len(), 4);
}

#[test]
fn startwatcher_answers_5_for_a_log_that_is_not_here() {
    let f = Fake::new();
    let s = f.served();
    assert_eq!(start(&s, ws(1), 3, TEXT, 0, true), (NO_SUCH_LOG, 0), "MGW: the Mail Gateway's lines are the Mail Service's");
    assert_eq!(start(&s, ws(1), 4, CHARACTERS, 0, true).0, NO_SUCH_LOG);
    assert_eq!(start(&s, ws(1), MAIL_LOG, TEXT, 0, false).0, NO_SUCH_LOG, "no Mail Service, no MS log");
    assert_eq!(start(&s, ws(1), MAIL_LOG, TEXT, 0, true).0, DONE);
    assert_eq!(start(&s, ws(1), EVERY_LOG, TEXT, 0, true).0, NO_SUCH_LOG, "every log only for characters");
    assert_eq!(start(&s, ws(1), EVERY_LOG, CHARACTERS, 0, true).0, DONE);
    assert_eq!(f.w.list().len(), 2, "only the two that were here");
    assert_eq!(call(&s, Some(ws(1)), Shift::NONE, true, 1, START_WATCHER, &start_args(1, 0, 0)[..10]), Outcome::Reject(Reject::InvalidArguments), "without pages");
}

#[test]
fn a_text_watcher_writes_obsv_started_in_its_log_and_a_character_watcher_does_not() {
    let f = Fake::new();
    let s = f.served();
    start(&s, ws(1), 2, TEXT, 0, false);
    assert_eq!(f.messages("Authentication"), [STARTED]);
    assert_eq!(f.senders.lock().unwrap().len(), 1, "its sender started");
    start(&s, ws(1), 2, CHARACTERS, 0, false);
    start(&s, ws(1), 2, TEXT, 0, false);
    assert_eq!(f.messages("Authentication"), [STARTED], "nothing for characters, nor asking again");
    assert_eq!(f.senders.lock().unwrap().len(), 1);
}

#[test]
fn checkmyaddr_says_whether_the_calling_host_has_a_character_watcher_and_one_of_another_kind() {
    let f = Fake::new();
    let s = f.served();
    let check = |from| returned(call(&s, Some(from), Shift::NONE, false, 1, CHECK_MY_ADDR, &[]));
    assert_eq!(check(ws(1)), [0, 0, 0, 0]);
    start(&s, ws(1), CH, TEXT, 0, false);
    assert_eq!(check(ws(1)), [0, 0, 0, 1], "text: the second");
    start(&s, ws(1), EVERY_LOG, CHARACTERS, 0, false);
    assert_eq!(check(ws(1)), [0, 1, 0, 1]);
    assert_eq!(check(Addr { net: [0, 0, 0, 9], socket: 5, ..ws(1) }), [0, 1, 0, 1], "by host alone");
    assert_eq!(check(ws(2)), [0, 0, 0, 0], "another host's");
}

#[test]
fn stopwatcher_takes_the_calling_hosts_watcher_of_that_kind_and_id() {
    let f = Fake::new();
    let s = f.served();
    let (_, id) = start(&s, ws(1), CH, TEXT, 0, false);
    stop(&s, ws(2), TEXT, id);
    stop(&s, ws(1), CHARACTERS, id);
    stop(&s, ws(1), TEXT, id + 1);
    assert_eq!(f.w.list().len(), 1, "not another host's, kind's or id's");
    assert_eq!(f.messages(CH_SOURCE), [STARTED]);
    stop(&s, ws(1), TEXT, id);
    assert!(f.w.list().is_empty());
    assert_eq!(f.messages(CH_SOURCE), [STARTED, STOPPED]);
    stop(&s, ws(1), TEXT, id);
    assert_eq!(f.messages(CH_SOURCE), [STARTED, STOPPED], "nothing said for one not there");
    let (_, chars) = start(&s, ws(1), CH, CHARACTERS, 0, false);
    stop(&s, ws(1), CHARACTERS, chars);
    assert!(f.w.list().is_empty());
    assert_eq!(f.messages(CH_SOURCE).len(), 2, "a character watcher writes nothing");
    assert_eq!(call(&s, Some(ws(1)), Shift::NONE, false, 1, STOP_WATCHER, &[0, 0, 0, 1]), Outcome::Reject(Reject::InvalidArguments));
}

#[test]
fn checklogging_and_setlogging_turn_a_logs_lines_off_and_on() {
    let f = Fake::new();
    let s = f.served();
    let check = |log| words(&returned(call(&s, Some(ws(1)), Shift::NONE, false, 1, CHECK_LOGGING, &logging_args(log, false))));
    let set = |log, on| words(&returned(call(&s, Some(ws(1)), Shift::NONE, false, 1, SET_LOGGING, &logging_args(log, on))));
    assert_eq!(check(CH), [DONE, 1, 0], "on when the server starts");
    assert_eq!(set(CH, false), [DONE, 0, 0]);
    assert_eq!(check(CH), [DONE, 0, 0]);
    assert!(!f.w.keeps(CH_SOURCE));
    f.log(CH_SOURCE, "not kept");
    f.log("Authentication", "kept");
    f.log("Server", "kept too");
    assert_eq!(f.messages(CH_SOURCE), Vec::<String>::new());
    assert_eq!(check(2), [DONE, 1, 0], "the other logs stay on");
    assert_eq!(set(CH, true), [DONE, 0, 0]);
    f.log(CH_SOURCE, "kept again");
    assert_eq!(f.messages(CH_SOURCE), ["kept again"]);
    for log in [MAIL_LOG, 3, EVERY_LOG] {
        assert_eq!(check(log), [NO_SUCH_LOG, 0, 0], "log {log}");
        assert_eq!(set(log, false), [NO_SUCH_LOG, 0, 0], "log {log}");
    }
    assert!(f.w.keeps("Mail Service"), "a log not here is not turned off");
    // Services 11.2 describes these arguments as 8 words.
    let eight = auth(&mut Writer::default()).word(CH).bool(false).word(0).done();
    assert_eq!(words(&returned(call(&s, Some(ws(1)), Shift::NONE, false, 1, SET_LOGGING, &eight))), [DONE, 0, 0]);
    assert!(!f.w.keeps(CH_SOURCE));
    let short = auth(&mut Writer::default()).word(CH).done();
    assert_eq!(call(&s, Some(ws(1)), Shift::NONE, false, 1, SET_LOGGING, &short), Outcome::Reject(Reject::InvalidArguments), "SetLogging needs its BOOLEAN");
    assert_eq!(words(&returned(call(&s, Some(ws(1)), Shift::NONE, false, 1, CHECK_LOGGING, &short))), [DONE, 0, 0], "CheckLogging does not");
}

fn line(id: i64, time: i64, source: &str, message: &str) -> Line {
    Line { id, time, source: source.into(), message: message.into() }
}

#[test]
fn the_text_is_the_log_as_services_writes_its_file() {
    let lines = [
        line(1, T0, CH_SOURCE, "Hello"),
        line(2, T0 + 1, "Server", "another service's"),
        line(3, T0 + 3661, CH_SOURCE, "Hi"),
        line(4, T0 + 14 * 3600 + 5, CH_SOURCE, "two\nlines\u{ac}"),
    ];
    let mut date = None;
    let text = render(&lines, CH_SOURCE, &mut date, 0);
    let mut want = Vec::new();
    want.extend_from_slice(b"\xff20-Dec-26 \r");
    want.extend_from_slice(b"10:00:00  Hello\r");
    want.extend_from_slice(b"11:01:01  Hi \r");
    want.extend_from_slice(b"\xff21-Dec-26 \r");
    want.extend_from_slice(b"00:00:05  two\rlines  \r");
    assert_eq!(String::from_utf8_lossy(&text), String::from_utf8_lossy(&want));
    assert_eq!(text, want);
    assert!(text.split_inclusive(|&b| b == b'\r').all(|l| l.len() % 2 == 0), "each line with its CR is a whole number of words");
    assert_eq!(date.as_deref(), Some("21-Dec-26 "));
    let more = render(&[line(5, T0 + 14 * 3600 + 6, CH_SOURCE, "x")], CH_SOURCE, &mut date, 0);
    assert_eq!(more, b"00:00:06  x\r", "the same day: no date line");
    assert_eq!(render(&[line(6, T0, CH_SOURCE, "x")], CH_SOURCE, &mut None, 3 * 3600)[1..10], *b"20-Dec-26", "local time");
    assert_eq!(render(&[line(6, T0, CH_SOURCE, "x")], CH_SOURCE, &mut None, 3 * 3600)[12..20], *b"13:00:00");
}

#[test]
fn charscallbacks_arguments_are_the_id_whether_the_bytes_are_even_whether_caught_up_and_the_text() {
    assert_eq!(words(&chars_args(0x0001_0002, b"abc", true)), [1, 2, 0, 1, 2, 0x6162, 0x6300]);
    assert_eq!(words(&chars_args(3, b"ab", false)), [0, 3, 1, 0, 1, 0x6162]);
}

#[test]
fn a_text_watcher_is_called_back_with_its_logs_new_lines() {
    let f = Fake::new();
    let s = f.served();
    f.log(CH_SOURCE, "before");
    let (_, id) = start(&s, ws(1), CH, TEXT, 0, false);
    let mut sender = f.sender();
    f.log("Server", "not this log");
    f.log(CH_SOURCE, "after");
    assert_eq!(sender.round(), Round::Sent);
    let calls = f.called();
    assert_eq!(calls.len(), 1);
    let (to, got, even, caught_up, text) = &calls[0];
    assert_eq!((*to, *got, *even, *caught_up), (ws(1), id, true, true), "the caller's address, its id; the text reaches the end");
    assert_eq!(String::from_utf8_lossy(text), format!("10:00:00  {STARTED}\r10:00:00  after\r"), "from Obsv. started; the same day as the last line: no date line");
    assert_eq!(sender.round(), Round::Sent);
    assert_eq!(f.called().len(), 1, "nothing new: no call");
}

#[test]
fn text_goes_in_pieces_of_a_page_and_only_the_last_is_caught_up() {
    let f = Fake::new();
    let s = f.served();
    start(&s, ws(1), CH, TEXT, 0, false);
    let mut sender = f.sender();
    for i in 0..60 {
        f.log(CH_SOURCE, &format!("line {i:03}"));
    }
    for _ in 0..3 {
        f.log("Server", "x");
    }
    let mut all = Vec::new();
    assert_eq!(sender.round(), Round::Sent);
    let calls = f.called();
    assert!(calls.len() >= 3);
    for (i, (_, _, _, caught_up, text)) in calls.iter().enumerate() {
        let last = i == calls.len() - 1;
        assert_eq!(*caught_up, last, "call {i}");
        assert!(text.len() == PAGE || last && text.len() <= PAGE, "call {i}: {} bytes", text.len());
        all.extend_from_slice(text);
    }
    let lines = f.lines.lock().unwrap().clone();
    assert_eq!(all, render(&lines, CH_SOURCE, &mut None, 0), "all of it, from Obsv. started, in order");
}

#[test]
fn a_watcher_that_answers_to_stop_or_does_not_answer_goes() {
    for answer in [Ok(true), Err(CallFailed)] {
        let f = Fake::new();
        let s = f.served();
        start(&s, ws(1), CH, TEXT, 0, false);
        let mut sender = f.sender();
        *f.answer.lock().unwrap() = answer;
        assert_eq!(sender.round(), Round::Gone, "{answer:?}");
        assert!(f.w.list().is_empty(), "{answer:?}");
        assert_eq!(f.messages(CH_SOURCE), [STARTED, STOPPED], "{answer:?}");
        assert_eq!(f.called().len(), 1);
    }
}

#[test]
fn a_stopped_watcher_is_not_called() {
    let f = Fake::new();
    let s = f.served();
    let (_, id) = start(&s, ws(1), CH, TEXT, 0, false);
    let mut sender = f.sender();
    stop(&s, ws(1), TEXT, id);
    assert_eq!(sender.round(), Round::Gone);
    assert!(f.called().is_empty());
    assert_eq!(f.messages(CH_SOURCE), [STARTED, STOPPED], "said once");
}

#[test]
fn pages_send_the_end_of_the_log_from_before_the_watcher_started() {
    let f = Fake::new();
    let s = f.served();
    for i in 0..100 {
        f.log(CH_SOURCE, &format!("old line {i:03}"));
    }
    *f.now.lock().unwrap() = T0 + 86_400;
    for i in 0..100 {
        f.log(CH_SOURCE, &format!("new line {i:03}"));
    }
    start(&s, ws(1), CH, TEXT, 1, false);
    let mut sender = f.sender();
    assert_eq!(sender.round(), Round::Sent);
    let text: Vec<u8> = f.called().into_iter().flat_map(|c| c.4).collect();
    let shown = String::from_utf8_lossy(&text).replace('\u{fffd}', "#");
    assert!(shown.starts_with("#21-Dec-26 \r10:00:00  new line "), "a whole line after its date line: {shown:?}");
    assert!(shown.ends_with(&format!("10:00:00  {STARTED}\r")), "{shown:?}");
    let before = text.len() - format!("10:00:00  {STARTED}\r").len();
    assert!(before - 12 <= PAGE && before > PAGE - 20, "about a page from before: {before} bytes");

    let f = Fake::new();
    let s = f.served();
    f.log(CH_SOURCE, "old");
    start(&s, ws(1), CH, TEXT, 120, false);
    let mut sender = f.sender();
    sender.round();
    let text = f.called().into_iter().flat_map(|c| c.4).collect::<Vec<u8>>();
    assert_eq!(text, b"\xff20-Dec-26 \r10:00:00  old\r10:00:00  Obsv. started\r", "a short log is sent whole");
}

#[test]
fn a_running_sender_sends_when_the_log_is_written() {
    let f = Fake::new();
    let s = f.served();
    start(&s, ws(1), CH, TEXT, 0, false);
    let sender = f.sender();
    let t = std::thread::spawn(move || sender.run());
    let wait_for = |n: usize| {
        let start = std::time::Instant::now();
        while f.called().len() < n {
            assert!(start.elapsed() < Duration::from_secs(10), "no callback {n} in 10 seconds (it looks every {LOOK_EVERY:?})");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    wait_for(1);
    f.log(CH_SOURCE, "written");
    wait_for(2);
    assert!(f.called()[1].4.ends_with(b"written\r"));
    *f.answer.lock().unwrap() = Ok(true);
    f.log(CH_SOURCE, "last");
    let start = std::time::Instant::now();
    while !t.is_finished() {
        assert!(start.elapsed() < Duration::from_secs(10), "the sender did not stop when the watcher said so");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(f.w.list().is_empty(), "it stopped when the watcher said so");
}

#[test]
fn a_watcher_without_version_1_is_called_with_version_0() {
    use crate::xns::client::Reply;
    let mut asked = Vec::new();
    let r = by_version(|v| {
        asked.push(v);
        Ok(if v == 1 { Reply::Reject { reason: 1, args: vec![0, 0, 0, 0] } } else { Reply::Return { results: vec![0, 1], bulk: None } })
    });
    assert_eq!((r, asked), (Ok(true), vec![1, 0]));
    let mut asked = Vec::new();
    let r = by_version(|v| {
        asked.push(v);
        Ok(Reply::Return { results: vec![0, 0], bulk: None })
    });
    assert_eq!((r, asked), (Ok(false), vec![1]), "version 1 answered");
    assert_eq!(by_version(|_| Ok(Reply::Abort { error: 0, args: Vec::new() })), Err(CallFailed), "a remote error");
    assert_eq!(by_version(|_| Ok(Reply::Reject { reason: 2, args: Vec::new() })), Err(CallFailed), "another reject");
    assert_eq!(by_version(|_| Ok(Reply::Reject { reason: 1, args: vec![0, 1, 0, 1] })), Err(CallFailed), "no version at all");
    assert_eq!(by_version(|_| Err(crate::xns::client::Error::NoAnswer)), Err(CallFailed));
    assert_eq!(by_version(|_| Ok(Reply::Return { results: Vec::new(), bulk: None })), Err(CallFailed), "no BOOLEAN");
}

fn server(tag: &str, processor: &str, hub: Option<&str>) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-logwatch-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    match hub {
        Some(addr) => {
            p.set(NETWORK, "Attachment", "Join NetHub").unwrap();
            p.set(NETWORK, "NetHub Address", addr).unwrap();
        }
        None => p.set(NETWORK, "NetHub Address", "127.0.0.1:0").unwrap(),
    }
    p.set(SERVER, "Network Number", "1").unwrap();
    p.set(SERVER, "Processor Number", processor).unwrap();
    Server::start(p).unwrap()
}

fn log_has(s: &Server, source: &str, message: &str) -> bool {
    let c = s.prefix.config.lock();
    c.query_row("SELECT COUNT(*) FROM log WHERE source = ?1 AND message = ?2", rusqlite::params![source, message], |r| r.get::<_, i64>(0)).unwrap_or(0) > 0
}

#[test]
fn a_server_calls_its_watcher_back_at_the_callers_courier_socket() {
    let a = server("a", "00-00-AA-00-00-3A", None);
    let attachment = a.attachment();
    let hub = attachment.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap();
    let b = server("b", "00-00-AA-00-00-3B", Some(hub));
    b.traces.start(crate::trace::COURIER).unwrap();

    // B starts watching A's Clearinghouse log from its own connection.
    let mut c = crate::xns::client::Courier::open(&b.client, a.courier_address()).unwrap();
    let reply = c.call(PROGRAM, 1, START_WATCHER, &start_args(CH, TEXT, 0), None).unwrap();
    c.close();
    let crate::xns::client::Reply::Return { results, .. } = reply else { panic!("{reply:?}") };
    assert_eq!(&results[..2], [0, 0], "started");
    assert_eq!(a.logwatch.list().len(), 1);
    assert_ne!(a.logwatch.list()[0].1, [0; 6]);

    // A calls B back with "Obsv. started" at B's Courier socket; B
    // watches nothing and answers remote error 0, so A stops.
    let start = std::time::Instant::now();
    while !log_has(&a, CH_SOURCE, STOPPED) {
        assert!(start.elapsed() < Duration::from_secs(20), "A did not stop the watcher");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(log_has(&a, CH_SOURCE, STARTED));
    assert!(a.logwatch.list().is_empty());
    let trace = std::fs::read_dir(b.prefix.path("trace")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("COURIER_")).map(|e| std::fs::read_to_string(e.path()).unwrap_or_default()).collect::<String>();
    assert!(trace.contains("program 32 version 1 procedure 1"), "B was called back: {trace}");
}

#[test]
fn the_server_serves_logwatch_and_turning_a_logs_logging_off_keeps_its_lines_out() {
    use crate::xns::courier::{Call, Dispatch};
    let a = server("serve", "00-00-AA-00-00-3C", None);
    let services = a.services_now();
    let x = crate::xns::Xns::for_services(&services).unwrap();
    assert!(x.programs.exported().iter().any(|e| (e.program, e.low, e.high, e.name) == (PROGRAM, 0, 1, NAME)), "listed for Network Management");
    let off = x.programs.call(&Call { tid: 0, program: PROGRAM, version: 1, procedure: SET_LOGGING, args: logging_args(CH, false) });
    assert_eq!(off, Outcome::Return(vec![0; 6]));
    a.log(CH_SOURCE, "while off");
    a.log("Server", "another source");
    assert!(!log_has(&a, CH_SOURCE, "while off"));
    assert!(log_has(&a, "Server", "another source"));
    // No credentials are checked, so what failed is written all the same.
    a.log_failure(CH_SOURCE, "failed while off");
    assert!(log_has(&a, CH_SOURCE, "failed while off"));
    let on = x.programs.call(&Call { tid: 0, program: PROGRAM, version: 1, procedure: SET_LOGGING, args: logging_args(CH, true) });
    assert_eq!(on, Outcome::Return(vec![0; 6]));
    a.log(CH_SOURCE, "while on");
    assert!(log_has(&a, CH_SOURCE, "while on"));
}

#[test]
fn a_watcher_with_a_clock_offset_gets_the_log_by_its_own_clock() {
    let f = Fake::new();
    let s = f.served();
    let r = returned(call(&s, Some(ws(1)), Shift::seconds(3600), false, 1, START_WATCHER, &start_args(CH, TEXT, 0)));
    assert_eq!(words(&r)[0], 0);
    let mut sender = f.sender();
    f.log(CH_SOURCE, "after");
    assert_eq!(sender.round(), Round::Sent);
    let text = String::from_utf8_lossy(&f.called()[0].4).into_owned();
    assert!(text.ends_with("11:00:00  after\r"), "{text}");
}
