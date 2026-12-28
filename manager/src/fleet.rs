//! The servers the manager watches.  Each connection has a worker beside
//! the window (`host::spawn`) that owns its `Client`: it polls the server
//! on an interval (one batch of read calls), runs the calls the pages ask
//! for, and leaves the answers in shared state for the next frame.  Nothing on the UI thread
//! waits on the network.

use crate::client::{Client, Endpoint, Error, FaultKind};
use crate::history::History;
use crate::model::{self, *};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};
use crate::host::{self, Heard, Inbox, Instant, Outbox, SystemTime, UNIX_EPOCH};
use std::time::Duration;

/// How the manager is getting on with a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    /// No answer yet.
    Connecting,
    Online,
    /// Nobody is logged on, or no longer; with the server's name, once it
    /// has one.
    LoggedOff(String),
    Unreachable(String),
    /// An empty prefix: it needs genesis before anything else.
    NotSetUp,
}

impl Link {
    pub fn text(&self) -> String {
        match self {
            Link::Connecting => t!("connection-connecting"),
            Link::Online => t!("connection-online"),
            Link::LoggedOff(_) => t!("connection-logged-off"),
            Link::Unreachable(why) => t!("connection-unreachable", why = why),
            Link::NotSetUp => t!("connection-not-set-up"),
        }
    }
}

/// Everything one poll learned.  A part the person may not read, or the
/// server does not offer, is None.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub info: ServerInfo,
    pub whoami: Option<Whoami>,
    /// None from a Drongo older than `system.version`.
    pub version: Option<Version>,
    pub services: Vec<Service>,
    pub printers: Option<Vec<Printer>>,
    pub volumes: Option<Vec<Volume>>,
    pub mailboxes: Option<Vec<Mailbox>>,
    pub ports: Option<Vec<Port>>,
    pub hosts: Option<Vec<HostFamily>>,
    pub circuits: Option<Vec<Circuit>>,
    pub routes: Option<Vec<Route>>,
    pub boot: Option<BootStatistics>,
    /// The newest boot requests, newest first.
    pub boot_requests: Option<Vec<BootRequest>>,
    pub databases: Option<DatabaseStatus>,
    pub executives: Option<Vec<Executive>>,
    /// None when the server joins a hub or uses pcap rather than hosting.
    pub stations: Option<Vec<Station>>,
    /// Who is logged on to the web client.
    pub web_clients: Option<Vec<WebClient>>,
    pub domains: Option<Vec<Domain>>,
    /// `server.metrics`, flattened to "service.counter", when offered.
    pub metrics: BTreeMap<String, f64>,
    /// Parts that failed, by method, with why.
    pub problems: Vec<(String, String)>,
}

impl Snapshot {
    pub fn service(&self, acronym: &str) -> Option<&Service> {
        self.services.iter().find(|s| s.acronym.eq_ignore_ascii_case(acronym))
    }

    /// Who is logged in: File Service sessions, and Executives with a user
    /// logged on.  None when the person may read neither.
    pub fn users(&self) -> Option<Users> {
        let filing = self.metrics.get("file.sessionsOpen").map(|n| *n as usize);
        let executive = self.executives.as_ref().map(|e| e.iter().filter(|e| e.user.is_some()).count());
        (filing.is_some() || executive.is_some()).then(|| Users { filing: filing.unwrap_or(0), executive: executive.unwrap_or(0) })
    }

    /// The workstations on the Ethernet the server hosts: every station
    /// but its own services'.  None when it hosts none.
    pub fn workstations(&self) -> Option<Vec<&Station>> {
        self.stations.as_ref().map(|s| s.iter().filter(|s| s.peer != "Drongo").collect())
    }

    /// How many work with the server: at a workstation, or in the web
    /// client.  None when neither is known.
    pub fn at_work(&self) -> Option<usize> {
        let (stations, web) = (self.workstations().map(|w| w.len()), self.web_clients.as_ref().map(Vec::len));
        (stations.is_some() || web.is_some_and(|n| n > 0)).then(|| stations.unwrap_or(0) + web.unwrap_or(0))
    }

