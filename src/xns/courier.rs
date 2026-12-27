//! Courier, the XNS remote procedure call protocol (XSIS 038112), version 3,
//! on the server side: the marshalling of its data types, its messages,
//! and a session on an SPP connection.
//!
//! A session opens with each end's version pair (lowest, highest: 3, 3).
//! Every message after it ends with an SPP end of message: a call
//! (type 0: transaction, program (32 bits), version, procedure,
//! arguments), and the answer, a reject (1), return (2, results) or abort
//! (3, error number and arguments). Bulk data for an immediate sink goes
//! between the call and its return, in subsequence type 1 ending with an
//! end of message (CrRPCSImpl's ServerSendBulkData).

use super::idp::Addr;
use super::spool::Spool;
use super::spp::{Out, MAX_DATA};
use std::io::Read;

pub const VERSION: u16 = 3;
pub(super) const CALL: u16 = 0;
const REJECT: u16 = 1;
pub(super) const RETURN: u16 = 2;
pub(super) const ABORT: u16 = 3;
/// Subsequence types: Courier messages and bulk data.
pub const SST_COURIER: u8 = 0;
pub const SST_BULK: u8 = 1;
/// The most bytes of a session's message kept before it is given up.
const MAX_MESSAGE: usize = 64 * 1024;
/// The most bulk data taken into memory from a client for one call (a
/// call that spools it to disk has no limit).
pub const MAX_BULK: usize = 64 << 20;
/// Bytes of a file's bulk data read for the connection at a time.
const SEND_PIECE: usize = 64 * MAX_DATA;

/// Reject reasons (Courier 4.3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    NoSuchProgram,
    /// With the versions this server has.
    NoSuchVersion { low: u16, high: u16 },
    NoSuchProcedure,
    InvalidArguments,
}

/// What a remote procedure did.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Return(Vec<u8>),
    /// Bulk data for the call's immediate sink, then the results.
    ReturnWithBulk { bulk: Vec<u8>, results: Vec<u8> },
    /// The same, with the bulk data read from a file as the connection
    /// takes it, so a file of any size goes without being held in memory
    /// (SDS FS_Retrieve sends the file 10000 bytes at a time). `failed`
    /// is the abort (error and arguments) that answers the call if the
    /// file cannot be read to its end.
    ReturnWithFile { source: Box<FileSource>, results: Vec<u8>, failed: (u16, Vec<u8>) },
    /// A remote error: its number and arguments.
    Abort { error: u16, args: Vec<u8> },
    Reject(Reject),
    /// The call has an immediate source: take its bulk data, then finish
    /// the call with it.
    ReceiveBulk(Finish),
    /// The same, with the bulk data written to disk as it comes.
    ReceiveSpool(SpoolFinish),
    /// Return the results, and the connection carries the stream from
    /// then on (GAP: a terminal session after Create).
    Stream { results: Vec<u8>, stream: Box<dyn Stream> },
    /// The answer takes a while: the connection waits for it, and other
    /// connections go on.
    Later(Later),
}

/// An answer being worked out elsewhere: asked for it again and again
/// until it gives one.
pub struct Later(pub Box<dyn FnMut() -> Option<Outcome> + Send>);

impl std::fmt::Debug for Later {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Later")
    }
}

/// Two answers not there yet are never the same.
impl PartialEq for Later {
    fn eq(&self, _: &Later) -> bool {
        false
    }
}

/// What a connection carries once a call has turned it over: data each
/// way, and attention bytes.
pub trait Stream: Send {
    /// Data from the client; `eom` ends a message.
    fn data(&mut self, sst: u8, data: &[u8], eom: bool) -> Vec<Out>;
    fn attention(&mut self, byte: u8) -> Vec<Out>;
    /// Output waiting to go.
    fn poll(&mut self) -> Vec<Out>;
}

impl PartialEq for dyn Stream {
    /// Streams are never alike.
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

impl std::fmt::Debug for dyn Stream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Stream")
    }
}

/// Why a call's bulk data did not all come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Incomplete {
    /// The client gave it up (an attention, or Courier again before its
    /// end), or it was more than a call that holds it in memory takes.
    Aborted,
    /// The disk it was being written to is full.
    DiskFull,
}

impl From<std::io::Error> for Incomplete {
    fn from(e: std::io::Error) -> Incomplete {
        use std::io::ErrorKind::{FileTooLarge, QuotaExceeded, StorageFull};
        match e.kind() {
            StorageFull | QuotaExceeded | FileTooLarge => Incomplete::DiskFull,
            _ => Incomplete::Aborted,
        }
    }
}

