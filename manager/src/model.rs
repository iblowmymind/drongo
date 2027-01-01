//! What the management API answers, as types.  Each struct mirrors one
//! method's JSON (see `drongo::api::methods`); states are enums, so a
//! page matches every case.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// `server.info`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    pub name: String,
    pub description: String,
    pub version: String,
    pub network_number: u64,
    /// None from an older server.
    #[serde(default)]
    pub pup_network: Option<u8>,
    pub processor: String,
    /// How the server is on the Ethernet ("Hosting NetHub at …").
    pub network: String,
    /// Unix seconds.
    pub started: i64,
    pub now: i64,
    pub prefix: String,
}

impl ServerInfo {
    pub fn uptime(&self) -> i64 {
        (self.now - self.started).max(0)
    }
}

/// Where a run service is.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash)]
pub enum RunState {
    #[serde(rename = "not run")]
    NotRun,
    #[serde(rename = "started")]
    Started,
    #[serde(rename = "stopped")]
    Stopped,
}

impl RunState {
    pub fn text(self) -> String {
        match self {
            RunState::NotRun => t!("services-run-not-run"),
            RunState::Started => t!("services-run-started"),
            RunState::Stopped => t!("services-run-stopped"),
        }
    }
}

/// `services.list`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Service {
    pub name: String,
    pub acronym: String,
    pub active: bool,
    pub state: RunState,
}

/// `chs.domains`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Domain {
    pub organization: String,
    pub domain: String,
    /// How many objects it holds, aliases not counted.
    pub objects: usize,
    /// The servers whose Clearinghouses keep a copy of it.
    pub servers: Vec<Keeper>,
}

/// A server that keeps a domain.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Keeper {
    pub name: String,
    pub up: bool,
}

/// How many objects of one kind a search found.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct KindCount {
    pub kind: String,
    pub count: usize,
}

/// An object a search found.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub name: String,
    pub kind: String,
    pub description: Option<String>,
    /// The alias that matched, when the name did not.
    pub alias: Option<String>,
    pub access_entries: usize,
    pub drawers_owned: usize,
}

/// A page of `chs.search`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct SearchPage {
    pub total: usize,
    pub kinds: Vec<KindCount>,
    pub objects: Vec<Found>,
}

/// A group a name is in, and the member of it that lets the name in.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Membership {
    pub group: String,
    pub through: String,
}

/// A drawer a name's rights reach, and the members that give them.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Reached {
    pub volume: String,
    pub drawer: String,
    pub rights: Rights,
    pub through: Vec<String>,
    pub owner: bool,
}

/// `chs.reach`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Reach {
    /// It administers the server's domain, so every drawer is open to it.
    pub administrator: bool,
    pub groups: Vec<Membership>,
    pub drawers: Vec<Reached>,
}

/// A property of a Clearinghouse object (`chs.object`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Property {
    /// `text` is the item read as a string; Drongo sends null when the item
    /// is not one (a mailboxes or address item), which reads as empty here.
    Item {
        property: u32,
        words: Vec<u16>,
        #[serde(deserialize_with = "null_as_empty")]
        text: String,
    },
    Group { property: u32, members: Vec<String> },
}

fn null_as_empty<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

impl Property {
    pub fn number(&self) -> u32 {
        match self {
            Property::Item { property, .. } | Property::Group { property, .. } => *property,
        }
    }
}

/// `chs.object`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ChObject {
    pub name: String,
    /// What the object is (User, Group, Print Service…), when it says.
    #[serde(default)]
    pub kind: Option<String>,
    /// The description its kind keeps.
    #[serde(default)]
    pub description: Option<String>,
    /// A user's home File Service.
    #[serde(default)]
    pub home: Option<String>,
    /// The groups that list it as a member.
    #[serde(default, rename = "memberOf")]
    pub member_of: Vec<String>,
    pub aliases: Vec<String>,
    pub properties: Vec<Property>,
    /// Whether the object has a password (simple and strong keys).
    pub password: bool,
}

/// `chs.workstation`: which machine a workstation is, and what the
/// services do differently for it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Workstation {
    pub processor: Option<String>,
    pub workarounds: Vec<String>,
    /// How far its clock is from the server's (`-28y +3d`), while that
    /// workaround is on.
    #[serde(default, rename = "clockOffset")]
    pub clock_offset: Option<String>,
}

/// A volume's state (`fs.volumes`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum VolumeState {
    #[serde(rename = "closed", alias = "Closed")]
    Closed,
    #[serde(rename = "open", alias = "Open")]
    Open,
    #[serde(rename = "online", alias = "Online")]
    Online,
}

impl VolumeState {
    pub const ALL: [VolumeState; 3] = [VolumeState::Closed, VolumeState::Open, VolumeState::Online];
    /// As `fs.volume.state` takes it.
    pub fn api(self) -> &'static str {
        match self {
            VolumeState::Closed => "Closed",
            VolumeState::Open => "Open",
            VolumeState::Online => "Online",
        }
    }

    pub fn text(self) -> String {
        match self {
            VolumeState::Closed => t!("file-service-volume-closed"),
            VolumeState::Open => t!("file-service-volume-open"),
            VolumeState::Online => t!("file-service-volume-online"),
        }
    }
}

/// Filing access rights, as the AccessType bits Drongo keeps.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct Rights(pub u8);

