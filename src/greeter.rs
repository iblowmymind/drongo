//! The Greeter: what answers a call on an External Communication
//! Service dial-in port (Services 11 GreeterConfig, TTYGreeter
//! messages).  A caller is greeted and chooses the Interactive Terminal
//! Service, a workstation's Mesa Executive or the Services Executive by
//! number, or quits, or, on a port set to connect
//! dial-in users to the local ITS, goes straight there.
//!
//! A Drongo port has no modem: its dial-in address is a TCP address,
//! and a Telnet client calling it is the dial-in terminal.

use crate::catalog::Service;
use crate::chs::Name;
use crate::ecs::Port;
use crate::exec::term::{Telnet, Term};
use crate::exec::{ask_plain, Echo, Stop};
use crate::server::{Run, Server};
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
/// The longest answer the Greeter takes.
const MAX_INPUT: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Its,
    /// A workstation's Mesa Executive: listed and asked for, but a Drongo
    /// server opens no GAP connection to a workstation.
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

/// Greet a caller until they quit or go.
pub fn greet(server: &Arc<Server>, t: &mut dyn Term, port: &Port) -> Result<(), Stop> {
    if port.auto_its {
        connect(server, t, Kind::Its, &server.name())?;
        return t.put(&format!("{DISCONNECTING}\n")).map_err(Stop::from);
    }
    t.put(&format!("{BEGIN}\n"))?;
    while t.key()? != b'\r' {}
    t.put("\n")?;
    loop {
        t.put(&format!("{CHOOSE}\n{}", menu()))?;
        let typed = match ask_plain(t, "Please enter your choice: ", Echo::Plain) {
            Ok(a) => a,
            Err(Stop::Cancel) => {
                t.put("  ...cancelled.\n")?;
                continue;
            }
            Err(e) => return Err(e),
        };
        if typed.len() > MAX_INPUT {
            t.put("Input too long.  Reenter.\n")?;
            continue;
        }
        match choice(&typed) {
            None => t.put("Invalid choice.  Reenter.\n")?,
            Some(Choice::Quit) => break,
            Some(Choice::Type(k)) => {
                let name = match ask_plain(t, &format!("Please specify name of {}: ", k.text()), Echo::Plain) {
                    Ok(n) => n,
                    Err(Stop::Cancel) => {
                        t.put("  ...cancelled.\n")?;
                        continue;
                    }
                    Err(e) => return Err(e),
                };
                if name.is_empty() {
                    continue;
                }
                if name.len() > MAX_INPUT {
                    t.put("Input too long.  Reenter.\n")?;
                    continue;
                }
                connect(server, t, k, &name)?;
            }
        }
    }
    t.put(&format!("{DISCONNECTING}\n")).map_err(Stop::from)
}

/// Locate the named service and connect the caller to it.  Only this
/// server's services can be reached: Drongo opens no GAP connections to
/// other servers.
fn connect(server: &Arc<Server>, t: &mut dyn Term, k: Kind, typed: &str) -> Result<(), Stop> {
    let (domain, organization) = server.domain();
    let n = Name::parse(typed, &Name::new("", &domain, &organization));
    if n.domain.is_empty() || n.organization.is_empty() || n.domain.len() > crate::chs::MAX_DOMAIN || n.organization.len() > crate::chs::MAX_ORGANIZATION {
        return t.put("Name specified contains an invalid organization or domain name.\nPlease reenter correct name.\n").map_err(Stop::from);
    }
    let full = format!("{}:{}:{}", n.object, n.domain, n.organization);
    t.put(&format!("Locating {full}..."))?;
    let me = Name::parse(&server.name(), &Name::default());
    let property = match k {
        Kind::Its => crate::chs::property::INTERACTIVE_TERMINAL_SERVICE,
        Kind::MesaExecutive => crate::chs::property::WORKSTATION,
        Kind::Executive => crate::chs::property::SERVER,
    };
    // The ITS answers to its own name, or the server's.
    let its_here = k == Kind::Its && server.its.name().is_some_and(|(its, _)| Name::parse(&its, &Name::default()).same(&n));
    let here = k != Kind::MesaExecutive && (n.same(&me) || its_here);
    if !here {
        let known = server.chs.retrieve_item(&n, crate::chs::property::ADDRESS_LIST).is_ok();
        let typed_right = server.chs.retrieve_item(&n, property).is_ok();
        let why = match (known, typed_right) {
            (false, _) => "Name is not registered in Clearinghouse.\nPlease reenter correct name.",
            (true, false) => "Name is registered in Clearinghouse, but not as specified service type.\nPlease reenter correct name.",
            (true, true) => "Service did not respond to connection request.\nPlease try again later.",
        };
        return t.put(&format!("failed.\n{why}\n")).map_err(Stop::from);
    }
    if k == Kind::Its && server.state(Service::InteractiveTerminal) != Some(Run::Started) {
        return t.put("failed.\nService is not available at this time.\nPlease try again later.\n").map_err(Stop::from);
    }
    t.put("\nMaking connection...\n")?;
    match k {
        Kind::Its => crate::its::run(server.clone(), t),
        Kind::Executive => {
            if let Err(why) = server.remote_room() {
                return t.put(&format!("Connection failed. {why}")).map_err(Stop::from);
            }
            t.put(&server.herald())?;
            let mut s = crate::exec::Session::new(server.clone(), t, "Greeter".into(), true);
            s.run();
        }
        Kind::MesaExecutive => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;
