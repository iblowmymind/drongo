//! The Clearinghouse, program 2 versions 2 and 3 (Clearinghouse2.cr,
//! CHOps3.cr; entries per XSIS 168404), and its access-list program 127
//! (CHACLOps1.cr), over the Clearinghouse database.
//!
//! Anyone, nobody included, may read.  Changes need the caller's
//! credentials: an administrator of the name's domain (or organization)
//! may change anything in it; the administrators named on a group may
//! change its members, and those on its self-control list may add and
//! remove themselves.

pub mod replicas;

use super::authentication::{self, Agent, Credentials};
use super::courier::{Bulk, Finish, Malformed, Outcome, Reader, Reject, Writer};
use super::Directory;
use crate::chs::system::is_glue;
use crate::chs::{self, property, AccessList, Error, Name, Scope};
use std::sync::Arc;

pub const PROGRAM: u32 = 2;
pub const VERSIONS: (u16, u16) = (2, 3);
pub const ACL_PROGRAM: u32 = 127;
pub const ACL_VERSION: u16 = 1;

/// Remote errors.
const CALL_ERROR: u16 = 1;
const ARGUMENT_ERROR: u16 = 2;
const PROPERTY_ERROR: u16 = 3;
const UPDATE_ERROR: u16 = 4;
const WRONG_SERVER: u16 = 5;
const AUTHENTICATION_ERROR: u16 = 6;
const LIST_NOT_FOUND: u16 = 7;
const ACCESS_RIGHTS_INSUFFICIENT: u16 = 1;
const USE_COURIER: u16 = 4;
const OTHER: u16 = 5;
/// Stream segments.
const NEXT_SEGMENT: u16 = 0;
const LAST_SEGMENT: u16 = 1;
/// Names in one stream segment.
const SEGMENT: usize = 100;

/// The procedures an expedited (single packet) call reaches, as the
/// `CHProtocol` table of SDS 14's GVX base marks them: RetrieveAddresses,
/// LookupObject, ListProperties, RetrieveItem and 26.
const EXPEDITED: [u16; 5] = [0, 4, 15, 16, 26];
/// The most bytes of results one answer packet holds: an IDP packet's 576
/// less its header, the Packet Exchange's, Courier's versions, and the
/// message's type and transaction.
const EXPEDITED_BYTES: usize = 576 - 30 - 6 - 4 - 4;

/// CallError `[useCourier]`: what an expedited call that needs a connection
/// gets, and one whose answer is larger than a packet (SDS 14 GVDS
/// `CHServerPacketExchanger`: `ExpeditedCourierStubToServerMUXer`,
/// `DispatchIt`, and `ExpeditedAccessControl` for every call of the
/// access list program).
pub fn needs_courier() -> Outcome {
    Outcome::Abort { error: CALL_ERROR, args: Writer::default().word(USE_COURIER).done() }
}

/// Whether an expedited call may be made at all; another version is left
/// to be refused as one.
pub fn may_be_expedited(version: u16, procedure: u16) -> bool {
    !(VERSIONS.0..=VERSIONS.1).contains(&version) || EXPEDITED.contains(&procedure)
}

/// The answer to an expedited call, if a packet holds it.
pub fn in_a_packet(answer: Outcome) -> Outcome {
    match answer {
        Outcome::Return(b) if b.len() > EXPEDITED_BYTES => needs_courier(),
        o => o,
    }
}

