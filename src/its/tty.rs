//! The terminal of an ITS session (ITS 10.0 `ITSTtyImpl`,
//! `ITSDisplayImpl`): text broken at the terminal's width and stopped at
//! its height, and fields typed on a teletypewriter, where nothing shown
//! can be taken back.  BACKSPACE shows `\` and the character taken back,
//! CTRL-W the word taken back in parentheses; CTRL-X starts the field
//! again, CTRL-R shows it again.

use super::{Its, Stop};
use std::io;
use std::time::{Duration, Instant};

pub const CTRL_C: u8 = 3;
pub const CTRL_F: u8 = 6;
pub const BS: u8 = 8;
pub const TAB: u8 = 9;
const CTRL_Q: u8 = 17;
pub const CTRL_R: u8 = 18;
const CTRL_S: u8 = 19;
pub const CTRL_W: u8 = 23;
pub const CTRL_X: u8 = 24;
pub const ESC: u8 = 27;
pub const DEL: u8 = 127;

/// The unit of Set Flow Control's pauses.
const PAUSE: Duration = Duration::from_millis(50);

/// The most keys kept for when they are asked for.
const MOST_AHEAD: usize = 1000;

/// How often a wait for a key looks whether the service is stopping.
const SLICE: Duration = Duration::from_secs(1);

/// What an ASCII terminal, the only kind without a terminal description
/// file, is shown for a character it does not have, an accent included.
const BAD: char = '|';

/// How a field is typed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A password: stars.
    Hidden,
    /// A command or an option: a space or ESC ends it as RETURN does, to
    /// be completed.
    Word,
    /// RETURN ends it.
    Line,
    /// RETURN ends it, and so does the character it has no room for.
    Answer,
    /// ESC ends it, and a RETURN is part of it.
    Text,
}

/// What a field shows before it is typed in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Show {
    /// The prompt and what is offered, which the first character typed
    /// replaces.
    Offer,
    /// The prompt and what is there, to be typed on.
    Again,
    /// Nothing: typing goes on where it was.
    Nothing,
}

/// What ended a word.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ended {
    Return,
    Space,
}

/// How a yes-or-no question was answered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Yes,
    No,
    Cancel,
    Help,
}

/// A number as Mesa reads one: of sixteen bits, a negative one counted down
/// from the top.
fn cardinal(typed: &str) -> Option<usize> {
    let (negative, digits) = match typed.trim().strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, typed.trim()),
    };
    let n: u16 = digits.parse().ok()?;
    Some(usize::from(if negative { n.wrapping_neg() } else { n }))
}

/// Where the text before a word taken back by CTRL-W ends: what is no
/// letter or digit goes, then the letters and digits before it.
pub fn word_start(t: &[char]) -> usize {
    let mut n = t.len();
    while n > 0 && !t[n - 1].is_alphanumeric() {
        n -= 1;
    }
    while n > 0 && t[n - 1].is_alphanumeric() {
        n -= 1;
    }
    n
}

