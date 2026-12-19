//! The Clearinghouse, program 2 versions 2 and 3 (Clearinghouse2.cr,
//! CHOps3.cr; entries per XSIS 168404): a read-only directory of one
//! domain holding this server, which offers the services, and the users
//! configured under Authentication.
//!
//! Names are three-part, organization, domain and object, matched without
//! regard to case; a pattern's `*` matches any run of characters. Updates
//! are refused (CallError accessRightsInsufficient): the directory is the
//! configuration's.

use super::authentication::{self, Credentials};
use super::courier::{Malformed, Outcome, Reader, Reject, Writer};
use super::idp::Addr;

pub const PROGRAM: u32 = 2;
pub const VERSIONS: (u16, u16) = (2, 3);

/// Properties (CHEntries0.cr).
pub const ADDRESS_LIST: u32 = 4;
pub const AUTHENTICATION_LEVEL: u32 = 8;
pub const FILE_SERVICE: u32 = 10000;
pub const PRINT_SERVICE: u32 = 10001;
pub const USER: u32 = 10003;
pub const MAIL_SERVICE: u32 = 10004;
pub const AUTHENTICATION_SERVICE: u32 = 10016;
pub const CLEARINGHOUSE_SERVICE: u32 = 10021;
pub const USER_DATA: u32 = 20000;
const ALL: u32 = 0;

/// Remote errors and their problems.
const CALL_ERROR: u16 = 1;
const ARGUMENT_ERROR: u16 = 2;
const PROPERTY_ERROR: u16 = 3;
const AUTHENTICATION_ERROR: u16 = 6;
const ACCESS_RIGHTS_INSUFFICIENT: u16 = 1;
const ILLEGAL_PROPERTY: u16 = 10;
const NO_SUCH_ORGANIZATION: u16 = 14;
const NO_SUCH_DOMAIN: u16 = 15;
const NO_SUCH_OBJECT: u16 = 16;
const MISSING: u16 = 20;
const WRONG_TYPE: u16 = 21;
const FIRST: u16 = 1;
/// BulkData sink descriptors and stream segments.
const SINK_NULL: u16 = 0;
const SINK_IMMEDIATE: u16 = 1;
const LAST_SEGMENT: u16 = 1;
/// Bytes of a name part (CHName: organization and domain 20, object 40).
const MAX_PART: usize = 40;

/// A three-part name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Name {
    pub organization: String,
    pub domain: String,
    pub object: String,
}

impl Name {
    pub fn new(object: &str, domain: &str, organization: &str) -> Name {
        Name { organization: organization.into(), domain: domain.into(), object: object.into() }
    }

    pub fn read(r: &mut Reader) -> Result<Name, Malformed> {
        let mut part = || r.string().and_then(|s| if s.len() <= MAX_PART { Ok(s) } else { Err(Malformed) });
        Ok(Name { organization: part()?, domain: part()?, object: part()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.string(&self.organization).string(&self.domain).string(&self.object);
    }
}

/// `*` matches any run of characters; otherwise without regard to case.
pub fn matches(pattern: &str, s: &str) -> bool {
    let (p, s): (Vec<char>, Vec<char>) = (pattern.to_lowercase().chars().collect(), s.to_lowercase().chars().collect());
    fn go(p: &[char], s: &[char]) -> bool {
        match p.split_first() {
            None => s.is_empty(),
            Some(('*', rest)) => (0..=s.len()).any(|k| go(rest, &s[k..])),
            Some((c, rest)) => s.first() == Some(c) && go(rest, &s[1..]),
        }
    }
    go(&p, &s)
}

/// A property's value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// An item: words in Courier's representation.
    Item(Vec<u16>),
    Group(Vec<Name>),
}

/// An object of the directory.
#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    pub name: String,
    pub properties: Vec<(u32, Value)>,
    /// A user's password, for authentication.
    pub password: Option<String>,
}

/// The services this server offers, each a property of its object.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offered {
    pub filing: bool,
    pub printing: bool,
    pub mail: bool,
}

