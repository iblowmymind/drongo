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
