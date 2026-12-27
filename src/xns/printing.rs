//! The Printing service, program 4 version 3 (Printing3.cr): Print takes
//! an Interpress master as bulk data and queues it on the printer; the
//! status procedures report the printer and each request.  No call names a
//! printer: a Xerox print server had one.  A Drongo with several gives
//! each a processor number of its own, and a call is for the printer whose
//! address it came to ([`Printers`]).

use super::spool::Spool;
use super::courier::{Bulk, Incomplete, Malformed, Outcome, Reader, Reject, SpoolFinish, Writer};
use crate::print::interpress::CanvasPixels;
use super::idp::{self, Addr};
use crate::chs::Name;
use crate::time::Shift;
use crate::print::spooler::{Options, Printer, Priority, Spooler, Status, Submitted, Switch};
use crate::print::Paper;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

pub const PROGRAM: u32 = 4;
pub const VERSION: u16 = 3;

/// Remote errors (Printing3.cr).
const INSUFFICIENT_SPOOL_SPACE: u16 = 1;
const INVALID_PRINT_PARAMETERS: u16 = 2;
const MASTER_TOO_LARGE: u16 = 3;
const MEDIUM_UNAVAILABLE: u16 = 4;
const SERVICE_UNAVAILABLE: u16 = 5;
const SPOOLING_DISABLED: u16 = 6;
const SPOOLING_QUEUE_FULL: u16 = 7;
const SYSTEM_ERROR: u16 = 8;
const TOO_MANY_CLIENTS: u16 = 9;
const TRANSFER_ERROR: u16 = 12;

/// The status message GetPrintRequestStatus gives with a request's status,
/// as SDS 14's `NSPrintImpl.InternalGetRequestStatus` makes it (texts from
/// the "XNS Printing Protocol" messages): a pending request tells whether
/// the service is printing, one in progress its pages so far, a finished
/// one when it finished; any other says nothing.
fn status_message(d: &crate::print::spooler::Document, printing: bool, clock: Shift) -> String {
    match d.status {
        Status::Pending if printing => "Service Status: started.  ".into(),
        Status::Pending => "Service Status: stopped.  ".into(),
        Status::InProgress => format!("Total Pages: {}", d.pages),
        s if s.is_final() => format!("Completion Date: {}", crate::exec::format::kept_date(clock.unix_out(d.finished))),
        _ => String::new(),
    }
}

/// Media: paper (0) of a known size (1) or of another (2), its width and
/// length in millimeters.
pub fn write_medium(w: &mut Writer, p: &Paper) {
    match p.number() {
        Some(n) => w.word(0).word(1).word(n),
        None => {
            let (width, length) = p.millimeters();
            w.word(0).word(2).word(width.round() as u16).word(length.round() as u16)
        }
    };
}

/// The one of a server's printers at the server's own address: the one
/// named as the server is, which shares its Clearinghouse entry, else the
/// oldest.
pub fn at_server<'a>(printers: &'a [Printer], server: &Name) -> Option<&'a Printer> {
    printers.iter().find(|p| Name::parse(&p.name, server).same(server)).or_else(|| printers.iter().min_by_key(|p| p.number))
}

/// The address a printer's Clearinghouse entry gives: the server's `at`,
/// or one of its own.
pub fn address(printers: &[Printer], p: &Printer, server: &Name, at: Addr) -> Addr {
    if at_server(printers, server).is_some_and(|first| first.number == p.number) {
        return at;
    }
    Addr { host: idp::printer_host(at.host, p.number), ..at }
}

/// The printers calls reach, each at its own processor number and one at
/// the server's too.
#[derive(Default)]
pub struct Printers {
    at_server: Option<Arc<Service>>,
    own: HashMap<[u8; 6], Arc<Service>>,
}

impl Printers {
    pub fn new(spooler: &Arc<Spooler>, printers: &[Printer], server: &Name, host: [u8; 6]) -> Printers {
        let own: HashMap<_, _> = printers.iter().map(|p| (idp::printer_host(host, p.number), Arc::new(Service::new(spooler.clone(), p.name.clone())))).collect();
        let at_server = at_server(printers, server).and_then(|p| own.get(&idp::printer_host(host, p.number)).cloned());
        Printers { at_server, own }
    }

