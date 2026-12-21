//! A NetHub: the Ethernet emulators share, as Dodo's NetHub does.  Each
//! station connects over TCP and sends and receives frames, each a
//! big-endian 16-bit length and then the frame (destination address
//! first, no preamble or FCS).  Every frame goes to every other station;
//! stations filter by address themselves.
//!
//! A station that stops reading (an emulator paused or busy) must not
//! stop the others: each TCP station has its own writer and a bounded
//! queue, and frames it cannot take are dropped, as a busy Ethernet
//! interface drops them.
//!
//! Drongo either hosts a hub (its services one station, emulators the
//! others) or joins someone else's as a station.

use super::Port;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Frames waiting for one TCP station before more are dropped.
const STATION_QUEUE: usize = 512;

/// The longest frame a station may send.
pub const MAX_FRAME: usize = 1514 + 64;

/// What the hub tells its owner about stations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Joined(u64, String),
    Left(u64, String),
}

/// Who a station is and what it speaks, as the frame it last sent says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Talks {
    /// XNS, from this processor number.
    Xns([u8; 6]),
    /// Pup, on a 3 Mb Ethernet carried in the hub's frames, as this host.
    Pup(u8),
}

impl Talks {
    fn of(f: &[u8]) -> Option<Talks> {
        if let Some(host) = crate::ether3::host_of(f) {
            return Some(Talks::Pup(host));
        }
        let source = f.get(6..12)?.try_into().ok()?;
        (f.get(12..14)? == crate::ET_XNS).then_some(Talks::Xns(source))
    }
}

struct Station {
    id: u64,
    peer: String,
    /// None until it has sent one.
    talks: Option<Talks>,
    out: StationOut,
}

enum StationOut {
    /// A TCP station's queue; its writer thread empties it.
    Tcp(SyncSender<Vec<u8>>, TcpStream),
    Local(Sender<Vec<u8>>),
}

/// A TCP station's writer: frames from its queue onto its socket, until
/// either goes.
fn tcp_out(mut w: TcpStream, peer: &str) -> SyncSender<Vec<u8>> {
    let (tx, rx) = sync_channel::<Vec<u8>>(STATION_QUEUE);
    let _ = thread::Builder::new().name(format!("nethub out {peer}")).spawn(move || {
        while let Ok(f) = rx.recv() {
            if write_frame(&mut w, &f).is_err() {
                let _ = w.shutdown(Shutdown::Both);
                return;
            }
        }
    });
    tx
}

#[derive(Default)]
struct Stations {
    next: u64,
    list: Vec<Station>,
    frames: u64,
}

/// A hub, listening.
pub struct Hub {
    pub addr: std::net::SocketAddr,
    stations: Arc<Mutex<Stations>>,
}

/// One station's view of who is on the hub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StationInfo {
    pub id: u64,
    pub peer: String,
    /// None until it has sent a frame.
    pub talks: Option<Talks>,
}

impl Hub {
    /// Listen on `addr` (host:port); `events` hears stations come and go.
    pub fn serve(addr: &str, events: Option<Sender<Event>>) -> io::Result<Arc<Hub>> {
        let listener = TcpListener::bind(addr)?;
        let hub = Arc::new(Hub { addr: listener.local_addr()?, stations: Arc::new(Mutex::new(Stations::default())) });
        let h = hub.clone();
        thread::Builder::new().name("nethub".into()).spawn(move || {
            for s in listener.incoming() {
                let Ok(s) = s else { continue };
                let peer = s.peer_addr().map(|a| a.to_string()).unwrap_or_default();
                s.set_nodelay(true).ok();
                let (Ok(writer), Ok(closer)) = (s.try_clone(), s.try_clone()) else { continue };
                let id = h.add(peer.clone(), StationOut::Tcp(tcp_out(writer, &peer), closer));
                if let Some(e) = &events {
                    let _ = e.send(Event::Joined(id, peer.clone()));
                }
                let (h, events) = (h.clone(), events.clone());
                let _ = thread::Builder::new().name(format!("nethub {peer}")).spawn(move || {
                    let mut r = s;
                    while let Ok(f) = read_frame(&mut r) {
                        h.relay(id, &f);
                    }
                    h.drop_station(id);
                    if let Some(e) = &events {
                        let _ = e.send(Event::Left(id, peer));
                    }
                });
            }
        })?;
        Ok(hub)
    }