/// Bulk data to send: a file's content, several files' one after another,
/// or bytes in memory; its length when it was opened, read in pieces.  A
/// host text file goes with each LF turned into CR.
pub struct FileSource {
    from: Box<dyn Read + Send>,
    len: u64,
    sent: u64,
    lf_to_cr: bool,
    /// What goes in place of the data's own bytes, and where, in order.
    patches: std::collections::VecDeque<(u64, [u8; 4])>,
    /// A spool the data was made in, removed once it has been sent.
    _spool: Option<Spool>,
}

/// Files read one after another, each opened when its turn comes.
struct Files {
    open: Option<std::fs::File>,
    next: std::collections::VecDeque<std::path::PathBuf>,
}

impl Read for Files {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if let Some(f) = &mut self.open {
                let n = f.read(buf)?;
                if n > 0 || buf.is_empty() {
                    return Ok(n);
                }
            }
            let Some(path) = self.next.pop_front() else { return Ok(0) };
            self.open = Some(std::fs::File::open(path)?);
        }
    }
}

impl From<Vec<u8>> for FileSource {
    fn from(b: Vec<u8>) -> FileSource {
        let len = b.len() as u64;
        FileSource::new(std::io::Cursor::new(b), len)
    }
}

impl FileSource {
    fn new(from: impl Read + Send + 'static, len: u64) -> FileSource {
        FileSource { from: Box::new(from), len, sent: 0, lf_to_cr: false, patches: Default::default(), _spool: None }
    }

    pub fn open(path: &std::path::Path, lf_to_cr: bool) -> std::io::Result<FileSource> {
        FileSource::open_range(path, 0, u64::MAX, lf_to_cr)
    }

    /// `count` bytes of the file from byte `start` (fewer past its end).
    pub fn open_range(path: &std::path::Path, start: u64, count: u64, lf_to_cr: bool) -> std::io::Result<FileSource> {
        use std::io::Seek;
        let mut file = std::fs::File::open(path)?;
        let len = file.metadata()?.len();
        file.seek(std::io::SeekFrom::Start(start.min(len)))?;
        Ok(FileSource { lf_to_cr, ..FileSource::new(file, count.min(len.saturating_sub(start))) })
    }

    /// The files at `paths`, one after another.
    pub fn chain(paths: Vec<std::path::PathBuf>) -> std::io::Result<FileSource> {
        let mut len = 0;
        for p in &paths {
            len += p.metadata()?.len();
        }
        Ok(FileSource::new(Files { open: None, next: paths.into() }, len))
    }

    /// `head`, then this.
    pub fn after(self, head: Vec<u8>) -> FileSource {
        let len = self.len + head.len() as u64;
        FileSource { from: Box::new(std::io::Cursor::new(head).chain(self.from)), len, ..self }
    }

    /// This with `patches` in place of the bytes from each one's place on;
    /// they are in order, and none runs into the next.
    pub fn patched(self, patches: Vec<(u64, [u8; 4])>) -> FileSource {
        FileSource { patches: patches.into(), ..self }
    }

    /// What was written to a spool, which goes when this does.
    pub fn from_spool(mut spool: Spool) -> std::io::Result<FileSource> {
        let (file, len) = (spool.reopen()?, spool.len());
        Ok(FileSource { _spool: Some(spool), ..FileSource::new(file, len) })
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    /// All of it, for a test to compare.
    #[cfg(test)]
    pub fn whole(self) -> Vec<u8> {
        self.read_all(usize::MAX).expect("all of the file")
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The next piece, at most `max` bytes, and whether it is the last;
    /// Err if the file ends early or cannot be read.
    pub fn read_piece(&mut self, max: usize) -> std::io::Result<(Vec<u8>, bool)> {
        let want = usize::try_from(self.len - self.sent).unwrap_or(usize::MAX).min(max);
        let mut piece = vec![0; want];
        self.from.read_exact(&mut piece)?;
        if self.lf_to_cr {
            for b in &mut piece {
                if *b == b'\n' {
                    *b = b'\r';
                }
            }
        }
        while let Some(&(at, bytes)) = self.patches.front().filter(|p| p.0 < self.sent + want as u64) {
            for (i, b) in (at..).zip(bytes) {
                if let Some(to) = i.checked_sub(self.sent).and_then(|i| piece.get_mut(i as usize)) {
                    *to = b;
                }
            }
            // The rest of one goes into the next piece.
            if at + 4 > self.sent + want as u64 {
                break;
            }
            self.patches.pop_front();
        }
        self.sent += want as u64;
        Ok((piece, self.sent == self.len))
    }

    /// All of it in memory, for an answer that cannot be streamed; None
    /// past `max` bytes or if it cannot be read.
    pub fn read_all(mut self, max: usize) -> Option<Vec<u8>> {
        if self.len > max as u64 {
            return None;
        }
        let mut all = Vec::new();
        loop {
            let (piece, last) = self.read_piece(SEND_PIECE).ok()?;
            all.extend_from_slice(&piece);
            if last {
                return Some(all);
            }
        }
    }
}

impl Read for FileSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let (piece, _) = self.read_piece(buf.len())?;
        buf[..piece.len()].copy_from_slice(&piece);
        Ok(piece.len())
    }
}