    /// Whether `host` is a printer's own processor number.
    pub fn has(&self, host: [u8; 6]) -> bool {
        self.own.contains_key(&host)
    }

    /// The printer a call to `host` is for.
    pub fn at(&self, host: [u8; 6]) -> Option<&Arc<Service>> {
        self.own.get(&host).or(self.at_server.as_ref())
    }

    pub fn is_empty(&self) -> bool {
        self.own.is_empty()
    }
}

pub struct Service {
    pub spooler: Arc<Spooler>,
    /// The printer Print requests go to.
    pub printer: String,
    /// Print calls under way (taking their master), at most
    /// `MAX_CLIENTS`.
    clients: Arc<AtomicUsize>,
}

/// How many Print calls may be under way at once: SDS 14
/// `NSPrintImpl.IncrementClientCount` counts each Print from its start to
/// its `Cleanup` and answers the eleventh TooManyClients.
const MAX_CLIENTS: usize = 10;

/// One Print call's place among the `MAX_CLIENTS`, given back when the
/// call ends, however it ends (`NSPrintImpl.DecrementClientCount`).
struct Client(Arc<AtomicUsize>);

impl Client {
    fn take(count: &Arc<AtomicUsize>) -> Option<Client> {
        let mut n = count.load(Ordering::SeqCst);
        while n < MAX_CLIENTS {
            match count.compare_exchange(n, n + 1, Ordering::SeqCst, Ordering::SeqCst) {
                Ok(_) => return Some(Client(count.clone())),
                Err(now) => n = now,
            }
        }
        None
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn abort(error: u16) -> Outcome {
    Outcome::Abort { error, args: Vec::new() }
}

/// The paper a Print call asks for (mediumHint).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Medium {
    #[default]
    Unknown,
    /// A KnownPaperSize.
    Known(u16),
    /// Width and length in millimeters.
    Other(u16, u16),
}

impl Medium {
    /// The paper among `held` it asks for: one of its own size may be a
    /// millimeter off, as it was rounded.
    fn among(self, held: &[Paper]) -> Option<Paper> {
        held.iter().copied().find(|p| match self {
            Medium::Unknown => false,
            Medium::Known(n) => p.number() == Some(n),
            Medium::Other(w, h) => {
                let (pw, ph) = p.millimeters();
                (pw - f32::from(w)).abs() <= 1.0 && (ph - f32::from(h)).abs() <= 1.0
            }
        })
    }
}

/// What a Print call asked for.
#[derive(Debug, Default, PartialEq)]
struct Request {
    name: String,
    sender: String,
    copies: Option<u32>,
    options: Options,
    medium: Medium,
}

fn read_request(r: &mut Reader) -> Result<Option<Request>, Malformed> {
    let mut q = Request::default();
    let attrs = r.word()?;
    if attrs > 3 {
        return Ok(None);
    }
    for _ in 0..attrs {
        match r.word()? {
            0 => q.name = r.string()?,
            1 => q.options.created = Some(r.long()?),
            2 => q.sender = r.string()?,
            _ => return Ok(None),
        }
    }
    let options = r.word()?;
    if options > 10 {
        return Ok(None);
    }
    for _ in 0..options {
        match r.word()? {
            0 => {
                r.long()?;
            }
            1 => q.options.recipient = r.string()?,
            2 => q.options.message = r.string()?,
            3 => q.copies = Some(u32::from(r.word()?).max(1)),
            4 => q.options.pages = Some((r.word()?, r.word()?)),
            // mediumHint: Medium (paper) of Paper (unknown, known size, other size).
            5 => {
                if r.word()? != 0 {
                    return Ok(None);
                }
                match r.word()? {
                    0 => {}
                    1 => q.medium = Medium::Known(r.word()?),
                    2 => q.medium = Medium::Other(r.word()?, r.word()?),
                    _ => return Ok(None),
                }
            }
            // priorityHint: SDS 14 `NSPrintImpl.Print` makes low 0 and
            // high 2 the job's low and high priority and any other value
            // normal.
            6 => {
                q.options.priority = match r.word()? {
                    0 => Priority::Low,
                    2 => Priority::High,
                    _ => Priority::Normal,
                }
            }
            // releaseKey: 177777B is none.
            7 => {
                let k = r.word()?;
                q.options.release_key = (k != 0xffff).then_some(k);
            }
            8 => q.options.staple = r.bool()?,
            9 => q.options.two_sided = Some(r.bool()?),
            _ => return Ok(None),
        }
    }
    Ok(Some(q))
}

/// A request ID: five words, the document's ID in the last two.
fn request_id(id: i64) -> [u16; 5] {
    [0x4452, 0, 0, (id >> 16) as u16, id as u16]
}

impl Service {
    pub fn new(spooler: Arc<Spooler>, printer: String) -> Service {
        Service { spooler, printer, clients: Arc::default() }
    }

