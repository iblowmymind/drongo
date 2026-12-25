//! What the servers of one Clearinghouse system ask each other, in a
//! Courier program of Drongo's own: to be let into the system, and for the
//! changes made at another server.  It does the work of Services'
//! server-to-server Clearinghouse procedures (program 16: DumpObject,
//! EnumerateObjects) and of the updates its Clearinghouses mail each other
//! (SDS 14 GVDS `CHMailer`), between Drongos only.
//!
//! What a server says is sealed: at joining with the administrator's own
//! key, from then on with the system's secret, so only a server of the
//! system reads or answers it.

use super::client::clearinghouse::read_addresses;
use super::client::{Courier, Endpoint, Error, Reply};
use super::courier::{Later, Malformed, Outcome, Reader, Reject, Writer};
use super::idp::Addr;
use super::Directory;
use crate::chs::system::{clearinghouse_name, Changes, Member};
use crate::chs::{crypto, property, Database, Name};
use crate::prefix::secret::{random, Sealer};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const PROGRAM: u32 = 0x4452_0002;
pub const VERSION: u16 = 1;

const JOIN: u16 = 0;
const CHANGES: u16 = 1;

/// Join's error, with why in words.
const REFUSED: u16 = 1;

/// How long a server is kept waiting for a change; then it is told there
/// is none, which shows it that this one is there.
const WAIT: Duration = Duration::from_secs(20);
const NONCE: usize = 16;

/// Why a server is not let into a system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The answering server said so.
    Because(String),
    /// It is one of Xerox's.
    NotDrongo,
    Unreached(Error),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Because(why) => f.write_str(why),
            Refused::NotDrongo => f.write_str("That server is not a Drongo that can be joined."),
            Refused::Unreached(e) => write!(f, "The Clearinghouse could not be asked: {e}."),
        }
    }
}

/// The key an administrator's password makes for one joining.
fn joining_key(password_key: &crypto::Block, nonce: &[u8]) -> Sealer {
    let mut h = Sha256::new();
    h.update(password_key);
    h.update(nonce);
    Sealer::from_key(h.finalize().into())
}

fn member_json(m: &Member) -> Value {
    json!({"name": m.name.to_string(), "network": m.network, "processor": m.processor, "clearinghouse": m.clearinghouse})
}

fn read_member(j: &Value) -> Option<Member> {
    let mut processor = [0; 6];
    for (to, b) in processor.iter_mut().zip(j.get("processor")?.as_array()?) {
        *to = u8::try_from(b.as_u64()?).ok()?;
    }
    Some(Member {
        name: Name::parse(j.get("name")?.as_str()?, &Name::default()),
        network: u32::try_from(j.get("network")?.as_u64()?).ok()?,
        processor,
        clearinghouse: j.get("clearinghouse")?.as_bool()?,
    })
}

fn sealed(s: &Sealer, j: &Value) -> Vec<u8> {
    s.seal(j.to_string().as_bytes())
}

fn unsealed(s: &Sealer, b: &[u8]) -> Option<Value> {
    serde_json::from_slice(&s.open(b)?).ok()
}

/// Bytes with their count.
fn put(w: &mut Writer, b: &[u8]) {
    w.long(b.len() as u32).bytes(b);
}

fn take<'a>(r: &mut Reader<'a>) -> Result<&'a [u8], Malformed> {
    let n = r.long()?;
    r.take(n as usize)
}

/// Answer a call.
pub fn call(dir: &Arc<Directory>, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if version != VERSION {
        return Outcome::Reject(Reject::NoSuchVersion { low: VERSION, high: VERSION });
    }
    let r = &mut Reader::new(args);
    match procedure {
        JOIN => join_asked(dir, r),
        CHANGES => changes_asked(dir, r),
        _ => return Outcome::Reject(Reject::NoSuchProcedure),
    }
    .unwrap_or(Outcome::Reject(Reject::InvalidArguments))
}

fn refuse(why: &str) -> Outcome {
    Outcome::Abort { error: REFUSED, args: Writer::default().string(why).done() }
}

