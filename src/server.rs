//! A running Drongo server: its prefix, its Ethernet attachment, the
//! services it runs and the Executives open on it.
//!
//! A service is run (loaded) or not; a run service is started (answering
//! the network) or stopped.  The services on the active list run when the
//! server starts.  Every change of what answers, or of the profile entries
//! the services read, puts a fresh set of services on the network.

pub mod file_backups;
pub mod parc_mirror;
pub mod peers;
mod replicas;

use crate::catalog::Service;
use crate::chs::system::Member;
use crate::chs::{Database, Name};
use crate::exec::User;
use crate::net::{self, hub::Hub, Port};
use crate::prefix::profile::{self, NETWORK, PUP, SERVER, TIME};
use crate::prefix::Prefix;
use crate::xns::gap::{Caller, Gate, Refusal, Terminal};
use crate::services::{Account, Services};
use crate::store::{now_unix, Share};
use crate::time::ClockOffset;
use crate::web::door::Door;
use std::collections::BTreeMap;
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::thread::JoinHandle;

/// The most Executive sessions remembered.
const MAX_SESSIONS: usize = 256;
/// The most users remembered for one session.
const MAX_SESSION_USERS: usize = 64;

/// The properties that say what a Clearinghouse object is.
const KINDS: std::ops::RangeInclusive<u32> = 10000..=19999;
/// How long a shutdown waits for running backups, restores and Database
/// Maintenance to stop.
const BACKUP_END: std::time::Duration = std::time::Duration::from_secs(10);

/// A run service's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Started,
    Stopped,
}

/// What Register Server found or did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Registration {
    Validated,
    Registered,
    /// The server's name is an alias of another object.
    Alias,
    /// The server's name is another object's.
    InUse,
}

/// How the server is on its Ethernet.
pub enum Attachment {
    /// It hosts a NetHub; emulators and other servers join it.
    Hub(Arc<Hub>),
    /// It joined the NetHub at this address.
    Joined(String),
    /// A host Ethernet adapter, and why it could not be used when the
    /// services last tried.
    Adapter { device: net::pcap::Device, refused: Option<String> },
    /// Not on any network (the attachment could not be made).
    Detached(String),
}

/// The services on the network, while they are.
struct Attached {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Attached {
    /// Take the services off the network and wait until they are.
    fn end(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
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
    /// The PC File Service's name, sessions and net shares (`pcfs/`).
    pub pcfs: crate::pcfs::Store,
    /// The Communications Monitoring Service's name, monitoring profile and
    /// working logs (`cms/`).
    pub cms: Arc<crate::cms::Store>,
    /// The File Service's connections and statistics (Show Activity,
    /// Show Statistics).
    /// The Librarian Service's databases.
    pub librarian: Arc<crate::librarian::Store>,
    /// The Adobe Service's AR systems (`adobe/`).
    pub adobe: Arc<crate::adobe::Store>,
    /// The web client's appearance and its people's preferences (`web/`).
    pub web: crate::client::store::Store,
    /// The files Managers have open to look at.
    pub previews: crate::preview::Kept,
    /// Who is logged on to the web client.
    pub clients: crate::client::http::Clients,
    /// Where the Web Service is reached.
    web_door: Door,
    /// Where terminals reach the Interactive Terminal Service.
    its_door: Door,
    /// The traces in the prefix's trace folder (Start Trace).
    pub traces: Arc<crate::trace::Traces>,
    pub filing_activity: Arc<crate::xns::filing::activity::Activity>,
    /// Clearinghouse calls and credential checks.
    pub directory_counters: Arc<crate::xns::Counters>,
    /// The services' Ethernet frames (Show Ethernet Statistics).
    pub ethernet: Arc<crate::net::EtherStats>,
    /// Where this server's own connections to other servers start.
    pub client: Arc<crate::xns::client::Endpoint>,
    /// The echo tests run here for other servers, and there for this one.
    pub echo_tests: Arc<crate::xns::diagnostics::Tests>,
    /// The server log's watchers on other machines, and its logs'
    /// logging (LogWatch).
    pub logwatch: Arc<crate::xns::logwatch::Watchers>,
    /// The Executives open on forms (`exec::salient`).
    pub salient: crate::exec::salient::Table,
    /// The File Service's backups and restores under way.
    file_backups: file_backups::Backups,
    parc_mirrors: parc_mirror::Mirrors,
    /// Database Maintenance.
    pub maintenance: crate::maintenance::Maintenance,
    /// The other servers of the Clearinghouse system.
    peers: peers::Peers,
    /// When the server started (Unix seconds).
    pub started: i64,
    state: Mutex<State>,
    /// The Executives opened since the server started, the latest
    /// MAX_SESSIONS of them.
    execs: Mutex<std::collections::VecDeque<Arc<ExecInfo>>>,
    /// Executives opened through the management API.
    pub api_executives: crate::api::terminal::Terminals,
    /// Who is logged on to it.
    pub management: crate::api::Management,
    /// The server itself, for the sessions it starts (GAP).
    me: Weak<Server>,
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

/// An address of a service people reach over TCP.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    pub address: String,
    /// Where it is reached, or why it is not; None while the service is
    /// stopped.
    pub at: Option<Result<SocketAddr, String>>,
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

/// The answer to Run Service's "Normal startup?" for one service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceStartup {
    Normal,
    /// The Clearinghouse and PC File Services are run but not started, and the
    /// Internetwork Routing Service starts no circuit by itself.
    NonNormal,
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
        let stores = |prefix: &Prefix| -> Result<_, crate::prefix::Error> {
            let name = prefix.get_or(SERVER, "Server Name", "");
            let default = Name::parse(&name, &Name::default());
            let chs = Arc::new(Database::open(&prefix.path("chs/config.db"), prefix.sealer.clone(), Name::new("", &default.domain, &default.organization))?);
            let fs = Arc::new(crate::volumes::Volumes::open(&prefix.path("fs"))?);
            let spool = crate::print::spooler::Spooler::open(&prefix.path("print"), prefix.sealer.clone())?;
            let mail = Arc::new(crate::mail::Store::open(&prefix.path("mail"))?);
            let boot = Arc::new(crate::boot_service::BootService::open(&prefix.path("boot"))?);
            let ecs = Arc::new(crate::ecs::Ports::open(&prefix.path("ecs"), prefix.sealer.clone())?);
            let irs = crate::irs::Router::open(&prefix.path("irs"))?;
            let sms = Arc::new(crate::sms::Monitor::open(&prefix.path("sms"))?);
            let esr = Arc::new(crate::esr::Store::open(&prefix.path("esr"))?);
            let its = crate::its::Store::open(&prefix.path("its"))?;
            let rbs = crate::rbs::Store::open(&prefix.path("rbs"))?;
            let gws = crate::gws::Store::open(&prefix.path("gws"))?;
            let pcfs = crate::pcfs::Store::open(&prefix.path("pcfs"), prefix.sealer.clone())?;
            let cms = Arc::new(crate::cms::Store::open(&prefix.path("cms"))?);
            let librarian = Arc::new(crate::librarian::Store::open(&prefix.path("lib"))?);
            let adobe = Arc::new(crate::adobe::Store::open(&prefix.path("adobe"))?);
            let traces = Arc::new(crate::trace::Traces::open(&prefix.path("trace"))?);
            let web = crate::client::store::Store::open(&prefix.path("web"))?;
            Ok((chs, fs, spool, mail, boot, ecs, irs, sms, esr, its, rbs, gws, pcfs, cms, librarian, adobe, traces, web))
        };
        let mut prefix = prefix.restored()?;
        let stores = match stores(&prefix) {
            Err(why @ crate::prefix::Error::Damaged(_)) => {
                prefix = prefix.mended(why)?;
                stores(&prefix)?
            }
            r => r?,
        };
        let (chs, fs, spool, mail, boot, ecs, irs, sms, esr, its, rbs, gws, pcfs, cms, librarian, adobe, traces, web) = stores;
        spool.run();
        let s = Arc::new_cyclic(|me| Server {
            prefix,
            chs,
            filing_activity: Arc::new(crate::xns::filing::activity::Activity::following(fs.clone())),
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
            previews: crate::preview::Kept::default(),
            pcfs,
            cms,
            librarian,
            adobe,
            traces,
            web,
            clients: Default::default(),
            web_door: Default::default(),
            its_door: Default::default(),
            directory_counters: Arc::default(),
            ethernet: Arc::default(),
            echo_tests: Arc::default(),
            client: Arc::default(),
            logwatch: Arc::default(),
            salient: Default::default(),
            file_backups: file_backups::Backups::default(),
            parc_mirrors: parc_mirror::Mirrors::default(),
            maintenance: Default::default(),
            peers: peers::Peers::default(),
            started: now_unix(),
            state: Mutex::new(State { run: BTreeMap::new(), attachment: Attachment::Detached("starting".into()), attached: None, attached_with: Default::default(), held: startup == Startup::Interrupted }),
            execs: Mutex::new(std::collections::VecDeque::new()),
            api_executives: crate::api::terminal::Terminals::default(),
            management: crate::api::Management::default(),
            me: me.clone(),
            stop: Mutex::default(),
        });
        s.after_restore()?;
        s.cms.attach(Arc::downgrade(&s));
        s.mail.log.attach(MailLog(Arc::downgrade(&s)));
        let me = Arc::downgrade(&s);
        s.directory_counters.refusals.set(Arc::new(move |m: &str| {
            if let Some(s) = me.upgrade() {
                s.log_failure("Authentication", m);
            }
        }));
        let me = Arc::downgrade(&s);
        s.filing_activity.refused.log.set(Arc::new(move |m: &str| {
            if let Some(s) = me.upgrade() {
                s.log_failure(Service::File.name(), m);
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
            Box::new({
                let me = Arc::downgrade(&s);
                move |from, folder, name| crate::exec::remote::printer_file(&*me.upgrade()?, from, folder, name)
            }),
        );
        // What a start registers in the Clearinghouse, every start does.
        s.chs.db().repeatable(|| {
            let mut st = s.lock();
            st.attachment = s.attach_network();
            st.attached_with = s.network_settings();
            if !st.held {
                s.run_active(&mut st);
            } else if s.prefix.active().contains(&Service::Manager) {
                // Proceed can be given in the Manager's Executive.
                s.starting(Service::Manager, ServiceStartup::Normal);
                st.run.insert(Service::Manager, Run::Started);
            }
            s.put_on_network(&mut st);
        });
        s.keep_schedules();
        s.keep_in_step();
        s.keep_in_step_with_xerox();
        let me = Arc::downgrade(&s);
        s.adobe.set_locator(Box::new(move |host, directory| {
            let s = me.upgrade()?;
            match crate::exec::remote::resolve_for(&s, None, &format!("({host}){directory}")).ok()? {
                crate::exec::remote::Place::Local(f) => Some(f.files.tree().file_id(&f.dir)),
                other @ crate::exec::remote::Place::Remote { .. } => {
                    other.finish();
                    None
                }
            }
        }));
        Ok(s)
    }

    /// What runs by the clock: Server Monitor polls, External Mail Gateway
    /// calls, the Mail Service's automatic backups and mailbox checks, File Service backups
    /// the Librarian's daily database backups, the Adobe Service's
    /// accelerator updates and Database Maintenance.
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
                crate::mail::gateway::x400::send_due(&s, now_unix());
                crate::mail::internet::sync::run_due(&s, now_unix());
                crate::xns::mail::forward::send_due(&s, now_unix());
                crate::xns::mail::forward::flush_stale(&s);
                crate::xns::mail::forward::ask_due(&s, now_unix());
                crate::xns::mail::routing::retry_pending(&s, now_unix());
                s.mail.sessions.drop_idle();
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
            s.keep_databases(now);
            if s.state(Service::Mail) == Some(Run::Started) {
                crate::xns::mail::backup::back_up_due(&s, now);
                crate::xns::mail::moving::check_due(&s, now);
                s.mail.stats.database(s.mail.pages());
            } else {
                s.mail.backup.reset();
            }
            if s.state(Service::File) == Some(Run::Started) {
                s.keep_file_backups(now);
            }
            if s.state(Service::Librarian) == Some(Run::Started) {
                crate::exec::librarian::round(&s, now);
            }
        });
    }

