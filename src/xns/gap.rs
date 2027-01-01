//! The Gateway Access Protocol (Courier program 3, versions 2 and 3): how
//! a workstation opens a terminal session through a server.  Create names
//! what to reach: a service by number (1, the system administrator's
//! interface, is Remote System Administration's way to the Services
//! Executive; 2 the Executive too; 3 the Interactive Terminal Service), or
//! an RS-232C line of the External Communication Service.  Once Create
//! returns, the Courier connection carries the session (`Stream`): data
//! packets of subsequence type 300B each way, and controls as attention
//! packets of one byte.  The server says mediumUp when the session is
//! ready, answers areYouThere with iAmHere, turns interrupt into the
//! terminal's interrupt, and ends with cleanup and an SPP end.
//!
//! The procedures and types are as Cornell's GAP2.cr and GAP3.cr give
//! them (courier 4.3d); error numbers 17 to 20 of version 3 are theirs too.

use super::authentication::{self, Credentials};
use super::courier::{Malformed, Outcome, Reader, Reject, Stream, Writer};
use super::spp::{Out, SST_END};
use super::Directory;
use std::sync::mpsc::{sync_channel, Receiver, Sender, SyncSender, TryRecvError, TrySendError};

pub const PROGRAM: u32 = 3;

/// Subsequence types and attention bytes of a GAP stream.
pub mod control {
    pub const NONE: u8 = 0o300;
    pub const INTERRUPT: u8 = 0o301;
    pub const ARE_YOU_THERE: u8 = 0o304;
    pub const I_AM_HERE: u8 = 0o305;
    pub const CLEANUP: u8 = 0o320;
    pub const MEDIUM_UP: u8 = 0o321;
    pub const MEDIUM_DOWN: u8 = 0o322;
    /// In-band marks of 3270 emulation (Services 8.0 Programmer's Guide
    /// B.2.2): the host's command follows; the terminal's read modified
    /// data follows.
    pub const UNCHAINED_3270: u8 = 0o335;
    pub const READ_MODIFIED_3270: u8 = 0o336;
    /// An SNA session's: the host has bound it, and its BIND parameters
    /// follow (Services 11.2 SNALUSessionImpl2; the guide lacks it).
    pub const BIND_3270: u8 = 0o343;
    /// The host's side of an SNA session's terminal is active: to a
    /// version 3 workstation, and to one of version 2 (Services 11.2
    /// SNALUExecImpl; the XWS 3.2 emulator takes either).
    pub const LU_ACTIVE: u8 = 0o347;
    pub const LU_ACTIVE_2: u8 = 0o370;
}

/// Service numbers a service transport names.
pub const SERVICE_ANY: u32 = 0;
pub const SERVICE_ADMINISTRATOR: u32 = 1;
pub const SERVICE_EXECUTIVE: u32 = 2;
pub const SERVICE_ITS: u32 = 3;
/// What VP TCP 2.0.7's terminal asks for (Telnet's port number); no
/// Services release has it.
pub const SERVICE_TCP: u32 = 23;
/// An RS-232-C line numbered at or above this names the service whose
/// number is the rest: Services 11.2 GateStubImpl matches a registered
/// service key K against a service transport K and an rs232c line
/// K + 32000, and GlobalView's Remote System Administration port asks
/// for line 32001 (RSAImpl CreateFile).
pub const LINE_SERVICES: u16 = 32000;

/// The line a 3270 workstation believes its controller is on, which its
/// Create's transport names (Services 8.0 Programmer's Guide B.2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// polledBSCTerminal: each command begins with ESC.
    Bsc,
    /// sdlcTerminal: an SNA session, which shows nothing before the host
    /// has bound it, and whose commands have no ESC (the XWS 3.2 emulator,
    /// Em3270ComImpl and Em3270CmdProcessImpl).
    Sdlc,
    /// sdlcTerminal of a version 2 workstation: the same session, but its
    /// commands have the ESC (Services 11.2 SNALUSessionImpl2).
    SdlcVersion2,
}

impl Link {
    /// Whether each of the host's commands begins with ESC.
    pub fn escapes(self) -> bool {
        match self {
            Link::Bsc | Link::SdlcVersion2 => true,
            Link::Sdlc => false,
        }
    }
}

/// Who asks for a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller<'a> {
    /// The user whose credentials were found good, by their full name.
    User(&'a str),
    /// Nobody known: what stands for them in the log and in statistics.
    Unnamed(&'a str),
}

impl<'a> Caller<'a> {
    pub fn label(self) -> &'a str {
        match self {
            Caller::User(s) | Caller::Unnamed(s) => s,
        }
    }
}

