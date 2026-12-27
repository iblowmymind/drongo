//! Genesis: setting up a new prefix, as a new Services server is set up
//! at its first boot (Services Installation and Setup Guide, step 7, and
//! the Clearinghouse Genesis of step 9).  A prefix has no name, network
//! number or administrator until genesis gives it them; the server does
//! not start before.
//!
//! Genesis asks for the network number, the server's fully qualified
//! name and description, and the first administrator: a user in the
//! server's domain, with a password and a home File Service.  It makes
//! the organization and domain, registers the administrator with that
//! home File Service, and puts them on both access lists.  It makes no
//! volume, printer or anything else.  It enables the Clearinghouse
//! Service, which other machines ask for every name; an administrator sets
//! up and enables the rest, as on a new Services server.
//!
//! Only the first server of a network goes through genesis.  Another one
//! joins it ([`join`]): an administrator's name and password there let it
//! in, and the domains, users and services known there are known to it.
//! Its Clearinghouse Service is enabled only if its domain is new, which no
//! other server then answers for.

use crate::chs::stored::Clock;
use crate::chs::system::Member;
use crate::catalog::Service;
use crate::chs::{self, Name, Scope};
use crate::exec::{self, term::Term, Echo, Stop};
use crate::prefix::profile::{self, NETWORK, SERVER, TIME};
use crate::net::{self, Port};
use crate::prefix::Prefix;
use crate::time::ClockOffset;
use crate::xns::client::Endpoint;
use crate::xns::idp::{Addr, Here};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Reserved: no network (0) and every network (all ones).
const MAX_NETWORK: u64 = 0xffff_fffe;
/// The first administrator's shortest password (SDS 14 GVDS
/// GenesisUtilImpl.Apply refuses fewer than 6 characters).
const MIN_PASSWORD: usize = 6;

/// A network number as Services and SDS take one: decimal (`1510`), the
/// Xerox form in groups of three digits (`1-510`).  Services 11.2 drops
/// the dashes and reads the digits that are left, so `1-34` is 134 (seen
/// on a real Services 11.2 server, which then shows it as 0-134), hexadecimal with an `H` or `0x`
/// (`5E6H`, `0x5e6`, as the SDS Genesis file keeps it), or octal with a
/// `B` (`2746B`, as Mesa writes it).
pub fn parse_network(text: &str) -> Result<u32, &'static str> {
    let t = text.trim();
    if t.is_empty() {
        return Err("Please enter network number");
    }
    let n = if let Some(h) = t.strip_suffix(['h', 'H']).or_else(|| t.strip_prefix("0x")).or_else(|| t.strip_prefix("0X")) {
        u64::from_str_radix(h, 16).ok()
    } else if let Some(o) = t.strip_suffix(['b', 'B']) {
        u64::from_str_radix(o, 8).ok()
    } else {
        let groups: Vec<&str> = t.split('-').collect();
        if !groups.iter().all(|g| !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit())) {
            return Err("Invalid network number.");
        }
        groups.concat().bytes().try_fold(0u64, |n, b| n.checked_mul(10)?.checked_add(u64::from(b - b'0')))
    };
    match n {
        Some(n) if (1..=MAX_NETWORK).contains(&n) => Ok(n as u32),
        Some(_) => Err("A network number is 1 to 4-294-967-294."),
        None => Err("Invalid network number."),
    }
}

/// The first administrator genesis registers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Admin {
    /// The user's name; a bare name is in the server's domain.
    pub name: String,
    pub password: String,
    pub description: String,
}

/// What genesis is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Genesis {
    pub network: u32,
    /// The Ethernet adapter the server is on; without one it hosts a
    /// NetHub.
    pub adapter: Option<String>,
    /// `object:domain:organization`.
    pub server: String,
    pub description: String,
    pub admin: Admin,
    /// The administrator's home File Service; a bare name is in the
    /// server's domain.  Only named: no volume is made for it.
    pub file_service: String,
}

/// What genesis refused, and which answer it was about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub field: &'static str,
    pub reason: String,
}