/// The directory: one organization and domain.
pub struct Directory {
    pub organization: String,
    pub domain: String,
    pub server: Name,
    pub address: Addr,
    pub objects: Vec<Object>,
}

fn words(b: Vec<u8>) -> Vec<u16> {
    b.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect()
}

fn description(s: &str) -> Value {
    Value::Item(words(Writer::default().string(s).done()))
}

impl Directory {
    /// The server `server` at `address`, and `users` (name, password).
    pub fn new(organization: &str, domain: &str, server: &str, address: Addr, offered: Offered, users: &[(String, String)]) -> Directory {
        let levels = Value::Item(vec![1, 0]);
        let addresses = Value::Item(words(Writer::default().word(1).bytes(&address.bytes()).done()));
        let mut props = vec![
            (CLEARINGHOUSE_SERVICE, description("Dunnock clearinghouse")),
            (AUTHENTICATION_SERVICE, description("Dunnock authentication")),
            (ADDRESS_LIST, addresses),
            (AUTHENTICATION_LEVEL, levels.clone()),
        ];
        if offered.filing {
            props.push((FILE_SERVICE, description("Dunnock file service")));
        }
        if offered.printing {
            props.push((PRINT_SERVICE, description("Dunnock print service")));
        }
        if offered.mail {
            props.push((MAIL_SERVICE, description("Dunnock mail service")));
        }
        let server_name = Name::new(server, domain, organization);
        let mut objects = vec![Object { name: server.into(), properties: props, password: None }];
        for (user, password) in users {
            if user.trim().is_empty() || objects.iter().any(|o| o.name.eq_ignore_ascii_case(user)) {
                continue;
            }
            let last = user.rfind(' ').map_or(0, |i| i + 1) as u16;
            let mut data = Writer::default();
            data.word(last);
            if offered.filing { server_name.write(&mut data) } else { Name::default().write(&mut data) }
            objects.push(Object {
                name: user.clone(),
                properties: vec![(USER, description(user)), (USER_DATA, Value::Item(words(data.done()))), (AUTHENTICATION_LEVEL, levels.clone())],
                password: Some(password.clone()),
            });
        }
        Directory { organization: organization.into(), domain: domain.into(), server: server_name, address, objects }
    }

    /// The user object's name for a configured account: a Grapevine
    /// name's registry is dropped ("Smith.pa" is Smith), a three-part
    /// name keeps its object.
    pub fn user_object(account: &str) -> String {
        let a = account.split(':').next().unwrap_or("");
        if account.contains(':') { a.to_string() } else { a.rsplit_once('.').map_or(a, |(n, _)| n).to_string() }
    }

    pub fn password(&self, name: &Name) -> Option<&str> {
        if self.check_domain(name).is_err() {
            return None;
        }
        self.objects.iter().find(|o| o.name.eq_ignore_ascii_case(&name.object))?.password.as_deref()
    }

    /// RetrieveAddresses' results: this server's address list.
    pub fn addresses(&self) -> Vec<u8> {
        Writer::default().word(1).bytes(&self.address.bytes()).done()
    }

    fn named(&self, object: &str) -> Name {
        Name::new(object, &self.domain, &self.organization)
    }

    /// The organization and domain of a name: empty means this one.
    fn check_domain(&self, name: &Name) -> Result<(), u16> {
        let ok = |pattern: &str, ours: &str| pattern.is_empty() || matches(pattern, ours);
        if !ok(&name.organization, &self.organization) {
            Err(NO_SUCH_ORGANIZATION)
        } else if !ok(&name.domain, &self.domain) {
            Err(NO_SUCH_DOMAIN)
        } else {
            Ok(())
        }
    }

    /// The first object a pattern names.
    fn find(&self, pattern: &Name) -> Result<&Object, Outcome> {
        self.check_domain(pattern).map_err(argument_error)?;
        self.objects.iter().find(|o| matches(&pattern.object, &o.name)).ok_or_else(|| argument_error(NO_SUCH_OBJECT))
    }

