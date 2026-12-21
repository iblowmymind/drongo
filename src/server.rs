//! A running Drongo server: its prefix, its Ethernet attachment, the
//! services it runs and the Executives open on it.
//!
//! A service is run (loaded) or not; a run service is started (answering
//! the network) or stopped.  The services on the active list run when the
//! server starts.  Every change of what answers, or of the profile entries
//! the services read, puts a fresh set of services on the network.

use crate::catalog::Service;
use crate::chs::{Database, Name};
use crate::exec::User;
use crate::net::{self, hub::Hub, Port};
use crate::prefix::profile::{self, NETWORK, PUP, SERVER, TIME};
use crate::prefix::Prefix;
use crate::xns::gap::{Gate, Refusal, Terminal};
use crate::services::{Account, Services};
use crate::store::{now_unix, Share};
use crate::time::ClockOffset;
use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::thread::JoinHandle;

/// The most Executive sessions remembered.
const MAX_SESSIONS: usize = 256;
/// The most users remembered for one session.
const MAX_SESSION_USERS: usize = 64;

/// A run service's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Started,
    Stopped,
}

/// How the server is on its Ethernet.
pub enum Attachment {
    /// It hosts a NetHub; emulators and other servers join it.
    Hub(Arc<Hub>),
    /// It joined the NetHub at this address.
    Joined(String),
    /// A host Ethernet adapter.
    Adapter(String),
    /// Not on any network (the attachment could not be made).
    Detached(String),
}

/// The services on the network, while they are.
struct Attached {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Attached {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

struct State {
    run: BTreeMap<Service, Run>,
    attachment: Attachment,
    attached: Option<Attached>,
    /// The profile's Network settings the attachment was made with.
    attached_with: [String; 3],
    /// Started at the interrupt before running services, not yet
    /// proceeded.
    held: bool,
}

/// One open Executive, as List Executives shows it.
pub struct ExecInfo {
    pub host: String,
    pub created: i64,
    last: AtomicI64,
    user: Mutex<Option<User>>,
    enabled: AtomicBool,
    /// Everyone who logged on to it, in order (Show Connection
    /// Statistics).
    users: Mutex<Vec<String>>,
    /// When it was closed; 0 while it is open.
    ended: AtomicI64,
}

impl ExecInfo {
    pub fn touch(&self) {
        self.last.store(now_unix(), Ordering::Relaxed);
    }

    pub fn last_activity(&self) -> i64 {
        self.last.load(Ordering::Relaxed)
    }

    pub fn set_user(&self, u: Option<User>, enabled: bool) {
        if let Some(u) = &u {
            let mut v = self.users.lock().unwrap_or_else(|p| p.into_inner());
            if v.last() != Some(&u.name) && v.len() < MAX_SESSION_USERS {
                v.push(u.name.clone());
            }
        }
        *self.user.lock().unwrap_or_else(|p| p.into_inner()) = u;
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    /// Everyone who logged on to it.
    pub fn users(&self) -> Vec<String> {
        self.users.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    /// The Executive is closed.
    pub fn close(&self) {
        self.ended.store(now_unix(), Ordering::Relaxed);
    }

    /// When it was closed, if it is.
    pub fn ended(&self) -> Option<i64> {
        Some(self.ended.load(Ordering::Relaxed)).filter(|t| *t != 0)
    }

    pub fn user(&self) -> Option<(User, bool)> {
        self.user.lock().unwrap_or_else(|p| p.into_inner()).clone().map(|u| (u, self.enabled.load(Ordering::Relaxed)))
    }
}

pub struct Server {
    pub prefix: Prefix,
    /// The Clearinghouse database (`chs/config.db`).
    pub chs: Arc<Database>,
    /// The File Service's volumes and drawers (`fs/config.db`).
    pub fs: Arc<crate::volumes::Volumes>,
    /// The Print Service's printers and queue (`print/config.db`).
    pub spool: Arc<crate::print::spooler::Spooler>,
    /// The Mail Service's mailboxes and messages (`mail/config.db`).
    pub mail: Arc<crate::mail::Store>,
    /// The Boot Service's working directory and database (`boot/`).
    pub boot: Arc<crate::boot_service::BootService>,
    /// The External Communication Service's RS-232-C ports (`ecs/`).
    pub ecs: Arc<crate::ecs::Ports>,
    /// The Internetwork Routing Service's circuits and router (`irs/`).
    pub irs: Arc<crate::irs::Router>,
    /// The Server Monitor Service's monitored servers (`sms/`).
    pub sms: Arc<crate::sms::Monitor>,
    /// The event recipients Event Site Registration keeps (`esr/`).
    pub esr: Arc<crate::esr::Store>,
    /// The Interactive Terminal Service's user profiles (`its/`).
    pub its: crate::its::Store,
    /// The Remote Batch Service's name, port and partners (`rbs/`).
    pub rbs: crate::rbs::Store,
    /// The 850/860 Gateway Service's name and configuration (`gws/`).
    pub gws: crate::gws::Store,
    /// The Communications Monitoring Service's name, monitoring profile and
    /// working logs (`cms/`).
    pub cms: Arc<crate::cms::Store>,
    /// The File Service's connections and statistics (Show Activity,
    /// Show Statistics).
    /// The Librarian Service's databases.
    pub librarian: Arc<crate::librarian::Store>,
    /// The Adobe Service's AR systems (`adobe/`).
    pub adobe: Arc<crate::adobe::Store>,
    /// The traces in the prefix's trace folder (Start Trace).
    pub traces: Arc<crate::trace::Traces>,
    pub filing_activity: Arc<crate::xns::filing::activity::Activity>,
    /// Clearinghouse calls and credential checks.
    pub directory_counters: Arc<crate::xns::Counters>,
    /// The services' Ethernet frames (Show Ethernet Statistics).
    pub ethernet: Arc<crate::net::EtherStats>,
    /// Where this server's own connections to other servers start.
    pub client: Arc<crate::xns::client::Endpoint>,
    /// The server log's watchers on other machines, and its logs'
    /// logging (LogWatch).
    pub logwatch: Arc<crate::xns::logwatch::Watchers>,
    /// The floppy image in the drive (Insert Floppy), if any.
    pub floppy: Mutex<Option<std::path::PathBuf>>,
    /// The File Service backups running, by volume: their stop flags.
    backups: Mutex<std::collections::HashMap<String, Arc<AtomicBool>>>,
    /// When the server started (Unix seconds).
    pub started: i64,
    state: Mutex<State>,
    /// The Executives opened since the server started, the latest
    /// MAX_SESSIONS of them.
    execs: Mutex<std::collections::VecDeque<Arc<ExecInfo>>>,
    /// Executives opened through the management API.
    pub api_executives: crate::api::terminal::Terminals,
    /// The server itself, for the sessions it starts (GAP).
    me: Weak<Server>,
    /// Incremented whenever the network services are rebuilt, so live 3 Mb
    /// Pup attachments pick up service, volume, boot and profile changes.
    services_gen: std::sync::atomic::AtomicU64,
    /// How Stop Server can end this server, when what runs it lets it.
    stop: Mutex<StopServer>,
}

/// Whether Stop Server may stop the server, and whether it was asked to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StopServer {
    /// Run inside another program (Dunnock), which stops it itself.
    #[default]
    NotHere,
    Allowed,
    Requested,
}

/// A failure to run, start or stop a service.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    NotRun,
    AlreadyRun,
    AlreadyStarted,
    AlreadyStopped,
    /// Expunged: Install Service must put it back first.
    NotInstalled,
}

/// How the server starts, as a Services server's "Normal startup?"
/// answer chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Startup {
    /// Run the active services.
    Normal,
    /// "Interrupt before running services": the Executive comes up with
    /// no service run, for Expunge Service; Proceed runs them.
    Interrupted,
}

impl Server {
    /// Start the server on `prefix`: attach to the network and run the
    /// active services.
    pub fn start(prefix: Prefix) -> Result<Arc<Server>, crate::prefix::Error> {
        Server::start_with(prefix, Startup::Normal)
    }