fn problem(field: &'static str, reason: impl Into<String>) -> Problem {
    Problem { field, reason: reason.into() }
}

/// Whether genesis has given the prefix its name.
pub fn done(p: &Prefix) -> bool {
    p.get(SERVER, "Server Name").is_some_and(|n| !n.trim().is_empty())
}

/// A name typed at genesis: fully qualified, or completed with `domain`.
fn qualify(field: &'static str, s: &str, domain: &Name) -> Result<Name, Problem> {
    let n = Name::parse(s.trim(), domain);
    chs::check_name(&n, chs::Which::First).map_err(|_| problem(field, "Name is too long or contains illegal characters."))?;
    if n.object.is_empty() || n.object.contains('*') {
        return Err(problem(field, "Please enter a name."));
    }
    Ok(n)
}

/// Check a server's name and description; the name and its domain come
/// back.
fn check_server(name: &str, description: &str) -> Result<(Name, Name), Problem> {
    let server = profile::check(profile::Kind::Name, name).map_err(|e| problem("server", e))?;
    let server = qualify("server", &server, &Name::default())?;
    if description.len() > 100 {
        return Err(problem("description", "A description is at most 100 characters."));
    }
    let here = Name::new("", &server.domain, &server.organization);
    Ok((server, here))
}

/// Check what genesis is told; the names come back fully qualified
/// (server, administrator, File Service).
fn check(g: &Genesis) -> Result<(Name, Name, Name), Problem> {
    if !(1..=MAX_NETWORK).contains(&u64::from(g.network)) {
        return Err(problem("network", "A network number is 1 to 4-294-967-294."));
    }
    // In the order SDS 14 GVDS GenesisUtilImpl.Apply checks them: the
    // server's name and description, the administrator's name, password
    // (6 to 40 characters) and description, then the home File Service.
    let (server, here) = check_server(&g.server, &g.description)?;
    let admin = qualify("admin.name", &g.admin.name, &here)?;
    if g.admin.password.is_empty() {
        return Err(problem("admin.password", "Please enter a password."));
    }
    if g.admin.password.len() < MIN_PASSWORD {
        return Err(problem("admin.password", "A password is at least 6 characters."));
    }
    if g.admin.password.len() > 40 {
        return Err(problem("admin.password", "A password is at most 40 characters."));
    }
    if g.admin.description.len() > 100 {
        return Err(problem("admin.description", "A description is at most 100 characters."));
    }
    let fs = qualify("fileService", &g.file_service, &here)?;
    Ok((server, admin, fs))
}

/// A processor number of Xerox's own block (00-00-AA), random.
fn random_processor() -> [u8; 6] {
    let r = crate::prefix::secret::random::<3>().unwrap_or([0, 0, 0x86]);
    [0, 0, 0xAA, r[0], r[1], r[2]]
}

/// Set up the prefix.  Genesis runs once: a prefix it has named is
/// refused.
pub fn run(p: &Prefix, g: &Genesis) -> Result<(), Problem> {
    if done(p) {
        return Err(problem("server", "Genesis has already been done on this prefix."));
    }
    let (server, admin, fs) = check(g)?;
    let wire = g.adapter.as_deref().map(Wire::adapter).transpose()?;
    if let Some(w) = &wire {
        // Opened to see that it can be.
        w.port(random_processor())?;
    }
    let failed = |e: &dyn std::fmt::Display| problem("server", e.to_string());
    let db = chs::Database::open(&p.path("chs/config.db"), p.sealer.clone(), Name::new("", &server.domain, &server.organization)).map_err(|e| failed(&e))?;
    let ch = |e: chs::Error| problem("admin.name", crate::exec::chs::problem(&e));
    db.create_organization(&server.organization).map_err(ch)?;
    db.create_domain(&server.organization, &server.domain).map_err(ch)?;
    if admin.domain != server.domain || admin.organization != server.organization {
        db.create_organization(&admin.organization).map_err(ch)?;
        db.create_domain(&admin.organization, &admin.domain).map_err(ch)?;
    }
    crate::xns::add_user(&db, &admin, &g.admin.password, Some(&fs), &g.admin.description).map_err(ch)?;
    for scope in [Scope::Domain(server.organization.clone(), server.domain.clone()), Scope::Organization(server.organization.clone())] {
        db.set_acl(&scope, chs::AccessList::Administrators, &admin, true).map_err(ch)?;
    }
    let set = |entry: &str, value: &str| p.set(SERVER, entry, value).map_err(|e| failed(&e));
    set("Network Number", &g.network.to_string())?;
    // The processor number only has to be unique on the network: Drongo
    // picks one rather than asking.
    set("Processor Number", &profile::format_processor(random_processor()))?;
    set("Server Description", g.description.trim())?;
    p.set_active(Service::Clearinghouse, true).map_err(|e| failed(&e))?;
    if let Some(w) = wire {
        w.keep(p)?;
    }
    // The name goes last: it is what marks genesis done.
    set("Server Name", &server.to_string())?;
    p.log("Genesis", &format!("{server} on network {}; administrator {admin}", exec::format::number(u64::from(g.network))));
    Ok(())
}