impl Its<'_> {
    // --- Writing ---

    /// Write text where the line stands.
    pub fn put(&mut self, s: &str) -> Result<(), Stop> {
        for c in s.chars() {
            match c {
                '\n' | '\r' => self.newline()?,
                '\t' => loop {
                    self.show(' ')?;
                    if self.col.is_multiple_of(8) {
                        break;
                    }
                },
                c if (c as u32) < 32 || c as u32 == 127 => {
                    self.show('^')?;
                    self.show(char::from(c as u8 ^ 64))?;
                }
                c => self.show(if c.is_ascii() { c } else { BAD })?,
            }
        }
        self.flush()
    }

    /// Write text and end the line, unless it just ended.
    pub fn say(&mut self, s: &str) -> Result<(), Stop> {
        self.put(s)?;
        self.fresh()
    }

    /// End the line, unless it is empty.
    pub fn fresh(&mut self) -> Result<(), Stop> {
        if self.col == 0 {
            return Ok(());
        }
        self.newline()?;
        self.flush()
    }

    fn show(&mut self, c: char) -> Result<(), Stop> {
        let width = self.profile.width;
        if width > 0 && self.col >= width {
            self.newline()?;
        }
        self.out.push(c);
        self.col += 1;
        if c == ' ' && width > 8 && self.col >= width - 8 {
            self.newline()?;
        }
        Ok(())
    }

    /// End the line; after a page of them (Set Height), ask whether to
    /// go on.
    pub fn newline(&mut self) -> Result<(), Stop> {
        if self.profile.padding == 0 {
            self.out.push('\n');
        } else {
            // The filler gives a print head time to come back.
            self.flush()?;
            let mut b = vec![b'\r'];
            b.resize(1 + self.profile.padding, 0);
            b.push(b'\n');
            self.term.put_bytes(&b)?;
        }
        self.col = 0;
        self.flush()?;
        self.poll()?;
        self.lines += 1;
        if self.profile.height > 0 && self.lines >= self.profile.height {
            self.lines = 0;
            const MORE: &str = "More text? (Y/N): ";
            let width = self.profile.width;
            let prompt = if width > 0 && MORE.len() + 8 > width { "More?Y/N:" } else { MORE };
            if self.answer(prompt, false)? != Answer::Yes {
                return Err(Stop::Cancel);
            }
            self.newline()?;
        }
        if self.margin > 0 {
            let width = self.profile.width;
            let n = if width > 0 && self.margin + 8 >= width { width.saturating_sub(8) / 2 } else { self.margin };
            self.out.extend(std::iter::repeat_n(' ', n));
            self.col = n;
        }
        Ok(())
    }

    /// Start lines after this one so many characters in (0: not).
    pub fn set_margin(&mut self, n: usize) {
        self.margin = n;
    }

    fn flush(&mut self) -> Result<(), Stop> {
        if !self.out.is_empty() {
            let s = std::mem::take(&mut self.out);
            let (few, pause) = self.profile.delay;
            if !self.profile.flow || pause == 0 || few == 0 {
                self.term.put(&s)?;
                return Ok(());
            }
            // Set Flow Control: a pause after every few characters, for a
            // slow line.
            for part in s.chars().collect::<Vec<_>>().chunks(few) {
                self.term.put(&part.iter().collect::<String>())?;
                std::thread::sleep(PAUSE * pause as u32);
            }
        }
        Ok(())
    }

    // --- Keys ---

    /// The next key: CR LF and CR NUL are one RETURN.  Ends the session
    /// when the service stops, or at the second long wait in a command.
    pub fn key(&mut self) -> Result<u8, Stop> {
        self.lines = 0;
        let mut idle = Duration::ZERO;
        loop {
            if self.slot.is_some_and(|n| self.server.its.ending(n)) {
                let _ = self.term.put("- connection terminated by Operator");
                self.cut = Some("- connection terminated by Operator");
                return Err(Stop::Hangup);
            }
            let typed = match self.ahead.pop_front() {
                None => self.term.byte_within(SLICE)?,
                b => b,
            };
            match typed {
                Some(b) => {
                    // Seven bits: a terminal may send parity in the eighth.
                    let b = b & 0x7f;
                    let was_cr = std::mem::replace(&mut self.after_cr, b == b'\r');
                    match b {
                        b'\n' | 0 if was_cr => {}
                        b'\n' => return Ok(b'\r'),
                        0 => {}
                        _ => return Ok(b),
                    }
                }
                None => {
                    idle += SLICE;
                    if idle >= self.patience() {
                        idle = Duration::ZERO;
                        self.waited()?;
                    }
                }
            }
        }
    }

    /// How long a wait for a key may be: 15 seconds until someone is
    /// logged on, then five minutes.
    fn patience(&self) -> Duration {
        Duration::from_secs(if self.who.is_some() { 300 } else { 15 })
    }

    /// A long wait: the first in a command is warned of (in the field
    /// editor, the third), the next ends the session.
    fn waited(&mut self) -> Result<(), Stop> {
        self.waits += 1;
        let warn_at = if self.editing { 3 } else { 1 };
        if self.waits > warn_at {
            let _ = self.fresh();
            let _ = self.say("Inactive too long. Logging you off.");
            let _ = self.say("Good-bye.");
            self.cut = Some("inactive too long; issuing disconnect");
            return Err(Stop::Hangup);
        }
        if self.waits == warn_at {
            self.fresh()?;
            self.say(if self.who.is_some() { "Continued inactivity will force log off in five minutes. " } else { "Continued inactivity will force disconnection in fifteen seconds. " })?;
        }
        Ok(())
    }

    /// Between lines: CTRL-C stops what is written, CTRL-S holds it up to
    /// CTRL-Q (Set Flow Control), and other keys wait their turn.
    fn poll(&mut self) -> Result<(), Stop> {
        let mut held: Option<Instant> = None;
        let mut read = 0;
        loop {
            let wait = if held.is_some() { SLICE } else { Duration::ZERO };
            let k = self.term.key_within(wait)?.map(|b| b & 0x7f);
            let was_cr = k.is_some() && std::mem::replace(&mut self.after_cr, false);
            match k {
                Some(b'\n' | 0) if was_cr => {}
                Some(CTRL_C) => {
                    self.ahead.clear();
                    return Err(Stop::Cancel);
                }
                Some(CTRL_S) if self.profile.flow => held = Some(Instant::now()),
                Some(CTRL_Q) if self.profile.flow => held = None,
                // More than a person types ahead is dropped.
                Some(b) if self.ahead.len() < MOST_AHEAD => self.ahead.push_back(b),
                Some(_) => {}
                None if held.is_none_or(|t| t.elapsed() >= self.patience()) => return Ok(()),
                None => {}
            }
            read += 1;
            // Keys that never stop coming don't hold up what is written.
            let is_flood = held.is_none() && read > MOST_AHEAD;
            if is_flood || self.slot.is_some_and(|n| self.server.its.ending(n)) {
                return Ok(());
            }
        }
    }

    /// The raw byte stream under the terminal, for XModem.
    pub fn byte_within(&mut self, wait: Duration) -> io::Result<Option<u8>> {
        self.after_cr = false;
        match self.ahead.pop_front() {
            None => self.term.byte_within(wait),
            b => Ok(b),
        }
    }

    pub fn put_raw(&mut self, b: &[u8]) -> io::Result<()> {
        self.term.put_bytes(b)
    }

    // --- Fields ---

    fn shown(&mut self, prompt: &str, buf: &str, kind: Kind) -> Result<(), Stop> {
        self.put(prompt)?;
        if kind == Kind::Hidden {
            self.put(&"*".repeat(buf.chars().count()))
        } else {
            self.put(buf)
        }
    }

    /// Type a field of at most `max` characters into `buf`.
    pub fn field(&mut self, prompt: &str, buf: &mut String, kind: Kind, show: Show, max: usize) -> Result<Ended, Stop> {
        if show != Show::Nothing {
            self.shown(prompt, buf, kind)?;
        }
        let mut k = self.key()?;
        let edits = matches!(k, BS | DEL | CTRL_W | CTRL_R | CTRL_X | b' ' | b'\r' | ESC | CTRL_C);
        if show == Show::Offer && !buf.is_empty() && !edits {
            // Xerox's left arrow, which this terminal does not have.
            self.put(" \u{2190} ")?;
            buf.clear();
        }
        let mut told = false;
        loop {
            match k {
                CTRL_C => return Err(Stop::Cancel),
                b'\r' if kind != Kind::Text => return Ok(Ended::Return),
                b' ' | ESC if kind == Kind::Word => return Ok(Ended::Space),
                ESC if kind == Kind::Text => return Ok(Ended::Return),
                BS | DEL => {
                    if let Some(c) = buf.pop() {
                        self.put("\\")?;
                        self.echo(c, kind)?;
                    }
                }
                CTRL_W => {
                    let t: Vec<char> = buf.chars().collect();
                    let at = word_start(&t);
                    if at < t.len() {
                        *buf = t[..at].iter().collect();
                        self.put("(")?;
                        for &c in &t[at..] {
                            self.echo(c, kind)?;
                        }
                        self.put(")")?;
                    }
                }
                CTRL_R => {
                    self.newline()?;
                    self.shown(prompt, buf, kind)?;
                }
                CTRL_X => {
                    self.put("XXX\n")?;
                    buf.clear();
                    self.put(prompt)?;
                }
                _ => {
                    let c = if k == b'\r' { '\n' } else { k as char };
                    if buf.chars().count() < max {
                        buf.push(c);
                        self.echo(c, kind)?;
                    } else if kind == Kind::Answer {
                        return Ok(Ended::Return);
                    } else if !std::mem::replace(&mut told, true) {
                        self.put("\n\nThe maximum length for this field has been reached.  The contents of the field will be truncated.")?;
                        self.fresh()?;
                    }
                }
            }
            k = self.key()?;
        }
    }

    fn echo(&mut self, c: char, kind: Kind) -> Result<(), Stop> {
        let mut b = [0; 4];
        self.put(if kind == Kind::Hidden { "*" } else { c.encode_utf8(&mut b) })
    }

    /// A line typed at a prompt, `offered` standing until something else
    /// is typed.
    pub fn ask(&mut self, prompt: &str, offered: &str, max: usize) -> Result<String, Stop> {
        let mut buf = offered.to_string();
        self.field(prompt, &mut buf, Kind::Line, Show::Offer, max)?;
        self.fresh()?;
        Ok(buf)
    }

    pub fn ask_hidden(&mut self, prompt: &str) -> Result<String, Stop> {
        let mut buf = String::new();
        self.field(prompt, &mut buf, Kind::Hidden, Show::Offer, 100)?;
        self.fresh()?;
        Ok(buf)
    }

    /// Text up to ESC, typed after what `text` holds already.
    pub fn text(&mut self, prompt: &str, text: &mut String, max: usize) -> Result<(), Stop> {
        self.field(prompt, text, Kind::Text, Show::Again, max)?;
        self.fresh()
    }

    /// Ask until the answer starts "yes" or "no"; `?` is an answer where
    /// there is help.
    pub fn answer(&mut self, question: &str, help: bool) -> Result<Answer, Stop> {
        loop {
            let mut a = String::new();
            match self.field(question, &mut a, Kind::Answer, Show::Offer, 20) {
                Err(Stop::Cancel) => return Ok(Answer::Cancel),
                r => r?,
            };
            let a = a.to_ascii_lowercase();
            if !a.is_empty() {
                if help && a.ends_with('?') {
                    return Ok(Answer::Help);
                }
                if "yes".starts_with(&a) {
                    return Ok(Answer::Yes);
                }
                if "no".starts_with(&a) {
                    return Ok(Answer::No);
                }
            }
            self.say(" - Invalid option.")?;
            self.say(if help { "Type \"Y\", \"N\", \"?\" (for help), or Control-C to cancel command." } else { "Type \"Y\", \"N\", or Control-C to cancel command." })?;
        }
    }

    /// A yes-or-no question; CTRL-C cancels the command.
    pub fn yes(&mut self, question: &str) -> Result<bool, Stop> {
        let a = self.answer(question, false)?;
        self.fresh()?;
        match a {
            Answer::Yes => Ok(true),
            Answer::Cancel => Err(Stop::Cancel),
            _ => Ok(false),
        }
    }

    /// A yes-or-no question whose `?` shows `help`.
    pub fn yes_or_help(&mut self, question: &str, help: &str) -> Result<bool, Stop> {
        loop {
            let a = self.answer(question, true)?;
            // The help goes on after the `?`.
            if a == Answer::Help {
                self.say(help)?;
                continue;
            }
            self.fresh()?;
            match a {
                Answer::Yes => return Ok(true),
                Answer::Cancel => return Err(Stop::Cancel),
                _ => return Ok(false),
            }
        }
    }

    /// A number from `low` to `high`; 0 always does.
    pub fn number(&mut self, prompt: &str, offered: Option<usize>, low: usize, high: usize) -> Result<usize, Stop> {
        let mut a = offered.map(|n| n.to_string()).unwrap_or_default();
        loop {
            self.field(prompt, &mut a, Kind::Line, Show::Offer, 10)?;
            match cardinal(&a) {
                None => self.say(" - Invalid parameter. Number expected.")?,
                Some(n) if n == 0 || (low..=high).contains(&n) => {
                    self.fresh()?;
                    return Ok(n);
                }
                Some(_) => self.say(" - Number out of range.")?,
            }
        }
    }

    /// One of `items` by its number, from `low`; the list is shown again
    /// after an answer that is none of them.
    pub fn choice(&mut self, title: &str, items: &[&str], prompt: &str, low: usize) -> Result<usize, Stop> {
        let mut a = low.to_string();
        loop {
            self.say(title)?;
            for (i, item) in items.iter().enumerate() {
                self.say(&format!("{:>12}{}{item}", i + 1, if items.len() > 9 { "   " } else { "  " }))?;
            }
            self.field(prompt, &mut a, Kind::Line, Show::Offer, 10)?;
            match cardinal(&a) {
                None => self.say(" - Invalid parameter. Number expected.")?,
                Some(n) if (low..=items.len()).contains(&n) => {
                    self.fresh()?;
                    return Ok(n);
                }
                Some(_) => self.say(" - Number out of range.")?,
            }
        }
    }
}
