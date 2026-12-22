//! A Clearinghouse client: where another server's service is (its
//! address list), asked of this server's own Clearinghouse first and
//! then of the Clearinghouses that answer a broadcast for them (the
//! expanding-ring search, XNSServerLocationImpl).

use super::{simple_credentials, Courier, Endpoint, Error, Reply, Who};
use crate::chs::{property, Database, Name};
use crate::xns::clearinghouse;
use crate::xns::courier::{Reader, Writer, PEX_EXPEDITED_COURIER, VERSION};
use crate::xns::idp::Addr;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

pub const PROGRAM: u32 = 2;
/// The version asked for first, and the one asked for when a Clearinghouse
/// (before Services 10) refuses it: Services 11.2 `CHMUXer.3`.
const NEW: u16 = clearinghouse::VERSIONS.1;
const OLD: u16 = clearinghouse::VERSIONS.0;
const CLEARINGHOUSE_SOCKET: u16 = 20;
/// How long a broadcast for Clearinghouses waits for answers.
const LISTEN: Duration = Duration::from_millis(1500);
/// The most addresses one list is read for.
const MAX_ADDRESSES: u16 = 64;

/// An address list item: a count, then each address's six words.
pub fn read_addresses(words: &[u16]) -> Vec<Addr> {
    let b: Vec<u8> = words.iter().flat_map(|w| w.to_be_bytes()).collect();
    let mut r = Reader::new(&b);
    let n = r.word().unwrap_or(0).min(MAX_ADDRESSES);
    let mut v = Vec::new();
    for _ in 0..n {
        let Some(a) = b.get(2 + v.len() * 12..2 + (v.len() + 1) * 12) else { break };
        v.push(Addr { net: [a[0], a[1], a[2], a[3]], host: [a[4], a[5], a[6], a[7], a[8], a[9]], socket: u16::from_be_bytes([a[10], a[11]]) });
    }
    v
}

/// How far the expanding ring reaches: first the networks this many
/// routers away and nearer, then, when no Clearinghouse there answers, the
/// next number (SDS 14 `CHNameToAddrMapper.GenerateServerAddresses`).
const RINGS: [u16; 2] = [3, 6];
/// The most networks one ring asks.
const MAX_NETWORKS: usize = 64;

/// The Clearinghouses that answer a broadcast, on this network and those
/// around it: the nearest ring that has one, or else those that speak only
/// the old version.
pub fn find_clearinghouses(ep: &Arc<Endpoint>) -> Vec<Addr> {
    let mut asked = Vec::new();
    for hops in RINGS {
        let nets = ep.networks(hops);
        if hops != RINGS[0] && nets == asked {
            continue;
        }
        let found = ring(ep, &nets, NEW);
        if !found.is_empty() {
            return found;
        }
        asked = nets;
    }
    ring(ep, &asked, OLD)
}

fn ring(ep: &Arc<Endpoint>, nets: &[[u8; 4]], version: u16) -> Vec<Addr> {
    let Some(here) = ep.here() else { return Vec::new() };
    let call = Writer::default().word(VERSION).word(VERSION).word(0).word(1).long(PROGRAM).word(version).word(0).done();
    let nets = std::iter::once(here.net).chain(nets.iter().copied()).take(MAX_NETWORKS);
    let to: Vec<Addr> = nets.map(|net| Addr { net, host: [0xff; 6], socket: CLEARINGHOUSE_SOCKET }).collect();
    let mut found = Vec::new();
    for (_, body) in ep.exchange(&to, PEX_EXPEDITED_COURIER, &call, LISTEN) {
        // [low, high, return (2), tid, addresses].
        let mut r = Reader::new(&body);
        let head = (r.word(), r.word(), r.word(), r.word());
        if head.2 != Ok(2) {
            continue;
        }
        let words: Vec<u16> = r.rest().chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect();
        for a in read_addresses(&words) {
            if !found.contains(&a) && !(a.host == here.host && a.net == here.net) {
                found.push(a);
            }
        }
    }
    found
}

/// The most Clearinghouses one question is put to.
const MAX_ASKED: usize = 32;

