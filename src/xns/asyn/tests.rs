use super::*;
use crate::services::Services;
use crate::xns::courier::{Call, Dispatch, Writer};
use std::sync::{Arc, Mutex};

/// Events that keep what they are told.
#[derive(Default)]
pub(crate) struct Heard(pub Mutex<Vec<(Option<Addr>, String, Option<Name>)>>);

impl crate::xns::Events for Heard {
    fn message(&self, from: Option<Addr>, text: &str, user: Option<&Name>) {
        self.0.lock().unwrap().push((from, text.to_string(), user.cloned()));
    }
}

fn ws() -> Addr {
    Addr { net: [0, 0, 0, 1], host: [2, 0, 0, 0, 0, 9], socket: 0x8001 }
}

#[test]
fn version_0_carries_only_the_text_and_version_1_the_user_it_is_for_when_it_says_so() {
    let heard = Heard::default();
    let v0 = Writer::default().string("Server down").done();
    assert_eq!(call(Some(&heard), Some(ws()), 0, MESSAGE, &v0), Outcome::Return(Vec::new()), "no results");
    let mut w = Writer::default();
    w.string("Lark is not responding").bool(true);
    Name::new("Drongo", "Dunnock", "Xerox").write(&mut w);
    assert_eq!(call(Some(&heard), Some(ws()), 1, MESSAGE, &w.done()), Outcome::Return(Vec::new()));
    // hasSender FALSE: no Name follows.
    let v1 = Writer::default().string("hello").bool(false).done();
    assert_eq!(call(Some(&heard), None, 1, MESSAGE, &v1), Outcome::Return(Vec::new()));
    let got = heard.0.lock().unwrap();
    assert_eq!(got[0], (Some(ws()), "Server down".to_string(), None));
    assert_eq!(got[1], (Some(ws()), "Lark is not responding".to_string(), Some(Name::new("Drongo", "Dunnock", "Xerox"))));
    assert_eq!(got[2], (None, "hello".to_string(), None));
}

#[test]
fn only_procedure_0_of_versions_0_and_1_is_served() {
    let args = Writer::default().string("x").done();
    assert_eq!(call(None, None, 2, MESSAGE, &args), Outcome::Reject(Reject::NoSuchVersion { low: 0, high: 1 }));
    assert_eq!(call(None, None, 1, 1, &args), Outcome::Reject(Reject::NoSuchProcedure));
    assert_eq!(call(None, None, 1, MESSAGE, &Writer::default().string("x").bool(true).done()), Outcome::Reject(Reject::InvalidArguments), "a user promised and missing");
}

#[test]
fn the_server_answers_program_34_and_hands_the_text_and_caller_on() {
    let heard = Arc::new(Heard::default());
    let s = Services { clearinghouse: true, events: Some(heard.clone()), ..Default::default() };
    let x = crate::xns::Xns::for_services(&s).unwrap();
    let args = Writer::default().string("Disk full").done();
    let caller = crate::xns::Caller { programs: x.programs.as_ref(), from: ws(), to: crate::SERVER_MAC };
    let out = caller.call(&Call { tid: 1, program: PROGRAM, version: 0, procedure: MESSAGE, args });
    assert_eq!(out, Outcome::Return(Vec::new()));
    assert_eq!(heard.0.lock().unwrap()[0], (Some(ws()), "Disk full".to_string(), None));
}

#[test]
fn a_message_goes_into_the_server_log_with_the_user_it_is_for() {
    let d = std::env::temp_dir().join(format!("drongo-asyn-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = crate::prefix::Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = crate::server::Server::start(p).unwrap();
    let events = srv.services_now().events.expect("the server takes messages");
    events.message(Some(ws()), "Disk full", Some(&Name::new("Lark", "Dunnock", "Xerox")));
    let rows: Vec<(String, String)> = {
        let c = srv.prefix.config.lock();
        let mut q = c.prepare("SELECT source, message FROM log").unwrap();
        q.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().flatten().collect()
    };
    let want = format!("Message for Lark:Dunnock:Xerox from net 1, processor {}: Disk full", crate::exec::format::processor(ws().host));
    assert!(rows.contains(&("Asynchronous Messages".to_string(), want)), "{rows:?}");
    let _ = std::fs::remove_dir_all(&d);
}
