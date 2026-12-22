//! The Routing Information Protocol (XSIS 028112, section 4): packet type 1
//! on socket 1, how routers tell which networks they reach.
//!
//! Follows the two routers there are to compare with, Services 11.2's
//! Internetwork Routing Service (`INRImpl`, `InrRoutingTableImpl`) and the
//! routing driver of SDS 14 (`xr_*` in `courmux`), which agree on:
//! - a tuple's delay is its low five bits; none is 0, 16 is out of reach;
//! - a delay heard is the hops from here, and is told on as one more;
//! - a route is replaced by a longer one only when its router has not
//!   repeated it for about 90 seconds, and is out of reach after about 180;
//! - a router that stops says that its networks are out of reach.

use super::idp::{self, Addr, Here, Packet};
use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

pub const SOCKET: u16 = 1;
pub const REQUEST: u16 = 1;
pub const RESPONSE: u16 = 2;
/// Out of reach.
pub const INFINITY: u16 = 16;
/// How often a router tells its table.
pub const PERIOD: Duration = Duration::from_secs(30);
const EXPIRY: Duration = Duration::from_secs(180);
const DOUBTED: Duration = Duration::from_secs(90);
/// The tuples of one packet: 576 bytes hold the header, the operation and
/// these (INRImpl.2).
const TUPLES: usize = 90;

pub type Net = [u8; 4];
const THIS_NET: Net = [0; 4];
pub const ALL_NETS: Net = [0xff; 4];
/// Another number for all networks that Services 11.2 takes (INRImpl.35).
const ALL_NETS_TOO: Net = [0xaa, 0xff, 0xff, 0xff];

/// A network and the delay a tuple gives it.
pub type Tuple = (Net, u16);

/// The tuples of a packet's data when it is of this operation.
fn tuples(data: &[u8], operation: u16) -> Option<Vec<Tuple>> {
    let (op, rest) = data.split_first_chunk::<2>()?;
    if u16::from_be_bytes(*op) != operation {
        return None;
    }
    Some(rest.as_chunks::<6>().0.iter().map(|t| ([t[0], t[1], t[2], t[3]], u16::from(t[5] & 0x1f))).collect())
}

/// The broadcast that asks the Ethernet's routers how far a network is
/// (Services 11.2 Pilot RoutingTableImpl.2).
pub fn request(here: Here, net: Net) -> Vec<u8> {
    let at = |host| Addr { net: here.net, host, socket: SOCKET };
    let body = [&REQUEST.to_be_bytes()[..], &net, &INFINITY.to_be_bytes()].concat();
    idp::build(idp::ROUTING, at([0xff; 6]), at(here.host), &body)
}

/// Response packets with these tuples, as many as they take; one with
/// none when there is nothing to tell.
pub fn responses(here: Here, dst: Addr, tuples: &[Tuple]) -> Vec<Vec<u8>> {
    let src = Addr { net: here.net, host: here.host, socket: SOCKET };
    let packet = |some: &[Tuple]| {
        let mut body = RESPONSE.to_be_bytes().to_vec();
        for (net, delay) in some {
            body.extend_from_slice(net);
            body.extend_from_slice(&delay.min(&INFINITY).to_be_bytes());
        }
        idp::build(idp::ROUTING, dst, src, &body)
    };
    if tuples.is_empty() {
        return vec![packet(&[])];
    }
    tuples.chunks(TUPLES).map(packet).collect()
}

/// The answer to a routing request, None for any other packet: each network
/// it names with its delay, or the whole table when it names all of them or
/// none.  `routes` are the networks reached and their hops from here.
pub fn answer(idp: &[u8], here: Here, routes: &[(Net, u16)]) -> Option<Vec<Vec<u8>>> {
    let p = Packet::parse(idp)?;
    if p.ptype != idp::ROUTING || p.dst.socket != SOCKET {
        return None;
    }
    let asked = tuples(p.data, REQUEST)?;
    let table: Vec<Tuple> = std::iter::once((here.net, 0)).chain(routes.iter().copied()).map(|(n, hops)| (n, hops + 1)).collect();
    let told = if asked.is_empty() || asked.iter().any(|(n, _)| [ALL_NETS, ALL_NETS_TOO].contains(n)) {
        table
    } else {
        asked.iter().map(|&(net, _)| (net, table.iter().find(|t| t.0 == net).map_or(INFINITY, |t| t.1))).collect()
    };
    Some(responses(here, Addr { net: here.net, ..p.src }, &told))
}

