//! Alarms: conditions on a server's latest poll that want an operator's
//! eye, raised and cleared as polls come in.  Each has a key that stays
//! the same while the condition lasts, so it can be acknowledged.

use crate::fleet::{Link, Snapshot};
use crate::model::{CircuitState, RunState, VolumeState};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Warning,
    Minor,
    Major,
    Critical,
}

impl Severity {
    pub fn text(self) -> &'static str {
        match self {
            Severity::Warning => "Warning",
            Severity::Minor => "Minor",
            Severity::Major => "Major",
            Severity::Critical => "Critical",
        }
    }
}

/// A condition seen in one poll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Condition {
    /// Stable while the condition lasts ("print.printing:Raven").
    pub key: String,
    pub severity: Severity,
    /// What it is about: a service, printer, drawer, circuit.
    pub source: String,
    pub text: String,
}

/// The thresholds alarms are raised at.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rules {
    /// A drawer this full (0 to 1) raises a warning.
    pub drawer_full: f32,
    /// A print queue this long raises a warning.
    pub queue_long: u64,
    /// Unread mail in one mailbox past this raises a warning; 0 is never.
    pub mail_unread: u64,
}

impl Default for Rules {
    fn default() -> Rules {
        Rules { drawer_full: 0.9, queue_long: 20, mail_unread: 0 }
    }
}

/// What is wrong with a server, by its link and its latest poll.
pub fn conditions(link: &Link, snap: Option<&Snapshot>, rules: &Rules) -> Vec<Condition> {
    let mut out = Vec::new();
    let mut add = |key: String, severity, source: &str, text: String| out.push(Condition { key, severity, source: source.to_string(), text });
    match link {
        Link::Online | Link::Connecting => {}
        Link::NotSetUp => add("link".into(), Severity::Warning, "Server", "The server has not been set up: run its genesis.".into()),
        Link::Unauthorized => add("link".into(), Severity::Critical, "Server", "The server refuses the management token.".into()),
        Link::Unreachable(why) => add("link".into(), Severity::Critical, "Server", format!("The server cannot be reached ({why}).")),
    }
    let Some(s) = snap else { return out };
    if let Some(v) = s.version.as_ref().filter(|v| v.api != crate::model::API_VERSION) {
        add("api".into(), Severity::Warning, "Server", format!("The server speaks management API {} (Drongo {}); this manager was written for API {}. Some pages may not work.", v.api, v.drongo, crate::model::API_VERSION));
    }
    for svc in &s.services {
        if svc.active && svc.state != RunState::Started {
            add(format!("service:{}", svc.acronym), Severity::Major, &svc.name, format!("{} is {} but on the active list.", svc.name, svc.state.text().to_lowercase()));
        }
    }
    for p in s.printers.iter().flatten() {
        if let crate::model::Switch::Stopped { by, reason } = &p.printing {
            let why = if reason.is_empty() { String::new() } else { format!(": {reason}") };
            add(format!("print.printing:{}", p.name), Severity::Major, &p.name, format!("Printing stopped by {by}{why}."));
        }
        if !p.queuing.started() {
            add(format!("print.queuing:{}", p.name), Severity::Minor, &p.name, "Queuing is stopped; new documents are refused.".into());
        }
        if rules.queue_long > 0 && p.pending >= rules.queue_long {
            add(format!("print.queue:{}", p.name), Severity::Warning, &p.name, format!("{} documents are waiting.", p.pending));
        }
    }
    for v in s.volumes.iter().flatten() {
        if v.state != VolumeState::Online {
            add(format!("fs.volume:{}", v.name), Severity::Minor, &v.name, format!("The volume is {}; clients cannot reach its drawers.", v.state.text()));
        }
        for d in &v.drawers {
            if let Some(f) = d.fill() {
                if f >= rules.drawer_full {
                    add(format!("fs.drawer:{}:{}", v.name, d.name), Severity::Warning, &d.name, format!("The drawer is {:.0}% full ({} of {} pages).", f * 100., d.pages, d.page_limit));
                }
            }
        }
    }
    for c in s.circuits.iter().flatten() {
        if c.autostart && !matches!(c.status, CircuitState::Up { .. }) {
            add(format!("irs.circuit:{}", c.id), Severity::Major, &c.description, format!("The circuit is not up: {}.", c.status.text().to_lowercase()));
        }
    }
    if rules.mail_unread > 0 {
        for m in s.mailboxes.iter().flatten() {
            if m.new >= rules.mail_unread {
                add(format!("mail.unread:{}", m.name), Severity::Warning, &m.name, format!("{} messages are unread.", m.new));
            }
        }
    }
    out
}

/// An alarm as the manager tracks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alarm {
    pub server: String,
    pub condition: Condition,
    /// Unix seconds when first seen.
    pub since: i64,
    pub acknowledged: bool,
}

/// Every server's alarms, raised when a condition appears and cleared
/// when it goes; cleared ones are kept as history.
#[derive(Clone, Debug, Default)]
pub struct Book {
    open: BTreeMap<(String, String), Alarm>,
    /// Cleared alarms, newest last, with when they cleared.
    pub cleared: Vec<(Alarm, i64)>,
}

const CLEARED_KEPT: usize = 500;

impl Book {
    /// Take a server's current conditions.
    pub fn update(&mut self, server: &str, now: i64, conditions: Vec<Condition>) {
        let keys: Vec<String> = conditions.iter().map(|c| c.key.clone()).collect();
        let gone: Vec<(String, String)> = self.open.keys().filter(|(s, k)| s == server && !keys.contains(k)).cloned().collect();
        for k in gone {
            if let Some(a) = self.open.remove(&k) {
                self.cleared.push((a, now));
            }
        }
        let over = self.cleared.len().saturating_sub(CLEARED_KEPT);
        self.cleared.drain(..over);
        for c in conditions {
            let k = (server.to_string(), c.key.clone());
            match self.open.get_mut(&k) {
                Some(a) => a.condition = c,
                None => {
                    self.open.insert(k, Alarm { server: server.to_string(), condition: c, since: now, acknowledged: false });
                }
            }
        }
    }

    /// Forget a server that was removed.
    pub fn forget(&mut self, server: &str) {
        self.open.retain(|(s, _), _| s != server);
    }

    /// Open alarms, worst and newest first.
    pub fn open(&self) -> Vec<&Alarm> {
        let mut v: Vec<&Alarm> = self.open.values().collect();
        v.sort_by(|a, b| b.condition.severity.cmp(&a.condition.severity).then(b.since.cmp(&a.since)));
        v
    }

    pub fn acknowledge(&mut self, server: &str, key: &str) {
        if let Some(a) = self.open.get_mut(&(server.to_string(), key.to_string())) {
            a.acknowledged = true;
        }
    }

    /// Unacknowledged open alarms at each severity.
    pub fn counts(&self) -> BTreeMap<Severity, usize> {
        let mut m = BTreeMap::new();
        for a in self.open.values().filter(|a| !a.acknowledged) {
            *m.entry(a.condition.severity).or_insert(0) += 1;
        }
        m
    }

    /// The worst unacknowledged severity on a server.
    pub fn worst(&self, server: &str) -> Option<Severity> {
        self.open.values().filter(|a| a.server == server && !a.acknowledged).map(|a| a.condition.severity).max()
    }
}

#[cfg(test)]
mod tests;