/// Whether `admin`, whose password was right, may let `joiner` and the
/// domains it brings into the system `db` knows; `asked` is in the domain
/// whose administrators open the system to a new one.
pub fn admitted(db: &Database, joiner: &Member, domains: &[Name], admin: &Name, asked: &Name) -> Result<(), String> {
    // Its own domain's administrator, if the domain is there already, or
    // one of the asked server's: a new domain is nobody's yet.
    let of = if db.domain_exists(&joiner.name.organization, &joiner.name.domain) { &joiner.name } else { asked };
    if !db.administers(admin, &of.organization, &of.domain) && !db.administers_organization(admin, &joiner.name.organization) {
        return Err(format!("{admin} is not an administrator of {}:{}.", of.domain, of.organization));
    }
    if let Some(d) = domains.iter().find(|d| db.domain_exists(&d.organization, &d.domain)) {
        return Err(format!("Domain {}:{} is already on that network.", d.domain, d.organization));
    }
    // One that was let in and did not get to the end asks again.
    let servers = db.servers();
    let again = servers.iter().any(|m| m.name.same(&joiner.name) && m.processor == joiner.processor) || {
        let entry = db.retrieve_item(&joiner.name, property::ADDRESS_LIST);
        entry.is_ok_and(|(_, at)| read_addresses(&at).iter().any(|a| a.host == joiner.processor))
    };
    if again {
        return Ok(());
    }
    if let Some(m) = servers.iter().find(|m| crate::xns::xchar::equivalent(&m.name.object, &joiner.name.object)) {
        return Err(format!("The server name {} is already used by {}.", joiner.name.object, m.name));
    }
    if let Some(m) = servers.iter().find(|m| m.processor == joiner.processor) {
        return Err(format!("The processor number {} is already that of {}.", crate::exec::format::processor(m.processor), m.name));
    }
    // Its name as a Clearinghouse server is free too: Xerox's servers and
    // the organizations are named there.
    match [joiner.name.clone(), clearinghouse_name(&joiner.name)].iter().find_map(|n| db.distinguished(n)) {
        Some(n) => Err(format!("{n} is already registered in the Clearinghouse.")),
        None => Ok(()),
    }
}

/// Join [administrator, nonce, sealed {server, domains}] -> [sealed
/// {server, secret}]: the administrator's password opens the system to a
/// new server.
fn join_asked(dir: &Arc<Directory>, r: &mut Reader) -> Result<Outcome, Malformed> {
    const WRONG: &str = "Invalid name and password.";
    let admin = Name::read(r)?;
    let nonce = r.take(NONCE)?;
    let proof = take(r)?;
    let db = &dir.db;
    let admin = db.distinguished(&db.complete(&admin)).unwrap_or(admin);
    let Some(key) = db.strong_key(&admin).map(|k| joining_key(&k, nonce)) else { return Ok(refuse(WRONG)) };
    let Some(asked) = unsealed(&key, proof) else {
        dir.counters.refusals.tell(&format!("A server was not let into the network: wrong password for {admin}."));
        return Ok(refuse(WRONG));
    };
    let joiner = asked.get("server").and_then(read_member).ok_or(Malformed)?;
    let domains: Vec<Name> = asked.get("domains").and_then(Value::as_array).ok_or(Malformed)?.iter().filter_map(|d| d.as_str().map(|d| Name::parse(&format!("x:{d}"), &Name::default()))).collect();
    if let Err(why) = admitted(db, &joiner, &domains, &admin, &dir.server) {
        return Ok(refuse(&why));
    }
    let (Ok(secret), Some(me)) = (db.secret(), db.servers().into_iter().find(|m| m.name.same(&dir.server))) else { return Ok(refuse("The Clearinghouse database could not be read.")) };
    if db.set_server(&joiner).is_err() {
        return Ok(refuse("The Clearinghouse database could not be written."));
    }
    let mut w = Writer::default();
    put(&mut w, &sealed(&key, &json!({"server": member_json(&me), "secret": secret})));
    Ok(Outcome::Return(w.done()))
}

/// Changes [sealed {server, copy, serial}] -> [sealed changes]: what this
/// server has counted past `serial`, as soon as there is something.
fn changes_asked(dir: &Arc<Directory>, r: &mut Reader) -> Result<Outcome, Malformed> {
    let Ok(sealer) = dir.db.sealer_of_system() else { return Ok(refuse("The Clearinghouse database could not be read.")) };
    let Some(asked) = unsealed(&sealer, take(r)?) else { return Ok(refuse("Not a server of this network.")) };
    let from = asked.get("server").and_then(read_member).ok_or(Malformed)?;
    let n = |k: &str| asked.get(k).and_then(Value::as_i64).ok_or(Malformed);
    let (copy, serial) = (n("copy")?, n("serial")?);
    // Where it is and what it runs, which it may not have been able to say
    // any other way.  One taken off the network stays off.
    match dir.db.servers().iter().find(|m| m.name.same(&from.name)) {
        None => return Ok(refuse("Not a server of this network.")),
        Some(m) if *m != from => drop(dir.db.set_server(&from)),
        Some(_) => {}
    }
    let (dir, until) = (dir.clone(), Instant::now() + WAIT);
    Ok(Outcome::Later(Later(Box::new(move || {
        if dir.db.counted() == (copy, serial) && Instant::now() < until {
            return None;
        }
        Some(match dir.db.changes(copy, serial) {
            Ok(c) => {
                let mut w = Writer::default();
                put(&mut w, &sealed(&sealer, &c.to_json()));
                Outcome::ReturnWithBulk { bulk: w.done(), results: Vec::new() }
            }
            Err(_) => refuse("The Clearinghouse database could not be read."),
        })
    }))))
}