/// Put a question to Clearinghouses until `ask` has its answer: those of
/// `first`, and, right after one that says another keeps the domain, those
/// it names (`elsewhere`). `ask` hears an error for each that cannot be
/// reached.
fn walk<C, T>(first: Vec<Addr>, mut open: impl FnMut(Addr) -> Result<C, Error>, mut ask: impl FnMut(Result<&mut C, Error>) -> Option<T>, mut elsewhere: impl FnMut(C) -> Option<Vec<Addr>>) -> Option<T> {
    let mut asked: Vec<Addr> = Vec::new();
    let mut next: VecDeque<Addr> = first.into();
    while let Some(at) = next.pop_front() {
        if asked.contains(&at) || asked.len() >= MAX_ASKED {
            continue;
        }
        asked.push(at);
        let mut c = match open(at) {
            Ok(c) => c,
            Err(e) => {
                if let Some(t) = ask(Err(e)) {
                    return Some(t);
                }
                continue;
            }
        };
        if let Some(t) = ask(Ok(&mut c)) {
            return Some(t);
        }
        match elsewhere(c) {
            Some(named) if named.is_empty() => {
                if let Some(t) = ask(Err(Error::NoAnswer)) {
                    return Some(t);
                }
            }
            Some(named) => named.into_iter().rev().for_each(|a| next.push_front(a)),
            None => {}
        }
    }
    None
}

/// Put a question to the other Clearinghouses until `ask` has its answer,
/// as [`walk`] does.
pub fn ask_others<T>(ep: &Arc<Endpoint>, who: Option<&Who>, ask: impl FnMut(Result<&mut Remote, Error>) -> Option<T>) -> Option<T> {
    walk(find_clearinghouses(ep), |at| Remote::open(ep, at, who.cloned()), ask, Remote::elsewhere)
}

/// Where the service `name` is: from this server's Clearinghouse, or
/// from another that knows it.  None if none does.
pub fn locate(ep: &Arc<Endpoint>, db: &Database, name: &Name, who: Option<&Who>) -> Option<(Name, Addr)> {
    if let Ok((found, item)) = db.retrieve_item(name, property::ADDRESS_LIST) {
        return read_addresses(&item).first().map(|&a| (found, a));
    }
    ask_others(ep, who, |c| {
        let (found, item) = c.ok()?.named_item(name, property::ADDRESS_LIST).ok()??;
        read_addresses(&item).first().map(|&a| (found, a))
    })
}

/// One Courier session with another Clearinghouse, for many calls
/// (Compare Databases).
pub struct Remote {
    c: Courier,
    who: Option<Who>,
    /// The version it speaks, as far as is known.
    version: u16,
    /// What the last WrongServer error named: the entry whose members are
    /// the Clearinghouses that keep the domain asked about.
    hint: Option<Name>,
}

/// What a Clearinghouse says of a name.
pub enum Answer {
    /// The properties it has.
    Known(Vec<u32>),
    NoSuchName,
    /// It could not say: another Clearinghouse has the domain, or it
    /// refused the call.
    Other,
}

/// CHOps3's ArgumentError, and its problems from noSuchOrganization to
/// noSuchObject.
const ARGUMENT_ERROR: u16 = 2;
const NO_SUCH: std::ops::RangeInclusive<u16> = 14..=16;

/// Courier's rejection for a version not served.
const NO_SUCH_VERSION: u16 = 1;

/// CHOps3's WrongServer [hint: ObjectName].
const WRONG_SERVER: u16 = 5;
/// The most Clearinghouses of a hint asked about (SDS 14
/// `CHNameToAddrMapper.ProcessHint`).
const MAX_HINTED: usize = 20;

const NEXT_SEGMENT: u16 = 0;
const MAX_LISTED: usize = 100_000;

/// A StreamOf whose items `item` reads, from a sink's bulk data.
fn read_stream<T>(b: &[u8], mut item: impl FnMut(&mut Reader) -> Option<T>) -> Option<Vec<T>> {
    let mut r = Reader::new(b);
    let mut v = Vec::new();
    loop {
        let kind = r.word().ok()?;
        let n = r.word().ok()?;
        for _ in 0..n {
            v.push(item(&mut r)?);
            if v.len() > MAX_LISTED {
                return None;
            }
        }
        if kind != NEXT_SEGMENT {
            return Some(v);
        }
    }
}

/// Make a call in `version`, and in the old version, from then on, if the
/// new one is refused.
fn in_a_version_spoken(version: &mut u16, mut call: impl FnMut(u16) -> Result<Reply, Error>) -> Result<Reply, Error> {
    let r = call(*version)?;
    if *version == NEW && matches!(r, Reply::Reject { reason: NO_SUCH_VERSION, .. }) {
        *version = OLD;
        return call(OLD);
    }
    Ok(r)
}

/// ListProperties' results: the distinguished name and the properties.
fn read_properties(version: u16, results: &[u8]) -> Result<Vec<u32>, Error> {
    let mut r = Reader::new(results);
    Name::read(&mut r).map_err(|_| Error::Protocol("bad name"))?;
    let n = r.word().map_err(|_| Error::Protocol("bad properties"))?;
    (0..n.min(250)).map(|_| r.long().map(|p| clearinghouse::listed_property(version, p)).map_err(|_| Error::Protocol("bad properties"))).collect()
}

