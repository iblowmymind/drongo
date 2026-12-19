//! What the Mail Service counts since it was booted: the mailing protocol
//! operations (Show Usage), how long posted mail waited to be delivered,
//! read and deleted (Show Delays), how long posted messages were (Show
//! Message Lengths), and the queues (Show History).  Counts are kept in
//! memory, as the real service keeps them, and start again at each boot.

use std::sync::Mutex;

/// A mailing protocol operation, as Show Usage names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Post,
    Deliver,
    Retrieve,
    Logon,
    InbasketPoll,
    SlotPoll,
    InterserverForward,
}

pub const OPS: [Op; 7] = [Op::Post, Op::Deliver, Op::Retrieve, Op::Logon, Op::InbasketPoll, Op::SlotPoll, Op::InterserverForward];

impl Op {
    pub fn text(self) -> &'static str {
        match self {
            Op::Post => "Post",
            Op::Deliver => "Deliver",
            Op::Retrieve => "Retrieve",
            Op::Logon => "Logon",
            Op::InbasketPoll => "Inbasket Poll",
            Op::SlotPoll => "Slot Poll",
            Op::InterserverForward => "Interserver Forward",
        }
    }
}

/// What happened to a message, as Show Delays' columns name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Delivered,
    Read,
    Deleted,
}

pub const FATES: [Fate; 3] = [Fate::Delivered, Fate::Read, Fate::Deleted];

impl Fate {
    pub fn text(self) -> &'static str {
        match self {
            Fate::Delivered => "DELIVERED",
            Fate::Read => "READ",
            Fate::Deleted => "DELETED",
        }
    }
}

/// Show Delays' rows: the upper bound in seconds and the caption.
pub const DELAYS: [(i64, &str); 9] = [
    (120, "0-2 min: "),
    (600, "2-10 min: "),
    (3600, "10-60 min: "),
    (3 * 3600, "1-3 hrs: "),
    (8 * 3600, "3-8 hrs: "),
    (24 * 3600, "8-24 hrs: "),
    (3 * 86_400, "1-3 days: "),
    (7 * 86_400, "3-7 days: "),
    (i64::MAX, "Longer: "),
];

/// Show Message Lengths' rows: the upper bound in pages and the caption.
pub const LENGTHS: [(u64, &str); 10] = [
    (1, "0-1 pages: "),
    (2, "1-2 pages: "),
    (4, "2-4 pages: "),
    (8, "4-8 pages: "),
    (16, "8-16 pages: "),
    (32, "16-32 pages: "),
    (64, "32-64 pages: "),
    (128, "64-128 pages: "),
    (256, "128-256 pages: "),
    (u64::MAX, "Longer: "),
];

/// The current, smallest and largest value of a queue since boot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Queue {
    pub current: u64,
    pub min: u64,
    pub max: u64,
}

impl Queue {
    fn set(&mut self, n: u64) {
        self.current = n;
        self.min = self.min.min(n);
        self.max = self.max.max(n);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub ops: [u64; OPS.len()],
    /// [fate][row].
    pub delays: [[u64; DELAYS.len()]; FATES.len()],
    pub lengths: [u64; LENGTHS.len()],
    pub received: u64,
    pub local_deliveries: u64,
    pub input: Queue,
    pub forward: Queue,
    pub pending: Queue,
}

/// An open mailing session, as Show Activity lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Active {
    pub kind: &'static str,
    pub mailbox: String,
    pub since: i64,
}

#[derive(Default)]
pub struct Stats(Mutex<Counts>, Mutex<std::collections::BTreeMap<u32, Active>>);

impl Stats {
    pub fn count(&self, op: Op) {
        let mut c = self.0.lock().unwrap_or_else(|p| p.into_inner());
        let i = OPS.iter().position(|o| *o == op).unwrap_or(0);
        c.ops[i] += 1;
    }

    /// A message `bytes` long was received for `deliveries` local mailboxes.
    pub fn received(&self, bytes: usize, deliveries: usize) {
        let mut c = self.0.lock().unwrap_or_else(|p| p.into_inner());
        c.received += 1;
        c.local_deliveries += deliveries as u64;
        let pages = (bytes as u64).div_ceil(512);
        let row = LENGTHS.iter().position(|(limit, _)| pages <= *limit).unwrap_or(LENGTHS.len() - 1);
        c.lengths[row] += 1;
    }

    /// A message posted `waited` seconds ago was delivered, read or deleted.
    pub fn waited(&self, fate: Fate, waited: i64) {
        let mut c = self.0.lock().unwrap_or_else(|p| p.into_inner());
        let f = FATES.iter().position(|x| *x == fate).unwrap_or(0);
        let row = DELAYS.iter().position(|(limit, _)| waited.max(0) < *limit).unwrap_or(DELAYS.len() - 1);
        c.delays[f][row] += 1;
    }

    pub fn queues(&self, input: u64, forward: u64, pending: u64) {
        let mut c = self.0.lock().unwrap_or_else(|p| p.into_inner());
        c.input.set(input);
        c.forward.set(forward);
        c.pending.set(pending);
    }

    pub fn opened(&self, token: u32, kind: &'static str, mailbox: &str) {
        let mut a = self.1.lock().unwrap_or_else(|p| p.into_inner());
        a.insert(token, Active { kind, mailbox: mailbox.to_string(), since: crate::store::now_unix() });
    }

    pub fn closed(&self, token: u32) {
        self.1.lock().unwrap_or_else(|p| p.into_inner()).remove(&token);
    }

    pub fn active(&self) -> Vec<Active> {
        self.1.lock().unwrap_or_else(|p| p.into_inner()).values().cloned().collect()
    }

    pub fn snapshot(&self) -> Counts {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
}