impl PartialEq for FileSource {
    /// Open files are never alike.
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

impl std::fmt::Debug for FileSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FileSource({} bytes)", self.len)
    }
}

/// The rest of a call that takes bulk data from the client.
pub struct Finish(pub Box<dyn FnOnce(Result<Vec<u8>, Incomplete>) -> Outcome + Send>);

impl Finish {
    pub fn outcome(f: impl FnOnce(Result<Vec<u8>, Incomplete>) -> Outcome + Send + 'static) -> Outcome {
        Outcome::ReceiveBulk(Finish(Box::new(f)))
    }
}

impl std::fmt::Debug for Finish {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Finish")
    }
}

/// Two calls still waiting for bulk data are never the same.
impl PartialEq for Finish {
    fn eq(&self, _: &Finish) -> bool {
        false
    }
}

/// A malformed argument (too short, or a value out of range).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed;

/// Courier's standard representation, read from a message.
pub struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8]) -> Reader<'a> {
        Reader { b, at: 0 }
    }

    pub fn word(&mut self) -> Result<u16, Malformed> {
        let w = self.b.get(self.at..self.at + 2).ok_or(Malformed)?;
        self.at += 2;
        Ok(u16::from_be_bytes([w[0], w[1]]))
    }

    pub fn long(&mut self) -> Result<u32, Malformed> {
        Ok(u32::from(self.word()?) << 16 | u32::from(self.word()?))
    }

    /// A NetworkAddress, as `Addr::bytes` marshals it.
    pub fn address(&mut self) -> Result<Addr, Malformed> {
        let mut w = [0u16; 6];
        for w in &mut w {
            *w = self.word()?;
        }
        let b: Vec<u8> = w.iter().flat_map(|w| w.to_be_bytes()).collect();
        Ok(Addr::read(&b))
    }

    pub fn bool(&mut self) -> Result<bool, Malformed> {
        Ok(self.word()? != 0)
    }

    /// The length of a SEQUENCE that may have no more than `most`.
    pub fn count(&mut self, most: u16) -> Result<u16, Malformed> {
        self.word().and_then(|n| if n > most { Err(Malformed) } else { Ok(n) })
    }

    /// A STRING: its byte count, the bytes, a pad byte to a word.
    pub fn string(&mut self) -> Result<String, Malformed> {
        let n = usize::from(self.word()?);
        let s = self.b.get(self.at..self.at + n).ok_or(Malformed)?;
        self.at += n + (n & 1);
        Ok(s.iter().map(|&c| char::from(c)).collect())
    }

    /// A SEQUENCE OF UNSPECIFIED.
    pub fn words(&mut self) -> Result<Vec<u16>, Malformed> {
        let n = self.word()?;
        (0..n).map(|_| self.word()).collect()
    }

    /// The next `n` bytes.
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], Malformed> {
        let b = self.rest().get(..n).ok_or(Malformed)?;
        self.at += n;
        Ok(b)
    }

    pub fn rest(&self) -> &'a [u8] {
        &self.b[self.at.min(self.b.len())..]
    }
}

/// A BulkData1 source or sink descriptor (BulkData1.cr).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bulk {
    Null,
    /// The data follows the call (a source) or goes before the results
    /// (a sink), on the same connection.
    Immediate,
    /// Passive or active: a third-party transfer arranged elsewhere, which
    /// this server does not make.
    Elsewhere,
}

impl Reader<'_> {
    /// A descriptor: its designator, and for passive and active the
    /// network (2 words), host (3) and identifier (host 3, relative 2).
    pub fn bulk(&mut self) -> Result<Bulk, Malformed> {
        Ok(match self.word()? {
            0 => Bulk::Null,
            1 => Bulk::Immediate,
            2 | 3 => {
                for _ in 0..10 {
                    self.word()?;
                }
                Bulk::Elsewhere
            }
            _ => return Err(Malformed),
        })
    }
}

/// Courier's standard representation, written.
#[derive(Default)]
pub struct Writer {
    pub b: Vec<u8>,
}

impl Writer {
    pub fn word(&mut self, w: u16) -> &mut Self {
        self.b.extend_from_slice(&w.to_be_bytes());
        self
    }

    pub fn long(&mut self, l: u32) -> &mut Self {
        self.b.extend_from_slice(&l.to_be_bytes());
        self
    }

    pub fn bool(&mut self, v: bool) -> &mut Self {
        self.word(u16::from(v))
    }