/// What a Create asks to reach.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gate {
    /// The Services Executive (Remote System Administration).
    Executive,
    /// The Interactive Terminal Service.
    Its,
    /// A TCP host, to be asked for.
    Tcp,
    /// An RS-232C line by its line number.
    Line(u16),
    /// A device of an emulated cluster controller (a 3270 terminal or
    /// printer): the host controller's name, as the workstation gives
    /// it (`ecs::hosts::controller_name`), and the device's address
    /// (`ecs::hosts::terminal_number`, `ecs::hosts::Screen`).
    Device { controller: String, address: u16, link: Link },
}

/// Why a session can't be had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unimplemented,
    NoCommunicationHardware,
    IllegalTransport,
    MediumConnectFailed,
    TransmissionMediumUnavailable,
    InconsistentParams,
    TooManyGateStreams,
    ControllerDoesNotExist,
    TerminalAddressInUse,
    TerminalAddressInvalid,
    ServiceTooBusy,
    UserNotAuthenticated,
    UserNotAuthorized,
    ServiceNotFound,
}

impl Refusal {
    /// The error's number; version 2 has none past 16, so the newer ones
    /// are said as Services 11.2's GateStreamService says them.
    fn number(self, version: u16) -> u16 {
        let v3 = version >= 3;
        match self {
            Refusal::Unimplemented => 0,
            Refusal::NoCommunicationHardware => 1,
            Refusal::IllegalTransport => 2,
            Refusal::MediumConnectFailed => 3,
            Refusal::TransmissionMediumUnavailable => 7,
            Refusal::InconsistentParams => 8,
            Refusal::TooManyGateStreams => 9,
            Refusal::ControllerDoesNotExist => 14,
            Refusal::TerminalAddressInUse => 15,
            Refusal::TerminalAddressInvalid => 16,
            Refusal::ServiceTooBusy if v3 => 17,
            Refusal::ServiceTooBusy => 9,
            Refusal::UserNotAuthenticated if v3 => 18,
            Refusal::UserNotAuthenticated => 8,
            Refusal::UserNotAuthorized if v3 => 19,
            Refusal::UserNotAuthorized => 8,
            Refusal::ServiceNotFound if v3 => 20,
            Refusal::ServiceNotFound => 0,
        }
    }
}

/// A terminal session's two ends, as the server opens it: keys typed go
/// in, output comes out.  The session is over when `output` is closed.
pub struct Terminal {
    pub keys: Keys,
    pub output: Receiver<Vec<u8>>,
}

/// Where a session's input goes.
pub enum Keys {
    /// A character terminal's: byte by byte, as many as `typed` holds.
    Bytes(SyncSender<u8>),
    /// A block-mode device's (a 3270): whole messages, each ended by
    /// end of message.
    /// On an SNA session `bind` is the host's screens: the default one's
    /// lines and columns, then the alternate one's.
    Records { host: Sender<Vec<u8>>, bind: Option<[u16; 4]> },
}

impl Keys {
    /// Type one key on a character terminal; a block-mode device takes
    /// none.  One more than wait to be read at most is lost, as on a line.
    pub fn send(&self, key: u8) -> Result<(), std::sync::mpsc::SendError<u8>> {
        match self {
            Keys::Bytes(k) => match k.try_send(key) {
                Err(TrySendError::Disconnected(key)) => Err(std::sync::mpsc::SendError(key)),
                Ok(()) | Err(TrySendError::Full(_)) => Ok(()),
            },
            Keys::Records { .. } => Err(std::sync::mpsc::SendError(key)),
        }
    }
}

/// The keys typed ahead of what reads them.
const MAX_TYPED: usize = 8192;

/// The pieces of output that wait for a terminal: what writes them is held
/// up after that.
pub const MAX_WAITING: usize = 256;

/// A character terminal's keyboard, and its reader's end.
pub fn typed() -> (SyncSender<u8>, Receiver<u8>) {
    sync_channel(MAX_TYPED)
}

impl Terminal {
    /// The terminal of a session that has ended: who served it is told by
    /// both of its ends closing.
    fn gone() -> Terminal {
        Terminal::bytes(typed().0, std::sync::mpsc::channel().1)
    }

    pub fn bytes(keys: SyncSender<u8>, output: Receiver<Vec<u8>>) -> Terminal {
        Terminal { keys: Keys::Bytes(keys), output }
    }
}

