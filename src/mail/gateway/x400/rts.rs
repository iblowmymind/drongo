//! Reliable transfer (X.410, 1984): what one message transfer agent gives
//! another arrives whole, once, and is known to be kept.  Each message is
//! an activity of a session, with a confirmed point after every checkpoint
//! of it.  As Services 11.2, messages go one way only, from who set the
//! session up.

use super::ber::{cons, ctx, int, prim, read, time, uni, Element, Malformed, SET, TELETEX, UTC_TIME};
use super::session::{self, decode, Kind, Unit};
use super::transport::Transport;
use std::io::{Error, ErrorKind};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// Half duplex, minor synchronization, activities and exceptions.
const NEEDS: u16 = 0x0249;
/// Any one kind of transfer: X.400's agents.
const P1: u32 = 1;
/// Kilobytes between two points, and points sent but not yet confirmed.
const CHECKPOINT: u32 = 16;
const WINDOW: u32 = 3;
/// The largest message taken.
const MAX_MESSAGE: usize = 64 * 1024 * 1024;
/// How long the other end may take to answer (Services 11.2 waits this
/// long for a transfer).
const WAIT: Duration = Duration::from_secs(60);
const TRANSFER_WAIT: Duration = Duration::from_secs(900);
/// Why a unit's sender gives up: it cannot, or the units make no sense.
const LOCAL: u8 = 5;
/// A refusal that says why in its data.
const REFUSED_BY_USER: u8 = 2;

/// Why a session is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Busy = 0,
    CannotRecover = 1,
    /// The name or password is wrong.
    Validation = 2,
    Mode = 3,
}

#[derive(Debug)]
pub enum Trouble {
    Line(Error),
    Refused(Option<Refusal>),
    /// The other end broke the session off.
    Aborted,
    /// The other end couldn't keep a message.
    NotTaken,
    /// What came makes no sense here.
    Nonsense,
}

impl From<Error> for Trouble {
    fn from(e: Error) -> Trouble {
        if e.kind() == ErrorKind::InvalidData { Trouble::Nonsense } else { Trouble::Line(e) }
    }
}

impl From<Malformed> for Trouble {
    fn from(_: Malformed) -> Trouble {
        Trouble::Nonsense
    }
}

pub type Result<T> = std::result::Result<T, Trouble>;

/// Who an agent says it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Agent {
    pub name: String,
    pub password: String,
}

fn agent(a: &Agent) -> Vec<u8> {
    cons(ctx(1), [prim(ctx(0), &a.name), cons(ctx(1), [prim(uni(22), &a.password)])])
}

/// An agent that gives no name goes by an empty one.
fn read_agent(e: &Element) -> std::result::Result<Agent, Malformed> {
    let mut a = Agent::default();
    if e.tag != ctx(1) {
        return Ok(a);
    }
    for c in e.children()? {
        if c.tag == ctx(0) {
            a.name = c.text()?;
        } else if c.tag == ctx(1) {
            a.password = c.inner()?.text()?;
        }
    }
    Ok(a)
}

/// What the two ends agree on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Terms {
    checkpoint: u32,
    window: u32,
}

struct Offer {
    terms: Terms,
    two_way: bool,
    protocol: u32,
    /// None when it wants to go on with a session that broke.
    agent: Option<Agent>,
}

fn offer(terms: Terms, a: &Agent) -> Vec<u8> {
    let user = [int(ctx(0), terms.checkpoint), int(ctx(1), terms.window), int(ctx(2), 0), cons(ctx(3), [cons(ctx(0), [agent(a)])]), int(ctx(4), P1)];
    cons(SET, [cons(ctx(0), [int(ctx(0), 0)]), cons(ctx(1), user)])
}

fn acceptance(terms: Terms, a: &Agent) -> Vec<u8> {
    let user = [int(ctx(0), terms.checkpoint), int(ctx(1), terms.window), cons(ctx(2), [cons(ctx(0), [agent(a)])])];
    cons(SET, [cons(ctx(0), [int(ctx(0), 0)]), cons(ctx(1), user)])
}

