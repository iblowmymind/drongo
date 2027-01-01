//! Terminals an Executive runs on: a Telnet connection in character mode,
//! a line-at-a-time console, and a script for tests.

use std::io::{self, BufRead, Read, Write};
use std::net::TcpStream;

pub const BELL: u8 = 7;
pub const BACKSPACE: u8 = 8;
pub const DELETE: u8 = 0x7f;
pub const CTRL_C: u8 = 3;
pub const CTRL_W: u8 = 0x17;
pub const CTRL_X: u8 = 0x18;
pub const ESCAPE: u8 = 0x1b;
pub const RETURN: u8 = b'\r';

/// What a command asks, for a terminal that has forms.
#[derive(Clone, Copy, Debug)]
pub enum Question<'q> {
    Text { prompt: &'q str, hidden: bool, default: &'q str },
    YesNo { question: &'q str, default: Option<bool> },
    /// One of a list, or none of it when `none` is an answer.
    One { title: &'q str, items: &'q [String], default: Option<usize>, none: bool },
    Many { title: &'q str, items: &'q [String] },
}

/// The answer to a `Question`, of the same kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Text(String),
    YesNo(bool),
    One(Option<usize>),
    Many(Vec<usize>),
}

pub trait Term {
    /// Write text; `\n` becomes the terminal's line end.
    fn put(&mut self, s: &str) -> io::Result<()>;
    /// Ask on a form of the terminal's own; None where questions are
    /// typed out and answered in a line.
    fn ask(&mut self, _question: Question) -> io::Result<Option<Answer>> {
        Ok(None)
    }
    /// The next key typed; an error when the user has gone.
    fn key(&mut self) -> io::Result<u8>;
    /// Whether the terminal shows what is typed itself (a line-mode
    /// console), so the Executive must not echo it.
    fn echoes(&self) -> bool {
        false
    }
    /// Lines in a screenful: after so many, output stops at "(More)"
    /// until a key (0: never, for scripts and line-mode consoles).
    fn page(&self) -> usize {
        PAGE
    }
    /// Write bytes as they are (an XModem transfer); an error where the
    /// terminal can't carry them.
    fn put_bytes(&mut self, _b: &[u8]) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
    /// The next byte as sent, untranslated, if one comes within `wait`.
    fn byte_within(&mut self, _wait: std::time::Duration) -> io::Result<Option<u8>> {
        self.key().map(Some)
    }
    /// The next key, as `key` gives it, if one is typed within `wait`;
    /// otherwise `wait` passes and there is none.  A terminal that can't
    /// tell (a script, a line-mode console) just waits.
    fn key_within(&mut self, wait: std::time::Duration) -> io::Result<Option<u8>> {
        if !cfg!(test) {
            std::thread::sleep(wait);
        }
        Ok(None)
    }
}

/// A 24-line terminal's screenful, with the last line for "(More)".
pub const PAGE: usize = 23;

const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
const SB: u8 = 250;
const SE: u8 = 240;
const OPT_ECHO: u8 = 1;
const OPT_SGA: u8 = 3;
const OPT_LINEMODE: u8 = 34;
/// The longest subnegotiation kept from a client (it is skipped).
const MAX_SB: usize = 512;
/// How long a caller has to hang up once the last words are written.
const CLOSING: std::time::Duration = std::time::Duration::from_millis(500);

/// A Telnet connection: the Executive echoes and edits, the client sends
/// each key as it is typed.
pub struct Telnet {
    s: TcpStream,
    /// After a CR, a LF or NUL that belongs to it is skipped.
    after_cr: bool,
}

/// What the caller typed and nobody read is taken before the connection
/// closes: left there, it makes the system reset the connection, and the
/// caller loses the last words written.
impl Drop for Telnet {
    fn drop(&mut self) {
        let _ = self.s.shutdown(std::net::Shutdown::Write);
        let until = std::time::Instant::now() + CLOSING;
        let mut unread = [0u8; 256];
        while let Some(left) = until.checked_duration_since(std::time::Instant::now()).filter(|d| !d.is_zero()) {
            if self.s.set_read_timeout(Some(left)).is_err() || !matches!(self.s.read(&mut unread), Ok(1..)) {
                break;
            }
        }
    }
}

