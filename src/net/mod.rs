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
pub fn for_services(f: &[u8]) -> bool {
    f.len() >= 14 && (f[0..6] == crate::SERVER_MAC || f[0] & 1 != 0)
}

/// Run the services on `port` until the network goes away or `stop` is set.
pub fn run_services(mut link: LocalLink, port: Port, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || loop {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        match port.rx.recv_timeout(Duration::from_millis(5)) {
            Ok(f) if for_services(&f) => link.send(&f),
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
