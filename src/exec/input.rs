//! What the Executive asks: Services 11.2's TextInputImpl.  A question is
//! put as `<prompt>:  ` with any default typed in; "?" gives its help and
//! asks again; a key it can't take flashes a `?`; and an answer it can't
//! use is told in TextInput's words before the question comes again
//! ("Parameter Required", "Number out of range", "Invalid Choices",
//! "Invalid date", ...).

use super::term::{Answer, Question, Term};
use super::{edit, format, Session, Stop};
use crate::chs::{Name, MAX_DOMAIN, MAX_OBJECT, MAX_ORGANIZATION};
use std::io;
use std::ops::RangeInclusive;

/// How text typed at a prompt is shown.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Echo {
    Plain,
    /// Passwords: a star for each character.
    Hidden,
}

/// The keys a question takes; any other flashes a `?`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Keys {
    Any,
    /// `Y`, `y`, `N` and `n`.
    YesNo,
    /// Digits and the hyphen.
    Number,
    /// Digits, hyphens and commas (`1,3-5`).
    Choices,
}

impl Keys {
    pub(super) fn takes(self, k: u8) -> bool {
        match self {
            Keys::Any => true,
            Keys::YesNo => matches!(k, b'Y' | b'y' | b'N' | b'n'),
            Keys::Number => k.is_ascii_digit() || k == b'-',
            Keys::Choices => k.is_ascii_digit() || matches!(k, b'-' | b','),
        }
    }
}

/// How a prompt's line editor ended.
pub(super) enum Typed {
    Line(String),
    /// "?" was typed at a question (not a password): show its help.
    Help,
}

/// Whether a name asked for is one there is, or a new one, which may not
/// have the characters that names are searched and written with.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Naming {
    Known,
    New,
}

const REQUIRED: &str = "Parameter Required";
const TOO_SHORT: &str = "Minimum number of characters is 1";
/// What no part of a new name may have.
const SPECIAL: [char; 10] = ['*', ',', ';', '<', '>', '@', '[', ']', '#', ':'];

/// Ask for a line on a terminal with no session (`Network number:  `),
/// with an answer already typed if `default` is given; Ctrl-C cancels.
/// "?" asks again, as a TextInput prompt with no help of its own does.
pub fn ask_on(term: &mut dyn Term, prompt: &str, echo: Echo, default: &str) -> Result<String, Stop> {
    ask_helped(term, prompt, echo, default, &mut |_| Ok(()))
}

/// Ask for a line after `text` exactly as given, with no colon added: a
/// prompt that is not TextInput's (the Greeter's "Please enter your
/// choice: ").  A "?" is taken as a line of its own.
pub fn ask_plain(term: &mut dyn Term, text: &str, echo: Echo) -> Result<String, Stop> {
    match prompt_once(term, text, echo, Keys::Any, "")? {
        Typed::Line(l) => Ok(l.trim().to_string()),
        Typed::Help => Ok("?".into()),
    }
}

/// Ask for a line, calling `help` when "?" is typed and then asking
/// again (Services 11.2 TextInputImpl: the "?" is echoed, the line ends,
/// the caller's helpProc runs and the prompt is put again).  The prompt
/// is followed by a colon and two spaces, TextInput's "<1>:  ".
pub fn ask_helped(
    term: &mut dyn Term,
    prompt: &str,
    echo: Echo,
    default: &str,
    help: &mut dyn FnMut(&mut dyn Term) -> io::Result<()>,
) -> Result<String, Stop> {
    if let Some(Answer::Text(a)) = term.ask(Question::Text { prompt, hidden: echo == Echo::Hidden, default })? {
        return Ok(a.trim().to_string());
    }
    loop {
        match prompt_once(term, &format!("{prompt}:  "), echo, Keys::Any, default)? {
            Typed::Line(l) => return Ok(l.trim().to_string()),
            Typed::Help => help(term)?,
        }
    }
}

/// Put `text` and edit one answer; a finished line ends with a newline.
fn prompt_once(term: &mut dyn Term, text: &str, echo: Echo, keys: Keys, default: &str) -> Result<Typed, Stop> {
    term.put(text)?;
    let t = edit(term, echo, keys, None, default)?;
    if matches!(t, Typed::Line(_)) {
        term.put("\n")?;
    }
    Ok(t)
}