    /// Start the server on `prefix`, running the active services or, when
    /// interrupted, none until Proceed.
    pub fn start_with(prefix: Prefix, startup: Startup) -> Result<Arc<Server>, crate::prefix::Error> {
        if !crate::genesis::done(&prefix) {
            return Err(crate::prefix::Error::NotSetUp);
        }
        let name = prefix.get_or(SERVER, "Server Name", "");
        let default = Name::parse(&name, &Name::default());
        let chs = Arc::new(Database::open(&prefix.path("chs/config.db"), prefix.sealer.clone(), Name::new("", &default.domain, &default.organization))?);
        let fs = Arc::new(crate::volumes::Volumes::open(&prefix.path("fs"))?);
        let spool = crate::print::spooler::Spooler::open(&prefix.path("print"))?;
        spool.run();
        let mail = Arc::new(crate::mail::Store::open(&prefix.path("mail"))?);
        let boot = Arc::new(crate::boot_service::BootService::open(&prefix.path("boot"))?);
        let ecs = Arc::new(crate::ecs::Ports::open(&prefix.path("ecs"))?);
        let irs = crate::irs::Router::open(&prefix.path("irs"))?;
        let sms = Arc::new(crate::sms::Monitor::open(&prefix.path("sms"))?);
        let esr = Arc::new(crate::esr::Store::open(&prefix.path("esr"))?);
        let its = crate::its::Store::open(&prefix.path("its"))?;
        let rbs = crate::rbs::Store::open(&prefix.path("rbs"))?;
        let gws = crate::gws::Store::open(&prefix.path("gws"))?;
        let cms = Arc::new(crate::cms::Store::open(&prefix.path("cms"))?);
        let librarian = Arc::new(crate::librarian::Store::open(&prefix.path("lib"))?);
        let adobe = Arc::new(crate::adobe::Store::open(&prefix.path("adobe"))?);
        let traces = Arc::new(crate::trace::Traces::open(&prefix.path("trace"))?);
        let s = Arc::new_cyclic(|me| Server {
            prefix,
            chs,
            fs,
            spool,
            mail,
            boot,
            ecs,
            irs,
            sms,
            esr,
            its,
            rbs,
            gws,
            cms,
            librarian,
            adobe,
            traces,
            filing_activity: Arc::default(),
            directory_counters: Arc::default(),
            ethernet: Arc::default(),
            client: Arc::default(),
            logwatch: Arc::default(),
            floppy: Mutex::new(None),
            backups: Mutex::default(),
            started: now_unix(),
            state: Mutex::new(State { run: BTreeMap::new(), attachment: Attachment::Detached("starting".into()), attached: None, attached_with: Default::default(), held: startup == Startup::Interrupted }),
            execs: Mutex::new(std::collections::VecDeque::new()),
            api_executives: crate::api::terminal::Terminals::default(),
            me: me.clone(),
            services_gen: std::sync::atomic::AtomicU64::new(0),
            stop: Mutex::default(),
        });
        s.cms.attach(Arc::downgrade(&s));
        let me = Arc::downgrade(&s);
        s.directory_counters.refusals.set(Arc::new(move |m: &str| {
            if let Some(s) = me.upgrade() {
                s.log("Authentication", m);
            }
        }));
        let me = Arc::downgrade(&s);
        s.spool.set_client(
            &s.client,
            Box::new(move |m| {
                if let Some(s) = me.upgrade() {
                    s.log("Print Service", m);
                }
            }),
        );
        {
            let mut st = s.lock();
            st.attachment = s.attach_network();
            st.attached_with = s.network_settings();
            if !st.held {
                s.run_active(&mut st);
            }
            s.put_on_network(&mut st);
        }
        s.keep_schedules();
        let me = Arc::downgrade(&s);
        s.adobe.set_locator(Box::new(move |host, directory| {
            let s = me.upgrade()?;
            match crate::exec::remote::resolve_for(&s, None, &format!("({host}){directory}")).ok()? {
                crate::exec::remote::Place::Local(f) => Some(f.tree.file_id(&f.dir)),
                other @ crate::exec::remote::Place::Remote { .. } => {
                    other.finish();
                    None
                }
            }
        }));
        Ok(s)
    }