    /// The numbers the manager graphs and checks, by name.
    pub fn gauges(&self) -> BTreeMap<String, f64> {
        let mut g = self.metrics.clone();
        let mut put = |k: &str, v: f64| {
            g.insert(k.to_string(), v);
        };
        put("services.started", self.services.iter().filter(|s| s.state == RunState::Started).count() as f64);
        if let Some(p) = &self.printers {
            put("print.pending", p.iter().map(|p| p.pending as f64).sum());
        }
        if let Some(m) = &self.mailboxes {
            put("mail.messages", m.iter().map(|m| m.messages as f64).sum());
            put("mail.new", m.iter().map(|m| m.new as f64).sum());
        }
        if let Some(ports) = &self.ports {
            put("ecs.inUse", ports.iter().map(|p| p.statistics.in_use as f64).sum());
            put("ecs.bytes", ports.iter().map(|p| (p.statistics.sent + p.statistics.received) as f64).sum());
            put("ecs.received", ports.iter().map(|p| p.statistics.received as f64).sum());
            put("ecs.sent", ports.iter().map(|p| p.statistics.sent as f64).sum());
            put("ecs.connections", ports.iter().map(|p| p.statistics.connections as f64).sum());
        }
        if let Some(c) = &self.circuits {
            put("irs.up", c.iter().filter(|c| matches!(c.status, CircuitState::Up { .. })).count() as f64);
            put("irs.sent", c.iter().map(|c| c.statistics.packets_sent as f64).sum());
            put("irs.received", c.iter().map(|c| c.statistics.packets_received as f64).sum());
        }
        if let Some(r) = &self.routes {
            put("irs.routes", r.len() as f64);
        }
        if let Some(b) = &self.boot {
            put("boot.requested", (b.boot_requested + b.microcode_requested) as f64);
            put("boot.sent", (b.boot_sent + b.microcode_sent) as f64);
        }
        if let Some(e) = &self.executives {
            put("executives.open", e.len() as f64);
        }
        if let Some(s) = &self.stations {
            put("nethub.stations", s.len() as f64);
        }
        if let Some(v) = &self.volumes {
            put("fs.drawers", v.iter().map(|v| v.drawers as f64).sum());
        }
        g
    }
}

/// The people logged in to a server, by how.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Users {
    pub filing: usize,
    pub executive: usize,
}

impl Users {
    pub fn total(self) -> usize {
        self.filing + self.executive
    }

    /// "3 Filing · 2 Executive", or nothing when nobody is.
    pub fn note(self) -> String {
        if self.total() == 0 {
            return String::new();
        }
        t!("overview-users-note", filing = self.filing, executive = self.executive)
    }
}

/// What a call from a page is for.
enum Purpose {
    /// Reads something to show.
    Query,
    /// Changes something, and what Activity says of it ("Started Mail
    /// Service"); the server is polled again when it is done.
    Change(String),
}

/// What the worker is asked for.
enum Task {
    /// One call, for a page.
    Call { id: u64, method: String, params: Value, purpose: Purpose },
    /// Poll now rather than at the next interval.
    Refresh,
    LogOn { name: String, password: String },
    LogOff,
}

/// A log on the person asked for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum LogOn {
    #[default]
    NotAsked,
    Waiting,
    /// It was refused, or did not reach the server, for this reason.
    Refused(String),
}

/// A change made through the manager, for the Activity page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Activity {
    pub time: i64,
    pub server: String,
    /// What it did, in words ("Added printer Raven").
    pub change: String,
    pub outcome: Result<(), String>,
}

/// What the worker shares with the UI.
#[derive(Default)]
struct Shared {
    link: Option<Link>,
    log_on: LogOn,
    snapshot: Option<Arc<Snapshot>>,
    polled: Option<Instant>,
    methods: Option<Vec<MethodInfo>>,
    history: History,
    answers: HashMap<u64, Result<Value, Error>>,
    activity: Vec<Activity>,
    /// Log lines seen, oldest first, by id.
    log: BTreeMap<i64, LogLine>,
    busy: usize,
}

impl Shared {
    fn record(&mut self, a: Activity) {
        self.activity.push(a);
        let over = self.activity.len().saturating_sub(ACTIVITY_KEPT);
        self.activity.drain(..over);
    }

    /// What was read belongs to the session: the next person to log on
    /// may be another, who may read less.
    fn forget(&mut self) {
        *self = Shared { link: self.link.take(), log_on: std::mem::take(&mut self.log_on), busy: self.busy, ..Shared::default() };
    }
}

/// Lock a mutex even if a thread panicked while holding it: what it
/// guards is plain data.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The most log lines kept per server.
const LOG_KEPT: usize = 5000;
/// The most changes kept in Activity per server.
const ACTIVITY_KEPT: usize = 1000;

/// One server, as the UI sees it.
pub struct Connection {
    pub label: String,
    pub endpoint: Endpoint,
    shared: Arc<Mutex<Shared>>,
    tasks: Outbox<Task>,
    next: u64,
    interval: Arc<Mutex<Duration>>,
    wake: Waker,
}

/// Called when there is something new to show.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

