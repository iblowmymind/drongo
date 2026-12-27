//! What Xerox's own Clearinghouses ask one another (program 16): the
//! entries of a domain two of them keep, by what each looks like and
//! whole (Services 11.2 `CHServerDispatcher.19`, `CHAntiEntropyImpl`;
//! SDS 14 answers the same).  Served, and asked of them, only while this
//! system admits them (`chs::Database::admits_xerox`): whoever knows the
//! keys built into those servers can read and change everything by it.

use super::{name_bytes, stream};
use crate::chs::stored::{Clock, Described, KeyProperty, Stamp, Stored};
use crate::chs::{property, ArgumentProblem, Error, Name, PropertyProblem, UpdateProblem, Which};
use crate::xns::authentication::{self, clearinghouse_well_known, Conversation, Credentials};
use crate::xns::client::{self, Courier, Endpoint, Reply};
use crate::xns::courier::{Bulk, Malformed, Outcome, Reader, Reject, Writer};
use crate::xns::idp::Addr;
use crate::xns::{address_item, Directory};
use std::sync::Arc;

pub const PROGRAM: u32 = 16;
/// The one Services 11.2 calls and answers.
pub const VERSION: u16 = 1;

const DUMP: u16 = 24;
const ENUMERATE: u16 = 25;
const WHO: u16 = 26;
const NAME_TAKEN: u16 = 27;
const DUMP_FOR: u16 = 28;
const COMPARE: u16 = 29;
const DESCRIBE: u16 = 43;

/// Courier's reason for a procedure the program has not got.
const NO_SUCH_PROCEDURE: u16 = 2;

/// Words of an entry sent at a time.
const BLOCK: usize = 256;
const NEXT: u16 = 0;
const LAST: u16 = 1;

/// Whom a call is for.
enum Callers<'a> {
    Known,
    /// Who administers the domain this entry is in.
    Administrators(&'a Name),
    Clearinghouses,
}

/// Answer a call.
pub fn call(dir: &Arc<Directory>, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if version != VERSION {
        return Outcome::Reject(Reject::NoSuchVersion { low: VERSION, high: VERSION });
    }
    serve(dir, procedure, &mut Reader::new(args)).unwrap_or(Outcome::Reject(Reject::InvalidArguments))
}

fn serve(dir: &Arc<Directory>, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
    let (db, clock) = (&dir.db, Clock(dir.clock_offset));
    // Every call ends with who makes it: a Clearinghouse, or who adds a
    // domain to one.  Any may know what a domain has, as by program 2; whole
    // entries, keys and all, are for who administers it (`CHReader.10`).
    let refused = |r: &mut Reader, who: Callers| -> Result<Option<Outcome>, Malformed> {
        Ok(match authentication::check(dir, &Credentials::read(r)?) {
            Err(p) => Some(authentication::auth_error(p)),
            Ok(a) => {
                let may = a.name.is_some_and(|n| match who {
                    Callers::Known => true,
                    Callers::Administrators(of) => db.administers(&n, &of.organization, &of.domain),
                    Callers::Clearinghouses => n.same(&clearinghouse_well_known()),
                });
                (!may).then(|| super::error(Error::Access))
            }
        })
    };
    match procedure {
        DUMP | DUMP_FOR => {
            let name = db.complete(&Name::read(r)?);
            if procedure == DUMP_FOR {
                Name::read(r)?;
            }
            let sink = r.bulk()?;
            if let Some(no) = refused(r, Callers::Administrators(&name))? {
                return Ok(no);
            }
            Ok(match db.stored(&name, clock) {
                Ok(Some(s)) => blocks(sink, s.bytes()),
                Ok(None) => super::error(Error::Argument(ArgumentProblem::NoSuchObject, Which::First)),
                Err(e) => super::error(e),
            })
        }
        ENUMERATE | DESCRIBE => {
            let (organization, domain) = (r.string()?, r.string()?);
            let sink = r.bulk()?;
            if let Some(no) = refused(r, Callers::Known)? {
                return Ok(no);
            }
            if !db.domain_exists(&organization, &domain) {
                return Ok(super::error(Error::Argument(ArgumentProblem::NoSuchDomain, Which::First)));
            }
            let entries = match db.described(&organization, &domain, clock) {
                Ok(v) => v,
                Err(e) => return Ok(super::error(e)),
            };
            if procedure == ENUMERATE {
                return Ok(stream(sink, entries.iter().map(|e| Writer::default().string(&e.object).done()).collect(), Vec::new()));
            }
            Ok(match sink {
                Bulk::Null => Outcome::Return(Vec::new()),
                Bulk::Immediate => {
                    // Each in a segment of its own, counted in words.
                    let mut w = Writer::default();
                    for e in &entries {
                        let mut one = Writer::default();
                        e.write(&mut one);
                        let one = one.done();
                        w.word(NEXT).word((one.len() / 2) as u16).bytes(&one);
                    }
                    Outcome::ReturnWithBulk { bulk: w.word(LAST).word(0).done(), results: Vec::new() }
                }
                Bulk::Elsewhere => Outcome::Reject(Reject::InvalidArguments),
            })
        }
        WHO => {
            if let Some(no) = refused(r, Callers::Known)? {
                return Ok(no);
            }
            let mut w = Writer::default();
            w.bytes(&name_bytes(&crate::chs::system::clearinghouse_name(&dir.server))).words(&address_item(dir.address));
            Ok(Outcome::Return(w.done()))
        }
        // Tells a server that another has its name, which nobody here has.
        NAME_TAKEN => {
            Name::read(r)?;
            Ok(refused(r, Callers::Clearinghouses)?.unwrap_or(Outcome::Return(Vec::new())))
        }
        // "Look at this entry of mine": the next round over that server's
        // entries does (server/replicas.rs), so there is only to say yes.
        COMPARE => {
            Name::read(r)?;
            Name::read(r)?;
            Stamp::read(r)?;
            r.word()?;
            Ok(refused(r, Callers::Clearinghouses)?.unwrap_or_else(|| Outcome::Return(Writer::default().bool(true).done())))
        }
        _ => Ok(Outcome::Reject(Reject::NoSuchProcedure)),
    }
}