/// How a network is reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route<Via> {
    pub net: Net,
    /// The routers crossed on the way; `INFINITY` for one just lost.
    pub hops: u16,
    pub via: Via,
    heard: Instant,
}

/// The networks other routers have told of; `Via` is what leads to one.
pub struct Table<Via>(HashMap<Net, Route<Via>>);

impl<Via> Default for Table<Via> {
    fn default() -> Self {
        Table(HashMap::new())
    }
}

impl<Via: Copy + Eq + Hash> Table<Via> {
    /// The routes, by network.
    pub fn routes(&self) -> Vec<Route<Via>> {
        let mut v: Vec<Route<Via>> = self.0.values().copied().collect();
        v.sort_by_key(|r| r.net);
        v
    }

    pub fn get(&self, net: Net) -> Option<Route<Via>> {
        self.0.get(&net).copied()
    }

    /// Take in a routing packet's data from the router `via` leads to, and
    /// return the routes that are new, other than before or lost.
    pub fn hear(&mut self, here: Net, via: Via, data: &[u8], now: Instant) -> Vec<Route<Via>> {
        let mut changed = Vec::new();
        for (net, delay) in tuples(data, RESPONSE).unwrap_or_default() {
            if delay == 0 || [here, THIS_NET, ALL_NETS].contains(&net) {
                continue;
            }
            let route = Route { net, hops: delay.min(INFINITY), via, heard: now };
            let old = self.get(net);
            if old.is_some_and(|o| o.via != via && o.hops <= route.hops && now.saturating_duration_since(o.heard) < DOUBTED) {
                continue;
            }
            if route.hops < INFINITY {
                self.0.insert(net, route);
            } else if self.0.remove(&net).is_none() {
                continue;
            }
            if old.is_none_or(|o| (o.hops, o.via) != (route.hops, via)) {
                changed.push(route);
            }
        }
        changed
    }

    /// Take out the routes `gone` picks, and return them as lost.
    fn lose(&mut self, gone: impl Fn(&Route<Via>) -> bool) -> Vec<Route<Via>> {
        let lost: Vec<Route<Via>> = self.routes().into_iter().filter(gone).map(|r| Route { hops: INFINITY, ..r }).collect();
        for r in &lost {
            self.0.remove(&r.net);
        }
        lost
    }

    /// What led to other networks is gone: the routes lost with it.
    pub fn lose_via(&mut self, via: Via) -> Vec<Route<Via>> {
        self.lose(|r| r.via == via)
    }