    fn property<'a>(&self, o: &'a Object, property: u32) -> Result<&'a Value, Outcome> {
        let found = o.properties.iter().find(|(p, _)| *p == property).map(|(_, v)| v);
        found.ok_or_else(|| property_error(MISSING, &self.named(&o.name)))
    }
}

fn argument_error(problem: u16) -> Outcome {
    Outcome::Abort { error: ARGUMENT_ERROR, args: Writer::default().word(problem).word(FIRST).done() }
}

fn property_error(problem: u16, name: &Name) -> Outcome {
    let mut w = Writer::default();
    w.word(problem);
    name.write(&mut w);
    Outcome::Abort { error: PROPERTY_ERROR, args: w.done() }
}

/// A list sent to the call's sink as one last segment: strings or names.
fn stream(sink: u16, items: Vec<Vec<u8>>, results: Vec<u8>) -> Outcome {
    match sink {
        SINK_NULL => Outcome::Return(results),
        SINK_IMMEDIATE => {
            let mut w = Writer::default();
            w.word(LAST_SEGMENT).word(items.len() as u16);
            for i in items {
                w.bytes(&i);
            }
            Outcome::ReturnWithBulk { bulk: w.done(), results }
        }
        _ => Outcome::Reject(Reject::InvalidArguments),
    }
}

fn string(s: &str) -> Vec<u8> {
    Writer::default().string(s).done()
}

fn name_bytes(n: &Name) -> Vec<u8> {
    let mut w = Writer::default();
    n.write(&mut w);
    w.done()
}

