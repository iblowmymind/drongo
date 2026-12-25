//! A machine's local network services.
//!
//! Each machine sets up its own services, kept in its configuration's
//! `[localnet]` section, and sees them when its Ethernet is set to Local
//! network services.  Turning a service on gives it to that machine.
//!
//! ```text
//! [localnet]
//! pup_boot = true            Pup boot server (Alto, Dolphin, Dorado; EFTP)
//! xns_boot = true            XNS boot server (8010, 6085)
//! boot_file.1 = xns AA000001 [Cyan]<Cedar6.1>Top>CedarEtherInitialDLion.db
//! file_server = true         Pup FTP and LookupFile
//! file_share.1.on = true
//! file_share.1.server = Cyan
//! file_share.1.name = Cedar6.1
//! file_share.1.dir = /archive/cedar6.1
//! grapevine = true
//! account.1.on = true
//! account.1.user = CedarUser.pa
//! account.1.password = cedar
//! time_offset = -40y       the server's clock against the host's
//! client_name = Workstation
//! ```

use super::{BootFile, PREFIX};
use crate::time::ClockOffset;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A configuration's `section.key` settings (`Config::options`).
pub type Options = BTreeMap<String, String>;

/// Whether a setting reads as on: true, on, yes or 1, any case.
pub fn yes(v: Option<&String>) -> bool {
    v.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "on" | "yes" | "1"))
}

pub fn flag(m: &Options, k: &str) -> bool {
    yes(m.get(&format!("{PREFIX}.{k}")))
}

pub fn flag_default(m: &Options, k: &str, default: bool) -> bool {
    match m.get(&format!("{PREFIX}.{k}")) {
        Some(v) => yes(Some(v)),
        None => default,
    }
}

pub fn boot_enabled(m: &Options) -> bool {
    flag_default(m, "boot_enabled", flag(m, "pup_boot") || flag(m, "xns_boot"))
}

pub fn file_enabled(m: &Options) -> bool {
    flag_default(m, "file_enabled", flag(m, "file_server"))
}

pub fn time_enabled(m: &Options) -> bool {
    flag_default(m, "time_enabled", flag_default(m, "pup_time", true) || flag_default(m, "xns_time", true))
}

/// The XNS domain and organization when none is set, and the server's
/// object name.
pub const DEFAULT_DOMAIN: &str = "Dunnock";
pub const DEFAULT_SERVER: &str = "Dunnock";
pub const DEFAULT_ORGANIZATION: &str = "Xerox";

pub fn auth_enabled(m: &Options) -> bool {
    flag_default(m, "auth_enabled", flag(m, "grapevine"))
}

/// Which service protocols a client can speak (a machine model knows
/// some of Pup and XNS, not always both).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub pup_boot: bool,
    pub xns_boot: bool,
    pub pup_ftp: bool,
    pub xns_file: bool,
    pub pup_time: bool,
    pub xns_time: bool,
    pub pup_grapevine: bool,
    pub xns_clearinghouse: bool,
}

impl Capabilities {
    pub const fn has_boot(self) -> bool { self.pup_boot || self.xns_boot }
    pub const fn has_file(self) -> bool { self.pup_ftp || self.xns_file }
    pub const fn has_time(self) -> bool { self.pup_time || self.xns_time }
    pub const fn has_auth(self) -> bool { self.pup_grapevine || self.xns_clearinghouse }
    pub const fn has_pup(self) -> bool { self.pup_boot || self.pup_ftp || self.pup_time || self.pup_grapevine }
}

/// One row of the shared folders table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShareRow {
    pub on: bool,
    pub server: String,
    pub name: String,
    pub dir: String,
}

impl ShareRow {
    /// `Server:Volume`, which two rows must not share.
    pub fn key(&self) -> String {
        let vol = if self.name.trim().is_empty() {
            super::store::Share::default_name(std::path::Path::new(self.dir.trim()))
        } else {
            self.name.trim().to_string()
        };
        format!("{}:{}", self.server.trim(), vol)
    }
}