impl Telnet {
    pub fn new(s: TcpStream) -> io::Result<Telnet> {
        let mut t = Telnet { s, after_cr: false };
        t.s.write_all(&[IAC, WILL, OPT_ECHO, IAC, WILL, OPT_SGA, IAC, DO, OPT_SGA, IAC, DONT, OPT_LINEMODE])?;
        Ok(t)
    }

    fn byte(&mut self) -> io::Result<u8> {
        let mut b = [0u8; 1];
        match self.s.read(&mut b)? {
            0 => Err(io::ErrorKind::UnexpectedEof.into()),
            _ => Ok(b[0]),
        }
    }

    /// The next byte if one comes by `until` (None: no byte by then).
    fn byte_by(&mut self, until: Option<std::time::Instant>) -> io::Result<Option<u8>> {
        let Some(until) = until else { return self.byte().map(Some) };
        let left = until.saturating_duration_since(std::time::Instant::now());
        self.s.set_read_timeout(Some(left.max(std::time::Duration::from_millis(1))))?;
        let r = self.byte();
        self.s.set_read_timeout(None)?;
        match r {
            Ok(b) => Ok(Some(b)),
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// The next key, if one is typed by `until` (None: wait for it).  Once
    /// a key has begun (a Telnet command), its other bytes are waited for.
    fn key_by(&mut self, until: Option<std::time::Instant>) -> io::Result<Option<u8>> {
        loop {
            let Some(b) = self.byte_by(until)? else { return Ok(None) };
            let was_cr = std::mem::replace(&mut self.after_cr, false);
            match b {
                IAC => match self.byte()? {
                    IAC => return Ok(Some(IAC)),
                    DO | DONT | WILL | WONT => {
                        self.byte()?;
                    }
                    SB => {
                        // Skip to IAC SE, bounded.
                        let mut prev = 0;
                        for _ in 0..MAX_SB {
                            let c = self.byte()?;
                            if prev == IAC && c == SE {
                                break;
                            }
                            prev = c;
                        }
                    }
                    _ => {}
                },
                b'\n' | 0 if was_cr => {}
                b'\r' | b'\n' => {
                    self.after_cr = b == b'\r';
                    return Ok(Some(RETURN));
                }
                _ => return Ok(Some(b)),
            }
        }
    }
}

impl Term for Telnet {
    fn put(&mut self, s: &str) -> io::Result<()> {
        let mut out = Vec::with_capacity(s.len() + 8);
        for b in s.bytes() {
            match b {
                b'\n' => out.extend_from_slice(b"\r\n"),
                IAC => out.extend_from_slice(&[IAC, IAC]),
                _ => out.push(b),
            }
        }
        self.s.write_all(&out)
    }

    fn key(&mut self) -> io::Result<u8> {
        self.key_by(None)?.ok_or_else(|| io::ErrorKind::UnexpectedEof.into())
    }

    fn key_within(&mut self, wait: std::time::Duration) -> io::Result<Option<u8>> {
        self.key_by(Some(std::time::Instant::now() + wait))
    }

    fn put_bytes(&mut self, b: &[u8]) -> io::Result<()> {
        let mut out = Vec::with_capacity(b.len() + 8);
        for &x in b {
            out.push(x);
            if x == IAC {
                out.push(IAC);
            }
        }
        self.s.write_all(&out)
    }

    fn byte_within(&mut self, wait: std::time::Duration) -> io::Result<Option<u8>> {
        self.s.set_read_timeout(Some(wait.max(std::time::Duration::from_millis(1))))?;
        let r = loop {
            let b = match self.byte() {
                Ok(b) => b,
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => break Ok(None),
                Err(e) => break Err(e),
            };
            if b != IAC {
                break Ok(Some(b));
            }
            let after = match self.byte() {
                Ok(c) => c,
                Err(e) => break Err(e),
            };
            match after {
                IAC => break Ok(Some(IAC)),
                DO | DONT | WILL | WONT => {
                    if let Err(e) = self.byte() {
                        break Err(e);
                    }
                }
                _ => {}
            }
        };
        // `key_within` next drops what a client sends after a CR.
        self.after_cr = matches!(r, Ok(Some(b'\r')));
        self.s.set_read_timeout(None)?;
        match r {
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => Ok(None),
            r => r,
        }
    }
}

/// A console read a line at a time (standard input), which echoes and
/// edits what is typed itself.
pub struct Console<R: BufRead, W: Write> {
    input: R,
    output: W,
    pending: std::collections::VecDeque<u8>,
}

impl<R: BufRead, W: Write> Console<R, W> {
    pub fn new(input: R, output: W) -> Self {
        Console { input, output, pending: Default::default() }
    }
}

impl<R: BufRead, W: Write> Term for Console<R, W> {
    fn put(&mut self, s: &str) -> io::Result<()> {
        self.output.write_all(s.as_bytes())?;
        self.output.flush()
    }

    fn key(&mut self) -> io::Result<u8> {
        loop {
            if let Some(b) = self.pending.pop_front() {
                return Ok(b);
            }
            let mut line = String::new();
            if self.input.read_line(&mut line)? == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            let line = line.trim_end_matches(['\r', '\n']);
            self.pending.extend(line.bytes().filter(|&b| b != b'\r'));
            self.pending.push_back(RETURN);
        }
    }

    fn echoes(&self) -> bool {
        true
    }

    fn page(&self) -> usize {
        0
    }
}

/// The process's own terminal, a key at a time: the Executive echoes and
/// edits (passwords show as stars, `?` answers at once).  Standard input
/// is put in raw mode while it lives, where `stty` can do it; elsewhere it
/// stays a line-at-a-time [`Console`].  Keys are read on a thread of their
/// own, so a terminal given up (genesis done elsewhere) leaves no reader
/// stuck: the next holder takes the same keys.
pub struct Tty {
    keys: std::sync::Arc<std::sync::Mutex<std::sync::mpsc::Receiver<u8>>>,
    saved: Option<String>,
    /// Set by someone else to end what is waiting for a key.
    pub cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Set when QUIT (Ctrl-\\) is typed: the user wants the server stopped.
    pub quit: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

/// The key that stops a server run on its own terminal (Ctrl-\\, the
/// terminal's usual quit key, which raw mode delivers as a key).
pub const QUIT: u8 = 0x1c;

/// How the process's terminal is set while Drongo runs on it: keys come
/// one at a time and unechoed, but output keeps its processing, so a line
/// ended with LF goes back to the left margin; whatever else prints on the
/// terminal (the banner, a log line) would stair-step otherwise.
pub const RAW_MODE: [&str; 4] = ["raw", "-echo", "opost", "onlcr"];

fn stty(args: &[&str]) -> Option<String> {
    let o = std::process::Command::new("stty").args(args).stdin(std::process::Stdio::inherit()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

impl Tty {
    /// Standard input in raw mode, or None if it can't be (not a
    /// terminal, or no `stty`).
    pub fn open() -> Option<Tty> {
        use std::io::IsTerminal;
        if !cfg!(unix) || !io::stdin().is_terminal() {
            return None;
        }
        let saved = stty(&["-g"])?;
        stty(&RAW_MODE)?;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("terminal keys".into())
            .spawn(move || {
                let mut b = [0u8; 64];
                let mut input = io::stdin();
                while let Ok(n) = input.read(&mut b) {
                    if n == 0 || b[..n].iter().any(|&k| tx.send(k).is_err()) {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Tty { keys: std::sync::Arc::new(std::sync::Mutex::new(rx)), saved: Some(saved), cancel: Default::default(), quit: Default::default() })
    }

    /// Another terminal on the same keys, with a cancel of its own; the
    /// first one puts the terminal back when it goes.
    pub fn share(&self) -> Tty {
        Tty { keys: self.keys.clone(), saved: None, cancel: Default::default(), quit: self.quit.clone() }
    }
}

impl Drop for Tty {
    fn drop(&mut self) {
        if let Some(s) = &self.saved {
            stty(&[s]);
        }
    }
}

impl Term for Tty {
    fn put(&mut self, s: &str) -> io::Result<()> {
        // The terminal turns each LF into CR LF itself (RAW_MODE).
        let mut out = io::stdout();
        out.write_all(s.as_bytes())?;
        out.flush()
    }

    fn key(&mut self) -> io::Result<u8> {
        use std::sync::atomic::Ordering;
        let keys = self.keys.lock().unwrap_or_else(|p| p.into_inner());
        loop {
            if self.cancel.load(Ordering::SeqCst) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            match keys.recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(QUIT) => {
                    self.quit.store(true, Ordering::SeqCst);
                    return Err(io::ErrorKind::Interrupted.into());
                }
                Ok(b'\n') => return Ok(RETURN),
                Ok(k) => return Ok(k),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return Err(io::ErrorKind::UnexpectedEof.into()),
            }
        }
    }

    fn key_within(&mut self, wait: std::time::Duration) -> io::Result<Option<u8>> {
        use std::sync::atomic::Ordering;
        let keys = self.keys.lock().unwrap_or_else(|p| p.into_inner());
        if self.cancel.load(Ordering::SeqCst) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        match keys.recv_timeout(wait) {
            Ok(QUIT) => {
                self.quit.store(true, Ordering::SeqCst);
                Err(io::ErrorKind::Interrupted.into())
            }
            Ok(b'\n') => Ok(Some(RETURN)),
            Ok(k) => Ok(Some(k)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(_) => Err(io::ErrorKind::UnexpectedEof.into()),
        }
    }
}

/// A terminal at the end of channels: a GAP session's keys come in, and
/// what is written goes out with CR LF line ends.  The user has gone when
/// the keys' sender is dropped.
pub struct Channels {
    pub keys: std::sync::mpsc::Receiver<u8>,
    pub out: std::sync::mpsc::SyncSender<Vec<u8>>,
}

impl Term for Channels {
    fn put(&mut self, s: &str) -> io::Result<()> {
        let bytes = s.replace('\n', "\r\n").into_bytes();
        self.out.send(bytes).map_err(|_| io::ErrorKind::BrokenPipe.into())
    }

    /// Seven bits (Services 11.2 NSTTYBImpl entry 2): a terminal may send
    /// parity in the eighth.
    fn key(&mut self) -> io::Result<u8> {
        self.keys.recv().map(|k| k & 0x7f).map_err(|_| io::ErrorKind::UnexpectedEof.into())
    }

    fn put_bytes(&mut self, b: &[u8]) -> io::Result<()> {
        self.out.send(b.to_vec()).map_err(|_| io::ErrorKind::BrokenPipe.into())
    }

    fn byte_within(&mut self, wait: std::time::Duration) -> io::Result<Option<u8>> {
        match self.keys.recv_timeout(wait) {
            Ok(b) => Ok(Some(b)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(_) => Err(io::ErrorKind::UnexpectedEof.into()),
        }
    }

    fn key_within(&mut self, wait: std::time::Duration) -> io::Result<Option<u8>> {
        Ok(self.byte_within(wait)?.map(|k| k & 0x7f))
    }
}

/// Keys from a script; what is written is kept.
#[derive(Default)]
pub struct Script {
    pub keys: std::collections::VecDeque<u8>,
    pub out: String,
    /// Lines before "(More)"; 0 (the default) never stops.
    pub page: usize,
    /// The keys are typed ahead, while the Executive pauses (a flashing
    /// `?`); by default each comes only when it is waited for.
    pub ahead: bool,
}

impl Script {
    /// Keys as typed: `\r` is RETURN.
    pub fn typing(s: &str) -> Script {
        Script { keys: s.bytes().collect(), out: String::new(), page: 0, ahead: false }
    }
}

impl Term for Script {
    fn put(&mut self, s: &str) -> io::Result<()> {
        self.out.push_str(s);
        Ok(())
    }

    fn key(&mut self) -> io::Result<u8> {
        self.keys.pop_front().ok_or_else(|| io::ErrorKind::UnexpectedEof.into())
    }

    fn page(&self) -> usize {
        self.page
    }

    fn put_bytes(&mut self, b: &[u8]) -> io::Result<()> {
        self.out.push_str(&String::from_utf8_lossy(b));
        Ok(())
    }

    /// A key typed ahead comes a little into the wait, so that a test
    /// under way gets some time.
    fn key_within(&mut self, wait: std::time::Duration) -> io::Result<Option<u8>> {
        if self.ahead {
            std::thread::sleep(wait.min(std::time::Duration::from_millis(50)));
        }
        Ok(if self.ahead { self.keys.pop_front() } else { None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn telnet_options_are_skipped_and_cr_lf_is_one_return() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut c = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (s, _) = l.accept().unwrap();
        let mut t = Telnet::new(s).unwrap();
        c.write_all(&[IAC, DO, OPT_ECHO, b'a', IAC, SB, 24, 0, b'x', IAC, SE, b'\r', b'\n', b'b', b'\r', 0, IAC, IAC]).unwrap();
        let keys: Vec<u8> = (0..5).map(|_| t.key().unwrap()).collect();
        assert_eq!(keys, [b'a', RETURN, b'b', RETURN, IAC]);
        t.put("x\n").unwrap();
        drop(t);
        let mut got = Vec::new();
        c.read_to_end(&mut got).unwrap();
        assert!(got.ends_with(b"x\r\n"));
    }

    #[test]
    fn keys_with_a_parity_bit_are_taken_without_it() {
        let (typed, keys) = std::sync::mpsc::channel();
        let (out, _shown) = std::sync::mpsc::sync_channel(8);
        let mut t = Channels { keys, out };
        for k in [b'L' | 0x80, 0x8d, b'x' | 0x80] {
            typed.send(k).unwrap();
        }
        assert_eq!((t.key().unwrap(), t.key().unwrap()), (b'L', RETURN));
        assert_eq!(t.byte_within(std::time::Duration::ZERO).unwrap(), Some(b'x' | 0x80), "a file's bytes keep all eight");
    }

    #[test]
    fn a_caller_who_typed_ahead_still_sees_the_last_words() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut c = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (s, _) = l.accept().unwrap();
        let mut t = Telnet::new(s).unwrap();
        c.write_all(b"quit\r\n").unwrap();
        assert_eq!(t.key().unwrap(), b'q');
        t.put("Disconnecting.\n").unwrap();
        drop(t);
        let mut got = Vec::new();
        c.read_to_end(&mut got).expect("closed, not reset");
        assert!(got.ends_with(b"Disconnecting.\r\n"));
    }

    /// The terminal in RAW_MODE ends every printed line at the left
    /// margin, whoever prints it (needs `script` and `stty`, Linux only).
    #[cfg(target_os = "linux")]
    #[test]
    fn lines_printed_on_a_raw_terminal_start_at_the_left_margin() {
        let cmd = format!("stty {}; printf 'one\\ntwo\\n'", RAW_MODE.join(" "));
        let Ok(o) = std::process::Command::new("script").args(["-qec", &cmd, "/dev/null"]).stdin(std::process::Stdio::null()).output() else { return };
        if !o.status.success() {
            return;
        }
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(out.ends_with("one\r\ntwo\r\n"), "{out:?}");
    }
}