/// The Clearinghouse's own calls (program 2) for the property that holds a
/// strong or a simple key, by the Authentication Service beside one of
/// Xerox's Clearinghouses (Services 11.2 `KeyStoreImpl`): none for any
/// other call or caller, who hears that there is no such property.
pub fn keys(dir: &Directory, procedure: u16, r: &mut Reader) -> Result<Option<Outcome>, Malformed> {
    const ADD: u16 = 13;
    const DELETE: u16 = 14;
    const RETRIEVE: u16 = 16;
    const CHANGE: u16 = 17;
    if !matches!(procedure, ADD | DELETE | RETRIEVE | CHANGE) {
        return Ok(None);
    }
    let (name, property) = (Name::read(r)?, r.long()?);
    let Some(key) = KeyProperty::of(property).filter(|_| dir.db.admits_xerox()) else { return Ok(None) };
    let item = if matches!(procedure, ADD | CHANGE) { Some(r.words()?) } else { None };
    let caller = authentication::check(dir, &Credentials::read(r)?);
    if !caller.is_ok_and(|a| a.name.is_some_and(|n| authentication::is_well_known(&n))) {
        return Ok(None);
    }
    let result = |name: Name, value: Option<Vec<u16>>| {
        let mut w = Writer::default();
        name.write(&mut w);
        if let Some(v) = value {
            w.words(&v);
        }
        Outcome::Return(w.done())
    };
    Ok(Some(match dir.db.key_item(&name, key).and_then(|(n, there)| match (procedure, there) {
        (RETRIEVE, Some(item)) => Ok(result(n, Some(item))),
        (ADD, Some(_)) => Err(Error::Update { problem: UpdateProblem::NoChange, found: true, which: Which::First, name: n }),
        (ADD, None) | (CHANGE | DELETE, Some(_)) => dir.db.set_key_item(&n, key, item.as_deref()).map(|()| result(n, None)),
        (_, _) => Err(Error::Property(PropertyProblem::Missing, n)),
    }) {
        Ok(o) => o,
        Err(e) => super::error(e),
    }))
}

/// Words sent as a stream of blocks (`CHStreamer.9`).
fn blocks(sink: Bulk, bytes: &[u8]) -> Outcome {
    match sink {
        Bulk::Null => Outcome::Return(Vec::new()),
        Bulk::Immediate => {
            let mut w = Writer::default();
            for b in bytes.chunks(2 * BLOCK) {
                w.word(NEXT).word((b.len() / 2) as u16).bytes(b);
            }
            Outcome::ReturnWithBulk { bulk: w.word(LAST).word(0).done(), results: Vec::new() }
        }
        Bulk::Elsewhere => Outcome::Reject(Reject::InvalidArguments),
    }
}

/// The words of such a stream, joined.
fn joined(b: &[u8]) -> Result<Vec<u8>, Malformed> {
    let r = &mut Reader::new(b);
    let mut all = Vec::new();
    loop {
        let last = r.word()? == LAST;
        let n = r.word()?;
        all.extend_from_slice(r.take(2 * usize::from(n))?);
        if last {
            return Ok(all);
        }
    }
}

