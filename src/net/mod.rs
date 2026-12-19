//! Where Drongo's services meet workstations: a NetHub Drongo hosts or
//! joins, or a host Ethernet adapter (pcap).

pub mod hub;
pub mod pcap;

use crate::LocalLink;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

/// The services' Ethernet interface counted, for Show Ethernet
/// Statistics: frames and words in and out, and what the echo server sent
/// back.
#[derive(Default, Debug)]
pub struct EtherStats {
    pub received: std::sync::atomic::AtomicU64,
    pub sent: std::sync::atomic::AtomicU64,
    pub words_received: std::sync::atomic::AtomicU64,
    pub words_sent: std::sync::atomic::AtomicU64,
    pub echoed: std::sync::atomic::AtomicU64,
    pub echo_bytes: std::sync::atomic::AtomicU64,
}

/// One reading of [`EtherStats`].
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct EtherCount {
    pub received: u64,
    pub sent: u64,
    pub words_received: u64,
    pub words_sent: u64,
    pub echoed: u64,
    pub echo_bytes: u64,
}

impl EtherStats {
    pub fn frame_in(&self, len: usize) {
        self.received.fetch_add(1, Ordering::Relaxed);
        self.words_received.fetch_add(len.div_ceil(2) as u64, Ordering::Relaxed);
    }

    pub fn frame_out(&self, len: usize) {
        self.sent.fetch_add(1, Ordering::Relaxed);
        self.words_sent.fetch_add(len.div_ceil(2) as u64, Ordering::Relaxed);
    }

    pub fn echo(&self, bytes: usize) {
        self.echoed.fetch_add(1, Ordering::Relaxed);
        self.echo_bytes.fetch_add(bytes as u64, Ordering::Relaxed);
    }

    pub fn read(&self) -> EtherCount {
        let l = |a: &std::sync::atomic::AtomicU64| a.load(Ordering::Relaxed);
        EtherCount { received: l(&self.received), sent: l(&self.sent), words_received: l(&self.words_received), words_sent: l(&self.words_sent), echoed: l(&self.echoed), echo_bytes: l(&self.echo_bytes) }
    }
}

impl EtherCount {
    /// What was counted since `base`.
    pub fn since(self, base: EtherCount) -> EtherCount {
        EtherCount {
            received: self.received.saturating_sub(base.received),
            sent: self.sent.saturating_sub(base.sent),
            words_received: self.words_received.saturating_sub(base.words_received),
            words_sent: self.words_sent.saturating_sub(base.words_sent),
            echoed: self.echoed.saturating_sub(base.echoed),
            echo_bytes: self.echo_bytes.saturating_sub(base.echo_bytes),
        }
    }
}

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