    /// The routes lost because their router no longer repeats them.
    pub fn expire(&mut self, now: Instant) -> Vec<Route<Via>> {
        self.lose(|r| now.saturating_duration_since(r.heard) >= EXPIRY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Here = Here { net: [0, 0, 0, 7], host: [2, 0, 0, 0, 0, 1] };
    const ASKER: Addr = Addr { net: [0, 0, 0, 7], host: [0, 0, 0xaa, 0x11, 0x22, 0x33], socket: 0x4000 };

    fn net(n: u16) -> Net {
        let [a, b] = n.to_be_bytes();
        [0, 0, a, b]
    }

    fn data(operation: u16, tuples: &[Tuple]) -> Vec<u8> {
        let mut d = operation.to_be_bytes().to_vec();
        for (n, delay) in tuples {
            d.extend_from_slice(n);
            d.extend_from_slice(&delay.to_be_bytes());
        }
        d
    }

    /// The tuples of each packet that answers a request for these networks.
    fn asked(nets: &[Net], routes: &[(Net, u16)]) -> Vec<Vec<Tuple>> {
        let request = data(REQUEST, &nets.iter().map(|&n| (n, INFINITY)).collect::<Vec<_>>());
        let pkt = idp::build(idp::ROUTING, Addr { net: [0; 4], host: [0xff; 6], socket: SOCKET }, ASKER, &request);
        answer(&pkt, HERE, routes)
            .expect("an answer")
            .iter()
            .map(|a| {
                let p = Packet::parse(a).unwrap();
                assert!(a.len() <= idp::MAX_PACKET && p.dst == ASKER && p.src.socket == SOCKET);
                tuples(p.data, RESPONSE).unwrap()
            })
            .collect()
    }

    #[test]
    fn a_request_is_answered_for_the_networks_it_names_and_with_the_whole_table_for_all_or_none() {
        let routes = [(net(9), 2), (net(12), 1)];
        assert_eq!(asked(&[net(9), net(44)], &routes), [[(net(9), 3), (net(44), 16)]]);
        assert_eq!(asked(&[net(7)], &routes), [[(net(7), 1)]]);
        let all = [[(net(7), 1), (net(9), 3), (net(12), 2)]];
        assert_eq!(asked(&[ALL_NETS], &routes), all);
        assert_eq!(asked(&[ALL_NETS_TOO], &routes), all);
        assert_eq!(asked(&[], &routes), all);
    }

    #[test]
    fn a_table_too_long_for_one_packet_goes_in_several() {
        let routes: Vec<_> = (100..300).map(|n| (net(n), 1)).collect();
        let packets = asked(&[ALL_NETS], &routes);
        assert_eq!(packets.iter().map(Vec::len).collect::<Vec<_>>(), [90, 90, 21]);
    }

    #[test]
    fn a_longer_route_replaces_one_only_when_its_router_has_fallen_silent() {
        let mut t = Table::default();
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        assert_eq!(t.hear(HERE.net, 'a', &data(RESPONSE, &[(net(9), 2)]), start).len(), 1);
        assert!(t.hear(HERE.net, 'a', &data(RESPONSE, &[(net(9), 2)]), at(1)).is_empty(), "nothing new");
        assert!(t.hear(HERE.net, 'b', &data(RESPONSE, &[(net(9), 3)]), at(60)).is_empty());
        assert_eq!(t.get(net(9)).unwrap().via, 'a');
        assert_eq!(t.hear(HERE.net, 'b', &data(RESPONSE, &[(net(9), 3)]), at(91)).len(), 1);
        assert_eq!(t.get(net(9)).map(|r| (r.via, r.hops)), Some(('b', 3)));
        assert_eq!(t.hear(HERE.net, 'c', &data(RESPONSE, &[(net(9), 1)]), at(92)).len(), 1, "a shorter one at once");
    }

    #[test]
    fn a_route_is_lost_when_its_router_says_so_or_has_been_silent_for_three_minutes() {
        let mut t = Table::default();
        let start = Instant::now();
        t.hear(HERE.net, 'a', &data(RESPONSE, &[(net(9), 2), (net(10), 1), (HERE.net, 1), (net(11), 0)]), start);
        assert_eq!(t.routes().len(), 2, "not this network, nor one with no delay");
        assert!(t.hear(HERE.net, 'b', &data(RESPONSE, &[(net(9), 16)]), start).is_empty(), "another router's loss");
        let lost = t.hear(HERE.net, 'a', &data(RESPONSE, &[(net(9), 16)]), start);
        assert_eq!(lost.iter().map(|r| (r.net, r.hops)).collect::<Vec<_>>(), [(net(9), INFINITY)]);
        assert!(t.expire(start + Duration::from_secs(179)).is_empty());
        assert_eq!(t.expire(start + Duration::from_secs(180)).len(), 1);
        assert!(t.routes().is_empty());
    }
}
