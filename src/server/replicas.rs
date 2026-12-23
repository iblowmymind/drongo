//! Xerox's own Clearinghouses as servers of this system, while it admits
//! them (chs/stored.rs).  Real servers mail one another each change and
//! compare their entries at night (Services 11.2 `CHMailer`,
//! `CHAntiEntropyImpl`); a Drongo compares with them every minute, and as
//! soon as something changed here.

use super::peers::{down, Reach};
use super::Server;
use crate::chs::property;
use crate::chs::stored::{Clock, Described, Stored};
use crate::chs::system::{clearinghouse_name, is_glue, GLUE};
use crate::chs::Name;
use crate::xns::clearinghouse::replicas::{Failure, Replica};
use crate::xns::client::clearinghouse::read_addresses;
use crate::xns::idp::Addr;
use std::collections::HashMap;
use std::sync::Weak;
use std::time::{Duration, Instant};

/// How often a server is compared with, though nothing changed here.
const EVERY: Duration = Duration::from_secs(60);
/// How soon it is again when something did, or it did not answer.
const SOON: Duration = Duration::from_secs(5);
const LOOK: Duration = Duration::from_secs(1);

/// What was last seen of an entry at the other server and here, once each
/// had what the other has: entries may be stored differently and yet say
/// the same (how a group's levels are stamped).
type Met = HashMap<Name, (Option<Described>, Option<Described>)>;

impl Server {
    /// Keep in step with each of Xerox's servers this system has.
    pub(super) fn keep_in_step_with_xerox(&self) {
        let me = self.me.clone();
        std::thread::spawn(move || {
            while let Some(s) = me.upgrade() {
                if s.chs.admits_xerox() {
                    for name in s.chs.xerox_servers() {
                        if let std::collections::btree_map::Entry::Vacant(new) = s.peers.lock().entry(name.to_string()) {
                            new.insert(Reach::Down);
                            let me = me.clone();
                            std::thread::spawn(move || follow(&me, &name));
                        }
                    }
                }
                drop(s);
                std::thread::sleep(LOOK);
            }
        });
    }
}

fn follow(me: &Weak<Server>, name: &Name) {
    let known = name.to_string();
    let mut met = Met::new();
    let (mut compared, mut due) = (None, Instant::now());
    while let Some(s) = me.upgrade() {
        if !s.chs.admits_xerox() || !s.chs.xerox_servers().iter().any(|n| n.same(name)) {
            s.peers.lock().remove(&known);
            return;
        }
        let now = Instant::now();
        if now >= due || (compared != Some(s.chs.counted()) && due.duration_since(now) < EVERY - SOON) {
            let was = s.chs.counted();
            due = now + EVERY;
            match round(&s, name, &mut met) {
                Ok(changed) => {
                    if s.peers.note(&known, Reach::Up) {
                        s.log("Clearinghouse Service", &format!("{known} is up."));
                    }
                    if changed > 0 {
                        s.log("Clearinghouse Service", &format!("Changes taken from {known}: {changed}."));
                    }
                    compared = Some(if changed > 0 { s.chs.counted() } else { was });
                }
                Err(why) => {
                    drop(s);
                    down(me, &known, &why);
                    compared = Some(was);
                    due = now + SOON * 3;
                }
            }
        } else {
            drop(s);
        }
        std::thread::sleep(LOOK);
    }
}

/// Where a server says it is.
fn address(s: &Server, name: &Name) -> Option<Addr> {
    let (_, item) = s.chs.retrieve_item(name, property::ADDRESS_LIST).ok()?;
    read_addresses(&item).into_iter().next().map(|a| Addr { socket: crate::xns::COURIER_SOCKET, ..a })
}

/// Why a round of comparing did not get to its end.
enum Broken {
    Nowhere,
    Asking(Failure),
    Here(String),
}

impl std::fmt::Display for Broken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Broken::Nowhere => f.write_str("the Clearinghouse has no address of it."),
            Broken::Asking(e) => write!(f, "{e}."),
            Broken::Here(e) => f.write_str(e),
        }
    }
}

impl From<Failure> for Broken {
    fn from(e: Failure) -> Broken {
        Broken::Asking(e)
    }
}

impl From<crate::chs::Error> for Broken {
    fn from(e: crate::chs::Error) -> Broken {
        Broken::Here(crate::exec::chs::problem(&e))
    }
}

/// Compare every domain both servers keep, and take and give what differs:
/// how many rows changed here.
fn round(s: &Server, name: &Name, met: &mut Met) -> Result<usize, Broken> {
    let clock = Clock(s.clock_offset());
    let mut r = Replica::open(&s.client, &s.chs, clock, address(s, name).ok_or(Broken::Nowhere)?)?;
    let done = compare(s, &mut r, name, clock, met);
    r.close();
    done
}

fn compare(s: &Server, r: &mut Replica, server: &Name, clock: Clock, met: &mut Met) -> Result<usize, Broken> {
    let here = clearinghouse_name(&s.full_name());
    let mut changed = 0;
    // Who keeps what first, then the domains that server keeps.
    let mut domains = vec![(GLUE.to_string(), GLUE.to_string())];
    let mut at = 0;
    while let Some((organization, domain)) = domains.get(at).cloned() {
        at += 1;
        let Some(theirs) = Failure::unless_refused(r.described(&organization, &domain))? else { continue };
        let mut ours: HashMap<Name, Described> = HashMap::new();
        let named = |object: &str| Name::new(&object.to_lowercase(), &domain, &organization);
        for d in s.chs.described(&organization, &domain, clock)? {
            ours.insert(named(&d.object), d);
        }
        let mut fetched: Vec<Stored> = Vec::new();
        for d in &theirs {
            let n = named(&d.object);
            if ours.get(&n) != Some(d) && met.get(&n).is_none_or(|(there, _)| there.as_ref() != Some(d)) {
                fetched.extend(Failure::unless_refused(r.dump(&Name::new(&d.object, &domain, &organization)))?);
            }
        }
        // Twice, since an alias is taken only after what it stands for.
        for stored in fetched.iter().chain(&fetched) {
            changed += s.chs.take_up_stored(stored, clock)?;
        }
        let theirs: HashMap<Name, Described> = theirs.into_iter().map(|d| (named(&d.object), d)).collect();
        for d in s.chs.described(&organization, &domain, clock)? {
            let n = named(&d.object);
            let there = theirs.get(&n);
            if there != Some(&d) && met.get(&n).is_none_or(|(_, here)| here.as_ref() != Some(&d)) {
                Failure::unless_refused(r.tell(&Name::new(&d.object, &domain, &organization), &here, &d))?;
            }
            met.insert(n, (there.cloned(), Some(d)));
        }
        if at == 1 {
            domains.extend(s.chs.all_domains()?.into_iter().filter(|(o, d)| !(is_glue(o) && is_glue(d)) && s.chs.keepers(o, d).is_some_and(|k| k.iter().any(|n| n.same(server)))));
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests;
