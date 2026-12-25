//! What the server log says of the calls that change something: who did
//! what to which thing, in the past tense, as Services wrote its log
//! ("<user>  Changed Password for User <name>", SDS 14 `TextIOImpl`).
//!
//! Rule: a method that changes something is made with `did`, which gives
//! its verb and what it acts on; one that only looks is made with `m` and
//! is never logged, however often it is called.

use super::{named_service, Fault, Method, REFUSED};
use crate::server::Server;
use serde_json::Value;

/// A verb, as "could not add" and "added" have it.
#[derive(Clone, Copy, Debug)]
pub struct Verb {
    pub base: &'static str,
    pub past: &'static str,
}

const fn verb(base: &'static str, past: &'static str) -> Verb {
    Verb { base, past }
}

pub const ADD: Verb = verb("add", "added");
pub const BACK_UP: Verb = verb("back up", "backed up");
pub const CANCEL: Verb = verb("cancel", "canceled");
pub const CHANGE: Verb = verb("change", "changed");
pub const CHECK: Verb = verb("check", "checked");
pub const CLOSE: Verb = verb("close", "closed");
pub const COPY: Verb = verb("copy", "copied");
pub const CREATE: Verb = verb("create", "created");
pub const DELETE: Verb = verb("delete", "deleted");
pub const DISABLE: Verb = verb("disable", "disabled");
pub const ENABLE: Verb = verb("enable", "enabled");
pub const INSTALL: Verb = verb("install", "installed");
pub const LINK: Verb = verb("link", "linked");
pub const LOG_OFF: Verb = verb("log off", "logged off");
pub const MAP: Verb = verb("map", "mapped");
pub const MOVE: Verb = verb("move", "moved");
pub const PRINT: Verb = verb("print", "printed");
pub const REGISTER: Verb = verb("register", "registered");
pub const RELEASE: Verb = verb("release", "released");
pub const REMOVE: Verb = verb("remove", "removed");
pub const RENAME: Verb = verb("rename", "renamed");
pub const RESET: Verb = verb("reset", "reset");
pub const RUN: Verb = verb("run", "ran");
pub const SCHEDULE: Verb = verb("schedule", "scheduled");
pub const SET: Verb = verb("set", "set");
pub const START: Verb = verb("start", "started");
pub const STOP: Verb = verb("stop", "stopped");
pub const STORE: Verb = verb("store", "stored");
pub const TEST: Verb = verb("test", "tested");
pub const TURN: Verb = verb("turn", "turned");
pub const UNLINK: Verb = verb("unlink", "unlinked");
pub const UNREGISTER: Verb = verb("unregister", "unregistered");