/// The Ethernet a server comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wire {
    /// The NetHub at `host:port`.
    NetHub(String),
    /// The one an adapter of this computer is on, by the adapter's name.
    Adapter(String),
}

impl Wire {
    pub fn hub(address: &str) -> Result<Wire, Problem> {
        match profile::check(profile::Kind::Address, address).map_err(|e| problem("hub", e))? {
            a if a.is_empty() => Err(problem("hub", "Please enter the NetHub's address.")),
            a => Ok(Wire::NetHub(a)),
        }
    }

    pub fn adapter(name: &str) -> Result<Wire, Problem> {
        match name.trim() {
            "" => Err(problem("adapter", "Please choose an Ethernet adapter.")),
            n => Ok(Wire::Adapter(n.into())),
        }
    }

    /// A place on it for the address `host`.
    fn port(&self, host: [u8; 6]) -> Result<Port, Problem> {
        match self {
            Wire::NetHub(at) => {
                // Said at once, where a joined port would go on trying.
                let there = std::net::TcpStream::connect(at).and_then(|_| net::hub::join(at));
                there.map_err(|e| problem("hub", format!("No NetHub at {at}: {e}.")))
            }
            Wire::Adapter(name) => net::pcap::port(name, host).map_err(|e| problem("adapter", e)),
        }
    }

    /// Set the profile to it.
    fn keep(&self, p: &Prefix) -> Result<(), Problem> {
        let (how, entry, value, field) = match self {
            Wire::NetHub(at) => ("Join NetHub", "NetHub Address", at, "hub"),
            Wire::Adapter(name) => ("Ethernet Adapter", "Ethernet Adapter", name, "adapter"),
        };
        p.set(NETWORK, "Attachment", how).and_then(|()| p.set(NETWORK, entry, value)).map_err(|e| problem(field, e.to_string()))
    }
}

/// What a server that joins a network is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Join {
    /// Where the network's servers are.
    pub wire: Wire,
    /// `object:domain:organization`; the domain and the organization may
    /// be new.
    pub server: String,
    pub description: String,
    /// An administrator of the server's domain, or of the network when the
    /// domain is new, and the password.
    pub admin: String,
    pub password: String,
}

/// This machine on a network before it is a server: it can ask, and answers
/// nothing.
struct Visitor {
    client: Arc<Endpoint>,
    stop: Arc<AtomicBool>,
}

impl Visitor {
    fn enter(wire: &Wire, here: Here) -> Result<Visitor, Problem> {
        let port = wire.port(here.host)?;
        let client = Endpoint::new();
        let services = crate::services::Services { pup_time: false, xns_time: false, client: Some(client.clone()), here, ..crate::services::Services::from_options(&Default::default()) };
        let stop = Arc::new(AtomicBool::new(false));
        net::run_services(crate::LocalLink::shared(services, 0), port, stop.clone());
        Ok(Visitor { client, stop })
    }
}