/// TextInput's indent for numbered choices and their prompt (8 blanks).
const CHOICE_INDENT: &str = "        ";

/// A numbered list as TextInput's GetChoice puts it: the title and each
/// choice 8 blanks in, the choice number padded to five columns.
pub fn choice_list(title: &str, items: &[String]) -> String {
    let mut text = String::new();
    if !title.is_empty() {
        text.push_str(&format!("{CHOICE_INDENT}{title}\n"));
    }
    for (i, it) in items.iter().enumerate() {
        text.push_str(&format!("{CHOICE_INDENT}{:<5}{it}\n", i + 1));
    }
    text
}

/// Choose one of a numbered list on a terminal with no session, `default`
/// (an index) typed in; an empty answer chooses none, where `none_ok`.
pub fn choose_on(term: &mut dyn Term, title: &str, items: &[String], default: Option<usize>, none_ok: bool) -> Result<Option<usize>, Stop> {
    if let Some(Answer::One(a)) = term.ask(Question::One { title, items, default, none: none_ok })? {
        return Ok(a.filter(|i| *i < items.len()));
    }
    let list = choice_list(title, items);
    let typed = default.filter(|d| *d < items.len()).map(|d| (d + 1).to_string()).unwrap_or_default();
    term.put(&list)?;
    loop {
        match prompt_once(term, &format!("{CHOICE_INDENT}Enter choice number: "), Echo::Plain, Keys::Number, &typed)? {
            Typed::Help => term.put(&list)?,
            Typed::Line(a) => match a.trim() {
                "" if none_ok => return Ok(None),
                "" => term.put(&format!("{REQUIRED}\n"))?,
                a => match a.parse::<usize>() {
                    Ok(n) if (1..=items.len()).contains(&n) => return Ok(Some(n - 1)),
                    _ => term.put(&format!(" Enter a number between 1 and {}\n", items.len()))?,
                },
            },
        }
    }
}