    /// What runs by the clock: Server Monitor polls, External Mail Gateway
    /// calls, the Mail Service's automatic backups, File Service backups
    /// the Librarian's daily database backups and the Adobe Service's
    /// accelerator updates.
    fn keep_schedules(&self) {
        let me = self.me.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(15));
            let Some(s) = me.upgrade() else { break };
            if s.state(Service::ServerMonitor) == Some(Run::Started) {
                s.monitor_servers(now_unix());
            }
            if s.state(Service::Mail) == Some(Run::Started) {
                crate::mail::gateway::call_due(&s, now_unix());
            }
            if s.state(Service::Adobe) == Some(Run::Started) {
                crate::exec::adobe::update(&s, now_unix());
            }
        });
        let me = self.me.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(300));
            let Some(s) = me.upgrade() else { break };
            let now = now_unix();
            let hour = crate::time::DateTime::from_unix(now + crate::time::host_utc_offset()).hour as u8;
            if s.state(Service::Mail) == Some(Run::Started) && s.mail.backup_due(now, hour) {
                let _ = crate::exec::ms::backup_now(&s);
            }
            if s.state(Service::File) == Some(Run::Started) {
                s.keep_file_backups(now);
            }
            if s.state(Service::Librarian) == Some(Run::Started) {
                for d in s.librarian.backups_due(now) {
                    let ok = crate::exec::librarian::back_up(&s, &d).is_ok();
                    s.librarian.backed_up(&d.name, ok, now);
                }
            }
        });
    }

    /// The Server Monitor Service's polls: each server whose sampling
    /// period has passed is asked its boot time (`crate::xns::netmgt`);
    /// its users hear by mail when it goes down or comes back.
    pub fn monitor_servers(&self, now: i64) {
        for w in self.sms.due(now) {
            if let Some(c) = self.sms.polled(&w.name, self.poll(&w), now) {
                self.notify_monitor_change(&c);
            }
        }
    }

    /// Poll a monitored server: its boot time, or None if it does not
    /// answer.
    pub fn poll(&self, w: &crate::sms::Watched) -> Option<i64> {
        let to = crate::xns::idp::Addr { net: w.net.to_be_bytes(), host: w.host, socket: crate::xns::COURIER_SOCKET };
        crate::xns::netmgt::times(&self.client, to).map(|(booted, _)| booted)
    }

    pub fn notify_monitor_change(&self, c: &crate::sms::Change) {
        let state = if c.up { crate::sms::Health::Responding } else { crate::sms::Health::NotResponding };
        self.log("Server Monitor Service", &format!("{}: {}.", c.server, state.text()));
        let users: Vec<String> = self.sms.notifications(&c.server).unwrap_or_default().into_iter().map(|n| n.user).collect();
        if users.is_empty() {
            return;
        }
        let at = crate::exec::format::local_date(c.at);
        let text = format!("Server: {}\rServer state: {}\rTime: {at}\r", c.server, state.text());
        let subject = format!("Server Monitor Service: {} {}", c.server, state.text());
        let _ = self.mail.post_text(&self.name(), &subject, &text, &users);
    }

    /// An event report's notice (`ServerMonitorNotify` entry 3), while the
    /// Server Monitor runs: into the log, and to the users told of the
    /// monitored server at the report's address (net and host), the
    /// notice line as the message and the short line as its subject.
    /// False when the Server Monitor is not started, so nothing takes it.
    pub fn notify_monitor_event(&self, from: Option<crate::xns::idp::Addr>, source: &Name, line: &str, short: &str) -> bool {
        if self.state(Service::ServerMonitor) != Some(Run::Started) {
            return false;
        }
        self.log("Server Monitor Service", &format!("{source}: {line}"));
        let watched = from.and_then(|a| self.sms.servers().unwrap_or_default().into_iter().find(|w| w.net == u32::from_be_bytes(a.net) && w.host == a.host));
        let Some(w) = watched else { return true };
        let users: Vec<String> = self.sms.notifications(&w.name).unwrap_or_default().into_iter().map(|n| n.user).collect();
        if !users.is_empty() {
            let _ = self.mail.post_text(&self.name(), &format!("Server Monitor Service: {short}"), &format!("Server: {}\r{line}\r", w.name), &users);
        }
        true
    }

    /// Automatic File Service backups: start each volume's when its
    /// start time has come and its frequency's days have passed since its
    /// last increment; stop it at its stop time.
    fn keep_file_backups(&self, now: i64) {
        let local = now + crate::time::host_utc_offset();
        let minute = local.rem_euclid(86_400) / 60;
        let at = |t: &str| t.split_once(':').and_then(|(h, m)| Some(h.trim().parse::<i64>().ok()? * 60 + m.trim().parse::<i64>().ok()?));
        for v in self.fs.volumes().unwrap_or_default() {
            let Some(p) = self.fs.backup_params(&v.name).filter(|p| p.automatic && p.medium == crate::volumes::Medium::Rigid) else { continue };
            let (start, stop) = (at(&p.start), at(&p.stop));
            let window = match (start, stop) {
                (Some(a), Some(b)) if a <= b => (a..b).contains(&minute),
                (Some(a), Some(b)) => minute >= a || minute < b,
                (Some(a), None) => minute >= a,
                _ => false,
            };
            if !window {
                if let Some(flag) = self.backups.lock().unwrap_or_else(|p| p.into_inner()).get(&v.name) {
                    flag.store(true, Ordering::Relaxed);
                }
                continue;
            }
            let last = self.fs.increments(&v.name).iter().map(|i| i.started).max();
            if last.is_none_or(|l| now - l >= i64::from(p.frequency.max(1)) * 86_400 - 3600) {
                let _ = self.start_file_backup(&v.name, &p);
            }
        }
    }

    /// The volume a backup goes to: the first (by name) member of the
    /// backup volume group (or the volume named) that is one of this
    /// server's, not `from`, not closed, with the backup file drawer.
    pub fn backup_volume(&self, from: &str, p: &crate::volumes::BackupParams) -> Result<String, &'static str> {
        let here = Name::parse(&self.name(), &Name::default());
        let group = Name::parse(&p.group, &here);
        let mut names: Vec<Name> = self.chs.retrieve_members(&group, crate::chs::property::MEMBERS).map(|(_, m)| m).unwrap_or_else(|_| vec![group.clone()]);
        names.sort_by_key(|n| n.to_string().to_ascii_lowercase());
        let vols = self.fs.volumes().unwrap_or_default();
        for n in names {
            let Some(v) = vols.iter().find(|v| Name::parse(&v.name, &here).same(&n)) else { continue };
            if v.name.eq_ignore_ascii_case(from) || v.state == crate::volumes::State::Closed {
                continue;
            }
            if self.fs.drawer(&v.name, &p.drawer).ok().flatten().is_some() {
                return Ok(v.name.clone());
            }
        }
        Err("No backup volume is available.")
    }

    /// Start a backup increment of `volume` in the background; Err says
    /// why not.
    pub fn start_file_backup(&self, volume: &str, p: &crate::volumes::BackupParams) -> Result<(), &'static str> {
        if p.medium == crate::volumes::Medium::Floppy {
            return Err("No floppy drive can be found.");
        }
        let to = self.backup_volume(volume, p)?;
        if !p.user.is_empty() {
            let pw = self.prefix.sealer.open(&p.password).unwrap_or_default();
            let user = Name::parse(&p.user, &Name::parse(&self.name(), &Name::default()));
            if !self.chs.check_password(&user, &String::from_utf8_lossy(&pw)) {
                return Err("Invalid backup user name or password.");
            }
        }
        let flag = Arc::new(AtomicBool::new(false));
        {
            let mut running = self.backups.lock().unwrap_or_else(|p| p.into_inner());
            if running.contains_key(volume) {
                return Err("Backup is already running for this volume.");
            }
            running.insert(volume.to_string(), flag.clone());
        }
        let Some(me) = self.me.upgrade() else { return Err("Server is stopping.") };
        let (volume, drawer, epoch, cycle) = (volume.to_string(), p.drawer.clone(), p.epoch, p.cycle);
        std::thread::spawn(move || {
            let r = me.fs.back_up(&volume, &to, &drawer, epoch, cycle, &flag);
            me.backups.lock().unwrap_or_else(|p| p.into_inner()).remove(&volume);
            let (i, r) = r;
            me.log("File Service", &match r {
                Ok(()) => format!("Backup of {volume}: increment {} complete, {} files to {to}.", i.number, i.files),
                Err(crate::volumes::Stopped::Interrupted) => format!("Backup of {volume}: increment {} stopped, {} files to {to}.", i.number, i.files),
                Err(crate::volumes::Stopped::Failed(e)) => format!("Backup of {volume}: increment {} failed: {e}", i.number),
            });
        });
        Ok(())
    }

    /// The volumes whose backup is running.
    pub fn file_backups(&self) -> Vec<String> {
        let mut v: Vec<String> = self.backups.lock().unwrap_or_else(|p| p.into_inner()).keys().cloned().collect();
        v.sort();
        v
    }

    /// Stop Backup: ask a running backup to stop; false if none runs.
    pub fn stop_file_backup(&self, volume: &str) -> bool {
        self.backups.lock().unwrap_or_else(|p| p.into_inner()).get(volume).map(|f| f.store(true, Ordering::Relaxed)).is_some()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Write a line in the server log, unless its service's log has
    /// logging off (LogWatch's SetLogging); watchers of it are told.
    pub fn log(&self, source: &str, message: &str) {
        if self.logwatch.keeps(source) {
            self.prefix.log(source, message);
            self.logwatch.written();
        }
    }

    /// An entry of the profile, or its default.
    pub fn profile(&self, section: &str, entry: &str) -> String {
        let default = profile::find(section, entry).map_or("", |e| e.default);
        self.prefix.get_or(section, entry, default)
    }

    pub fn name(&self) -> String {
        self.profile(SERVER, "Server Name")
    }

    /// The server's domain and organization, from its name.
    pub fn domain(&self) -> (String, String) {
        let n = self.name();
        let mut p = n.split(':').skip(1);
        (p.next().unwrap_or("").to_string(), p.next().unwrap_or("").to_string())
    }

    /// A name as typed, with the server's domain and organization where
    /// it leaves them out.
    pub fn qualify(&self, name: &str) -> String {
        let (d, o) = self.domain();
        let mut parts: Vec<String> = name.split(':').map(|p| p.trim().to_string()).collect();
        if parts.len() < 2 {
            parts.push(d);
        }
        if parts.len() < 3 {
            parts.push(o);
        }
        parts.join(":")
    }

    /// Where workstations reach this server's Courier programs.
    /// The server's clock as an offset from host time (seconds), as the
    /// XNS services keep it.
    pub fn clock_offset(&self) -> i64 {
        crate::server_clock_offset(ClockOffset::parse(&self.profile(TIME, "Clock Offset")).unwrap_or_default())
    }

    pub fn courier_address(&self) -> crate::xns::idp::Addr {
        crate::xns::idp::Addr { net: self.network_number().to_be_bytes(), host: self.processor(), socket: crate::xns::COURIER_SOCKET }
    }

    pub fn network_number(&self) -> u32 {
        crate::exec::format::parse_number(&self.profile(SERVER, "Network Number")).map_or(1, |n| n as u32)
    }

    pub fn processor(&self) -> [u8; 6] {
        profile::parse_processor(&self.profile(SERVER, "Processor Number")).unwrap_or(crate::SERVER_MAC)
    }

    pub fn attachment(&self) -> String {
        match &self.lock().attachment {
            Attachment::Hub(h) => match h.stations().len() {
                1 => format!("Hosting NetHub at {} (1 station)", h.addr),
                n => format!("Hosting NetHub at {} ({n} stations)", h.addr),
            },
            Attachment::Joined(a) => format!("Joined NetHub at {a}"),
            Attachment::Adapter(d) => format!("Ethernet adapter {d}"),
            Attachment::Detached(why) => format!("Not attached: {why}"),
        }
    }

    /// The stations on the hub this server hosts.
    pub fn stations(&self) -> Option<Vec<net::hub::StationInfo>> {
        match &self.lock().attachment {
            Attachment::Hub(h) => Some(h.stations()),
            _ => None,
        }
    }

    // --- Services ---

    pub fn state(&self, s: Service) -> Option<Run> {
        self.lock().run.get(&s).copied()
    }

    /// The services that are run: their contexts are open.
    pub fn contexts(&self) -> Vec<Service> {
        self.lock().run.keys().copied().collect()
    }

    /// The services a server runs as it starts: the active ones that are
    /// installed.
    fn run_active(&self, st: &mut State) -> Vec<Service> {
        let v: Vec<Service> = self.prefix.active().into_iter().filter(|x| self.prefix.installed(*x)).collect();
        for svc in &v {
            self.starting(*svc);
            st.run.insert(*svc, Run::Started);
        }
        v
    }

    /// Whether the server was started at the interrupt before running
    /// services and is waiting for Proceed.
    pub fn held(&self) -> bool {
        self.lock().held
    }

    /// Proceed from the interrupt: run the active services (those not
    /// run already) and put them on the network; the services run.
    pub fn proceed(&self) -> Vec<Service> {
        let mut st = self.lock();
        st.held = false;
        let before: Vec<Service> = st.run.keys().copied().collect();
        let mut v = self.run_active(&mut st);
        v.retain(|x| !before.contains(x));
        self.put_on_network(&mut st);
        drop(st);
        self.log("Server", "Proceeded from the interrupt before running services.");
        v
    }

    /// Expunge a service that is not run: what it keeps is deleted (the
    /// Clearinghouse's domains when `domains`, the printers with their
    /// queues and fonts, the mailboxes, the RS-232-C ports with their
    /// Clearinghouse entries, the circuits), its profile entries go, it
    /// leaves the active list and is no longer installed.  The File
    /// Service, as on Services, keeps its volumes and drawers.
    pub fn expunge_service(&self, s: Service, domains: bool) -> Result<(), Refused> {
        if self.state(s).is_some() {
            return Err(Refused::AlreadyRun);
        }
        let r = (|| -> Result<(), crate::prefix::Error> {
            match s {
                Service::Clearinghouse if domains => {
                    for (org, domain) in self.chs.all_domains().unwrap_or_default() {
                        let _ = self.chs.delete_domain(&org, &domain);
                    }
                }
                Service::Print => {
                    for p in self.spool.printers()? {
                        self.spool.delete_printer(&p.name)?;
                    }
                }
                Service::Mail => {
                    for m in self.mail.mailboxes()? {
                        self.mail.delete_mailbox(&m)?;
                    }
                }
                Service::ExternalCommunication => {
                    for p in self.ecs.ports()? {
                        let _ = self.delete_port(&p.name);
                    }
                }
                Service::InternetworkRouting => {
                    for c in self.irs.circuits()? {
                        self.irs.delete(c.id)?;
                    }
                }
                _ => {}
            }
            for e in crate::prefix::profile::entries(s.name()) {
                self.prefix.remove(e.section, e.entry)?;
            }
            self.prefix.set_active(s, false)?;
            self.prefix.set_installed(s, false)
        })();
        match r {
            Ok(()) => {
                self.log("Server", &format!("{} expunged.", s.name()));
                Ok(())
            }
            Err(e) => {
                self.log("Server", &format!("{} not expunged: {e}", s.name()));
                Err(Refused::NotInstalled)
            }
        }
    }

    /// Let Stop Server stop this server: the program running it on its
    /// own (drongo) watches for the request.
    pub fn allow_stop(&self) {
        let mut st = self.stop.lock().unwrap_or_else(|p| p.into_inner());
        if *st == StopServer::NotHere {
            *st = StopServer::Allowed;
        }
    }

    /// Ask the server to stop; false if what runs it does not let it.
    pub fn request_stop(&self) -> bool {
        let mut st = self.stop.lock().unwrap_or_else(|p| p.into_inner());
        if *st == StopServer::NotHere {
            return false;
        }
        *st = StopServer::Requested;
        true
    }

    /// Whether Stop Server can stop this server.
    pub fn request_stop_allowed(&self) -> bool {
        *self.stop.lock().unwrap_or_else(|p| p.into_inner()) != StopServer::NotHere
    }

    pub fn stop_requested(&self) -> bool {
        *self.stop.lock().unwrap_or_else(|p| p.into_inner()) == StopServer::Requested
    }

    /// Register Server: verify the server's Clearinghouse entry (its
    /// object and address); if it is not right, register it again.  True
    /// if it was validated as it was.
    pub fn register_server(&self) -> bool {
        let me = Name::parse(&self.name(), &Name::default());
        let address = crate::xns::address_item(self.courier_address());
        let valid = self.chs.retrieve_item(&me, crate::chs::property::ADDRESS_LIST).is_ok_and(|(_, item)| item == address);
        if !valid {
            let mut st = self.lock();
            self.put_on_network(&mut st);
            drop(st);
            self.log("Server", "Server registered.");
        }
        valid
    }

    pub fn run_service(&self, s: Service) -> Result<(), Refused> {
        if !self.prefix.installed(s) {
            return Err(Refused::NotInstalled);
        }
        let mut st = self.lock();
        if st.run.contains_key(&s) {
            return Err(Refused::AlreadyRun);
        }
        self.starting(s);
        st.run.insert(s, Run::Started);
        self.put_on_network(&mut st);
        Ok(())
    }

    /// What a service does as it starts: the Boot Service reads its
    /// profile, the Internetwork Routing Service starts its autostarted
    /// circuits.
    fn starting(&self, s: Service) {
        match s {
            Service::Boot => {
                self.activate_boot_profile();
            }
            Service::InternetworkRouting => {
                self.irs.set_here(self.here(), &self.name());
                self.irs.start_service();
            }
            Service::ServerMonitor => self.sms.start_session(now_unix()),
            Service::Librarian => self.log("Librarian Service", "Starting Librarian Service"),
            Service::Adobe => self.log("Adobe Service", "Starting Adobe Service"),
            Service::InteractiveTerminal => {
                if let Some((name, description)) = self.its.name() {
                    let n = Name::parse(&name, &Name::default());
                    let _ = self.chs.set_item(&n, crate::chs::property::ADDRESS_LIST, &crate::xns::address_item(self.courier_address()));
                    let _ = self.chs.set_item(&n, crate::chs::property::INTERACTIVE_TERMINAL_SERVICE, &crate::chs::string_item(&description));
                }
                let (users, pages) = self.its.resources();
                self.log("Interactive Terminal Service", &format!("ITS: This Interactive Terminal Service is configured for {users} users and {pages} file pages per user."));
                self.log("Interactive Terminal Service", "ITS: Interactive Terminal Service is started.");
            }
            Service::RemoteBatch => self.rbs_starting(),
            Service::ExternalCommunication => {
                if let Some(me) = self.me.upgrade() {
                    crate::greeter::listen(&me);
                }
            }
            Service::Print => {
                // A Formatting Print Service asks its Target Print Service
                // for its paper handling as it starts.
                let spool = self.spool.clone();
                std::thread::spawn(move || {
                    for p in spool.printers().unwrap_or_default() {
                        let _ = spool.query_target(&p.name);
                    }
                });
            }
            Service::Mail => {
                if let Some(me) = self.me.upgrade() {
                    crate::mail::gateway::listen(&me);
                }
            }
            Service::CommunicationsMonitoring => {
                // Logging never starts by itself, even after a restart.
                if let Some((name, description)) = self.cms.name() {
                    let _ = crate::exec::cms::register(self, &Name::parse(&name, &Name::default()), &description);
                }
                self.log(crate::cms::SOURCE, "CMS: Communications Monitoring Service is started.");
            }
            Service::Gateway => {
                if let (Some((name, description)), Some(me)) = (self.gws.name(), self.me.upgrade()) {
                    let _ = crate::exec::gws::register(self, &Name::parse(&name, &Name::default()), &description);
                    self.gws.start(&me);
                }
            }
            _ => {}
        }
    }

    /// What a service does as it stops: the Internetwork Routing Service
    /// stops its circuits.
    fn stopping(&self, s: Service) {
        if s == Service::InternetworkRouting {
            self.irs.stop_service();
        }
        if s == Service::InteractiveTerminal {
            self.its.end_all();
        }
        if s == Service::Gateway {
            self.gws.stop(false);
        }
        if s == Service::Mail {
            crate::mail::gateway::stop_listening(&self.mail);
        }
        if s == Service::CommunicationsMonitoring {
            self.cms.stop_logging();
            self.log(crate::cms::SOURCE, "Communications Monitoring Service is stopped.");
        }
        if s == Service::ExternalCommunication {
            self.ecs.stop_listening();
        }
        if s == Service::RemoteBatch {
            // The worker takes the server's lock: it is not waited for.
            self.rbs.end(false);
            self.log("Remote Batch Service", "RBS: Remote Batch Service is stopped.");
        }
    }

    /// The Remote Batch Service starts by itself (not from an Executive,
    /// which asks): its entry registered again, and the default partner
    /// (or the only one) run with; otherwise it is idle.
    fn rbs_starting(&self) {
        let log = |m: &str| self.log("Remote Batch Service", m);
        self.rbs.starting(now_unix());
        let Some((name, description)) = self.rbs.name() else {
            log("RBS: Remote Batch Service needs profile information.");
            return log("RBS: Remote Batch Service is idle.");
        };
        let _ = crate::exec::rbs::register(self, &Name::parse(&name, &Name::default()), &description);
        let partners = self.rbs.partners();
        let pick = partners.iter().find(|p| p.default_option).or(if partners.len() == 1 { partners.first() } else { None });
        match (self.rbs.port(), pick, self.me.upgrade()) {
            (Some(_), Some(p), Some(me)) => {
                log(&format!("Communication partner: {}", p.name));
                self.rbs.begin(me, p.clone());
                log("RBS: Remote Batch Service is started.");
            }
            _ => log("RBS: Remote Batch Service is idle."),
        }
    }

    /// The server's XNS network and processor numbers.
    pub fn here(&self) -> crate::xns::idp::Here {
        crate::xns::idp::Here { net: self.network_number().to_be_bytes(), host: self.processor() }
    }

    /// Turn a service off for good: stop it, close its context (it is no
    /// longer run, and its sockets are released) and take it off the
    /// active list, so it stays off when the server starts again.
    pub fn disable_service(&self, s: Service) -> Result<(), crate::prefix::Error> {
        self.prefix.set_active(s, false)?;
        let mut st = self.lock();
        if st.run.remove(&s) == Some(Run::Started) {
            self.stopping(s);
        }
        self.put_on_network(&mut st);
        drop(st);
        self.log("Server", &format!("{} disabled.", s.name()));
        Ok(())
    }

    /// Turn a service back on: put it on the active list and run it.
    pub fn enable_service(&self, s: Service) -> Result<(), crate::prefix::Error> {
        self.prefix.set_active(s, true)?;
        let _ = self.run_service(s);
        let _ = self.start_service(s);
        self.log("Server", &format!("{} enabled.", s.name()));
        Ok(())
    }

    pub fn start_service(&self, s: Service) -> Result<(), Refused> {
        self.set_run(s, Run::Started)
    }

    pub fn stop_service(&self, s: Service) -> Result<(), Refused> {
        self.set_run(s, Run::Stopped)
    }

    fn set_run(&self, s: Service, to: Run) -> Result<(), Refused> {
        let mut st = self.lock();
        match st.run.get(&s) {
            None => return Err(Refused::NotRun),
            Some(r) if *r == to => return Err(if to == Run::Started { Refused::AlreadyStarted } else { Refused::AlreadyStopped }),
            Some(_) => {}
        }
        match to {
            Run::Started => self.starting(s),
            Run::Stopped => self.stopping(s),
        }
        st.run.insert(s, to);
        self.put_on_network(&mut st);
        Ok(())
    }

    /// Read the Boot Service's profile, after giving entries from before
    /// boot files were on the File Service their paths there.
    fn activate_boot_profile(&self) {
        let profile = crate::boot_service::PROFILE_FILE;
        let log = |m: &str| self.log("Boot Service", m);
        self.boot.find_old_names(profile, &self.fs.shares(), &log);
        self.boot.activate(profile, &log);
    }

    /// Read the Boot Service's profile again, if the service runs, so a
    /// changed profile or new boot file is served at once.
    pub fn reload_boot_profile(&self) {
        if self.state(Service::Boot) == Some(Run::Started) {
            self.activate_boot_profile();
            self.refresh_services();
        }
    }

    /// Put the services back on the network as they are configured now
    /// (after a volume or drawer changes), on the same attachment.
    pub fn refresh_services(&self) {
        let mut st = self.lock();
        self.put_on_network(&mut st);
    }

    /// Take up profile changes: the network attachment if it changed, and
    /// a fresh set of services.
    pub fn reconfigure(&self) {
        let mut st = self.lock();
        let unchanged = st.attached_with == self.network_settings() && !matches!(st.attachment, Attachment::Detached(_));
        if !unchanged {
            if let Some(mut a) = st.attached.take() {
                a.stop.store(true, Ordering::Relaxed);
                if let Some(t) = a.thread.take() {
                    let _ = t.join();
                }
            }
            st.attachment = self.attach_network();
            st.attached_with = self.network_settings();
        }
        self.put_on_network(&mut st);
    }

    /// The profile entries an attachment is made from.
    fn network_settings(&self) -> [String; 3] {
        ["Attachment", "NetHub Address", "Ethernet Adapter"].map(|e| self.profile(NETWORK, e))
    }

    fn attach_network(&self) -> Attachment {
        let how = self.profile(NETWORK, "Attachment");
        let addr = self.profile(NETWORK, "NetHub Address");
        let r = match how.as_str() {
            "Join NetHub" => Ok(Attachment::Joined(addr.clone())),
            "Ethernet Adapter" => {
                let d = self.profile(NETWORK, "Ethernet Adapter");
                net::pcap::available().map(|()| Attachment::Adapter(d))
            }
            _ => Hub::serve(&addr, None).map(Attachment::Hub).map_err(|e| e.to_string()),
        };
        r.unwrap_or_else(|e| {
            self.log("Network", &format!("{how} at {addr}: {e}"));
            Attachment::Detached(e)
        })
    }

    fn port(&self, a: &Attachment) -> Result<Port, String> {
        match a {
            Attachment::Hub(h) => Ok(h.attach("Drongo")),
            Attachment::Joined(addr) => net::hub::join(addr).map_err(|e| e.to_string()),
            Attachment::Adapter(d) => net::pcap::port(d, self.processor()),
            Attachment::Detached(why) => Err(why.clone()),
        }
    }

    /// Put a workstation (10 Mb Ethernet, address `local`) on the network
    /// the services are on, named `name` in List Stations.  On a NetHub
    /// Drongo hosts it is a station in this process; on a NetHub Drongo
    /// joins it is a station of its own; an Ethernet adapter can't be shared.
    pub fn attach(&self, name: &str, local: [u8; 6]) -> Result<net::Station, String> {
        let st = self.lock();
        match &st.attachment {
            Attachment::Hub(h) => Ok(net::Station::new(h.attach(name), local)),
            Attachment::Joined(addr) => net::hub::join(addr).map(|p| net::Station::new(p, local)).map_err(|e| e.to_string()),
            Attachment::Adapter(d) => Err(format!("the services are on Ethernet adapter {d}: attach the workstation to that adapter")),
            Attachment::Detached(why) => Err(why.clone()),
        }
    }

    /// Generation counter bumped whenever `put_on_network` runs.
    pub(crate) fn services_gen(&self) -> u64 {
        self.services_gen.load(Ordering::Acquire)
    }

    /// Current 3 Mb Pup configuration (network number, services, clock offset).
    pub(crate) fn pup3_config(&self) -> (u8, Services, i64) {
        let services = self.services(&self.lock().run);
        let offset = crate::server_clock_offset(services.time_offset);
        let net = services.pup_net;
        (net, services, offset)
    }

    /// The started services on a 3 Mb Ethernet of their own, for an Alto,
    /// Dolphin or Dorado: Pup frames in words, host numbers in word 0.
    /// Automatically picks up service, volume, boot and profile changes
    /// made on this server after the machine attached.
    pub fn attach3(&self) -> crate::Pup3 {
        crate::Pup3::live(self.me.clone())
    }

    /// Replace the services on the network with those started now.
    fn put_on_network(&self, st: &mut State) {
        self.services_gen.fetch_add(1, Ordering::Release);
        if let Some(mut a) = st.attached.take() {
            a.stop.store(true, Ordering::Relaxed);
            if let Some(t) = a.thread.take() {
                let _ = t.join();
            }
        }
        let services = self.services(&st.run);
        if !services.any() {
            return;
        }
        match self.port(&st.attachment) {
            Ok(port) => {
                let offset = crate::server_clock_offset(services.time_offset);
                let link = crate::LocalLink::shared(services, offset);
                let stop = Arc::new(AtomicBool::new(false));
                let thread = net::run_services(link, port, stop.clone());
                st.attached = Some(Attached { stop, thread: Some(thread) });
            }
            Err(e) => self.log("Network", &format!("services not on the network: {e}")),
        }
    }

    /// The Pup network number of the server's Ethernet.
    pub fn pup_network(&self) -> u8 {
        self.profile(PUP, "Pup Network Number").parse().unwrap_or(crate::PUP_NET)
    }

    /// What the started services offer, from the profile and the prefix.
    fn services(&self, run: &BTreeMap<Service, Run>) -> Services {
        let on = |s: Service| run.get(&s) == Some(&Run::Started);
        let pup = on(Service::Pup);
        let (domain, organization) = self.domain();
        let server = self.name().split(':').next().unwrap_or("Drongo").to_string();
        Services {
            pup_boot: on(Service::Boot) && pup,
            xns_boot: on(Service::Boot),
            boot_files: if on(Service::Boot) { self.boot.files() } else { Vec::new() },
            boot_dir: None,
            file_server: on(Service::File) && pup,
            xns_filing: on(Service::File),
            shares: self.volumes(),
            pup_time: on(Service::Time) && pup,
            xns_time: on(Service::Time),
            time_offset: ClockOffset::parse(&self.profile(TIME, "Clock Offset")).unwrap_or_default(),
            zone: Some(crate::time::Zone {
                east_minutes: crate::time::Zone::parse(&self.profile(TIME, "Time Zone")).unwrap_or(0),
                dst_start: self.profile(TIME, "Daylight Savings Start").parse().unwrap_or(0),
                dst_end: self.profile(TIME, "Daylight Savings End").parse().unwrap_or(0),
            }),
            grapevine: on(Service::Clearinghouse) && pup,
            clearinghouse: on(Service::Clearinghouse),
            xns_domain: domain,
            xns_organization: organization,
            accounts: Vec::<Account>::new(),
            client_name: self.profile(PUP, "Client Name"),
            directory: Some(self.chs.clone()),
            server_object: server.clone(),
            server_description: self.profile(SERVER, "Server Description"),
            online_volumes: self.fs.volumes().unwrap_or_default().into_iter().filter(|v| v.state == crate::volumes::State::Online).map(|v| v.name).collect(),
            drawer_policy: self.fs.policy(),
            filing_activity: Some(self.filing_activity.clone()),
            traces: Some(self.traces.clone()),
            ethernet: Some(self.ethernet.clone()),
            client: Some(self.client.clone()),
            directory_counters: Some(self.directory_counters.clone()),
            spooler: on(Service::Print).then(|| self.spool.clone()),
            mail: on(Service::Mail).then(|| self.mail.clone()),
            librarian: on(Service::Librarian).then(|| self.librarian.clone()),
            adobe: on(Service::Adobe).then(|| self.adobe.clone()),
            boot_stats: Some(self.boot.stats.clone()),
            started: self.started,
            gateway: Some(Arc::new(Gateway(self.me.clone()))),
            events: Some(Arc::new(Events(self.me.clone()))),
            esr: Some(self.esr.clone()),
            netmgt: Some(Arc::new(NetMgt(self.me.clone()))),
            logwatch: Some(crate::xns::logwatch::Served { watchers: self.logwatch.clone(), host: Arc::new(LogWatch(self.me.clone())) }),
            external_communication: on(Service::ExternalCommunication),
            interactive_terminal: on(Service::InteractiveTerminal) && self.its.name().is_none(),
            router: on(Service::InternetworkRouting).then(|| {
                self.irs.set_here(self.here(), &self.name());
                self.irs.clone() as Arc<dyn crate::services::Router>
            }),
            here: self.here(),
            pup_net: self.pup_network(),
            pup,
            logger: Some({
                let me = self.me.clone();
                Arc::new(move |source: &str, message: &str| {
                    if let Some(s) = me.upgrade() {
                        s.log(source, message);
                    }
                })
            }),
        }
    }

    /// Keep an RS-232-C port's configuration (replacing the port named
    /// `was`) and its Clearinghouse entry: rs232CPort (its description),
    /// the RS232CData record and the server's address.  A renamed port's
    /// old entry goes.  The outer error is the configuration's, the inner
    /// one the Clearinghouse's.
    pub fn put_port(&self, was: Option<&str>, p: &crate::ecs::Port) -> Result<crate::chs::Result<()>, crate::prefix::Error> {
        self.ecs.put(was, p)?;
        if let Some(w) = was.filter(|w| !w.eq_ignore_ascii_case(&p.name)) {
            let _ = self.chs.delete_object(&Name::parse(w, &Name::default()));
        }
        let n = Name::parse(&p.name, &Name::default());
        let db = &self.chs;
        Ok((|| {
            db.create_organization(&n.organization)?;
            db.create_domain(&n.organization, &n.domain)?;
            if db.distinguished(&n).is_none() {
                db.create_object(&n)?;
            }
            db.set_item(&n, crate::chs::property::RS232C_PORT, &crate::chs::string_item(&p.description))?;
            db.set_item(&n, crate::chs::property::RS232C_DATA, &crate::ecs::data_item(p))?;
            db.set_item(&n, crate::chs::property::ADDRESS_LIST, &crate::xns::address_item(self.courier_address()))?;
            Ok(())
        })())
    }

    /// Keep a Communication Interface Unit and register it in the
    /// Clearinghouse (communicationsInterfaceUnit, and its own address:
    /// this network and its processor number).
    pub fn put_ciu(&self, was: Option<&str>, c: &crate::ecs::Ciu) -> Result<crate::chs::Result<()>, crate::prefix::Error> {
        self.ecs.put_ciu(was, c)?;
        if let Some(w) = was.filter(|w| !w.eq_ignore_ascii_case(&c.name)) {
            let _ = self.chs.delete_object(&Name::parse(w, &Name::default()));
        }
        let n = Name::parse(&c.name, &Name::default());
        let host = crate::prefix::profile::parse_processor(&c.processor).unwrap_or([0; 6]);
        let at = crate::xns::idp::Addr { net: self.here().net, host, socket: 0 };
        let db = &self.chs;
        Ok((|| {
            db.create_organization(&n.organization)?;
            db.create_domain(&n.organization, &n.domain)?;
            if db.distinguished(&n).is_none() {
                db.create_object(&n)?;
            }
            db.set_item(&n, crate::chs::property::COMMUNICATIONS_INTERFACE_UNIT, &crate::chs::string_item(&c.description))?;
            db.set_item(&n, crate::chs::property::ADDRESS_LIST, &crate::xns::address_item(at))?;
            Ok(())
        })())
    }

    /// Delete a port and its Clearinghouse entry; the error is the
    /// Clearinghouse's, when the entry stays.
    pub fn delete_port(&self, name: &str) -> crate::chs::Result<()> {
        let r = self.chs.delete_object(&Name::parse(name, &Name::default())).map(|_| ());
        let _ = self.ecs.delete(name);
        r
    }

    /// What the started services offer now.
    /// The host folder of a file drawer of one of this server's own file
    /// services (volumes), as a backup names it: or why not.
    pub fn drawer_path(&self, file_service: &str, drawer: &str) -> Result<std::path::PathBuf, &'static str> {
        let wanted = Name::parse(&self.qualify(file_service), &Name::default());
        let here = Name::parse(&self.name(), &Name::default());
        let vols = self.fs.volumes().unwrap_or_default();
        let v = vols.iter().find(|v| {
            let n = Name::parse(&self.qualify(&v.name), &here);
            n.object.eq_ignore_ascii_case(&wanted.object) && n.domain.eq_ignore_ascii_case(&wanted.domain) && n.organization.eq_ignore_ascii_case(&wanted.organization)
        });
        let Some(v) = v else {
            return Err(if self.chs.lookup(&wanted).is_ok() { "Cannot contact File Service." } else { "No such File Service in Clearinghouse." });
        };
        match self.fs.drawer(&v.name, drawer) {
            Ok(Some(_)) => Ok(self.fs.drawer_dir(&v.name, drawer)),
            _ => Err("File drawer not found."),
        }
    }

    pub fn services_now(&self) -> Services {
        let run = self.lock().run.clone();
        self.services(&run)
    }

    /// The File Service volumes: each folder in the prefix's `fs/`.
    fn volumes(&self) -> Vec<Share> {
        self.fs.shares()
    }

    // --- Logon ---

    /// Whether no administrator exists yet: every command is open.
    pub fn genesis(&self) -> bool {
        self.chs.genesis()
    }

    /// Check a name and password against the Clearinghouse; the user is
    /// a System Administrator if they administer the server's domain.
    pub fn logon(&self, name: &str, password: &str) -> Result<User, &'static str> {
        let typed = Name::parse(&self.qualify(name), &Name::default());
        let Some(n) = self.chs.distinguished(&typed) else { return Err("Invalid name and password.") };
        if !self.chs.check_password(&n, password) {
            return Err("Invalid name and password.");
        }
        let (d, o) = self.domain();
        Ok(User { name: n.to_string(), admin: self.chs.administers(&n, &o, &d), key: Some(crate::xns::authentication::hash(password)) })
    }

    // --- Executives ---

    pub fn executive_opened(&self, host: String) -> Arc<ExecInfo> {
        let now = now_unix();
        let info = Arc::new(ExecInfo { host, created: now, last: AtomicI64::new(now), user: Mutex::new(None), enabled: AtomicBool::new(false), users: Mutex::default(), ended: AtomicI64::new(0) });
        let mut v = self.execs.lock().unwrap_or_else(|p| p.into_inner());
        // The oldest closed ones go first; open ones stay.
        while v.len() >= MAX_SESSIONS {
            let Some(i) = v.iter().position(|e| e.ended().is_some()) else { break };
            v.remove(i);
        }
        v.push_back(info.clone());
        info
    }

    /// The open Executives.
    pub fn executives(&self) -> Vec<Arc<ExecInfo>> {
        self.execs.lock().unwrap_or_else(|p| p.into_inner()).iter().filter(|e| e.ended().is_none()).cloned().collect()
    }

    /// Every Executive opened since the server started (the latest
    /// MAX_SESSIONS), open or closed.
    pub fn executive_sessions(&self) -> Vec<Arc<ExecInfo>> {
        self.execs.lock().unwrap_or_else(|p| p.into_inner()).iter().cloned().collect()
    }

    /// Listen for remote Executives at the profile's Executive Address.
    pub fn serve_executives(self: &Arc<Self>) -> io::Result<std::net::SocketAddr> {
        let addr = self.profile(SERVER, "Executive Address");
        let l = std::net::TcpListener::bind(&addr)?;
        let local = l.local_addr()?;
        let me = self.clone();
        std::thread::Builder::new().name("executive listener".into()).spawn(move || {
            for conn in l.incoming().flatten() {
                let me = me.clone();
                let _ = std::thread::Builder::new().name("executive".into()).spawn(move || me.remote_executive(conn));
            }
        })?;
        Ok(local)
    }

    /// Listen for terminals at the profile's ITS Address; each is the
    /// Interactive Terminal Service while it is started.
    pub fn serve_its(self: &Arc<Self>) -> io::Result<std::net::SocketAddr> {
        let addr = self.profile(SERVER, "ITS Address");
        let l = std::net::TcpListener::bind(&addr)?;
        let local = l.local_addr()?;
        let me = self.clone();
        std::thread::Builder::new().name("its listener".into()).spawn(move || {
            for conn in l.incoming().flatten() {
                let me = me.clone();
                let _ = std::thread::Builder::new().name("its".into()).spawn(move || {
                    let Ok(mut t) = crate::exec::term::Telnet::new(conn) else { return };
                    if me.state(Service::InteractiveTerminal) != Some(Run::Started) {
                        use crate::exec::term::Term;
                        let _ = t.put("Interactive Terminal Service not available.\n");
                        return;
                    }
                    crate::its::run(me, &mut t);
                });
            }
        })?;
        Ok(local)
    }

    fn remote_executive(self: Arc<Self>, conn: std::net::TcpStream) {
        let host = conn.peer_addr().map(|a| a.to_string()).unwrap_or_default();
        let Ok(mut t) = crate::exec::term::Telnet::new(conn) else { return };
        use crate::exec::term::Term;
        if let Err(why) = self.remote_room() {
            let _ = t.put(&why);
            return;
        }
        let _ = t.put(&self.herald());
        let mut s = crate::exec::Session::new(self.clone(), &mut t, host, true);
        s.run();
    }

    /// Whether another remote Executive may start, or the message
    /// refusing it.
    pub(crate) fn remote_room(&self) -> Result<(), String> {
        let limit = crate::exec::format::parse_number(&self.profile(SERVER, "Number of Remote Execs")).unwrap_or(0) as usize;
        let remote = self.executives().len().saturating_sub(self.local_executives());
        if remote >= limit {
            return Err(format!("Maximum allowable limit of remote connections exhausted: {limit}\n"));
        }
        Ok(())
    }

    fn local_executives(&self) -> usize {
        self.executives().iter().filter(|e| e.host == LOCAL).count()
    }

    /// The lines a new Executive starts with.
    pub fn herald(&self) -> String {
        format!("{}\nServer Name: {}\n", version(), self.name())
    }
}