impl Drop for Visitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// A network found: its number, and the servers that answer
/// for its Clearinghouse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub network: u32,
    pub servers: Vec<Addr>,
}

/// Look for the network of the servers on `wire`.
pub fn find(wire: &Wire) -> Result<Found, Problem> {
    let v = Visitor::enter(wire, Here { net: [0; 4], host: random_processor() })?;
    // A hub takes a moment to know a new station.
    let servers = (0..3).map(|_| crate::xns::client::clearinghouse::find_clearinghouses(&v.client)).find(|s| !s.is_empty()).unwrap_or_default();
    match servers.first() {
        Some(a) => Ok(Found { network: u32::from_be_bytes(a.net), servers }),
        None => Err(match wire {
            Wire::NetHub(at) => problem("hub", format!("No Clearinghouse answered on the NetHub at {at}.")),
            Wire::Adapter(_) => problem("adapter", "No Clearinghouse answered on that Ethernet adapter."),
        }),
    }
}

/// The profile entry that sets the server's clock against this machine's.
const OFFSET: &str = "Clock Offset";

/// The offset to go by on a network: a new server takes the time its Time
/// Service tells, if that is not what `set` makes it.
fn network_clock(client: &Arc<Endpoint>, set: ClockOffset) -> ClockOffset {
    let here = crate::store::now_unix();
    match crate::xns::client::time::on_network(client) {
        Some(there) if (there - set.apply(here)).abs() >= 60 => ClockOffset::between(here, there),
        _ => set,
    }
}

/// Set up the prefix as one more server of the network on `g.wire`,
/// found with [`find`].  Its domain is made if it is new, and this server then
/// keeps it.
pub fn join(p: &Prefix, g: &Join, network: &Found) -> Result<(), Problem> {
    if done(p) {
        return Err(problem("server", "Genesis has already been done on this prefix."));
    }
    let (server, _) = check_server(&g.server, &g.description)?;
    let admin = qualify("admin.name", &g.admin, &Name::new("", &server.domain, &server.organization))?;
    let failed = |e: &dyn std::fmt::Display| problem("server", e.to_string());
    let ch = |e: chs::Error| problem("server", crate::exec::chs::problem(&e));
    // One that asked before and did not get to the end is the same server.
    let default = profile::find(SERVER, "Processor Number").map_or("", |e| e.default);
    let kept = p.get(SERVER, "Processor Number").filter(|n| n != default).and_then(|n| profile::parse_processor(&n));
    let host = kept.unwrap_or_else(random_processor);
    let set = |section: &str, entry: &str, value: &str| p.set(section, entry, value).map_err(|e| failed(&e));
    set(SERVER, "Processor Number", &profile::format_processor(host))?;
    let me = Member { name: server.clone(), network: network.network, processor: host, clearinghouse: false };
    let v = Visitor::enter(&g.wire, Here { net: network.network.to_be_bytes(), host })?;
    let offset = network_clock(&v.client, p.get(TIME, OFFSET).and_then(|o| ClockOffset::parse(&o)).unwrap_or_default());
    let db = chs::Database::open(&p.path("chs/config.db"), p.sealer.clone(), Name::new("", &server.domain, &server.organization)).map_err(|e| failed(&e))?;
    db.stamp_with(host).map_err(ch)?;
    let letting = crate::xns::peers::Admin { name: &admin, password: &g.password };
    let other = crate::server::peers::enter(&v.client, &db, &network.servers, &me, &[], letting, Clock(crate::server_clock_offset(offset))).map_err(|e| problem("admin.name", e.to_string()))?;
    let admin = db.distinguished(&admin).unwrap_or(admin);
    let new_organization = !db.organization_exists(&server.organization);
    if !db.domain_exists(&server.organization, &server.domain) {
        db.create_organization(&server.organization).map_err(ch)?;
        db.create_domain(&server.organization, &server.domain).map_err(ch)?;
        db.set_acl(&Scope::Domain(server.organization.clone(), server.domain.clone()), chs::AccessList::Administrators, &admin, true).map_err(ch)?;
        if new_organization {
            db.set_acl(&Scope::Organization(server.organization.clone()), chs::AccessList::Administrators, &admin, true).map_err(ch)?;
        }
        db.add_keeper(&server.organization, &server.domain, &server).map_err(ch)?;
        p.set_active(Service::Clearinghouse, true).map_err(|e| failed(&e))?;
    }
    g.wire.keep(p)?;
    if !offset.is_zero() {
        set(TIME, OFFSET, &offset.to_string())?;
    }
    set(SERVER, "Network Number", &network.network.to_string())?;
    set(SERVER, "Server Description", g.description.trim())?;
    set(SERVER, "Server Name", &server.to_string())?;
    p.log("Genesis", &format!("{server} joined the network of {other}, let in by {admin}"));
    Ok(())
}