impl Connection {
    pub fn open(label: String, endpoint: Endpoint, interval: Duration, wake: Waker) -> Connection {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (tx, rx) = host::channel();
        let interval = Arc::new(Mutex::new(interval));
        let worker = Worker { client: Client::new(endpoint.clone()), label: label.clone(), shared: shared.clone(), wake: wake.clone(), interval: interval.clone() };
        let spawned = host::spawn(format!("manager: {label}"), move || Box::pin(worker.run(rx)));
        if let Err(e) = spawned {
            lock(&shared).link = Some(Link::Unreachable(t!("connection-no-thread", error = e.to_string())));
        }
        Connection { label, endpoint, shared, tasks: tx, next: 1, interval, wake }
    }

    pub fn wake(&self) -> Waker {
        self.wake.clone()
    }

    /// Note a change made outside this connection's own calls.
    pub fn record_activity(&self, change: &str, outcome: Result<(), String>) {
        lock(&self.shared).record(Activity { time: now_unix(), server: self.label.clone(), change: change.to_string(), outcome });
    }

    pub fn set_interval(&self, d: Duration) {
        *lock(&self.interval) = d;
    }

    pub fn link(&self) -> Link {
        lock(&self.shared).link.clone().unwrap_or(Link::Connecting)
    }

    pub fn snapshot(&self) -> Option<Arc<Snapshot>> {
        lock(&self.shared).snapshot.clone()
    }

    /// How long ago the last poll answered.
    pub fn polled(&self) -> Option<Duration> {
        lock(&self.shared).polled.map(|t| t.elapsed())
    }

    /// The server's own name, as the Clearinghouse has it.
    pub fn name(&self) -> Option<String> {
        let known = match self.link() {
            Link::LoggedOff(name) => Some(name),
            Link::Connecting | Link::Online | Link::Unreachable(_) | Link::NotSetUp => self.snapshot().map(|s| s.info.name.clone()),
        };
        known.filter(|n| !n.is_empty())
    }

    /// How the last log on asked for went.
    pub fn log_on_state(&self) -> LogOn {
        lock(&self.shared).log_on.clone()
    }

    pub fn log_on(&self, name: &str, password: &str) {
        lock(&self.shared).log_on = LogOn::Waiting;
        self.tasks.send(Task::LogOn { name: name.into(), password: password.into() });
    }

    pub fn log_off(&self) {
        self.tasks.send(Task::LogOff);
    }

    pub fn busy(&self) -> usize {
        lock(&self.shared).busy
    }

    pub fn methods(&self) -> Option<Vec<MethodInfo>> {
        lock(&self.shared).methods.clone()
    }

    /// Whether the server offers a method and the person may call it.
    pub fn can(&self, method: &str) -> Allowed {
        let g = lock(&self.shared);
        let Some(methods) = &g.methods else { return Allowed::Unknown };
        let Some(m) = methods.iter().find(|m| m.name == method) else { return Allowed::Missing };
        let scope = g.snapshot.as_ref().and_then(|s| s.whoami.as_ref()).map(|w| w.scope);
        match scope {
            Some(s) if s >= m.scope => Allowed::Yes,
            Some(_) => Allowed::Scope(m.scope),
            None => Allowed::Unknown,
        }
    }

    pub fn history<R>(&self, f: impl FnOnce(&History) -> R) -> R {
        f(&lock(&self.shared).history)
    }

    pub fn activity(&self) -> Vec<Activity> {
        lock(&self.shared).activity.clone()
    }

    pub fn log(&self) -> Vec<LogLine> {
        lock(&self.shared).log.values().cloned().collect()
    }

    /// Ask for something to show; its answer comes later from `answer`.
    pub fn ask(&mut self, method: &str, params: Value) -> u64 {
        self.send(method, params, Purpose::Query)
    }

    /// Ask for a change, listed in Activity as `what`; its answer comes
    /// later from `answer`.
    pub fn change(&mut self, what: impl Into<String>, method: &str, params: Value) -> u64 {
        self.send(method, params, Purpose::Change(what.into()))
    }

    fn send(&mut self, method: &str, params: Value, purpose: Purpose) -> u64 {
        let id = self.next;
        self.next += 1;
        lock(&self.shared).busy += 1;
        if !self.tasks.send(Task::Call { id, method: method.into(), params, purpose }) {
            let mut g = lock(&self.shared);
            g.busy = g.busy.saturating_sub(1);
            g.answers.insert(id, Err(Error::Unreachable(t!("connection-connection-closed"))));
        }
        id
    }