impl Remote {
    pub fn open(ep: &Arc<Endpoint>, at: Addr, who: Option<Who>) -> Result<Remote, Error> {
        Ok(Remote { c: Courier::open(ep, at)?, who, version: NEW, hint: None })
    }

    pub fn close(self) {
        self.c.close();
    }

    /// Call `procedure`, in the version this Clearinghouse speaks.
    fn ask(&mut self, procedure: u16, args: &[u8], source: Option<&[u8]>) -> Result<Reply, Error> {
        let c = &mut self.c;
        in_a_version_spoken(&mut self.version, |v| c.call(PROGRAM, v, procedure, args, source))
    }

    /// Call `procedure` with `args` then the agent; the results and any
    /// sink's data, or None for an error the Clearinghouse reported.
    fn call(&mut self, procedure: u16, args: Writer, source: Option<&[u8]>) -> Result<Option<(Vec<u8>, Vec<u8>)>, Error> {
        let mut w = args;
        simple_credentials(&mut w, self.who.as_ref());
        Ok(match self.ask(procedure, &w.done(), source)? {
            Reply::Return { results, bulk } => Some((results, bulk.unwrap_or_default())),
            Reply::Abort { error, args } => {
                self.note(error, &args);
                None
            }
            Reply::Reject { .. } => return Err(Error::Protocol("call rejected")),
        })
    }

    fn note(&mut self, error: u16, args: &[u8]) {
        if error == WRONG_SERVER {
            self.hint = Name::read(&mut Reader::new(args)).ok();
        }
    }

    /// Whether this Clearinghouse said that another keeps the domain.
    pub fn sent_elsewhere(&self) -> bool {
        self.hint.is_some()
    }

    /// End the session. The addresses of the Clearinghouses it sent the
    /// caller to, if it did: those of the hint's members, asked of it.
    pub fn elsewhere(mut self) -> Option<Vec<Addr>> {
        let hint = self.hint.take();
        let named = hint.map(|hint| {
            let servers = self.members(&hint, property::MEMBERS).ok().flatten().unwrap_or_default();
            let mut at = Vec::new();
            for s in servers.iter().take(MAX_HINTED) {
                if let Ok(Some(item)) = self.item(s, property::ADDRESS_LIST) {
                    at.extend(read_addresses(&item));
                }
            }
            at
        });
        self.close();
        named
    }

    /// ListDomainsServed: (organization, domain).
    pub fn domains_served(&mut self) -> Result<Vec<(String, String)>, Error> {
        let mut w = Writer::default();
        w.word(1);
        let Some((_, bulk)) = self.call(1, w, None)? else { return Ok(Vec::new()) };
        read_stream(&bulk, |r| Some((r.string().ok()?, r.string().ok()?))).ok_or(Error::Protocol("bad domain list"))
    }

    /// ListObjects of every object in a domain, under any property.
    pub fn objects(&mut self, organization: &str, domain: &str) -> Result<Vec<String>, Error> {
        self.matching(&Name::new("*", domain, organization), property::ALL)
    }

    /// ListObjects of the objects a pattern matches that have a property.
    pub fn matching(&mut self, pattern: &Name, prop: u32) -> Result<Vec<String>, Error> {
        let mut w = Writer::default();
        pattern.write(&mut w);
        w.long(prop).word(1);
        let Some((_, bulk)) = self.call(7, w, None)? else { return Ok(Vec::new()) };
        read_stream(&bulk, |r| r.string().ok()).ok_or(Error::Protocol("bad object list"))
    }

    /// ListProperties of a name, or why there are none.
    pub fn known(&mut self, name: &Name) -> Result<Answer, Error> {
        let mut w = Writer::default();
        name.write(&mut w);
        simple_credentials(&mut w, self.who.as_ref());
        Ok(match self.ask(15, &w.done(), None)? {
            Reply::Return { results, .. } => Answer::Known(read_properties(self.version, &results)?),
            Reply::Abort { error: ARGUMENT_ERROR, args } if Reader::new(&args).word().is_ok_and(|p| NO_SUCH.contains(&p)) => Answer::NoSuchName,
            Reply::Abort { error, args } => {
                self.note(error, &args);
                Answer::Other
            }
            Reply::Reject { .. } => return Err(Error::Protocol("call rejected")),
        })
    }

    /// ListProperties of an object.
    pub fn properties(&mut self, name: &Name) -> Result<Vec<u32>, Error> {
        let mut w = Writer::default();
        name.write(&mut w);
        let Some((results, _)) = self.call(15, w, None)? else { return Ok(Vec::new()) };
        read_properties(self.version, &results)
    }