    fn add(&self, peer: String, out: StationOut) -> u64 {
        let mut st = self.stations.lock().unwrap_or_else(|p| p.into_inner());
        st.next += 1;
        let id = st.next;
        st.list.push(Station { id, peer, talks: None, out });
        id
    }

    fn drop_station(&self, id: u64) {
        let mut st = self.stations.lock().unwrap_or_else(|p| p.into_inner());
        st.list.retain(|s| s.id != id);
    }

    /// A station in this process: its frames go out to the others, and
    /// theirs come to it.
    pub fn attach(self: &Arc<Self>, name: &str) -> Port {
        let (to_station, from_hub) = channel();
        let (to_hub, from_station) = channel::<Vec<u8>>();
        let id = self.add(name.to_string(), StationOut::Local(to_station));
        let h = self.clone();
        let _ = thread::Builder::new().name(format!("nethub {name}")).spawn(move || {
            while let Ok(f) = from_station.recv() {
                h.relay(id, &f);
            }
            h.drop_station(id);
        });
        Port { tx: to_hub, rx: from_hub }
    }

    fn relay(&self, from: u64, f: &[u8]) {
        let mut st = self.stations.lock().unwrap_or_else(|p| p.into_inner());
        st.frames += 1;
        if let Some(t) = Talks::of(f) {
            if let Some(s) = st.list.iter_mut().find(|s| s.id == from) {
                s.talks = Some(t);
            }
        }
        let mut dead = Vec::new();
        for s in st.list.iter_mut().filter(|s| s.id != from) {
            let ok = match &mut s.out {
                // A full queue: the station is not reading; this frame is lost to it.
                StationOut::Tcp(q, _) => !matches!(q.try_send(f.to_vec()), Err(TrySendError::Disconnected(_))),
                StationOut::Local(tx) => tx.send(f.to_vec()).is_ok(),
            };
            if !ok {
                dead.push(s.id);
            }
        }
        for id in dead {
            if let Some(s) = st.list.iter().find(|s| s.id == id) {
                if let StationOut::Tcp(_, w) = &s.out {
                    let _ = w.shutdown(Shutdown::Both);
                }
            }
            st.list.retain(|s| s.id != id);
        }
    }

    pub fn stations(&self) -> Vec<StationInfo> {
        let st = self.stations.lock().unwrap_or_else(|p| p.into_inner());
        st.list.iter().map(|s| StationInfo { id: s.id, peer: s.peer.clone(), talks: s.talks }).collect()
    }

    /// Frames relayed since the hub started.
    pub fn frames(&self) -> u64 {
        self.stations.lock().unwrap_or_else(|p| p.into_inner()).frames
    }
}

pub fn read_frame(r: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut len = [0u8; 2];
    r.read_exact(&mut len)?;
    let n = usize::from(u16::from_be_bytes(len));
    if n > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too long"));
    }
    let mut f = vec![0u8; n];
    r.read_exact(&mut f)?;
    Ok(f)
}

pub fn write_frame(w: &mut impl Write, f: &[u8]) -> io::Result<()> {
    let n = f.len().min(MAX_FRAME);
    let mut b = Vec::with_capacity(n + 2);
    b.extend_from_slice(&(n as u16).to_be_bytes());
    b.extend_from_slice(&f[..n]);
    w.write_all(&b)
}

