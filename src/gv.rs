//! A small Grapevine registration server, enough for Cedar 6.1's
//! GrapevineUser package at login and for its server lookups
//! (GVLocateImpl, GVNamesImpl, GVProtocolImpl):
//!
//! - RSPoll (socket 52b): echoMe (1) is answered with iAmEcho (2), so
//!   GVLocate finds this server;
//! - RSEnquiry (socket 50b, a byte stream): Authenticate, ReadConnect,
//!   ReadMembers, Expand, CheckStamp, IsInList and ReadRemark, in
//!   Grapevine's encoding (an operation word, then RNames as a length, a
//!   maximum length and the characters padded to a word).
//!
//! Its registry holds the servers' connect sites (`Cyan.pa` -> `5#1#`)
//! and either the enabled accounts or, on a server with a Clearinghouse,
//! the Clearinghouse's users and groups: `Smith.pa` is the object Smith
//! in domain pa of the server's organization (or in the server's own
//! domain, when there is no domain pa), and a group is an object with
//! members.

use super::bsp::{Closed, Conn, Reader};
use super::services::Account;
use super::{bsp, PupNet};
use std::collections::HashMap;
use std::sync::Arc;

pub const ENQUIRY: u32 = 0o50;
pub const POLL: u32 = 0o52;

pub(super) fn listen<'a>(net: &Arc<PupNet>, accounts: &[Account], directory: Option<Arc<crate::chs::Database>>, sites: impl Iterator<Item = (&'a str, u8)>) {
    let primary = net.ours[0];
    let network = net.pup_net;
    let mut individuals = HashMap::new();
    for account in accounts.iter().filter(|r| r.on && !r.user.trim().is_empty()) {
        individuals.entry(account.user.trim().to_ascii_lowercase()).or_insert_with(|| make_key(&account.password));
    }
    let connects = sites.map(|(name, host)| (format!("{}.pa", name.to_ascii_lowercase()), format!("{network:o}#{host:o}#"))).collect();
    let registry = Grapevine { individuals, groups: HashMap::new(), connects, stamp: [network, primary, 0x7f, 0, 0, 0], directory };
    let logger = net.clone();
    bsp::listen(net, primary, ENQUIRY, Arc::new(move |c| registry.serve(c, &|l| logger.log(l))));
    let reply = net.clone();
    net.listen(primary, POLL, Arc::new(move |p| {
        if p.ptype == 1 {
            reply.send(2, p.id, p.src, primary, POLL, &p.data);
        }
    }));
}

const OP_EXPAND: u16 = 1;
const OP_READ_MEMBERS: u16 = 2;
const OP_READ_OWNERS: u16 = 3;
const OP_READ_FRIENDS: u16 = 4;
const OP_CHECK_STAMP: u16 = 6;
const OP_READ_CONNECT: u16 = 7;
const OP_READ_REMARK: u16 = 8;
const OP_AUTHENTICATE: u16 = 9;
const OP_IS_IN_LIST: u16 = 46;

const DONE: u8 = 0;
const BAD_OPERATION: u8 = 4;
const BAD_RNAME: u8 = 6;
const BAD_PASSWORD: u8 = 7;
const GROUP: u8 = 0;
const INDIVIDUAL: u8 = 1;
const NOT_FOUND: u8 = 2;

/// GVBasics.MakeKey: the password folded into four words.
pub fn make_key(password: &str) -> [u16; 4] {
    let mut key = [0u16; 4];
    for (i, ch) in password.chars().enumerate() {
        let c = ch.to_ascii_lowercase() as u32 as u16;
        let j = (i / 2) % 4;
        key[j] ^= c.wrapping_shl(if i % 2 == 0 { 9 } else { 1 });
    }
    key
}

fn rname(r: &mut Reader) -> Result<String, Closed> {
    let n = r.word()? as usize;
    r.word()?;
    let b = r.get(n + (n & 1))?;
    Ok(b[..n].iter().map(|&c| c as char).collect())
}