    pub fn string(&mut self, s: &str) -> &mut Self {
        let bytes: Vec<u8> = s.chars().map(|c| u8::try_from(c).unwrap_or(b'?')).collect();
        self.word(bytes.len() as u16);
        self.b.extend_from_slice(&bytes);
        if bytes.len() & 1 == 1 {
            self.b.push(0);
        }
        self
    }

    /// Words of a record or an array: without a sequence's count.
    pub fn plain(&mut self, w: &[u16]) -> &mut Self {
        for &w in w {
            self.word(w);
        }
        self
    }

    pub fn words(&mut self, w: &[u16]) -> &mut Self {
        self.word(w.len() as u16);
        for &x in w {
            self.word(x);
        }
        self
    }

    pub fn bytes(&mut self, b: &[u8]) -> &mut Self {
        self.b.extend_from_slice(b);
        self
    }

    pub fn done(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.b)
    }
}

/// A call, as it arrived.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub tid: u16,
    pub program: u32,
    pub version: u16,
    pub procedure: u16,
    pub args: Vec<u8>,
}

impl Call {
    /// Parse a call message (its type word included).
    pub fn parse(msg: &[u8]) -> Option<Call> {
        let mut r = Reader::new(msg);
        if r.word().ok()? != CALL {
            return None;
        }
        let (tid, program, version, procedure) = (r.word().ok()?, r.long().ok()?, r.word().ok()?, r.word().ok()?);
        Some(Call { tid, program, version, procedure, args: r.rest().to_vec() })
    }
}

/// The rest of a call that takes bulk data onto disk: the spool it
/// goes into, and what is done with it once it is all there.
pub struct SpoolFinish(pub Spool, pub Box<dyn FnOnce(Result<Spool, Incomplete>) -> Outcome + Send>);

impl SpoolFinish {
    pub fn outcome(spool: Spool, f: impl FnOnce(Result<Spool, Incomplete>) -> Outcome + Send + 'static) -> Outcome {
        Outcome::ReceiveSpool(SpoolFinish(spool, Box::new(f)))
    }
}

impl std::fmt::Debug for SpoolFinish {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "SpoolFinish({:?})", self.0)
    }
}

impl PartialEq for SpoolFinish {
    fn eq(&self, _: &SpoolFinish) -> bool {
        false
    }
}

/// A call waiting for bulk data, given `data` as all of it: for tests
/// that drive procedures without a connection.
#[cfg(test)]
pub fn give_bulk(o: Outcome, data: &[u8]) -> Outcome {
    end_bulk(o, Ok(data))
}

/// The same, with bulk data that may not have come to its end.
#[cfg(test)]
pub fn end_bulk(o: Outcome, data: Result<&[u8], Incomplete>) -> Outcome {
    match o {
        Outcome::ReceiveBulk(f) => (f.0)(data.map(<[u8]>::to_vec)),
        Outcome::ReceiveSpool(mut s) => {
            let got = data.and_then(|d| s.0.write(d).map_err(Incomplete::from));
            Into::Disk(s).finish(got)
        }
        o => panic!("no bulk data was asked for: {o:?}"),
    }
}

/// What a call over a session of its own gave a test: the reply without
/// its type and transaction, the bytes of bulk data before it, and the
/// most of them given out at once.
#[cfg(test)]
pub struct Called {
    pub kind: u16,
    pub reply: Vec<u8>,
    pub bulk: u64,
    pub largest: usize,
}

/// Make `call` over a session, as a connection does, with `bulk` bytes of
/// immediate source.
#[cfg(test)]
pub fn call_over_session(call: &Call, bulk: Option<u64>, to: &dyn Dispatch) -> Called {
    let mut c = Session::default();
    c.data(0, &[0, 3, 0, 3], false, to);
    let msg = Writer::default().word(CALL).word(call.tid).long(call.program).word(call.version).word(call.procedure).bytes(&call.args).done();
    let mut out = c.data(0, &msg, true, to);
    if let Some(mut left) = bulk {
        let piece = vec![b'x'; 1 << 20];
        while left > 0 && out.is_empty() {
            let n = left.min(piece.len() as u64);
            left -= n;
            out = c.data(SST_BULK, &piece[..n as usize], left == 0, to);
        }
        assert_eq!(left, 0, "answered before all of it came: {:?}", out[0].data);
    }
    let mut got = Called { kind: 0, reply: Vec::new(), bulk: 0, largest: 0 };
    loop {
        for o in out.drain(..) {
            if o.sst == SST_BULK {
                got.bulk += o.data.len() as u64;
                got.largest = got.largest.max(o.data.len());
            } else {
                got.kind = u16::from_be_bytes([o.data[0], o.data[1]]);
                got.reply = o.data[4..].to_vec();
                return got;
            }
        }
        out = c.poll();
        assert!(!out.is_empty(), "no answer");
    }
}

