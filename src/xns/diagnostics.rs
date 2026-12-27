//! The on-line diagnostics between servers, as Services 11.2's
//! DiagnosticsConfig has them: the echo test itself (`EtherDiagEchoImpl`),
//! Courier program 50 version 1, "CommOnlineDiags" (`DiagServer` entry 5),
//! which runs one here for another server, and the calls of program 51
//! version 1 (`DiagClient` entry 8) that tell that server how it goes.
//!
//! Program 50:
//!
//! - 2 [interface: CARDINAL] → [37 LONG CARDINALs, time: Time]: the
//!   Ethernet counters, in the order Show Ethernet Statistics lists them.
//! - 3 [] → [packets, bytes: LONG CARDINAL, time: Time]: what the echo
//!   server echoed.
//! - 4 [destination: NetworkAddress, feedback: BOOLEAN, plan] → [test: two
//!   words]: start an echo test from here.
//! - 5 [stop: BOOLEAN, test] → [18 LONG CARDINALs, delays: SEQUENCE 26 OF
//!   [limit, count: CARDINAL]]: its counts so far.
//! - 1, 6 and 7 are the tests of the auto-dialer and of RS-232-C lines,
//!   which a Drongo server has not got: remote error 2, "no RS232C
//!   hardware" (1).
//!
//! Remote error 1 is a test that could not start (0) or is not, or no
//! longer, here (2).
//!
//! Services 5.0 has version 0 of both (its `DiagServer` and `DiagClient`):
//! the caller of 4 names no plan (`Plan::of_version_0` is its server's
//! own) and no test is named anywhere, since a caller has only one.
//!
//! Program 51, which the caller of 4 answers if it asked for feedback: 8
//! [event: CARDINAL, test] → [], something happened in the test.
//!
//! Unlike Services, which keeps a test until it is stopped, a server here
//! runs at most `MAX_TESTS` for others, and drops one nobody has asked
//! about for `FORGOTTEN`.

use super::client::{self, Echoer, Endpoint, Reply};
use super::courier::{Malformed, Outcome, Reader, Reject, Writer};
use super::filing::tree::XEROX_EPOCH;
use super::idp::Addr;
use crate::net::{EtherCount, EtherStats};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const PROGRAM: u32 = 50;
const FEEDBACK_PROGRAM: u32 = 51;
pub const VERSION: u16 = 1;
/// The oldest version, of Services 5.0.
pub const OLDEST: u16 = 0;
pub const NAME: &str = "CommOnlineDiags";

const DIALER_TEST: u16 = 1;
const ETHERNET_STATISTICS: u16 = 2;
const ECHO_SERVER: u16 = 3;
const START_ECHO: u16 = 4;
const ECHO_RESULTS: u16 = 5;
const START_RS232C: u16 = 6;
const RS232C_RESULTS: u16 = 7;
const ECHO_EVENT: u16 = 8;

/// The remote errors: of the echo test, and of the RS-232-C ones.
const ECHO_ERROR: u16 = 1;
const RS232C_ERROR: u16 = 2;
const NOT_STARTED: u16 = 0;
const NO_SUCH_TEST: u16 = 2;
const NO_HARDWARE: u16 = 1;

/// The largest echo packet, sequence number included, whatever is asked.
const MAX_PACKET: u16 = 544;
/// How long an answer is waited for: this, and `PER_HOP` more for each
/// router on the way.
const ANSWER: Duration = Duration::from_millis(1500);
const PER_HOP: Duration = Duration::from_secs(4);
/// The most echo tests run here for other servers at once.
const MAX_TESTS: usize = 4;
const FORGOTTEN: Duration = Duration::from_secs(600);
/// The most events kept for one who has not asked for them yet.
const MAX_EVENTS: usize = 4096;
/// The longest a test sleeps or listens before it looks whether it is to
/// stop.
const TURN: Duration = Duration::from_millis(50);
/// The round trips the delays are counted under, in milliseconds.
const LIMITS: [u16; 26] = [5, 6, 7, 8, 9, 10, 15, 20, 25, 30, 35, 40, 45, 50, 60, 80, 100, 150, 200, 250, 300, 400, 500, 600, 1000, 2000];

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the words after an echo packet's sequence number are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    Zeros,
    Ones,
    /// Each word is one more than the one before it, the sequence number
    /// the first.
    Incrementing,
    Constant(u16),
}

