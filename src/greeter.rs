//! The Greeter: what answers a call on an External Communication
//! Service dial-in port (Services 11 GreeterConfig, TTYGreeter
//! messages).  A caller is greeted and chooses the Interactive Terminal
//! Service, a workstation's Mesa Executive or the Services Executive by
//! number, then names one, or a pattern that lists those there are, and is
//! connected to it: on this server directly, elsewhere by the Gateway
//! Access Protocol.  On a port set to connect dial-in users to the local
//! ITS, a caller goes straight there.
//!
//! A Drongo port has no modem: its dial-in address is a TCP address,
//! and a Telnet client calling it is the dial-in terminal.

use crate::catalog::Service;
use crate::chs::{property, ArgumentProblem, Error, Name};
use crate::ecs::Port;
use crate::exec::term::{Telnet, Term};
use crate::exec::{ask_plain, Echo, Stop};
use crate::server::{Run, Server};
use crate::xns::client::clearinghouse::{self as clearinghouses, Answer};
use crate::xns::client::gap::{Refused, Session};
use crate::xns::gap;
use crate::xns::idp::Addr;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

/// The Services 11.0 Greeter's words (TTYGreeter.messages).
pub const BEGIN: &str = "Services 11.0 Greeter. Type CR to begin.";
pub const CHOOSE: &str = "Services 11.0 Greeter.  Choose a service type or enter \"Quit\" to disconnect.";
pub const DISCONNECTING: &str = "Greeter disconnecting.";
/// The service types, numbered from 1 in this order (GreeterUserImpl's
/// main body fills its table so: the Interactive Terminal Service
/// (Clearinghouse property 10008, GAP service 3), the Mesa Executive
/// (property 10005, a workstation's, service 2) and the Services
/// Executive (property 10024, a server's, service 1)).
pub const TYPES: [Kind; 3] = [Kind::Its, Kind::MesaExecutive, Kind::Executive];
/// The longest answer the Greeter takes (GreeterImpl entry 9's string).
const MAX_INPUT: usize = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Its,
    /// A workstation's.
    MesaExecutive,
    Executive,
}

impl Kind {
    pub fn text(self) -> &'static str {
        match self {
            Kind::Its => "Interactive Terminal Service",
            Kind::MesaExecutive => "Mesa Executive",
            Kind::Executive => "Services Executive",
        }
    }

    /// The property that makes a Clearinghouse entry one of these.
    fn property(self) -> u32 {
        match self {
            Kind::Its => property::INTERACTIVE_TERMINAL_SERVICE,
            Kind::MesaExecutive => property::WORKSTATION,
            Kind::Executive => property::SERVER,
        }
    }

    /// Its service number in the Gateway Access Protocol.
    fn service(self) -> u32 {
        match self {
            Kind::Its => gap::SERVICE_ITS,
            Kind::MesaExecutive => gap::SERVICE_EXECUTIVE,
            Kind::Executive => gap::SERVICE_ADMINISTRATOR,
        }
    }
}

/// What an answer to "Please enter your choice: " chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Type(Kind),
    Quit,
}

/// The choice an answer names (GreeterUserImpl entry 10): "Quit" in any
/// case, else a type's number in decimal; anything else, the empty answer
/// included, is no choice.
pub fn choice(typed: &str) -> Option<Choice> {
    let typed = typed.trim();
    if !typed.is_empty() && "quit".starts_with(&typed.to_ascii_lowercase()) {
        return Some(Choice::Quit);
    }
    let n: usize = typed.parse().ok()?;
    TYPES.get(n.checked_sub(1)?).map(|&k| Choice::Type(k))
}

/// The menu: "Service types are: ", then each type's number right in four
/// columns, two spaces and its name (GreeterUserImpl entries 22, 14, 8).
pub fn menu() -> String {
    let mut s = String::from("Service types are: \n");
    for (i, k) in TYPES.iter().enumerate() {
        s.push_str(&format!("{:>4}  {}\n", i + 1, k.text()));
    }
    s
}

/// Listen at every dial-in port's address while the External
/// Communication Service is started.
pub fn listen(server: &Arc<Server>) {
    for p in server.ecs.ports().unwrap_or_default().into_iter().filter(|p| p.dial_in() && !p.dial_in.is_empty()) {
        let l = match std::net::TcpListener::bind(&p.dial_in) {
            Ok(l) => l,
            Err(e) => {
                server.log_failure("External Communication Service", &format!("{}: no dial-in at {}: {e}", p.name, p.dial_in));
                continue;
            }
        };
        if l.set_nonblocking(true).is_err() {
            continue;
        }
        let stop = server.ecs.listener();
        let weak = Arc::downgrade(server);
        let _ = std::thread::Builder::new().name("dial-in".into()).spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                match l.accept() {
                    Ok((c, _)) => {
                        let Some(server) = weak.upgrade() else { return };
                        let p = p.clone();
                        let _ = std::thread::Builder::new().name("greeter".into()).spawn(move || answer(&server, c, &p));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(100)),
                    Err(_) => return,
                }
            }
        });
    }
}

