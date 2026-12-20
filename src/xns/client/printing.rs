//! A Printing 3 client: what the Formatting Print Service uses to send
//! documents to its Target Print Service and to ask for its paper
//! handling and status (Printing3.cr, program 4 version 3).

use super::{Courier, Endpoint, Error, Reply};
use crate::xns::courier::{Reader, Writer};
use crate::xns::idp::Addr;
use std::sync::Arc;

pub const PROGRAM: u32 = 4;
pub const VERSION: u16 = 3;

/// Why a Printing call failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Net(Error),
    /// A Printing error (Printing3.cr's numbers).
    Remote(u16),
    Protocol,
}

impl From<Error> for Failure {
    fn from(e: Error) -> Failure {
        Failure::Net(e)
    }
}

impl Failure {
    /// Printing3.cr's name for the error.
    pub fn text(&self) -> String {
        match self {
            Failure::Net(_) => "Target Print Service not responding".into(),
            Failure::Protocol => "protocol error".into(),
            Failure::Remote(n) => match n {
                0 => "busy".into(),
                1 => "insufficient spool space".into(),
                2 => "invalid print parameters".into(),
                3 => "master too large".into(),
                4 => "service unavailable".into(),
                5 => "medium unavailable".into(),
                6 => "spooling disabled".into(),
                7 => "spooling queue full".into(),
                8 => "system error".into(),
                9 => "too many clients".into(),
                10 => "undefined error".into(),
                11 => "connection error".into(),
                12 => "transfer error".into(),
                n => format!("error {n}"),
            },
        }
    }
}

pub type Result<T> = std::result::Result<T, Failure>;

/// GetPrinterProperties' answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Properties {
    /// The known paper sizes loaded (KnownPaperSize numbers).
    pub papers: Vec<u16>,
    pub staple: bool,
    pub two_sided: bool,
}

/// GetPrinterStatus' answer: spooler, formatter and printer states.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub spooler: u16,
    pub formatter: u16,
    pub printer: u16,
}

impl Status {
    pub fn spooler_text(self) -> &'static str {
        ["available", "busy", "disabled", "full"].get(usize::from(self.spooler)).copied().unwrap_or("unknown")
    }

    pub fn formatter_text(self) -> &'static str {
        ["available", "busy", "disabled"].get(usize::from(self.formatter)).copied().unwrap_or("unknown")
    }

    pub fn printer_text(self) -> &'static str {
        ["available", "busy", "disabled", "needs attention", "needs key operator"].get(usize::from(self.printer)).copied().unwrap_or("unknown")
    }
}

fn call(ep: &Arc<Endpoint>, at: Addr, procedure: u16, args: &[u8], source: Option<&[u8]>) -> Result<Vec<u8>> {
    let mut c = Courier::open(ep, at)?;
    let r = c.call(PROGRAM, VERSION, procedure, args, source);
    c.close();
    match r? {
        Reply::Return { results, .. } => Ok(results),
        Reply::Abort { error, .. } => Err(Failure::Remote(error)),
        Reply::Reject { .. } => Err(Failure::Protocol),
    }
}

/// Media: a sequence of paper, each unknown, a known size or another
/// size; the known sizes are kept.
fn read_media(r: &mut Reader, papers: &mut Vec<u16>) -> std::result::Result<(), crate::xns::courier::Malformed> {
    let n = r.word()?;
    for _ in 0..n.min(64) {
        // Medium: paper (0) of Paper.
        if r.word()? != 0 {
            return Err(crate::xns::courier::Malformed);
        }
        match r.word()? {
            0 => {}
            1 => papers.push(r.word()?),
            2 => {
                r.word()?;
                r.word()?;
            }
            _ => return Err(crate::xns::courier::Malformed),
        }
    }
    Ok(())
}

/// Print [master, printAttributes, printOptions] -> printRequestID: the
/// master as an immediate source, with its name, sender and copies.
pub fn print(ep: &Arc<Endpoint>, at: Addr, master: &[u8], name: &str, sender: &str, copies: u32) -> Result<[u16; 5]> {
    let mut w = Writer::default();
    // master: immediate source; attributes: printObjectName (0) and
    // senderName (2); options: copyCount (3).
    w.word(1);
    w.word(2).word(0).string(name).word(2).string(sender);
    w.word(1).word(3).word(copies.clamp(1, 0xffff) as u16);
    let results = call(ep, at, 0, &w.done(), Some(master))?;
    let mut r = Reader::new(&results);
    let mut id = [0u16; 5];
    for x in &mut id {
        *x = r.word().map_err(|_| Failure::Protocol)?;
    }
    Ok(id)
}

/// GetPrinterProperties -> properties.
pub fn properties(ep: &Arc<Endpoint>, at: Addr) -> Result<Properties> {
    let results = call(ep, at, 1, &[], None)?;
    parse_properties(&results).ok_or(Failure::Protocol)
}

pub fn parse_properties(b: &[u8]) -> Option<Properties> {
    let mut r = Reader::new(b);
    let mut p = Properties::default();
    let n = r.word().ok()?;
    for _ in 0..n.min(16) {
        match r.word().ok()? {
            0 => read_media(&mut r, &mut p.papers).ok()?,
            1 => p.staple = r.bool().ok()?,
            2 => p.two_sided = r.bool().ok()?,
            _ => return None,
        }
    }
    Some(p)
}

/// GetPrinterStatus -> status.
pub fn status(ep: &Arc<Endpoint>, at: Addr) -> Result<Status> {
    let results = call(ep, at, 3, &[], None)?;
    parse_status(&results).ok_or(Failure::Protocol)
}

pub fn parse_status(b: &[u8]) -> Option<Status> {
    let mut r = Reader::new(b);
    let mut s = Status::default();
    let n = r.word().ok()?;
    for _ in 0..n.min(16) {
        match r.word().ok()? {
            0 => s.spooler = r.word().ok()?,
            1 => s.formatter = r.word().ok()?,
            2 => s.printer = r.word().ok()?,
            3 => read_media(&mut r, &mut Vec::new()).ok()?,
            _ => return None,
        }
    }
    Some(s)
}