/// The message answering call `tid` with `outcome`, and the bulk data that
/// goes before it.
pub fn answer(tid: u16, outcome: Outcome) -> (Option<Vec<u8>>, Vec<u8>) {
    let mut w = Writer::default();
    match outcome {
        Outcome::Return(results) => (None, w.word(RETURN).word(tid).bytes(&results).done()),
        Outcome::ReturnWithBulk { bulk, results } => (Some(bulk), w.word(RETURN).word(tid).bytes(&results).done()),
        // Only a session streams a file; an answer made whole carries it
        // whole, as far as memory allows.
        Outcome::ReturnWithFile { source, results, failed } => match source.read_all(MAX_BULK) {
            Some(bulk) => (Some(bulk), w.word(RETURN).word(tid).bytes(&results).done()),
            None => (None, w.word(ABORT).word(tid).word(failed.0).bytes(&failed.1).done()),
        },
        Outcome::Abort { error, args } => (None, w.word(ABORT).word(tid).word(error).bytes(&args).done()),
        // A call cannot wait for bulk data twice.
        Outcome::ReceiveBulk(_) | Outcome::ReceiveSpool(_) => (None, w.word(REJECT).word(tid).word(3).done()),
        // Only a session waits.
        Outcome::Later(_) => (None, w.word(REJECT).word(tid).word(3).done()),
        Outcome::Stream { results, .. } => (None, w.word(RETURN).word(tid).bytes(&results).done()),
        Outcome::Reject(reason) => {
            w.word(REJECT).word(tid);
            match reason {
                Reject::NoSuchProgram => w.word(0),
                Reject::NoSuchVersion { low, high } => w.word(1).word(low).word(high),
                Reject::NoSuchProcedure => w.word(2),
                Reject::InvalidArguments => w.word(3),
            };
            (None, w.done())
        }
    }
}

/// The remote programs a session serves.
pub trait Dispatch {
    fn call(&self, call: &Call) -> Outcome;

    /// Whether an expedited call gets no answer at all, as from a server
    /// that leaves a poll to the others.
    fn leaves_to_others(&self, _: &Call) -> bool {
        false
    }
}

/// Where a session has got to.
enum Phase {
    /// Waiting for the client's version pair.
    Versions,
    Open,
    /// Taking a call's bulk data (subsequence type 1, to its end of
    /// message) before finishing it.
    Receiving { tid: u16, into: Into },
    /// Sending a file, or much data, as a call's bulk data, a piece each time the
    /// connection has room, then the call's results.
    Sending { tid: u16, source: Box<FileSource>, results: Vec<u8>, failed: (u16, Vec<u8>) },
    /// Waiting for a call's answer to be worked out.
    Waiting { tid: u16, later: Later },
    /// The connection is a stream now.
    Stream(Box<dyn Stream>),
    /// The client's versions did not take in ours: closing.
    Ended,
}

/// Where bulk data being taken goes.
enum Into {
    Memory { finish: Finish, data: Vec<u8> },
    Disk(SpoolFinish),
}

impl Into {
    fn len(&self) -> u64 {
        match self {
            Into::Memory { data, .. } => data.len() as u64,
            Into::Disk(s) => s.0.len(),
        }
    }

    /// Take more; Err when it cannot be (too much for memory, or the disk
    /// refused it).
    fn take(&mut self, more: &[u8]) -> Result<(), Incomplete> {
        match self {
            Into::Memory { data, .. } if data.len() + more.len() > MAX_BULK => Err(Incomplete::Aborted),
            Into::Memory { data, .. } => {
                data.extend_from_slice(more);
                Ok(())
            }
            Into::Disk(s) => s.0.write(more).map_err(Incomplete::from),
        }
    }

    fn finish(self, got: Result<(), Incomplete>) -> Outcome {
        match self {
            Into::Memory { finish, data } => (finish.0)(got.map(|()| data)),
            Into::Disk(SpoolFinish(mut spool, finish)) => {
                let got = got.and_then(|()| spool.close().map_err(Incomplete::from));
                finish(got.map(|()| spool))
            }
        }
    }
}

/// One Courier session on an SPP connection.
pub struct Session {
    phase: Phase,
    input: Vec<u8>,
}

impl Default for Session {
    fn default() -> Session {
        Session { phase: Phase::Versions, input: Vec::new() }
    }
}

/// The packets that carry a call's answer.
fn answer_out(tid: u16, outcome: Outcome, out: &mut Vec<Out>) {
    let (bulk, reply) = answer(tid, outcome);
    if let Some(bulk) = bulk {
        out.push(Out { sst: SST_BULK, data: bulk, eom: true, attention: false });
    }
    out.push(Out { sst: SST_COURIER, data: reply, eom: true, attention: false });
}