/// Where GAP sessions go: the server that runs the Executive and owns the
/// lines.
pub trait Gateway: Send + Sync {
    fn open(&self, gate: Gate, from: Caller<'_>) -> Result<Terminal, Refusal>;

    /// A Create that got no session: what it asked for, in words, and
    /// why.  The server logs it, so an administrator can see what a
    /// workstation wanted.
    fn refused(&self, _asked: &str, _why: Refusal) {}
}

impl Refusal {
    /// The error's name, as GAP.cr gives it.
    pub fn name(self) -> &'static str {
        match self {
            Refusal::Unimplemented => "unimplemented",
            Refusal::NoCommunicationHardware => "noCommunicationHardware",
            Refusal::IllegalTransport => "illegalTransport",
            Refusal::MediumConnectFailed => "mediumConnectFailed",
            Refusal::TransmissionMediumUnavailable => "transmissionMediumUnavailable",
            Refusal::InconsistentParams => "inconsistentParams",
            Refusal::TooManyGateStreams => "tooManyGateStreams",
            Refusal::ControllerDoesNotExist => "controllerDoesNotExist",
            Refusal::TerminalAddressInUse => "terminalAddressInUse",
            Refusal::TerminalAddressInvalid => "terminalAddressInvalid",
            Refusal::ServiceTooBusy => "serviceTooBusy",
            Refusal::UserNotAuthenticated => "userNotAuthenticated",
            Refusal::UserNotAuthorized => "userNotAuthorized",
            Refusal::ServiceNotFound => "serviceNotFound",
        }
    }
}

/// A Create's request in words: the session kind and each transport, as
/// far as they could be read.
fn describe(args: &[u8], version: u16) -> String {
    let mut r = Reader::new(args);
    let Ok(kind) = r.word() else { return "nothing readable".into() };
    let mut r = Reader::new(args);
    let mut parts = vec![format!("session type {kind}")];
    if skip_session_parameters(&mut r, version).is_err() {
        return parts.join(", ");
    }
    let Ok(n) = r.word() else { return parts.join(", ") };
    for _ in 0..n.min(8) {
        let Ok(t) = read_transport(&mut r, version) else {
            parts.push("a transport that can't be read".into());
            break;
        };
        parts.push(match t {
            Transport::Line(n) => format!("RS-232-C line {n}"),
            Transport::Reserved => "a reserved RS-232-C line".into(),
            Transport::Teletype => "teletype".into(),
            Transport::Service(id) => format!("service {id}"),
            Transport::Controller => "a controller".into(),
            Transport::Device { controller, address, .. } => format!("device {address} of {controller}"),
            Transport::Other => {
                parts.push("another transport".into());
                break;
            }
        });
    }
    parts.join(", ")
}

/// A SessionParameterObject: its variant, and the words after it.
fn skip_session_parameters(r: &mut Reader, version: u16) -> Result<(), Malformed> {
    let words = match (r.word()?, version) {
        (0 | 9 | 10 | 13 | 14, _) | (19 | 20, 3..) => 0,
        (1 | 2, _) => 1,
        (3..=8, _) | (15..=18, 3..) => 2,
        (11 | 12, _) => 4,
        (21 | 22, 3..) => 7,
        _ => return Err(Malformed),
    };
    for _ in 0..words {
        r.word()?;
    }
    Ok(())
}

/// One TransportObject: what it names, if Drongo can give it.
#[derive(Debug, PartialEq, Eq)]
enum Transport {
    Line(u16),
    /// A line already reserved: its resource.
    Reserved,
    Teletype,
    Service(u32),
    /// A controller the workstation would be (polledBSCController,
    /// sdlcController): not something a server gives.
    Controller,
    /// A controller's terminal or printer (polledBSCTerminal,
    /// sdlcTerminal, and the printers).
    Device { controller: String, address: u16, link: Link },
    Other,
}