/// Where GAP sessions go: the Services Executive for Remote System
/// Administration.
struct Gateway(Weak<Server>);

/// Where messages and event reports from other machines go: the server
/// log, and the Server Monitor.
struct Events(Weak<Server>);

impl crate::xns::Events for Events {
    fn message(&self, from: Option<crate::xns::idp::Addr>, text: &str, sender: Option<&Name>) {
        if let Some(s) = self.0.upgrade() {
            s.log("Asynchronous Messages", &crate::xns::asyn::log_line(from, text, sender));
        }
    }

    fn event_notice(&self, from: Option<crate::xns::idp::Addr>, source: &Name, line: &str, short: &str) -> bool {
        self.0.upgrade().is_some_and(|s| s.notify_monitor_event(from, source, line, short))
    }
}

/// The server log as LogWatch reads and writes it, and the watchers'
/// callbacks from this server's own connections.
struct LogWatch(Weak<Server>);

impl LogWatch {
    fn lines(&self, sql: &str, params: impl rusqlite::Params) -> Option<Vec<crate::xns::logwatch::Line>> {
        let s = self.0.upgrade()?;
        let c = s.prefix.config.lock();
        let mut q = c.prepare(sql).ok()?;
        let rows = q.query_map(params, |r| Ok(crate::xns::logwatch::Line { id: r.get(0)?, time: r.get(1)?, source: r.get(2)?, message: r.get(3)? })).ok()?;
        Some(rows.flatten().collect())
    }
}

