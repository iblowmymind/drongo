//! The other servers of the Clearinghouse system: each is asked for its
//! changes, on a thread of its own, as long as it is in the system.

use super::replicas::system_of_xerox;
use super::Server;
use crate::chs::stored::Clock;
use crate::chs::system::Member;
use crate::chs::{Database, Name, Scope};
use crate::xns::client::{Courier, Endpoint};
use crate::xns::idp::Addr;
use crate::xns::peers::{self, Admin, Refused};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

/// How long before a server that did not answer is asked again: at first,
/// and at most.
const AGAIN: (Duration, Duration) = (Duration::from_secs(1), Duration::from_secs(15));
/// How often the system is looked over for servers new to it.
const LOOK: Duration = Duration::from_secs(1);

/// Whether a server answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Up,
    Down,
}

/// The servers being asked, by name.
#[derive(Default)]
pub struct Peers(Mutex<BTreeMap<String, Reach>>);

impl Peers {
    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Reach>> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Take note of how a server is; whether that is news.
    pub(super) fn note(&self, name: &str, reach: Reach) -> bool {
        self.lock().insert(name.to_string(), reach) != Some(reach)
    }
}

impl Server {
    /// This server as the others of its system know it.
    pub fn member(&self) -> Option<Member> {
        let me = self.full_name();
        self.chs.servers().into_iter().find(|m| m.name.same(&me))
    }

    /// Whether the Clearinghouse Service of a server of the system can be
    /// asked.
    pub fn clearinghouse_of(&self, m: &Member) -> Reach {
        let reached = m.name.same(&self.full_name()) || self.peers.lock().get(&m.name.to_string()) == Some(&Reach::Up);
        if m.clearinghouse && reached {
            Reach::Up
        } else {
            Reach::Down
        }
    }

    /// The servers that keep a domain, or any domain of an organization,
    /// and whether each can be asked.
    pub fn served_by(&self, scope: &Scope) -> Vec<(Name, Reach)> {
        let domains: Vec<(String, String)> = match scope {
            Scope::Domain(o, d) => vec![(o.clone(), d.clone())],
            Scope::Organization(o) => self.chs.domains(o, "*").unwrap_or_default(),
            Scope::Property(n, _) => vec![(n.organization.clone(), n.domain.clone())],
        };
        let mut servers = self.chs.servers();
        servers.retain(|m| domains.iter().any(|(o, d)| self.chs.keeps(o, d, &m.name)));
        let mut all: Vec<(Name, Reach)> = servers.into_iter().map(|m| (m.name.clone(), self.clearinghouse_of(&m))).collect();
        if self.chs.admits_xerox() {
            let asked = self.peers.lock();
            for n in self.chs.xerox_servers() {
                if domains.iter().any(|(o, d)| self.chs.keepers(o, d).is_some_and(|k| k.iter().any(|kept| kept.same(&n)))) {
                    let reach = asked.get(&n.to_string()).copied().unwrap_or(Reach::Down);
                    all.push((n, reach));
                }
            }
        }
        all
    }

    /// Ask each server of the system for its changes, for as long as this
    /// server is there.
    pub(super) fn keep_in_step(&self) {
        let me = self.me.clone();
        std::thread::spawn(move || {
            while let Some(s) = me.upgrade() {
                let here = s.full_name();
                for m in s.chs.servers().into_iter().filter(|m| !m.name.same(&here)) {
                    let mut asked = s.peers.lock();
                    if let std::collections::btree_map::Entry::Vacant(new) = asked.entry(m.name.to_string()) {
                        new.insert(Reach::Down);
                        let me = me.clone();
                        std::thread::spawn(move || follow(&me, &m.name));
                    }
                }
                drop(s);
                std::thread::sleep(LOOK);
            }
        });
    }
}

