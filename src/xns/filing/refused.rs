//! What the server log says of the calls the File Service refuses.
//! SDS 14's file server tells only the caller; this is Drongo's own.
//!
//! A line is for what an administrator can mend: rights, locks, space, a
//! volume that is not there, a trouble of the host.  What a client meets in
//! ordinary work (no such file, a name already taken, a session that ended,
//! arguments it is to put right) is left to the client, and refused
//! credentials to the Authentication Service, which logs them.

use super::attributes::{read_sequence, Attribute, NAME, PATHNAME};
use super::{authentication, read_handle, read_string, AccessProblem, Fail, Node, Service, ServiceProblem, SpaceProblem};
use crate::chs::Name;
use crate::xns::courier::Reader;
use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// A line is written once in this long, however often a client tries again,
const AGAIN: Duration = Duration::from_secs(600);
/// and no more than this many different ones.
const LINES: usize = 20;
/// The characters of a name in a line.
const NAME_SHOWN: usize = 100;

/// Where the lines go, and those written lately.
#[derive(Default)]
pub struct Refused {
    pub log: crate::xns::Refusals,
    lately: Mutex<Lately>,
}

#[derive(Default)]
struct Lately {
    since: Option<Instant>,
    lines: HashSet<String>,
    left_out: u64,
}

impl Refused {
    fn tell(&self, line: String, now: Instant) {
        let mut l = self.lately.lock().unwrap_or_else(PoisonError::into_inner);
        let mut left_out = 0;
        if l.since.is_none_or(|t| now.duration_since(t) >= AGAIN) {
            left_out = l.left_out;
            *l = Lately { since: Some(now), ..Lately::default() };
        }
        let new = l.lines.len() < LINES && l.lines.insert(line.clone());
        if !new {
            l.left_out += 1;
        }
        drop(l);
        if left_out > 0 {
            self.log.tell(&format!("{left_out} more refused requests, repeated or too many to list, came after those above."));
        }
        if new {
            self.log.tell(&line);
        }
    }
}

/// Why, in words, or None for what is not logged.
fn why(f: &Fail) -> Option<String> {
    let words = match f {
        Fail::Access(p) => match p {
            AccessProblem::AccessRightsInsufficient => "insufficient access rights",
            AccessProblem::AccessRightsIndeterminate => "the access rights hang on a group that could not be looked up",
            AccessProblem::FileDamaged => "the file is damaged",
            AccessProblem::FileInUse | AccessProblem::FileOpen => "the file is in use",
            AccessProblem::VolumeNotFound => "there is no such volume",
            AccessProblem::FileNotFound => return None,
        },
        Fail::Space(SpaceProblem::AllocationExceeded) => "the page limit is reached",
        Fail::Space(SpaceProblem::MediumFull) => "the disk is full",
        Fail::Service(ServiceProblem::ServiceFull) => "too many sessions are open",
        Fail::Service(ServiceProblem::ServiceUnavailable | ServiceProblem::ServiceUnknown) => "no such volume is online",
        Fail::Undefined(super::OUT_OF_HANDLES) => "too many files are open",
        Fail::Undefined(0) => "the host gave an error",
        Fail::Undefined(n) => return Some(format!("the host gave an error ({})", std::io::Error::from_raw_os_error(i32::from(*n)))),
        Fail::Service(ServiceProblem::CannotAuthenticate)
        | Fail::Authentication(_)
        | Fail::AttributeType(..)
        | Fail::AttributeValue(..)
        | Fail::ControlType(..)
        | Fail::ControlValue(..)
        | Fail::ScopeType(..)
        | Fail::ScopeValue(..)
        | Fail::Handle(_)
        | Fail::Insertion(_)
        | Fail::Range(_)
        | Fail::Session
        | Fail::ServiceAlreadySet
        | Fail::Transfer(_) => return None,
    };
    Some(words.into())
}

/// What a procedure was to do with the file it names.
fn deed(procedure: u16) -> &'static str {
    match procedure {
        2 => "opening",
        4 => "making",
        5 => "deleting",
        6 | 7 => "locking",
        8 => "looking at",
        9 => "changing",
        10 => "copying",
        11 => "moving",
        12 | 16 => "storing",
        14 | 23 => "writing",
        17 => "finding a file in",
        18 => "listing",
        20 => "setting the access lists in",
        _ => "reading",
    }
}

/// A name from the network as one line of the log shows it.
fn shown(name: &str) -> String {
    let mut s: String = name.chars().take(NAME_SHOWN).map(|c| if c == ' ' || c.is_ascii_graphic() { c } else { '?' }).collect();
    if name.chars().nth(NAME_SHOWN).is_some() {
        s.push_str("...");
    }
    s
}

fn text(name: &[u8]) -> String {
    name.iter().map(|&b| char::from(b)).collect()
}

/// The name or pathname a client gives.
fn given(attrs: &[Attribute]) -> Option<String> {
    [NAME, PATHNAME].iter().find_map(|k| attrs.iter().find(|a| a.kind == *k)).and_then(|a| read_string(&a.value).ok()).map(|n| text(&n))
}

