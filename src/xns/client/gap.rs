//! The caller's side of the Gateway Access Protocol: a terminal session
//! with a service of another host (Services 11.2 GateStubImpl entry 9 and
//! the GateStream it gives).

use super::{Courier, Data, Endpoint, Error, Reply, Spp};
use crate::exec::term::Term;
use crate::xns::courier::Writer;
use crate::xns::gap::{control, PROGRAM};
use crate::xns::idp::Addr;
use std::sync::Arc;
use std::time::Duration;

/// How long the relay listens to one side before it turns to the other.
const TURN: Duration = Duration::from_millis(10);
/// The most keys one packet takes.
const MAX_KEYS: usize = 256;

/// Create's transport kinds (GAP3.cr).
const TELETYPE: u16 = 2;
const SERVICE: u16 = 7;
/// What the Services 11.2 Greeter calls its terminal in Create: a tty (22)
/// of eight-bit characters, everything else zero (GreeterUserImpl entry
/// 15).
const TTY: [u16; 8] = [22, 3, 0, 0, 0, 0, 0, 0];

/// The seconds Create gives the service to answer.
const TIMEOUT: u16 = 120;

/// Why there is no session.
#[derive(Debug)]
pub enum Refused {
    /// The host did not answer, or the line to it was lost.
    Call(Error),
    /// It serves no GAP.
    NotExported,
    /// The error Create reported, by its number in the protocol.
    Error(u16),
}

impl From<Error> for Refused {
    fn from(e: Error) -> Refused {
        Refused::Call(e)
    }
}

/// A session with a service.
pub struct Session {
    spp: Spp,
}

impl Session {
    /// Ask the host at `at` for its service number `service`.
    pub fn open(ep: &Arc<Endpoint>, at: Addr, service: u32) -> Result<Session, Refused> {
        let mut c = Courier::open(ep, Addr { socket: crate::xns::COURIER_SOCKET, ..at })?;
        let mut w = Writer::default();
        for word in TTY {
            w.word(word);
        }
        // The transports, the time limit, and no credentials: a caller on
        // a line is nobody known.
        w.word(2).word(SERVICE).long(service).word(TELETYPE).word(TIMEOUT);
        super::simple_credentials(&mut w, None);
        match c.call(PROGRAM, 3, 2, &w.done(), None)? {
            Reply::Return { .. } => Ok(Session { spp: c.into_spp() }),
            Reply::Abort { error, .. } => {
                c.close();
                Err(Refused::Error(error))
            }
            Reply::Reject { .. } => {
                c.close();
                Err(Refused::NotExported)
            }
        }
    }

    /// Carry the session between the service and `t` until either ends
    /// it.  An error is the terminal's: its user has gone.
    pub fn relay(mut self, t: &mut dyn Term) -> std::io::Result<()> {
        let r = self.carry(t);
        self.spp.queue(control::NONE, &[control::CLEANUP], false, true);
        self.spp.close();
        r
    }

    fn carry(&mut self, t: &mut dyn Term) -> std::io::Result<()> {
        loop {
            let mut keys = Vec::new();
            while keys.len() < MAX_KEYS {
                let Some(k) = t.key_within(if keys.is_empty() { TURN } else { Duration::ZERO })? else { break };
                keys.push(k);
            }
            if !keys.is_empty() {
                self.spp.queue(control::NONE, &keys, true, false);
            }
            if !self.heard(t)? {
                return Ok(());
            }
        }
    }

    /// Show what the service sent; false once it has gone, with a cleanup
    /// or without a word.
    fn heard(&mut self, t: &mut dyn Term) -> std::io::Result<bool> {
        loop {
            match self.spp.recv_within(TURN) {
                Err(_) => return Ok(false),
                Ok(None) => return Ok(true),
                Ok(Some(Data { attention: true, data, .. })) => match data.first() {
                    Some(&(control::CLEANUP | control::MEDIUM_DOWN)) => return Ok(false),
                    Some(&control::ARE_YOU_THERE) => self.spp.queue(control::NONE, &[control::I_AM_HERE], false, true),
                    _ => {}
                },
                Ok(Some(d)) if d.sst == control::CLEANUP => return Ok(false),
                Ok(Some(d)) => t.put_bytes(&d.data)?,
            }
        }
    }
}
