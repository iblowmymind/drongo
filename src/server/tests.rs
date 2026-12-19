use super::*;
use std::time::{Duration, Instant};

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-server-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    Server::start(p).unwrap()
}

fn wait(s: &mut net::Station) -> Option<Vec<u8>> {
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        if let Some(f) = s.poll() {
            return Some(f);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    None
}

#[test]
fn workstations_attached_to_a_hosted_nethub_hear_each_other_and_not_frames_for_others() {
    let srv = server("attach");
    let a_mac = [0, 0, 0xAA, 0, 0, 1];
    let b_mac = [0, 0, 0xAA, 0, 0, 2];
    let mut a = srv.attach("A", a_mac).unwrap();
    let mut b = srv.attach("B", b_mac).unwrap();
    let mut other = b_mac.to_vec();
    other[5] = 9;
    other.extend(a_mac);
    other.extend([0x06, 0x00]);
    other.extend([0; 40]);
    a.send(&other);
    let mut to_b = b_mac.to_vec();
    to_b.extend(a_mac);
    to_b.extend([0x06, 0x00]);
    to_b.extend([7; 40]);
    a.send(&to_b);
    assert_eq!(wait(&mut b), Some(to_b));
}

#[test]
fn an_alto_gets_the_pup_services_on_a_3_mb_ethernet_of_its_own() {
    let srv = server("attach3");
    // The servers take Pup hosts 1 up, one per service.
    assert!(srv.attach3().has_host(1));
}