impl Rights {
    /// Each right's bit and its name as the API takes it.
    pub const NAMES: [(u8, &'static str); 5] = [(1, "read"), (2, "write"), (4, "owner"), (8, "add"), (16, "remove")];

    /// A right's name on screen.
    pub fn label(bit: u8) -> String {
        match bit {
            1 => t!("file-service-right-read"),
            2 => t!("file-service-right-write"),
            4 => t!("file-service-right-owner"),
            8 => t!("file-service-right-add"),
            16 => t!("file-service-right-remove"),
            other => other.to_string(),
        }
    }

    pub fn text(self) -> String {
        if self.0 & 31 == 31 {
            return t!("file-service-rights-all");
        }
        let names: Vec<String> = Self::NAMES.iter().filter(|(bit, _)| self.0 & bit != 0).map(|(bit, _)| Rights::label(*bit)).collect();
        if names.is_empty() { t!("file-service-rights-none") } else { names.join(&t!("shared-list-separator")) }
    }

    /// As `fs.drawer.access.set` takes them: `["read", "add"]`; none
    /// takes the member off the list.
    pub fn list(self) -> Vec<String> {
        Self::NAMES.iter().filter(|(bit, _)| self.0 & bit != 0).map(|(_, n)| (*n).to_string()).collect()
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Access {
    pub member: String,
    pub rights: Rights,
}

/// A drawer of a volume, without its access list (`fs.drawers`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DrawerLine {
    pub name: String,
    pub owner: String,
    /// 0: no limit.
    pub page_limit: u64,
    pub pages: u64,
    /// How many members its access list has.
    pub entries: usize,
    /// What `*:*:*` may do.
    pub everyone: Rights,
}

/// A drawer with its access list (`fs.drawer`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Drawer {
    pub name: String,
    pub owner: String,
    pub page_limit: u64,
    pub pages: u64,
    pub access: Vec<Access>,
}

/// A drawer near its page limit.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Filling {
    pub name: String,
    pub pages: u64,
    pub page_limit: u64,
}

impl Filling {
    /// How full the drawer is, 0 to 1.
    pub fn fill(&self) -> f32 {
        if self.page_limit == 0 { 0. } else { self.pages as f32 / self.page_limit as f32 }
    }
}

/// `fs.volumes`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Volume {
    pub name: String,
    pub state: VolumeState,
    pub description: Option<String>,
    /// How many drawers it has.
    pub drawers: usize,
    /// The drawers at least half way to their limits.
    pub filling: Vec<Filling>,
}

/// One access list entry (`fs.access`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Entry {
    pub volume: String,
    pub drawer: String,
    pub member: String,
    pub rights: Rights,
}

/// A page of `fs.access`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Entries {
    pub total: usize,
    pub entries: Vec<Entry>,
}

/// A printer's queuing or printing switch.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Switch {
    Started,
    Stopped { by: String, reason: String },
}

impl Switch {
    pub fn started(&self) -> bool {
        matches!(self, Switch::Started)
    }
}

/// A printer's settings, as `print.printers` gives them and
/// `print.printer.set` takes them.  A paper is a name ("A4") or a width
/// and length in millimeters ("100x215.9"); one of a page's own is empty
/// when the page prints on the document's.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PrinterSettings {
    /// The printer it prints on, "4045" or "color".
    pub model: String,
    /// The paper it prints on unless a document asks for another.
    pub paper: String,
    /// The others it holds.
    pub papers: Vec<String>,
    pub plex: Plex,
    pub substitution: String,
    pub banner: Banner,
    pub banner_detail: Detail,
    /// A file of the printer's break page folder; empty for Drongo's own.
    pub banner_master: String,
    pub banner_paper: String,
    pub error_page: ErrorPage,
    pub error_paper: String,
    pub on_run: OnRun,
}

impl PrinterSettings {
    /// What `print.printer.set` is sent to make these of `from`.
    pub fn changes(&self, from: &PrinterSettings) -> serde_json::Map<String, Value> {
        let map = |s: &PrinterSettings| match serde_json::to_value(s) {
            Ok(Value::Object(m)) => m,
            _ => serde_json::Map::new(),
        };
        let was = map(from);
        map(self).into_iter().filter(|(k, v)| was.get(k) != Some(v)).collect()
    }
}

/// Which side of a sheet a printer prints on.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Plex {
    #[default]
    Simplex,
    Duplex,
    /// Turned at the short edge.
    Tumble,
}

/// When a banner page goes before a document.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Banner {
    /// Before every copy.
    Copy,
    /// Before every set of copies.
    #[default]
    Set,
    None,
}

/// How much a banner or an error page says.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Detail {
    Terse,
    #[default]
    Verbose,
}

/// Whether a document with errors has a page listing them.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ErrorPage {
    #[default]
    None,
    Terse,
    Verbose,
}

/// Whether a printer starts when the Print Service runs.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum OnRun {
    #[default]
    Start,
    Wait,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Power {
    #[default]
    Full,
    Low,
}

/// `print.printers`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Printer {
    pub name: String,
    pub queuing: Switch,
    pub printing: Switch,
    pub power: Power,
    #[serde(flatten)]
    pub settings: PrinterSettings,
    /// Where on a File Service it looks for files it lacks.
    pub directory: Option<PrinterDirectory>,
    /// The Print Service it sends its documents on to.
    pub target: Option<PrinterTarget>,
    /// The papers its model takes.
    pub sizes: Vec<String>,
    /// The fonts it can print in place of one it lacks.
    pub families: Vec<String>,
    pub pending: u64,
    /// When the first of those waiting was submitted.
    pub oldest: Option<i64>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct PrinterDirectory {
    pub path: String,
    pub user: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct PrinterTarget {
    pub name: String,
    pub address: String,
}

/// What `print.printer.target` answers: whether the target did.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub struct TargetAnswer {
    pub reached: bool,
}

/// `print.statistics`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct PrintStatistics {
    /// When they were last reset.
    pub reset: Option<i64>,
    pub counts: Vec<PrintCount>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PrintCount {
    pub name: String,
    pub since_reset: u64,
    pub since_start: u64,
    pub total: u64,
}

/// The printers a Print Service can print on, by `model` code.
/// Each printer model's code and its name's message id (`i18n::text`).
pub const PRINTER_MODELS: [(&str, &str); 2] = [("4045", t_id!("print-model-4045")), ("color", t_id!("print-model-color"))];

/// Where a document is (the Print Service's status text).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum JobStatus {
    Queued,
    Formatting,
    Completed,
    #[serde(rename = "Completed with warnings")]
    CompletedWithWarnings,
    Unknown,
    Rejected,
    Aborted,
    Canceled,
    Held,
}