impl Session<'_> {
    /// Ask for a line (`User name: `); Ctrl-C cancels.
    pub fn ask(&mut self, prompt: &str) -> Result<String, Stop> {
        self.ask_with(prompt, Echo::Plain)
    }

    /// Ask, putting `help` (lines) when "?" is typed and asking again:
    /// a TextInput prompt with a helpProc of its own.
    pub fn ask_help(&mut self, prompt: &str, help: &str) -> Result<String, Stop> {
        ask_helped(&mut self.term, prompt, Echo::Plain, "", &mut |t| t.put(&format!("{help}\n")))
    }

    pub fn ask_with(&mut self, prompt: &str, echo: Echo) -> Result<String, Stop> {
        ask_on(&mut self.term, prompt, echo, "")
    }

    /// Ask with an answer already typed (`File List: *`): RETURN takes
    /// it, and typing replaces it.
    pub fn ask_default(&mut self, prompt: &str, default: &str) -> Result<String, Stop> {
        ask_on(&mut self.term, prompt, Echo::Plain, default)
    }

    /// Ask until `read` takes the answer, which it refuses with what to
    /// say.
    pub fn ask_until<T>(&mut self, prompt: &str, default: &str, read: impl FnMut(&str) -> Result<T, &'static str>) -> Result<T, Stop> {
        self.ask_keys(prompt, Keys::Any, default, read)
    }

    fn ask_keys<T>(&mut self, prompt: &str, keys: Keys, default: &str, mut read: impl FnMut(&str) -> Result<T, &'static str>) -> Result<T, Stop> {
        loop {
            let a = match self.term.ask(Question::Text { prompt, hidden: false, default })? {
                Some(Answer::Text(a)) => a,
                _ => match prompt_once(&mut self.term, &format!("{prompt}:  "), Echo::Plain, keys, default)? {
                    Typed::Line(a) => a,
                    Typed::Help => continue,
                },
            };
            match read(a.trim()) {
                Ok(v) => return Ok(v),
                Err(why) => self.say(why)?,
            }
        }
    }

    /// A text of at least one character (entry 18).
    pub fn ask_needed(&mut self, prompt: &str, default: &str) -> Result<String, Stop> {
        self.ask_until(prompt, default, |a| if a.is_empty() { Err(TOO_SHORT) } else { Ok(a.to_string()) })
    }

    /// A Clearinghouse name in full, the server's domain and organization
    /// for what is left out (entries 22, 33, 38 and 42).
    pub fn ask_name(&mut self, prompt: &str, naming: Naming) -> Result<Name, Stop> {
        self.ask_name_default(prompt, naming, "")
    }

    /// The same with a name offered.
    pub fn ask_name_default(&mut self, prompt: &str, naming: Naming, default: &str) -> Result<Name, Stop> {
        let (d, o) = self.server.domain();
        let defaults = Name::new("", &d, &o);
        self.ask_until(prompt, default, |a| {
            let n = Name::parse(a, &defaults);
            let parts = [n.object.as_str(), n.domain.as_str(), n.organization.as_str()];
            let long = |part: &str, most: usize| part.chars().count() > most;
            match () {
                () if a.is_empty() => Err(TOO_SHORT),
                () if long(&n.object, MAX_OBJECT) => Err("Local part of fully-qualified name too long - 40 characters maximum"),
                () if long(&n.domain, MAX_DOMAIN) => Err("Domain part of fully-qualified name too long - 20 characters maximum"),
                () if long(&n.organization, MAX_ORGANIZATION) => Err("Organization part of fully-qualified name too long - 20 characters maximum"),
                () if parts.contains(&"") => Err("Must specify name, domain and organization"),
                () if naming == Naming::New && parts.iter().any(|p| p.contains(SPECIAL)) => Err("Special Characters  * [] <> # , ; : @  not allowed"),
                () => Ok(n),
            }
        })
    }

    /// A number within `range` (TextInputImpl entries 39 and 44).
    pub fn ask_number(&mut self, prompt: &str, range: RangeInclusive<u32>, default: Option<u32>) -> Result<u32, Stop> {
        self.number(prompt, default, |a| number_in(a, &range).and_then(|n| n.ok_or(REQUIRED)))
    }

    /// The same, or none if nothing is typed.
    pub fn ask_optional_number(&mut self, prompt: &str, range: RangeInclusive<u32>, default: Option<u32>) -> Result<Option<u32>, Stop> {
        self.number(prompt, default, |a| number_in(a, &range))
    }

    fn number<T>(&mut self, prompt: &str, default: Option<u32>, read: impl FnMut(&str) -> Result<T, &'static str>) -> Result<T, Stop> {
        self.ask_keys(prompt, Keys::Number, &default.map(|n| n.to_string()).unwrap_or_default(), read)
    }

    /// A date, with a time or not, in the server's zone (entry 13); none
    /// if nothing is typed.
    pub fn ask_date(&mut self, prompt: &str, default: Option<i64>) -> Result<Option<i64>, Stop> {
        let typed = default.map(format::local_date).unwrap_or_default();
        self.ask_until(prompt, &typed, |a| match a {
            "" => Ok(None),
            a => crate::xtime::parse(a, crate::time::host_utc_offset()).map(|t| Some(format::clock().unix_back(t))).ok_or("Invalid date"),
        })
    }

    /// A time of day, as seconds since midnight (entry 50); none if
    /// nothing is typed.
    pub fn ask_clock(&mut self, prompt: &str, default: &str) -> Result<Option<u32>, Stop> {
        self.ask_until(prompt, default, |a| match a {
            "" => Ok(None),
            a => crate::xtime::parse_clock(a).map(Some).ok_or("Invalid time"),
        })
    }

    /// A yes-or-no question: `Confirm (Y/N):  `.
    pub fn confirm(&mut self, question: &str) -> Result<bool, Stop> {
        self.yes_or_no(question, None)
    }

    /// A yes-or-no question with an answer offered, typed in after the
    /// prompt.
    pub fn confirm_default(&mut self, question: &str, yes: bool) -> Result<bool, Stop> {
        self.yes_or_no(question, Some(yes))
    }

    /// Entry 21: the first letter answers, and one is needed.
    fn yes_or_no(&mut self, question: &str, default: Option<bool>) -> Result<bool, Stop> {
        if let Some(Answer::YesNo(a)) = self.term.ask(Question::YesNo { question, default })? {
            return Ok(a);
        }
        let typed = match default {
            Some(true) => "Y",
            Some(false) => "N",
            None => "",
        };
        self.ask_keys(&format!("{question} (Y/N)"), Keys::YesNo, typed, |a| match a.bytes().next() {
            Some(b'Y' | b'y') => Ok(true),
            Some(b'N' | b'n') => Ok(false),
            // A line-mode console sends what the question can't take.
            Some(_) | None => Err(REQUIRED),
        })
    }

    /// Choose one of a numbered list; an empty answer chooses none.  A
    /// number out of range is answered " Enter a number between 1 and n"
    /// and asked again; "?" puts the list again (entry 45, GetChoice).
    pub fn choose(&mut self, title: &str, items: &[String]) -> Result<Option<usize>, Stop> {
        self.choose_from(title, items, None, true)
    }

    /// Choose one of a numbered list that must be chosen from, offering
    /// `default` (an index) typed in, as GetChoice's default does.
    pub fn choose_default(&mut self, title: &str, items: &[&str], default: Option<usize>) -> Result<usize, Stop> {
        let items: Vec<String> = items.iter().map(|i| (*i).to_string()).collect();
        loop {
            if let Some(i) = self.choose_from(title, &items, default, false)? {
                return Ok(i);
            }
        }
    }

    /// The same with one offered; an answer rubbed out chooses none.
    pub fn choose_or_none(&mut self, title: &str, items: &[String], default: Option<usize>) -> Result<Option<usize>, Stop> {
        self.choose_from(title, items, default, true)
    }

    fn choose_from(&mut self, title: &str, items: &[String], default: Option<usize>, none_ok: bool) -> Result<Option<usize>, Stop> {
        choose_on(&mut self.term, title, items, default, none_ok)
    }

    /// Choose any of a numbered list (`1,3-5`); an empty answer chooses
    /// none.
    pub fn choose_many(&mut self, items: &[String]) -> Result<Vec<usize>, Stop> {
        self.choose_many_as("Select choices:", items)
    }

    /// Choose any of a numbered list under a title of its own
    /// ("Installation choices:").
    pub fn choose_many_as(&mut self, title: &str, items: &[String]) -> Result<Vec<usize>, Stop> {
        if let Some(Answer::Many(mut v)) = self.term.ask(Question::Many { title, items })? {
            v.retain(|i| *i < items.len());
            return Ok(v);
        }
        let list = choice_list(title, items);
        self.term.put(&list)?;
        loop {
            match prompt_once(&mut self.term, &format!("{CHOICE_INDENT}Enter one or more choices: "), Echo::Plain, Keys::Choices, "")? {
                Typed::Help => self.term.put(&list)?,
                Typed::Line(a) => match parse_choices(&a, items.len()) {
                    Ok(v) => return Ok(v),
                    Err(why) => self.say(why)?,
                },
            }
        }
    }
}

/// The number typed, if any, or what is wrong with it.
fn number_in(typed: &str, range: &RangeInclusive<u32>) -> Result<Option<u32>, &'static str> {
    if typed.is_empty() {
        return Ok(None);
    }
    format::parse_number(typed).and_then(|n| u32::try_from(n).ok()).filter(|n| range.contains(n)).map(Some).ok_or("Number out of range")
}

/// Choice numbers as typed, each once, or what is wrong with them
/// (TextInputImpl entry 30).  A line-mode console may put blanks between
/// them.
pub fn parse_choices(s: &str, n: usize) -> Result<Vec<usize>, &'static str> {
    let number = |t: &str| match t.parse::<usize>() {
        Ok(i) if (1..=n).contains(&i) => Ok(i),
        Ok(_) => Err("Number out of range"),
        Err(_) => Err("Invalid Choices"),
    };
    let mut v = Vec::new();
    for part in s.split([' ', ',']).filter(|p| !p.is_empty()) {
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (number(a)?, number(b)?),
            None => (number(part)?, number(part)?),
        };
        if b < a {
            return Err("Invalid Range");
        }
        for i in a..=b {
            if !v.contains(&(i - 1)) {
                v.push(i - 1);
            }
        }
    }
    Ok(v)
}