/// Join the hub at `addr` as a station, dialling again whenever the
/// connection is lost.
pub fn join(addr: &str) -> io::Result<Port> {
    // Resolve now so that a bad address is said at once.
    addr.to_socket_addrs()?;
    let (to_station, from_hub) = channel();
    let (to_hub, from_station): (Sender<Vec<u8>>, Receiver<Vec<u8>>) = channel();
    let addr = addr.to_string();
    let current: Arc<Mutex<Option<TcpStream>>> = Arc::new(Mutex::new(None));
    let cur = current.clone();
    thread::Builder::new().name("nethub writer".into()).spawn(move || {
        while let Ok(f) = from_station.recv() {
            let mut g = cur.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(s) = g.as_mut() {
                if write_frame(s, &f).is_err() {
                    *g = None;
                }
            }
        }
    })?;
    thread::Builder::new().name("nethub reader".into()).spawn(move || loop {
        match TcpStream::connect(&addr) {
            Ok(s) => {
                s.set_nodelay(true).ok();
                if let Ok(w) = s.try_clone() {
                    *current.lock().unwrap_or_else(|p| p.into_inner()) = Some(w);
                }
                let mut r = s;
                while let Ok(f) = read_frame(&mut r) {
                    if to_station.send(f).is_err() {
                        return;
                    }
                }
                *current.lock().unwrap_or_else(|p| p.into_inner()) = None;
            }
            Err(_) => thread::sleep(Duration::from_secs(2)),
        }
    })?;
    Ok(Port { tx: to_hub, rx: from_hub })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_from_one_station_reaches_every_other_station_and_not_itself() {
        let hub = Hub::serve("127.0.0.1:0", None).unwrap();
        let local = hub.attach("services");
        let mut a = TcpStream::connect(hub.addr).unwrap();
        let mut b = TcpStream::connect(hub.addr).unwrap();
        // Wait for both to be on.
        for _ in 0..100 {
            if hub.stations().len() == 3 {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        write_frame(&mut a, b"frame from a").unwrap();
        assert_eq!(read_frame(&mut b).unwrap(), b"frame from a");
        assert_eq!(local.rx.recv_timeout(Duration::from_secs(2)).unwrap(), b"frame from a");
        local.tx.send(b"from services".to_vec()).unwrap();
        assert_eq!(read_frame(&mut a).unwrap(), b"from services");
        assert_eq!(read_frame(&mut b).unwrap(), b"from services");
        b.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
        write_frame(&mut b, b"from b").unwrap();
        assert_eq!(read_frame(&mut a).unwrap(), b"from b");
        assert!(read_frame(&mut b).is_err(), "a station does not hear itself");
    }

    #[test]
    fn a_station_that_stops_reading_does_not_stop_the_others() {
        let hub = Hub::serve("127.0.0.1:0", None).unwrap();
        // A station that connects and then never reads (a paused emulator).
        let _deaf = TcpStream::connect(hub.addr).unwrap();
        for _ in 0..100 {
            if hub.stations().len() == 1 {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let sender = hub.attach("sender");
        let listener = hub.attach("listener");
        // Far more than the deaf station's socket buffers hold.
        let frame = vec![0x5a; 1500];
        let (n, last) = (40_000, b"the last frame".to_vec());
        let feeder = thread::spawn(move || {
            for _ in 0..n {
                sender.tx.send(frame.clone()).unwrap();
            }
            sender.tx.send(last).unwrap();
            sender
        });
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        let mut heard = 0;
        loop {
            let f = listener.rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())).expect("the hub stopped relaying");
            heard += 1;
            if f == b"the last frame" {
                break;
            }
        }
        assert_eq!(heard, n + 1, "the listening station heard every frame");
        drop(feeder.join());
    }

    #[test]
    fn a_station_that_sends_an_oversized_frame_is_dropped() {
        let hub = Hub::serve("127.0.0.1:0", None).unwrap();
        let mut a = TcpStream::connect(hub.addr).unwrap();
        a.write_all(&[0xff, 0xff]).unwrap();
        a.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut b = [0u8; 1];
        assert!(matches!(a.read(&mut b), Ok(0) | Err(_)));
    }
}