impl Service {
    /// Log that a call was refused, if that is worth a line.  `session` is
    /// the caller's, once it is known.
    pub(super) fn tell_refused(&self, version: u16, procedure: u16, args: &[u8], session: Option<u32>, f: &Fail) {
        let Some(why) = why(f) else { return };
        let what = match (procedure, session) {
            (0, _) => self.logon_asked(version, args),
            (_, None) => return,
            (21, Some(s)) => Name::read(&mut Reader::new(args)).ok().map(|n| format!("{} was refused \"{}\"", shown(&self.who(s).to_string()), shown(&n.to_string()))),
            (_, Some(s)) => {
                let (file, volume) = self.file_asked(procedure, args, s);
                let on = if volume.is_empty() { String::new() } else { format!(" on {}", shown(&volume)) };
                Some(format!("{} was refused {} {file}{on}", shown(&self.who(s).to_string()), deed(procedure)))
            }
        };
        if let Some(what) = what {
            self.activity.refused.tell(format!("{what}: {why}."), Instant::now());
        }
    }

    /// Who asked to log on, and to what.
    fn logon_asked(&self, version: u16, args: &[u8]) -> Option<String> {
        let mut r = Reader::new(args);
        let volume = if version < 4 { Name::default() } else { Name::read(&mut r).ok()? };
        let who = match authentication::Credentials::from_parts(r.word().ok()?, &r.words().ok()?, &[]).ok()? {
            authentication::Credentials::Simple { name, .. } if !name.object.is_empty() => shown(&self.dir.db.complete(&name).to_string()),
            _ => "A user".into(),
        };
        Some(format!("{who} was refused logon to \"{}\"", shown(&volume.to_string())))
    }

    /// The file a call is about, quoted, and the volume it is on.
    fn file_asked(&self, procedure: u16, args: &[u8], session: u32) -> (String, String) {
        let mut r = Reader::new(args);
        // Open's attributes come first; Create, Store and Deserialize name
        // a new file in the directory.
        let (attrs, dir) = match procedure {
            2 => {
                let attrs = read_sequence(&mut r).unwrap_or_default();
                (attrs, read_handle(&mut r).unwrap_or(0))
            }
            4 | 12 | 16 => {
                let dir = read_handle(&mut r).unwrap_or(0);
                (read_sequence(&mut r).unwrap_or_default(), dir)
            }
            _ => (Vec::new(), read_handle(&mut r).unwrap_or(0)),
        };
        let Ok(base) = self.handle(dir, session, true) else { return ("a file".into(), String::new()) };
        let volume = self.volume_of(&base);
        let opened = if procedure == 2 { self.identify(dir, &base, &attrs).ok() } else { None };
        let mut path = self.names_to(opened.as_ref().unwrap_or(&base));
        let name = if opened.is_none() { given(&attrs) } else { None };
        // A serialized file has its name inside.
        let within = if matches!(procedure, 4 | 12 | 16) && name.is_none() { "a file in " } else { "" };
        path.extend(name);
        let path = if path.is_empty() { "the drawers".into() } else { format!("\"{}\"", shown(&path.join("/"))) };
        (format!("{within}{path}"), volume)
    }

    fn volume_of(&self, n: &Node) -> String {
        let tree = self.tree();
        match n {
            Node::Root(v) => tree.volumes.get(usize::from(*v)).cloned(),
            Node::In { share, .. } => tree.shares.get(*share).map(|s| s.server.clone()),
        }
        .unwrap_or_default()
    }

    /// The names from the drawer down to a file.
    fn names_to(&self, n: &Node) -> Vec<String> {
        self.path_parts(n).iter().map(|(name, _)| text(name)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_request_tried_again_and_again_is_one_line_and_the_rest_are_counted() {
        let r = Refused::default();
        let lines = Arc::new(Mutex::new(Vec::new()));
        let to = lines.clone();
        r.log.set(Arc::new(move |l: &str| to.lock().unwrap().push(l.to_string())));
        let start = Instant::now();
        for _ in 0..1000 {
            r.tell("the same".into(), start);
        }
        assert_eq!(*lines.lock().unwrap(), ["the same"]);
        for n in 0..1000 {
            r.tell(format!("another {n}"), start);
        }
        assert_eq!(lines.lock().unwrap().len(), LINES);
        lines.lock().unwrap().clear();
        r.tell("the same".into(), start + AGAIN);
        assert_eq!(*lines.lock().unwrap(), ["1980 more refused requests, repeated or too many to list, came after those above.", "the same"]);
    }

    #[test]
    fn a_name_from_the_network_cannot_break_the_log_line_or_fill_it() {
        assert_eq!(shown("a\nb\u{1b}"), "a?b?");
        assert_eq!(shown(&"x".repeat(5000)).len(), NAME_SHOWN + 3);
    }
}
