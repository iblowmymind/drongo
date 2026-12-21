//! A Clearinghouse client: where another server's service is (its
//! address list), asked of this server's own Clearinghouse first and
//! then of the Clearinghouses that answer a broadcast for them (the
//! expanding-ring search, XNSServerLocationImpl).

use super::{simple_credentials, Courier, Endpoint, Error, Reply, Who};
use crate::chs::{property, Database, Name};
use crate::xns::courier::{Reader, Writer, PEX_EXPEDITED_COURIER, VERSION};
use crate::xns::idp::Addr;
use std::sync::Arc;
use std::time::Duration;

pub const PROGRAM: u32 = 2;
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

/// The Clearinghouses that answer a broadcast on this network.
pub fn find_clearinghouses(ep: &Arc<Endpoint>) -> Vec<Addr> {
    let Some(here) = ep.here() else { return Vec::new() };
    let call = Writer::default().word(VERSION).word(VERSION).word(0).word(1).long(PROGRAM).word(3).word(0).done();
    let to = Addr { net: here.net, host: [0xff; 6], socket: CLEARINGHOUSE_SOCKET };
    let mut found = Vec::new();
    for (_, body) in ep.exchange(to, PEX_EXPEDITED_COURIER, &call, LISTEN) {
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

/// RetrieveItem of `name`'s property `prop` from the Clearinghouse at
/// `at`: the distinguished name and the item.
pub fn retrieve_item(ep: &Arc<Endpoint>, at: Addr, name: &Name, prop: u32, who: Option<&Who>) -> Result<Option<(Name, Vec<u16>)>, Error> {
    let mut c = Courier::open(ep, at)?;
    let mut w = Writer::default();
    name.write(&mut w);
    w.long(prop);
    simple_credentials(&mut w, who);
    let r = c.call(PROGRAM, 3, 16, &w.done(), None);
    c.close();
    Ok(match r? {
        Reply::Return { results, .. } => {
            let mut r = Reader::new(&results);
            let found = Name::read(&mut r).map_err(|_| Error::Protocol("bad name"))?;
            let item = r.words().map_err(|_| Error::Protocol("bad item"))?;
            Some((found, item))
        }
        _ => None,
    })
}

/// Where the service `name` is: from this server's Clearinghouse, or
/// from another that knows it.  None if none does.
pub fn locate(ep: &Arc<Endpoint>, db: &Database, name: &Name, who: Option<&Who>) -> Option<(Name, Addr)> {
    if let Ok((found, item)) = db.retrieve_item(name, property::ADDRESS_LIST) {
        return read_addresses(&item).first().map(|&a| (found, a));
    }
    for ch in find_clearinghouses(ep) {
        if let Ok(Some((found, item))) = retrieve_item(ep, ch, name, property::ADDRESS_LIST, who) {
            if let Some(&a) = read_addresses(&item).first() {
                return Some((found, a));
            }
        }
    }
    None
}

/// One Courier session with another Clearinghouse, for many calls
/// (Compare Databases).
pub struct Remote {
    c: Courier,
    who: Option<Who>,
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

/// ListProperties' results: the distinguished name and the properties.
fn read_properties(results: &[u8]) -> Result<Vec<u32>, Error> {
    let mut r = Reader::new(results);
    Name::read(&mut r).map_err(|_| Error::Protocol("bad name"))?;
    let n = r.word().map_err(|_| Error::Protocol("bad properties"))?;
    (0..n.min(250)).map(|_| r.long().map_err(|_| Error::Protocol("bad properties"))).collect()
}

impl Remote {
    pub fn open(ep: &Arc<Endpoint>, at: Addr, who: Option<Who>) -> Result<Remote, Error> {
        Ok(Remote { c: Courier::open(ep, at)?, who })
    }

    pub fn close(self) {
        self.c.close();
    }

    /// Call `procedure` with `args` then the agent; the results and any
    /// sink's data, or None for an error the Clearinghouse reported.
    fn call(&mut self, procedure: u16, args: Writer, source: Option<&[u8]>) -> Result<Option<(Vec<u8>, Vec<u8>)>, Error> {
        let mut w = args;
        simple_credentials(&mut w, self.who.as_ref());
        Ok(match self.c.call(PROGRAM, 3, procedure, &w.done(), source)? {
            Reply::Return { results, bulk } => Some((results, bulk.unwrap_or_default())),
            Reply::Abort { .. } => None,
            Reply::Reject { .. } => return Err(Error::Protocol("call rejected")),
        })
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
        Ok(match self.c.call(PROGRAM, 3, 15, &w.done(), None)? {
            Reply::Return { results, .. } => Answer::Known(read_properties(&results)?),
            Reply::Abort { error: ARGUMENT_ERROR, args } if Reader::new(&args).word().is_ok_and(|p| NO_SUCH.contains(&p)) => Answer::NoSuchName,
            Reply::Abort { .. } => Answer::Other,
            Reply::Reject { .. } => return Err(Error::Protocol("call rejected")),
        })
    }

    /// ListProperties of an object.
    pub fn properties(&mut self, name: &Name) -> Result<Vec<u32>, Error> {
        let mut w = Writer::default();
        name.write(&mut w);
        let Some((results, _)) = self.call(15, w, None)? else { return Ok(Vec::new()) };
        read_properties(&results)
    }

    /// RetrieveItem: the item, or None if the property is not an item.
    pub fn item(&mut self, name: &Name, prop: u32) -> Result<Option<Vec<u16>>, Error> {
        let mut w = Writer::default();
        name.write(&mut w);
        w.long(prop);
        let Some((results, _)) = self.call(16, w, None)? else { return Ok(None) };
        let mut r = Reader::new(&results);
        Name::read(&mut r).map_err(|_| Error::Protocol("bad name"))?;
        r.words().map(Some).map_err(|_| Error::Protocol("bad item"))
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