    fn media(&self, w: &mut Writer) {
        // A Formatting Print Service has its Target Print Service's paper.
        if let Ok(Some(t)) = self.spooler.target(&self.printer) {
            w.word(t.papers.len() as u16);
            for &p in &t.papers {
                w.word(0).word(1).word(p);
            }
            return;
        }
        let papers = self.spooler.printer(&self.printer).ok().flatten().map_or_else(|| vec![Paper::LETTER], |p| p.papers());
        w.word(papers.len() as u16);
        for p in &papers {
            write_medium(w, p);
        }
    }

    /// Stapling and two-sided copies: a Formatting Print Service has its
    /// target's; a printer of Drongo's prints both sides and doesn't staple.
    fn finishing(&self) -> (bool, bool) {
        self.spooler.target(&self.printer).ok().flatten().map_or((false, true), |t| (t.staple, t.two_sided))
    }

    /// A call from a machine whose color canvases come as `canvas` says, and
    /// whose clock is `clock` from the server's.
    pub fn call(self: &Arc<Self>, canvas: CanvasPixels, clock: Shift, version: u16, procedure: u16, args: &[u8]) -> Outcome {
        if version != VERSION {
            return Outcome::Reject(Reject::NoSuchVersion { low: VERSION, high: VERSION });
        }
        let mut r = Reader::new(args);
        match self.serve(canvas, clock, procedure, &mut r) {
            Ok(o) => o,
            Err(Malformed) => Outcome::Reject(Reject::InvalidArguments),
        }
    }