/// The table as stored, rows with empty fields included.
pub fn share_rows(m: &Options) -> Vec<ShareRow> {
    let mut rows = Vec::new();
    for n in 1.. {
        let g = |f: &str| m.get(&format!("{PREFIX}.file_share.{n}.{f}")).cloned();
        let (name, dir, server, on) = (g("name"), g("dir"), g("server"), g("on"));
        if name.is_none() && dir.is_none() && server.is_none() {
            break;
        }
        rows.push(ShareRow {
            on: on.as_ref().is_none_or(|v| yes(Some(v))),
            server: server.unwrap_or_default(),
            name: name.unwrap_or_default(),
            dir: dir.unwrap_or_default(),
        });
    }
    rows
}

pub fn set_share_rows(m: &mut Options, rows: &[ShareRow]) {
    let head = format!("{PREFIX}.file_share.");
    m.retain(|k, _| !k.starts_with(&head));
    for (n, r) in rows.iter().enumerate() {
        let n = n + 1;
        m.insert(format!("{head}{n}.on"), r.on.to_string());
        m.insert(format!("{head}{n}.server"), r.server.clone());
        m.insert(format!("{head}{n}.name"), r.name.clone());
        m.insert(format!("{head}{n}.dir"), r.dir.clone());
    }
}

/// One registration in the machine's Grapevine table.
#[derive(Clone, Default, PartialEq)]
pub struct Account {
    pub on: bool,
    pub user: String,
    pub password: String,
}

pub fn accounts(m: &Options) -> Vec<Account> {
    let mut rows = Vec::new();
    for n in 1.. {
        let get = |field: &str| m.get(&format!("{PREFIX}.account.{n}.{field}"));
        let (user, password, on) = (get("user"), get("password"), get("on"));
        if user.is_none() && password.is_none() && on.is_none() {
            break;
        }
        rows.push(Account {
            on: on.is_none() || yes(on),
            user: user.cloned().unwrap_or_default(),
            password: password.cloned().unwrap_or_default(),
        });
    }
    // Existing profiles have a single, unnumbered registration.
    if rows.is_empty() {
        let user = m.get("localnet.user");
        let password = m.get("localnet.password");
        if user.is_some() || password.is_some() {
            rows.push(Account {
                on: true,
                user: user.cloned().unwrap_or_default(),
                password: password.cloned().unwrap_or_default(),
            });
        }
    }
    rows
}

pub fn set_accounts(m: &mut Options, rows: &[Account]) {
    let head = format!("{PREFIX}.account.");
    m.retain(|k, _| !k.starts_with(&head));
    m.remove("localnet.user");
    m.remove("localnet.password");
    for (index, row) in rows.iter().enumerate() {
        let n = index + 1;
        m.insert(format!("{head}{n}.on"), row.on.to_string());
        m.insert(format!("{head}{n}.user"), row.user.clone());
        m.insert(format!("{head}{n}.password"), row.password.clone());
    }
}

/// Explicit rows in their configured order.
pub fn custom_boot_rows(m: &Options) -> Vec<String> {
    let mut rows = Vec::new();
    for n in 1.. {
        match m.get(&format!("{PREFIX}.boot_file.{n}")) {
            Some(v) => rows.push(v.clone()),
            None => break,
        }
    }
    rows
}

pub fn set_boot_rows(m: &mut Options, rows: &[String]) {
    let head = format!("{PREFIX}.boot_file.");
    m.retain(|k, _| !k.starts_with(&head));
    for (n, r) in rows.iter().enumerate() {
        m.insert(format!("{head}{}", n + 1), r.clone());
    }
    m.insert(format!("{PREFIX}.boot_files_set"), "true".into());
}

/// What a network service says in the server log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogLine {
    /// Something was done.
    Event(String),
    /// Something failed: the line is marked so.
    Failure(String),
}

/// Takes a line of the server log and its source, by which it is shown.
pub type Logger = std::sync::Arc<dyn Fn(&str, LogLine) + Send + Sync>;