impl Session {
    /// Data from the client; what to send back.
    pub fn data(&mut self, sst: u8, data: &[u8], eom: bool, programs: &dyn Dispatch) -> Vec<Out> {
        if let Phase::Stream(s) = &mut self.phase {
            return s.data(sst, data, eom);
        }
        let mut out = Vec::new();
        if let Phase::Receiving { into, .. } = &mut self.phase {
            if sst != SST_BULK {
                // The subsequence type changed before the end of the
                // message: the source gave the transfer up (GlobalView
                // NSDataStreamImpl), and what follows is Courier again.
                self.finish_bulk(Err(Incomplete::Aborted), &mut out);
            } else {
                match into.take(data) {
                    Err(why) => self.finish_bulk(Err(why), &mut out),
                    Ok(()) if eom => self.finish_bulk(Ok(()), &mut out),
                    Ok(()) => {}
                }
                return out;
            }
        }
        if sst != SST_COURIER {
            // Bulk data no call asked for.
            return out;
        }
        if self.input.len() + data.len() > MAX_MESSAGE {
            self.input.clear();
            return out;
        }
        self.input.extend_from_slice(data);
        if matches!(self.phase, Phase::Versions) && self.input.len() >= 4 {
            let mut r = Reader::new(&self.input);
            let (low, high) = (r.word().unwrap_or(0), r.word().unwrap_or(0));
            self.input.drain(..4);
            // Our version pair goes back whatever the client's, and a
            // range without ours ends the connection (Services 11.2 Pilot
            // CourierImplS.4: the pair is written, then the connection is
            // deleted when 3 is outside the client's range).
            out.push(Out { sst: SST_COURIER, data: Writer::default().word(VERSION).word(VERSION).done(), eom: false, attention: false });
            if !(low..=high).contains(&VERSION) {
                self.phase = Phase::Ended;
                self.input.clear();
                out.push(Out { sst: super::spp::SST_END, data: Vec::new(), eom: true, attention: false });
                return out;
            }
            self.phase = Phase::Open;
        }
        if matches!(self.phase, Phase::Ended) {
            self.input.clear();
            return out;
        }
        if eom && matches!(self.phase, Phase::Open) {
            let msg = std::mem::take(&mut self.input);
            if let Some(call) = Call::parse(&msg) {
                self.respond(call.tid, programs.call(&call), &mut out);
            }
        }
        out
    }

    /// Send a call's answer, or start on what it needs first.
    fn respond(&mut self, tid: u16, outcome: Outcome, out: &mut Vec<Out>) {
        match outcome {
            Outcome::ReceiveBulk(finish) => self.phase = Phase::Receiving { tid, into: Into::Memory { finish, data: Vec::new() } },
            Outcome::ReceiveSpool(s) => self.phase = Phase::Receiving { tid, into: Into::Disk(s) },
            Outcome::ReturnWithFile { source, results, failed } => {
                self.phase = Phase::Sending { tid, source, results, failed };
                out.extend(self.send_piece());
            }
            // Too much for the connection's queue at once: it goes
            // as a file does.  Memory never fails to be read.
            Outcome::ReturnWithBulk { bulk, results } if bulk.len() > SEND_PIECE => {
                self.phase = Phase::Sending { tid, source: Box::new(bulk.into()), results, failed: (0, Vec::new()) };
                out.extend(self.send_piece());
            }
            Outcome::Stream { results, mut stream } => {
                answer_out(tid, Outcome::Return(results), out);
                out.extend(stream.poll());
                self.phase = Phase::Stream(stream);
            }
            Outcome::Later(later) => {
                self.phase = Phase::Waiting { tid, later };
                out.extend(self.answer_waiting());
            }
            outcome => answer_out(tid, outcome, out),
        }
    }

    /// The answer the connection waits for, once it is there.
    fn answer_waiting(&mut self) -> Vec<Out> {
        let mut out = Vec::new();
        if let Phase::Waiting { tid, later } = &mut self.phase {
            let tid = *tid;
            if let Some(outcome) = (later.0)() {
                self.phase = Phase::Open;
                self.respond(tid, outcome, &mut out);
            }
        }
        out
    }

    /// Output a stream has waiting.
    pub fn poll(&mut self) -> Vec<Out> {
        match &mut self.phase {
            Phase::Stream(s) => s.poll(),
            Phase::Sending { .. } => self.send_piece(),
            Phase::Waiting { .. } => self.answer_waiting(),
            _ => Vec::new(),
        }
    }

