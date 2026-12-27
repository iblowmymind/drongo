//! Xerox's own Clearinghouses as servers of this system, while it admits
//! them (chs/stored.rs).  Real servers mail one another each change and
//! compare their entries at night (Services 11.2 `CHMailer`,
//! `CHAntiEntropyImpl`); a Drongo compares with them every minute, and as
//! soon as something changed here.

use super::peers::{down, Reach};
use super::Server;
use crate::chs::property;
use crate::chs::stored::{Clock, Described, Stored};
use crate::chs::system::{clearinghouse_name, is_glue, Member, GLUE};
use crate::chs::{Database, Name};
use crate::store::now_unix;
use crate::time::DateTime;
use crate::xns::clearinghouse::replicas::{Failure, Replica};
use crate::xns::client::clearinghouse::read_addresses;
use crate::xns::client::{time, Endpoint};
use crate::xns::idp::Addr;
use crate::xns::peers::{admitted, Admin, Refused};
use std::collections::HashMap;
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

/// How often a server is compared with, though nothing changed here.
const EVERY: Duration = Duration::from_secs(60);
/// The same for one of Services 5.0, which sends every entry whole each
/// time.
const EVERY_WHOLE: Duration = Duration::from_secs(15 * 60);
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
    let (mut compared, mut due, mut every) = (None, Instant::now(), EVERY);
    while let Some(s) = me.upgrade() {
        if !s.chs.admits_xerox() || !s.chs.xerox_servers().iter().any(|n| n.same(name)) {
            s.peers.lock().remove(&known);
            return;
        }
        let now = Instant::now();
        if now >= due || (compared != Some(s.chs.counted()) && due.duration_since(now) < every - SOON) {
            let was = s.chs.counted();
            match round(&s, name, &mut met) {
                Ok((changed, whole)) => {
                    every = if whole { EVERY_WHOLE } else { EVERY };
                    due = now + every;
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
fn address(chs: &Database, name: &Name) -> Option<Addr> {
    let (_, item) = chs.retrieve_item(name, property::ADDRESS_LIST).ok()?;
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
/// how many rows changed here, and whether every entry had to come whole.
fn round(s: &Server, name: &Name, met: &mut Met) -> Result<(usize, bool), Broken> {
    let clock = Clock(s.clock_offset());
    let mut r = Replica::open(&s.client, &s.chs, clock, address(&s.chs, name).ok_or(Broken::Nowhere)?)?;
    let here = clearinghouse_name(&s.full_name());
    let done = r.introduce(&here, s.courier_address()).map_err(Broken::from).and_then(|()| compare(&s.chs, &mut r, name, &here, clock, met));
    let whole = r.lists_names_only();
    r.close();
    Ok((done?, whole))
}

fn compare(chs: &Database, r: &mut Replica, server: &Name, here: &Name, clock: Clock, met: &mut Met) -> Result<usize, Broken> {
    let mut changed = 0;
    let mut compared = Vec::new();
    while let Some(domain) = next(chs, server, &compared)? {
        compared.push(domain.clone());
        let Some((theirs, took)) = take(chs, r, &domain, clock, met)? else { continue };
        changed += took;
        for d in chs.described(&domain.0, &domain.1, clock)? {
            let n = entry(&domain, &d);
            let there = theirs.get(&n);
            if there != Some(&d) && met.get(&n).is_none_or(|(_, here)| here.as_ref() != Some(&d)) {
                Failure::unless_refused(r.tell(&spelled(&domain, &d), here, &d))?;
            }
            met.insert(n, (there.cloned(), Some(d)));
        }
    }
    Ok(changed)
}

/// Take what a server has in a domain that is not here, or newer there:
/// what it says of each entry, and how many rows changed; none if it does
/// not keep the domain.
fn take(chs: &Database, r: &mut Replica, domain: &(String, String), clock: Clock, met: &Met) -> Result<Option<(HashMap<Name, Described>, usize)>, Broken> {
    let Some(theirs) = Failure::unless_refused(r.described(&domain.0, &domain.1))? else { return Ok(None) };
    let ours: HashMap<Name, Described> = chs.described(&domain.0, &domain.1, clock)?.into_iter().map(|d| (entry(domain, &d), d)).collect();
    let mut fetched: Vec<Stored> = Vec::new();
    for d in &theirs {
        let n = entry(domain, d);
        if ours.get(&n) != Some(d) && met.get(&n).is_none_or(|(there, _)| there.as_ref() != Some(d)) {
            fetched.extend(Failure::unless_refused(r.dump(&spelled(domain, d)))?);
        }
    }
    let mut changed = 0;
    // Twice, since an alias is taken only after what it stands for.
    for stored in fetched.iter().chain(&fetched) {
        changed += chs.take_up_stored(stored, clock)?;
    }
    Ok(Some((theirs.into_iter().map(|d| (entry(domain, &d), d)).collect(), changed)))
}

/// An entry's name as its server spells it.
fn spelled((organization, domain): &(String, String), d: &Described) -> Name {
    Name::new(&d.object, domain, organization)
}

/// An entry's name, the same for every server's spelling.
fn entry((organization, domain): &(String, String), d: &Described) -> Name {
    Name::new(&d.object.to_lowercase(), domain, organization)
}

/// The next domain to read from a server after those `read`: the one that
/// names the servers first, then those it keeps, which each one read may
/// name more of.
fn next(chs: &Database, server: &Name, read: &[(String, String)]) -> Result<Option<(String, String)>, Broken> {
    if read.is_empty() {
        return Ok(Some((GLUE.to_string(), GLUE.to_string())));
    }
    Ok(kept_by(chs, server)?.into_iter().find(|d| !read.contains(d)))
}

/// The domains a server keeps, but for the one that names the servers.
fn kept_by(chs: &Database, server: &Name) -> Result<Vec<(String, String)>, Broken> {
    let mut all = chs.all_domains()?;
    all.retain(|(o, d)| !(is_glue(o) && is_glue(d)) && chs.keepers(o, d).is_some_and(|k| k.iter().any(|n| n.same(server))));
    Ok(all)
}

/// How far two clocks may be apart and still take each other's
/// credentials.
const APART: i64 = 5 * 60;

/// All that the system of Xerox's Clearinghouses at `places` knows, which
/// `me` may enter: `admin` proves it with the password.  It is read as one
/// of their own servers reads a domain it is to keep (Services 11.2
/// `CHAdminBImpl.CreateSiblingDomain`), but every domain of the system, as
/// each Drongo has them.  The copy, and the server asked first.
pub(super) fn system_of_xerox(client: &Arc<Endpoint>, places: &[Addr], me: &Member, brings: &[(String, String)], admin: Admin, clock: Clock) -> Result<(Database, Name), Refused> {
    let because = |e: Broken| Refused::Because(format!("The Clearinghouse could not be read: {e}"));
    let own = |e: crate::chs::Error| because(e.into());
    let ours = now_unix() + clock.0;
    if let Some(theirs) = time::on_network(client).filter(|t| (t - ours).abs() > APART) {
        let shown = |t| DateTime::from_unix(t);
        return Err(Refused::Because(format!("The network's clock says {}, this server's {}. Set the Clock Offset first.", shown(theirs), shown(ours))));
    }
    let copy = Database::memory(Name::new("", &me.name.domain, &me.name.organization));
    copy.stamp_with(me.processor).and_then(|()| copy.admit_xerox(true)).map_err(own)?;
    let mut why = Broken::Nowhere;
    let mut read = Vec::new();
    let mut first = None;
    for &at in places {
        match read_from(client, &copy, at, clock, &mut read) {
            Ok(name) => {
                first = Some(name);
                break;
            }
            Err(e) => why = e,
        }
    }
    let first = first.ok_or_else(|| because(why))?;
    // What the first does not keep, from those that do.  One that is down
    // is read when it is back, as any server is (`follow`).
    for other in copy.xerox_servers() {
        let more = next(&copy, &other, &read).map_err(because)?.and_then(|_| address(&copy, &other));
        if let Some(at) = more {
            let _ = read_from(client, &copy, at, clock, &mut read);
        }
    }
    let name = copy.distinguished(&copy.complete(admin.name)).unwrap_or_else(|| copy.complete(admin.name));
    if !copy.check_password(&name, admin.password) {
        return Err(Refused::Because("Invalid name and password.".into()));
    }
    // A domain that is new is let in by those of a domain the system has.
    let of = kept_by(&copy, &first).map_err(because)?.into_iter().map(|(o, d)| Name::new("", &d, &o)).filter(|n| !is_glue(&n.organization));
    let of: Vec<Name> = of.collect();
    let Some(asked) = of.iter().find(|n| copy.administers(&name, &n.organization, &n.domain)).or(of.first()) else {
        return Err(because(Broken::Nowhere));
    };
    let brings: Vec<Name> = brings.iter().map(|(o, d)| Name::new("", d, o)).collect();
    admitted(&copy, me, &brings, &name, asked).map_err(Refused::Because)?;
    Ok((copy, first))
}

/// Read who keeps what from the Clearinghouse at an address, and each
/// domain it keeps but those `read` already: its name.
fn read_from(client: &Arc<Endpoint>, copy: &Database, at: Addr, clock: Clock, read: &mut Vec<(String, String)>) -> Result<Name, Broken> {
    let mut r = Replica::open(client, copy, clock, at)?;
    let mut all = || {
        let name = r.name()?;
        while let Some(domain) = next(copy, &name, read)? {
            take(copy, &mut r, &domain, clock, &Met::new())?;
            read.push(domain);
        }
        Ok(name)
    };
    let done = all();
    r.close();
    done
}

#[cfg(test)]
mod tests;