/// Genesis at a terminal, as a new server's first boot asks: how it is on
/// its Ethernet (a Drongo addition), the network number, the server's name and description, then the first
/// administrator.  A server that is not the network's first joins it.  Ctrl-C starts a question over; the user going away
/// (or genesis done elsewhere) ends it with Err.
pub fn dialog(p: &Prefix, term: &mut dyn Term) -> Result<(), Stop> {
    let ask = |term: &mut dyn Term, prompt: &str, echo: Echo| -> Result<String, Stop> {
        loop {
            match exec::ask_on(term, prompt, echo, "") {
                Err(Stop::Cancel) => continue,
                r => return r,
            }
        }
    };
    let yes = |term: &mut dyn Term, q: &str| -> Result<bool, Stop> {
        loop {
            match ask(term, q, Echo::Plain)?.to_ascii_lowercase().as_str() {
                "y" | "yes" => return Ok(true),
                "n" | "no" => return Ok(false),
                _ => {}
            }
        }
    };
    // A real server hears its network's number, or that there is none, from
    // the Ethernet; a new Drongo is on no network yet.
    if !yes(term, "Is this the first server on the network? (Y/N)")? {
        return join_dialog(p, term, &ask, &yes);
    }
    let adapter = match ask_attachment(term)? {
        Attached::NetHub => None,
        Attached::Adapter(name) => Some(name),
    };
    term.put("Network number not available.\nPlease enter network number\n")?;
    let network = loop {
        match parse_network(&ask(term, "    Network number", Echo::Plain)?) {
            Ok(n) => break n,
            Err(e) => term.put(&format!("{e}\n"))?,
        }
    };
    term.put(&format!("Server is attached to network number {}.\n", exec::format::number(u64::from(network))))?;
    let (server, description) = ask_server(term, &ask, &yes)?;
    let here = Name::parse(&server, &Name::default());
    term.put(&format!("Server has entered Genesis mode\nPlease enter the first administrator of {}:{}.\n", here.domain, here.organization))?;
    loop {
        let first = ask(term, "First Name (and Middle Name, if desired)", Echo::Plain)?;
        let last = ask(term, "Last Name", Echo::Plain)?;
        let name = [first.trim(), last.trim()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ");
        let password = loop {
            let a = ask(term, "Password", Echo::Hidden)?;
            let b = ask(term, "Password again", Echo::Hidden)?;
            if a.is_empty() {
                term.put("Please enter a password.\n")?;
            } else if a != b {
                term.put("The passwords do not match.\n")?;
            } else {
                break a;
            }
        };
        let admin_description = ask(term, "Description", Echo::Plain)?;
        // Services gives this question no help; "?" says what it names
        // (a Drongo addition).
        let help = format!("The File Service that keeps this administrator's desktop and files: a volume of this\nserver (Create Volume, then Online Volume) or of another. Genesis only records the\nname. A name without a domain and organization is in {}:{}.", here.domain, here.organization);
        let file_service = loop {
            match exec::ask_helped(term, "\"Home\" File Service", Echo::Plain, "", &mut |t| t.put(&format!("{help}\n"))) {
                Err(Stop::Cancel) => continue,
                Ok(name) if name.is_empty() => continue,
                r => break r?,
            }
        };
        if !yes(term, "Confirm this User information? (Y/N)")? {
            continue;
        }
        let g = Genesis { network, adapter: adapter.clone(), server: server.clone(), description: description.clone(), admin: Admin { name, password, description: admin_description }, file_service };
        match run(p, &g) {
            Ok(()) => {
                let n = p.get(SERVER, "Server Name").unwrap_or_default();
                term.put(&format!("Done.  {n} is set up.\n"))?;
                return Ok(());
            }
            Err(e) if done(p) => {
                term.put(&format!("{}\n", e.reason))?;
                return Ok(());
            }
            Err(e) => term.put(&format!("{}\n", e.reason))?,
        }
    }
}

type Ask<'a> = &'a dyn Fn(&mut dyn Term, &str, Echo) -> Result<String, Stop>;
type Yes<'a> = &'a dyn Fn(&mut dyn Term, &str) -> Result<bool, Stop>;

/// How the server is on its Ethernet, as it is asked first.
enum Attached {
    NetHub,
    Adapter(String),
}

/// A NetHub, or one of this computer's Ethernet adapters.
fn ask_attachment(term: &mut dyn Term) -> Result<Attached, Stop> {
    let choose = |term: &mut dyn Term, title: &str, items: &[String], default: Option<usize>| loop {
        match exec::choose_on(term, title, items, default, false) {
            Err(Stop::Cancel) | Ok(None) => {}
            Ok(Some(i)) => return Ok(i),
            Err(gone) => return Err(gone),
        }
    };
    loop {
        if choose(term, "Attachment", &["NetHub".into(), "Ethernet Adapter".into()], Some(0))? == 0 {
            return Ok(Attached::NetHub);
        }
        match net::pcap::adapters() {
            Ok(list) => {
                let labels: Vec<String> = list.iter().map(net::pcap::Device::label).collect();
                let i = choose(term, "Ethernet Adapter", &labels, None)?;
                if let Some(d) = list.get(i) {
                    return Ok(Attached::Adapter(d.name.clone()));
                }
            }
            Err(why) => term.put(&format!("{why}\n"))?,
        }
    }
}

/// The server's name and description.
fn ask_server(term: &mut dyn Term, ask: Ask, yes: Yes) -> Result<(String, String), Stop> {
    loop {
        term.put("Server name not found or invalid.\nPlease enter fully qualified server name. Caution: the domain and organization\nspecified will establish the system administrator access control for this server.\n")?;
        let server = ask(term, "    Server Name", Echo::Plain)?;
        if profile::check(profile::Kind::Name, &server).is_err() {
            continue;
        }
        let description = ask(term, "    Server Description", Echo::Plain)?;
        if yes(term, "Confirm (Y/N)")? {
            return Ok((server, description));
        }
    }
}

/// The questions to a server that joins a network.
fn join_dialog(p: &Prefix, term: &mut dyn Term, ask: Ask, yes: Yes) -> Result<(), Stop> {
    let (wire, network) = loop {
        let wire = match ask_attachment(term)? {
            Attached::NetHub => Wire::hub(&ask(term, "    NetHub Address", Echo::Plain)?),
            Attached::Adapter(name) => Wire::adapter(&name),
        };
        match wire.and_then(|w| find(&w).map(|n| (w, n))) {
            Ok(found) => break found,
            Err(e) => term.put(&format!("{}\n", e.reason))?,
        }
    };
    term.put(&format!("Server is attached to network number {}.\n", exec::format::number(u64::from(network.network))))?;
    loop {
        let (server, description) = ask_server(term, ask, yes)?;
        let here = Name::parse(&server, &Name::default());
        term.put(&format!("{here} is not registered in the Clearinghouse.\nPlease log on as an administrator of {}:{} or, if it is new, of the network.\n", here.domain, here.organization))?;
        let admin = ask(term, "User", Echo::Plain)?;
        let password = ask(term, "Password", Echo::Hidden)?;
        match join(p, &Join { wire: wire.clone(), server, description, admin, password }, &network) {
            Ok(()) => {
                let n = p.get(SERVER, "Server Name").unwrap_or_default();
                term.put(&format!("Done.  {n} is set up.\n"))?;
                return Ok(());
            }
            Err(e) => {
                term.put(&format!("{}\n", e.reason))?;
                if done(p) {
                    return Ok(());
                }
            }
        }
    }
}

/// A prefix given a test identity: `Drongo:Drongo:Xerox` on network 1,
/// in Clearinghouse Genesis (no administrators), set up as an
/// administrator would: a volume and a printer named as the server is,
/// online, and every service started.
#[cfg(test)]
pub fn for_tests(p: &Prefix) {
    const NAME: &str = "Drongo:Drongo:Xerox";
    p.set(SERVER, "Network Number", "1").unwrap();
    p.set(SERVER, "Server Name", NAME).unwrap();
    p.set(profile::ITS, profile::ADDRESSES, "127.0.0.1:0").unwrap();
    p.set(profile::WEB, profile::ADDRESSES, "127.0.0.1:0").unwrap();
    p.set(profile::MANAGER, profile::ADDRESSES, "127.0.0.1:0").unwrap();
    let volumes = crate::volumes::Volumes::open(&p.path("fs")).unwrap();
    volumes.create(NAME).unwrap();
    volumes.set_state(NAME, crate::volumes::State::Online).unwrap();
    crate::print::spooler::Spooler::open(&p.path("print"), p.sealer.clone()).unwrap().add_printer(NAME).unwrap();
    for s in Service::ALL {
        p.set_active(s, true).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_numbers_are_read_in_every_form_services_and_sds_write() {
        for (text, n) in [("1510", 1510), ("1-510", 1510), ("1-34", 134), ("1-5000", 15000), ("0-066", 66), ("8-056", 8056), ("5E6H", 0x5e6), ("0x5e6", 0x5e6), ("2746B", 0o2746), (" 4-294-967-294 ", 0xffff_fffe)] {
            assert_eq!(parse_network(text), Ok(n), "{text}");
        }
        for bad in ["", "0", "4-294-967-295", "1--5", "-1", "12ab", "9B", "1.5"] {
            assert!(parse_network(bad).is_err(), "{bad}");
        }
    }

    fn temp(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("drongo-genesis-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn sample() -> Genesis {
        Genesis {
            network: 1510,
            adapter: None,
            server: "Foxdale:OurDomain:OurOrg".into(),
            description: "FS-Foxdale, 2nd Floor, East Wing".into(),
            admin: Admin { name: "Matthew Bennett".into(), password: "secret".into(), description: "Administrator".into() },
            file_service: "Foxdale FS".into(),
        }
    }

    #[test]
    fn genesis_names_the_server_registers_its_administrator_and_runs_once() {
        let p = Prefix::open(&temp("run")).unwrap();
        assert!(!done(&p), "a new prefix has no name");
        assert_eq!(p.get(SERVER, "Server Name").as_deref(), Some(""));
        let mut bad = sample();
        bad.server = "Foxdale:OurDomain".into();
        assert_eq!(run(&p, &bad).unwrap_err().field, "server");
        assert!(!done(&p), "a refused genesis leaves the prefix new");
        run(&p, &sample()).unwrap();
        assert!(done(&p));
        assert_eq!(p.get(SERVER, "Network Number").as_deref(), Some("1510"));
        assert!(p.get(SERVER, "Processor Number").unwrap().starts_with("00-00-AA-"));
        let db = chs::Database::open(&p.path("chs/config.db"), p.sealer.clone(), Name::default()).unwrap();
        let admin = Name::new("Matthew Bennett", "OurDomain", "OurOrg");
        assert!(db.check_password(&admin, "secret"));
        assert!(!db.genesis(), "the Clearinghouse has an administrator");
        assert!(db.administers(&admin, "OurOrg", "OurDomain"));
        let v = crate::volumes::Volumes::open(&p.path("fs")).unwrap();
        assert!(v.volumes().unwrap().is_empty(), "the home File Service is named, not made: an administrator creates volumes");
        assert_eq!(p.active(), [Service::Clearinghouse, Service::Manager], "an administrator enables every other service");
        assert_eq!(run(&p, &sample()).unwrap_err().reason, "Genesis has already been done on this prefix.");
    }

    #[test]
    fn genesis_checks_as_the_network_initialization_utility_does_and_in_its_order() {
        let p = Prefix::open(&temp("checks")).unwrap();
        let mut g = sample();
        g.admin.password = "five5".into();
        assert_eq!(run(&p, &g).unwrap_err(), problem("admin.password", "A password is at least 6 characters."));
        g.admin.password = "x".repeat(41);
        assert_eq!(run(&p, &g).unwrap_err().field, "admin.password");
        g.admin.password = "secret".into();
        g.admin.description = "d".repeat(101);
        assert_eq!(run(&p, &g).unwrap_err().field, "admin.description");
        // The server's description is checked before anything of the administrator's.
        g.description = "d".repeat(101);
        g.admin.password = String::new();
        assert_eq!(run(&p, &g).unwrap_err().field, "description");
        assert!(!done(&p));
    }

    #[test]
    fn a_first_server_on_an_adapter_that_cannot_be_used_is_refused_and_stays_new() {
        let p = Prefix::open(&temp("adapter")).unwrap();
        for (adapter, why) in [("", Some("Please choose an Ethernet adapter.")), ("drongo-no-such-adapter", None)] {
            let e = run(&p, &Genesis { adapter: Some(adapter.into()), ..sample() }).unwrap_err();
            assert_eq!(e.field, "adapter", "{e:?}");
            assert!(why.is_none_or(|w| w == e.reason), "{e:?}");
        }
        assert!(!done(&p));
        assert_eq!(p.get_or(NETWORK, "Attachment", ""), "Host NetHub");
    }

    #[test]
    fn genesis_at_a_terminal_asks_as_a_new_server_does_and_hides_the_password() {
        let p = Prefix::open(&temp("dialog")).unwrap();
        let keys = "y\r\r1-34\rFoxdale:OurDomain:OurOrg\rFS-Foxdale\ry\rMatthew\rBennett\rsecret\rsecret\rAdministrator\rFoxdale FS\ry\r";
        let mut t = exec::term::Script::typing(keys);
        dialog(&p, &mut t).unwrap();
        assert!(t.out.starts_with("Is this the first server on the network? (Y/N):  y\n        Attachment\n        1    NetHub\n        2    Ethernet Adapter\n        Enter choice number: 1\nNetwork number not available.\nPlease enter network number\n    Network number:  1-34\nServer is attached to network number 0-134.\n"), "{}", t.out);
        assert!(t.out.contains("Password:  ******\nPassword again:  ******\n"), "{}", t.out);
        assert!(!t.out.contains("secret"), "{}", t.out);
        assert!(done(&p));
        assert_eq!(p.get(SERVER, "Network Number").as_deref(), Some("134"));
    }

    #[test]
    fn a_question_mark_at_the_home_file_service_says_what_to_type_and_an_empty_answer_asks_again() {
        let p = Prefix::open(&temp("homefs")).unwrap();
        let keys = "y\r\r1050\rServices:Home:Chaos\rservices server\ry\rBlue\r\rsecret\rsecret\rblue\r?\rServices\ry\r";
        let mut t = exec::term::Script::typing(keys);
        let r = dialog(&p, &mut t);
        assert!(r.is_ok(), "{}", t.out);
        assert!(t.out.contains("\"Home\" File Service:  ?\nThe File Service that keeps this administrator's desktop and files"), "{}", t.out);
        assert!(t.out.contains("A name without a domain and organization is in Home:Chaos.\n\"Home\" File Service:  \n\"Home\" File Service:  Services\n"), "{}", t.out);
        assert!(done(&p));
    }

    #[test]
    fn a_server_will_not_start_on_a_prefix_genesis_has_not_named() {
        let p = Prefix::open(&temp("start")).unwrap();
        assert!(matches!(crate::server::Server::start(p), Err(crate::prefix::Error::NotSetUp)));
    }
}
