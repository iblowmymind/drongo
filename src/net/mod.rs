//! Where Drongo's services meet workstations: a NetHub Drongo hosts or
//! joins, or a host Ethernet adapter (pcap).

pub mod hub;
#[cfg_attr(target_family = "wasm", path = "pcap_none.rs")]
pub mod pcap;

use crate::xns::idp;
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

/// Whether a frame is for the services: sent to their address, to one of
/// their printers' or to a group (broadcast or multicast).
pub fn for_services(f: &[u8], host: [u8; 6]) -> bool {
    f.first_chunk::<6>().is_some_and(|to| f.len() >= 14 && (to[0] & 1 != 0 || idp::is_servers(host, *to)))
}

/// Run the services on `port` until the network goes away or `stop` is set.
/// Frames in and frames out each have a thread, so an answer leaves as
/// soon as the services make it rather than when the next frame comes in:
/// a sender waiting for an acknowledgement before its next packet is not
/// held up.
pub fn run_services(mut link: LocalLink, port: Port, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
    let host = link.host();
    let input = link.input();
    let Port { tx, rx } = port;
    let gone = Arc::new(AtomicBool::new(false));
    let (stop_in, gone_in) = (stop.clone(), gone.clone());
    let frames_in = std::thread::spawn(move || {
        while !stop_in.load(Ordering::Relaxed) {
            match rx.recv_timeout(QUIET) {
                Ok(f) if for_services(&f, host) => input.send(&f),
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        gone_in.store(true, Ordering::Relaxed);
    });
    std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) && !gone.load(Ordering::Relaxed) {
            if let Some(f) = link.wait(QUIET) {
                if tx.send(f).is_err() {
                    break;
                }
            }
        }
        gone.store(true, Ordering::Relaxed);
        let _ = frames_in.join();
    })
}

/// How often the threads of `run_services` look whether to stop.
const QUIET: Duration = Duration::from_millis(50);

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