/// An echo test asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub to: Addr,
    /// How many packets go at most; 0 is any number.
    pub count: u16,
    /// Packets go for this long.
    pub duration: Duration,
    /// The packets' sizes in bytes, sequence number included.
    pub sizes: (u16, u16),
    pub pattern: Pattern,
    pub pace: Pace,
    /// Whether answers are compared with what went.
    pub check: bool,
}

/// When the next packet goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// Once the last one is answered or given up.
    Answered,
    /// This long after the last one.
    Every(Duration),
}

impl Plan {
    /// The arguments of procedure 4.
    fn write(&self, feedback: bool, w: &mut Writer) {
        w.bytes(&self.to.bytes());
        let (pattern, constant) = match self.pattern {
            Pattern::Zeros => (0, 0),
            Pattern::Ones => (1, 0),
            Pattern::Incrementing => (2, 0),
            Pattern::Constant(c) => (3, c),
        };
        let (wait, delay) = match self.pace {
            Pace::Answered => (true, 0),
            Pace::Every(d) => (false, u16::try_from(d.as_millis()).unwrap_or(u16::MAX)),
        };
        w.bool(feedback).word(self.count).long(u32::try_from(self.duration.as_millis()).unwrap_or(u32::MAX));
        w.plain(&[self.sizes.0, self.sizes.1, pattern, constant]).bool(wait).word(delay).bool(self.check).word(0);
    }

    /// What a server runs for a caller of version 0 (Services 5.0
    /// `DiagServer`).
    fn of_version_0(to: Addr) -> Plan {
        Plan { to, count: u16::MAX, duration: Duration::from_secs(60), sizes: (2, 512), pattern: Pattern::Incrementing, pace: Pace::Answered, check: true }
    }

    /// The same read, with whether feedback is asked for.
    fn read(r: &mut Reader) -> Result<(Plan, bool), Malformed> {
        let to = r.address()?;
        let feedback = r.bool()?;
        let (count, duration) = (r.word()?, Duration::from_millis(r.long()?.into()));
        let sizes = (r.word()?, r.word()?);
        let (pattern, constant) = (r.word()?, r.word()?);
        let pattern = match pattern {
            1 => Pattern::Ones,
            2 => Pattern::Incrementing,
            3 => Pattern::Constant(constant),
            _ => Pattern::Zeros,
        };
        let (wait, delay) = (r.bool()?, r.word()?);
        let pace = if wait { Pace::Answered } else { Pace::Every(Duration::from_millis(delay.into())) };
        let check = r.bool()?;
        r.word()?;
        Ok((Plan { to, count, duration, sizes, pattern, pace, check }, feedback))
    }

    /// The smallest and largest packet in words, sequence number included.
    fn words(&self) -> (usize, usize) {
        let words = |bytes: u16| usize::from(bytes.min(MAX_PACKET) / 2).max(1);
        let (a, b) = (words(self.sizes.0), words(self.sizes.1));
        (a.min(b), a.max(b))
    }
}

/// The data after sequence number `seq` of a packet of `words` words.
fn data(pattern: Pattern, seq: u16, words: usize) -> Vec<u8> {
    let word = |i: usize| match pattern {
        Pattern::Zeros => 0,
        Pattern::Ones => 0xffff,
        Pattern::Incrementing => seq.wrapping_add(i as u16),
        Pattern::Constant(c) => c,
    };
    (1..words).flat_map(|i| word(i).to_be_bytes()).collect()
}

/// What happens in an echo test, by its number in the protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Event {
    Good,
    /// An answer to a packet given up before.
    Late,
    TimedOut,
    BadData,
    /// The largest packet has gone; the smallest is next.
    Largest,
    /// An answer to nothing sent.
    Unexpected,
}

impl Event {
    /// The character that shows it (`EchoTestImpl` entry 21).
    pub fn mark(self) -> char {
        match self {
            Event::Good => '!',
            Event::Late => '#',
            Event::TimedOut => '?',
            Event::BadData => '~',
            Event::Largest => ':',
            Event::Unexpected => '*',
        }
    }
}

