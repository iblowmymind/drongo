//! The Greeter: what answers a call on an External Communication
//! Service dial-in port (Services 11 GreeterConfig, TTYGreeter
//! messages).  A caller is greeted and chooses the Interactive Terminal
//! Service or the Services Executive, or, on a port set to connect
//! dial-in users to the local ITS, goes straight there.
//!
//! A Drongo port has no modem: its dial-in address is a TCP address,
//! and a Telnet client calling it is the dial-in terminal.

use crate::catalog::Service;
use crate::chs::Name;
use crate::ecs::Port;
use crate::exec::term::{Telnet, Term};
use crate::exec::{ask_on, Echo, Stop};
use crate::server::{Run, Server};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

/// The Services 11.0 Greeter's words (TTYGreeter.messages).
pub const BEGIN: &str = "Services 11.0 Greeter. Type CR to begin.";
pub const CHOOSE: &str = "Services 11.0 Greeter.  Choose a service type or enter \"Quit\" to disconnect.";
pub const DISCONNECTING: &str = "Greeter disconnecting.";
/// The service types, in the messages' order (the Mesa Executive is not
/// offered: a Drongo server has none).
const TYPES: [Kind; 3] = [Kind::Its, Kind::Executive, Kind::Quit];
/// The longest answer the Greeter takes.
const MAX_INPUT: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Its,
    Executive,
    Quit,
}

impl Kind {
    pub fn text(self) -> &'static str {
        match self {
            Kind::Its => "Interactive Terminal Service",
            Kind::Executive => "Services Executive",
            Kind::Quit => "Quit",
        }
    }
}

/// The service type an answer names: its words, or their beginnings
/// ("its", "serv exec", "q"), in any case.
pub fn kind(typed: &str) -> Option<Kind> {
    let typed = typed.trim();
    if typed.is_empty() {
        return None;
    }
    TYPES.into_iter().find(|k| {
        let words: Vec<&str> = k.text().split(' ').collect();
        let typed_words: Vec<&str> = typed.split_whitespace().collect();
        let initials: String = words.iter().filter_map(|w| w.chars().next()).collect();
        (words.len() > 1 && typed.eq_ignore_ascii_case(&initials))
            || typed_words.len() <= words.len() && typed_words.iter().zip(&words).all(|(t, w)| w.to_ascii_lowercase().starts_with(&t.to_ascii_lowercase()))
    })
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
        let list: Vec<&str> = TYPES.iter().map(|k| k.text()).collect();
        t.put(&format!("{CHOOSE}\nService types are: {}\n", list.join(", ")))?;
        let typed = match ask_on(t, "Please enter your choice", Echo::Plain, "") {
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
        match kind(&typed) {
            None => t.put("Invalid choice.  Reenter.\n")?,
            Some(Kind::Quit) => break,
            Some(k) => {
                let name = match ask_on(t, &format!("Please specify name of {}", k.text()), Echo::Plain, "") {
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
        _ => crate::chs::property::ADDRESS_LIST,
    };
    // The ITS answers to its own name, or the server's.
    let its_here = k == Kind::Its && server.its.name().is_some_and(|(its, _)| Name::parse(&its, &Name::default()).same(&n));
    let here = n.same(&me) || its_here;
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
        Kind::Quit => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;