/// A call on the port: one caller at a time, as on an RS-232-C line.
fn answer(server: &Arc<Server>, c: std::net::TcpStream, port: &Port) {
    let stats = server.ecs.statistics(port.line);
    if stats.in_use.swap(1, Ordering::Relaxed) != 0 {
        // The line is busy: nobody answers.
        stats.denied.fetch_add(1, Ordering::Relaxed);
        return;
    }
    stats.connections.fetch_add(1, Ordering::Relaxed);
    // A caller is nobody known until they log on somewhere.
    stats.begin("", crate::time::DateTime::now().unix_seconds());
    let _ = c.set_nonblocking(false);
    if let Ok(mut t) = Telnet::new(c) {
        let mut t = crate::cms::TappedTerm { inner: &mut t, tap: crate::cms::Tap::new(server.cms.clone(), port.line) };
        let _ = greet(server, &mut t, port);
    }
    stats.end(crate::time::DateTime::now().unix_seconds());
    stats.in_use.store(0, Ordering::Relaxed);
}

/// Greet a caller until they quit or go (GreeterUserImpl entry 23; entry
/// 24 for a port that goes straight to the local ITS).
pub fn greet(server: &Arc<Server>, t: &mut dyn Term, port: &Port) -> Result<(), Stop> {
    t.put(BEGIN)?;
    while t.key()? != b'\r' {}
    t.put("\n")?;
    if port.auto_its {
        return match local(server, t, Kind::Its)? {
            Ok(()) => Ok(()),
            Err(why) => t.put(&why.text()).map_err(Stop::from),
        };
    }
    loop {
        t.put(&format!("{CHOOSE}\n{}", menu()))?;
        match visit(server, t) {
            Ok(Visit::Ended) => {}
            Ok(Visit::Quit) => return t.put(&format!("{DISCONNECTING}\n")).map_err(Stop::from),
            Err(Stop::Cancel) => t.put("  ...cancelled.\n")?,
            Err(e) => return Err(e),
        }
    }
}

/// How a caller's visit to the menu ended.
enum Visit {
    /// The service they were connected to is done with them.
    Ended,
    Quit,
}

/// One turn at the menu: the type, then names until one connects.
fn visit(server: &Arc<Server>, t: &mut dyn Term) -> Result<Visit, Stop> {
    let kind = loop {
        match choice(&ask(t, CHOICE)?) {
            Some(Choice::Quit) => return Ok(Visit::Quit),
            Some(Choice::Type(k)) => break k,
            None => t.put(INVALID)?,
        }
    };
    loop {
        let typed = ask(t, &format!("Please specify name of {}: ", kind.text()))?;
        let Some((name, at)) = named(server, t, kind, &typed)? else { continue };
        t.put("Making connection...\n")?;
        match connect(server, t, kind, &name, at)? {
            Ok(()) => return Ok(Visit::Ended),
            Err(why) => t.put(&why.text())?,
        }
    }
}

const CHOICE: &str = "Please enter your choice: ";
const INVALID: &str = "Invalid choice.  Reenter.\n";

/// Ask for a line, again while it is longer than the Greeter takes.
fn ask(t: &mut dyn Term, prompt: &str) -> Result<String, Stop> {
    loop {
        let typed = ask_plain(t, prompt, Echo::Plain)?;
        if typed.len() <= MAX_INPUT {
            return Ok(typed);
        }
        t.put("Input too long.  Reenter.\n")?;
    }
}