/// What the server log says of a method's calls.
#[derive(Clone, Copy, Debug)]
pub enum Told {
    /// It changes nothing.
    Nothing,
    /// What carries it out logs it itself.
    ByService,
    /// The caller did this to that.  `{key}` stands for a parameter, or for
    /// what the answer has under that name (`{port.name}` for one within
    /// another); a part in `[]` is left out when what it names is not given.
    Did(Verb, &'static str),
}

/// The most characters of one value in a line.
const SHOWN: usize = 100;

/// Log a call that `caller` made.  One refused for how it was asked
/// changed nothing and is told to the asker alone.
pub(super) fn tell(server: &Server, m: &Method, caller: &str, params: &Value, answer: &Result<Value, Fault>) {
    const SOURCE: &str = "Management";
    let Told::Did(verb, what) = m.told else { return };
    match answer {
        Ok(a) if !in_parts(m, a) => server.log(SOURCE, &format!("{caller} {} {}.", verb.past, fill(what, params, a))),
        Err(f) if f.code == REFUSED => server.log_failure(SOURCE, &format!("{caller} could not {} {}: {}", verb.base, fill(what, params, &Value::Null), f.message)),
        Ok(_) | Err(_) => {}
    }
}

/// Whether more of what the call brings is still to come.
fn in_parts(m: &Method, answer: &Value) -> bool {
    match m.name {
        "fs.file.put" => answer.get("incomplete").is_some(),
        "webClient.font.add" => answer.is_null(),
        _ => false,
    }
}

/// `what` with its values filled in.
pub(super) fn fill(what: &str, params: &Value, answer: &Value) -> String {
    let mut out = String::new();
    let mut rest = what;
    while let Some((before, part)) = rest.split_once('[') {
        let (part, after) = part.split_once(']').unwrap_or((part, ""));
        out.push_str(&values(before, params, answer).unwrap_or_else(|part| part));
        out.push_str(&values(part, params, answer).unwrap_or_default());
        rest = after;
    }
    out + &values(rest, params, answer).unwrap_or_else(|part| part)
}

/// `text` with its values; Err, with "?" for each that is not given, when
/// one is not.
fn values(text: &str, params: &Value, answer: &Value) -> Result<String, String> {
    let (mut out, mut missing) = (String::new(), false);
    let mut rest = text;
    while let Some((before, key)) = rest.split_once('{') {
        let (key, after) = key.split_once('}').unwrap_or((key, ""));
        out.push_str(before);
        let v = shown(key, params).or_else(|| shown(key, answer));
        missing |= v.is_none();
        out.push_str(v.as_deref().unwrap_or("?"));
        rest = after;
    }
    out.push_str(rest);
    if missing { Err(out) } else { Ok(out) }
}

/// The value of `key` in `of`, as a line shows it.
fn shown(key: &str, of: &Value) -> Option<String> {
    let v = key.split('.').try_fold(of, |v, k| v.get(k))?;
    let text = match (key, v) {
        ("service", Value::String(s)) => named_service(s).map_or(s.clone(), |s| s.name().into()),
        // A boot file number.
        ("number", Value::Number(n)) => n.as_u64().map_or_else(|| n.to_string(), |n| format!("{n:o}")),
        (_, Value::String(s)) => s.clone(),
        (_, Value::Number(n)) => n.to_string(),
        (_, Value::Bool(on)) => (if *on { "on" } else { "off" }).into(),
        (_, Value::Array(all)) => all.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "),
        (_, Value::Null | Value::Object(_)) => return None,
    };
    match text.char_indices().nth(SHOWN) {
        _ if text.trim().is_empty() => None,
        Some((end, _)) => Some(format!("{}...", &text[..end])),
        None => Some(text),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Scope, METHODS};
    use super::*;
    use serde_json::json;

    /// Methods an operator or administrator calls that change nothing, or
    /// that say so elsewhere: an Executive logs who leaves it, and its
    /// commands log themselves.
    const LOOKS: [&str; 5] = ["mail.internet", "sessions.list", "executive.send", "executive.read", "executive.close"];

    #[test]
    fn every_method_that_changes_something_is_told_in_the_log_and_none_that_looks() {
        for m in METHODS {
            let looks = m.scope == Scope::Read || LOOKS.contains(&m.name);
            assert_eq!(matches!(m.told, Told::Nothing), looks, "{}: make it with did() if it changes something, with m() if not", m.name);
        }
    }

    #[test]
    fn a_line_names_only_what_the_method_takes_or_gives_and_never_a_password() {
        for m in METHODS {
            let Told::Did(_, what) = m.told else { continue };
            for key in what.split('{').skip(1).filter_map(|k| k.split('}').next()) {
                assert!(m.summary.contains(key.split('.').next().unwrap()), "{}: {key}", m.name);
                assert!(!["password", "data", "input", "text"].contains(&key), "{}: {key}", m.name);
            }
        }
    }

    #[test]
    fn a_part_whose_value_is_not_given_is_left_out() {
        let what = "drawer {drawer} on {volume}[ to {newName}][ ({port.name})]";
        assert_eq!(fill(what, &json!({"drawer": "Plans", "volume": "Slate"}), &Value::Null), "drawer Plans on Slate");
        assert_eq!(fill(what, &json!({"drawer": "Plans", "newName": "Maps", "port": {"name": "A"}}), &json!({"volume": "Slate"})), "drawer Plans on Slate to Maps (A)");
        assert_eq!(fill("{service} at {number}", &json!({"service": "ms", "number": 0o40}), &Value::Null), "Mail Service at 40");
        assert_eq!(fill("{name}", &json!({"name": "x".repeat(5000)}), &Value::Null).len(), SHOWN + 3);
    }
}