impl crate::xns::logwatch::Host for LogWatch {
    fn lines_after(&self, after: i64, limit: usize) -> Option<Vec<crate::xns::logwatch::Line>> {
        self.lines("SELECT id, time, source, message FROM log WHERE id > ?1 ORDER BY id LIMIT ?2", rusqlite::params![after, limit as i64])
    }

    fn last_id(&self) -> i64 {
        self.0.upgrade().and_then(|s| s.prefix.config.lock().query_row("SELECT COALESCE(MAX(id), 0) FROM log", [], |r| r.get(0)).ok()).unwrap_or(0)
    }

    fn newest(&self, source: &str, limit: usize) -> Vec<crate::xns::logwatch::Line> {
        let mut v = self.lines("SELECT id, time, source, message FROM log WHERE source = ?1 ORDER BY id DESC LIMIT ?2", rusqlite::params![source, limit as i64]).unwrap_or_default();
        v.reverse();
        v
    }

    fn log(&self, source: &str, message: &str) {
        if let Some(s) = self.0.upgrade() {
            s.log(source, message);
        }
    }

    fn utc_offset(&self) -> i64 {
        crate::time::host_utc_offset()
    }

    fn call_back(&self, to: crate::xns::idp::Addr, args: &[u8]) -> Result<bool, crate::xns::logwatch::CallFailed> {
        let s = self.0.upgrade().ok_or(crate::xns::logwatch::CallFailed)?;
        crate::xns::logwatch::call_watcher(&s.client, to, args)
    }