impl JobStatus {
    pub fn text(self) -> String {
        match self {
            JobStatus::Queued => t!("print-job-queued"),
            JobStatus::Formatting => t!("print-job-formatting"),
            JobStatus::Completed => t!("print-job-completed"),
            JobStatus::CompletedWithWarnings => t!("print-job-completed-with-warnings"),
            JobStatus::Unknown => t!("print-job-unknown"),
            JobStatus::Rejected => t!("print-job-rejected"),
            JobStatus::Aborted => t!("print-job-aborted"),
            JobStatus::Canceled => t!("print-job-canceled"),
            JobStatus::Held => t!("print-job-held"),
        }
    }
    /// Whether the document can still be canceled.
    pub fn pending(self) -> bool {
        match self {
            JobStatus::Queued | JobStatus::Formatting | JobStatus::Held => true,
            JobStatus::Completed | JobStatus::CompletedWithWarnings | JobStatus::Unknown | JobStatus::Rejected | JobStatus::Aborted | JobStatus::Canceled => false,
        }
    }
}

/// `print.jobs`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Job {
    pub id: i64,
    pub name: String,
    pub sender: String,
    pub submitted: i64,
    pub status: JobStatus,
    pub message: String,
    pub pages: u32,
    pub copies: u32,
    pub priority: Priority,
}

/// Where a document goes in the queue: the highest first.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    #[serde(rename = "SALow")]
    SaLow,
    Low,
    Normal,
    High,
    #[serde(rename = "SAHigh")]
    SaHigh,
    /// Of a document put back in the queue while it was printed.
    #[serde(rename = "System Higher")]
    SystemHigher,
}

impl Priority {
    /// Those a document may be given.
    pub const ALL: [Priority; 5] = [Priority::SaHigh, Priority::High, Priority::Normal, Priority::Low, Priority::SaLow];

    pub fn text(self) -> String {
        match self {
            Priority::SaLow => t!("print-priority-sa-low"),
            Priority::Low => t!("print-priority-low"),
            Priority::Normal => t!("print-priority-normal"),
            Priority::High => t!("print-priority-high"),
            Priority::SaHigh => t!("print-priority-sa-high"),
            Priority::SystemHigher => t!("print-priority-system-higher"),
        }
    }
}

/// `mail.mailboxes`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Mailbox {
    pub name: String,
    pub messages: u64,
    pub new: u64,
}

/// `mail.internet`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct InternetMail {
    pub allowed: bool,
    pub accounts: Vec<InternetAccount>,
    /// Recipients that mail waits for.
    pub waiting: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct InternetAccount {
    pub mailbox: String,
    pub address: String,
    pub read: String,
    pub send: String,
    /// When all of its mail was last brought in, and what is wrong since.
    pub checked: Option<i64>,
    pub failure: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PortStatistics {
    pub sent: u64,
    pub received: u64,
    pub connections: u64,
    pub denied: u64,
    pub in_use: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub struct Flow {
    pub xon: u8,
    pub xoff: u8,
}

/// Whether a port has an SSH private key.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum KeyState {
    #[default]
    None,
    Kept,
    /// There is one, which the server can no longer open.
    Unreadable,
}

fn automatic() -> String {
    "Automatic".into()
}

/// `ecs.ports`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Port {
    pub name: String,
    pub description: String,
    pub line: u16,
    #[serde(rename = "use")]
    pub usage: String,
    pub data_bits: String,
    pub parity: String,
    pub stop_bits: String,
    pub speed: String,
    pub full_duplex: bool,
    pub flow: Option<Flow>,
    pub dce: bool,
    pub autodialer: bool,
    /// The group allowed to use the port; everyone when empty.
    pub access: String,
    pub auto_its: bool,
    /// Where the line goes, `host:port`.
    pub host: String,
    /// How it talks to that host: "Automatic", "Raw TCP", "Telnet" or "SSH";
    /// the first where the server is older than the choice.
    #[serde(default = "automatic")]
    pub protocol: String,
    /// The terminal type a Telnet or SSH host is given; none when empty.
    #[serde(default)]
    pub terminal_type: String,
    /// Optional SSH username; prompted on the terminal when empty.
    #[serde(default)]
    pub ssh_user: String,
    /// What the server has for an SSH private key (the key itself is never
    /// sent back).
    #[serde(default)]
    pub ssh_key_state: KeyState,
    /// The fingerprint its SSH host is known by, once reached.
    #[serde(default)]
    pub ssh_host_key: Option<String>,
    /// Where dial-in callers come in, `host:port`; nowhere when empty.
    #[serde(default)]
    pub dial_in: String,
    /// Why they can't, where that address could not be had.
    #[serde(default)]
    pub dial_in_error: Option<String>,
    #[serde(default)]
    pub nrzi: bool,
    #[serde(default)]
    pub idle_flags: bool,
    pub statistics: PortStatistics,
}

/// One host family from `ecs.hosts` (such as "IBM 3270").
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct HostFamily {
    pub family: String,
    pub emulating: bool,
    pub sessions: u32,
    pub hosts: Vec<EmulatedHost>,
}

/// One emulated host from `ecs.hosts`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct EmulatedHost {
    pub name: String,
    pub description: String,
    pub port: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub default: bool,
    #[serde(default)]
    pub controllers: Vec<HostController>,
}

/// One emulated cluster controller of a host from `ecs.hosts`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct HostController {
    pub address: u8,
    #[serde(default)]
    pub xid: String,
    pub buffer: u16,
    pub ports: u8,
    #[serde(default)]
    pub access: Vec<String>,
    #[serde(default)]
    pub language: String,
}

/// `ecs.tcp`, when there is one: the entry VP TCP's terminals reach TCP
/// hosts through.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct TcpEntry {
    pub name: String,
    pub description: String,
}

/// Where an IRS circuit is.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum CircuitState {
    Stopped,
    /// Started, waiting for the other end.
    Acquired,
    Up { router: String, address: String, network: u32 },
}