/// Read an offer, or an acceptance, whose agent has the number `at`.
fn read_offer(b: &[u8], at: u32) -> std::result::Result<Offer, Malformed> {
    let mut o = Offer { terms: Terms { checkpoint: 0, window: WINDOW }, two_way: false, protocol: P1, agent: None };
    let user = read(b)?.children()?.into_iter().find(|c| c.tag == ctx(1)).ok_or(Malformed)?;
    for c in user.children()? {
        match c.tag {
            t if t == ctx(at) => {
                let data = c.inner()?;
                if data.tag == ctx(0) {
                    o.agent = Some(read_agent(&data.inner()?)?);
                }
            }
            t if t == ctx(0) => o.terms.checkpoint = c.number()?,
            t if t == ctx(1) => o.terms.window = c.number()?.max(1),
            t if t == ctx(2) => o.two_way = c.number()? != 0,
            t if t == ctx(4) => o.protocol = c.number()?,
            _ => {}
        }
    }
    Ok(o)
}

pub struct Session {
    line: Transport,
    terms: Terms,
    /// Messages sent so far, which name the activities.
    sent: u32,
}

/// A session someone asks for.
pub struct Asked {
    line: Transport,
    request: Unit,
    terms: Terms,
    pub agent: Agent,
    /// The selector it is for.
    pub selector: Vec<u8>,
}

fn requirements(u: &Unit) -> u16 {
    u.get(session::REQUIREMENTS).try_into().map_or(0, u16::from_be_bytes)
}

fn next(line: &mut Transport, wait: Duration) -> Result<Vec<Unit>> {
    decode(&line.receive(Instant::now() + wait)?).ok_or(Trouble::Nonsense)
}

impl Session {
    /// Set up a session with the agent on `line`: the session and who
    /// answered.
    pub fn open(line: TcpStream, selectors: (&[u8], &[u8]), own: &Agent, now: i64) -> Result<(Session, Agent)> {
        let mut line = Transport::connect(line, selectors.0, selectors.1, WAIT)?;
        let terms = Terms { checkpoint: CHECKPOINT, window: WINDOW };
        let request = Unit::new(Kind::Connect)
            .with(session::CALLING_REFERENCE, prim(TELETEX, &own.name))
            .with(session::COMMON_REFERENCE, time(UTC_TIME, now))
            .with(session::OPTIONS, [0])
            .with(session::VERSION, [1])
            .with(session::TOKENS, [0])
            .with(session::REQUIREMENTS, NEEDS.to_be_bytes())
            .with(session::USER_DATA, offer(terms, own));
        line.send(&request.encode())?;
        let answer = next(&mut line, WAIT)?.pop().ok_or(Trouble::Nonsense)?;
        match answer.kind {
            Kind::Accept if requirements(&answer) == NEEDS => {
                let o = read_offer(answer.get(session::USER_DATA), 2)?;
                Ok((Session { line, terms: o.terms, sent: 0 }, o.agent.unwrap_or_default()))
            }
            Kind::Refuse => Err(Trouble::Refused(refusal(answer.get(session::REASON)))),
            _ => Err(Trouble::Nonsense),
        }
    }

    /// Send a message; when this ends well the other end has it for good.
    pub fn send(&mut self, message: &[u8]) -> Result<()> {
        let until = Instant::now() + TRANSFER_WAIT;
        self.sent += 1;
        self.line.send(&Unit::new(Kind::ActivityStart).with(session::ACTIVITY, int(uni(2), self.sent)).encode())?;
        let size = if self.terms.checkpoint == 0 { message.len() } else { self.terms.checkpoint as usize * 1024 };
        let (mut point, mut confirmed) = (1, 0);
        for (i, piece) in message.chunks(size.max(1)).enumerate() {
            if i > 0 {
                self.point(Kind::MinorSync, point)?;
                while point - confirmed >= self.terms.window {
                    confirmed = self.confirmed(Kind::MinorSyncAck, until)?;
                }
                point += 1;
            }
            self.line.send(&Unit::data(piece).encode())?;
        }
        self.point(Kind::ActivityEnd, point)?;
        self.confirmed(Kind::ActivityEndAck, until).map(|_| ())
    }

    fn point(&mut self, kind: Kind, number: u32) -> Result<()> {
        Ok(self.line.send(&Unit::new(kind).with(session::SERIAL, number.to_string()).encode())?)
    }