/// The services a machine sees.
#[derive(Clone, Default)]
pub struct Services {
    pub pup_boot: bool,
    pub xns_boot: bool,
    pub boot_files: Vec<BootFile>,
    pub file_server: bool,
    /// XNS Filing over the same shared folders.
    pub xns_filing: bool,
    pub shares: Vec<super::store::Share>,
    pub pup_time: bool,
    pub xns_time: bool,
    /// The Time server clock's signed offset from the host's.
    pub time_offset: ClockOffset,
    /// The folder of the 3 Mb Ethernet boot server: `<octal>.eb` and
    /// `<octal>.boot` files, BootDirectory, BreathOfLife.
    pub boot_dir: Option<std::path::PathBuf>,
    /// The zone time answers give; None gives Pup Pacific time and XNS
    /// Greenwich time, as before there was a setting.
    pub zone: Option<crate::time::Zone>,
    pub grapevine: bool,
    /// The XNS Clearinghouse and Authentication services, for the domain
    /// and organization named.
    pub clearinghouse: bool,
    pub xns_domain: String,
    pub xns_organization: String,
    pub accounts: Vec<Account>,
    pub client_name: String,
    /// The Clearinghouse database to serve; None makes one from `accounts`.
    pub directory: Option<std::sync::Arc<crate::chs::Database>>,
    /// The server's object name in the Clearinghouse.
    pub server_object: String,
    /// The server's description, as its Clearinghouse entry gives it.
    pub server_description: String,
    /// Online volumes, drawers or not: a volume with no drawer yet is
    /// still a File Service a workstation can log on to.
    pub online_volumes: Vec<String>,
    /// Access lists and page limits of file drawers; a drawer with none
    /// is open to everyone without limit.
    pub drawer_policy: Vec<DrawerPolicy>,
    /// The File Service's connections and statistics, kept by the server.
    pub filing_activity: Option<std::sync::Arc<crate::xns::filing::activity::Activity>>,
    /// Where started traces (the Courier trace) are written.
    pub traces: Option<std::sync::Arc<crate::trace::Traces>>,
    /// Where the services' Ethernet frames are counted.
    pub ethernet: Option<std::sync::Arc<crate::net::EtherStats>>,
    /// The Clearinghouse and Authentication counters, kept by the server.
    pub directory_counters: Option<std::sync::Arc<crate::xns::Counters>>,
    /// The Print Service's printers and queue; None serves no printing.
    pub spooler: Option<std::sync::Arc<crate::print::spooler::Spooler>>,
    /// The Mail Service's mailboxes and messages; None serves no mail.
    pub mail: Option<std::sync::Arc<crate::mail::Store>>,
    /// The Librarian Service's databases, when it is started.
    pub librarian: Option<std::sync::Arc<crate::librarian::Store>>,
    /// The Adobe Service's AR systems, when it is started.
    pub adobe: Option<std::sync::Arc<crate::adobe::Store>>,
    /// The PC File Service.
    pub pcfs: Option<std::sync::Arc<crate::pcfs::service::Service>>,
    /// Where GAP terminal sessions go (Remote System Administration, RS-232C
    /// lines); None refuses them.
    pub gateway: Option<std::sync::Arc<dyn crate::xns::gap::Gateway>>,
    /// The Executive on forms.
    pub executives: Option<std::sync::Arc<dyn crate::xns::salient::Executives>>,
    /// What the server does with messages and event reports other
    /// machines send it (Asynchronous Messages, Event Site Notification).
    pub events: Option<std::sync::Arc<dyn crate::xns::Events>>,
    /// The event recipients Event Site Registration keeps; None serves no
    /// Event Site Registration.
    pub esr: Option<std::sync::Arc<crate::esr::Store>>,
    /// The server's Executive, services and log, for Network Management;
    /// None when there is no Executive.
    pub netmgt: Option<std::sync::Arc<dyn crate::xns::netmgt::Host>>,
    /// The server log's watchers and the log, for LogWatch; None serves
    /// no LogWatch.
    pub logwatch: Option<crate::xns::logwatch::Served>,
    /// The echo tests between servers and the counters other servers may
    /// ask for; None serves no diagnostics.
    pub diagnostics: Option<crate::xns::diagnostics::Served>,
    /// The Internetwork Routing Service's router, while it is started:
    /// packets for other networks go through it.
    pub router: Option<std::sync::Arc<dyn Router>>,
    /// Where this server's own connections to other servers start.
    pub client: Option<std::sync::Arc<crate::xns::client::Endpoint>>,
    /// The External Communication Service is started: the server is
    /// registered as one, so workstations find its RS-232-C ports.
    pub external_communication: bool,
    /// The Interactive Terminal Service is started (registered as one).
    pub interactive_terminal: bool,
    /// The server's XNS network and processor numbers.
    pub here: crate::xns::idp::Here,
    /// The Pup network number (0 means the default, `PUP_NET`).
    pub pup_net: u8,
    /// Whether the Pup Service itself is started (gateway info, name lookup, echo).
    pub pup: bool,
    /// Where what the network services log goes.
    pub logger: Option<Logger>,
    /// Where boot requests are counted (List Boot Statistics) and kept.
    pub boot_stats: std::sync::Arc<crate::boot_service::Stats>,
    /// When the server started (Unix seconds): the boot time Network
    /// Management reports.
    pub started: i64,
}

