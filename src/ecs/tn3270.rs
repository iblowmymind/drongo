//! An IBM 3270 host's sessions, as Drongo reaches the host: a TN3270
//! server (RFC 1576) in place of the synchronous line.  The emulated
//! controller's device is an IBM 3278 model 2; each 3270 data stream
//! record goes as one message each way (the host's Write, Erase/Write,
//! Read commands to the workstation, its AID, cursor and fields back).
//!
//! This passes the records through unchanged: what a Xerox workstation's
//! 3270 emulation puts in a GAP message is not written down anywhere
//! Drongo has found, so this is Drongo's reading, not checked against a
//! real workstation.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
const SB: u8 = 250;
const SE: u8 = 240;
const EOR: u8 = 239;
const BINARY: u8 = 0;
const TERMINAL_TYPE: u8 = 24;
const END_OF_RECORD: u8 = 25;
const SEND: u8 = 1;
const IS: u8 = 0;

/// The terminal type Drongo says it is.
pub const TERMINAL: &[u8] = b"IBM-3278-2";
/// The longest record kept; a longer one is cut there.
pub const MAX_RECORD: usize = 64 * 1024;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum State {
    #[default]
    Data,
    Iac,
    Option(u8),
    Sub,
    SubIac,
}

/// What the TN3270 server sends: records taken out, options answered.
#[derive(Default)]
pub struct Reader {
    state: State,
    record: Vec<u8>,
    sub: Vec<u8>,
}

impl Reader {
    /// Feed what came from the server: the records it finished, and what
    /// to answer it.
    pub fn feed(&mut self, input: &[u8]) -> (Vec<Vec<u8>>, Vec<u8>) {
        let (mut records, mut answer) = (Vec::new(), Vec::new());
        for &b in input {
            self.state = match (self.state, b) {
                (State::Data, IAC) => State::Iac,
                (State::Data, _) => {
                    self.push(b);
                    State::Data
                }
                (State::Iac, IAC) => {
                    self.push(IAC);
                    State::Data
                }
                (State::Iac, EOR) => {
                    records.push(std::mem::take(&mut self.record));
                    State::Data
                }
                (State::Iac, WILL | WONT | DO | DONT) => State::Option(b),
                (State::Iac, SB) => {
                    self.sub.clear();
                    State::Sub
                }
                (State::Iac, _) => State::Data,
                (State::Option(verb), option) => {
                    let agreed = matches!(option, BINARY | TERMINAL_TYPE | END_OF_RECORD);
                    match verb {
                        DO => answer.extend([IAC, if agreed { WILL } else { WONT }, option]),
                        WILL if option != TERMINAL_TYPE => answer.extend([IAC, if agreed { DO } else { DONT }, option]),
                        _ => {}
                    }
                    State::Data
                }
                (State::Sub, IAC) => State::SubIac,
                (State::Sub, _) => {
                    if self.sub.len() < 64 {
                        self.sub.push(b);
                    }
                    State::Sub
                }
                (State::SubIac, SE) => {
                    if self.sub == [TERMINAL_TYPE, SEND] {
                        answer.extend([IAC, SB, TERMINAL_TYPE, IS]);
                        answer.extend(TERMINAL);
                        answer.extend([IAC, SE]);
                    }
                    State::Data
                }
                (State::SubIac, _) => State::Sub,
            };
        }
        (records, answer)
    }

    fn push(&mut self, b: u8) {
        if self.record.len() < MAX_RECORD {
            self.record.push(b);
        }
    }
}

/// A record as it goes to the server: IAC doubled, then IAC EOR.
pub fn record(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 4);
    for &b in data {
        out.push(b);
        if b == IAC {
            out.push(IAC);
        }
    }
    out.extend([IAC, EOR]);
    out
}

/// Run a session: records from the workstation go to the server at
/// `address`, the server's records come back, until either end goes or
/// `stop` is set (the emulation is stopped).  A server that can't be
/// reached is said as the Communication Services message.
pub fn bridge(address: &str, records: Receiver<Vec<u8>>, out: Sender<Vec<u8>>, stop: Arc<AtomicBool>, stats: Arc<super::Statistics>, tap: crate::cms::Tap) {
    let addr = std::net::ToSocketAddrs::to_socket_addrs(address).ok().and_then(|mut a| a.next());
    let Some(conn) = addr.and_then(|a| std::net::TcpStream::connect_timeout(&a, Duration::from_secs(10)).ok()) else {
        let _ = out.send(b"medium connection failed (bad phone number or no answer)".to_vec());
        return;
    };
    stats.connections.fetch_add(1, Ordering::Relaxed);
    let _ = conn.set_nodelay(true);
    let _ = conn.set_read_timeout(Some(Duration::from_millis(200)));
    let Ok(mut to_host) = conn.try_clone() else { return };
    let done = Arc::new(AtomicBool::new(false));
    let (stop2, done2, stats2, tap2) = (stop.clone(), done.clone(), stats.clone(), tap.clone());
    let writer = std::thread::spawn(move || {
        while !stop2.load(Ordering::Relaxed) && !done2.load(Ordering::Relaxed) {
            match records.recv_timeout(Duration::from_millis(200)) {
                Ok(r) => {
                    stats2.sent.fetch_add(r.len() as u64, Ordering::Relaxed);
                    tap2.put(&r);
                    if to_host.write_all(&record(&r)).is_err() {
                        break;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        let _ = to_host.shutdown(std::net::Shutdown::Both);
    });
    let mut from_host = conn;
    let mut reader = Reader::default();
    let mut buf = [0u8; 4096];
    'reading: while !stop.load(Ordering::Relaxed) {
        match from_host.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let (done_records, answer) = reader.feed(&buf[..n]);
                if !answer.is_empty() && from_host.write_all(&answer).is_err() {
                    break;
                }
                for r in done_records {
                    stats.received.fetch_add(r.len() as u64, Ordering::Relaxed);
                    tap.get(&r);
                    if out.send(r).is_err() {
                        break 'reading;
                    }
                }
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
    }
    done.store(true, Ordering::Relaxed);
    let _ = from_host.shutdown(std::net::Shutdown::Both);
    drop(out);
    let _ = writer.join();
}

#[cfg(test)]
mod tests;
