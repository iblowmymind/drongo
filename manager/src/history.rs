//! The numbers each poll saw, kept for the trend graphs: one sample per
//! poll, the last `KEPT` of them.

use std::collections::{BTreeMap, VecDeque};

/// About an hour of polls at the default interval.
pub const KEPT: usize = 720;

#[derive(Clone, Debug, Default)]
pub struct History {
    samples: VecDeque<(i64, BTreeMap<String, f64>)>,
}

impl History {
    pub fn push(&mut self, time: i64, gauges: &BTreeMap<String, f64>) {
        self.samples.push_back((time, gauges.clone()));
        while self.samples.len() > KEPT {
            self.samples.pop_front();
        }
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// The names of every series seen.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.samples.iter().flat_map(|(_, g)| g.keys().cloned()).collect();
        names.sort();
        names.dedup();
        names
    }

    /// A series as (time, value), oldest first, since `since` (Unix s).
    pub fn series(&self, name: &str, since: i64) -> Vec<(i64, f64)> {
        self.samples.iter().filter(|(t, _)| *t >= since).filter_map(|(t, g)| g.get(name).map(|v| (*t, *v))).collect()
    }

    /// A counter's rise per second between polls, oldest first.  A
    /// counter that fell (the server restarted) counts from zero.
    pub fn rate(&self, name: &str, since: i64) -> Vec<(i64, f64)> {
        let s = self.series(name, since);
        s.windows(2)
            .filter_map(|w| match w {
                [(t0, v0), (t1, v1)] if t1 > t0 => {
                    let rise = if v1 >= v0 { v1 - v0 } else { *v1 };
                    Some((*t1, rise / (t1 - t0) as f64))
                }
                _ => None,
            })
            .collect()
    }

    /// The latest value of a series.
    pub fn latest(&self, name: &str) -> Option<f64> {
        self.samples.iter().rev().find_map(|(_, g)| g.get(name).copied())
    }
}

/// Several servers' series added up: at each time any of them has, the
/// latest value of each.
pub fn total(series: &[Vec<(i64, f64)>]) -> Vec<(i64, f64)> {
    let mut times: Vec<i64> = series.iter().flatten().map(|(t, _)| *t).collect();
    times.sort_unstable();
    times.dedup();
    let latest = |s: &[(i64, f64)], t: i64| s.get(..s.partition_point(|(x, _)| *x <= t)).and_then(<[_]>::last).map_or(0., |(_, v)| *v);
    times.into_iter().map(|t| (t, series.iter().map(|s| latest(s, t)).sum())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(k: &str, v: f64) -> BTreeMap<String, f64> {
        BTreeMap::from([(k.to_string(), v)])
    }

    #[test]
    fn keeps_only_the_newest_samples() {
        let mut h = History::default();
        for t in 0..(KEPT as i64 + 10) {
            h.push(t, &one("x", t as f64));
        }
        assert_eq!(h.len(), KEPT);
        assert_eq!(h.series("x", 0).first(), Some(&(10, 10.)));
    }

    #[test]
    fn a_total_adds_the_latest_value_of_each_series() {
        let series = [vec![(1, 10.), (3, 20.)], vec![(2, 5.)], Vec::new()];
        assert_eq!(total(&series), [(1, 10.), (2, 15.), (3, 25.)]);
    }

    #[test]
    fn a_rate_is_the_rise_per_second_and_survives_a_restart() {
        let mut h = History::default();
        h.push(0, &one("c", 100.));
        h.push(5, &one("c", 150.));
        h.push(10, &one("c", 20.));
        assert_eq!(h.rate("c", 0), vec![(5, 10.), (10, 4.)]);
    }
}