/// The name an answer gives and where it is, or None after saying what is
/// wrong with it (GreeterUserImpl entry 21).
fn named(server: &Server, t: &mut dyn Term, kind: Kind, typed: &str) -> Result<Option<(Name, Addr)>, Stop> {
    let (domain, organization) = server.domain();
    let here = Name::new("", &domain, &organization);
    let n = Name::parse(typed, &here);
    if [&n.object, &n.domain, &n.organization].iter().any(|part| part.contains('*')) {
        let (found, complete) = matching(server, &n, kind.property());
        for (i, f) in found.iter().enumerate() {
            let description = if f.description.is_empty() { "no description." } else { &f.description };
            t.put(&format!("{:>4}  {} -- {description}\n", i + 1, short(&f.name, &here)))?;
        }
        if !complete {
            t.put("Warning: Some Clearinghouse's could not be contacted.   More matches may exist.\n")?;
        }
        if found.is_empty() {
            t.put("No matches found.\n")?;
            return Ok(None);
        }
        loop {
            let chosen = ask(t, CHOICE)?.parse::<usize>().ok().and_then(|n| found.get(n.checked_sub(1)?));
            match chosen {
                Some(f) => return Ok(Some((f.name.clone(), f.at))),
                None => t.put(INVALID)?,
            }
        }
    }
    t.put(&format!("Locating {typed}..."))?;
    match locate(server, &n, kind) {
        Ok(found) => Ok(Some(found)),
        Err(why) => {
            t.put(&format!("failed.\n{}\nPlease reenter correct name.\n", why.text()))?;
            Ok(None)
        }
    }
}

/// What keeps a name from being found (GreeterUserImpl entry 19).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unlocated {
    BadScope,
    Unregistered,
    WrongType,
}

impl Unlocated {
    fn text(self) -> &'static str {
        match self {
            Unlocated::BadScope => "Name specified contains an invalid organization or domain name.",
            Unlocated::Unregistered => "Name is not registered in Clearinghouse.",
            Unlocated::WrongType => "Name is registered in Clearinghouse, but not as specified service type.",
        }
    }

    fn of(e: &Error) -> Unlocated {
        match e {
            Error::Argument(ArgumentProblem::IllegalObjectName | ArgumentProblem::NoSuchObject, _) => Unlocated::Unregistered,
            Error::Argument(..) => Unlocated::BadScope,
            _ => Unlocated::WrongType,
        }
    }
}

/// The properties of services and machines.  A name with any of them is
/// tried, whatever type was asked for: what is there says whether it can
/// serve the caller (GreeterUserImpl entry 12).
const SERVICES: std::ops::RangeInclusive<u32> = 10000..=19999;

/// Where a name is, from this server's Clearinghouse or another that has
/// its domain.
fn locate(server: &Server, n: &Name, kind: Kind) -> Result<(Name, Addr), Unlocated> {
    let serves = |props: &[u32]| props.contains(&kind.property()) || props.iter().any(|p| SERVICES.contains(p));
    let first = |item: &[u16]| clearinghouses::read_addresses(item).first().copied().ok_or(Unlocated::WrongType);
    match server.chs.properties(n) {
        Ok((_, props)) if !serves(&props) => return Err(Unlocated::WrongType),
        Ok((found, _)) => {
            let (_, item) = server.chs.retrieve_item(&found, property::ADDRESS_LIST).map_err(|e| Unlocated::of(&e))?;
            return Ok((found, first(&item)?));
        }
        Err(Error::Argument(ArgumentProblem::NoSuchOrganization | ArgumentProblem::NoSuchDomain, _)) => {}
        Err(e) => return Err(Unlocated::of(&e)),
    }
    clearinghouses::ask_others(&server.client, None, |c| {
        let c = c.ok()?;
        Some(match c.known(n).ok()? {
            Answer::Known(props) if serves(&props) => match c.named_item(n, property::ADDRESS_LIST).ok()? {
                Some((found, item)) => first(&item).map(|at| (found, at)),
                None => Err(Unlocated::WrongType),
            },
            Answer::Known(_) => Err(Unlocated::WrongType),
            Answer::NoSuchName => Err(Unlocated::Unregistered),
            Answer::Other => return None,
        })
    })
    .unwrap_or(Err(Unlocated::BadScope))
}

/// One name a pattern matched.
pub(crate) struct Found {
    pub name: Name,
    pub at: Addr,
    pub description: String,
}

