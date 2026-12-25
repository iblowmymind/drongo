//! Alarms: conditions on a server's latest poll that want an operator's
//! eye, raised and cleared as polls come in.  Each has a key that stays
//! the same while the condition lasts, so it can be acknowledged.

use crate::fleet::{Link, Snapshot};
use crate::model::{BootResult, CircuitState, RunState, VolumeState};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Warning,
    Minor,
    Major,
    Critical,
}

impl Severity {
    pub fn text(self) -> String {
        match self {
            Severity::Warning => t!("alarms-severity-warning"),
            Severity::Minor => t!("alarms-severity-minor"),
            Severity::Major => t!("alarms-severity-major"),
            Severity::Critical => t!("alarms-severity-critical"),
        }
    }
}

/// The key of a damaged database's alarm, before its path.
const DAMAGED: &str = "databases.damaged:";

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

impl Condition {
    /// The damaged database it is about, if it has a good copy that is not
    /// to be put back already.
    pub fn restorable<'a>(&self, s: &'a Snapshot) -> Option<&'a crate::model::DamagedDatabase> {
        let path = self.key.strip_prefix(DAMAGED)?;
        s.databases.as_ref()?.damaged.iter().find(|d| d.path == path && d.copy.is_some() && !d.waits)
    }

    /// The acronym of the service it is about.
    pub fn service(&self) -> Option<&str> {
        if let Some(acronym) = self.key.strip_prefix("service:") {
            return Some(acronym);
        }
        match self.key.split('.').next().unwrap_or_default() {
            "print" => Some("PS"),
            "fs" => Some("FS"),
            "irs" => Some("IRS"),
            "mail" => Some("MS"),
            "boot" => Some("BS"),
            _ => None,
        }
    }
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
    let server = t!("alarms-source-server");
    match link {
        // Its own page asks for the log on.
        Link::Online | Link::Connecting | Link::LoggedOff(_) => {}
        Link::NotSetUp => add("link".into(), Severity::Warning, &server, t!("alarms-condition-not-set-up")),
        Link::Unreachable(why) => add("link".into(), Severity::Major, &server, t!("alarms-condition-unreachable", why = why)),
    }
    let Some(s) = snap else { return out };
    if let Some(v) = s.version.as_ref().filter(|v| v.api != crate::model::API_VERSION) {
        add("api".into(), Severity::Warning, &server, t!("alarms-condition-unknown-version", version = v.drongo));
    }
    for svc in &s.services {
        if svc.active && svc.state != RunState::Started {
            add(format!("service:{}", svc.acronym), Severity::Major, &svc.name, match svc.state {
                RunState::Stopped => t!("alarms-condition-service-stopped"),
                RunState::NotRun | RunState::Started => t!("alarms-condition-service-not-run"),
            });
        }
    }
    for p in s.printers.iter().flatten() {
        if let crate::model::Switch::Stopped { by, reason } = &p.printing {
            let text = if reason.is_empty() { t!("alarms-condition-printing-stopped", by = by) } else { t!("alarms-condition-printing-stopped-because", by = by, reason = reason) };
            add(format!("print.printing:{}", p.name), Severity::Major, &p.name, text);
        }
        if !p.queuing.started() {
            add(format!("print.queuing:{}", p.name), Severity::Minor, &p.name, t!("alarms-condition-queuing-stopped"));
        }
        if rules.queue_long > 0 && p.pending >= rules.queue_long {
            add(format!("print.queue:{}", p.name), Severity::Warning, &p.name, t!("alarms-condition-queue-long", count = p.pending));
        }
    }
    if let Some(volumes) = &s.volumes {
        let offline = volumes.iter().filter(|v| v.state != VolumeState::Online).count();
        if offline > 0 {
            let service = s.service("FS").map_or("", |f| f.name.as_str());
            add("fs.volumes".into(), Severity::Major, service, t!("alarms-condition-volumes-offline", count = offline, all = volumes.len()));
        }
        for v in volumes {
            for d in v.filling.iter().filter(|d| d.fill() >= rules.drawer_full) {
                let source = t!("alarms-source-drawer", drawer = d.name, volume = v.name);
                add(format!("fs.drawer:{}:{}", v.name, d.name), Severity::Warning, &source, t!("alarms-condition-drawer-full", percent = format!("{:.0}", d.fill() * 100.), pages = crate::ui::kit::count(d.pages as f64), limit = crate::ui::kit::count(d.page_limit as f64)));
            }
        }
    }
    for c in s.circuits.iter().flatten().filter(|c| c.autostart) {
        let (severity, text) = match c.status {
            CircuitState::Up { .. } => continue,
            CircuitState::Acquired => (Severity::Warning, t!("alarms-condition-circuit-waiting")),
            CircuitState::Stopped => (Severity::Major, t!("alarms-condition-circuit-stopped")),
        };
        add(format!("irs.circuit:{}", c.id), severity, &c.description, text);
    }
    if let Some(d) = &s.databases {
        let made = crate::ui::kit::when;
        for x in &d.damaged {
            let text = match x.copy {
                Some(_) if x.waits => t!("alarms-condition-database-waits"),
                Some(copy) => t!("alarms-condition-database-damaged", made = made(copy)),
                None => t!("alarms-condition-database-lost"),
            };
            add(format!("{DAMAGED}{}", x.path), Severity::Critical, &x.title, text);
        }
        if let Some(u) = &d.unsaved {
            let text = match u.last {
                Some(last) => t!("alarms-condition-databases-unsaved", made = made(last), why = &u.why),
                None => t!("alarms-condition-databases-never-saved", why = &u.why),
            };
            add("databases.unsaved".into(), Severity::Major, &server, text);
        }
        for x in &d.mended {
            add(format!("databases.mended:{}", x.path), Severity::Warning, &x.title, t!("alarms-condition-database-mended", made = made(x.copy)));
        }
    }
    // Only the last request for a number counts: one answered clears it.
    let mut seen = Vec::new();
    for r in s.boot_requests.iter().flatten() {
        if seen.contains(&(r.xns, r.number)) {
            continue;
        }
        seen.push((r.xns, r.number));
        let what = match r.result {
            BootResult::FileMissing => Some(t!("alarms-condition-boot-file-missing", count = r.count)),
            BootResult::FileEmpty => Some(t!("alarms-condition-boot-file-empty", count = r.count)),
            BootResult::Sent | BootResult::NoMapping | BootResult::ServiceOff | BootResult::Failed => None,
        };
        if let Some(what) = what {
            let file = r.file.clone().unwrap_or_default();
            let number = crate::ui::kit::boot_number_short(r.xns, r.number);
            add(format!("boot.request:{}:{}", r.xns, r.number), Severity::Warning, &t!("alarms-source-boot-file", file = file, number = number), what);
        }
    }
    if rules.mail_unread > 0 {
        for m in s.mailboxes.iter().flatten() {
            if m.new >= rules.mail_unread {
                add(format!("mail.unread:{}", m.name), Severity::Warning, &m.name, t!("alarms-condition-mail-unread", count = m.new));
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
    /// Unix seconds when it was acknowledged.
    pub acknowledged: Option<i64>,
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
                    self.open.insert(k, Alarm { server: server.to_string(), condition: c, since: now, acknowledged: None });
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

    pub fn acknowledge(&mut self, server: &str, key: &str, now: i64) {
        if let Some(a) = self.open.get_mut(&(server.to_string(), key.to_string())) {
            a.acknowledged.get_or_insert(now);
        }
    }

    /// Unacknowledged open alarms at each severity.
    pub fn counts(&self) -> BTreeMap<Severity, usize> {
        let mut m = BTreeMap::new();
        for a in self.open.values().filter(|a| a.acknowledged.is_none()) {
            *m.entry(a.condition.severity).or_insert(0) += 1;
        }
        m
    }

    /// The worst unacknowledged severity on a server.
    pub fn worst(&self, server: &str) -> Option<Severity> {
        self.open.values().filter(|a| a.server == server && a.acknowledged.is_none()).map(|a| a.condition.severity).max()
    }
}

#[cfg(test)]
mod tests;