    fn serve(self: &Arc<Self>, canvas: CanvasPixels, clock: Shift, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
        let Ok(Some(printer)) = self.spooler.printer(&self.printer) else { return Ok(abort(SERVICE_UNAVAILABLE)) };
        Ok(match procedure {
            // Print [master, printAttributes, printOptions] -> printRequestID.
            0 => {
                let source = r.bulk()?;
                let Some(mut q) = read_request(r)? else { return Ok(abort(INVALID_PRINT_PARAMETERS)) };
                q.options.canvas = canvas;
                q.options.clock = clock;
                q.options.created = q.options.created.map(|t| clock.back(t));
                let Some(client) = Client::take(&self.clients) else { return Ok(abort(TOO_MANY_CLIENTS)) };
                if !printer.queuing.is_started() {
                    return Ok(abort(SPOOLING_DISABLED));
                }
                // A known paper size the printer doesn't have: MediumUnavailable
                // (SDS 14 `NSPrintImpl.Print` maps the Print Service's code 2 to it).
                let forwarded = self.spooler.target(&self.printer).ok().flatten();
                q.options.paper = match &forwarded {
                    Some(t) => q.medium.among(&t.papers.iter().filter_map(|&n| Paper::from_number(n)).collect::<Vec<_>>()),
                    None => q.medium.among(&printer.papers()),
                };
                if matches!(q.medium, Medium::Known(_)) && q.options.paper.is_none() {
                    return Ok(abort(MEDIUM_UNAVAILABLE));
                }
                let me = self.clone();
                let spool = match self.spooler.receive(&self.printer) {
                    Ok(s) => s,
                    Err(e) if e.is_full() => return Ok(abort(INSUFFICIENT_SPOOL_SPACE)),
                    Err(_) => return Ok(abort(SYSTEM_ERROR)),
                };
                let queue = move |master: Spool| -> Outcome {
                    let _client = client;
                    if master.len() > crate::print::spooler::MAX_MASTER {
                        return abort(MASTER_TOO_LARGE);
                    }
                    let name = if q.name.is_empty() { "Untitled".to_string() } else { q.name.clone() };
                    match me.spooler.submit_with(&me.printer, master, &name, &q.sender, q.copies, &q.options) {
                        Ok(Submitted::Queued(id)) => {
                            let mut w = Writer::default();
                            for x in request_id(id) {
                                w.word(x);
                            }
                            Outcome::Return(w.done())
                        }
                        Ok(Submitted::QueueFull) => abort(SPOOLING_QUEUE_FULL),
                        // SDS 14 `NSPrintImpl.Print` tells a full disk
                        // from other troubles.
                        Err(e) if e.is_full() => abort(INSUFFICIENT_SPOOL_SPACE),
                        Err(_) => abort(SYSTEM_ERROR),
                    }
                };
                match source {
                    Bulk::Immediate => SpoolFinish::outcome(spool, move |got| match got {
                        Ok(master) => queue(master),
                        Err(Incomplete::Aborted) => Outcome::Abort { error: TRANSFER_ERROR, args: vec![0, 0] },
                        Err(Incomplete::DiskFull) => abort(INSUFFICIENT_SPOOL_SPACE),
                    }),
                    Bulk::Null => queue(spool),
                    // noRendezvous: this server makes no third-party transfers.
                    Bulk::Elsewhere => Outcome::Abort { error: TRANSFER_ERROR, args: vec![0, 3] },
                }
            }
            // GetPrinterProperties -> [media, staple, twoSided].
            1 => {
                let mut w = Writer::default();
                w.word(3).word(0);
                self.media(&mut w);
                let (staple, two_sided) = self.finishing();
                w.word(1).bool(staple).word(2).bool(two_sided);
                Outcome::Return(w.done())
            }
            // GetPrintRequestStatus [printRequestID] -> [status, statusMessage].
            2 => {
                let id: Vec<u16> = (0..5).map(|_| r.word()).collect::<Result<_, _>>()?;
                let doc = if id[0] == 0x4452 { self.spooler.document(i64::from(id[3]) << 16 | i64::from(id[4])).ok().flatten() } else { None };
                let printing = printer.printing.is_started();
                let (status, message) = doc.map_or((Status::Unknown, String::new()), |d| (d.status, status_message(&d, printing, clock)));
                let mut w = Writer::default();
                w.word(2).word(0).word(status as u16).word(1).string(&message);
                Outcome::Return(w.done())
            }
            // GetPrinterStatus -> [spooler, formatter, printer, media].
            3 => {
                let spooler = match (&printer.queuing, self.spooler.documents(&self.printer, false).map_or(0, |d| d.len())) {
                    (Switch::Stopped { .. }, _) => 2,
                    (_, n) if n >= crate::print::spooler::MAX_QUEUE => 3,
                    _ => 0,
                };
                let busy = self.spooler.documents(&self.printer, false).is_ok_and(|d| d.iter().any(|d| d.status == Status::InProgress));
                let formatter = match (&printer.printing, busy) {
                    (Switch::Stopped { .. }, _) => 2,
                    (_, true) => 1,
                    _ => 0,
                };
                let engine = if printer.printing.is_started() { 0 } else { 2 };
                let mut w = Writer::default();
                w.word(4).word(0).word(spooler).word(1).word(formatter).word(2).word(engine).word(3);
                self.media(&mut w);
                Outcome::Return(w.done())
            }
            _ => Outcome::Reject(Reject::NoSuchProcedure),
        })
    }
}

#[cfg(test)]
mod tests;
