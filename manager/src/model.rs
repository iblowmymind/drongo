//! What the management API answers, as types.  Each struct mirrors one
//! method's JSON (see `drongo::api::methods`); states are enums, so a
//! page matches every case.

use serde::Deserialize;
use serde_json::Value;

/// `server.info`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    pub name: String,
    pub description: String,
    pub version: String,
    pub network_number: u64,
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
    pub fn text(self) -> &'static str {
        match self {
            RunState::NotRun => "Not run",
            RunState::Started => "Started",
            RunState::Stopped => "Stopped",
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
    pub fn text(self) -> &'static str {
        match self {
            VolumeState::Closed => "Closed",
            VolumeState::Open => "Open",
            VolumeState::Online => "Online",
        }
    }
}

/// Filing access rights, as the AccessType bits Drongo keeps.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct Rights(pub u8);

impl Rights {
    pub const NAMES: [(u8, &'static str); 5] = [(1, "Read"), (2, "Write"), (4, "Owner"), (8, "Add"), (16, "Remove")];
    pub fn text(self) -> String {
        if self.0 & 31 == 31 {
            return "All".into();
        }
        let names: Vec<&str> = Self::NAMES.iter().filter(|(bit, _)| self.0 & bit != 0).map(|(_, n)| *n).collect();
        if names.is_empty() { "None".into() } else { names.join(", ") }
    }

    /// As `fs.drawer.access.set` takes them: `["read", "add"]`; none
    /// takes the member off the list.
    pub fn list(self) -> Vec<String> {
        Self::NAMES.iter().filter(|(bit, _)| self.0 & bit != 0).map(|(_, n)| n.to_ascii_lowercase()).collect()
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Access {
    pub member: String,
    pub rights: Rights,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Drawer {
    pub name: String,
    pub owner: String,
    /// 0: no limit.
    pub page_limit: u64,
    pub pages: u64,
    pub access: Vec<Access>,
}

impl Drawer {
    /// How full the drawer is, 0 to 1, when it has a limit.
    pub fn fill(&self) -> Option<f32> {
        (self.page_limit > 0).then(|| (self.pages as f32 / self.page_limit as f32).min(1.))
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Volume {
    pub name: String,
    pub state: VolumeState,
    pub drawers: Vec<Drawer>,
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

/// `print.printers`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Printer {
    pub name: String,
    pub queuing: Switch,
    pub printing: Switch,
    pub paper: String,
    pub substitution: String,
    /// The printer it prints on: "4045", or "4850-red", "-green" or
    /// "-blue" for a highlight color printer; a server from before
    /// printers had a model sends none, and has only the 4045.
    #[serde(default = "laser_4045")]
    pub model: String,
    pub pending: u64,
}

fn laser_4045() -> String {
    "4045".into()
}

/// The printers a Print Service can print on, by `model` code.
pub const PRINTER_MODELS: [(&str, &str); 4] = [("4045", "4045 Laser CP"), ("4850-red", "4850 Highlight Color, red"), ("4850-green", "4850 Highlight Color, green"), ("4850-blue", "4850 Highlight Color, blue")];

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
    pub fn text(self) -> &'static str {
        match self {
            JobStatus::Queued => "Queued",
            JobStatus::Formatting => "Formatting",
            JobStatus::Completed => "Completed",
            JobStatus::CompletedWithWarnings => "Completed with warnings",
            JobStatus::Unknown => "Unknown",
            JobStatus::Rejected => "Rejected",
            JobStatus::Aborted => "Aborted",
            JobStatus::Canceled => "Canceled",
            JobStatus::Held => "Held",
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
}

/// `mail.mailboxes`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Mailbox {
    pub name: String,
    pub messages: u64,
    pub new: u64,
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
    pub statistics: PortStatistics,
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
            CircuitState::Stopped => "Stopped".into(),
            CircuitState::Acquired => "Waiting for the other end".into(),
            CircuitState::Up { router, network, .. } => format!("Up to {router} (network {network})"),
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
pub struct BootFile {
    pub name: String,
    pub modified: i64,
    pub length: u64,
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
    /// Whether the file is in the working directory (older servers: true).
    #[serde(default = "yes")]
    pub here: bool,
}

fn yes() -> bool {
    true
}

/// `boot.files`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct BootFiles {
    pub files: Vec<BootFile>,
    pub profile: Vec<BootEntry>,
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

/// A token's scope, least to most.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    Read,
    Operate,
    Admin,
}

impl Scope {
    pub const ALL: [Scope; 3] = [Scope::Read, Scope::Operate, Scope::Admin];
    pub fn name(self) -> &'static str {
        match self {
            Scope::Read => "read",
            Scope::Operate => "operate",
            Scope::Admin => "admin",
        }
    }
    pub fn describe(self) -> &'static str {
        match self {
            Scope::Read => "See everything, change nothing.",
            Scope::Operate => "Also start and stop services, printers and circuits, and cancel documents.",
            Scope::Admin => "Also change configuration, users, volumes and tokens.",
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

/// `tokens.list`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Token {
    pub name: String,
    pub scope: Scope,
    pub created: i64,
    pub last_used: Option<i64>,
}

/// `server.log`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct LogLine {
    pub id: i64,
    pub time: i64,
    pub source: String,
    pub message: String,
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

/// `server.stations`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Station {
    pub id: u64,
    pub peer: String,
}

/// What a profile entry holds (`profile.get`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Kind {
    Text,
    Name,
    Number { min: i64, max: i64 },
    Choice { choices: Vec<String> },
    Address,
    Processor,
    Offset,
    Zone,
}

impl Kind {
    pub fn hint(&self) -> String {
        match self {
            Kind::Text => "Text".into(),
            Kind::Name => "A Clearinghouse name (object:domain:organization)".into(),
            Kind::Number { min, max } => format!("A number from {min} to {max}"),
            Kind::Choice { choices } => format!("One of: {}", choices.join(", ")),
            Kind::Address => "A host:port address".into(),
            Kind::Processor => "A processor number (as 2-852-126-854)".into(),
            Kind::Offset => "A time offset from GMT (as +5:00)".into(),
            Kind::Zone => "A time zone".into(),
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
}

/// `system.version`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Version {
    pub drongo: String,
    pub api: u32,
}

/// The API version this manager was written for.
pub const API_VERSION: u32 = 2;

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
}

impl FileEntry {
    /// The entry's name as a path part: with its version when it has one.
    pub fn path_name(&self) -> String {
        match self.version {
            Some(v) if !self.is_directory => format!("{}!{v}", self.name),
            Some(_) | None => self.name.clone(),
        }
    }
}

/// How a file crosses to or from the manager.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileFormat {
    /// Just the file's bytes (its data segment).
    #[default]
    Raw,
    /// GlobalView PC File Access (NSInterop): the file with all its
    /// attributes, or a folder with everything in it.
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

/// What `fs.file.put` stored.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Stored {
    pub name: String,
    pub version: u32,
    /// Files and folders stored, the top one included.
    pub items: u64,
    /// What a PCFA document had that a drawer file cannot hold, as a
    /// sentence to show.
    #[serde(default)]
    pub not_kept: Option<String>,
}

/// A file as `fs.file.get` sends it.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct FileData {
    pub name: String,
    /// "raw" or "pcfa".
    #[serde(default)]
    pub format: String,
    pub data: String,
}

impl FileData {
    /// The name to save it under: PCFA files get ".pcfa", so they are not
    /// taken for the file itself.
    pub fn file_name(&self) -> String {
        if self.format == FileFormat::Pcfa.api() { format!("{}.pcfa", self.name) } else { self.name.clone() }
    }
}

/// An Interpress font installed on a printer (`print.fonts`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Font {
    pub name: String,
    pub bytes: u64,
}

/// A printed document as PDF (`print.document.pdf`); `pdf` is base64.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Pdf {
    pub id: u64,
    pub name: String,
    pub pdf: String,
}

/// What `genesis.run` answers: the server's new name and network, and
/// an admin token for the manager to keep in place of the setup token.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Genesis {
    pub server: String,
    pub network: u32,
    pub token: String,
}

/// A network number as the server reads what was typed
/// (`genesis.parseNetwork`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct NetworkNumber {
    pub network: u32,
    /// The number written the way the server shows it.
    pub text: String,
}

/// Read a value as `T`, saying which method it came from when it is not.
pub fn parse<T: serde::de::DeserializeOwned>(method: &str, v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("{method}: {e}"))
}

#[cfg(test)]
mod tests;