    /// Take a call's answer, once it has come.
    pub fn answer(&self, id: u64) -> Option<Result<Value, Error>> {
        lock(&self.shared).answers.remove(&id)
    }

    /// Poll now rather than at the next interval.
    pub fn refresh(&self) {
        self.tasks.send(Task::Refresh);
    }
}

/// Whether the person may call a method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allowed {
    Yes,
    /// The person's role is too narrow: it needs this one.
    Scope(Scope),
    /// The server does not offer the method (an older Drongo).
    Missing,
    /// Not known yet.
    Unknown,
}

struct Worker {
    client: Client,
    label: String,
    shared: Arc<Mutex<Shared>>,
    wake: Waker,
    interval: Arc<Mutex<Duration>>,
}

/// The read calls of one poll, and the methods each part needs.
/// The longest between two tries to reach a server that starts again.
const AWAY: Duration = Duration::from_secs(2);

const POLL: &[&str] = &[
    "server.info",
    "system.whoami",
    "system.version",
    "services.list",
    "print.printers",
    "fs.volumes",
    "mail.mailboxes",
    "ecs.ports",
    "ecs.hosts",
    "irs.circuits",
    "irs.routes",
    "boot.statistics",
    "boot.requests",
    "databases.status",
    "server.executives",
    "server.stations",
    "webClient.sessions",
    "chs.domains",
    "server.metrics",
];

impl Worker {
    async fn run(mut self, mut tasks: Inbox<Task>) {
        loop {
            self.poll().await;
            let interval = *lock(&self.interval);
            let away = matches!(lock(&self.shared).link, Some(Link::Unreachable(_)));
            let next_poll = Instant::now() + if away { interval.min(AWAY) } else { interval };
            loop {
                match tasks.next(next_poll).await {
                    Heard::Got(task) => {
                        if self.run_task(task).await {
                            break;
                        }
                    }
                    Heard::Late => break,
                    Heard::Closed => return,
                }
            }
        }
    }

    /// Do what was asked; true when what the server shows may have changed.
    async fn run_task(&mut self, task: Task) -> bool {
        match task {
            Task::Refresh => true,
            Task::Call { id, method, params, purpose } => {
                let r = self.client.ask(&method, params).await;
                let changed = match purpose {
                    Purpose::Query => false,
                    Purpose::Change(change) => {
                        let outcome = r.as_ref().map(|_| ()).map_err(ToString::to_string);
                        lock(&self.shared).record(Activity { time: now_unix(), server: self.label.clone(), change, outcome });
                        true
                    }
                };
                let ended = matches!(r, Err(Error::LoggedOff(_)));
                self.finish(id, r);
                changed || ended
            }
            Task::LogOn { name, password } => {
                let r = self.client.log_on(&name, &password).await;
                lock(&self.shared).log_on = match r {
                    Ok(()) => LogOn::NotAsked,
                    Err(e) => LogOn::Refused(e.to_string()),
                };
                (self.wake)();
                true
            }
            Task::LogOff => {
                if let Err(e) = self.client.log_off().await {
                    self.failed(&e);
                }
                true
            }
        }
    }

    fn finish(&self, id: u64, r: Result<Value, Error>) {
        {
            let mut g = lock(&self.shared);
            g.busy = g.busy.saturating_sub(1);
            g.answers.insert(id, r);
        }
        (self.wake)();
    }

