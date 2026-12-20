use super::*;
use crate::prefix::profile::{NETWORK, SERVER};
use crate::prefix::Prefix;
use crate::server::Server;
use crate::xns::courier::Reader;
use std::sync::Arc;

#[test]
fn procedure_1_answers_the_boot_time_then_the_current_time_in_xerox_time() {
    let Outcome::Return(r) = call(1_000_000, 1_000_060, VERSION, TIMES) else { panic!("procedure 1 returns") };
    let mut r = Reader::new(&r);
    assert_eq!(r.long().unwrap(), (1_000_000 + XEROX_EPOCH) as u32);
    assert_eq!(r.long().unwrap(), (1_000_060 + XEROX_EPOCH) as u32);
    assert!(r.rest().is_empty());
}

#[test]
fn procedures_drongo_does_not_serve_and_other_versions_are_rejected() {
    assert_eq!(call(0, 0, VERSION, 0), Outcome::Reject(Reject::NoSuchProcedure));
    assert_eq!(call(0, 0, VERSION, 14), Outcome::Reject(Reject::NoSuchProcedure), "remote boot is not served");
    assert_eq!(call(0, 0, 1, TIMES), Outcome::Reject(Reject::NoSuchVersion { low: 0, high: 0 }));
}

fn server(tag: &str, processor: &str, hub: Option<&str>) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-netmgt-{tag}-{}", std::process::id()));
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

#[test]
fn a_server_monitor_polls_another_server_for_its_boot_time() {
    let a = server("a", "00-00-AA-00-00-1A", None);
    let attachment = a.attachment();
    let hub = attachment.strip_prefix("Hosting NetHub at ").and_then(|r| r.split(' ').next()).unwrap();
    let b = server("b", "00-00-AA-00-00-1B", Some(hub));
    let watched = crate::sms::Watched { name: "B:Drongo:Xerox".into(), net: 1, host: [0, 0, 0xAA, 0, 0, 0x1B], rate: 1 };
    assert_eq!(a.poll(&watched), Some(b.started));
    let nobody = crate::sms::Watched { host: [0, 0, 0xAA, 0, 0, 0x1C], ..watched };
    assert_eq!(a.poll(&nobody), None, "a server that is not there does not answer");
}
