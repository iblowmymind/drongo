use super::super::term::Script;
use super::super::Session;
use crate::chs::{property, Name};
use crate::prefix::Prefix;
use crate::server::Server;
use std::sync::Arc;

#[test]
fn add_mailbox_gives_a_user_a_mailbox_and_records_it_in_the_clearinghouse() {
    let d = std::env::temp_dir().join(format!("drongo-ms-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    let srv = Server::start(p).unwrap();
    let mut t = Script::typing(
        "clearinghouse\radd user\rJames Q.\rThomas\rpw\r\r\r\ry\rn\rmail\radd mailbox\rJames Q. Thomas\ry\rlist mailboxes\r\r",
    );
    {
        let mut s = Session::new(srv.clone(), &mut t, "test".into(), true);
        s.run();
    }
    let out = t.out.replace('\x07', "");
    assert!(out.contains("Adding Mailbox James Q. Thomas:Drongo:Xerox\nConfirm? (Y/N): y\nDone"), "{out}");
    assert!(out.contains("James Q. Thomas:Drongo:Xerox  0 message(s), 0 new"), "{out}");
    let u = Name::new("James Q. Thomas", "Drongo", "Xerox");
    assert!(srv.chs.retrieve_item(&u, property::MAILBOXES).is_ok());
    let _: &Arc<Server> = &srv;
}