impl CircuitState {
    pub fn text(&self) -> String {
        match self {
            CircuitState::Stopped => t!("internetwork-routing-circuit-stopped"),
            CircuitState::Acquired => t!("internetwork-routing-circuit-acquired"),
            CircuitState::Up { router, network, .. } => t!("internetwork-routing-circuit-up", router = router, network = network),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CircuitStatistics {
    pub packets_sent: u64,
    pub bytes_sent: u64,
    pub packets_received: u64,
    pub bytes_received: u64,
    pub packets_rejected: u64,
    pub connections: u64,
    pub no_answer: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Phone {
    pub number: String,
    pub description: String,
}

/// `irs.circuits`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Circuit {
    pub id: i64,
    pub description: String,
    pub kind: String,
    pub autostart: bool,
    pub speed: String,
    pub full_duplex: bool,
    pub line: String,
    pub phones: Vec<Phone>,
    pub clusternet: Option<u32>,
    pub status: CircuitState,
    pub statistics: CircuitStatistics,
}

/// `irs.routes`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Route {
    pub network: u32,
    pub hops: u32,
    pub circuit: i64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct BootEntry {
    /// A 48-bit XNS boot file number, or a 16-bit Pup (EFTP) one.
    pub number: u64,
    pub xns: bool,
    pub name: String,
    /// The machine it is for (DLion, Dove, Alto…) and the kind of file
    /// (Boot, Germ, Microcode), as the profile says; older servers send
    /// neither.
    #[serde(default)]
    pub hardware: String,
    #[serde(default, rename = "type")]
    pub kind: String,
    /// Whether the file exists on the File Service (older servers: true).
    #[serde(default = "yes")]
    pub here: bool,
    /// File size in bytes when found on the File Service.
    #[serde(default)]
    pub size: Option<u64>,
}

fn yes() -> bool {
    true
}

/// `boot.files`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct BootFiles {
    pub profile: Vec<BootEntry>,
}

/// `fs.backup.list`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Backups {
    pub jobs: Vec<BackupJob>,
    /// Backups made, oldest first.
    pub increments: Vec<BackupMade>,
    pub running: Vec<BackupRun>,
    /// The last restore, since the server started.
    pub restored: Option<Restored>,
    /// The last mirror of the PARC archive, since the server started.
    pub mirror: Option<Mirror>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MirrorStage {
    /// Looking its paths up in the museum's lists.
    Finding,
    Downloading,
    Restoring,
    Ended,
    /// Before anything was restored; `Mirror::problem` says why.
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mirror {
    pub id: u64,
    pub stage: MirrorStage,
    pub problem: Option<String>,
    pub bytes: u64,
    pub all_bytes: u64,
}

/// `fs.mirror.start`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct MirrorStarted {
    pub id: u64,
}

/// A backup schedule, or parameters kept for backups started by hand.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct BackupJob {
    pub volume: String,
    /// Empty for the whole volume.
    pub drawer: String,
    /// The archive's path; none when it goes to a file drawer of another
    /// volume (the Executive's Rigid disk).
    pub path: Option<String>,
    /// Where it goes, to be shown.
    pub to: String,
    /// Days within which every file goes again; 0: every time.
    pub cycle: u32,
    pub automatic: bool,
    pub start: String,
    pub stop: String,
    pub hours: u32,
    /// Why it could not start last time.
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct BackupMade {
    pub id: i64,
    pub volume: String,
    pub drawer: String,
    pub started: i64,
    pub finished: Option<i64>,
    pub complete: bool,
    pub full: bool,
    pub to: String,
    /// Whether it is still where it was put.
    pub here: bool,
    pub files: u64,
    pub bytes: u64,
    pub problem: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackupKind {
    Backup,
    Restore,
    Copy,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct BackupRun {
    pub volume: String,
    pub drawer: String,
    pub kind: BackupKind,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Restored {
    pub volume: String,
    pub finished: i64,
    pub files: u64,
    pub problem: Option<String>,
}

/// `fs.backup.inspect`: what a backup holds.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct BackupContents {
    pub volume: String,
    pub started: i64,
    pub full: bool,
    pub files: u64,
    pub drawers: Vec<String>,
    /// Backups before it that are restored with it.
    pub before: u64,
    /// Those of them that are gone.
    pub missing: Vec<String>,
}

/// A boot preset: the set of boot files a kind of machine needs.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootPreset {
    pub id: String,
    pub machine: String,
    pub label: String,
    /// Its files name no volume of their own.
    pub needs_volume: bool,
}

/// A mapping of a preset.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PresetFile {
    #[serde(flatten)]
    pub entry: BootEntry,
    /// The file its number is mapped to now.
    #[serde(default)]
    pub now: Option<String>,
    #[serde(default)]
    pub from: Option<PresetSource>,
}

impl PresetFile {
    /// Another file its number is mapped to, which adding the preset
    /// replaces.
    pub fn replaced(&self) -> Option<&str> {
        self.now.as_deref().filter(|n| *n != self.entry.name)
    }
}

/// The mappings of a boot profile (`boot.profile.files`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ProfileFiles {
    pub files: Vec<PresetFile>,
    /// Why each line left out was.
    pub problems: Vec<String>,
}

/// Where a preset's file can be had.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PresetSource {
    pub place: String,
    pub url: String,
}

/// `boot.statistics`.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BootStatistics {
    pub boot_requested: u64,
    pub boot_sent: u64,
    pub microcode_requested: u64,
    pub microcode_sent: u64,
}

/// What became of a boot request.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum BootResult {
    Sent,
    NoMapping,
    FileMissing,
    FileEmpty,
    ServiceOff,
    Failed,
}

impl BootResult {
    pub fn text(self) -> String {
        match self {
            BootResult::Sent => t!("boot-result-sent"),
            BootResult::NoMapping => t!("boot-result-no-mapping"),
            BootResult::FileMissing => t!("boot-result-file-missing"),
            BootResult::FileEmpty => t!("boot-result-file-empty"),
            BootResult::ServiceOff => t!("boot-result-service-off"),
            BootResult::Failed => t!("boot-result-failed"),
        }
    }
}