    async fn poll(&mut self) {
        let known = lock(&self.shared).methods.clone();
        let known = match known {
            Some(m) => m,
            None => match self.client.ask("system.methods", json!({})).await {
                Ok(v) => match model::parse::<Vec<MethodInfo>>("system.methods", v) {
                    Ok(m) => {
                        lock(&self.shared).methods = Some(m.clone());
                        m
                    }
                    Err(e) => return self.set_link(Link::Unreachable(e)),
                },
                Err(e) => return self.failed(&e),
            },
        };
        let offered: Vec<&str> = POLL.iter().copied().filter(|m| known.iter().any(|k| k.name == *m)).collect();
        // The newest log lines since the last seen.
        let last = lock(&self.shared).log.keys().next_back().copied();
        let mut calls: Vec<(&str, Value)> = offered.iter().map(|m| (*m, json!({}))).collect();
        // API 2 (the one with `system.version`) tails the log after an id.
        let tails = known.iter().any(|k| k.name == "system.version");
        calls.push(("server.log", match last.filter(|_| tails) {
            Some(after) => json!({"after": after, "limit": 200}),
            None => json!({"limit": 200}),
        }));
        let answers = match self.client.ask_all(&calls).await {
            Ok(a) => a,
            Err(e) => return self.failed(&e),
        };
        let mut s = Snapshot::default();
        let mut log_lines = Vec::new();
        for ((method, _), r) in calls.iter().zip(answers) {
            let v = match r {
                Ok(v) => v,
                Err(Error::Fault(f)) if f.kind == FaultKind::Forbidden => continue,
                Err(e) => {
                    s.problems.push(((*method).to_string(), e.to_string()));
                    continue;
                }
            };
            let part = match *method {
                "server.info" => model::parse(method, v).map(|x| s.info = x),
                "system.whoami" => model::parse(method, v).map(|x| s.whoami = Some(x)),
                "system.version" => model::parse(method, v).map(|x| s.version = Some(x)),
                "services.list" => model::parse(method, v).map(|x| s.services = x),
                "print.printers" => model::parse(method, v).map(|x| s.printers = Some(x)),
                "fs.volumes" => model::parse(method, v).map(|x| s.volumes = Some(x)),
                "mail.mailboxes" => model::parse(method, v).map(|x| s.mailboxes = Some(x)),
                "ecs.ports" => model::parse(method, v).map(|x| s.ports = Some(x)),
                "ecs.hosts" => model::parse(method, v).map(|x| s.hosts = Some(x)),
                "irs.circuits" => model::parse(method, v).map(|x| s.circuits = Some(x)),
                "irs.routes" => model::parse(method, v).map(|x| s.routes = Some(x)),
                "boot.statistics" => model::parse(method, v).map(|x| s.boot = Some(x)),
                "boot.requests" => model::parse(method, v).map(|x| s.boot_requests = Some(x)),
                "databases.status" => model::parse(method, v).map(|x| s.databases = Some(x)),
                "server.executives" => model::parse(method, v).map(|x| s.executives = Some(x)),
                "server.stations" => model::parse(method, v).map(|x| s.stations = x),
                "webClient.sessions" => model::parse(method, v).map(|x| s.web_clients = Some(x)),
                "chs.domains" => model::parse(method, v).map(|x| s.domains = Some(x)),
                "server.metrics" => {
                    s.metrics = flatten_metrics(&v);
                    Ok(())
                }
                "server.log" => model::parse::<Vec<LogLine>>(method, v).map(|x| log_lines = x),
                other => Err(t!("connection-not-polled", method = other)),
            };
            if let Err(e) = part {
                s.problems.push(((*method).to_string(), e));
            }
        }
        let gauges = s.gauges();
        {
            let mut g = lock(&self.shared);
            g.history.push(now_unix(), &gauges);
            for l in log_lines {
                if last.is_none_or(|last| l.id > last) || !g.log.contains_key(&l.id) {
                    g.log.insert(l.id, l);
                }
            }
            while g.log.len() > LOG_KEPT {
                g.log.pop_first();
            }
            g.snapshot = Some(Arc::new(s));
            g.polled = Some(Instant::now());
            g.link = Some(Link::Online);
        }
        (self.wake)();
    }

    fn failed(&mut self, e: &Error) {
        let link = match e {
            Error::LoggedOff(name) => Link::LoggedOff(name.clone()),
            Error::Fault(f) if f.kind == FaultKind::NotSetUp => Link::NotSetUp,
            Error::Unreachable(_) | Error::Refused { .. } | Error::Protocol(_) | Error::Fault(_) => Link::Unreachable(e.to_string()),
        };
        {
            let mut g = lock(&self.shared);
            // Learn the methods again: the server may have been upgraded.
            g.methods = None;
            if matches!(link, Link::LoggedOff(_)) {
                g.forget();
            }
        }
        self.set_link(link);
    }

    fn set_link(&self, link: Link) {
        lock(&self.shared).link = Some(link);
        (self.wake)();
    }
}

/// `{service: {counter: n}}` as "service.counter" → n, at any depth
/// (`print.<printer>.<counter>.total`); what is not a number is left out.
pub fn flatten_metrics(v: &Value) -> BTreeMap<String, f64> {
    fn walk(prefix: &str, v: &Value, out: &mut BTreeMap<String, f64>) {
        match v {
            Value::Object(o) => {
                for (k, v) in o {
                    let key = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                    walk(&key, v, out);
                }
            }
            Value::Number(n) if !prefix.is_empty() => {
                if let Some(n) = n.as_f64() {
                    out.insert(prefix.to_string(), n);
                }
            }
            Value::Number(_) | Value::Null | Value::Bool(_) | Value::String(_) | Value::Array(_) => {}
        }
    }
    let mut out = BTreeMap::new();
    walk("", v, &mut out);
    out
}

#[cfg(test)]
mod tests;