    /// The Server Monitor Service's polls: each server whose sampling
    /// period has passed is asked its boot time (`crate::xns::netmgt`);
    /// its users hear by mail when it goes down or comes back.
    pub fn monitor_servers(&self, now: i64) {
        for w in self.sms.due(now) {
            if let Some(c) = self.sms.polled(&w, self.poll(&w), now) {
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

    /// Tell a monitored server's users what a poll found
    /// (`ServerMonitorNotify` entry 12).
    pub fn notify_monitor_change(&self, c: &crate::sms::Change) {
        self.tell_monitor_users(&c.server, &c.short(), &c.long(), &c.text());
    }

    /// Say `line` in the log, and to the users of a monitored server: by
    /// mail with the subject `short` and `text`, and at once on the
    /// workstations of those who asked for that.
    fn tell_monitor_users(&self, w: &crate::sms::Watched, short: &str, line: &str, text: &str) {
        const SOURCE: &str = "Server Monitor Service";
        self.log(SOURCE, line);
        for n in self.sms.notifications(&w.name).unwrap_or_default() {
            match self.send_mail(&self.name(), short, text, std::slice::from_ref(&n.user)) {
                Ok(bad) => bad.iter().for_each(|b| self.log(SOURCE, &format!("Invalid mail recipient: \"{}\"", b.recipient.name))),
                Err(_) => self.log_failure(SOURCE, &format!("Unable to send mail to \"{}\"", n.user)),
            }
            if let Some(at) = n.workstation {
                let to = crate::xns::idp::Addr { net: at.net.to_be_bytes(), host: at.host, socket: crate::xns::COURIER_SOCKET };
                if let Err(e) = crate::xns::asyn::send(&self.client, to, line, &Name::parse(&n.user, &Name::default())) {
                    self.log_failure(SOURCE, &format!("{} could not be told at once: {e}.", at.name));
                }
            }
        }
    }

    /// Mail a note from a service of this server; the names it can't
    /// reach are returned.
    pub fn send_mail(&self, from: &str, subject: &str, text: &str, to: &[String]) -> Result<Vec<crate::xns::mail::report::NonDelivered>, crate::prefix::Error> {
        let h = crate::mail::format::Heading { originator: Some(from.to_string()), to: to.to_vec(), subject: subject.to_string(), ..Default::default() };
        crate::xns::mail::routing::send_note(self, &h, None, crate::mail::heading::MULTINATIONAL_NOTE, text, to)
    }

    /// An event report's notice (`ServerMonitorNotify` entry 3), while the
    /// Server Monitor runs: to the users told of the monitored server at
    /// the report's address (net and host), or else into the log alone.
    /// False when the Server Monitor is not started, so nothing takes it.
    pub fn notify_monitor_event(&self, from: Option<crate::xns::idp::Addr>, line: &str, short: &str) -> bool {
        if self.state(Service::ServerMonitor) != Some(Run::Started) {
            return false;
        }
        let watched = from.and_then(|a| self.sms.servers().unwrap_or_default().into_iter().find(|w| w.net == u32::from_be_bytes(a.net) && w.host == a.host));
        match watched {
            Some(w) => self.tell_monitor_users(&w, short, line, line),
            None => self.log("Server Monitor Service", line),
        }
        true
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

    /// `log` a line that says something failed, marked so.  It is written
    /// even while logging is off: SetLogging asks for no credentials, and in
    /// Services turns off a log of the service's own, never the server's.
    pub fn log_failure(&self, source: &str, message: &str) {
        self.prefix.log_failure(source, message);
        self.logwatch.written();
    }

    /// An entry of the profile, or its default.
    pub fn profile(&self, section: &str, entry: &str) -> String {
        if profile::is_system_wide(section, entry) {
            return profile::NO_YES[usize::from(self.chs.admits_xerox())].to_string();
        }
        let default = profile::find(section, entry).map_or("", |e| e.default);
        self.prefix.get_or(section, entry, default)
    }

    /// Set an entry of the profile to a value it may have; `reconfigure`
    /// puts it to use.
    pub fn set_profile(&self, e: &profile::Entry, value: &str) -> Result<(), String> {
        if profile::is_system_wide(e.section, e.entry) {
            return self.chs.admit_xerox(value == profile::NO_YES[1]).map_err(|e| crate::exec::chs::problem(&e));
        }
        // Where a started service can't go, its entry doesn't say it is.
        if let Some(door) = self.door(e.section, e.entry) {
            door.move_to(&profile::addresses(value))?;
        }
        self.prefix.set(e.section, e.entry, value).map_err(|e| e.to_string())
    }

    /// What answers at the addresses of a profile entry.
    fn door(&self, section: &str, entry: &str) -> Option<&Door> {
        if !entry.eq_ignore_ascii_case(profile::ADDRESSES) {
            return None;
        }
        match Service::parse(section)? {
            Service::InteractiveTerminal => Some(&self.its_door),
            Service::Web => Some(&self.web_door),
            Service::Manager => Some(&self.management.door),
            _ => None,
        }
    }

    /// The addresses of a service people reach over TCP, by profile entry.
    pub fn addresses(&self, s: Service) -> Vec<(&'static str, Vec<Address>)> {
        let entries = profile::entries(s.name()).filter(|e| e.kind == profile::Kind::Addresses);
        entries
            .map(|e| {
                let reached = self.door(e.section, e.entry).map(Door::reached).unwrap_or_default();
                let at = |a: &String| reached.iter().find(|r| r.address == *a).map(|r| r.at.clone());
                let all = profile::addresses(&self.profile(e.section, e.entry));
                (e.entry, all.into_iter().map(|a| Address { at: at(&a), address: a }).collect())
            })
            .collect()
    }

    pub fn name(&self) -> String {
        self.profile(SERVER, "Server Name")
    }

    pub fn full_name(&self) -> Name {
        Name::parse(&self.name(), &Name::default())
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

    /// The server's clock as an offset from host time (seconds), as the
    /// XNS services keep it.
    pub fn clock_offset(&self) -> i64 {
        crate::server_clock_offset(ClockOffset::parse(&self.profile(TIME, "Clock Offset")).unwrap_or_default())
    }

    /// What the server's clock shows (Unix time).
    pub fn now(&self) -> i64 {
        crate::store::now_unix() + self.clock_offset()
    }

    /// What the File Service dates a file made now.
    pub fn file_time(&self) -> u32 {
        crate::xns::filing::tree::now(self.clock_offset())
    }

    /// Where workstations reach this server's Courier programs.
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
            Attachment::Adapter { device, refused: None } => format!("Ethernet adapter {}", device.label()),
            Attachment::Adapter { refused: Some(why), .. } => format!("Not attached: {why}"),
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

    /// What the on-line diagnostics work with.
    pub fn diagnostics(&self) -> crate::xns::diagnostics::Served {
        crate::xns::diagnostics::Served { tests: self.echo_tests.clone(), client: self.client.clone(), ethernet: self.ethernet.clone() }
    }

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
        // The Manager Service first: where two services have one address, an
        // administrator still reaches the server and can move the other.
        let (manager, others): (Vec<Service>, Vec<Service>) = v.iter().partition(|s| **s == Service::Manager);
        for svc in manager.into_iter().chain(others) {
            self.starting(svc, ServiceStartup::Normal);
            st.run.insert(svc, Run::Started);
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
        self.log("Server", "Proceeded from the interrupt.");
        v
    }

    /// Expunge a service that is not run: what it keeps is deleted (the
    /// Clearinghouse's domains when `domains`, the printers with their
    /// queues and fonts, the mailboxes, the RS-232-C ports with their
    /// Clearinghouse entries, the circuits, the monitored servers with their
    /// users), its profile entries go, it
    /// leaves the active list and is no longer installed.  The File
    /// Service, as on Services, keeps its volumes and drawers.
    pub fn expunge_service(&self, s: Service, domains: bool) -> Result<(), Refused> {
        if self.state(s).is_some() {
            return Err(Refused::AlreadyRun);
        }
        let r = (|| -> Result<(), crate::prefix::Error> {
            match s {
                Service::Clearinghouse if domains => {
                    let here = self.full_name();
                    for (org, domain) in self.chs.domains_served(&here).unwrap_or_default() {
                        let _ = self.chs.stop_keeping(&org, &domain, &here);
                    }
                }
                Service::Print => {
                    for p in self.spool.printers()? {
                        self.spool.delete_printer(&p.name)?;
                        self.unregister("Print Service", &p.name, crate::chs::property::PRINT_SERVICE);
                    }
                }
                Service::Mail => self.mail.erase()?,
                Service::PcFile => self.pcfs.clear()?,
                Service::ServerMonitor => self.sms.erase()?,
                // Hosts, ports and Communication Interface Units, each with
                // its Clearinghouse entry (ECSOperator entry 32).
                Service::ExternalCommunication => {
                    for f in crate::ecs::hosts::Family::ALL {
                        for h in self.ecs.hosts(f)? {
                            let _ = self.chs.delete_object(&Name::parse(&h.name, &Name::default()));
                            self.ecs.delete_host(&h.name)?;
                        }
                    }
                    for p in self.ecs.ports()? {
                        let _ = self.delete_port(&p.name);
                    }
                    for c in self.ecs.cius()? {
                        let _ = self.chs.delete_object(&Name::parse(&c.name, &Name::default()));
                        self.ecs.delete_ciu(&c.name)?;
                    }
                }
                // Every database, with its entry, and the service's own
                // (LibServControl entries 18 and 32).
                Service::Librarian => {
                    let k = crate::exec::databases::Keeper::Librarian;
                    for d in self.librarian.databases() {
                        let _ = k.unregister(self, &crate::exec::librarian::ch_name(self, &d.name));
                        self.librarian.destroy(&d.name)?;
                    }
                    if k.given(self).is_some() {
                        crate::exec::selfreg::delete(self, &k.name(self), k.property());
                    }
                    self.librarian.forget_name()?;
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
                self.log_failure("Server", &format!("{} not expunged: {e}", s.name()));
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

    /// Shut the server down, before what runs it exits: running backups,
    /// restores and Database Maintenance are told to stop and waited for a moment, the services
    /// leave the network and stop as Stop Service stops them.  What they keep is in the
    /// prefix already.
    pub fn shut_down(&self) {
        self.end_parc_mirror();
        for b in self.file_backups() {
            self.stop_file_backup(&b.target.volume);
        }
        self.maintenance.stop();
        let mut st = self.lock();
        if let Some(a) = st.attached.take() {
            a.end();
        }
        for (s, run) in std::mem::take(&mut st.run) {
            if run == Run::Started {
                self.stopping(s);
            }
        }
        drop(st);
        let until = std::time::Instant::now() + BACKUP_END;
        while (!self.file_backups().is_empty() || self.maintenance.running().is_some()) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        self.log("Server", "Server stopped.");
    }

    /// Register Server: verify the server's Clearinghouse entry (its
    /// object and address); if it is not right, register it again.
    pub fn register_server(&self) -> Registration {
        use crate::xns::Holder;
        let me = Name::parse(&self.name(), &Name::default());
        match crate::xns::holder(&self.chs, &me, crate::chs::property::SERVER, &[self.processor()]) {
            Holder::Alias => return Registration::Alias,
            Holder::InUse => return Registration::InUse,
            Holder::Free | Holder::Own => {}
        }
        let address = crate::xns::address_item(self.courier_address());
        if self.chs.retrieve_item(&me, crate::chs::property::ADDRESS_LIST).is_ok_and(|(_, item)| item == address) {
            return Registration::Validated;
        }
        let mut st = self.lock();
        self.put_on_network(&mut st);
        drop(st);
        self.log("Server", "Server registered.");
        Registration::Registered
    }

    pub fn run_service(&self, s: Service) -> Result<(), Refused> {
        self.run_service_as(s, ServiceStartup::Normal)
    }

    pub fn run_service_as(&self, s: Service, startup: ServiceStartup) -> Result<(), Refused> {
        if !self.prefix.installed(s) {
            return Err(Refused::NotInstalled);
        }
        let mut st = self.lock();
        if st.run.contains_key(&s) {
            return Err(Refused::AlreadyRun);
        }
        let run = match (s, startup) {
            (Service::Clearinghouse | Service::PcFile, ServiceStartup::NonNormal) => Run::Stopped,
            (_, ServiceStartup::Normal | ServiceStartup::NonNormal) => {
                self.starting(s, startup);
                Run::Started
            }
        };
        st.run.insert(s, run);
        self.put_on_network(&mut st);
        Ok(())
    }

    /// What a service does as it starts: the Boot Service reads its
    /// profile, the Internetwork Routing Service starts its autostarted
    /// circuits.
    fn starting(&self, s: Service, startup: ServiceStartup) {
        match s {
            Service::Boot => {
                self.log("Boot Service", "Activating Files In Database.");
                self.activate_boot_files();
            }
            Service::InternetworkRouting => {
                self.irs.set_here(self.here(), &self.name());
                match startup {
                    ServiceStartup::Normal => self.irs.start_service(),
                    ServiceStartup::NonNormal => {}
                }
            }
            Service::ServerMonitor => self.sms.start_session(),
            Service::Librarian | Service::Adobe => {
                self.log(s.name(), &format!("Starting {}", s.name()));
                if let Some(k) = crate::exec::databases::Keeper::of(s) {
                    self.enter(k.given(self), k.property());
                }
            }
            Service::InteractiveTerminal => {
                self.enter(self.its.name(), crate::exec::its::PROPERTY);
                let (users, pages) = self.its.resources();
                self.log("Interactive Terminal Service", &format!("ITS: This Interactive Terminal Service is configured for {users} users and {pages} file pages per user."));
                self.log("Interactive Terminal Service", "ITS: Interactive Terminal Service is started.");
                if let Some(me) = self.me.upgrade() {
                    self.answer_at(s, &self.its_door, "its", crate::its::terminals(&me));
                }
            }
            Service::RemoteBatch => self.rbs_starting(),
            Service::ExternalCommunication => {
                self.register_lines();
                let now = crate::time::DateTime::now().unix_seconds();
                for f in crate::ecs::hosts::Family::ALL {
                    self.ecs.sessions(f).started_at(now);
                }
                if let Some(me) = self.me.upgrade() {
                    crate::greeter::listen(&me);
                }
            }
            Service::Print => {
                if let Err(e) = self.spool.on_run() {
                    self.log("Print Service", &e.to_string());
                }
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
                self.mail.policy.open_all();
                // MSRestartImpl entry 9.
                self.log(MailLog::SOURCE, &format!("Xerox NS Mail Service {}", self.name()));
                self.log(MailLog::SOURCE, &format!("Version of {}", env!("CARGO_PKG_VERSION")));
                if let Some(me) = self.me.upgrade() {
                    crate::mail::gateway::listen(&me);
                }
            }
            Service::CommunicationsMonitoring => {
                // Logging never starts by itself, even after a restart.
                self.enter(self.cms.name(), crate::chs::property::COMMUNICATIONS_MONITORING_SERVICE);
                self.log(crate::cms::SOURCE, "CMS: Communications Monitoring Service is started.");
            }
            Service::Gateway => {
                if let (Some(name), Some(me)) = (self.gws.name(), self.me.upgrade()) {
                    self.enter(Some(name), crate::chs::property::GATEWAY_SERVICE);
                    self.gws.start(&me);
                }
            }
            Service::Web => {
                let Some(me) = self.me.upgrade() else { return };
                self.answer_at(s, &self.web_door, "client", crate::client::http::app(&me));
            }
            Service::Manager => {
                let Some(me) = self.me.upgrade() else { return };
                self.answer_at(s, &self.management.door, "management", crate::api::app(&me));
            }
            Service::PcFile => self.pcfs_starting(),
            Service::Time => {
                // SDS 14 GVDS TimeServerImpl.
                if crate::store::now_unix() + self.clock_offset() + crate::SECONDS_1901_TO_1970 < i64::from(crate::WEDGED_BEFORE) {
                    self.log_failure(s.name(), "Local System Time is invalid.  Local System Time must be fixed to enable full Time Service functionality.");
                }
            }
            Service::Clearinghouse | Service::File | Service::Pup => {}
        }
    }

    /// Open a service's door at its addresses, and log where it is reached.
    fn answer_at(&self, s: Service, door: &Door, name: &'static str, app: Arc<dyn crate::web::Answers>) {
        for r in door.open(name, &profile::addresses(&self.profile(s.name(), profile::ADDRESSES)), app) {
            match r.at {
                Ok(at) => self.log(s.name(), &format!("Reached at {}{at}.", s.scheme())),
                Err(why) => self.log_failure(s.name(), &format!("Not reached at {}: {why}", r.address)),
            }
        }
    }

    /// The PC File Service starts under the name it has.  Whether another
    /// machine has that name is asked once this server is on the network.
    fn pcfs_starting(&self) {
        if let Err(why) = self.pcfs.start(self) {
            self.log(Service::PcFile.name(), why.text());
            return self.log(Service::PcFile.name(), "PC File Service not started");
        }
        let me = self.me.clone();
        std::thread::spawn(move || {
            let Some(s) = me.upgrade() else { return };
            // Held until the services are on the network.
            drop(s.lock());
            let Some(running) = s.pcfs.running() else { return };
            if crate::pcfs::is_taken(&s, &running.name) {
                s.pcfs.stop();
                s.put_on_network(&mut s.lock());
                s.log(Service::PcFile.name(), crate::pcfs::Trouble::NameInUse.text());
            }
        });
    }

    /// Start the PC File Service again under the name and limit it now has.
    pub fn restart_pcfs(&self) -> Result<(), crate::pcfs::Trouble> {
        let name = self.pcfs.name().ok_or(crate::pcfs::Trouble::NoName)?;
        // Claims to the name come to the service, so one that does not run
        // is started before it asks.
        let ran = self.pcfs.running().is_some();
        if !ran {
            self.pcfs.start(self)?;
            self.refresh_services();
        }
        if crate::pcfs::is_taken(self, &name) {
            if !ran {
                self.pcfs.stop();
                self.refresh_services();
            }
            return Err(crate::pcfs::Trouble::NameInUse);
        }
        if ran {
            self.pcfs.start(self)?;
            self.refresh_services();
        }
        Ok(())
    }

    /// What a service does as it stops: the Internetwork Routing Service
    /// stops its circuits.
    fn stopping(&self, s: Service) {
        if s == Service::InternetworkRouting {
            self.irs.stop_service();
        }
        if s == Service::File {
            self.filing_activity.disconnect(None);
        }
        if s == Service::InteractiveTerminal {
            self.its.end_all();
        }
        if s == Service::Gateway {
            self.gws.stop(false);
        }
        if s == Service::PcFile {
            self.pcfs.stop();
        }
        if s == Service::Mail {
            crate::mail::gateway::stop_listening(&self.mail);
            self.mail.sessions.clear();
        }
        if s == Service::CommunicationsMonitoring {
            self.cms.stop_logging();
            self.log(crate::cms::SOURCE, "Communications Monitoring Service is stopped.");
        }
        if s == Service::ExternalCommunication {
            self.ecs.dial_ins.stop();
            for f in crate::ecs::hosts::Family::ALL {
                self.ecs.sessions(f).stop();
            }
        }
        if s == Service::InteractiveTerminal {
            self.its_door.close();
        }
        if s == Service::Web {
            self.web_door.close();
            self.clients.end_all();
        }
        if s == Service::Manager {
            self.management.door.close();
        }
        if s == Service::RemoteBatch {
            // The worker takes the server's lock: it is not waited for.
            self.rbs.end(false);
            self.log("Remote Batch Service", "RBS: Remote Batch Service is stopped.");
        }
    }

    /// Register a service that starts by itself under the name and
    /// description it has; an entry in use is left alone and the log says
    /// so, as nobody is there to ask.
    fn enter(&self, has: Option<(String, String)>, prop: u32) {
        let Some((name, description)) = has else { return };
        let n = Name::parse(&name, &Name::default());
        if let Err(why) = crate::exec::selfreg::enter(self, &n, &description, prop, crate::exec::selfreg::InUse::Refuse) {
            self.log_failure("Server", &format!("{n} is not registered: {why}"));
        }
    }

    /// The Remote Batch Service starts by itself (not from an Executive,
    /// which asks): its entry registered again, and the default partner
    /// (or the only one) run with; otherwise it is idle.
    fn rbs_starting(&self) {
        let log = |m: &str| self.log("Remote Batch Service", m);
        self.rbs.starting(now_unix());
        let Some(name) = self.rbs.name() else {
            log("RBS: Remote Batch Service needs profile information.");
            return log("RBS: Remote Batch Service is idle.");
        };
        self.enter(Some(name), crate::chs::property::REMOTE_BATCH_SERVICE);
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
        Ok(())
    }

    /// Turn a service back on: put it on the active list and run it.
    pub fn enable_service(&self, s: Service) -> Result<(), crate::prefix::Error> {
        self.prefix.set_active(s, true)?;
        let _ = self.run_service(s);
        let _ = self.start_service(s);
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
            Run::Started => self.starting(s, ServiceStartup::Normal),
            Run::Stopped => self.stopping(s),
        }
        st.run.insert(s, to);
        self.put_on_network(&mut st);
        Ok(())
    }

    /// Read the Boot Service's profile again, if the service runs, so a
    /// changed profile or new boot file is served at once.
    pub fn reload_boot_profile(&self) {
        if self.state(Service::Boot) == Some(Run::Started) {
            self.activate_boot_files();
            self.refresh_services();
        }
    }

    fn activate_boot_files(&self) {
        self.boot.activate(crate::boot_service::PROFILE_FILE, &|m| self.log("Boot Service", m));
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
            if let Some(a) = st.attached.take() {
                a.end();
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
            "Ethernet Adapter" => net::pcap::device(&self.profile(NETWORK, "Ethernet Adapter")).map(|device| Attachment::Adapter { device, refused: None }),
            _ => Hub::serve(&addr, None).map(Attachment::Hub).map_err(|e| e.to_string()),
        };
        r.unwrap_or_else(|e| {
            let at = if how == "Ethernet Adapter" { String::new() } else { format!(" at {addr}") };
            self.log_failure("Network", &format!("{how}{at}: {e}"));
            Attachment::Detached(e)
        })
    }

    fn port(&self, a: &Attachment) -> Result<Port, String> {
        match a {
            Attachment::Hub(h) => Ok(h.attach("Drongo")),
            Attachment::Joined(addr) => net::hub::join(addr).map_err(|e| e.to_string()),
            Attachment::Adapter { device, .. } => net::pcap::port(&device.name, self.processor()),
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
            Attachment::Adapter { device, .. } => Err(format!("the services are on Ethernet adapter {}: attach the workstation to that adapter", device.label())),
            Attachment::Detached(why) => Err(why.clone()),
        }
    }

    /// Replace the services on the network with those started now.
    fn put_on_network(&self, st: &mut State) {
        if let Some(a) = st.attached.take() {
            a.end();
        }
        self.spool.set_clock_offset(self.clock_offset());
        self.mail.set_clock_offset(self.clock_offset());
        self.place(st.run.get(&Service::Clearinghouse) == Some(&Run::Started));
        let services = self.services(&st.run);
        if !services.any() {
            return;
        }
        let port = self.port(&st.attachment);
        if let Attachment::Adapter { refused, .. } = &mut st.attachment {
            *refused = port.as_ref().err().cloned();
        }
        match port {
            Ok(port) => {
                let offset = crate::server_clock_offset(services.time_offset);
                let link = crate::LocalLink::shared(services, offset);
                let stop = Arc::new(AtomicBool::new(false));
                let thread = net::run_services(link, port, stop.clone());
                st.attached = Some(Attached { stop, thread: Some(thread) });
            }
            Err(e) => self.log_failure("Network", &format!("services not on the network: {e}")),
        }
    }

    /// Say in the Clearinghouse where this server is and whether it is to
    /// be asked, and stamp its changes with its processor number.
    fn place(&self, clearinghouse: bool) {
        let me = Member { name: self.full_name(), network: self.network_number(), processor: self.processor(), clearinghouse };
        if let Err(e) = self.chs.stamp_with(me.processor).and_then(|()| self.chs.set_server(&me)) {
            self.log_failure("Clearinghouse Service", &crate::exec::chs::problem(&e));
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
            pcfs: on(Service::PcFile).then(|| self.pcfs.running()).flatten(),
            boot_stats: self.boot.stats.clone(),
            started: self.started,
            gateway: Some(Arc::new(Gateway(self.me.clone()))),
            executives: Some(Arc::new(crate::exec::salient::Executives(self.me.clone()))),
            events: Some(Arc::new(Events(self.me.clone()))),
            esr: Some(self.esr.clone()),
            netmgt: Some(Arc::new(NetMgt(self.me.clone()))),
            logwatch: Some(crate::xns::logwatch::Served { watchers: self.logwatch.clone(), host: Arc::new(LogWatch(self.me.clone())) }),
            diagnostics: Some(self.diagnostics()),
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
                Arc::new(move |source: &str, line: crate::services::LogLine| {
                    let Some(s) = me.upgrade() else { return };
                    match line {
                        crate::services::LogLine::Event(m) => s.log(source, &m),
                        crate::services::LogLine::Failure(m) => s.log_failure(source, &m),
                    }
                })
            }),
        }
    }

    /// Keep an RS-232-C port's configuration (replacing the port named
    /// `was`) and its Clearinghouse entry: rs232CPort (its description),
    /// the RS232CData record and the server's address.  A renamed port's
    /// old entry goes, and so does one that is registered no more (for
    /// dial-in only, or Siemens 9750).  Its default host stays while the
    /// port keeps its use.  The outer error is the configuration's, the
    /// inner one the Clearinghouse's.
    pub fn put_port(&self, was: Option<&str>, p: &crate::ecs::Port) -> Result<crate::chs::Result<()>, crate::prefix::Error> {
        let before = was.map(|w| self.ecs.port(w)).transpose()?.flatten();
        self.ecs.put(was, p)?;
        if let Some(b) = before {
            let family = p.family().filter(|_| b.usage == p.usage);
            self.ecs.move_default_host(&b.name, family.map(|f| (p.name.as_str(), f)))?;
            if b.registered() && !(p.registered() && b.name.eq_ignore_ascii_case(&p.name)) {
                let _ = self.withdraw_port(&b.name);
            }
        }
        self.ports_changed();
        if !p.registered() {
            return Ok(Ok(()));
        }
        Ok(self.chs.enter(&Name::parse(&p.name, &Name::default()), &self.port_items(p)))
    }

    /// The running service listens where its dial-in ports are now.
    fn ports_changed(&self) {
        if self.state(Service::ExternalCommunication) == Some(Run::Started) {
            if let Some(me) = self.me.upgrade() {
                crate::greeter::listen(&me);
            }
        }
    }

    /// What keeps `name` from being registered as a `kind` (a property):
    /// the Name Validation Procedure of Services 11.2 (UpdateCHImpl entry
    /// 8).  A name the Clearinghouse does not have is free, and so is one
    /// that is already a `kind`, or nothing yet, at this server's address.
    pub fn name_taken(&self, name: &str, kind: u32) -> Option<&'static str> {
        const TAKEN: &str = "Name has been appropriated for another use";
        let name = Name::parse(name, &Name::default());
        let (_, properties) = self.chs.properties(&name).ok()?;
        if properties.iter().any(|p| KINDS.contains(p) && *p != kind) {
            return Some(if properties.contains(&kind) { "Clearinghouse entry for name is illegal" } else { TAKEN });
        }
        let (_, at) = self.chs.retrieve_item(&name, crate::chs::property::ADDRESS_LIST).ok()?;
        (at != crate::xns::address_item(self.courier_address())).then_some(TAKEN)
    }

    /// Take what is registered as a `kind` out of the Clearinghouse, with
    /// the properties `with` it.  An object that is something else too (a user, a
    /// service) stays as that.
    pub fn withdraw(&self, name: &str, kind: u32, with: &[u32]) -> crate::chs::Result<()> {
        let n = Name::parse(name, &Name::default());
        let (_, properties) = self.chs.properties(&n)?;
        if !properties.iter().any(|p| KINDS.contains(p) && *p != kind) {
            return self.chs.delete_object(&n).map(|_| ());
        }
        for p in [kind].iter().chain(with).filter(|p| properties.contains(p)) {
            self.chs.delete_property(&n, *p)?;
        }
        Ok(())
    }

    /// What a port's Clearinghouse entry says.
    fn port_items(&self, p: &crate::ecs::Port) -> [(u32, Vec<u16>); 3] {
        use crate::chs::property::{ADDRESS_LIST, RS232C_DATA, RS232C_PORT};
        [(RS232C_PORT, crate::chs::string_item(&p.description)), (RS232C_DATA, crate::ecs::data_item(p)), (ADDRESS_LIST, crate::xns::address_item(self.courier_address()))]
    }

    /// Whether a port's Clearinghouse entry says what it should.
    pub fn port_entered(&self, p: &crate::ecs::Port) -> bool {
        self.chs.says(&Name::parse(&p.name, &Name::default()), &self.port_items(p))
    }

    /// Give the ports, hosts and TCP-IP Services entry registered in the Clearinghouse this
    /// server's address, which may have changed since they were added: a
    /// terminal emulator looks for a port where its entry says it is.
    fn register_lines(&self) {
        let here = crate::xns::address_item(self.courier_address());
        let ports = self.ecs.ports().unwrap_or_default().into_iter().map(|p| p.name);
        let hosts = crate::ecs::hosts::Family::ALL.into_iter().flat_map(|f| self.ecs.hosts(f).unwrap_or_default()).map(|h| h.name);
        let tcp = self.ecs.tcp_entry().ok().flatten().map(|e| e.name);
        for name in ports.chain(hosts).chain(tcp) {
            // One whose entry was deleted stays deleted.
            let _ = self.chs.set_item(&Name::parse(&name, &Name::default()), crate::chs::property::ADDRESS_LIST, &here);
        }
    }

    /// Keep a Communication Interface Unit and register it in the
    /// Clearinghouse (communicationsInterfaceUnit, and its own address:
    /// this network and its processor number).
    pub fn put_ciu(&self, was: Option<&str>, c: &crate::ecs::Ciu) -> Result<crate::chs::Result<()>, crate::prefix::Error> {
        self.ecs.put_ciu(was, c)?;
        if let Some(w) = was.filter(|w| !w.eq_ignore_ascii_case(&c.name)) {
            let _ = self.withdraw(w, crate::chs::property::COMMUNICATIONS_INTERFACE_UNIT, &[]);
        }
        let n = Name::parse(&c.name, &Name::default());
        let host = crate::prefix::profile::parse_processor(&c.processor).unwrap_or([0; 6]);
        let at = crate::xns::idp::Addr { net: self.here().net, host, socket: 0 };
        let items = [
            (crate::chs::property::COMMUNICATIONS_INTERFACE_UNIT, crate::chs::string_item(&c.description)),
            (crate::chs::property::ADDRESS_LIST, crate::xns::address_item(at)),
        ];
        Ok(self.chs.enter(&n, &items))
    }

    /// Delete a port, its default host and its Clearinghouse entry, if it
    /// has one; the error is the Clearinghouse's, when the entry stays.
    pub fn delete_port(&self, name: &str) -> crate::chs::Result<()> {
        let entered = self.ecs.port(name).ok().flatten().is_none_or(|p| p.registered()) && self.entered(name);
        let r = if entered { self.withdraw_port(name) } else { Ok(()) };
        let _ = self.ecs.move_default_host(name, None);
        let _ = self.ecs.delete(name);
        self.ports_changed();
        r
    }

    fn entered(&self, name: &str) -> bool {
        self.chs.lookup(&Name::parse(name, &Name::default())).is_ok()
    }

    fn withdraw_port(&self, name: &str) -> crate::chs::Result<()> {
        self.withdraw(name, crate::chs::property::RS232C_PORT, &[crate::chs::property::RS232C_DATA])
    }

    pub fn withdraw_host(&self, name: &str, f: crate::ecs::hosts::Family) -> crate::chs::Result<()> {
        self.withdraw(name, f.property(), &[f.data_property(), crate::chs::property::IBM3270_HOST_BACK])
    }

    /// Keep an emulated host's configuration (replacing the host named
    /// `was`) and register its Clearinghouse entry (its family property,
    /// controller data, server address, and backing port for IBM 3270).
    /// A renamed host's old entry goes.  The outer error is the
    /// configuration's, the inner one the Clearinghouse's.
    pub fn put_host(&self, was: Option<&str>, h: &crate::ecs::hosts::Host) -> Result<crate::chs::Result<()>, crate::prefix::Error> {
        let before = was.map(|w| self.ecs.any_host(w)).transpose()?.flatten();
        self.ecs.put_host(was, h)?;
        if let Some(b) = before.filter(|b| b.family != h.family || !b.name.eq_ignore_ascii_case(&h.name)) {
            let _ = self.withdraw_host(&b.name, b.family);
        }
        let bsc = self.ecs.port(&h.port).ok().flatten().is_some_and(|p| p.bsc());
        Ok(crate::ecs::hosts::register(&self.chs, h, bsc, self.courier_address()))
    }

    /// Delete an emulated host, any default-host binding, and its
    /// Clearinghouse entry if it has one; the error is the Clearinghouse's,
    /// when the entry stays.
    pub fn delete_host(&self, name: &str) -> crate::chs::Result<()> {
        let r = match self.ecs.any_host(name) {
            Ok(Some(h)) if self.entered(name) => self.withdraw_host(name, h.family),
            _ => Ok(()),
        };
        let _ = self.ecs.delete_host(name);
        r
    }

    /// Keep the TCP-IP Services entry and register it in the
    /// Clearinghouse; a renamed entry's old one goes.  The error is what
    /// an administrator is told.
    pub fn put_tcp_entry(&self, e: &crate::ecs::tcp::Entry) -> Result<(), String> {
        let was = self.ecs.tcp_entry().map_err(|e| e.to_string())?.map(|w| Name::parse(&w.name, &Name::default()));
        let n = Name::parse(&e.name, &Name::default());
        // Another object by that name is not taken over.
        if self.chs.distinguished(&n).is_some() && !was.as_ref().is_some_and(|w| w.same(&n)) {
            return Err("Duplicate name.  Try again.".into());
        }
        self.chs.enter(&n, &crate::ecs::tcp::items(e, self.courier_address())).map_err(|e| format!("Name could not be updated in Clearinghouse: Clearinghouse reports {}", crate::exec::chs::problem(&e)))?;
        self.ecs.put_tcp_entry(e).map_err(|e| e.to_string())?;
        if let Some(w) = was.filter(|w| !w.same(&n)) {
            let _ = self.withdraw_tcp(&w.to_string());
        }
        Ok(())
    }

    /// Delete the TCP-IP Services entry, here and in the Clearinghouse.
    pub fn delete_tcp_entry(&self) -> Result<(), String> {
        if let Some(e) = self.ecs.tcp_entry().map_err(|e| e.to_string())? {
            let _ = self.withdraw_tcp(&e.name);
        }
        self.ecs.delete_tcp_entry().map_err(|e| e.to_string())
    }

    fn withdraw_tcp(&self, name: &str) -> crate::chs::Result<()> {
        self.withdraw(name, crate::chs::property::TCP_IP_SERVICE, &[crate::chs::property::RS232C_DATA])
    }

    /// What the started services offer now.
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
        Ok(User { name: n.to_string(), admin: self.administered_by(&n), key: Some(crate::xns::authentication::hash(password)) })
    }

    /// Whether `who` administers the server's domain now.
    pub fn administered_by(&self, who: &Name) -> bool {
        let (d, o) = self.domain();
        self.chs.administers(who, &o, &d)
    }

    /// What `who` may do through the management API now: administrators
    /// everything, and the users and groups the profile names what an
    /// operator or a viewer does.
    pub fn management_scope(&self, who: &Name) -> Option<crate::api::caller::Scope> {
        use crate::api::caller::Scope;
        let on = |entry: &str| {
            let listed = self.profile(SERVER, entry);
            let listed = Name::parse(&self.qualify(&listed), &Name::default());
            !listed.object.is_empty() && (self.chs.distinguished(&listed).is_some_and(|n| n.same(who)) || self.chs.is_member(&listed, crate::chs::property::MEMBERS, crate::chs::property::MEMBERS, who).is_ok_and(|(yes, _)| yes))
        };
        if self.administered_by(who) {
            Some(Scope::Admin)
        } else if on("Management Operators") {
            Some(Scope::Operate)
        } else {
            on("Management Viewers").then_some(Scope::Read)
        }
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
    fn message(&self, from: Option<crate::xns::idp::Addr>, text: &str, user: Option<&Name>) {
        if let Some(s) = self.0.upgrade() {
            s.log("Asynchronous Messages", &crate::xns::asyn::log_line(from, text, user));
        }
    }

    fn event_notice(&self, from: Option<crate::xns::idp::Addr>, line: &str, short: &str) -> bool {
        self.0.upgrade().is_some_and(|s| s.notify_monitor_event(from, line, short))
    }
}

/// The Mail Service's lines in the server log.
struct MailLog(Weak<Server>);

impl MailLog {
    const SOURCE: &str = "Mail Service";
}

impl crate::mail::log::Sink for MailLog {
    fn logging(&self) -> bool {
        self.0.upgrade().is_some_and(|s| s.logwatch.keeps(Self::SOURCE))
    }

    fn set_logging(&self, on: bool) {
        if let Some(s) = self.0.upgrade() {
            s.logwatch.set_logging(Self::SOURCE, on);
        }
    }

    fn write(&self, line: &str) {
        if let Some(s) = self.0.upgrade() {
            s.log(Self::SOURCE, line);
        }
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

    fn executives(&self) -> Vec<Option<crate::xns::netmgt::LoggedOn>> {
        let user = |e: &Arc<ExecInfo>| e.user().map(|(u, enabled)| crate::xns::netmgt::LoggedOn { name: u.name, enabled });
        self.0.upgrade().map_or_else(Vec::new, |s| s.executives().iter().map(user).collect())
    }

    fn services(&self) -> Vec<crate::xns::netmgt::Listed> {
        let Some(s) = self.0.upgrade() else { return Vec::new() };
        let name = s.name().split(':').next().unwrap_or_default().to_string();
        let run = s.lock();
        run.run.iter().map(|(service, run)| crate::xns::netmgt::Listed { service: *service, name: name.clone(), started: *run == Run::Started }).collect()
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
            server.log_failure("Server", &format!("A remote terminal session was refused ({}): it asked for {asked}.", why.name()));
        }
    }

    fn open(&self, gate: Gate, caller: Caller<'_>) -> Result<Terminal, Refusal> {
        let from = caller.label();
        let server = self.0.upgrade().ok_or(Refusal::ServiceNotFound)?;
        match gate {
            Gate::Executive => {
                server.remote_room().map_err(|_| Refusal::ServiceTooBusy)?;
                let (keys, key_rx) = crate::xns::gap::typed();
                let (out_tx, output) = std::sync::mpsc::sync_channel(crate::xns::gap::MAX_WAITING);
                let from = from.to_string();
                let clock = crate::exec::format::clock();
                std::thread::Builder::new()
                    .name("gap executive".into())
                    .spawn(move || {
                        let mut t = crate::exec::term::Channels { keys: key_rx, out: out_tx };
                        use crate::exec::term::Term;
                        let _ = t.put(&server.herald());
                        crate::exec::format::for_clock(clock, || crate::exec::Session::new(server.clone(), &mut t, from, true).run());
                    })
                    .map_err(|_| Refusal::ServiceTooBusy)?;
                Ok(Terminal::bytes(keys, output))
            }
            Gate::Its => {
                if server.state(crate::catalog::Service::InteractiveTerminal) != Some(Run::Started) {
                    return Err(Refusal::ServiceNotFound);
                }
                let (keys, key_rx) = crate::xns::gap::typed();
                let (out_tx, output) = std::sync::mpsc::sync_channel(crate::xns::gap::MAX_WAITING);
                server.log("Interactive Terminal Service", &format!("{from} connected"));
                let clock = crate::exec::format::clock();
                std::thread::Builder::new()
                    .name("gap its".into())
                    .spawn(move || {
                        let mut t = crate::exec::term::Channels { keys: key_rx, out: out_tx };
                        crate::exec::format::for_clock(clock, || crate::its::run(server, &mut t));
                    })
                    .map_err(|_| Refusal::ServiceTooBusy)?;
                Ok(Terminal::bytes(keys, output))
            }
            Gate::Tcp => {
                if server.state(crate::catalog::Service::ExternalCommunication) != Some(Run::Started) || !matches!(server.ecs.tcp_entry(), Ok(Some(_))) {
                    return Err(Refusal::ServiceNotFound);
                }
                let (keys, key_rx) = crate::xns::gap::typed();
                let (out_tx, output) = std::sync::mpsc::sync_channel(crate::xns::gap::MAX_WAITING);
                let from = from.to_string();
                std::thread::Builder::new()
                    .name("gap tcp".into())
                    .spawn(move || {
                        crate::ecs::tcp::run(crate::exec::term::Channels { keys: key_rx, out: out_tx }, |host| {
                            server.log("External Communication Service", &format!("{from} connected to {host}"));
                        });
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
                server.may_use(&port.access, caller).inspect_err(|why| {
                    if *why == Refusal::UserNotAuthorized {
                        stats.denied.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                })?;
                // Services 11.2 GateStreamMgr: a line that is held can't
                // be had.
                if stats.in_use.swap(1, std::sync::atomic::Ordering::Relaxed) != 0 {
                    stats.denied.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    return Err(Refusal::TransmissionMediumUnavailable);
                }
                stats.begin(from, crate::time::DateTime::now().unix_seconds());
                let (keys, key_rx) = crate::xns::gap::typed();
                let (out_tx, output) = std::sync::mpsc::sync_channel(crate::xns::gap::MAX_WAITING);
                let (known, here, host) = (server.ecs.host_key(&port), server.clone(), port.host.clone());
                let learn = move |k: &crate::ecs::known::HostKey| {
                    if let Err(e) = here.ecs.learn_host_key(&host, k) {
                        here.log_failure("External Communication Service", &format!("The key of {host} could not be kept: {e}"));
                    }
                };
                let known = crate::ecs::known::Known { key: known, learn: Some(Box::new(learn)) };
                server.log("External Communication Service", &format!("{from} connected through {}", port.name));
                std::thread::Builder::new()
                    .name("rs232c line".into())
                    .spawn(move || {
                        crate::ecs::bridge(&port, known, key_rx, out_tx, stats.clone(), crate::cms::Tap::new(server.cms.clone(), n));
                        stats.end(crate::time::DateTime::now().unix_seconds());
                        stats.in_use.store(0, std::sync::atomic::Ordering::Relaxed);
                    })
                    .map_err(|_| Refusal::ServiceTooBusy)?;
                Ok(Terminal::bytes(keys, output))
            }
            Gate::Device { controller, address, link } => server.open_device(&controller, address, link, caller),
        }
    }
}

impl Server {
    /// Whether `caller` may use a port that is open to the members of
    /// `group`, or to everyone when that is empty (Services 11.2
    /// GateTeletype and SNALUExecImpl): who isn't known, or can't be
    /// looked up, isn't authenticated; who isn't a member isn't authorized.
    fn may_use(&self, group: &str, caller: Caller<'_>) -> Result<(), Refusal> {
        if group.is_empty() {
            return Ok(());
        }
        let Caller::User(user) = caller else { return Err(Refusal::UserNotAuthenticated) };
        let who = Name::parse(user, &Name::default());
        let members = crate::chs::property::MEMBERS;
        match self.chs.is_member(&Name::parse(&self.qualify(group), &Name::default()), members, members, &who) {
            Ok((true, _)) => Ok(()),
            Ok((false, _)) => Err(Refusal::UserNotAuthorized),
            Err(_) => Err(Refusal::UserNotAuthenticated),
        }
    }

    /// A session with a device of an emulated controller: an IBM 3270
    /// host's terminal or printer, through its TN3270 server.
    fn open_device(self: &Arc<Server>, controller: &str, address: u16, link: crate::xns::gap::Link, caller: Caller<'_>) -> Result<Terminal, Refusal> {
        use crate::ecs::hosts::{controller_name, terminal_number, Family, Screen};
        use crate::xns::gap::Link;
        if self.state(crate::catalog::Service::ExternalCommunication) != Some(Run::Started) {
            return Err(Refusal::TransmissionMediumUnavailable);
        }
        let (name, number) = controller_name(controller);
        let host = self.ecs.any_host(&self.qualify(name)).ok().flatten().ok_or(Refusal::ControllerDoesNotExist)?;
        // Only an IBM 3270 host has a way out (its TN3270 server).
        if host.family != Family::Ibm3270 || host.address.is_empty() {
            return Err(Refusal::NoCommunicationHardware);
        }
        let mut places = host.places(number).ok_or(Refusal::ControllerDoesNotExist)?;
        let screen = Screen::of(address);
        if let Some(n) = terminal_number(address) {
            places = vec![*places.get(usize::from(n)).ok_or(Refusal::TerminalAddressInvalid)?];
        }
        let from = caller.label();
        let line = self.ecs.port(&host.port).ok().flatten().map_or(0, |p| p.line);
        let sessions = self.ecs.sessions(host.family);
        // Any terminal: the first free one the caller may use.  With none,
        // the last one's refusal is the answer (SNALUExecImpl): where that
        // is its use, the first in use counts it.
        let may = |p: &crate::ecs::hosts::Place| self.may_use(host.controllers[p.controller].group(p.port), caller);
        let taken = |p: &crate::ecs::hosts::Place| sessions.in_use(&host.name, p.number);
        let address = match (places.iter().find(|p| !taken(p) && may(p).is_ok()), places.last()) {
            (Some(p), _) => p.number,
            (None, Some(last)) => {
                if !taken(last) {
                    may(last)?;
                }
                places.iter().find(|p| taken(p)).unwrap_or(last).number
            }
            (None, None) => return Err(Refusal::TerminalAddressInvalid),
        };
        let stop = sessions.take(&host.name, address, from, crate::time::DateTime::now().unix_seconds()).ok_or(Refusal::TerminalAddressInUse)?;
        let (keys, records) = std::sync::mpsc::channel();
        let (out_tx, output) = std::sync::mpsc::channel();
        self.log("External Communication Service", &format!("{from} connected to {} device {address}", host.name));
        let server = self.clone();
        std::thread::Builder::new()
            .name("3270 device".into())
            .spawn(move || {
                let stats = server.ecs.statistics(line);
                crate::ecs::tn3270::bridge(&host.address, screen, link, records, out_tx, stop, stats, crate::cms::Tap::new(server.cms.clone(), line));
                server.ecs.sessions(host.family).give_back(&host.name, address, crate::time::DateTime::now().unix_seconds());
            })
            .map_err(|_| Refusal::ServiceTooBusy)?;
        let bind = match link {
            Link::Bsc => None,
            Link::Sdlc | Link::SdlcVersion2 => Some(screen.sizes()),
        };
        Ok(Terminal { keys: crate::xns::gap::Keys::Records { host: keys, bind }, output })
    }
}

/// How the local console's Executive is named in List Executives.
pub const LOCAL: &str = "Local";

pub fn version() -> String {
    format!("Drongo Network Services. Version {}", env!("CARGO_PKG_VERSION"))
}

mod printers;
mod volumes;

#[cfg(test)]
mod tests;