/// `databases.status`: what is wrong with the server's own databases.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct DatabaseStatus {
    pub damaged: Vec<DamagedDatabase>,
    /// Set while no backup of them can be made.
    pub unsaved: Option<Unsaved>,
    /// Those found damaged when the server started, and put back.
    pub mended: Vec<MendedDatabase>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct DamagedDatabase {
    pub title: String,
    /// What the server knows it by.
    pub path: String,
    /// When its last good copy was made; none if there is none.
    pub copy: Option<i64>,
    /// The copy is put back when the server next starts.
    pub waits: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Unsaved {
    pub why: String,
    /// When the last backup was made; none if there is none.
    pub last: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct MendedDatabase {
    pub title: String,
    pub path: String,
    /// When the copy put back was made.
    pub copy: i64,
}

/// `boot.requests`: a machine asked for a boot file, `count` times over.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct BootRequest {
    pub first: i64,
    pub last: i64,
    pub count: u64,
    /// The machine's processor number (XNS) or address (Pup), and its
    /// Clearinghouse name when it has one.
    pub from: String,
    pub name: Option<String>,
    pub xns: bool,
    pub number: u64,
    pub file: Option<String>,
    pub result: BootResult,
}

impl BootRequest {
    /// Who asked: a Pup host by its address, an XNS machine by its name.
    /// One without a name is only that.
    pub fn who(&self) -> String {
        match &self.name {
            Some(n) => n.clone(),
            None if self.xns => t!("boot-result-unnamed"),
            None => self.from.clone(),
        }
    }
}

/// What a person may do, least to most.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    Read,
    Operate,
    Admin,
}

impl Scope {
    pub const ALL: [Scope; 3] = [Scope::Read, Scope::Operate, Scope::Admin];
    /// As the API names it.
    pub fn api(self) -> &'static str {
        match self {
            Scope::Read => "read",
            Scope::Operate => "operate",
            Scope::Admin => "admin",
        }
    }
    /// Its name on screen.
    pub fn name(self) -> String {
        match self {
            Scope::Read => t!("security-role-read"),
            Scope::Operate => t!("security-role-operate"),
            Scope::Admin => t!("security-role-admin"),
        }
    }
}

/// `system.whoami`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Whoami {
    pub name: String,
    pub scope: Scope,
}

/// `system.methods`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct MethodInfo {
    pub name: String,
    pub scope: Scope,
    pub summary: String,
}

/// A person logged on to the management API (`sessions.list`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LoggedOn {
    pub id: u64,
    pub name: String,
    pub scope: Scope,
    /// The computer it is from.
    pub from: String,
    pub since: i64,
    pub last_used: i64,
    /// This connection's own.
    pub current: bool,
}

/// `server.log`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct LogLine {
    pub id: i64,
    pub time: i64,
    pub source: String,
    pub message: String,
    /// It says that something failed.
    pub failed: bool,
}

/// `server.executives`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Executive {
    pub host: String,
    pub created: i64,
    pub last_activity: i64,
    pub user: Option<String>,
    pub enabled: bool,
}

/// A person logged on to the web client, in a browser or with its program
/// (`webClient.sessions`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WebClient {
    pub id: u64,
    pub user: String,
    /// The computer it is from.
    pub from: String,
    pub since: i64,
    pub last_used: i64,
}

/// `server.stations`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Station {
    pub id: u64,
    pub peer: String,
    /// "XNS" or "Pup"; none of these until it has sent something.
    pub protocol: Option<String>,
    /// An XNS station's processor number.
    pub processor: Option<String>,
    /// A Pup host's address.
    pub address: Option<String>,
    /// The name an XNS station is registered under.
    pub name: Option<String>,
    /// Its last boot request.
    pub boot: Option<StationBoot>,
}

impl Station {
    /// Its name or its Pup address.  An XNS station without a name is only
    /// that.
    pub fn who(&self) -> String {
        self.name.clone().or_else(|| self.address.clone()).unwrap_or_else(|| if self.protocol.is_some() { t!("boot-result-unnamed") } else { t!("network-station-silent") })
    }

    /// Whether this station made a boot request.
    pub fn asked(&self, r: &BootRequest) -> bool {
        (if r.xns { &self.processor } else { &self.address }).as_ref() == Some(&r.from)
    }
}

/// What a station last asked to boot.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct StationBoot {
    pub last: i64,
    pub xns: bool,
    pub number: u64,
    pub file: Option<String>,
    pub result: BootResult,
}

/// What a profile entry holds (`profile.get`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Kind {
    Text,
    Name,
    Number { min: i64, max: i64 },
    /// A network number, in decimal.
    Network,
    Choice { choices: Vec<String> },
    Address,
    /// Several, separated by commas.
    Addresses,
    /// One of `network.adapters`, by name, or nothing.
    Adapter,
    Processor,
    Offset,
    Zone,
}

impl Kind {
    /// The form a value is typed in, where its name does not tell.
    pub fn hint(&self) -> Option<String> {
        match self {
            Kind::Name => Some(t!("configuration-kind-name")),
            Kind::Number { min, max } => Some(t!("configuration-kind-number", min = min, max = max)),
            Kind::Network => Some(t!("configuration-kind-network")),
            Kind::Address | Kind::Addresses => Some(t!("configuration-kind-address")),
            Kind::Processor => Some(t!("configuration-kind-processor")),
            Kind::Offset => Some(t!("configuration-kind-offset")),
            Kind::Text | Kind::Choice { .. } | Kind::Adapter | Kind::Zone => None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ProfileEntry {
    pub section: String,
    pub entry: String,
    pub value: String,
    pub default: String,
    pub kind: Kind,
    #[serde(default)]
    pub risk: Option<Risk>,
}

/// An Ethernet adapter of the server's computer (`network.adapters`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Adapter {
    pub name: String,
    pub label: String,
}

/// The value of an entry that is asked about before it is set, and why.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Risk {
    pub value: String,
    pub why: String,
}

/// `system.version`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Version {
    pub drongo: String,
    pub api: u32,
}

/// The API version this manager was written for.
pub const API_VERSION: u32 = 9;

/// One client session (`server.sessions`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub service: String,
    pub protocol: String,
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub peer: Option<String>,
    pub since: i64,
    #[serde(default)]
    pub last_activity: Option<i64>,
}

/// A message envelope in a mailbox (`mail.messages`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    pub index: u64,
    pub id: i64,
    pub posted: i64,
    pub originator: String,
    pub contents_type: u32,
    pub bytes: u64,
    pub known: bool,
    pub user_status: u16,
}

/// A Clearinghouse object with its property numbers
/// (`chs.objects {detail: true}`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ObjectDetail {
    pub name: String,
    pub properties: Vec<u32>,
    pub user: bool,
}