/// What a file drawer allows, and to whom.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrawerPolicy {
    /// The drawer's folder (a share's `dir`).
    pub dir: std::path::PathBuf,
    /// Members (names or patterns, "object:domain:organization") and their
    /// rights, as `volumes::rights` bits.
    pub access: Vec<(String, u8)>,
    /// Disk pages; 0 is no limit.
    pub page_limit: u32,
    /// Who owns it ("object:domain:organization"), as the administrator
    /// named them.
    pub owner: String,
}

impl Services {
    /// Only the services a client speaking `caps` can use.
    pub fn limited_to(mut self, caps: Capabilities) -> Services {
        self.pup_boot &= caps.pup_boot;
        self.xns_boot &= caps.xns_boot;
        self.file_server &= caps.pup_ftp;
        self.xns_filing &= caps.xns_file;
        self.pup_time &= caps.pup_time;
        self.xns_time &= caps.xns_time;
        self.grapevine &= caps.pup_grapevine;
        self.clearinghouse &= caps.xns_clearinghouse;
        self
    }

    pub fn from_options(o: &Options) -> Services {
        let shares: Vec<_> = share_rows(o)
            .into_iter()
            .filter(|r| r.on && !r.dir.trim().is_empty())
            .map(|r| {
                let dir = PathBuf::from(r.dir.trim());
                let volume = super::store::Share::volume_name(&r.name, &dir);
                super::store::Share { server: r.server.trim().to_string(), volume, dir }
            })
            .collect();
        let get = |k: &str| o.get(&format!("{PREFIX}.{k}")).cloned().unwrap_or_default();
        let boot_on = boot_enabled(o);
        let file_on = file_enabled(o);
        let time_on = time_enabled(o);
        let auth_on = auth_enabled(o);
        Services {
            pup_boot: boot_on && flag(o, "pup_boot"),
            xns_boot: boot_on && flag(o, "xns_boot"),
            boot_files: custom_boot_rows(o).iter().filter_map(|r| BootFile::parse(r)).collect(),
            file_server: file_on && flag(o, "file_server"),
            xns_filing: file_on && flag(o, "xns_filing"),
            shares,
            pup_time: time_on && flag_default(o, "pup_time", true),
            xns_time: time_on && flag_default(o, "xns_time", true),
            time_offset: o.get("localnet.time_offset").and_then(|v| ClockOffset::parse(v)).unwrap_or_default(),
            zone: None,
            boot_dir: None,
            grapevine: auth_on && flag(o, "grapevine"),
            clearinghouse: auth_on && flag(o, "xns_clearinghouse"),
            xns_domain: Some(get("xns_domain")).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| DEFAULT_DOMAIN.into()),
            xns_organization: Some(get("xns_organization")).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| DEFAULT_ORGANIZATION.into()),
            accounts: accounts(o),
            client_name: Some(get("client_name")).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "Workstation".into()),
            directory: None,
            server_object: DEFAULT_SERVER.into(),
            server_description: String::new(),
            online_volumes: Vec::new(),
            drawer_policy: Vec::new(),
            filing_activity: None,
            traces: None,
            ethernet: None,
            directory_counters: None,
            spooler: None,
            mail: None,
            librarian: None,
            adobe: None,
            pcfs: None,
            boot_stats: Default::default(),
            started: 0,
            here: Default::default(),
            pup_net: crate::PUP_NET,
            pup: false,
            logger: None,
            gateway: None,
            executives: None,
            events: None,
            esr: None,
            netmgt: None,
            logwatch: None,
            diagnostics: None,
            external_communication: false,
            interactive_terminal: false,
            router: None,
            client: None,
        }
    }

    pub fn has_pup(&self) -> bool {
        self.pup || self.pup_boot || self.file_server || self.pup_time || self.grapevine
    }

    /// Whether there are other servers to keep in step with.
    pub fn in_system(&self) -> bool {
        self.directory.as_ref().is_some_and(|d| d.servers().len() > 1)
    }

    pub fn any(&self) -> bool {
        self.pup || self.pup_boot || self.xns_boot || self.file_server || self.pup_time || self.xns_time || self.grapevine || self.clearinghouse || self.xns_filing || self.spooler.is_some() || self.mail.is_some() || self.gateway.is_some() || self.librarian.is_some() || self.adobe.is_some() || self.pcfs.is_some() || self.in_system()
    }
}