fn gvstring(s: &str) -> Vec<u8> {
    let mut v = (s.len() as u16).to_be_bytes().to_vec();
    v.extend_from_slice(&(s.len() as u16).to_be_bytes());
    v.extend(s.bytes());
    if s.len() & 1 == 1 {
        v.push(0);
    }
    v
}

pub struct Grapevine {
    pub individuals: HashMap<String, [u16; 4]>,
    pub groups: HashMap<String, Vec<String>>,
    pub connects: HashMap<String, String>,
    /// The timestamp given with group answers: net, host, time.
    pub stamp: [u8; 6],
    /// The Clearinghouse whose users and groups the registry also holds.
    pub directory: Option<Arc<crate::chs::Database>>,
}

impl Grapevine {
    /// The Clearinghouse object an RName stands for.
    fn object(&self, rname: &str) -> Option<(Arc<crate::chs::Database>, crate::chs::Name)> {
        let db = self.directory.clone()?;
        let (object, registry) = rname.rsplit_once('.').unwrap_or((rname, ""));
        let default = db.complete(&crate::chs::Name::default());
        let domain = if !registry.is_empty() && db.domain_exists(&default.organization, registry) { registry.to_string() } else { default.domain.clone() };
        let n = db.distinguished(&crate::chs::Name::new(object, &domain, &default.organization))?;
        Some((db, n))
    }

    fn key(&self, lname: &str) -> Option<[u16; 4]> {
        self.individuals.get(lname).copied().or_else(|| {
            let (db, n) = self.object(lname)?;
            db.grapevine_key(&n)
        })
    }

    fn members(&self, lname: &str) -> Option<Vec<String>> {
        if let Some(g) = self.groups.get(lname) {
            return Some(g.clone());
        }
        let (db, n) = self.object(lname)?;
        let (_, members) = db.retrieve_members(&n, crate::chs::property::MEMBERS).ok()?;
        Some(members.iter().map(|m| format!("{}.{}", m.object, m.domain.to_ascii_lowercase())).collect())
    }

    fn kind(&self, name: &str) -> u8 {
        let n = name.to_ascii_lowercase();
        if self.individuals.contains_key(&n) || self.connects.contains_key(&n) {
            INDIVIDUAL
        } else if self.members(&n).is_some() {
            GROUP
        } else if self.object(&n).is_some() {
            INDIVIDUAL
        } else {
            NOT_FOUND
        }
    }