impl Name {
    /// Parts of any length: each service says itself what a name too long
    /// for a Clearinghouse is (illegalObjectName, noSuchRecipient).
    pub fn read(r: &mut Reader) -> Result<Name, Malformed> {
        Ok(Name { organization: r.string()?, domain: r.string()?, object: r.string()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.string(&self.organization).string(&self.domain).string(&self.object);
    }
}

fn name_bytes(n: &Name) -> Vec<u8> {
    let mut w = Writer::default();
    n.write(&mut w);
    w.done()
}

fn string(s: &str) -> Vec<u8> {
    Writer::default().string(s).done()
}

/// A Clearinghouse failure as the remote error it is.
pub fn error(e: Error) -> Outcome {
    let mut w = Writer::default();
    let code = match e {
        Error::Argument(p, which) => {
            w.word(p as u16).word(which as u16);
            ARGUMENT_ERROR
        }
        Error::Property(p, n) => {
            w.word(p as u16);
            n.write(&mut w);
            PROPERTY_ERROR
        }
        Error::Update { problem, found, which, name } => {
            w.word(problem as u16).bool(found).word(which as u16);
            name.write(&mut w);
            UPDATE_ERROR
        }
        Error::Access => {
            w.word(ACCESS_RIGHTS_INSUFFICIENT);
            CALL_ERROR
        }
        Error::Other(_) => {
            w.word(OTHER);
            CALL_ERROR
        }
    };
    Outcome::Abort { error: code, args: w.done() }
}

fn denied() -> Outcome {
    error(Error::Access)
}

/// What a caller without a name hears who changes the members of a group
/// or an access list: other updates are denied, but these ask first who is
/// calling (SDS 14 `CHADCImpl.AddMember` to `DeleteSelf`).
fn nobody() -> Outcome {
    authentication::auth_error(authentication::Problem::CredentialsInvalid)
}

/// A list sent to the call's sink as a stream: strings or names, in
/// segments.
fn stream(sink: Bulk, items: Vec<Vec<u8>>, results: Vec<u8>) -> Outcome {
    match sink {
        Bulk::Null => Outcome::Return(results),
        Bulk::Immediate => {
            let mut w = Writer::default();
            let n = items.len().div_ceil(SEGMENT).max(1);
            let mut chunks = items.chunks(SEGMENT);
            for i in 0..n {
                let chunk = chunks.next().unwrap_or(&[]);
                w.word(if i + 1 == n { LAST_SEGMENT } else { NEXT_SEGMENT }).word(chunk.len() as u16);
                for item in chunk {
                    w.bytes(item);
                }
            }
            Outcome::ReturnWithBulk { bulk: w.done(), results }
        }
        Bulk::Elsewhere => Outcome::Reject(Reject::InvalidArguments),
    }
}

/// Names sent as a stream (StreamOfThreePartName), from a client.
fn read_names(b: &[u8]) -> Result<Vec<Name>, Malformed> {
    let mut r = Reader::new(b);
    let mut v = Vec::new();
    loop {
        let kind = r.word()?;
        let n = r.word()?;
        for _ in 0..n {
            v.push(Name::read(&mut r)?);
            if v.len() > 100_000 {
                return Err(Malformed);
            }
        }
        if kind == LAST_SEGMENT {
            return Ok(v);
        }
    }
}

/// Whether the agent administers the domain a name is in.
fn admin(dir: &Directory, a: &Agent, n: &Name) -> bool {
    let n = dir.db.complete(n);
    a.name.as_ref().is_some_and(|who| dir.db.administers(who, &n.organization, &n.domain))
}

/// Whether the agent may change `name`'s property `prop` (`myself`: only
/// their own membership of it).
fn may_change(dir: &Directory, a: &Agent, name: &Name, prop: u32, myself: bool) -> bool {
    a.name.as_ref().is_some_and(|who| dir.db.may_change_property(who, name, prop, myself))
}

/// RetrieveItem with a property number from before Services 10 gives the
/// value in its old layout, built from the new properties as SDS 14 GVDS
/// `CHEntryConvertImpl.LookupOldValueProperty` builds it (layouts:
/// `OldCHEntriesImpl`).  `None`: the number is not an old one.
fn old_value(dir: &Directory, pattern: &Name, prop: u32) -> Option<chs::Result<(Name, Vec<u16>)>> {
    let db = &dir.db;
    let new = property::renumbered(prop)?;
    let words = |s: Option<String>| chs::string_item(&s.unwrap_or_default());
    Some(match prop {
        // A service, workstation or gateway: [address, description], the
        // first address of the object's address list (zeros if none).
        10 | 11 | 12 | 15 | 17 | 20 | 23 | 24 => db.retrieve_item(pattern, new).map(|(n, item)| {
            let mut v: Vec<u16> = db.retrieve_item(&n, property::ADDRESS_LIST).ok().and_then(|(_, a)| (a.first() > Some(&0)).then(|| a[1..].iter().take(6).copied().collect())).unwrap_or_default();
            v.resize(6, 0);
            v.extend(words(chs::item_string(&item)));
            (n, v)
        }),
        // A user: [lastNameIndex, a string Drongo leaves empty (SDS fills
        // it from property 20101, which Drongo keeps secret), FALSE, the
        // file service twice, the description, two empty strings, FALSE].
        14 => db.retrieve_item(pattern, new).map(|(n, item)| {
            let data = db.retrieve_item(&n, property::USER_DATA).map(|d| d.1).unwrap_or_default();
            let last = data.first().copied().unwrap_or(0);
            let file = Name::read(&mut Reader::new(&data.iter().skip(1).flat_map(|w| w.to_be_bytes()).collect::<Vec<u8>>())).unwrap_or_default();
            let mut v = vec![last];
            v.extend(words(None));
            v.push(0);
            v.extend(chs::name_item(&file));
            v.extend(chs::name_item(&file));
            v.extend(words(chs::item_string(&item)));
            v.extend(words(None));
            v.extend(words(None));
            v.push(0);
            (n, v)
        }),
        // Mailboxes: the first mail service of the new value [time,
        // mailService] as one name.
        30 => db.retrieve_item(pattern, new).map(|(n, item)| {
            let bytes: Vec<u8> = item.iter().skip(3).flat_map(|w| w.to_be_bytes()).collect();
            let first = (item.get(2) > Some(&0)).then(|| Name::read(&mut Reader::new(&bytes)).ok()).flatten().unwrap_or_default();
            (n, chs::name_item(&first))
        }),
        27 => db.retrieve_item(pattern, new).map(|(n, item)| {
            let data = db.retrieve_item(&n, property::RS232C_DATA).ok().map(|d| d.1);
            (n, old_port(dir, chs::item_string(&item), data.as_deref()))
        }),
        28 => db.retrieve_item(pattern, new).map(|(n, item)| {
            let address = db.retrieve_item(&n, property::ADDRESS_LIST).ok().filter(|a| a.1.first() > Some(&0) && a.1.len() >= 7).map(|a| a.1[1..7].to_vec());
            let [net_high, net_low, host @ .., socket] = address.as_deref().unwrap_or(&[0; 6]) else { return (n, item) };
            // [description, a string and an enumeration of its old data
            // (20104, which nothing writes), when it was made (now),
            // host, socket, the networks it is on].
            let mut v = words(chs::item_string(&item));
            v.extend(words(None));
            v.push(0);
            v.extend(now_words(dir));
            v.extend_from_slice(host);
            v.extend([*socket, 1, *net_high, *net_low]);
            (n, v)
        }),
        54 => db.retrieve_item(pattern, new).map(|(n, item)| {
            let data = db.retrieve_item(&n, property::IBM3270_HOST_DATA).map(|d| d.1).unwrap_or_default();
            let mut v = words(chs::item_string(&item));
            let port = db.retrieve_item(&n, property::IBM3270_HOST_BACK).ok().and_then(|p| chs::item_name(&p.1)).unwrap_or_default();
            v.extend(old_controllers(&data, &port).unwrap_or_else(|_| vec![0]));
            (n, v)
        }),
        // The clearinghouse service property is as it was.
        _ => db.retrieve_item(pattern, new),
    })
}

/// The time now by the caller's clock, as two words of a Courier Time.
fn now_words(dir: &Directory) -> [u16; 2] {
    let t = (dir.now() + crate::xns::filing::tree::XEROX_EPOCH) as u32;
    [(t >> 16) as u16, t as u16]
}

/// Put the time in a property's item through `f`: the mailboxes property
/// starts with when it was set (`mail::registration`); no other known has
/// one.
fn shift_item(prop: u32, item: &mut [u16], f: impl Fn(u32) -> u32) {
    if let (property::MAILBOXES, [high, low, ..]) = (prop, item) {
        let t = f(u32::from(*high) << 16 | u32::from(*low));
        (*high, *low) = ((t >> 16) as u16, t as u16);
    }
}

/// An RS232C port as property 27 had it: [description, three strings of
/// its old data (20102, which nothing writes, so empty), owning client,
/// preemption allowed, line, dialer, a CARDINAL of the old data, line
/// type, duplexity, dialing hardware, character length, echoing, flow
/// control type, line speed, parity, stop bits, port is DCE, now].
fn old_port(dir: &Directory, description: Option<String>, data: Option<&[u16]>) -> Vec<u16> {
    let mut v = chs::string_item(&description.unwrap_or_default());
    v.extend([0; 3]);
    match data {
        Some(&[_, owner, preempt, line, dialer, duplex, hardware, length, echo, flow, _, _, speed, parity, stop, dce, ..]) => {
            let line_type = match owner {
                2 | 6 => 0,
                5 => 3,
                _ => 4,
            };
            v.extend([owner, preempt, line, dialer, 0, line_type, duplex, hardware, length, echo, flow, speed, parity, stop, dce]);
        }
        _ => v.extend([0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
    }
    v.extend(now_words(dir));
    v
}

/// ibm3270HostData's controllers as property 54 had them, each [address,
/// ports, link type, the name of the host's port, language, eight
/// terminal types (2 where there is no port)].
fn old_controllers(data: &[u16], port: &Name) -> Result<Vec<u16>, Malformed> {
    const PORTS: usize = 8;
    const NO_TERMINAL: u16 = 2;
    let bytes: Vec<u8> = data.iter().flat_map(|w| w.to_be_bytes()).collect();
    let mut r = Reader::new(&bytes);
    let n = if data.is_empty() { 0 } else { r.word()? };
    let mut v = vec![n];
    for _ in 0..n {
        v.extend([r.word()?, r.word()?, r.word()?]);
        v.extend(chs::name_item(port));
        v.push(r.word()?);
        let mut types = [NO_TERMINAL; PORTS];
        for i in 0..usize::from(r.word()?) {
            let kind = r.word()?;
            Name::read(&mut r)?;
            if let Some(t) = types.get_mut(i) {
                *t = kind;
            }
        }
        v.extend(types);
    }
    Ok(v)
}

fn result_name(r: chs::Result<Name>) -> Outcome {
    match r {
        Ok(n) => Outcome::Return(name_bytes(&n)),
        Err(e) => error(e),
    }
}

/// A property number as ListProperties' results carry it: version 2 sends
/// each low word first, which is how its clients read them (Services 11.2
/// `CHMUXer.7`, SDS 14 `DescribeOldResult`).  Everywhere else, and in
/// version 3, a property is a LONG CARDINAL like any other.
pub fn listed_property(version: u16, p: u32) -> u32 {
    if version == VERSIONS.0 {
        p.rotate_left(16)
    } else {
        p
    }
}

/// WrongServer for a name (or the first of two) in a domain that other
/// servers keep and this one does not (SDS 14 GVDS `CHReaderImpl`,
/// `CheckDomain`): the caller finds them among the members of the object
/// it names.
fn wrong_server(dir: &Directory, name: &Name) -> Option<Outcome> {
    let n = dir.db.complete(name);
    let elsewhere = dir.db.domain_exists(&n.organization, &n.domain) && !dir.db.answers_for(&n.organization, &n.domain, &dir.server);
    elsewhere.then(|| Outcome::Abort { error: WRONG_SERVER, args: name_bytes(&chs::system::glue_of(&n.organization, &n.domain)) })
}

/// The procedures, by number; Err for a malformed argument.
fn serve(dir: &Arc<Directory>, as_server: AsServer, version: u16, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
    // The agent comes last; read the arguments before it.
    let agent = |r: &mut Reader| -> Result<Result<Agent, Outcome>, Malformed> {
        let c = Credentials::read(r)?;
        Ok(authentication::check(dir, &c).map_err(|p| Outcome::Abort { error: AUTHENTICATION_ERROR, args: Writer::default().word(p as u16).done() }))
    };
    macro_rules! agent {
        ($r:expr) => {
            match agent($r)? {
                Ok(a) => a,
                Err(refused) => return Ok(refused),
            }
        };
    }
    // An update makes its argument checks, then checks access rights:
    // Services 11.2 (CHADC) looks the names and property up first, so a
    // caller without rights still hears noSuchObject or noChange.
    macro_rules! gate {
        ($pre:expr, $allowed:expr) => {
            if let Err(e) = $pre {
                return Ok(error(e));
            }
            if !$allowed {
                return Ok(denied());
            }
        };
    }
    let db = &dir.db;
    if matches!(procedure, 2..=4 | 7..=23) {
        if let Some(elsewhere) = wrong_server(dir, &Name::read(&mut Reader::new(r.rest()))?) {
            return Ok(elsewhere);
        }
    }
    if let Some(answer) = replicas::keys(dir, procedure, &mut Reader::new(r.rest()))? {
        return Ok(answer);
    }
    Ok(match procedure {
        0 => Outcome::Return(dir.addresses()),
        // ListDomainsServed [domains: Sink, agent].
        1 => {
            let sink = r.bulk()?;
            agent!(r);
            match db.domains_served(&dir.server) {
                Ok(v) => stream(sink, v.iter().map(|(o, d)| Writer::default().string(o).string(d).done()).collect(), Vec::new()),
                Err(e) => error(e),
            }
        }
        // CreateObject, DeleteObject [name, agent].
        2 | 3 => {
            let name = Name::read(r)?;
            let a = agent!(r);
            // An alias's object is deleted by who administers the domain it
            // is in, not the alias's.
            let there = if procedure == 2 { db.creatable(&name).map(|()| name.clone()) } else { db.target(&name) };
            gate!(there.as_ref().map(drop).map_err(Clone::clone), there.is_ok_and(|n| admin(dir, &a, &n)));
            let res = if procedure == 2 { db.create_object(&name) } else { db.delete_object(&name) };
            match res {
                Ok(_) => Outcome::Return(Vec::new()),
                Err(e) => error(e),
            }
        }
        // LookupObject [name, agent] -> distinguishedObject.
        4 => {
            let pattern = Name::read(r)?;
            agent!(r);
            result_name(db.lookup(&pattern))
        }
        // ListOrganizations [pattern, list, agent].
        5 => {
            let pattern = r.string()?;
            let sink = r.bulk()?;
            agent!(r);
            match db.organizations(&pattern) {
                Ok(v) => stream(sink, v.iter().filter(|o| !is_glue(o)).map(|o| string(o)).collect(), Vec::new()),
                Err(e) => error(e),
            }
        }
        // ListDomain(s) [pattern: TwoPartName, list, agent].
        6 => {
            let (org, domain) = (r.string()?, r.string()?);
            let sink = r.bulk()?;
            agent!(r);
            match db.domains(&org, &domain) {
                Ok(v) => stream(sink, v.iter().map(|(_, d)| string(d)).collect(), Vec::new()),
                Err(e) => error(e),
            }
        }
        // ListObjects [pattern, property, list, agent]; a property may be
        // given by its number before Services 10.
        7 => {
            let pattern = Name::read(r)?;
            let prop = r.long()?;
            let prop = property::renumbered(prop).unwrap_or(prop);
            let sink = r.bulk()?;
            agent!(r);
            let found = match prop {
                property::SALIENT_SERVER if as_server == AsServer::Salient => db.list_objects(&pattern, property::SERVER).map(|mut v| {
                    v.retain(|o| here(dir, &Name { object: o.clone(), ..pattern.clone() }));
                    v
                }),
                _ => db.list_objects(&pattern, prop),
            };
            match found {
                Ok(v) => stream(sink, v.iter().map(|o| string(o)).collect(), Vec::new()),
                Err(e) => error(e),
            }
        }
        // ListAliases [pattern, list, agent].
        8 => {
            let pattern = Name::read(r)?;
            let sink = r.bulk()?;
            agent!(r);
            match db.list_aliases(&pattern) {
                Ok(v) => stream(sink, v.iter().map(|o| string(o)).collect(), Vec::new()),
                Err(e) => error(e),
            }
        }
        // ListAliasesOf [pattern, list, agent] -> distinguishedObject.
        9 => {
            let pattern = Name::read(r)?;
            let sink = r.bulk()?;
            agent!(r);
            match db.aliases_of(&pattern) {
                Ok((n, v)) => stream(sink, v.iter().map(name_bytes).collect(), name_bytes(&n)),
                Err(e) => error(e),
            }
        }
        // CreateAlias [alias, sameAs, agent] -> distinguishedObject.
        10 => {
            let alias = Name::read(r)?;
            let same_as = Name::read(r)?;
            let a = agent!(r);
            gate!(db.alias_creatable(&alias, &same_as), admin(dir, &a, &alias));
            result_name(db.create_alias(&alias, &same_as))
        }
        // DeleteAlias [alias, agent] -> distinguishedObject.
        11 => {
            let alias = Name::read(r)?;
            let a = agent!(r);
            // Unlike the other updates, access rights come before whether
            // the alias is there (SDS 14 `CHADCImpl.DeleteAlias`).
            gate!(db.alias_deletable(&alias), admin(dir, &a, &alias));
            result_name(db.delete_alias(&alias))
        }
        // AddGroupProperty [name, newProperty, membership: Source, agent].
        12 => {
            let name = Name::read(r)?;
            let prop = r.long()?;
            let source = r.bulk()?;
            let a = agent!(r);
            gate!(db.property_creatable(&name, prop), may_change(dir, &a, &name, prop, false));
            match source {
                Bulk::Null => result_name(db.add_group(&name, prop, &[])),
                Bulk::Immediate => {
                    let dir = dir.clone();
                    Finish::outcome(move |data| match data.ok().and_then(|b| read_names(&b).ok()) {
                        Some(members) => result_name(dir.db.add_group(&name, prop, &members)),
                        None => Outcome::Reject(Reject::InvalidArguments),
                    })
                }
                Bulk::Elsewhere => Outcome::Reject(Reject::InvalidArguments),
            }
        }
        // AddItemProperty [name, newProperty, value, agent].
        13 => {
            let name = Name::read(r)?;
            let prop = r.long()?;
            let mut item = r.words()?;
            shift_item(prop, &mut item, |t| dir.shift.back(t));
            let a = agent!(r);
            gate!(db.property_creatable(&name, prop), may_change(dir, &a, &name, prop, false));
            result_name(db.add_item(&name, prop, &item))
        }
        // DeleteProperty [name, property, agent].
        14 => {
            let name = Name::read(r)?;
            let prop = r.long()?;
            let a = agent!(r);
            gate!(chs::check_changeable(prop).and_then(|()| db.property_target(&name, prop)), may_change(dir, &a, &name, prop, false));
            result_name(db.delete_property(&name, prop))
        }
        // ListProperties [pattern, agent] -> distinguishedObject, properties.
        15 => {
            let pattern = Name::read(r)?;
            agent!(r);
            match db.properties(&pattern) {
                Ok((n, props)) => {
                    let mut w = Writer::default();
                    n.write(&mut w);
                    let mut shown: Vec<u32> = props.into_iter().filter(|p| *p != property::AUTH_KEYS).collect();
                    if as_server == AsServer::Salient && here(dir, &n) && !shown.contains(&property::SALIENT_SERVER) {
                        shown.push(property::SALIENT_SERVER);
                    }
                    w.word(shown.len() as u16);
                    for p in shown {
                        w.long(listed_property(version, p));
                    }
                    Outcome::Return(w.done())
                }
                Err(e) => error(e),
            }
        }
        // RetrieveItem [pattern, property, agent] -> distinguishedObject, value.
        16 => {
            let pattern = Name::read(r)?;
            let prop = r.long()?;
            agent!(r);
            let found = match prop {
                property::SALIENT_SERVER if as_server == AsServer::Salient && here(dir, &pattern) => db.lookup(&pattern).map(|n| (n, chs::string_item(SALIENT))),
                _ => old_value(dir, &pattern, prop).unwrap_or_else(|| db.retrieve_item(&pattern, prop)),
            };
            match found {
                Ok((n, mut item)) => {
                    shift_item(prop, &mut item, |t| dir.shift.out(t));
                    let mut w = Writer::default();
                    n.write(&mut w);
                    w.words(&item);
                    Outcome::Return(w.done())
                }
                Err(e) => error(e),
            }
        }
        // ChangeItem [name, property, newValue, agent].
        17 => {
            let name = Name::read(r)?;
            let prop = r.long()?;
            let mut item = r.words()?;
            shift_item(prop, &mut item, |t| dir.shift.back(t));
            let a = agent!(r);
            gate!(chs::check_changeable(prop).and_then(|()| db.property_target(&name, prop)), may_change(dir, &a, &name, prop, false));
            result_name(db.change_item(&name, prop, &item))
        }
        // RetrieveMembers [pattern, property, membership, agent] -> distinguishedObject.
        18 => {
            let pattern = Name::read(r)?;
            let prop = r.long()?;
            let sink = r.bulk()?;
            agent!(r);
            match db.retrieve_members(&pattern, prop) {
                Ok((n, members)) => stream(sink, members.iter().map(name_bytes).collect(), name_bytes(&n)),
                Err(e) => error(e),
            }
        }
        // AddMember, DeleteMember [name, property, member, agent].
        19 | 21 => {
            let name = Name::read(r)?;
            let prop = r.long()?;
            let member = Name::read(r)?;
            let a = agent!(r);
            let Some(me) = &a.name else { return Ok(nobody()) };
            let myself = me.same(&db.complete(&member));
            let pre = chs::check_member(&member).and_then(|()| db.property_target(&name, prop));
            gate!(pre, may_change(dir, &a, &name, prop, myself));
            result_name(if procedure == 19 { db.add_member(&name, prop, &member) } else { db.delete_member(&name, prop, &member) })
        }
        // AddSelf, DeleteSelf [name, property, agent].
        20 | 22 => {
            let name = Name::read(r)?;
            let prop = r.long()?;
            let a = agent!(r);
            let Some(me) = a.name.clone() else { return Ok(nobody()) };
            gate!(db.property_target(&name, prop), may_change(dir, &a, &name, prop, true));
            result_name(if procedure == 20 { db.add_member(&name, prop, &me) } else { db.delete_member(&name, prop, &me) })
        }
        // IsMember [memberOf, property, secondaryProperty, name, agent] -> isMember, distinguishedObject.
        23 => {
            let pattern = Name::read(r)?;
            let prop = r.long()?;
            let secondary = r.long()?;
            let name = Name::read(r)?;
            agent!(r);
            match db.is_member(&pattern, prop, secondary, &name) {
                Ok((is, n)) => {
                    let mut w = Writer::default();
                    w.bool(is);
                    n.write(&mut w);
                    Outcome::Return(w.done())
                }
                Err(e) => error(e),
            }
        }
        _ => Outcome::Reject(Reject::NoSuchProcedure),
    })
}

/// What this server says it is to the machine that asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsServer {
    /// A Services 11 server.
    Services,
    /// An SDS server: its objects have the property salientServer too
    /// (`Workaround::AdvertiseAsSalient`).
    Salient,
}

/// salientServer's item (SDS 14 SE Core `SelfRegImpl`, AddSalientServer).
const SALIENT: &str = "SalientServer";

/// Whether `name` is this server, or a service of its.
fn here(dir: &Directory, name: &Name) -> bool {
    dir.db.retrieve_item(name, property::ADDRESS_LIST).is_ok_and(|(_, a)| a.get(1..7).is_some_and(|a| crate::xns::address_item(dir.address)[1..6] == a[..5]))
}

pub fn call(dir: &Arc<Directory>, as_server: AsServer, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if !(VERSIONS.0..=VERSIONS.1).contains(&version) {
        return Outcome::Reject(Reject::NoSuchVersion { low: VERSIONS.0, high: VERSIONS.1 });
    }
    dir.counters.clearinghouse_calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    serve(dir, as_server, version, procedure, &mut Reader::new(args)).unwrap_or(Outcome::Reject(Reject::InvalidArguments))
}

/// GetDomainSize: the bytes a domain's objects take, as an item of one
/// long.  Services' Executive shows it in pages.
const GET_DOMAIN_SIZE: u16 = 42;

fn domain_size(dir: &Directory, r: &mut Reader) -> Result<Outcome, Malformed> {
    let n = dir.db.complete(&Name::read(r)?);
    if let Err(p) = authentication::check(dir, &Credentials::read(r)?) {
        return Ok(authentication::auth_error(p));
    }
    if !dir.db.domain_exists(&n.organization, &n.domain) {
        return Ok(error(Error::Argument(chs::ArgumentProblem::NoSuchDomain, chs::Which::First)));
    }
    Ok(match dir.db.domain_size(&n.organization, &n.domain) {
        Ok(bytes) => {
            let mut w = Writer::default();
            w.word(2).long(bytes);
            Outcome::Return(w.done())
        }
        Err(e) => error(e),
    })
}

/// The access-list procedures (CHACLOps1, 30 to 41).
fn serve_acl(dir: &Directory, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
    let db = &dir.db;
    let named = match procedure {
        30..=33 | GET_DOMAIN_SIZE => Some(Name::read(&mut Reader::new(r.rest()))?),
        34..=37 => {
            let mut r = Reader::new(r.rest());
            let organization = r.string()?;
            Some(Name::new("", &r.string()?, &organization))
        }
        _ => None,
    };
    if let Some(elsewhere) = named.and_then(|n| wrong_server(dir, &n)) {
        return Ok(elsewhere);
    }
    if procedure == GET_DOMAIN_SIZE {
        return domain_size(dir, r);
    }
    // Each names its scope first: an object's property, a domain or an organization.
    let (scope, admin_of): (Scope, Name) = match procedure {
        30..=33 => {
            let name = Name::read(r)?;
            let prop = r.long()?;
            if let Err(e) = chs::check_update_property(prop) {
                return Ok(error(e));
            }
            let Some(d) = db.distinguished(&db.complete(&name)) else { return Ok(error(Error::Argument(chs::ArgumentProblem::NoSuchObject, chs::Which::First))) };
            (Scope::Property(d.clone(), prop), d)
        }
        34..=37 => {
            let (org, domain) = (r.string()?, r.string()?);
            let n = db.complete(&Name::new("", &domain, &org));
            if !db.domain_exists(&n.organization, &n.domain) {
                return Ok(error(Error::Argument(chs::ArgumentProblem::NoSuchDomain, chs::Which::First)));
            }
            (Scope::Domain(n.organization.clone(), n.domain.clone()), n)
        }
        38..=41 => {
            let org = r.string()?;
            let n = db.complete(&Name::new("", "", &org));
            if !db.organization_exists(&n.organization) {
                return Ok(error(Error::Argument(chs::ArgumentProblem::NoSuchOrganization, chs::Which::First)));
            }
            (Scope::Organization(n.organization.clone()), n)
        }
        _ => return Ok(Outcome::Reject(Reject::NoSuchProcedure)),
    };
    let Some(list) = AccessList::from_word(r.word()?) else { return Ok(Outcome::Abort { error: LIST_NOT_FOUND, args: Vec::new() }) };
    let kind = (procedure - 30) % 4;
    let sink = if kind == 0 { Some(r.bulk()?) } else { None };
    let secondary = if kind == 3 { Some(r.long()?) } else { None };
    let member = if kind == 0 { None } else { Some(Name::read(r)?) };
    let a = match authentication::check(dir, &Credentials::read(r)?) {
        Ok(a) => a,
        Err(p) => return Ok(authentication::auth_error(p)),
    };
    let property_result = |w: &mut Writer| {
        if procedure < 34 {
            admin_of.write(w);
        }
    };
    Ok(match (kind, member) {
        (0, _) => match db.acl_or_default(&scope, list) {
            Ok(v) => {
                let mut w = Writer::default();
                if procedure < 38 {
                    admin_of.write(&mut w);
                }
                stream(sink.unwrap_or(Bulk::Null), v.iter().map(name_bytes).collect(), w.done())
            }
            Err(e) => error(e),
        },
        (3, Some(m)) => {
            let is = match db.is_in_acl(&scope, list, secondary.unwrap_or(u32::MAX), &m) {
                Ok(is) => is,
                Err(e) => return Ok(error(e)),
            };
            let mut w = Writer::default();
            w.bool(is);
            property_result(&mut w);
            Outcome::Return(w.done())
        }
        (k, Some(m)) => {
            if a.name.is_none() {
                return Ok(nobody());
            }
            if let Err(e) = chs::check_member(&m) {
                return Ok(error(e));
            }
            let allowed = match &scope {
                Scope::Organization(o) => a.name.as_ref().is_some_and(|w| db.administers_organization(w, o)),
                Scope::Domain(..) => admin(dir, &a, &admin_of),
                Scope::Property(n, p) => may_change(dir, &a, n, *p, false),
            };
            if !allowed {
                return Ok(denied());
            }
            if let Scope::Property(n, p) = &scope {
                if let Err(e) = db.check_property_list(n, *p, list) {
                    return Ok(error(e));
                }
            }
            match db.set_acl(&scope, list, &m, k == 1) {
                Ok(false) => error(Error::Update { problem: chs::UpdateProblem::NoChange, found: k == 1, which: chs::Which::Second, name: admin_of }),
                Ok(true) => {
                    let mut w = Writer::default();
                    property_result(&mut w);
                    Outcome::Return(w.done())
                }
                Err(e) => error(e),
            }
        }
        (_, None) => Outcome::Reject(Reject::InvalidArguments),
    })
}

pub fn call_acl(dir: &Directory, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if version != ACL_VERSION {
        return Outcome::Reject(Reject::NoSuchVersion { low: ACL_VERSION, high: ACL_VERSION });
    }
    serve_acl(dir, procedure, &mut Reader::new(args)).unwrap_or(Outcome::Reject(Reject::InvalidArguments))
}

#[cfg(test)]
pub(crate) mod tests;