/// An echo test's counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub seconds: u32,
    pub attempted: u32,
    pub good: u32,
    pub timed_out: u32,
    pub late: u32,
    pub unexpected: u32,
    pub bad_data: u32,
    /// The good packets' average round trip, in milliseconds.
    pub average_delay: u32,
    /// How many round trips took no longer than each of `LIMITS` (the
    /// last counts the longer ones too).
    pub delays: [u16; LIMITS.len()],
}

impl Counts {
    fn round_trip(&mut self, total: &mut Duration, took: Duration) {
        self.good += 1;
        *total += took;
        self.average_delay = u32::try_from(total.as_millis() / u128::from(self.good)).unwrap_or(u32::MAX);
        let ms = took.as_millis() + 1;
        let at = LIMITS.iter().position(|&l| ms <= l.into()).unwrap_or(LIMITS.len() - 1);
        self.delays[at] = self.delays[at].wrapping_add(1);
    }

    /// Procedure 5's results.  Between the average delay and the delays
    /// are ten counters of errors on the Ethernet during the test: none on
    /// an emulated one.
    fn write(&self, w: &mut Writer) {
        for n in [self.seconds, self.attempted, self.good, self.timed_out, self.late, self.unexpected, self.bad_data, self.average_delay] {
            w.long(n);
        }
        w.plain(&[0; 20]).word(LIMITS.len() as u16);
        for (limit, n) in LIMITS.iter().zip(self.delays) {
            w.word(*limit).word(n);
        }
    }

    /// The same read; the delays are not shown to anyone.
    fn read(r: &mut Reader) -> Result<Counts, Malformed> {
        let mut n = [0u32; 8];
        for n in &mut n {
            *n = r.long()?;
        }
        let [seconds, attempted, good, timed_out, late, unexpected, bad_data, average_delay] = n;
        Ok(Counts { seconds, attempted, good, timed_out, late, unexpected, bad_data, average_delay, ..Counts::default() })
    }
}

/// An echo test under way on a thread of its own, which ends with it.
struct Running {
    counts: Arc<Mutex<Counts>>,
    stop: Arc<AtomicBool>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Running {
    fn start(ep: &Arc<Endpoint>, plan: Plan, tell: impl FnMut(Event) + Send + 'static) -> client::Result<Running> {
        let echoer = Echoer::open(ep)?;
        let answer = ANSWER + PER_HOP * u32::from(ep.hops(plan.to.net));
        let r = Running { counts: Arc::default(), stop: Arc::default() };
        let (counts, stop) = (r.counts.clone(), r.stop.clone());
        std::thread::Builder::new().name("echo test".into()).spawn(move || Echoing { echoer, plan, answer, counts, stop, tell, pending: HashMap::new(), given_up: HashSet::new(), total: Duration::ZERO }.run()).map_err(|_| client::Error::Busy)?;
        Ok(r)
    }

    fn counts(&self) -> Counts {
        *lock(&self.counts)
    }
}

/// The thread of a test.
struct Echoing<F> {
    echoer: Echoer,
    plan: Plan,
    /// How long an answer is waited for.
    answer: Duration,
    counts: Arc<Mutex<Counts>>,
    stop: Arc<AtomicBool>,
    tell: F,
    /// Sent and not answered: when, and what.
    pending: HashMap<u16, (Instant, Vec<u8>)>,
    given_up: HashSet<u16>,
    /// The good round trips together.
    total: Duration,
}

impl<F: FnMut(Event)> Echoing<F> {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn run(mut self) {
        let started = Instant::now();
        let (least, most) = self.plan.words();
        let (mut seq, mut words) = (0u16, least);
        let mut sent = 0u32;
        while !self.stopped() {
            lock(&self.counts).seconds = started.elapsed().as_secs() as u32;
            let all = self.plan.count != 0 && sent >= u32::from(self.plan.count);
            if all || started.elapsed() > self.plan.duration {
                // Nothing more goes; what is under way may still come.
                self.listen(Instant::now() + TURN, None);
                continue;
            }
            seq = seq.wrapping_add(1);
            let data = data(self.plan.pattern, seq, words);
            sent += 1;
            lock(&self.counts).attempted = sent;
            let gone = Instant::now();
            // What can't go counts as a packet nobody answers.
            let _ = self.echoer.send(self.plan.to, seq, &data);
            self.given_up.remove(&seq);
            self.pending.insert(seq, (gone, data));
            match self.plan.pace {
                Pace::Answered => self.listen(gone + self.answer, Some(seq)),
                Pace::Every(d) => self.listen(gone + d, None),
            }
            if least == most {
                continue;
            }
            words += 1;
            if words > most {
                words = least;
                (self.tell)(Event::Largest);
            }
        }
    }