/// The procedures, by number; Err for a malformed argument.
fn serve(dir: &Directory, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
    // The agent comes last; read the arguments before it.
    let agent = |r: &mut Reader| -> Result<Option<Outcome>, Malformed> {
        let c = Credentials::read(r)?;
        Ok(authentication::check(dir, &c).err().map(|p| Outcome::Abort { error: AUTHENTICATION_ERROR, args: Writer::default().word(p as u16).done() }))
    };
    macro_rules! authorised {
        ($r:expr) => {
            if let Some(refused) = agent($r)? {
                return Ok(refused);
            }
        };
    }
    Ok(match procedure {
        0 => Outcome::Return(dir.addresses()),
        // ListDomainsServed [domains: Sink, agent].
        1 => {
            let sink = r.word()?;
            authorised!(r);
            let mut two = Writer::default();
            two.string(&dir.organization).string(&dir.domain);
            stream(sink, vec![two.done()], Vec::new())
        }
        // LookupObject [name, agent] -> distinguishedObject.
        4 => {
            let pattern = Name::read(r)?;
            authorised!(r);
            match dir.find(&pattern) {
                Ok(o) => Outcome::Return(name_bytes(&dir.named(&o.name))),
                Err(e) => e,
            }
        }
        // ListOrganizations [pattern, list, agent].
        5 => {
            let pattern = r.string()?;
            let sink = r.word()?;
            authorised!(r);
            let hit = matches(&pattern, &dir.organization).then(|| string(&dir.organization));
            stream(sink, hit.into_iter().collect(), Vec::new())
        }
        // ListDomain(s) [pattern: TwoPartName, list, agent].
        6 => {
            let (org, domain) = (r.string()?, r.string()?);
            let sink = r.word()?;
            authorised!(r);
            if !org.is_empty() && !matches(&org, &dir.organization) {
                return Ok(argument_error(NO_SUCH_ORGANIZATION));
            }
            let hit = matches(&domain, &dir.domain).then(|| string(&dir.domain));
            stream(sink, hit.into_iter().collect(), Vec::new())
        }
        // ListObjects [pattern, property, list, agent].
        7 => {
            let pattern = Name::read(r)?;
            let property = r.long()?;
            let sink = r.word()?;
            authorised!(r);
            if let Err(p) = dir.check_domain(&pattern) {
                return Ok(argument_error(p));
            }
            let hits = dir
                .objects
                .iter()
                .filter(|o| matches(&pattern.object, &o.name) && (property == ALL || o.properties.iter().any(|(p, _)| *p == property)))
                .map(|o| string(&o.name))
                .collect();
            stream(sink, hits, Vec::new())
        }
        // ListAliases [pattern, list, agent]: there are none.
        8 => {
            let pattern = Name::read(r)?;
            let sink = r.word()?;
            authorised!(r);
            if let Err(p) = dir.check_domain(&pattern) {
                return Ok(argument_error(p));
            }
            stream(sink, Vec::new(), Vec::new())
        }
        // ListAliasesOf [pattern, list, agent] -> distinguishedObject.
        9 => {
            let pattern = Name::read(r)?;
            let sink = r.word()?;
            authorised!(r);
            match dir.find(&pattern) {
                Ok(o) => stream(sink, Vec::new(), name_bytes(&dir.named(&o.name))),
                Err(e) => e,
            }
        }
        // ListProperties [pattern, agent] -> distinguishedObject, properties.
        15 => {
            let pattern = Name::read(r)?;
            authorised!(r);
            match dir.find(&pattern) {
                Ok(o) => {
                    let mut w = Writer::default();
                    dir.named(&o.name).write(&mut w);
                    w.word(o.properties.len() as u16);
                    for (p, _) in &o.properties {
                        w.long(*p);
                    }
                    Outcome::Return(w.done())
                }
                Err(e) => e,
            }
        }
        // RetrieveItem [pattern, property, agent] -> distinguishedObject, value.
        16 => {
            let pattern = Name::read(r)?;
            let property = r.long()?;
            authorised!(r);
            if property == ALL {
                return Ok(argument_error(ILLEGAL_PROPERTY));
            }
            let found = dir.find(&pattern).and_then(|o| Ok((o, dir.property(o, property)?)));
            match found {
                Ok((o, Value::Item(item))) => {
                    let mut w = Writer::default();
                    dir.named(&o.name).write(&mut w);
                    w.words(item);
                    Outcome::Return(w.done())
                }
                Ok((o, Value::Group(_))) => property_error(WRONG_TYPE, &dir.named(&o.name)),
                Err(e) => e,
            }
        }
        // RetrieveMembers [pattern, property, membership, agent] -> distinguishedObject.
        18 => {
            let pattern = Name::read(r)?;
            let property = r.long()?;
            let sink = r.word()?;
            authorised!(r);
            let found = dir.find(&pattern).and_then(|o| Ok((o, dir.property(o, property)?)));
            match found {
                Ok((o, Value::Group(members))) => stream(sink, members.iter().map(name_bytes).collect(), name_bytes(&dir.named(&o.name))),
                Ok((o, Value::Item(_))) => property_error(WRONG_TYPE, &dir.named(&o.name)),
                Err(e) => e,
            }
        }
        // IsMember [memberOf, property, secondaryProperty, name, agent] -> isMember, distinguishedObject.
        23 => {
            let pattern = Name::read(r)?;
            let property = r.long()?;
            let _secondary = r.long()?;
            let name = Name::read(r)?;
            authorised!(r);
            let found = dir.find(&pattern).and_then(|o| Ok((o, dir.property(o, property)?)));
            match found {
                Ok((o, Value::Group(members))) => {
                    let is = members.iter().any(|m| m.object.eq_ignore_ascii_case(&name.object));
                    let mut w = Writer::default();
                    w.bool(is);
                    dir.named(&o.name).write(&mut w);
                    Outcome::Return(w.done())
                }
                Ok((o, Value::Item(_))) => property_error(WRONG_TYPE, &dir.named(&o.name)),
                Err(e) => e,
            }
        }
        2 | 3 | 10..=14 | 17 | 19..=22 => Outcome::Abort { error: CALL_ERROR, args: Writer::default().word(ACCESS_RIGHTS_INSUFFICIENT).done() },
        _ => Outcome::Reject(Reject::NoSuchProcedure),
    })
}