/// Take up one server's changes as they come, until it leaves the system.
fn follow(me: &Weak<Server>, name: &Name) {
    let known = name.to_string();
    let mut wait = AGAIN.0;
    while let Some(s) = me.upgrade() {
        let Some(m) = s.chs.servers().into_iter().find(|m| m.name.same(name)) else {
            s.peers.lock().remove(&known);
            return;
        };
        let (client, chs) = (s.client.clone(), s.chs.clone());
        drop(s);
        let mut c = match Courier::open(&client, m.address()) {
            Ok(c) => c,
            Err(e) => {
                down(me, &known, &Refused::Unreached(e));
                std::thread::sleep(wait);
                wait = (wait * 2).min(AGAIN.1);
                continue;
            }
        };
        // A server that turns a service on or off drops its connections, so
        // one that had answered is asked again before it is called down.
        let mut answered = false;
        let why = loop {
            let Some(here) = me.upgrade().and_then(|s| s.member()) else { break None };
            // It moved, or left the system.
            if !chs.servers().iter().any(|o| o.name.same(name) && o.address() == m.address()) {
                break None;
            }
            let got = chs.sealer_of_system().map_err(|e| Refused::Because(crate::exec::chs::problem(&e))).and_then(|sealer| peers::changes(&mut c, &sealer, &here, chs.seen(name)));
            match got {
                Ok(changes) => {
                    let Some(s) = me.upgrade() else { return };
                    if s.peers.note(&known, Reach::Up) {
                        s.log("Clearinghouse Service", &format!("{known} is up."));
                    }
                    wait = AGAIN.0;
                    answered = true;
                    if let Err(e) = chs.take_up(name, &changes) {
                        break Some(Refused::Because(crate::exec::chs::problem(&e)));
                    }
                }
                Err(e) => break Some(e),
            }
        };
        c.close();
        if let Some(why) = why {
            if !(answered && matches!(why, Refused::Unreached(_))) {
                down(me, &known, &why);
            }
            std::thread::sleep(wait);
            wait = (wait * 2).min(AGAIN.1);
        }
    }
}

pub(super) fn down(me: &Weak<Server>, known: &str, why: &dyn std::fmt::Display) {
    let Some(s) = me.upgrade() else { return };
    if s.peers.note(known, Reach::Down) {
        s.log_failure("Clearinghouse Service", &format!("{known} is down: {why}"));
    }
}

/// Join this server to the system of the other servers on its network:
/// what both know is then known to both.  The server that let it in.
pub fn join(s: &Server, admin: Admin) -> Result<Name, Refused> {
    if s.chs.servers().len() > 1 || !s.chs.xerox_servers().is_empty() {
        return Err(Refused::Because("This server is already on a network with others.".into()));
    }
    let me = s.member().ok_or_else(|| Refused::Because("This server is not registered.".into()))?;
    let domains = s.chs.domains_served(&me.name).map_err(own)?;
    let places = crate::xns::client::clearinghouse::find_clearinghouses(&s.client);
    let other = enter(&s.client, &s.chs, &places, &me, &domains, admin, Clock(s.clock_offset()))?;
    s.refresh_services();
    s.log("Clearinghouse Service", &format!("Joined the network of {other}."));
    Ok(other)
}

fn own(e: crate::chs::Error) -> Refused {
    Refused::Because(crate::exec::chs::problem(&e))
}

/// Make `chs`, the database of `me`, part of the system the servers at
/// `places` are in, once `admin` proves to administer it: a Drongo of that
/// system lets `me` in, and where only Xerox's servers are, `me` enters
/// itself as those do.  The server that was asked.
pub fn enter(client: &Arc<Endpoint>, chs: &Database, places: &[Addr], me: &Member, domains: &[(String, String)], admin: Admin, clock: Clock) -> Result<Name, Refused> {
    match peers::join(client, places, me, domains, admin) {
        Ok((other, secret)) => {
            chs.enter_system(secret).map_err(own)?;
            take_all(client, chs, me, &other)?;
            Ok(other.name)
        }
        Err(Refused::NotDrongo) => enter_xeroxs(client, chs, places, me, domains, admin, clock),
        Err(e) => Err(e),
    }
}

fn enter_xeroxs(client: &Arc<Endpoint>, chs: &Database, places: &[Addr], me: &Member, domains: &[(String, String)], admin: Admin, clock: Clock) -> Result<Name, Refused> {
    let (copy, other) = system_of_xerox(client, places, me, domains, admin, clock)?;
    chs.enter_system(copy.secret().map_err(own)?).map_err(own)?;
    chs.take_over(&copy).map_err(own)?;
    chs.set_server(me).map_err(own)?;
    Ok(other)
}

/// The first reading of another server's changes: all there is.
fn take_all(client: &Arc<Endpoint>, chs: &Database, me: &Member, other: &Member) -> Result<(), Refused> {
    let sealer = chs.sealer_of_system().map_err(own)?;
    let mut c = Courier::open(client, other.address()).map_err(Refused::Unreached)?;
    let got = peers::changes(&mut c, &sealer, me, (0, 0));
    c.close();
    chs.take_up(&other.name, &got?).map_err(own)?;
    chs.set_server(me).map_err(own)
}

#[cfg(test)]
pub(super) mod tests;