    fn start(&self, sender: crate::xns::logwatch::Sender) {
        std::thread::spawn(move || sender.run());
    }
}

/// The server as Network Management reads it (procedures 18 and 21-24).
struct NetMgt(Weak<Server>);

impl crate::xns::netmgt::Host for NetMgt {
    /// The text goes to the server log, which Show Server Log shows.
    fn console(&self, text: &str) {
        if let Some(s) = self.0.upgrade() {
            s.log("Network Management", text);
        }
    }

    fn executives(&self) -> Vec<Option<String>> {
        self.0.upgrade().map_or_else(Vec::new, |s| s.executives().iter().map(|e| e.user().map(|(u, _)| u.name)).collect())
    }

    fn services(&self) -> Vec<(&'static str, bool)> {
        self.0.upgrade().map_or_else(Vec::new, |s| s.lock().run.iter().map(|(svc, run)| (svc.name(), *run == Run::Started)).collect())
    }

    /// Services has one Executive at its console; Drongo's are local and
    /// remote alike, so the user of the local one is given, or else of
    /// the first open one someone is logged on to.
    fn logged_on(&self) -> Option<String> {
        let s = self.0.upgrade()?;
        let open = s.executives();
        let user = |e: &Arc<ExecInfo>| e.user().map(|(u, _)| u.name);
        open.iter().filter(|e| e.host == LOCAL).find_map(user).or_else(|| open.iter().find_map(user))
    }
}