pub fn call(dir: &Directory, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if !(VERSIONS.0..=VERSIONS.1).contains(&version) {
        return Outcome::Reject(Reject::NoSuchVersion { low: VERSIONS.0, high: VERSIONS.1 });
    }
    serve(dir, procedure, &mut Reader::new(args)).unwrap_or(Outcome::Reject(Reject::InvalidArguments))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::SERVER_MAC;

    pub(crate) fn directory() -> Directory {
        let address = Addr { net: [0, 0, 0, 1], host: SERVER_MAC, socket: 5 };
        Directory::new("Xerox", "Dunnock", "Dunnock", address, Offered::default(), &[("John Smith".into(), "secret".into())])
    }

    pub(crate) fn agent(w: &mut Writer, user: &str, password: &str) {
        let mut n = Writer::default();
        Name::new(user, "Dunnock", "Xerox").write(&mut n);
        let name = words(n.done());
        w.word(0).words(&name).words(&[authentication::hash(password)]);
    }

    #[test]
    fn patterns_match_with_stars_and_without_case() {
        assert!(matches("j*", "John Smith"));
        assert!(matches("*SMITH", "John Smith"));
        assert!(matches("*", ""));
        assert!(!matches("john", "John Smith"));
    }

    #[test]
    fn a_user_is_looked_up_and_its_items_retrieved() {
        let dir = directory();
        let mut w = Writer::default();
        Name::new("john*", "", "").write(&mut w);
        agent(&mut w, "John Smith", "secret");
        let Outcome::Return(r) = call(&dir, 2, 4, &w.done()) else { panic!("LookupObject returns") };
        assert_eq!(Name::read(&mut Reader::new(&r)).unwrap(), Name::new("John Smith", "Dunnock", "Xerox"));

        let mut w = Writer::default();
        Name::new("John Smith", "Dunnock", "Xerox").write(&mut w);
        w.long(USER_DATA);
        agent(&mut w, "", "");
        let Outcome::Return(r) = call(&dir, 3, 16, &w.done()) else { panic!("RetrieveItem returns") };
        let mut r = Reader::new(&r);
        Name::read(&mut r).unwrap();
        assert_eq!(r.words().unwrap()[0], 5, "the last name starts at byte 5");
    }

    #[test]
    fn a_wrong_password_or_domain_is_refused() {
        let dir = directory();
        let mut w = Writer::default();
        Name::new("John Smith", "", "").write(&mut w);
        agent(&mut w, "John Smith", "wrong");
        assert_eq!(call(&dir, 2, 4, &w.done()), Outcome::Abort { error: AUTHENTICATION_ERROR, args: vec![0, 1] });
        let mut w = Writer::default();
        Name::new("John Smith", "Elsewhere", "Xerox").write(&mut w);
        agent(&mut w, "", "");
        assert_eq!(call(&dir, 2, 4, &w.done()), argument_error(NO_SUCH_DOMAIN));
    }

    #[test]
    fn objects_with_a_property_are_listed_to_an_immediate_sink() {
        let dir = directory();
        let mut w = Writer::default();
        Name::new("*", "Dunnock", "Xerox").write(&mut w);
        w.long(CLEARINGHOUSE_SERVICE).word(SINK_IMMEDIATE);
        agent(&mut w, "", "");
        let Outcome::ReturnWithBulk { bulk, results } = call(&dir, 2, 7, &w.done()) else { panic!("ListObjects sends bulk data") };
        assert!(results.is_empty());
        let mut r = Reader::new(&bulk);
        assert_eq!((r.word().unwrap(), r.word().unwrap(), r.string().unwrap()), (LAST_SEGMENT, 1, "Dunnock".to_string()));
    }

    #[test]
    fn a_grapevine_account_becomes_its_name_without_the_registry() {
        assert_eq!(Directory::user_object("Smith.pa"), "Smith");
        assert_eq!(Directory::user_object("John Smith:Dunnock:Xerox"), "John Smith");
        assert_eq!(Directory::user_object("John Smith"), "John Smith");
    }
}