    /// Wait until the other end confirms a point, or the whole.
    fn confirmed(&mut self, what: Kind, until: Instant) -> Result<u32> {
        loop {
            for u in decode(&self.line.receive(until)?).ok_or(Trouble::Nonsense)? {
                match u.kind {
                    k if k == what => return u.serial().ok_or(Trouble::Nonsense),
                    Kind::MinorSyncAck | Kind::PleaseTokens => {}
                    Kind::Exception => {
                        self.line.send(&Unit::new(Kind::ActivityDiscard).with(session::REASON, [LOCAL]).encode())?;
                        self.line.receive(until)?;
                        return Err(Trouble::NotTaken);
                    }
                    Kind::Abort => return Err(Trouble::Aborted),
                    _ => return Err(Trouble::Nonsense),
                }
            }
        }
    }

    /// End a session that has sent its messages.
    pub fn close(mut self) {
        // What was sent is confirmed: how the goodbye goes changes nothing.
        let _ = self.line.send(&Unit::new(Kind::Finish).with(session::TRANSPORT, [1]).encode());
        let _ = self.line.receive(Instant::now() + WAIT);
    }

    /// The next message, or None when the other end is done.  It is told
    /// by `keep` or `refuse` what became of it.
    pub fn receive(&mut self) -> Result<Option<Received<'_>>> {
        let mut message = None;
        loop {
            for u in next(&mut self.line, TRANSFER_WAIT)? {
                let answer = match (u.kind, &mut message) {
                    (Kind::ActivityStart, None) => {
                        message = Some(Vec::new());
                        continue;
                    }
                    (Kind::Data, Some(m)) if m.len() + u.data.len() <= MAX_MESSAGE => {
                        m.extend(u.data);
                        continue;
                    }
                    (Kind::MinorSync, Some(_)) => Unit::new(Kind::MinorSyncAck).with(session::SERIAL, u.get(session::SERIAL)),
                    (Kind::ActivityEnd, m @ Some(_)) => {
                        let serial = u.get(session::SERIAL).to_vec();
                        return Ok(Some(Received { message: m.take().unwrap_or_default(), session: self, serial }));
                    }
                    (Kind::ActivityDiscard, _) => {
                        message = None;
                        Unit::new(Kind::ActivityDiscardAck)
                    }
                    (Kind::ActivityInterrupt, _) => {
                        message = None;
                        Unit::new(Kind::ActivityInterruptAck)
                    }
                    // A message that broke off comes from its start again.
                    (Kind::ActivityResume | Kind::Data, _) => Unit::new(Kind::Exception).with(session::REASON, [LOCAL]),
                    (Kind::Finish, _) => {
                        self.line.send(&Unit::new(Kind::Disconnect).encode())?;
                        return Ok(None);
                    }
                    (Kind::Abort, _) => return Err(Trouble::Aborted),
                    (Kind::Other(_) | Kind::MinorSync | Kind::ActivityEnd, None) => continue,
                    _ => {
                        self.line.send(&Unit::new(Kind::Abort).with(session::TRANSPORT, [5]).encode())?;
                        return Err(Trouble::Nonsense);
                    }
                };
                self.line.send(&answer.encode())?;
            }
        }
    }
}

pub struct Received<'a> {
    pub message: Vec<u8>,
    session: &'a mut Session,
    serial: Vec<u8>,
}

impl Received<'_> {
    /// Say that the message is kept.
    pub fn keep(self) -> Result<()> {
        Ok(self.session.line.send(&Unit::new(Kind::ActivityEndAck).with(session::SERIAL, self.serial).encode())?)
    }

    /// Say that it couldn't be, so that it comes again later.
    pub fn refuse(self) -> Result<()> {
        Ok(self.session.line.send(&Unit::new(Kind::Exception).with(session::REASON, [LOCAL]).encode())?)
    }
}

impl Asked {
    /// Hear what the caller on `line` asks for.
    pub fn hear(line: TcpStream) -> Result<Asked> {
        let (mut line, selector) = Transport::answer(line, WAIT)?;
        let request = next(&mut line, WAIT)?.pop().filter(|u| u.kind == Kind::Connect).ok_or(Trouble::Nonsense)?;
        let o = read_offer(request.get(session::USER_DATA), 3)?;
        let mut asked = Asked { line, request, terms: o.terms, agent: Agent::default(), selector };
        // A turn the caller leaves to this end stays with it.
        let turn = asked.request.get(session::TOKENS).first().is_some_and(|t| [t & 3, t >> 2 & 3, t >> 4 & 3].contains(&1));
        let why = match o.agent {
            None => Refusal::CannotRecover,
            Some(_) if o.two_way || turn || o.protocol != P1 || requirements(&asked.request) & NEEDS != NEEDS => Refusal::Mode,
            Some(a) => {
                asked.agent = a;
                return Ok(asked);
            }
        };
        asked.refuse(why)?;
        Err(Trouble::Refused(Some(why)))
    }