fn read_transport(r: &mut Reader, version: u16) -> Result<Transport, Malformed> {
    Ok(match r.word()? {
        0 => {
            // CommParamObject: version 2 has duplex, line type and speed
            // before the choice; version 3 in each arm.
            if version < 3 {
                for _ in 0..3 {
                    r.word()?;
                }
            }
            let per_arm = if version < 3 { 0 } else { 3 };
            let dial = match r.word()? {
                0 => 0,
                1 => 3,
                _ => return Err(Malformed),
            };
            for _ in 0..per_arm + dial + 2 {
                r.word()?;
            }
            r.string()?;
            match r.word()? {
                0 => {
                    r.word()?;
                    r.word()?;
                    Transport::Reserved
                }
                1 => Transport::Line(r.word()?),
                _ => return Err(Malformed),
            }
        }
        2 => Transport::Teletype,
        3 | 5 => {
            r.string()?;
            r.word()?;
            r.word()?;
            Transport::Controller
        }
        4 => Transport::Device { controller: r.string()?, address: r.word()?, link: Link::Bsc },
        6 => {
            let link = if version < 3 { Link::SdlcVersion2 } else { Link::Sdlc };
            Transport::Device { controller: r.string()?, address: r.word()?, link }
        }
        9 if version >= 3 => Transport::Device { controller: r.string()?, address: r.word()?, link: Link::Bsc },
        10 if version >= 3 => Transport::Device { controller: r.string()?, address: r.word()?, link: Link::Sdlc },
        7 if version >= 3 => Transport::Service(r.long()?),
        _ => Transport::Other,
    })
}

/// What Create asks for, and the user who asked, or why it can't be given.
fn create_request(args: &[u8], version: u16, dir: &Directory) -> Result<(Gate, Option<String>), Refusal> {
    let mut r = Reader::new(args);
    skip_session_parameters(&mut r, version).map_err(|_| Refusal::Unimplemented)?;
    let n = r.word().map_err(|_| Refusal::IllegalTransport)?;
    let mut transports = Vec::new();
    for _ in 0..n.min(8) {
        let t = read_transport(&mut r, version).map_err(|_| Refusal::IllegalTransport)?;
        if t == Transport::Other {
            // Its parts can't be read past: nothing after it can be had.
            return Err(Refusal::IllegalTransport);
        }
        transports.push(t);
    }
    r.word().map_err(|_| Refusal::InconsistentParams)?; // createTimeout
    let mut user = None;
    if version >= 3 {
        let c = Credentials::read(&mut r).map_err(|_| Refusal::UserNotAuthenticated)?;
        let anonymous = matches!(&c, Credentials::Simple { name, .. } if name.object.is_empty());
        if !anonymous {
            user = authentication::check(dir, &c).map_err(|_| Refusal::UserNotAuthenticated)?.name.map(|n| n.to_string());
        }
    }
    for t in &mut transports {
        if let Transport::Line(n) = *t {
            if n >= LINE_SERVICES {
                *t = Transport::Service(u32::from(n - LINE_SERVICES));
            }
        }
    }
    let gate = match transports.as_slice() {
        [Transport::Service(SERVICE_ANY | SERVICE_ADMINISTRATOR | SERVICE_EXECUTIVE), Transport::Teletype] => Ok(Gate::Executive),
        [Transport::Service(SERVICE_ITS), Transport::Teletype] => Ok(Gate::Its),
        [Transport::Service(SERVICE_TCP), Transport::Teletype] => Ok(Gate::Tcp),
        [Transport::Service(_), Transport::Teletype] => Err(Refusal::ServiceNotFound),
        [Transport::Line(n), Transport::Teletype] => Ok(Gate::Line(*n)),
        [Transport::Reserved, Transport::Teletype] => Err(Refusal::TransmissionMediumUnavailable),
        [Transport::Device { controller, address, link }, ..] => Ok(Gate::Device { controller: controller.clone(), address: *address, link: *link }),
        _ => Err(Refusal::IllegalTransport),
    }?;
    Ok((gate, user))
}

/// A GAP call: Create opens a session through `gateway`; Reset and
/// Delete have nothing to undo here.
pub fn call(dir: &Directory, gateway: Option<&dyn Gateway>, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if !(2..=3).contains(&version) {
        return Outcome::Reject(Reject::NoSuchVersion { low: 2, high: 3 });
    }
    match procedure {
        0 | 3 => Outcome::Return(Vec::new()),
        2 => {
            let opened = create_request(args, version, dir).and_then(|(gate, user)| gateway.ok_or(Refusal::ServiceNotFound)?.open(gate, user.as_deref().map_or(Caller::Unnamed("GAP"), Caller::User)));
            match opened {
                Ok(t) => Outcome::Stream { results: Writer::default().word(0).word(1).done(), stream: Box::new(Session { term: t, version, record: None, started: false, ended: false }) },
                Err(why) => {
                    if let Some(g) = gateway {
                        g.refused(&describe(args, version), why);
                    }
                    Outcome::Abort { error: why.number(version), args: Vec::new() }
                }
            }
        }
        _ => Outcome::Reject(Reject::NoSuchProcedure),
    }
}