/// A file or folder in a drawer (`fs.browse`).  At a volume's top the
/// entries are its drawers, with pages and nothing else; attributes an
/// older server does not send are None.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    /// The server's unambiguous host key within its parent folder (sent by
    /// newer servers for exact lookup of names containing `/`, `*`, `%2A`,
    /// or XCCS icon bytes).
    #[serde(default)]
    pub key: Option<String>,
    pub name: String,
    /// The Filing file ID, in hex.
    #[serde(default, rename = "fileID", alias = "id")]
    pub id: Option<String>,
    #[serde(default)]
    pub version: Option<u32>,
    pub is_directory: bool,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub pages: Option<u64>,
    #[serde(default, rename = "type")]
    pub file_type: Option<u64>,
    #[serde(default)]
    pub created_on: Option<i64>,
    #[serde(default)]
    pub created_by: Option<String>,
    #[serde(default)]
    pub modified_on: Option<i64>,
    #[serde(default)]
    pub modified_by: Option<String>,
    #[serde(default)]
    pub read_on: Option<i64>,
    #[serde(default)]
    pub read_by: Option<String>,
    #[serde(default)]
    pub number_of_children: Option<u64>,
    #[serde(default)]
    pub temporary: Option<bool>,
    /// Of a file only partly copied from floppies: no path names it.
    #[serde(default)]
    pub incomplete: Option<Incomplete>,
}

/// The parts there are of an incomplete file.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Incomplete {
    /// Which one it is in its folder.
    pub number: u32,
    /// The first and last page of each run of pages there.
    pub runs: Vec<(u32, u32)>,
    /// How many pages the file has: a guess until its last part is there.
    pub pages: u32,
    pub last_part: bool,
}

impl FileEntry {
    /// The entry's name as a path part; an incomplete file's tells it from
    /// the others of its folder.
    pub fn path_name(&self) -> String {
        if let Some(i) = &self.incomplete {
            return format!("{} ({})", self.name, i.number);
        }
        if let Some(key) = &self.key {
            return key.clone();
        }
        let kind = if self.is_directory { PartKind::Folder } else { PartKind::File };
        self.version.map_or_else(|| self.name.clone(), |v| path_part(kind, &self.name, v))
    }
}

/// What a part of a server path names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    File,
    Folder,
}

/// A name and version as a part of a server path: `Name!3`.  A folder's
/// first version goes without, unless its name would read as a version.
pub fn path_part(kind: PartKind, name: &str, version: u32) -> String {
    match kind {
        PartKind::Folder if version == 1 && split_version(name).1.is_none() => name.to_string(),
        PartKind::Folder | PartKind::File => format!("{name}!{version}"),
    }
}

/// A name and the version after its last `!`, 1 to 65534, as the server
/// reads one.
pub fn split_version(name: &str) -> (&str, Option<u16>) {
    let Some((base, digits)) = name.rsplit_once('!') else { return (name, None) };
    if base.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return (name, None);
    }
    match digits.parse::<u16>() {
        Ok(v) if (1..=65534).contains(&v) => (base, Some(v)),
        Ok(_) | Err(_) => (name, None),
    }
}

/// How a file crosses to or from the manager.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileFormat {
    /// Just the file's bytes (its data segment).
    Raw,
    /// GlobalView PC File Access (NSInterop): the file with all its
    /// attributes, or a folder with everything in it.
    #[default]
    Pcfa,
}

impl FileFormat {
    pub fn api(self) -> &'static str {
        match self {
            FileFormat::Raw => "raw",
            FileFormat::Pcfa => "pcfa",
        }
    }

    /// PCFA files start with the NSInterop seal 0x17EE (0x0A65 for one
    /// NSFile type).
    pub fn sniff(head: &[u8]) -> FileFormat {
        match head {
            [0x17, 0xEE, ..] | [0x0A, 0x65, ..] => FileFormat::Pcfa,
            _ => FileFormat::Raw,
        }
    }
}

/// What `fs.file.put` answers.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum Put {
    /// Parts of a file, of which others are missing.
    Incomplete { name: String, incomplete: u32 },
    Stored(Stored),
}

/// What `fs.file.put` stored.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Stored {
    pub name: String,
    pub version: u32,
    /// Files and folders stored, the top one included.
    pub items: u64,
    /// The bytes the file holds now, to compare with what was sent.
    #[serde(default)]
    pub size: Option<u64>,
}

/// A file as `fs.file.get` sends it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileData {
    pub name: String,
    /// "raw" or "pcfa".
    #[serde(default)]
    pub format: String,
    pub data: String,
    /// When its contents were made, in seconds since 1970.
    #[serde(default)]
    pub created_on: Option<i64>,
}

impl FileData {
    /// The name to save it under: PCFA files get an ending, so they are not
    /// taken for the file itself.
    pub fn file_name(&self) -> String {
        if self.format == FileFormat::Pcfa.api() { drongo::pcfa::file_name(&self.name) } else { self.name.clone() }
    }
}

/// A file in one of a printer's folders (`print.files`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct PrintFile {
    pub name: String,
    pub bytes: u64,
    pub created: i64,
    /// A font whose characters are encrypted, so Drongo can't draw them.
    pub encrypted: bool,
}

/// A page as a picture (`print.document.preview`, `print.file.preview`);
/// `png` is base64.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Picture {
    pub page: usize,
    pub pages: usize,
    pub png: String,
}

/// A file open to look at (`fs.file.preview`).
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Preview {
    /// What `fs.preview.page` finds it by.
    pub id: String,
    #[serde(flatten)]
    pub shown: Previewed,
}

/// How a file is shown.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Previewed {
    /// Each page's width and height in points.
    Pages { pages: Vec<(f32, f32)> },
    /// A picture's in pixels.
    Picture { picture: (f32, f32) },
    Text { text: String },
}

/// Characters that follow one another on a page, in points from its top
/// left corner.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Line {
    /// Where the baseline begins, and which way it goes.
    pub at: [f32; 2],
    pub toward: [f32; 2],
    pub size: f32,
    pub text: String,
    /// How far along the baseline each character ends.
    pub ends: Vec<f32>,
}