/// A router to other networks (the Internetwork Routing Service).
pub trait Router: Send + Sync {
    /// An IDP packet for another network: whether the router took it.
    fn forward(&self, idp: &[u8]) -> bool;
    /// The networks reached through it and their hops from here.
    fn routes(&self) -> Vec<([u8; 4], u16)>;
    /// Where packets from other networks for this one go.
    fn attach(&self, deliver: std::sync::Arc<dyn Fn(&[u8]) + Send + Sync>);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services() {
        let mut o = Options::new();
        o.insert("localnet.file_server".into(), "true".into());
        o.insert("localnet.pup_boot".into(), "true".into());
        o.insert("localnet.time_offset".into(), "-40y+2d-3h".into());
        set_share_rows(
            &mut o,
            &[
                ShareRow { on: true, server: "Cyan".into(), name: "Cedar6.1".into(), dir: "/a".into() },
                ShareRow { on: false, server: "Ivy".into(), name: "CedarUser".into(), dir: "/b".into() },
                ShareRow { on: true, server: "".into(), name: "".into(), dir: "/c/Lisp".into() },
            ],
        );
        let s = Services::from_options(&o);
        assert!(s.pup_boot && !s.xns_boot && s.file_server && !s.grapevine);
        assert_eq!(s.time_offset, ClockOffset { years: -40, days: 2, hours: -3, ..ClockOffset::default() });
        assert_eq!(s.shares.iter().map(|s| (s.server.as_str(), s.volume.as_str())).collect::<Vec<_>>(), [("Cyan", "Cedar6.1"), ("", "Lisp")]);
    }

    #[test]
    fn a_client_sees_only_the_services_its_protocols_reach() {
        let mut o = Options::new();
        for k in ["pup_boot", "xns_boot", "file_server", "grapevine"] {
            o.insert(format!("localnet.{k}"), "true".into());
        }
        let xns_only = Capabilities { xns_boot: true, xns_file: true, xns_time: true, xns_clearinghouse: true, ..Capabilities::default() };
        let s = Services::from_options(&o).limited_to(xns_only);
        assert!(!s.pup_boot && s.xns_boot && !s.file_server && !s.grapevine && !s.pup_time && s.xns_time);
    }

    #[test]
    fn editing_legacy_registration_preserves_rows_and_allows_removing_the_last_user() {
        let mut o = Options::new();
        o.insert("localnet.user".into(), "First.pa".into());
        o.insert("localnet.password".into(), "first".into());
        let mut rows = accounts(&o);
        assert!(rows.len() == 1 && rows[0].on && rows[0].user == "First.pa" && rows[0].password == "first");
        rows[0].on = false;
        rows.push(Account { on: true, user: "Second.pa".into(), password: "second".into() });
        set_accounts(&mut o, &rows);
        assert!(Services::from_options(&o).accounts == rows);
        set_accounts(&mut o, &[]);
        assert!(accounts(&o).is_empty());
    }
}
