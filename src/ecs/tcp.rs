//! The TCP-IP Services entry: what VP TCP's terminal on ViewPoint and XWS
//! reaches TCP hosts through.
//!
//! VP TCP lists the Clearinghouse objects that have the TCP-IP service
//! property in the Directory's TCP-IP Services divider, and opens a GAP
//! session to the chosen one's address, asking for service 23.  Its
//! Create does not say which entry was chosen, so a server can stand for
//! only one: Drongo keeps one entry, and asks at the terminal for the
//! host to reach.  No server that offered service 23 is known, so the
//! questions and messages are Drongo's own.

use super::{Port, Ports, Result, Statistics};
use crate::exec::term::{Channels, Term};
use crate::exec::{ask_on, Echo, Stop};
use rusqlite::{params, OptionalExtension};
use std::sync::Arc;

/// Telnet's port, for a host given without one.
const TELNET: u16 = 23;
/// The longest host name (RFC 1035).
const MAX_HOST: usize = 253;

pub(super) const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS tcp_entry (
    only INTEGER PRIMARY KEY CHECK (only = 0), name TEXT NOT NULL, description TEXT NOT NULL);";

/// The entry's Clearinghouse name, "object:domain:organization", and its
/// description.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub description: String,
}

/// The entry's Clearinghouse items: the TCP-IP service property, the port
/// record VP TCP reads the terminal's settings from, and the address its
/// sessions go to.
pub fn items(e: &Entry, at: crate::xns::idp::Addr) -> [(u32, Vec<u16>); 3] {
    use crate::chs::property::{ADDRESS_LIST, RS232C_DATA, TCP_IP_SERVICE};
    [(TCP_IP_SERVICE, crate::chs::string_item(&e.description)), (RS232C_DATA, super::data_item(&Port::default())), (ADDRESS_LIST, crate::xns::address_item(at))]
}

impl Ports {
    pub fn tcp_entry(&self) -> Result<Option<Entry>> {
        Ok(self.db.lock().query_row("SELECT name, description FROM tcp_entry", [], |r| Ok(Entry { name: r.get(0)?, description: r.get(1)? })).optional()?)
    }

    pub fn put_tcp_entry(&self, e: &Entry) -> Result<()> {
        self.db.lock().execute("INSERT OR REPLACE INTO tcp_entry (only, name, description) VALUES (0, ?1, ?2)", params![e.name, e.description])?;
        Ok(())
    }

    pub fn delete_tcp_entry(&self) -> Result<()> {
        self.db.lock().execute("DELETE FROM tcp_entry", [])?;
        Ok(())
    }
}

/// The `host:port` a typed host means: a name or an address, with a port
/// or Telnet's.
fn address(typed: &str) -> Option<String> {
    if let Ok(a) = typed.parse::<std::net::SocketAddr>() {
        return Some(a.to_string());
    }
    if let Ok(ip) = typed.parse::<std::net::IpAddr>() {
        return Some(std::net::SocketAddr::new(ip, TELNET).to_string());
    }
    let (host, port) = match typed.split_once(':') {
        Some((h, p)) => (h, p.parse().ok().filter(|p| *p != 0)?),
        None => (typed, TELNET),
    };
    let named = !host.is_empty() && host.len() <= MAX_HOST && host.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    named.then(|| format!("{host}:{port}"))
}

/// A session: ask for the host until one answers, then carry the terminal
/// to it until either end goes.  `reached` hears which host it was.
pub fn run(mut t: Channels, reached: impl FnOnce(&str)) {
    let Ok((host, conn)) = reach(&mut t) else { return };
    reached(&host);
    super::carry(conn, super::TelnetUse::Answered, "", t.keys, t.out, Arc::new(Statistics::default()), crate::cms::Tap::default());
}

fn reach(t: &mut Channels) -> std::result::Result<(String, std::net::TcpStream), Stop> {
    loop {
        let typed = ask_on(t, "Host", Echo::Plain, "")?;
        if typed.is_empty() {
            continue;
        }
        let Some(host) = address(&typed) else {
            t.put("Invalid host name.\n")?;
            continue;
        };
        t.put(&format!("Connecting to {host}...\n"))?;
        match super::dial(&host) {
            Some(conn) => return Ok((host, conn)),
            None => t.put("Host does not answer.\n")?,
        }
    }
}

#[cfg(test)]
mod tests;