/// What pages say, one after the other from the one asked for
/// (`print.document.text`), and the width and height of all there are.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Texts {
    pub pages: Vec<(f32, f32)>,
    pub texts: Vec<Vec<Line>>,
}

/// A printed document as PDF (`print.document.pdf`); `pdf` is base64.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Pdf {
    pub id: u64,
    pub name: String,
    pub pdf: String,
}

/// What `genesis.run` and `genesis.join` answer: the server's new name and
/// network.  The log on they were asked with is over.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Genesis {
    pub server: String,
    pub network: u32,
}

/// How a monitored server answered its last polls (`sms.servers`).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Health {
    #[serde(rename = "unknown")]
    Unknown,
    #[serde(rename = "responding")]
    Responding,
    #[serde(rename = "not sure yet")]
    NotSure,
    #[serde(rename = "not responding")]
    NotResponding,
}

impl Health {
    pub fn text(self) -> String {
        match self {
            Health::Unknown => t!("server-monitor-state-unknown"),
            Health::Responding => t!("server-monitor-state-responding"),
            Health::NotSure => t!("server-monitor-state-not-sure"),
            Health::NotResponding => t!("server-monitor-state-not-responding"),
        }
    }
}

/// A user told when a monitored server goes up or down.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Notification {
    pub user: String,
    /// The workstation told at once; empty for mail only.
    #[serde(default)]
    pub workstation: String,
}

/// A server the Server Monitor watches, and its record since the
/// monitoring session started (`sms.servers`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Monitored {
    pub name: String,
    pub network: u32,
    pub processor: String,
    /// Minutes between polls.
    pub rate: u32,
    pub health: Health,
    /// Unix seconds; the session starts at the first poll.
    #[serde(default)]
    pub session_start: Option<i64>,
    #[serde(default)]
    pub last_checked: Option<i64>,
    #[serde(default)]
    pub last_response: Option<i64>,
    #[serde(default)]
    pub last_restart: Option<i64>,
    pub up_down_count: u32,
    /// Seconds up and down this session.
    pub up_time: i64,
    pub down_time: i64,
    #[serde(default)]
    pub notifications: Vec<Notification>,
}

/// What `sms.server.add` and `sms.server.remove` answer: what the
/// Executive would have said when registering with the server (or
/// unregistering) failed.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Monitoring {
    #[serde(default)]
    pub warning: Option<String>,
}

/// One server's `sms.server.verify` answer.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Verified {
    pub name: String,
    pub result: String,
}

/// A client entity's event recipients (`esr.recipients`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct EsrEntity {
    pub entity: u16,
    pub recipients: Vec<EsrRecipient>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct EsrRecipient {
    pub name: String,
    pub server: String,
    pub privileged: bool,
    pub network: u32,
    pub processor: String,
}

/// A session on the Interactive Terminal Service.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct TerminalSession {
    pub session: u32,
    /// None until someone logs on.
    #[serde(default)]
    pub user: Option<String>,
    /// Unix seconds.
    pub since: i64,
    /// Stop Service asked it to end.
    #[serde(default)]
    pub ending: bool,
}

/// `its.status`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Terminal {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Registered under a name of its own (Rename), not the server's.
    #[serde(default)]
    pub renamed: bool,
    pub max_users: u32,
    pub pages_per_user: u32,
    pub users_limit: u32,
    pub pages_limit: u32,
    pub sessions: Vec<TerminalSession>,
}

/// A Librarian database (`librarian.databases`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LibDatabase {
    pub name: String,
    /// A group, or `*` for anyone.
    pub readers: String,
    pub writers: String,
    /// "strong" or "simple".
    pub authentication: String,
    /// Empty: no backups.
    pub backup_path: String,
    pub versions: u32,
    pub registered: bool,
    #[serde(default)]
    pub bytes: Option<u64>,
    #[serde(default)]
    pub modified: Option<i64>,
    /// How many of its libjects are checked out.
    #[serde(default)]
    pub checked_out: u64,
}

/// A libject and who has it checked out.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Libject {
    pub name: String,
    #[serde(default)]
    pub checked_out_by: Option<String>,
    /// Unix seconds.
    #[serde(default)]
    pub changed: Option<i64>,
}

/// `librarian.libjects`: a page of libjects, and whether more follow.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Default)]
pub struct Libjects {
    pub libjects: Vec<Libject>,
    /// How many there are in all.
    pub total: usize,
}

/// One database's `librarian.backup` answer.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct LibBackup {
    pub database: String,
    pub ok: bool,
    #[serde(default)]
    pub error: Option<String>,
}

// --- Remote Batch, 850/860 Gateway, Communications Monitoring, Adobe ---

/// `rbs.status`'s RS-232-C port.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct RbsPort {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// `full` or `half`.
    pub duplex: String,
    pub autodialer: bool,
    /// As "9600 bps".
    pub speed: String,
    pub autostart: bool,
    pub address: String,
}

/// Print and punch data's interpretations, when a component selection
/// code comes first.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Dcn {
    pub print: String,
    pub punch: String,
}

/// How received data is taken: each interpretation is `dp`, `wp`, `xns`
/// or `uninterpreted`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Interpretation {
    pub default: String,
    /// `text`, `unspecified` or a number.
    #[serde(default)]
    pub file_type: Value,
    #[serde(default)]
    pub dcn: Option<Dcn>,
    #[serde(default)]
    pub etx: bool,
}

/// `rbs.status`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct RbsStatus {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub port: Option<RbsPort>,
    /// The partner the service runs with.
    #[serde(default)]
    pub current: Option<String>,
    #[serde(default)]
    pub interpretation: Option<Interpretation>,
    #[serde(default)]
    pub partners: usize,
}