/// Why one of Xerox's servers could not be asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Unreached(client::Error),
    /// It answered so.
    Refused(u16),
    /// The server is there, its Clearinghouse is not.
    NotOffered,
    /// Its Clearinghouse has no such procedure.
    NoProcedure,
    Unreadable,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Unreached(e) => write!(f, "{e}"),
            Failure::Refused(n) => write!(f, "it answered with error {n}"),
            Failure::NoProcedure => f.write_str("its Clearinghouse is older than the question"),
            Failure::NotOffered => f.write_str("its Clearinghouse Service is not running"),
            Failure::Unreadable => f.write_str("its answer could not be read"),
        }
    }
}

impl From<Malformed> for Failure {
    fn from(_: Malformed) -> Failure {
        Failure::Unreadable
    }
}

impl Failure {
    /// What it answered, or none if it would not (it has no such entry or
    /// domain any more, or yet).
    pub fn unless_refused<T>(r: Result<T, Failure>) -> Result<Option<T>, Failure> {
        match r {
            Err(Failure::Refused(_)) => Ok(None),
            r => r.map(Some),
        }
    }
}

/// A conversation with one of Xerox's Clearinghouses.
pub struct Replica {
    courier: Courier,
    conversation: Conversation,
    lists_names_only: bool,
}

impl Replica {
    pub fn open(ep: &Arc<Endpoint>, db: &crate::chs::Database, clock: Clock, at: Addr) -> Result<Replica, Failure> {
        let me = clearinghouse_well_known();
        let conversation = Conversation::own(db, &me, &me, at.host, clock.0).ok_or(Failure::Unreadable)?;
        Ok(Replica { courier: Courier::open(ep, at).map_err(Failure::Unreached)?, conversation, lists_names_only: false })
    }

    pub fn close(self) {
        self.courier.close();
    }

    fn ask(&mut self, procedure: u16, args: &mut Writer) -> Result<Vec<u8>, Failure> {
        self.ask_of((PROGRAM, VERSION), procedure, args)
    }

    fn ask_of(&mut self, (program, version): (u32, u16), procedure: u16, args: &mut Writer) -> Result<Vec<u8>, Failure> {
        let verifier = self.conversation.verifier();
        args.bytes(self.conversation.credentials()).bytes(&verifier);
        match self.courier.call(program, version, procedure, &args.done(), None).map_err(Failure::Unreached)? {
            Reply::Return { results, bulk } => Ok(bulk.unwrap_or(results)),
            Reply::Abort { error, .. } => Err(Failure::Refused(error)),
            Reply::Reject { reason: NO_SUCH_PROCEDURE, .. } => Err(Failure::NoProcedure),
            Reply::Reject { .. } => Err(Failure::NotOffered),
        }
    }

    /// Its name.
    pub fn name(&mut self) -> Result<Name, Failure> {
        let got = self.ask(WHO, &mut Writer::default())?;
        Ok(Name::read(&mut Reader::new(&got))?)
    }

    /// Have it know the server `me` at `at`, which it looks up to fetch
    /// what `me` tells it of (`CHAntiEntropyImpl.ServerNameToAddr`).
    pub fn introduce(&mut self, me: &Name, at: Addr) -> Result<(), Failure> {
        const CREATE: u16 = 2;
        const ADD_ITEM: u16 = 13;
        const RETRIEVE_ITEM: u16 = 16;
        const CHANGE_ITEM: u16 = 17;
        let clearinghouse = (super::PROGRAM, super::VERSIONS.1);
        let about = |item: Option<&[u16]>| {
            let mut w = Writer::default();
            me.write(&mut w);
            w.long(property::ADDRESS_LIST);
            if let Some(item) = item {
                w.words(item);
            }
            w
        };
        let item = address_item(at);
        let procedure = match Failure::unless_refused(self.ask_of(clearinghouse, RETRIEVE_ITEM, &mut about(None)))? {
            Some(got) => {
                let r = &mut Reader::new(&got);
                Name::read(r)?;
                if r.words()? == item {
                    return Ok(());
                }
                CHANGE_ITEM
            }
            None => {
                let mut w = Writer::default();
                me.write(&mut w);
                // Refused when only its address is missing.
                Failure::unless_refused(self.ask_of(clearinghouse, CREATE, &mut w))?;
                ADD_ITEM
            }
        };
        self.ask_of(clearinghouse, procedure, &mut about(Some(&item))).map(drop)
    }

    /// Whether it could only be asked for whole entries, as one of Services
    /// 5.0 can: see [`Replica::described`].
    pub fn lists_names_only(&self) -> bool {
        self.lists_names_only
    }

