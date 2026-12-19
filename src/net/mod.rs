//! Where Drongo's services meet workstations: a NetHub Drongo hosts or
//! joins, or a host Ethernet adapter (pcap).

pub mod hub;
pub mod pcap;

use crate::LocalLink;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

/// A station's two ends: frames it sends, frames it hears.
pub struct Port {
    pub tx: Sender<Vec<u8>>,
    pub rx: Receiver<Vec<u8>>,
}

/// Whether a frame is for the services: sent to their address or to a
/// group (broadcast or multicast).
pub fn for_services(f: &[u8], host: [u8; 6]) -> bool {
    f.len() >= 14 && (f[0..6] == host || f[0] & 1 != 0)
}

/// Run the services on `port` until the network goes away or `stop` is set.
pub fn run_services(mut link: LocalLink, port: Port, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
    let host = link.host();
    std::thread::spawn(move || loop {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        match port.rx.recv_timeout(Duration::from_millis(5)) {
            Ok(f) if for_services(&f, host) => link.send(&f),
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        while let Some(f) = link.poll() {
            if port.tx.send(f).is_err() {
                return;
            }
        }
    })
}

/// A workstation's place on the network a server is on: one Ethernet
/// frame each way (destination address first, no preamble or FCS).
pub struct Station {
    port: Port,
    /// The station's address: frames for other stations are not its.
    local: [u8; 6],
}

impl Station {
    pub fn new(port: Port, local: [u8; 6]) -> Station {
        Station { port, local }
    }

    /// Send a frame; a network that has gone drops it, as a cable would.
    pub fn send(&mut self, frame: &[u8]) {
        let _ = self.port.tx.send(frame.to_vec());
    }

    /// The next frame for this station (its address, broadcast or multicast).
    pub fn poll(&mut self) -> Option<Vec<u8>> {
        while let Ok(f) = self.port.rx.try_recv() {
            if f.len() >= 14 && (f[0..6] == self.local || f[0] & 1 != 0) {
                return Some(f);
            }
        }
        None
    }
}