/// The names with the property `kind` a pattern matches, and whether every Clearinghouse
/// that should have been asked was (GreeterUserImpl entries 17 and 26 to
/// 28: the organizations, their domains, then the objects).
pub(crate) fn matching(server: &Server, pattern: &Name, kind: u32) -> (Vec<Found>, bool) {
    let mut found = Vec::new();
    let entry = |name: Name, addresses: &[u16], described: Option<Vec<u16>>| {
        let description = described.and_then(|d| crate::chs::item_string(&d)).unwrap_or_default();
        clearinghouses::read_addresses(addresses).first().map(|&at| Found { name, at, description })
    };
    let scopes: Vec<Name> = server
        .chs
        .all_domains()
        .unwrap_or_default()
        .iter()
        .map(|(organization, domain)| Name::new(&pattern.object, domain, organization))
        .filter(|scope| crate::chs::covers(&Name { object: "*".into(), ..pattern.clone() }, scope))
        .collect();
    for scope in &scopes {
        for object in server.chs.list_objects(scope, kind).unwrap_or_default() {
            let name = Name { object, ..scope.clone() };
            let item = |prop| server.chs.retrieve_item(&name, prop).ok().map(|(_, item)| item);
            let addresses = item(property::ADDRESS_LIST).unwrap_or_default();
            found.extend(entry(name.clone(), &addresses, item(kind)));
        }
    }
    if !scopes.is_empty() {
        return (found, true);
    }
    // Another server's domain; a pattern for the domain itself lists only
    // those kept here.
    if pattern.domain.contains('*') || pattern.organization.contains('*') {
        return (found, true);
    }
    let there = clearinghouses::ask_others(&server.client, None, |c| {
        let c = c.ok()?;
        let objects = c.matching(pattern, kind).ok()?;
        if c.sent_elsewhere() {
            return None;
        }
        let mut found = Vec::new();
        for object in objects {
            let name = Name { object, ..pattern.clone() };
            let addresses = c.item(&name, property::ADDRESS_LIST).ok()?.unwrap_or_default();
            let described = c.item(&name, kind).ok()?;
            found.extend(entry(name, &addresses, described));
        }
        Some(found)
    });
    let complete = there.is_some();
    (there.unwrap_or_default(), complete)
}

/// A name as a list shows it: without the parts it shares with this
/// server's (GreeterUserImpl entry 26).
fn short(n: &Name, here: &Name) -> String {
    let same = crate::xns::xchar::equivalent;
    match (same(&n.organization, &here.organization), same(&n.domain, &here.domain)) {
        (true, true) => n.object.clone(),
        (true, false) => format!("{}:{}", n.object, n.domain),
        (false, _) => n.to_string(),
    }
}

/// Why a located service did not take the caller (GreeterUserImpl entry
/// 13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unconnected {
    TooBusy,
    NotAvailable,
    NoAnswer,
    Unexpected,
}

impl Unconnected {
    fn text(self) -> String {
        let why = match self {
            Unconnected::TooBusy => "Service is too busy to accept new connections.\nPlease try again later.",
            Unconnected::NotAvailable => "Service is not available at this time.",
            Unconnected::NoAnswer => "Service did not respond to connection request.",
            Unconnected::Unexpected => "Connection attempt failed. Unexpected GAP problem.",
        };
        format!("Connection failed. {why}\n")
    }
}

impl From<Refused> for Unconnected {
    fn from(why: Refused) -> Unconnected {
        match why {
            // tooManyGateStreams, serviceTooBusy
            Refused::Error(9 | 17) => Unconnected::TooBusy,
            // gapNotExported, serviceNotFound
            Refused::NotExported | Refused::Error(11 | 20) => Unconnected::NotAvailable,
            // gapCommunicationError
            Refused::Call(_) | Refused::Error(12) => Unconnected::NoAnswer,
            Refused::Error(_) => Unconnected::Unexpected,
        }
    }
}

/// Connect the caller to the service at `at` until it is done with them.
fn connect(server: &Arc<Server>, t: &mut dyn Term, kind: Kind, name: &Name, at: Addr) -> Result<Result<(), Unconnected>, Stop> {
    let me = Name::parse(&server.name(), &Name::default());
    if name.same(&me) || server.client.here().is_some_and(|here| crate::xns::idp::is_servers(here.host, at.host)) {
        return local(server, t, kind);
    }
    match Session::open(&server.client, at, kind.service()) {
        Ok(s) => s.relay(t).map(Ok).map_err(Stop::from),
        Err(why) => Ok(Err(why.into())),
    }
}

/// Give the caller to a service of this server.
fn local(server: &Arc<Server>, t: &mut dyn Term, kind: Kind) -> Result<Result<(), Unconnected>, Stop> {
    match kind {
        Kind::Its if server.state(Service::InteractiveTerminal) == Some(Run::Started) => crate::its::run(server.clone(), t),
        Kind::Its | Kind::MesaExecutive => return Ok(Err(Unconnected::NotAvailable)),
        Kind::Executive => {
            if server.remote_room().is_err() {
                return Ok(Err(Unconnected::TooBusy));
            }
            t.put(&server.herald())?;
            crate::exec::Session::new(server.clone(), t, "Greeter".into(), true).run();
        }
    }
    Ok(Ok(()))
}

#[cfg(test)]
mod tests;