fn answered(reply: Reply) -> Result<Vec<u8>, Refused> {
    match reply {
        Reply::Return { results, bulk } => Ok(bulk.unwrap_or(results)),
        Reply::Abort { error: REFUSED, args } => Err(Refused::Because(Reader::new(&args).string().unwrap_or_default())),
        Reply::Abort { .. } | Reply::Reject { .. } => Err(Refused::NotDrongo),
    }
}

/// What lets a server into a system: an administrator there.
#[derive(Clone, Copy, Debug)]
pub struct Admin<'a> {
    pub name: &'a Name,
    pub password: &'a str,
}

/// Ask the servers at `places` in turn to let `me` into their system;
/// `domains` are those `me` brings.  The server that did, and the system's
/// secret.
pub fn join(ep: &Arc<Endpoint>, places: &[Addr], me: &Member, domains: &[(String, String)], admin: Admin) -> Result<(Member, [u8; 32]), Refused> {
    let mut why = None;
    for &at in places {
        match ask_in(ep, at, me, domains, admin) {
            Ok(j) => return Ok(j),
            // What a server says of it tells more than one that is silent.
            Err(e @ Refused::Because(_)) => why = Some(e),
            Err(Refused::NotDrongo) => drop(why.get_or_insert(Refused::NotDrongo)),
            Err(Refused::Unreached(_)) => {}
        }
    }
    Err(why.unwrap_or_else(|| Refused::Because("No Clearinghouse answered.".into())))
}

fn ask_in(ep: &Arc<Endpoint>, at: Addr, me: &Member, domains: &[(String, String)], admin: Admin) -> Result<(Member, [u8; 32]), Refused> {
    let nonce = random::<NONCE>().map_err(|e| Refused::Because(e.to_string()))?;
    let key = joining_key(&crypto::strong_key(admin.password), &nonce);
    let mut w = Writer::default();
    admin.name.write(&mut w);
    let domains: Vec<String> = domains.iter().map(|(o, d)| format!("{d}:{o}")).collect();
    w.bytes(&nonce);
    put(&mut w, &sealed(&key, &json!({"server": member_json(me), "domains": domains})));
    let mut c = Courier::open(ep, at).map_err(Refused::Unreached)?;
    let r = c.call(PROGRAM, VERSION, JOIN, &w.done(), None).map_err(Refused::Unreached);
    c.close();
    let got = answered(r?)?;
    let unreadable = || Refused::Because("That server's answer could not be read.".into());
    let j = take(&mut Reader::new(&got)).ok().and_then(|b| unsealed(&key, b)).ok_or_else(unreadable)?;
    let secret: Vec<u8> = j.get("secret").and_then(Value::as_array).ok_or_else(unreadable)?.iter().filter_map(|b| b.as_u64().and_then(|b| u8::try_from(b).ok())).collect();
    Ok((j.get("server").and_then(read_member).ok_or_else(unreadable)?, secret.try_into().map_err(|_| unreadable())?))
}

/// The changes the server at the other end of `c` has counted past
/// `(copy, serial)`; it answers when there is one, or after a while.
pub fn changes(c: &mut Courier, sealer: &Sealer, me: &Member, (copy, serial): (i64, i64)) -> Result<Changes, Refused> {
    let mut w = Writer::default();
    put(&mut w, &sealed(sealer, &json!({"server": member_json(me), "copy": copy, "serial": serial})));
    let got = answered(c.call(PROGRAM, VERSION, CHANGES, &w.done(), None).map_err(Refused::Unreached)?)?;
    take(&mut Reader::new(&got)).ok().and_then(|b| unsealed(sealer, b)).and_then(|j| Changes::from_json(&j)).ok_or_else(|| Refused::Because("That server's answer could not be read.".into()))
}