    /// The next piece of a file being sent; with the last, the call's
    /// results. A file that cannot be read to its end ends the bulk data
    /// there and the call with its abort.
    fn send_piece(&mut self) -> Vec<Out> {
        let Phase::Sending { source, .. } = &mut self.phase else { return Vec::new() };
        let got = source.read_piece(SEND_PIECE);
        let (data, last, ok) = match got {
            Ok((data, last)) => (data, last, true),
            Err(_) => (Vec::new(), true, false),
        };
        let mut out = vec![Out { sst: SST_BULK, data, eom: last, attention: false }];
        if last {
            if let Phase::Sending { tid, results, failed, .. } = std::mem::replace(&mut self.phase, Phase::Open) {
                let outcome = if ok { Outcome::Return(results) } else { Outcome::Abort { error: failed.0, args: failed.1 } };
                out.push(Out { sst: SST_COURIER, data: answer(tid, outcome).1, eom: true, attention: false });
            }
        }
        out
    }

    /// A file is being sent as bulk data.
    pub fn sending(&self) -> bool {
        matches!(self.phase, Phase::Sending { .. })
    }

    /// The bytes a bulk transfer under way has brought so far.
    pub fn receiving(&self) -> Option<u64> {
        match &self.phase {
            Phase::Receiving { into, .. } => Some(into.len()),
            _ => None,
        }
    }

    /// An attention from the client: a bulk data source giving up, or a
    /// stream's control.
    pub fn attention(&mut self, byte: u8) -> Vec<Out> {
        if let Phase::Stream(s) = &mut self.phase {
            return s.attention(byte);
        }
        let mut out = Vec::new();
        if matches!(self.phase, Phase::Receiving { .. }) {
            self.finish_bulk(Err(Incomplete::Aborted), &mut out);
        }
        // The sink gave up a file being sent: the bulk data ends there and
        // the call with its abort.
        if self.sending() {
            if let Phase::Sending { tid, failed, .. } = std::mem::replace(&mut self.phase, Phase::Open) {
                out.push(Out { sst: SST_BULK, data: Vec::new(), eom: true, attention: false });
                out.push(Out { sst: SST_COURIER, data: answer(tid, Outcome::Abort { error: failed.0, args: failed.1 }).1, eom: true, attention: false });
            }
        }
        out
    }

    fn finish_bulk(&mut self, got: Result<(), Incomplete>, out: &mut Vec<Out>) {
        if let Phase::Receiving { tid, into } = std::mem::replace(&mut self.phase, Phase::Open) {
            answer_out(tid, into.finish(got), out);
        }
    }
}

/// An expedited call over the Packet Exchange (PEX client type 2: the
/// expanding ring broadcast for servers, XNSServerLocationImpl): the PEX
/// body is a version pair and a call. Returns the reply's PEX body.
pub fn expedited(pex: &[u8], programs: &dyn Dispatch) -> Option<Vec<u8>> {
    let mut r = Reader::new(pex);
    let (id, client) = (r.long().ok()?, r.word().ok()?);
    let (low, high) = (r.word().ok()?, r.word().ok()?);
    if client != PEX_EXPEDITED_COURIER || !(low..=high).contains(&VERSION) {
        return None;
    }
    let call = Call::parse(r.rest())?;
    if programs.leaves_to_others(&call) {
        return None;
    }
    let (None, reply) = answer(call.tid, programs.call(&call)) else { return None };
    Some(Writer::default().long(id).word(PEX_EXPEDITED_COURIER).word(VERSION).word(VERSION).bytes(&reply).done())
}