/// A session on the connection, after Create.
struct Session {
    term: Terminal,
    /// The protocol's version, which decides how an active LU is said.
    version: u16,
    /// A block-mode device's message so far: read modified data the
    /// workstation marked, or none begun.
    record: Option<Vec<u8>>,
    started: bool,
    ended: bool,
}

fn attention(byte: u8) -> Out {
    Out { sst: control::NONE, data: vec![byte], eom: false, attention: true }
}

/// A 3270 message after its in-band mark.
fn marked(mark: u8, data: Vec<u8>) -> [Out; 2] {
    [Out { sst: mark, data: Vec::new(), eom: false, attention: false }, Out { sst: control::NONE, data, eom: true, attention: false }]
}

/// The BIND parameters (Services 11.2 GateStreamParametersImpl): a
/// sequence of one choice, 0, the four screen sizes.
fn bind(screens: [u16; 4]) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(1).word(0);
    for size in screens {
        w.word(size);
    }
    w.done()
}

impl Stream for Session {
    fn data(&mut self, sst: u8, data: &[u8], eom: bool) -> Vec<Out> {
        match sst {
            // Its data follows, in this packet or the next ones.
            control::READ_MODIFIED_3270 => {
                self.record = Some(Vec::new());
                match data.is_empty() {
                    true => Vec::new(),
                    false => self.data(control::NONE, data, eom),
                }
            }
            // The standard says 300B; Interlisp's CHAT sends 0.
            control::NONE | 0 => {
                match &self.term.keys {
                    keys @ Keys::Bytes(_) => {
                        for &b in data {
                            let _ = keys.send(b);
                        }
                    }
                    Keys::Records { host, .. } => {
                        // Data under no mark, or another one (a status),
                        // is not for the host.
                        if let Some(record) = &mut self.record {
                            if record.len() + data.len() <= crate::ecs::tn3270::MAX_RECORD {
                                record.extend_from_slice(data);
                            }
                        }
                        if eom {
                            if let Some(record) = self.record.take() {
                                let _ = host.send(record);
                            }
                        }
                    }
                }
                Vec::new()
            }
            control::CLEANUP => self.end(),
            _ => {
                self.record = None;
                Vec::new()
            }
        }
    }

    fn attention(&mut self, byte: u8) -> Vec<Out> {
        match byte {
            control::ARE_YOU_THERE => vec![attention(control::I_AM_HERE)],
            control::INTERRUPT => {
                let _ = self.term.keys.send(crate::exec::term::CTRL_C);
                Vec::new()
            }
            // The workstation ends the session (SDS 14 p3.v3 telnet's
            // control handler): its cleanup is answered with a cleanup,
            // and the workstation, which began the ending, then sends the
            // connection's end, which the connection answers.
            control::CLEANUP => {
                if std::mem::replace(&mut self.ended, true) {
                    return Vec::new();
                }
                self.term = Terminal::gone();
                vec![attention(control::CLEANUP)]
            }
            // The workstation's line went down: p3.v3 ends the session as
            // when the terminal goes away.
            control::MEDIUM_DOWN => self.end(),
            _ => Vec::new(),
        }
    }

    fn poll(&mut self) -> Vec<Out> {
        let mut out = Vec::new();
        if !self.started {
            self.started = true;
            out.push(attention(control::MEDIUM_UP));
            if let Keys::Records { bind: Some(screens), .. } = self.term.keys {
                out.push(attention(if self.version < 3 { control::LU_ACTIVE_2 } else { control::LU_ACTIVE }));
                out.extend(marked(control::BIND_3270, bind(screens)));
            }
        }
        if self.ended {
            return out;
        }
        for _ in 0..MAX_WAITING {
            match self.term.output.try_recv() {
                Ok(bytes) => {
                    if let Keys::Records { .. } = self.term.keys {
                        out.extend(marked(control::UNCHAINED_3270, bytes));
                    } else {
                        out.push(Out { sst: control::NONE, data: bytes, eom: true, attention: false });
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    out.extend(self.end());
                    break;
                }
            }
        }
        out
    }
}

impl Session {
    /// End the session: cleanup, then the connection's end.
    fn end(&mut self) -> Vec<Out> {
        if std::mem::replace(&mut self.ended, true) {
            return Vec::new();
        }
        self.term = Terminal::gone();
        vec![attention(control::CLEANUP), Out { sst: SST_END, data: Vec::new(), eom: true, attention: false }]
    }
}

#[cfg(test)]
mod tests;