/// A partner's hours of operation, as "7:15".
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Hours {
    pub start: String,
    pub end: String,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Recreate {
    pub jobs: u32,
    pub minutes: u32,
}

/// `rbs.partners`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RbsPartner {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub modified: i64,
    pub file_service: String,
    pub submission: String,
    /// Minutes between checks of the submission drawer.
    pub check: u32,
    pub output: String,
    pub usage: String,
    #[serde(default)]
    pub hours: Option<Hours>,
    #[serde(default)]
    pub recreate: Recreate,
    #[serde(default)]
    pub inactivity: Option<u32>,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub terminal: Option<String>,
    #[serde(default)]
    pub security: Option<String>,
    pub station: String,
    pub device: String,
    pub peer: String,
    #[serde(default)]
    pub spooler: Option<String>,
    #[serde(default)]
    pub bid: Option<String>,
    /// The SIGNON statement, or `true` when the person may not see it.
    #[serde(default)]
    pub signon: Option<Value>,
    #[serde(default)]
    pub signoff: Option<String>,
    pub block: u32,
    pub interpretation: Interpretation,
    /// Started with the service without asking.
    #[serde(default)]
    pub default: bool,
}

/// `rbs.statistics`: the counts by name (`jobsSent`), and Show
/// Statistics' report.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RbsStatistics {
    pub started: i64,
    pub since: i64,
    pub now: i64,
    #[serde(default)]
    pub connected_since: Option<i64>,
    pub counts: std::collections::BTreeMap<String, u64>,
    pub text: String,
}

impl RbsStatistics {
    pub fn count(&self, name: &str) -> u64 {
        self.counts.get(name).copied().unwrap_or(0)
    }
}

/// The 850/860 Gateway's line.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GatewayLine {
    #[default]
    Idle,
    Awaiting,
    Active,
}

/// `gws.status`'s configuration.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct GwsConfig {
    pub clerk: String,
    pub duplex: String,
    pub speed: String,
    pub address: String,
}

/// A statistic by name.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Statistic {
    pub name: String,
    pub value: u64,
}

/// `gws.status`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct GwsStatus {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub config: Option<GwsConfig>,
    pub line: GatewayLine,
    pub statistics: Vec<Statistic>,
}

/// What PCs may do with a net share.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PcRights {
    #[default]
    Read,
    Write,
    ReadWrite,
    WriteCreate,
    ReadWriteCreate,
}

/// A directory PCs may use under a name of their network.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct NetShare {
    pub name: String,
    pub volume: String,
    pub pathname: String,
    pub rights: PcRights,
    /// Whether it has a password.
    pub password: bool,
    /// The PCs that use it.
    pub users: Vec<String>,
}

/// A PC that uses the PC File Service.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct PcSession {
    pub name: String,
    pub start: i64,
    pub last: i64,
}

/// A file PCs have open.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct PcFile {
    pub name: String,
    pub volume: String,
    pub pathname: String,
    pub locks: usize,
    pub users: Vec<String>,
}

/// The PC File Service's counts since `since`; session times in seconds.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct PcfsStatistics {
    pub since: i64,
    pub sessions: u64,
    pub shortest: Option<i64>,
    pub longest: i64,
    pub average: i64,
    pub operations: Vec<Statistic>,
}

/// `pcfs.status`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PcfsStatus {
    pub name: Option<String>,
    pub session_limit: Option<u32>,
    pub shares: Vec<NetShare>,
    pub sessions: Vec<PcSession>,
    pub open_files: Vec<PcFile>,
    /// None while the service is not started.
    pub statistics: Option<PcfsStatistics>,
}

/// Auto-logging: where logs are copied, how many and how often.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CmsRemote {
    pub dir: String,
    pub max_logs: u32,
    pub every: u32,
}

/// The monitoring profile: the protocol (`sna`, `x25`, `rs232c`), its
/// level, the display format (`hex`, `octal`, `ascii`, `ebcdic`)…
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CmsProfile {
    pub protocol: String,
    pub level: String,
    pub bytes: u32,
    pub entries: u32,
    #[serde(default)]
    pub comment: String,
    #[serde(default)]
    pub statistics: bool,
    pub format: String,
    pub line: u32,
    pub log_name: String,
    #[serde(default)]
    pub remote: Option<CmsRemote>,
    #[serde(default)]
    pub filed: u32,
    #[serde(default)]
    pub threshold: bool,
    #[serde(default)]
    pub set_by: String,
}

/// A port the CMS can watch.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct CmsPort {
    pub line: u32,
    pub label: String,
}

/// The current working log (1 or 2) and whether logging into it.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct ActiveLog {
    pub log: u32,
    pub logging: bool,
}

/// `cms.status`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct CmsStatus {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub profile: CmsProfile,
    pub ports: Vec<CmsPort>,
    #[serde(default)]
    pub active: Option<ActiveLog>,
    #[serde(default)]
    pub filing: bool,
    /// Each working log's entries.
    #[serde(default)]
    pub entries: Vec<u64>,
}

/// `cms.log`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct CmsLog {
    pub log: u32,
    pub entries: u64,
    pub text: String,
}

/// A field of an AR system: its type is `arId`, `dateTime`, `numeric`,
/// `bounded`, `enumerated` or `unbounded`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArField {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub max_length: Option<u32>,
    /// An enumerated field's choices.
    #[serde(default)]
    pub choices: Vec<String>,
}

/// Who is using a system's accelerators.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct ArActivity {
    pub readers: u32,
    /// `open`, `readerIn`, `writerIn` or `writerWaiting`.
    pub status: String,
}

/// An AR system (`adobe.systems`).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArSystem {
    pub name: String,
    pub host: String,
    pub directory: String,
    pub version: u32,
    pub next_submit: u32,
    pub last_ar: u32,
    /// The hours of the round of updates, as "23:00:00".
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default)]
    pub stop: Option<String>,
    pub registered: bool,
    pub fields: Vec<ArField>,
    /// The update list, as "4 - 24, 50".
    #[serde(default)]
    pub updates: String,
    #[serde(default)]
    pub update_count: u64,
    #[serde(default)]
    pub activity: ArActivity,
}

/// `adobe.systems`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct AdobeSystems {
    #[serde(default)]
    pub clients: u32,
    pub systems: Vec<ArSystem>,
}

/// `adobe.system.description`, and other calls that answer `{text}`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Text {
    pub text: String,
}

/// Read a value as `T`, saying which method it came from when it is not.
pub fn parse<T: serde::de::DeserializeOwned>(method: &str, v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("{method}: {e}"))
}

#[cfg(test)]
mod tests;
