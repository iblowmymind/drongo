use super::*;
use std::time::{Duration, Instant};

fn server(tag: &str) -> Arc<Server> {
    let d = std::env::temp_dir().join(format!("drongo-server-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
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
fn a_server_whose_ethernet_adapter_cannot_be_used_says_it_is_not_attached() {
    let s = server("no-adapter");
    s.prefix.set("Network", "Ethernet Adapter", "drongo-no-such-adapter").unwrap();
    s.prefix.set("Network", "Attachment", "Ethernet Adapter").unwrap();
    s.reconfigure();
    assert!(s.attachment().starts_with("Not attached: "), "{}", s.attachment());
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
    // Everyone hears the server's own broadcasts, such as a route's.
    let heard = std::iter::from_fn(|| wait(&mut b)).find(|f| !f.starts_with(&[0xff; 6]));
    assert_eq!(heard, Some(to_b));
}

#[test]
fn the_profiles_network_and_processor_numbers_are_where_the_services_answer_from() {
    let d = std::env::temp_dir().join(format!("drongo-server-here-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    crate::genesis::for_tests(&p);
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    p.set(SERVER, "Network Number", "0-257").unwrap();
    p.set(SERVER, "Processor Number", "00-00-AA-12-34-56").unwrap();
    let srv = Server::start(p).unwrap();
    let ws = [0, 0, 0xAA, 0, 0, 7];
    let mut st = srv.attach("WS", ws).unwrap();
    // A routing request, broadcast to socket 1.
    let me = crate::xns::idp::Addr { net: [0; 4], host: ws, socket: 0x0BB8 };
    let to = crate::xns::idp::Addr { net: [0; 4], host: [0xff; 6], socket: 1 };
    let mut f = vec![0xff; 6];
    f.extend(ws);
    f.extend(crate::ET_XNS);
    f.extend(crate::xns::idp::build(crate::xns::idp::ROUTING, to, me, &[0, 1, 0xff, 0xff, 0xff, 0xff, 0, 16]));
    st.send(&f);
    // The server asks the routers for their networks as it starts.
    let response = |r: &Vec<u8>| crate::xns::idp::Packet::parse(&r[14..]).is_some_and(|p| p.data.starts_with(&[0, 2]));
    let r = std::iter::from_fn(|| wait(&mut st)).find(response).expect("a routing response");
    assert_eq!(r[6..12], [0, 0, 0xAA, 0x12, 0x34, 0x56], "the frame comes from the profile's processor number");
    let p = crate::xns::idp::Packet::parse(&r[14..]).unwrap();
    assert_eq!((p.src.net, p.src.host), ([0, 0, 1, 1], [0, 0, 0xAA, 0x12, 0x34, 0x56]));
    assert_eq!(&p.data[2..6], &[0, 0, 1, 1], "the route offered is to the profile's network");
}

#[test]
fn remote_system_administration_reaches_the_services_executive_within_the_remote_exec_limit() {
    let srv = server("gap");
    let run = srv.lock().run.clone();
    let gw = srv.services(&run).gateway.expect("a gateway");
    let t = gw.open(Gate::Executive, Caller::Unnamed("WS")).unwrap();
    for &k in b"list services\r" {
        t.keys.send(k).unwrap();
    }
    let mut seen = String::new();
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end && !seen.contains("Boot Service: ") {
        if let Ok(b) = t.output.recv_timeout(Duration::from_millis(50)) {
            seen.push_str(&String::from_utf8_lossy(&b));
        }
    }
    assert!(seen.starts_with("Drongo Network Services"), "{seen}");
    assert!(seen.contains("\r\nClearinghouse Service: Drongo Status: Started\r\n"), "{seen}");
    assert_eq!(srv.executives().iter().filter(|e| e.host == "WS").count(), 1);

    srv.prefix.set(SERVER, "Number of Remote Execs", "1").unwrap();
    assert!(matches!(gw.open(Gate::Executive, Caller::Unnamed("WS2")), Err(Refusal::ServiceTooBusy)), "one remote Executive is the limit");
    drop(t);
}

#[test]
fn a_started_external_communication_service_is_registered_in_the_clearinghouse_and_a_stopped_one_is_not() {
    use crate::catalog::Service;
    use crate::chs::{property, Name};
    let srv = server("ecs-ch");
    let me = Name::parse(&srv.name(), &Name::new("", "", ""));
    let registered = || srv.chs.retrieve_item(&me, property::EXTERNAL_COMMUNICATIONS_SERVICE).is_ok();
    if srv.state(Service::ExternalCommunication).is_none() {
        srv.run_service(Service::ExternalCommunication).unwrap();
    } else {
        let _ = srv.start_service(Service::ExternalCommunication);
    }
    assert!(registered(), "the server object carries externalCommunicationsService");
    srv.stop_service(Service::ExternalCommunication).unwrap();
    assert!(!registered(), "a stopped service is taken out");
}

#[test]
fn changing_the_clock_offset_keeps_the_hosted_nethub_and_its_stations() {
    let srv = server("keephub");
    let _workstation = srv.attach("A", [0, 0, 0xAA, 0, 0, 1]).unwrap();
    let before = srv.attachment();
    srv.prefix.set(TIME, "Clock Offset", "-28y").unwrap();
    srv.reconfigure();
    assert_eq!(srv.attachment(), before, "the same NetHub, same address and stations");
    srv.prefix.set(NETWORK, "NetHub Address", "127.0.0.1:0").unwrap();
    srv.reconfigure();
    assert_eq!(srv.attachment(), before, "an unchanged address keeps it too");
}

/// GlobalView at GMT+3 was three hours ahead: the time answer held the
/// host's local time, and the workstation added the zone to it again.
#[cfg(unix)]
#[test]
fn a_workstation_that_adds_the_zone_to_the_servers_time_shows_the_hosts_local_time() {
    // The zone is the process's, so each one is tried in a process of its own.
    const TRIED: &str = "DRONGO_TEST_MINUTES_EAST";
    if let Ok(east) = std::env::var(TRIED) {
        let east: i32 = east.parse().unwrap();
        let srv = server(&format!("zone{east}"));
        let zone = srv.services_now().zone.unwrap();
        assert_eq!(zone.east_minutes, east, "the zone sent is the host's");
        assert_eq!(srv.clock_offset(), 0, "the time sent is GMT");
        let now = crate::store::now_unix();
        assert_eq!(zone.local(now + srv.clock_offset()), now + crate::time::host_utc_offset());
        srv.prefix.set(TIME, "Clock Offset", "-3h").unwrap();
        assert_eq!(srv.clock_offset(), -3 * 3600, "a Clock Offset moves it by that alone");
        return;
    }
    let name = "server::tests::a_workstation_that_adds_the_zone_to_the_servers_time_shows_the_hosts_local_time";
    for (tz, east) in [("EAST-3", "180"), ("WEST8", "-480"), ("HALF-5:30", "330"), ("WHALF3:30", "-210"), ("GMT0", "0")] {
        let run = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", name]).env("TZ", tz).env(TRIED, east).output().unwrap();
        let said = String::from_utf8_lossy(&run.stdout);
        assert!(run.status.success() && said.contains("1 passed"), "{tz}: {said}{}", String::from_utf8_lossy(&run.stderr));
    }
}

#[test]
fn what_the_server_files_itself_is_dated_by_its_own_clock() {
    let srv = server("filetime");
    srv.prefix.set(TIME, "Clock Offset", "-28y").unwrap();
    let volume = "Cyan:Drongo:Xerox";
    srv.fs.create(volume).unwrap();
    srv.fs.add_drawer(volume, "Reports", "", 0).unwrap();
    srv.fs.set_state(volume, crate::volumes::State::Online).unwrap();
    let _ = srv.run_service(Service::File);
    let path = format!("({volume})Reports");
    let mut place = crate::exec::remote::resolve_for(&srv, None, &path).unwrap();
    place.make_dir("Old", None).unwrap();
    let crate::exec::remote::Place::Local(found) = place else { panic!("a volume of this server") };
    let old = found.files.tree().children(&found.dir).into_iter().find(|c| c.name() == b"Old").unwrap();
    assert!(old.meta.modified_on.unwrap().abs_diff(srv.file_time()) < 60);
    assert!(srv.file_time() < crate::xns::filing::tree::now(-27 * 365 * 86_400));
}

#[test]
fn a_server_shut_down_has_stopped_its_services_and_left_the_network() {
    let srv = server("shutdown");
    assert!(!srv.contexts().is_empty() && srv.lock().attached.is_some());
    let active = srv.prefix.active();
    let lines = Arc::new(Mutex::new(Vec::new()));
    let kept = lines.clone();
    srv.prefix.watch_log(move |_, source, message| kept.lock().unwrap().push(format!("{source}: {message}")));
    srv.shut_down();
    assert!(srv.contexts().is_empty() && srv.lock().attached.is_none());
    assert_eq!(srv.prefix.active(), active, "the same services run at the next start");
    let lines = lines.lock().unwrap();
    assert!(lines.iter().any(|l| l.contains("Communications Monitoring Service is stopped.")), "{lines:?}");
    assert_eq!(lines.last().map(String::as_str), Some("Server: Server stopped."), "the log's watcher hears each line");
}
