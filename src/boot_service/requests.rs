//! The boot requests the server has heard, newest last: who asked for
//! which boot file number and what became of it.  Kept in memory while
//! the server runs, the last `KEPT` of them.
//!
//! A machine asks again and again, often by broadcast, until it is
//! answered; those repeats are counted on one entry.

use crate::services::LogLine;
use std::collections::VecDeque;
use std::sync::Mutex;

/// The most requests kept.
pub const KEPT: usize = 2000;
/// The same request within this many seconds of the last is a repeat.
const REPEAT: i64 = 10;

/// The machine that asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    /// An XNS station, by its processor number.
    Xns([u8; 6]),
    Pup { net: u8, host: u8 },
}

impl std::fmt::Display for Asker {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Asker::Xns(host) => f.write_str(&crate::exec::format::processor(*host)),
            Asker::Pup { net, host } => write!(f, "{net:o}#{host:o}#"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The file went out whole.
    Sent,
    /// No mapping has the number.
    NoMapping,
    /// The mapping's file is not on the File Service.
    FileMissing,
    /// The mapping's file holds nothing: a copy of it went wrong.
    FileEmpty,
    /// The Boot Service (or, for a Pup request, the Pup Service) is not started.
    ServiceOff,
    /// The machine stopped answering before it had the whole file.
    Failed,
}

impl Outcome {
    pub fn code(self) -> &'static str {
        match self {
            Outcome::Sent => "sent",
            Outcome::NoMapping => "noMapping",
            Outcome::FileMissing => "fileMissing",
            Outcome::FileEmpty => "fileEmpty",
            Outcome::ServiceOff => "serviceOff",
            Outcome::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// Unix seconds of the first and of the last time it was made.
    pub first: i64,
    pub last: i64,
    pub count: u64,
    pub from: Asker,
    /// The number asked for: XNS (48 bits) or Pup (16).
    pub xns: bool,
    pub number: u64,
    /// The file its mapping names.
    pub file: Option<String>,
    pub outcome: Outcome,
}

#[derive(Debug, Default)]
pub struct Requests(Mutex<VecDeque<Request>>);

impl Requests {
    /// Record what became of a request just answered or refused.
    /// Whether it is a new one, not a repeat.
    pub fn note(&self, from: Asker, xns: bool, number: u64, file: Option<&str>, outcome: Outcome) -> bool {
        self.note_at(crate::store::now_unix(), from, xns, number, file, outcome)
    }

    /// Record what became of a request: the line for the server log, once
    /// for all its repeats.
    pub(crate) fn settle(&self, from: Asker, xns: bool, number: u64, file: Option<&str>, outcome: Outcome) -> Option<LogLine> {
        if !self.note(from, xns, number, file, outcome) {
            return None;
        }
        let shown = file.unwrap_or("its file");
        let asked = format!("{from} asked for boot file {number:o}");
        Some(match outcome {
            Outcome::Sent => LogLine::Event(format!("{shown} sent to {from}.")),
            Outcome::NoMapping => LogLine::Event(format!("{asked}: no mapping.")),
            Outcome::ServiceOff if xns => LogLine::Event(format!("{asked}: the Boot Service is not started.")),
            Outcome::ServiceOff => LogLine::Event(format!("{asked}: the Boot and Pup Services are not both started.")),
            Outcome::FileMissing => LogLine::Failure(format!("{asked}: {shown} is not on the File Service.")),
            Outcome::FileEmpty => LogLine::Failure(format!("{asked}: {shown} is empty.")),
            Outcome::Failed => LogLine::Failure(format!("{from} stopped answering while {shown} was sent.")),
        })
    }

    fn note_at(&self, now: i64, from: Asker, xns: bool, number: u64, file: Option<&str>, outcome: Outcome) -> bool {
        let mut v = self.0.lock().unwrap_or_else(|p| p.into_inner());
        // Another machine's requests may lie between a repeat and the last.
        let same = v.iter_mut().rev().take_while(|r| now - r.last <= REPEAT).find(|r| (r.from, r.xns, r.number, r.outcome) == (from, xns, number, outcome));
        if let Some(r) = same {
            r.last = now;
            r.count += 1;
            v.make_contiguous().sort_by_key(|r| r.last);
            return false;
        }
        if v.len() >= KEPT {
            v.pop_front();
        }
        v.push_back(Request { first: now, last: now, count: 1, from, xns, number, file: file.map(str::to_string), outcome });
        true
    }

    /// The requests kept, newest first.
    pub fn newest(&self) -> Vec<Request> {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).iter().rev().cloned().collect()
    }
}

#[cfg(test)]
mod tests;
