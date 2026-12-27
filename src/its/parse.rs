//! Commands and options at an ITS prompt (ITS 10.0 `ITSParsersImpl`):
//! typed in full or in part, completed by a space or ESC, listed by `?`
//! and RETURN.

use super::tty::{Ended, Kind, Show};
use super::{Its, Stop};

/// The options `typed` starts, and what they all go on with after it.
/// One typed in full is alone if it starts no other.
#[derive(Debug, PartialEq, Eq)]
pub struct Found {
    pub fits: Vec<&'static str>,
    pub exact: Option<&'static str>,
    pub more: String,
}

pub fn find(typed: &str, among: &[&'static str]) -> Found {
    let n = typed.len();
    let fits: Vec<&'static str> = among.iter().copied().filter(|o| n > 0 && o.get(..n).is_some_and(|s| s.eq_ignore_ascii_case(typed))).collect();
    let exact = fits.iter().copied().find(|o| o.len() == n);
    let more = match fits.split_first() {
        None => String::new(),
        Some((first, rest)) => {
            let first = &first[n..];
            let same = rest.iter().map(|o| first.bytes().zip(o[n..].bytes()).take_while(|(a, b)| a == b).count()).min().unwrap_or(first.len());
            first[..same].to_string()
        }
    };
    Found { fits, exact, more }
}

/// As far as the next word of `s`.
fn a_word(s: &str) -> &str {
    s.find(' ').map_or(s, |i| &s[..=i])
}

impl Its<'_> {
    fn list_options(&mut self, v: &[&str]) -> Result<(), Stop> {
        self.say(&format!("Possible commands or options are: {}", v.join(", ")))
    }

    /// One of `options`, `offered` standing until something else is
    /// typed.
    pub fn option(&mut self, prompt: &str, options: &[&'static str], offered: &str) -> Result<&'static str, Stop> {
        const NONE: &str = " - This command or option is not available.";
        const HELP: &str = " Type \"?\" for help.";
        let mut typed = offered.to_string();
        let mut show = Show::Offer;
        loop {
            let ended = self.field(prompt, &mut typed, Kind::Word, show, 40)?;
            show = Show::Again;
            if ended == Ended::Return && typed.ends_with('?') {
                typed.pop();
                let f = find(&typed, options);
                if f.fits.is_empty() {
                    if !typed.is_empty() {
                        self.say(NONE)?;
                    }
                    self.fresh()?;
                    self.list_options(options)?;
                } else {
                    self.fresh()?;
                    if f.fits.len() > 1 {
                        self.list_options(&f.fits)?;
                    }
                    typed.push_str(&f.more);
                }
                continue;
            }
            let f = find(&typed, options);
            if f.fits.is_empty() {
                if typed.is_empty() {
                    if ended == Ended::Space {
                        self.put(" ")?;
                        show = Show::Nothing;
                    } else {
                        self.fresh()?;
                    }
                } else {
                    self.say(NONE)?;
                    self.say(HELP)?;
                }
                continue;
            }
            match (ended, f.exact) {
                (Ended::Return, Some(o)) => {
                    self.fresh()?;
                    return Ok(o);
                }
                (Ended::Return, None) if f.fits.len() == 1 => {
                    self.put(&f.more)?;
                    self.fresh()?;
                    return Ok(f.fits[0]);
                }
                (Ended::Return, None) => {
                    if f.more.is_empty() {
                        self.say(" - Ambiguous.")?;
                    }
                    self.fresh()?;
                    self.list_options(&f.fits)?;
                    typed.push_str(&f.more);
                }
                (Ended::Space, _) => {
                    // A whole word typed goes on to the next one, though
                    // other options start alike.
                    let next = f.fits.iter().any(|o| o[typed.len()..].starts_with(' '));
                    let more = if next { " " } else { a_word(&f.more) };
                    if !more.is_empty() {
                        self.put(more)?;
                        typed.push_str(more);
                        show = Show::Nothing;
                    } else if f.exact.is_some() {
                        self.say(" - Press RETURN to execute.")?;
                    } else {
                        self.say(" - Ambiguous.")?;
                        self.list_options(&f.fits)?;
                    }
                }
            }
        }
    }

    /// A menu's options, of which `?` is one.
    fn list_menu(&mut self, options: &[&'static str]) -> Result<(), Stop> {
        self.list_options(&[options, &["?"]].concat())
    }

    /// One of a menu's options (ITS 10.0 `ITSParseImpl` entry 18), and
    /// whether help on it is asked for (`?` after it; with none, the
    /// options are listed); RETURN alone is `empty`.
    pub fn menu(&mut self, prompt: &str, options: &[&'static str], empty: &'static str) -> Result<(&'static str, bool), Stop> {
        let mut typed = String::new();
        loop {
            let ended = self.field(prompt, &mut typed, Kind::Word, Show::Again, 40)?;
            let help = typed.ends_with('?');
            if help {
                typed.pop();
            }
            if typed.is_empty() {
                self.fresh()?;
                if help {
                    self.list_menu(options)?;
                }
                return Ok((if help { "" } else { empty }, help));
            }
            let f = find(&typed, options);
            if let Some(o) = f.exact.or(if f.fits.len() == 1 { f.fits.first().copied() } else { None }) {
                self.put(&f.more)?;
                self.fresh()?;
                return Ok((o, help));
            }
            if f.fits.is_empty() {
                self.fresh()?;
                self.say(" - This command or option is not available.")?;
                typed.clear();
                self.list_menu(options)?;
                continue;
            }
            typed.push_str(&f.more);
            if f.more.is_empty() {
                self.say(" - Ambiguous.")?;
            } else if ended == Ended::Space && !help {
                self.fresh()?;
                continue;
            }
            self.fresh()?;
            self.list_options(&f.fits)?;
        }
    }
}
