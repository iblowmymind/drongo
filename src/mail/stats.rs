//! What the Mail Service counts since it was booted: how long posted mail
//! waited to be delivered, read and deleted (Show Delays), how long posted
//! messages were (Show Message Lengths), and the queues (Show History).
//! Its operations (Show Usage) are counted in `policy`.  Counts are kept in
//! memory, as the real service keeps them, and start again at each boot.

use std::sync::Mutex;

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

/// Show Message Lengths' rows: up to 1, 2, 4, ... pages, then all longer.
pub const LENGTHS: [&str; 10] = [
    "0-1 pages: ",
    "1-2 pages: ",
    "2-4 pages: ",
    "4-8 pages: ",
    "8-16 pages: ",
    "16-32 pages: ",
    "32-64 pages: ",
    "64-128 pages: ",
    "128-256 pages: ",
    "Longer: ",
];

/// The lengths SDS 14's statistics keep apart; Show Message Lengths puts
/// the last seven together.
pub const LENGTH_ROWS: usize = 16;

/// `n` of `total` in percent, rounded (`MSStatsImpl.LongPercent`).
pub fn percent(n: u64, total: u64) -> u64 {
    (n * 100 + total / 2).checked_div(total).unwrap_or(0)
}

/// The current, smallest and largest value of a queue, or of the pages the
/// database takes, since boot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Level {
    pub current: u64,
    pub min: u64,
    pub max: u64,
}

impl Level {
    fn set(&mut self, n: u64) {
        self.current = n;
        self.min = self.min.min(n);
        self.max = self.max.max(n);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// By fate, then row.
    pub delays: [[u64; DELAYS.len()]; FATES.len()],
    /// Messages of up to 1, 2, 4, ... pages; the last row takes the rest.
    pub lengths: [u64; LENGTH_ROWS],
    pub received: u64,
    pub local_deliveries: u64,
    /// Recipients sent on to another Mail Service or a gateway, and those
    /// that can't have their mail.
    pub remote: u64,
    pub bad: u64,
    pub input: Level,
    pub forward: Level,
    pub pending: Level,
    pub gateway: Level,
    /// None until it is first measured.
    pub database: Option<Level>,
}

#[derive(Default)]
pub struct Stats(Mutex<Counts>);

impl Counts {
    /// Show Delays' figures: of the messages delivered, read and deleted,
    /// the percent that waited as long as each row says.
    pub fn delay_percents(&self) -> [[u64; FATES.len()]; DELAYS.len()] {
        let totals = self.delays.map(|f| f.iter().sum::<u64>());
        std::array::from_fn(|row| std::array::from_fn(|f| percent(self.delays[f][row], totals[f])))
    }

    /// Show Message Lengths' figures: the percent of messages in each row.
    pub fn length_percents(&self) -> [u64; LENGTHS.len()] {
        let total = self.lengths.iter().sum();
        let (short, long) = self.lengths.split_at(LENGTHS.len() - 1);
        std::array::from_fn(|row| percent(short.get(row).copied().unwrap_or_else(|| long.iter().sum()), total))
    }
}

impl Stats {
    /// A message was put in a mailbox here.
    pub fn delivered(&self) {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).local_deliveries += 1;
    }

    /// A message was sent on for `remote` recipients, and `bad` can't have
    /// it.
    pub fn routed(&self, remote: u64, bad: u64) {
        let mut c = self.0.lock().unwrap_or_else(|p| p.into_inner());
        c.remote += remote;
        c.bad += bad;
    }

    /// A message `bytes` long was received.
    pub fn received(&self, bytes: u64) {
        let mut c = self.0.lock().unwrap_or_else(|p| p.into_inner());
        c.received += 1;
        // Whole pages: SDS 14's MSStatsImpl drops the part page.
        let pages = bytes / 512;
        let row = (0..LENGTH_ROWS - 1).find(|r| pages <= 1 << r).unwrap_or(LENGTH_ROWS - 1);
        c.lengths[row] += 1;
    }

    /// A message posted `waited` seconds ago was delivered, read or deleted.
    pub fn waited(&self, fate: Fate, waited: i64) {
        let mut c = self.0.lock().unwrap_or_else(|p| p.into_inner());
        let f = FATES.iter().position(|x| *x == fate).unwrap_or(0);
        let row = DELAYS.iter().position(|(limit, _)| waited.max(0) <= *limit).unwrap_or(DELAYS.len() - 1);
        c.delays[f][row] += 1;
    }

    pub fn queues(&self, input: u64, forward: u64, pending: u64, gateway: u64) {
        let mut c = self.0.lock().unwrap_or_else(|p| p.into_inner());
        c.input.set(input);
        c.forward.set(forward);
        c.pending.set(pending);
        c.gateway.set(gateway);
    }

    /// The database was measured to take `pages`.
    pub fn database(&self, pages: u64) {
        let mut c = self.0.lock().unwrap_or_else(|p| p.into_inner());
        c.database.get_or_insert(Level { current: pages, min: pages, max: pages }).set(pages);
    }

    pub fn snapshot(&self) -> Counts {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_take_their_upper_bound_and_are_given_in_percent() {
        let s = Stats::default();
        s.waited(Fate::Read, 120);
        s.waited(Fate::Read, 121);
        s.waited(Fate::Read, 121);
        let d = s.snapshot().delay_percents();
        assert_eq!((d[0], d[1]), ([0, 33, 0], [0, 67, 0]), "two minutes is still the first row");
        s.received(1023);
        s.received(1024);
        s.received(2048);
        s.received(300 * 512);
        let l = s.snapshot().length_percents();
        assert_eq!((l[0], l[1], l[2], l[9]), (25, 25, 25, 25), "part pages are dropped");
    }
}