    /// Take answers until `until`, or until the packet waited for is
    /// answered or given up.
    fn listen(&mut self, until: Instant, waited: Option<u16>) {
        loop {
            self.give_up();
            if self.stopped() || waited.is_some_and(|seq| !self.pending.contains_key(&seq)) {
                return;
            }
            let left = until.saturating_duration_since(Instant::now());
            match self.echoer.recv(left.min(TURN)) {
                Some(e) => self.answered(e.seq, &e.data),
                None if left.is_zero() && waited.is_none() => return,
                None => {}
            }
        }
    }

    fn answered(&mut self, seq: u16, data: &[u8]) {
        let event = {
            let mut c = lock(&self.counts);
            if let Some((when, sent)) = self.pending.remove(&seq) {
                if !self.plan.check || data.get(..sent.len()) == Some(&sent[..]) {
                    c.round_trip(&mut self.total, when.elapsed());
                    Event::Good
                } else {
                    c.bad_data += 1;
                    Event::BadData
                }
            } else if self.given_up.remove(&seq) {
                c.late += 1;
                Event::Late
            } else {
                c.unexpected += 1;
                Event::Unexpected
            }
        };
        (self.tell)(event);
    }

    /// Give up what has waited too long.
    fn give_up(&mut self) {
        let answer = self.answer;
        let old: Vec<u16> = self.pending.iter().filter(|(_, (when, _))| when.elapsed() >= answer).map(|(&seq, _)| seq).collect();
        for seq in old {
            self.pending.remove(&seq);
            self.given_up.insert(seq);
            lock(&self.counts).timed_out += 1;
            (self.tell)(Event::TimedOut);
        }
    }
}

/// A test's name in the protocol: two words its server chose.
type Handle = [u16; 2];

/// Events one waits for, the oldest first.
type Events = VecDeque<Event>;

fn keep(events: &mut Events, e: Event) {
    if events.len() < MAX_EVENTS {
        events.push_back(e);
    }
}

/// A test run for another server.
struct Lent {
    running: Running,
    /// The machine that asked in version 0, which names no test.
    unnamed: Option<[u8; 6]>,
    /// When its server last asked.
    asked: Instant,
}

/// The echo tests of this server.
#[derive(Default)]
pub struct Tests {
    /// Those it runs for others, and the number of the last one.
    lent: Mutex<(u32, HashMap<Handle, Lent>)>,
    /// The first server the last List Servers found, which Echo offers as
    /// its destination.
    pub listed: Mutex<Option<(String, Addr)>>,
}

impl Tests {
    /// Run a test for `from`, who asked in `version`.  One in version 0
    /// takes the place of the one that machine had.
    fn lend(&self, served: &Served, from: Option<Addr>, version: u16, plan: Plan, feedback: bool) -> Option<Handle> {
        let unnamed = from.filter(|_| version == OLDEST).map(|a| a.host);
        let mut lent = lock(&self.lent);
        lent.1.retain(|_, l| l.asked.elapsed() < FORGOTTEN && (unnamed.is_none() || l.unnamed != unnamed));
        if lent.1.len() >= MAX_TESTS {
            return None;
        }
        lent.0 = lent.0.wrapping_add(1);
        let handle = [lent.0 as u16, (lent.0 >> 16) as u16];
        let mut to = from.filter(|_| feedback).map(|a| Teller { ep: served.client.clone(), to: Addr { socket: crate::xns::COURIER_SOCKET, ..a }, version, test: handle, line: None });
        let running = Running::start(&served.client, plan, move |e| {
            if to.as_mut().is_some_and(|t| t.tell(e).is_none()) {
                to = None;
            }
        })
        .ok()?;
        lent.1.insert(handle, Lent { running, unnamed, asked: Instant::now() });
        Some(handle)
    }

    /// The test a machine asked for in version 0.
    fn unnamed(&self, from: Option<Addr>) -> Option<Handle> {
        let host = from?.host;
        lock(&self.lent).1.iter().find(|(_, l)| l.unnamed == Some(host)).map(|(h, _)| *h)
    }