/// The PEX client type of an expedited Courier call.
pub const PEX_EXPEDITED_COURIER: u16 = 2;

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer that takes a while and is then larger than one piece.
    struct Late;
    impl Dispatch for Late {
        fn call(&self, _: &Call) -> Outcome {
            let mut turns = 3;
            Outcome::Later(Later(Box::new(move || {
                turns -= 1;
                (turns == 0).then(|| Outcome::ReturnWithBulk { bulk: vec![7; 3 * SEND_PIECE], results: vec![0, 1] })
            })))
        }
    }

    #[test]
    fn an_answer_that_took_a_while_goes_out_in_pieces_as_any_other() {
        let mut c = Session::default();
        c.data(0, &[0, 3, 0, 3], false, &Late);
        let call = Writer::default().word(CALL).word(9).long(1).word(1).word(0).done();
        assert!(c.data(0, &call, true, &Late).is_empty());
        let sent: Vec<Out> = (0..8).flat_map(|_| c.poll()).collect();
        assert_eq!(sent.iter().map(|o| o.data.len()).max(), Some(SEND_PIECE));
        assert_eq!(sent.iter().filter(|o| o.sst == SST_BULK).map(|o| o.data.len()).sum::<usize>(), 3 * SEND_PIECE);
        assert_eq!(sent.last().map(|o| o.data.clone()), Some(vec![0, 2, 0, 9, 0, 1]));
    }

    struct Echo;
    impl Dispatch for Echo {
        fn call(&self, call: &Call) -> Outcome {
            match call.procedure {
                0 => Outcome::Return(call.args.clone()),
                1 => Outcome::ReturnWithBulk { bulk: vec![1, 2], results: vec![] },
                2 => Finish::outcome(|got| match got {
                    Ok(data) => Outcome::Return(vec![0, data.len() as u8]),
                    Err(_) => Outcome::Abort { error: 14, args: vec![0, 0] },
                }),
                _ => Outcome::Reject(Reject::NoSuchProcedure),
            }
        }
    }

    fn call(tid: u16, procedure: u16, args: &[u8]) -> Vec<u8> {
        Writer::default().word(CALL).word(tid).long(2).word(2).word(procedure).bytes(args).done()
    }

    #[test]
    fn versions_without_ours_get_our_pair_and_the_connection_ends() {
        // Services 11.2 Pilot CourierImplS.4: the server's pair goes
        // back, then a range without 3 deletes the connection.
        let mut s = Session::default();
        let mut first = Writer::default().word(4).word(5).done();
        first.extend(call(7, 0, &[0, 9]));
        let out = s.data(0, &first, true, &Echo);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0], Out { sst: 0, data: vec![0, 3, 0, 3], eom: false, attention: false });
        assert_eq!(out[1].sst, crate::xns::spp::SST_END);
        assert!(s.data(0, &call(8, 0, &[]), true, &Echo).is_empty(), "no calls after");
    }

    #[test]
    fn a_session_answers_the_version_pair_then_each_call_message() {
        let mut s = Session::default();
        let mut first = Writer::default().word(3).word(3).done();
        first.extend(call(7, 0, &[0, 9]));
        let out = s.data(0, &first, true, &Echo);
        assert_eq!(out[0], Out { sst: 0, data: vec![0, 3, 0, 3], eom: false, attention: false });
        assert_eq!(out[1], Out { sst: 0, data: vec![0, 2, 0, 7, 0, 9], eom: true, attention: false });
        // A call split over packets is answered at its end of message.
        let msg = call(8, 1, &[]);
        assert!(s.data(0, &msg[..4], false, &Echo).is_empty());
        let out = s.data(0, &msg[4..], true, &Echo);
        assert_eq!(out[0], Out { sst: SST_BULK, data: vec![1, 2], eom: true, attention: false });
        assert_eq!(out[1].data, vec![0, 2, 0, 8]);
        let out = s.data(0, &call(9, 5, &[]), true, &Echo);
        assert_eq!(out[0].data, vec![0, 1, 0, 9, 0, 2]);
    }

    #[test]
    fn a_call_with_a_source_takes_its_bulk_data_before_it_returns() {
        let mut s = Session::default();
        assert_eq!(s.data(0, &[0, 3, 0, 3], false, &Echo).len(), 1);
        assert!(s.data(0, &call(1, 2, &[]), true, &Echo).is_empty(), "no answer until the data is in");
        assert!(s.data(SST_BULK, &[9; 5], false, &Echo).is_empty());
        let out = s.data(SST_BULK, &[9; 3], true, &Echo);
        assert_eq!(out, vec![Out { sst: 0, data: vec![0, 2, 0, 1, 0, 8], eom: true, attention: false }]);
        // A source that gives up with an attention.
        assert!(s.data(0, &call(2, 2, &[]), true, &Echo).is_empty());
        let out = s.attention(0);
        assert_eq!(out[0].data, vec![0, 3, 0, 2, 0, 14, 0, 0], "an abort");
        // And calls go on as before.
        assert_eq!(s.data(0, &call(3, 0, &[]), true, &Echo)[0].data, vec![0, 2, 0, 3]);
    }

    #[test]
    fn a_source_that_goes_back_to_courier_before_the_end_aborts_its_transfer_and_the_call_is_heard() {
        let mut s = Session::default();
        assert_eq!(s.data(0, &[0, 3, 0, 3], false, &Echo).len(), 1);
        assert!(s.data(0, &call(1, 2, &[]), true, &Echo).is_empty());
        assert!(s.data(SST_BULK, &[9; 5], false, &Echo).is_empty());
        let out = s.data(0, &call(2, 0, &[]), true, &Echo);
        assert_eq!(out[0].data, vec![0, 3, 0, 1, 0, 14, 0, 0], "the transfer is answered as aborted");
        assert_eq!(out[1].data, vec![0, 2, 0, 2], "and the next call is answered");
    }

    #[test]
    fn strings_pad_to_a_word_and_read_back() {
        let b = Writer::default().string("abc").string("de").done();
        assert_eq!(b, vec![0, 3, b'a', b'b', b'c', 0, 0, 2, b'd', b'e']);
        let mut r = Reader::new(&b);
        assert_eq!((r.string().unwrap(), r.string().unwrap()), ("abc".to_string(), "de".to_string()));
        assert_eq!(r.string(), Err(Malformed));
    }
}