impl crate::xns::gap::Gateway for Gateway {
    fn refused(&self, asked: &str, why: Refusal) {
        if let Some(server) = self.0.upgrade() {
            server.log("Server", &format!("A remote terminal session was refused ({}): it asked for {asked}.", why.name()));
        }
    }

    fn open(&self, gate: Gate, from: &str) -> Result<Terminal, Refusal> {
        let server = self.0.upgrade().ok_or(Refusal::ServiceNotFound)?;
        match gate {
            Gate::Executive => {
                server.remote_room().map_err(|_| Refusal::ServiceTooBusy)?;
                let (keys, key_rx) = std::sync::mpsc::channel();
                let (out_tx, output) = std::sync::mpsc::channel();
                let from = from.to_string();
                std::thread::Builder::new()
                    .name("gap executive".into())
                    .spawn(move || {
                        let mut t = crate::exec::term::Channels { keys: key_rx, out: out_tx };
                        use crate::exec::term::Term;
                        let _ = t.put(&server.herald());
                        crate::exec::Session::new(server.clone(), &mut t, from, true).run();
                    })
                    .map_err(|_| Refusal::ServiceTooBusy)?;
                Ok(Terminal::bytes(keys, output))
            }
            Gate::Its => {
                if server.state(crate::catalog::Service::InteractiveTerminal) != Some(Run::Started) {
                    return Err(Refusal::ServiceNotFound);
                }
                let (keys, key_rx) = std::sync::mpsc::channel();
                let (out_tx, output) = std::sync::mpsc::channel();
                server.log("Interactive Terminal Service", &format!("{from} connected"));
                std::thread::Builder::new()
                    .name("gap its".into())
                    .spawn(move || {
                        let mut t = crate::exec::term::Channels { keys: key_rx, out: out_tx };
                        crate::its::run(server, &mut t);
                    })
                    .map_err(|_| Refusal::ServiceTooBusy)?;
                Ok(Terminal::bytes(keys, output))
            }
            Gate::Line(n) => {
                if server.state(crate::catalog::Service::ExternalCommunication) != Some(Run::Started) {
                    return Err(Refusal::TransmissionMediumUnavailable);
                }
                let port = server.ecs.by_line(n).ok().flatten().filter(|p| p.emulation() && !p.host.is_empty()).ok_or(Refusal::NoCommunicationHardware)?;
                let stats = server.ecs.statistics(n);
                if stats.in_use.swap(1, std::sync::atomic::Ordering::Relaxed) != 0 {
                    stats.denied.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    return Err(Refusal::TerminalAddressInUse);
                }
                stats.begin(from, crate::time::DateTime::now().unix_seconds());
                let (keys, key_rx) = std::sync::mpsc::channel();
                let (out_tx, output) = std::sync::mpsc::channel();
                server.log("External Communication Service", &format!("{from} connected through {}", port.name));
                std::thread::Builder::new()
                    .name("rs232c line".into())
                    .spawn(move || {
                        crate::ecs::bridge(port.host, key_rx, out_tx, stats.clone(), crate::cms::Tap::new(server.cms.clone(), n));
                        stats.end(crate::time::DateTime::now().unix_seconds());
                        stats.in_use.store(0, std::sync::atomic::Ordering::Relaxed);
                    })
                    .map_err(|_| Refusal::ServiceTooBusy)?;
                Ok(Terminal::bytes(keys, output))
            }
            Gate::Device { controller, address } => server.open_device(&controller, address, from),
        }
    }
}