    /// How many tests run here for others.
    #[cfg(test)]
    pub(crate) fn running(&self) -> usize {
        lock(&self.lent).1.len()
    }

    fn results(&self, test: Handle, stop: bool) -> Option<Counts> {
        let lent = &mut lock(&self.lent).1;
        let l = lent.get_mut(&test)?;
        l.asked = Instant::now();
        let counts = l.running.counts();
        if stop {
            lent.remove(&test);
        }
        Some(counts)
    }
}

/// Tells the server a test runs for what happens in it, over one
/// connection.
struct Teller {
    ep: Arc<Endpoint>,
    to: Addr,
    version: u16,
    test: Handle,
    line: Option<client::Courier>,
}

impl Teller {
    /// None once the server can't be told.
    fn tell(&mut self, e: Event) -> Option<()> {
        if self.line.is_none() {
            self.line = Some(client::Courier::open(&self.ep, self.to).ok()?);
        }
        let mut args = Writer::default();
        args.word(e as u16);
        if self.version != OLDEST {
            args.plain(&self.test);
        }
        match self.line.as_mut()?.call(FEEDBACK_PROGRAM, self.version, ECHO_EVENT, &args.done(), None) {
            Ok(Reply::Return { .. }) => Some(()),
            Ok(Reply::Abort { .. } | Reply::Reject { .. }) | Err(_) => None,
        }
    }
}

/// What the programs answer from.
#[derive(Clone)]
pub struct Served {
    pub tests: Arc<Tests>,
    pub client: Arc<Endpoint>,
    pub ethernet: Arc<EtherStats>,
}

fn refuse(error: u16, why: u16) -> Outcome {
    Outcome::Abort { error, args: Writer::default().word(why).done() }
}

/// The Ethernet counters in the order of `ShowEtherStatImpl` entry 6: the
/// echo server's two, eleven of what came, seven of what went, sixteen of
/// collisions and one more, which it does not list.  An emulated Ethernet
/// has no errors.
fn counters(c: EtherCount) -> [u32; 37] {
    let mut n = [0; 37];
    for (at, v) in [(0, c.echoed), (1, c.echo_bytes), (2, c.received), (3, c.words_received), (13, c.sent), (14, c.words_sent)] {
        // The counters of Services go round too.
        n[at] = v as u32;
    }
    n
}

/// A call of program 50 from `from`; `now` is the time in Unix seconds.
pub fn call(s: &Served, from: Option<Addr>, now: i64, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if version > VERSION {
        return Outcome::Reject(Reject::NoSuchVersion { low: OLDEST, high: VERSION });
    }
    answer(s, from, now, version, procedure, &mut Reader::new(args)).unwrap_or(Outcome::Reject(Reject::InvalidArguments))
}

fn answer(s: &Served, from: Option<Addr>, now: i64, version: u16, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
    let time = now.wrapping_add(XEROX_EPOCH) as u32;
    let mut w = Writer::default();
    match procedure {
        DIALER_TEST | START_RS232C | RS232C_RESULTS => return Ok(refuse(RS232C_ERROR, NO_HARDWARE)),
        ETHERNET_STATISTICS => {
            r.word()?;
            for n in counters(s.ethernet.read()) {
                w.long(n);
            }
            w.long(time);
        }
        ECHO_SERVER => {
            let c = s.ethernet.read();
            w.long(c.echoed as u32).long(c.echo_bytes as u32).long(time);
        }
        START_ECHO => {
            let (plan, feedback) = if version == OLDEST { (Plan::of_version_0(r.address()?), r.bool()?) } else { Plan::read(r)? };
            match s.tests.lend(s, from, version, plan, feedback) {
                Some(_) if version == OLDEST => &mut w,
                Some(test) => w.plain(&test),
                None => return Ok(refuse(ECHO_ERROR, NOT_STARTED)),
            };
        }
        ECHO_RESULTS => {
            let stop = r.bool()?;
            let test = if version == OLDEST { s.tests.unnamed(from) } else { Some([r.word()?, r.word()?]) };
            match test.and_then(|t| s.tests.results(t, stop)) {
                Some(counts) => counts.write(&mut w),
                None => return Ok(refuse(ECHO_ERROR, NO_SUCH_TEST)),
            }
        }
        _ => return Ok(Outcome::Reject(Reject::NoSuchProcedure)),
    }
    Ok(Outcome::Return(w.done()))
}

/// Why a test on another server can't go on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Net(client::Error),
    /// No diagnostics there, or none of this version.
    NotServed,
    /// Diagnostics of other versions only.
    NotThisVersion,
    /// The test is not there, or something else is wrong with the answer.
    Refused,
}