    fn answer(&self, kind: Kind) -> Unit {
        Unit::new(kind).with(session::CALLED_REFERENCE, self.request.get(session::CALLING_REFERENCE)).with(session::COMMON_REFERENCE, self.request.get(session::COMMON_REFERENCE))
    }

    pub fn accept(mut self, own: &Agent) -> Result<Session> {
        let answer = self
            .answer(Kind::Accept)
            .with(session::OPTIONS, [0])
            .with(session::VERSION, [1])
            .with(session::TOKENS, [0])
            .with(session::REQUIREMENTS, NEEDS.to_be_bytes())
            .with(session::USER_DATA, acceptance(self.terms, own));
        self.line.send(&answer.encode())?;
        Ok(Session { line: self.line, terms: self.terms, sent: 0 })
    }

    pub fn refuse(&mut self, why: Refusal) -> Result<()> {
        let mut reason = vec![REFUSED_BY_USER];
        reason.extend(cons(SET, [int(ctx(0), why as u32)]));
        let answer = self.answer(Kind::Refuse).with(session::TRANSPORT, [1]).with(session::REASON, reason);
        Ok(self.line.send(&answer.encode())?)
    }
}

/// What a refusal's reason says, when it is the other agent's.
fn refusal(reason: &[u8]) -> Option<Refusal> {
    let e = read(reason.strip_prefix(&[REFUSED_BY_USER])?).ok()?;
    let n = e.children().ok()?.into_iter().find(|c| c.tag == ctx(0))?.number().ok()?;
    [Refusal::Busy, Refusal::CannotRecover, Refusal::Validation, Refusal::Mode].into_iter().find(|r| *r as u32 == n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    fn agent(name: &str, password: &str) -> Agent {
        Agent { name: name.into(), password: password.into() }
    }

    fn pair() -> (TcpStream, TcpListener) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        (TcpStream::connect(l.local_addr().unwrap()).unwrap(), l)
    }

    #[test]
    fn messages_cross_whole_and_one_not_kept_is_known_to_the_sender() {
        let (line, l) = pair();
        let long: Vec<u8> = (0..100_000u32).map(|n| n as u8).collect();
        let wanted = long.clone();
        let other = thread::spawn(move || {
            let asked = Asked::hear(l.accept().unwrap().0).unwrap();
            assert_eq!((asked.agent.clone(), asked.selector.as_slice()), (agent("here", "secret"), &b"there"[..]));
            let mut s = asked.accept(&agent("there", "word")).unwrap();
            let first = s.receive().unwrap().unwrap();
            assert!(first.message == wanted);
            first.keep().unwrap();
            s.receive().unwrap().unwrap().refuse().unwrap();
            let third = s.receive().unwrap().unwrap();
            assert_eq!(third.message, b"third");
            third.keep().unwrap();
            assert!(s.receive().unwrap().is_none());
        });
        let (mut s, who) = Session::open(line, (b"here", b"there"), &agent("here", "secret"), 0).unwrap();
        assert_eq!(who, agent("there", "word"));
        s.send(&long).unwrap();
        assert!(matches!(s.send(b"second"), Err(Trouble::NotTaken)));
        s.send(b"third").unwrap();
        s.close();
        other.join().unwrap();
    }

    #[test]
    fn a_caller_with_the_wrong_password_hears_why_it_is_refused() {
        let (line, l) = pair();
        let other = thread::spawn(move || Asked::hear(l.accept().unwrap().0).unwrap().refuse(Refusal::Validation).unwrap());
        let r = Session::open(line, (b"", b""), &agent("here", "wrong"), 0).map(|_| ());
        assert!(matches!(r, Err(Trouble::Refused(Some(Refusal::Validation)))), "{r:?}");
        other.join().unwrap();
    }
}