    pub fn serve(&self, c: &Conn, log: &dyn Fn(String)) -> Result<(), Closed> {
        let mut r = Reader::new(c);
        loop {
            let op = r.word()?;
            let name = rname(&mut r)?;
            let lname = name.to_ascii_lowercase();
            let k = self.kind(&name);
            let out: Vec<u8> = match op {
                OP_AUTHENTICATE => {
                    let b = r.get(8)?;
                    let key = [0, 2, 4, 6].map(|i| u16::from_be_bytes([b[i], b[i + 1]]));
                    let out = match self.key(&lname) {
                        None => vec![BAD_RNAME, k],
                        Some(want) if want != key => vec![BAD_PASSWORD, INDIVIDUAL],
                        Some(_) => vec![DONE, INDIVIDUAL],
                    };
                    log(format!("gv: authenticate {name} -> {}", if out[0] == DONE { "ok" } else { "refused" }));
                    out
                }
                OP_EXPAND | OP_READ_MEMBERS | OP_READ_OWNERS | OP_READ_FRIENDS | OP_CHECK_STAMP => {
                    r.get(6)?;
                    if k == NOT_FOUND {
                        vec![BAD_RNAME, NOT_FOUND]
                    } else if op == OP_CHECK_STAMP {
                        let mut v = vec![DONE, k];
                        v.extend_from_slice(&self.stamp);
                        v
                    } else if k != GROUP {
                        vec![BAD_RNAME, k]
                    } else {
                        let members = if matches!(op, OP_EXPAND | OP_READ_MEMBERS) { self.members(&lname).unwrap_or_default() } else { Vec::new() };
                        let body: Vec<u8> = members.iter().flat_map(|m| gvstring(m)).collect();
                        let mut v = vec![DONE, GROUP];
                        v.extend_from_slice(&self.stamp);
                        v.extend_from_slice(&((body.len() / 2) as u16).to_be_bytes());
                        v.extend(body);
                        v
                    }
                }
                OP_READ_CONNECT => match self.connects.get(&lname) {
                    Some(site) => {
                        let mut v = vec![DONE, INDIVIDUAL];
                        v.extend(gvstring(site));
                        v
                    }
                    None => vec![BAD_RNAME, k],
                },
                OP_READ_REMARK => {
                    if k == GROUP {
                        let mut v = vec![DONE, GROUP];
                        v.extend(gvstring(""));
                        v
                    } else {
                        vec![BAD_RNAME, k]
                    }
                }
                OP_IS_IN_LIST => {
                    let member = rname(&mut r)?;
                    r.get(3)?;
                    if k == GROUP {
                        let yes = self.members(&lname).unwrap_or_default().iter().any(|m| m.eq_ignore_ascii_case(&member));
                        vec![DONE, GROUP, yes as u8]
                    } else {
                        vec![BAD_RNAME, k]
                    }
                }
                _ => {
                    log(format!("gv: unhandled operation {op} {name}"));
                    vec![BAD_OPERATION, NOT_FOUND]
                }
            };
            if op != OP_AUTHENTICATE {
                log(format!("gv: operation {op} {name} -> {}", out[0]));
            }
            c.write(&out)?;
            c.flush()?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{make_pup, parse_pup, words, Pup, PupAddr};

    fn request(socket: u32, ptype: u8, data: Vec<u8>) -> Vec<u16> {
        request_at(socket, ptype, 42, data)
    }

    /// A Pup with its id: a BSP data Pup's id is its byte position.
    fn request_at(socket: u32, ptype: u8, id: u32, data: Vec<u8>) -> Vec<u16> {
        let p = Pup {
            ptype, id, data,
            dst: PupAddr { net: 1, host: 1, socket },
            src: PupAddr { net: 1, host: 0o105, socket: 0o777 },
        };
        let mut frame = vec![0x0145, 0o1000];
        frame.extend(words(&make_pup(&p)));
        frame
    }

    #[test]
    fn registration_serves_the_first_enabled_matching_account_over_bsp() {
        use crate::services::Services;
        let services = Services {
            grapevine: true,
            accounts: vec![
                Account { on: false, user: "Second.pa".into(), password: "disabled".into() },
                Account { on: true, user: "First.pa".into(), password: "first".into() },
                Account { on: true, user: "Second.pa".into(), password: "second".into() },
                Account { on: true, user: "SECOND.PA".into(), password: "duplicate".into() },
            ],
            ..Default::default()
        };
        let mut server = crate::Pup3::new(1, services, 0);
        let reply = |server: &crate::Pup3, kind| loop {
            let frame = server.replies.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
            let bytes: Vec<_> = frame[2..].iter().flat_map(|w| w.to_be_bytes()).collect();
            let p = parse_pup(&bytes).unwrap();
            if p.ptype == kind {
                break p;
            }
        };
        server.receive(&request(ENQUIRY, bsp::RFC, Vec::new()), 0);
        let rfc = reply(&server, bsp::RFC);
        let socket = u32::from_be_bytes(rfc.data[2..].try_into().unwrap());
        server.receive(&request(socket, bsp::ACK, vec![2, 0, 0, 1, 2, 0]), 0);
        let mut auth = OP_AUTHENTICATE.to_be_bytes().to_vec();
        auth.extend(gvstring("second.PA"));
        auth.extend(make_key("second").into_iter().flat_map(u16::to_be_bytes));
        server.receive(&request(socket, bsp::DATA, auth), 0);
        assert_eq!(reply(&server, bsp::ADATA).data, [DONE, INDIVIDUAL]);
        server.receive(&request(socket, bsp::END, Vec::new()), 0);
    }

    #[test]
    fn a_server_with_a_clearinghouse_authenticates_its_users_and_expands_its_groups() {
        use crate::chs::{property, Database, Name};
        use crate::services::Services;
        let db = Arc::new(Database::memory(Name::new("", "pa", "Xerox")));
        db.create_organization("Xerox").unwrap();
        db.create_domain("Xerox", "pa").unwrap();
        let smith = Name::new("Smith", "pa", "Xerox");
        db.create_object(&smith).unwrap();
        db.set_password(&smith, "secret").unwrap();
        let group = Name::new("CedarUsers", "pa", "Xerox");
        db.create_object(&group).unwrap();
        db.add_group(&group, property::MEMBERS, std::slice::from_ref(&smith)).unwrap();
        let services = Services { grapevine: true, directory: Some(db), ..Default::default() };
        let mut server = crate::Pup3::new(1, services, 0);
        let reply = |server: &mut crate::Pup3, kind| loop {
            let frame = server.replies.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
            let bytes: Vec<_> = frame[2..].iter().flat_map(|w| w.to_be_bytes()).collect();
            let p = parse_pup(&bytes).unwrap();
            if p.ptype == bsp::ADATA {
                // Acknowledge, so the server goes on.
                let to = p.id.wrapping_add(p.data.len() as u32);
                server.receive(&request_at(p.src.socket, bsp::ACK, to, vec![2, 0, 0, 1, 2, 0]), 0);
            }
            if p.ptype == kind && (kind != bsp::ADATA || !p.data.is_empty()) {
                break p;
            }
        };
        server.receive(&request(ENQUIRY, bsp::RFC, Vec::new()), 0);
        let rfc = reply(&mut server, bsp::RFC);
        let socket = u32::from_be_bytes(rfc.data[2..].try_into().unwrap());
        server.receive(&request(socket, bsp::ACK, vec![2, 0, 0, 1, 2, 0]), 0);
        let ask = |op: u16, name: &str, extra: Vec<u8>| {
            let mut v = op.to_be_bytes().to_vec();
            v.extend(gvstring(name));
            v.extend(extra);
            v
        };
        let mut at = 42;
        let mut send = |server: &mut crate::Pup3, data: Vec<u8>| {
            let n = data.len() as u32;
            server.receive(&request_at(socket, bsp::DATA, at, data), 0);
            at += n;
        };
        send(&mut server, ask(OP_AUTHENTICATE, "smith.pa", make_key("secret").into_iter().flat_map(u16::to_be_bytes).collect()));
        assert_eq!(reply(&mut server, bsp::ADATA).data, [DONE, INDIVIDUAL]);
        send(&mut server, ask(OP_AUTHENTICATE, "Smith.pa", make_key("wrong").into_iter().flat_map(u16::to_be_bytes).collect()));
        assert_eq!(reply(&mut server, bsp::ADATA).data, [BAD_PASSWORD, INDIVIDUAL]);
        send(&mut server, ask(OP_EXPAND, "CedarUsers.pa", vec![0; 6]));
        let d = reply(&mut server, bsp::ADATA).data;
        assert_eq!(&d[..2], &[DONE, GROUP]);
        assert_eq!(&d[10..], gvstring("Smith.pa").as_slice());
        server.receive(&request(socket, bsp::END, Vec::new()), 0);
    }

    #[test]
    fn key() {
        // GVBasics.MakeKey of "cedar": c<<9 ^ ..., e<<1, ...
        let k = super::make_key("cedar");
        assert_eq!(k[0], (b'c' as u16) << 9 ^ (b'e' as u16) << 1);
        assert_eq!(k[1], (b'd' as u16) << 9 ^ (b'a' as u16) << 1);
        assert_eq!(k[2], (b'r' as u16) << 9);
        assert_eq!(super::make_key("CEDAR"), k);
    }
}