impl From<client::Error> for Failure {
    fn from(e: client::Error) -> Failure {
        Failure::Net(e)
    }
}

fn ask(ep: &Arc<Endpoint>, at: Addr, version: u16, procedure: u16, args: &[u8]) -> Result<Vec<u8>, Failure> {
    let mut c = client::Courier::open(ep, Addr { socket: crate::xns::COURIER_SOCKET, ..at })?;
    let reply = c.call(PROGRAM, version, procedure, args, None)?;
    c.close();
    match reply {
        Reply::Return { results, .. } => Ok(results),
        Reply::Reject { reason: 1, .. } => Err(Failure::NotThisVersion),
        // No such program or procedure.
        Reply::Reject { reason: 0..=2, .. } => Err(Failure::NotServed),
        Reply::Reject { .. } | Reply::Abort { .. } => Err(Failure::Refused),
    }
}

/// An echo test someone here asked for: run here, or by the server it is
/// to come from.
pub enum EchoTest {
    Here(Local),
    There { client: Arc<Endpoint>, at: Addr, version: u16, test: Handle },
}

/// A test run here, and what happened in it.
pub struct Local {
    running: Running,
    events: Arc<Mutex<Events>>,
}

impl EchoTest {
    /// Start a test here, keeping what happens in it for `events` with
    /// `feedback`.
    pub fn here(ep: &Arc<Endpoint>, plan: Plan, feedback: bool) -> Result<EchoTest, Failure> {
        let events: Arc<Mutex<Events>> = Arc::default();
        let kept = events.clone();
        let running = Running::start(ep, plan, move |e| {
            if feedback {
                keep(&mut lock(&kept), e);
            }
        })?;
        Ok(EchoTest::Here(Local { running, events }))
    }

    /// Have the server at `at` run one.  The Executive has no feedback of
    /// such a test (`EchoTestImpl` entry 20), so none is asked for and
    /// nobody here answers program 51.  A server of Services 5.0 runs its
    /// own plan ([`EchoTest::as_planned`]).
    pub fn there(ep: &Arc<Endpoint>, at: Addr, plan: Plan) -> Result<EchoTest, Failure> {
        let mut w = Writer::default();
        plan.write(false, &mut w);
        let (version, test) = match ask(ep, at, VERSION, START_ECHO, &w.done()) {
            Err(Failure::NotThisVersion) => {
                let args = Writer::default().bytes(&plan.to.bytes()).bool(false).done();
                ask(ep, at, OLDEST, START_ECHO, &args)?;
                (OLDEST, [0; 2])
            }
            results => {
                let results = results?;
                let mut r = Reader::new(&results);
                let (Ok(a), Ok(b)) = (r.word(), r.word()) else { return Err(Failure::Refused) };
                (VERSION, [a, b])
            }
        };
        Ok(EchoTest::There { client: ep.clone(), at, version, test })
    }

    /// Whether the test is run as its plan says.
    pub fn as_planned(&self) -> bool {
        !matches!(self, EchoTest::There { version: OLDEST, .. })
    }

    /// What happened since the last time.
    pub fn events(&self) -> Vec<Event> {
        match self {
            EchoTest::Here(l) => lock(&l.events).drain(..).collect(),
            EchoTest::There { .. } => Vec::new(),
        }
    }

    /// The counts so far; with `stop`, the last ones, and the test ends.
    pub fn counts(&self, stop: bool) -> Result<Counts, Failure> {
        match self {
            EchoTest::Here(l) => {
                if stop {
                    l.running.stop.store(true, Ordering::Relaxed);
                }
                Ok(l.running.counts())
            }
            EchoTest::There { client, at, version, test } => {
                let mut args = Writer::default();
                args.bool(stop);
                if *version != OLDEST {
                    args.plain(test);
                }
                let results = ask(client, *at, *version, ECHO_RESULTS, &args.done())?;
                Counts::read(&mut Reader::new(&results)).map_err(|_| Failure::Refused)
            }
        }
    }
}

#[cfg(test)]
mod tests;