    /// What it has in a domain.  Services 5.0's `CHServerDispatcher` ends
    /// at 42: such a server lists names, and what each entry is like is
    /// told from the entry.
    pub fn described(&mut self, organization: &str, domain: &str) -> Result<Vec<Described>, Failure> {
        let got = match self.ask(DESCRIBE, Writer::default().string(organization).string(domain).word(1)) {
            Err(Failure::NoProcedure) => {
                self.lists_names_only = true;
                return self.described_by_the_entries(organization, domain);
            }
            got => got?,
        };
        let all = joined(&got)?;
        let r = &mut Reader::new(&all);
        let mut v = Vec::new();
        while !r.rest().is_empty() {
            v.push(Described::read(r)?);
        }
        Ok(v)
    }

    pub(crate) fn described_by_the_entries(&mut self, organization: &str, domain: &str) -> Result<Vec<Described>, Failure> {
        let got = self.ask(ENUMERATE, Writer::default().string(organization).string(domain).word(1))?;
        let r = &mut Reader::new(&got);
        let mut names = Vec::new();
        loop {
            let last = r.word()? == LAST;
            for _ in 0..r.word()? {
                names.push(r.string()?);
            }
            if last {
                break;
            }
        }
        let mut v = Vec::with_capacity(names.len());
        for object in names {
            // One that went since then is told the next time.
            v.extend(Failure::unless_refused(self.dump(&Name::new(&object, domain, organization)))?.map(|s| s.describe(&object)));
        }
        Ok(v)
    }

    /// One of its entries whole.
    pub fn dump(&mut self, name: &Name) -> Result<Stored, Failure> {
        let got = self.ask(DUMP, Writer::default().bytes(&name_bytes(name)).word(1))?;
        Ok(Stored::from_bytes(joined(&got)?))
    }

    /// Have it look at an entry of `me`, which it fetches if that is newer.
    pub fn tell(&mut self, name: &Name, me: &Name, entry: &Described) -> Result<(), Failure> {
        let mut w = Writer::default();
        w.bytes(&name_bytes(name)).bytes(&name_bytes(me));
        entry.stamp.write(&mut w);
        self.ask(COMPARE, w.word(entry.checksum)).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chs::property;
    use crate::xns::clearinghouse::tests::directory;

    /// What `who` hears for a call, sent with strong credentials.
    fn ask(dir: &Arc<Directory>, program: u32, procedure: u16, args: impl FnOnce(&mut Writer), who: &Name) -> Outcome {
        let mut w = Writer::default();
        args(&mut w);
        w.bytes(&authentication::own_credentials(&dir.db, who, &clearinghouse_well_known(), dir.address.host, dir.clock_offset).unwrap());
        if program == PROGRAM { call(dir, VERSION, procedure, &w.done()) } else { super::super::call(dir, super::super::AsServer::Services, 3, procedure, &w.done()) }
    }

    fn user(name: &str) -> Name {
        Name::new(name, "Dunnock", "Xerox")
    }

    #[test]
    fn only_a_server_reads_and_sets_keys_and_only_while_xeroxs_servers_are_let_in() {
        let dir = directory();
        let (tom, john, server) = (user("Tom Sawyer"), user("John Smith"), authentication::well_known());
        let read = |who: &Name| ask(&dir, 2, 16, |w| { john.write(w); w.long(property::AUTH_KEYS); }, who);
        let missing = super::super::error(Error::Property(PropertyProblem::Missing, john.clone()));
        assert_eq!(read(&server), missing, "the setting is off");
        dir.db.admit_xerox(true).unwrap();
        assert_eq!(read(&tom), missing, "not even an administrator");
        let Outcome::Return(b) = read(&server) else { panic!("the key was not given") };
        let mut r = Reader::new(&b);
        assert!(Name::read(&mut r).unwrap().same(&john));
        let sealed = r.words().unwrap();
        let old = dir.db.strong_key(&john).unwrap();
        dir.db.set_password(&john, "another").unwrap();
        let set = ask(&dir, 2, 17, |w| { john.write(w); w.long(property::AUTH_KEYS).words(&sealed); }, &server);
        assert!(matches!(set, Outcome::Return(_)), "{set:?}");
        assert_eq!(dir.db.strong_key(&john), Some(old));
    }

    #[test]
    fn a_domain_is_listed_to_any_user_and_whole_entries_go_to_its_administrators() {
        let dir = directory();
        dir.db.admit_xerox(true).unwrap();
        let (tom, john) = (user("Tom Sawyer"), user("John Smith"));
        let list = |who: &Name| ask(&dir, PROGRAM, ENUMERATE, |w| { w.string("Xerox").string("Dunnock").word(1); }, who);
        let dump = |who: &Name| ask(&dir, PROGRAM, DUMP, |w| { john.write(w); w.word(1); }, who);
        assert!(matches!(list(&john), Outcome::ReturnWithBulk { .. }));
        assert_eq!(dump(&john), super::super::error(Error::Access));
        for who in [&tom, &clearinghouse_well_known()] {
            assert!(matches!(dump(who), Outcome::ReturnWithBulk { .. }), "{who}");
        }
    }
}