impl Server {
    /// A session with a device of an emulated controller: an IBM 3270
    /// host's terminal or printer, through its TN3270 server.
    fn open_device(self: &Arc<Server>, controller: &str, address: u16, from: &str) -> Result<Terminal, Refusal> {
        use crate::ecs::hosts::Family;
        if self.state(crate::catalog::Service::ExternalCommunication) != Some(Run::Started) {
            return Err(Refusal::TransmissionMediumUnavailable);
        }
        let host = self.ecs.any_host(&self.qualify(controller)).ok().flatten().ok_or(Refusal::ControllerDoesNotExist)?;
        if !self.ecs.emulating(host.family) {
            return Err(Refusal::TransmissionMediumUnavailable);
        }
        // Only an IBM 3270 host has a way out (its TN3270 server).
        if host.family != Family::Ibm3270 || host.address.is_empty() {
            return Err(Refusal::NoCommunicationHardware);
        }
        let (c, port) = self.ecs.device(&host, address).ok_or(Refusal::TerminalAddressInvalid)?;
        let group = host.controllers[c].group(port);
        if !group.is_empty() {
            let who = Name::parse(from, &Name::default());
            let allowed = self.chs.is_member(&Name::parse(&self.qualify(group), &Name::default()), crate::chs::property::MEMBERS, crate::chs::property::MEMBERS, &who).is_ok_and(|(is, _)| is);
            if !allowed {
                return Err(Refusal::UserNotAuthorized);
            }
        }
        let line = self.ecs.port(&host.port).ok().flatten().map_or(0, |p| p.line);
        let sessions = self.ecs.sessions(host.family);
        let stop = sessions.take(&host.name, address, from, crate::time::DateTime::now().unix_seconds()).ok_or(Refusal::TerminalAddressInUse)?;
        let (keys, records) = std::sync::mpsc::channel();
        let (out_tx, output) = std::sync::mpsc::channel();
        self.log("External Communication Service", &format!("{from} connected to {} device {address}", host.name));
        let server = self.clone();
        std::thread::Builder::new()
            .name("3270 device".into())
            .spawn(move || {
                let stats = server.ecs.statistics(line);
                crate::ecs::tn3270::bridge(&host.address, records, out_tx, stop, stats, crate::cms::Tap::new(server.cms.clone(), line));
                server.ecs.sessions(host.family).give_back(&host.name, address, crate::time::DateTime::now().unix_seconds());
            })
            .map_err(|_| Refusal::ServiceTooBusy)?;
        Ok(Terminal { keys: crate::xns::gap::Keys::Records(keys), output })
    }
}

/// How the local console's Executive is named in List Executives.
pub const LOCAL: &str = "Local";

pub fn version() -> String {
    format!("Drongo Network Services. Version {}", env!("CARGO_PKG_VERSION"))
}

#[cfg(test)]
mod tests;