    /// RetrieveItem: the item, or None if the property is not an item.
    pub fn item(&mut self, name: &Name, prop: u32) -> Result<Option<Vec<u16>>, Error> {
        Ok(self.named_item(name, prop)?.map(|(_, item)| item))
    }

    /// RetrieveItem: the distinguished name and the item, or None if there
    /// is none.
    pub fn named_item(&mut self, name: &Name, prop: u32) -> Result<Option<(Name, Vec<u16>)>, Error> {
        let mut w = Writer::default();
        name.write(&mut w);
        w.long(prop);
        let Some((results, _)) = self.call(16, w, None)? else { return Ok(None) };
        let mut r = Reader::new(&results);
        let found = Name::read(&mut r).map_err(|_| Error::Protocol("bad name"))?;
        Ok(Some((found, r.words().map_err(|_| Error::Protocol("bad item"))?)))
    }

    /// RetrieveMembers: the group, or None if the property is not a group.
    pub fn members(&mut self, name: &Name, prop: u32) -> Result<Option<Vec<Name>>, Error> {
        let mut w = Writer::default();
        name.write(&mut w);
        w.long(prop).word(1);
        let Some((_, bulk)) = self.call(18, w, None)? else { return Ok(None) };
        read_stream(&bulk, |r| Name::read(r).ok()).map(Some).ok_or(Error::Protocol("bad member list"))
    }

    /// CreateObject; false if the Clearinghouse refused it.
    pub fn create(&mut self, name: &Name) -> Result<bool, Error> {
        let mut w = Writer::default();
        name.write(&mut w);
        Ok(self.call(2, w, None)?.is_some())
    }

    /// AddItemProperty; false if refused.
    pub fn add_item(&mut self, name: &Name, prop: u32, item: &[u16]) -> Result<bool, Error> {
        let mut w = Writer::default();
        name.write(&mut w);
        w.long(prop).words(item);
        Ok(self.call(13, w, None)?.is_some())
    }

    /// AddGroupProperty with its members sent as an immediate source;
    /// false if refused.
    pub fn add_group(&mut self, name: &Name, prop: u32, members: &[Name]) -> Result<bool, Error> {
        let mut w = Writer::default();
        name.write(&mut w);
        w.long(prop).word(1);
        let mut s = Writer::default();
        s.word(1).word(members.len().min(usize::from(u16::MAX)) as u16);
        for m in members.iter().take(usize::from(u16::MAX)) {
            m.write(&mut s);
        }
        Ok(self.call(12, w, Some(&s.done()))?.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_follows_a_clearinghouse_that_names_the_ones_that_keep_the_domain() {
        let at = |n: u8| Addr { net: [0, 0, 0, n], host: [0, 0, 0xAA, 0, 0, n], socket: 5 };
        // 1 sends the caller to 3 and back to itself; 3 knows; 2 is never
        // asked, since those 1 names come first.
        let mut asked = Vec::new();
        let got = walk(
            vec![at(1), at(2)],
            Ok,
            |c| {
                let c = *c.unwrap();
                asked.push(c.net[3]);
                (c == at(3)).then_some("found")
            },
            |c| (c == at(1)).then(|| vec![at(1), at(3)]),
        );
        assert_eq!((got, asked), (Some("found"), vec![1, 3]));
        // One that names nobody who can be asked is as one not reached.
        let mut lost = 0;
        assert_eq!(walk(vec![at(1)], Ok, |c| { lost += usize::from(c.is_err()); None::<()> }, |_| Some(Vec::new())), None);
        assert_eq!(lost, 1);
    }

    #[test]
    fn a_clearinghouse_that_refuses_the_new_version_is_asked_in_the_old_one_from_then_on() {
        let mut version = NEW;
        let mut asked = Vec::new();
        for _ in 0..2 {
            let r = in_a_version_spoken(&mut version, |v| {
                asked.push(v);
                Ok(if v == NEW { Reply::Reject { reason: NO_SUCH_VERSION, args: vec![0, 1, 0, 2] } } else { Reply::Return { results: Vec::new(), bulk: None } })
            });
            assert!(matches!(r, Ok(Reply::Return { .. })));
        }
        assert_eq!(asked, [3, 2, 2]);
        // Its property numbers come low word first.
        let mut w = Writer::default();
        Name::new("Files", "Old", "Xerox").write(&mut w);
        w.word(1).word(4).word(0);
        assert_eq!(read_properties(version, &w.done()).ok(), Some(vec![property::ADDRESS_LIST]));
    }
}
