//! XNS services over the built-in network: the Clearinghouse and
//! Authentication, reached by Courier calls on SPP connections to socket 5
//! and found by the expanding ring broadcast (expedited Courier over PEX
//! to sockets 20 and 21).
//!
//! Sources: the Xerox System Integration Standards on bitsavers (Internet
//! Transport Protocols XSIS 028112, Courier XSIS 038112, Authentication
//! XSIS 098404, Clearinghouse Entry Formats XSIS 168404) and Cedar's XNS
//! clients and Courier server in the PARC archive (CedarChest6.1:
//! Clearinghouse2.cr, CHOps3.cr, Authentication2.cr, CHEntries0.cr,
//! XNSServerLocationImpl, XNSAuthImpl, CrRPCSImpl).

pub mod asyn;
pub mod authentication;
pub mod binding;
pub mod client;
pub mod clearinghouse;
pub mod error;
pub(crate) mod echo;
pub mod esr;
pub mod courier;
pub mod filing;
pub mod gap;
pub mod printing;
pub use xerox_wire::idp;
pub mod librarian;
mod listener;
pub mod logwatch;
pub mod adobe;
pub mod mail;
pub mod diagnostics;
pub mod netmgt;
pub mod peers;
pub mod rip;
pub mod wsinfo;
pub use xerox_documents::{unicode, xchar};
mod outgoing;
pub mod salient;
pub mod spp;
pub mod spool;

use super::{services::{LogLine, Services}, PupNet, ET_XNS};
use crate::chs::system::Member;
use crate::chs::workstation::Workaround;
use crate::exec::format::for_clock;
use crate::chs::{self, property, Name};
use crate::time::Shift;
use crate::print::interpress::CanvasPixels;
use crate::pcfs::wire;
use courier::{Call, Dispatch, Finish, Outcome, Reject, Session, SpoolFinish, Writer};
use idp::{Addr, Packet};
use listener::Listener;
use std::sync::Arc;

pub const COURIER_SOCKET: u16 = 5;
const CLEARINGHOUSE_SOCKET: u16 = 20;
const AUTHENTICATION_SOCKET: u16 = 21;
/// Where a Mail Service takes expedited calls: GlobalView's mail client
/// polls for mail services there (MailStubConfig `MailCommonCourier.GetSocket`
/// answers 26, and `ServerPollBroadcast`/`DirectServerPoll` use it), as
/// Star and ViewPoint did.
pub const MAIL_SOCKET: u16 = 26;

/// The Clearinghouse as the XNS programs reach it: the database, and
/// this server's name and address in it; and how the clock of whoever calls
/// is from this server's.
#[derive(Clone)]
pub struct Directory {
    pub db: Arc<chs::Database>,
    /// The server's object, the recipient strong credentials are sealed for.
    pub server: Name,
    pub address: Addr,
    /// The server's clock as an offset from host time (seconds), which
    /// strong verifiers are checked against.
    pub clock_offset: i64,
    /// How far the caller's clock is from the server's
    /// (`Workaround::ClockOffset`).  Services keep their own times by the
    /// server's clock (`server_now`), and tell and are told times by the
    /// caller's.
    pub shift: Shift,
    /// Calls and credential checks, for the management API's metrics.
    pub counters: Arc<Counters>,
}

/// What the Clearinghouse and Authentication programs have answered.
#[derive(Debug, Default)]
pub struct Counters {
    pub clearinghouse_calls: std::sync::atomic::AtomicU64,
    pub credentials_accepted: std::sync::atomic::AtomicU64,
    pub credentials_refused: std::sync::atomic::AtomicU64,
    /// Told of each refused credential check, in words, for the server log.
    pub refusals: Refusals,
}

/// Where what a service refused is reported, in words, for the server log.
#[derive(Default)]
pub struct Refusals(std::sync::Mutex<Option<Arc<dyn Fn(&str) + Send + Sync>>>);

impl Refusals {
    pub fn set(&self, tell: Arc<dyn Fn(&str) + Send + Sync>) {
        *self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(tell);
    }

    pub fn tell(&self, what: &str) {
        let tell = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        if let Some(t) = tell {
            t(what);
        }
    }
}

impl std::fmt::Debug for Refusals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Refusals")
    }
}

impl Directory {
    /// The server's clock, in Unix time.
    pub fn server_now(&self) -> i64 {
        super::store::now_unix() + self.clock_offset
    }

    /// The caller's clock, in Unix time.
    pub fn now(&self) -> i64 {
        self.shift.unix_out(self.server_now())
    }

    /// This, for calls from the machine with processor number `host`.
    pub fn for_caller(self: &Arc<Self>, host: [u8; 6]) -> Arc<Self> {
        let shift = self.db.clock_of(host);
        if shift == self.shift { self.clone() } else { Arc::new(Directory { shift, ..Directory::clone(self) }) }
    }

    /// RetrieveAddresses' results: this server's address list.
    pub fn addresses(&self) -> Vec<u8> {
        address_list(&[self.address])
    }
}

/// The services a server offers, each a property of its object.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offered {
    pub filing: bool,
    pub printing: bool,
    pub mail: bool,
    pub communication: bool,
    pub routing: bool,
    pub terminal: bool,
}

/// An address list, naming no socket: Services 11.2 stores and
/// answers 0. Interlisp-D sends its expedited Clearinghouse calls to the
/// socket an address names, so with the Courier socket there each waited
/// 8 seconds for an answer before it went as an ordinary call.
fn address_list(places: &[Addr]) -> Vec<u8> {
    let mut w = Writer::default();
    w.word(places.len() as u16);
    for a in places {
        w.bytes(&Addr { socket: 0, ..*a }.bytes());
    }
    w.done()
}

pub(crate) fn address_item(a: Addr) -> Vec<u16> {
    addresses_item(&[a])
}

fn addresses_item(places: &[Addr]) -> Vec<u16> {
    address_list(places).chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect()
}

/// Register a server in the database, as Register Server does: its
/// organization and domain, its object with its address and the services
/// it offers, a strong key of its own, and what it answers for with the
/// others of its system (`register_shared`).  What is there already is
/// brought up to date.
pub fn register(db: &chs::Database, server: &Name, address: Addr, offered: Offered, description: &str, server_description: &str) -> chs::Result<()> {
    // AuthenticationLevelValue: simple and strong supported.
    db.enter(server, &[(property::ADDRESS_LIST, address_item(address)), (property::AUTHENTICATION_LEVEL, vec![1, 1])])?;
    for p in [property::AUTHENTICATION_SERVICE, property::CLEARINGHOUSE_SERVICE] {
        offer(db, server, p, db.is_asked(server), description)?;
    }
    db.set_item(server, property::SERVER, &chs::string_item(if server_description.is_empty() { description } else { server_description }))?;
    // SALIENT_SERVER is not registered: with it GVX opens every service of
    // this server's as forms (`xns::salient`) and never as a terminal.  It is
    // shown to the workstations that ask for that
    // (`Workaround::AdvertiseAsSalient`).
    let services = [(offered.filing, property::FILE_SERVICE), (offered.printing, property::PRINT_SERVICE), (offered.mail, property::MAIL_SERVICE), (offered.communication, property::EXTERNAL_COMMUNICATIONS_SERVICE), (offered.routing, property::INTERNETWORK_ROUTING_SERVICE), (offered.terminal, property::INTERACTIVE_TERMINAL_SERVICE)];
    for (on, p) in services {
        offer(db, server, p, on, description)?;
    }
    give_key(db, server)?;
    register_shared(db, server, address, description)
}

/// Say that a server offers a service, or no longer does.
fn offer(db: &chs::Database, server: &Name, service: u32, on: bool, description: &str) -> chs::Result<()> {
    if on {
        db.set_item(server, service, &chs::string_item(description))?;
    } else {
        let _ = db.delete_property(server, service);
    }
    Ok(())
}

/// Give an object a strong key, if it has none.
fn give_key(db: &chs::Database, n: &Name) -> chs::Result<()> {
    if db.strong_key(n).is_none() {
        let k = crate::prefix::secret::random::<8>().map_err(|e| chs::Error::Other(e.to_string()))?;
        db.set_strong_key(n, Some(chs::crypto::odd_parity(k)))?;
    }
    Ok(())
}

/// Bring up to date what the servers of a system answer for together:
/// the well-known names of the Clearinghouse, the Authentication and the
/// Mail Services, each with the addresses of all that run one and a key
/// they all have; this server's entry as a Clearinghouse server; and it as
/// the keeper of the domains no server keeps yet.
fn register_shared(db: &chs::Database, server: &Name, address: Addr, description: &str) -> chs::Result<()> {
    let me = Member { name: server.clone(), network: u32::from_be_bytes(address.net), processor: address.host, clearinghouse: true };
    let asked = db.asked(&me);
    let mut mail = db.servers();
    if !mail.iter().any(|m| m.name.same(server)) {
        mail.push(me);
    }
    mail.retain(|m| db.retrieve_item(&m.name, property::MAIL_SERVICE).is_ok());
    for (n, at) in [(authentication::well_known(), &asked), (authentication::clearinghouse_well_known(), &asked), (authentication::mail_well_known(), &mail)] {
        if !at.is_empty() {
            let places: Vec<Addr> = at.iter().map(Member::address).collect();
            db.enter(&n, &[(property::ADDRESS_LIST, addresses_item(&places)), (property::AUTHENTICATION_LEVEL, vec![1, 1]), (property::AUTHENTICATION_SERVICE, chs::string_item(description))])?;
            give_key(db, &n)?;
        }
    }
    if !db.is_asked(server) {
        return Ok(());
    }
    db.enter(&chs::system::clearinghouse_name(server), &[(property::ADDRESS_LIST, address_item(address)), (property::CLEARINGHOUSE_SERVICE, chs::string_item(description))])?;
    for (organization, domain) in db.all_domains()? {
        if !chs::system::is_glue(&organization) && db.keepers(&organization, &domain).is_none() {
            db.add_keeper(&organization, &domain, server)?;
        }
    }
    Ok(())
}

/// Register a service of the server's under a name of its own (a volume
/// as a file service, a printer as a print service): its object, address,
/// authentication levels, the service's property and a strong key.  The
/// description its entry has stays; a new one is described by its name.
pub fn register_service(db: &chs::Database, volume: &Name, address: Addr, prop: u32) -> chs::Result<()> {
    db.enter(volume, &[])?;
    let description = service_description(db, volume, prop).unwrap_or_else(|| volume.object.clone());
    enter_service(db, volume, address, prop, &description)
}

/// The description in a service's entry, if it has one.
pub fn service_description(db: &chs::Database, n: &Name, prop: u32) -> Option<String> {
    chs::item_string(&db.retrieve_item(n, prop).ok()?.1).filter(|d| !d.is_empty())
}

/// Put a service's address, authentication levels, property and key in the
/// entry it has (`SelfRegImpl.UpdateCH`).
pub fn enter_service(db: &chs::Database, n: &Name, address: Addr, prop: u32, description: &str) -> chs::Result<()> {
    db.set_item(n, property::ADDRESS_LIST, &address_item(address))?;
    db.set_item(n, property::AUTHENTICATION_LEVEL, &[1, 1])?;
    db.set_item(n, prop, &chs::string_item(description))?;
    give_key(db, n)
}

/// What a name is in the Clearinghouse for a server or service about to
/// register itself under it (`SelfRegImpl.CHEntryStatus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    /// Nobody has the name.
    Free,
    /// It is that server's or service's own.
    Own,
    /// It is an alias of some object, which would be changed in its place.
    Alias,
    /// It is an object of another kind, or a service at another machine.
    InUse,
}

/// What `n` is for something registered with `prop`.  `hosts` are the
/// server's processors: its address may name one, or a printer's made from
/// it.  A server's own entry stays its own whatever its address, where
/// Services wants the entry deleted before a server that moved registers
/// again.
pub fn holder(db: &chs::Database, n: &Name, prop: u32, hosts: &[[u8; 6]]) -> Holder {
    let Some(real) = db.distinguished(n) else { return Holder::Free };
    if !real.same(n) {
        return Holder::Alias;
    }
    let (own, other) = db.properties(n).map_or((false, false), |(_, all)| (all.contains(&prop), all.iter().any(|p| *p == property::MEMBERS || *p > property::AUTHENTICATION_LEVEL)));
    if own && prop == property::SERVER {
        return Holder::Own;
    }
    let elsewhere = registered_host(db, n).is_some_and(|h| !hosts.iter().any(|s| idp::is_servers(*s, h)));
    if elsewhere || (other && !own) {
        Holder::InUse
    } else {
        Holder::Own
    }
}

/// The processor of the first address in an object's address list.
fn registered_host(db: &chs::Database, n: &Name) -> Option<[u8; 6]> {
    let (_, item) = db.retrieve_item(n, property::ADDRESS_LIST).ok()?;
    let [a, b, c] = *item.get(3..6)? else { return None };
    let mut host = [0; 6];
    for (to, w) in host.as_chunks_mut().0.iter_mut().zip([a, b, c]) {
        *to = w.to_be_bytes();
    }
    Some(host)
}

/// Whether an entry's address is the server's `here` or one of its
/// printers'.
pub fn is_at(db: &chs::Database, n: &Name, here: idp::Here) -> bool {
    let Ok((_, item)) = db.retrieve_item(n, property::ADDRESS_LIST) else { return false };
    client::clearinghouse::read_addresses(&item).iter().any(|a| a.net == here.net && idp::is_servers(here.host, a.host))
}

/// Whether `n` is not for a service of the server's `prop` kind to take:
/// Online Volume refuses such a volume name, and one of an object that is
/// no file service.  The server's own name always will do.
pub fn is_another_object(db: &chs::Database, n: &Name, server: &Name, prop: u32, hosts: &[[u8; 6]]) -> bool {
    if n.same(server) {
        return false;
    }
    match holder(db, n, prop, hosts) {
        Holder::Free => false,
        Holder::Alias | Holder::InUse => true,
        Holder::Own => db.retrieve_item(n, prop).is_err(),
    }
}

/// Say in a print service's Clearinghouse entry whether its printer
/// prints in color: GlobalView's Remote Printing offers color printing
/// (its Color Processing option and color printing instructions) only to
/// a print service whose entry says so.  Only a print service's entry
/// gets it.
pub fn set_print_color(db: &chs::Database, n: &Name, color: bool) -> chs::Result<()> {
    if color && db.retrieve_item(n, property::PRINT_SERVICE).is_ok() {
        db.set_item(n, property::PRINT_SERVICE_EXTENDED_SUPPORT, &[property::EXTENDED_SUPPORT_COLOR])?;
    } else if db.retrieve_item(n, property::PRINT_SERVICE_EXTENDED_SUPPORT).is_ok() {
        db.delete_property(n, property::PRINT_SERVICE_EXTENDED_SUPPORT)?;
    }
    Ok(())
}

/// Add a user as Add User does: the object, its user and user data
/// properties, and its keys from the password.
pub fn add_user(db: &chs::Database, user: &Name, password: &str, home: Option<&Name>, description: &str) -> chs::Result<()> {
    if db.distinguished(user).is_none() {
        db.create_object(user)?;
    }
    let last = user.object.rfind(' ').map_or(0, |i| i + 1) as u16;
    let mut data = vec![last];
    data.extend(chs::name_item(home.unwrap_or(&Name::default())));
    db.set_item(user, property::USER, &chs::string_item(description))?;
    db.set_item(user, property::USER_DATA, &data)?;
    db.set_item(user, property::AUTHENTICATION_LEVEL, &[1, 1])?;
    db.set_password(user, password)
}

/// What kind of object a Clearinghouse entry is, by the first property
/// it has in this list, and the property that holds its description.  The
/// names are the Services 11.2 Executive's.
pub const KINDS: &[(u32, &str)] = &[
    (property::USER, "User"),
    (property::USER_GROUP, "Group"),
    (property::WORKSTATION, "Workstation"),
    (property::SERVER, "Server"),
    (property::CLEARINGHOUSE_SERVICE, "Clearinghouse Service"),
    (property::FILE_SERVICE, "File Service"),
    (property::PRINT_SERVICE, "Print Service"),
    (property::MAIL_SERVICE, "Mail Service"),
    (property::EXTERNAL_COMMUNICATIONS_SERVICE, "External Communication Service"),
    (property::INTERACTIVE_TERMINAL_SERVICE, "Interactive Terminal Service"),
    (property::INTERNETWORK_ROUTING_SERVICE, "Internetwork Routing Service"),
    (property::REMOTE_BATCH_SERVICE, "Remote Batch Service"),
    (property::BOOT_SERVICE, "Boot Service"),
    (property::GATEWAY_SERVICE, "Gateway Service"),
    (property::COMMUNICATIONS_MONITORING_SERVICE, "Communications Monitoring Service"),
    (property::DATA_BASE_SERVICE, "Data Base Service"),
    (property::OUTPUT_SERVICE, "Output Service"),
    (property::PASSTHRU_PRINT_SERVICE, "PassThru Print Service"),
    (property::TELETEX_GATEWAY_SERVICE, "Teletex Gateway Service"),
    (property::MAIL_GATEWAY, "Mail Gateway"),
    (property::LIBRARIAN_SERVICE, "Librarian Service"),
    (property::ADOBE_SERVICE, "Adobe Service"),
    (property::AUTHENTICATION_SERVICE, "Authentication Service"),
    (property::RS232C_PORT, "RS232C Port"),
    (property::TCP_IP_SERVICE, "TCP-IP Service"),
    (property::COMMUNICATIONS_INTERFACE_UNIT, "Communication Interface Unit"),
    (property::IBM3270_HOST, "IBM 3270 Host"),
    (property::SIEMENS_9750_HOST, "Siemens 9750 Host"),
    (property::FUJITSU_6650_HOST, "Fujitsu 6650 Host"),
    (property::HITACHI_560_HOST, "Hitachi 560 Host"),
    (property::NEC_6300_HOST, "Nec 6300 Host"),
    (property::UNIVAC_50_HOST, "Univac 50 Host"),
];

/// An object's kind and the property holding its description, from the
/// properties it has.
pub fn kind_of(properties: &[u32]) -> Option<(u32, &'static str)> {
    KINDS.iter().find(|(p, _)| properties.contains(p)).copied()
}

/// Add a group as Add Group does: the object, its description and an
/// empty member list.
pub fn add_group(db: &chs::Database, group: &Name, description: &str) -> chs::Result<Name> {
    db.create_object(group).and_then(|n| db.add_item(&n, property::USER_GROUP, &chs::string_item(description))).and_then(|n| db.add_group(&n, property::MEMBERS, &[]))
}

/// Add a workstation as Add Workstation does: the object and its description.
pub fn add_workstation(db: &chs::Database, workstation: &Name, description: &str) -> chs::Result<Name> {
    db.create_object(workstation).and_then(|n| db.add_item(&n, property::WORKSTATION, &chs::string_item(description)))
}

/// Register a print service that cannot register itself (Add Print
/// Service): its description, address and simple authentication.
pub fn add_print_service(db: &chs::Database, n: &Name, description: &str, address: Addr) -> chs::Result<Name> {
    if db.distinguished(n).is_none() {
        db.create_object(n)?;
    }
    db.set_item(n, property::PRINT_SERVICE, &chs::string_item(description))?;
    db.set_item(n, property::ADDRESS_LIST, &address_item(address))?;
    db.set_item(n, property::AUTHENTICATION_LEVEL, &[1, 0])
}

/// Give a user a home File Service, or none, keeping where the last
/// name starts (Change User).
pub fn set_home(db: &chs::Database, user: &Name, home: Option<&Name>) -> chs::Result<Name> {
    let last = db.retrieve_item(user, property::USER_DATA).ok().and_then(|(_, w)| w.first().copied()).unwrap_or(0);
    let mut data = vec![last];
    data.extend(chs::name_item(home.unwrap_or(&Name::default())));
    db.set_item(user, property::USER_DATA, &data)
}

/// Change an object's description: the item of the property its kind
/// keeps it in.
pub fn set_description(db: &chs::Database, n: &Name, description: &str) -> chs::Result<Name> {
    let (name, props) = db.properties(n)?;
    let Some((p, _)) = kind_of(&props) else { return Err(chs::Error::Other(format!("{name} has no description to change."))) };
    db.set_item(&name, p, &chs::string_item(description))
}

/// What the server does with what other machines tell it unasked.
pub trait Events: Send + Sync {
    /// An Asynchronous Messages call (program 34): a line of text, the
    /// user it is for when the call says, and from where.
    fn message(&self, from: Option<Addr>, text: &str, user: Option<&Name>);

    /// An event report a Server Monitor takes (program 140): the notice
    /// lines made from it, for the monitored server at `from`.  False when no Server Monitor here takes it.
    fn event_notice(&self, _from: Option<Addr>, _line: &str, _short: &str) -> bool {
        false
    }
}

/// The programs a Courier call can reach.
pub struct Programs {
    dir: Arc<Directory>,
    filing: Option<Arc<filing::Service>>,
    printing: printing::Printers,
    mail: Option<Arc<mail::Service>>,
    gateway: Option<Arc<dyn gap::Gateway>>,
    executives: Option<Arc<dyn salient::Executives>>,
    librarian: Option<Arc<librarian::Service>>,
    adobe: Option<Arc<adobe::Service>>,
    /// When the server started (Unix seconds), for Network Management.
    started: i64,
    /// The server, for Network Management's Executive and service calls.
    netmgt: Option<Arc<dyn netmgt::Host>>,
    traces: Option<Arc<crate::trace::Traces>>,
    /// Where messages and event reports go.
    events: Option<Arc<dyn Events>>,
    /// The event recipients Event Site Registration keeps.
    esr: Option<Arc<crate::esr::Store>>,
    /// The server log's watchers (LogWatch).
    logwatch: Option<logwatch::Served>,
    /// The on-line diagnostics between servers.
    diagnostics: Option<diagnostics::Served>,
}

/// The programs as a call from `from` reaches them: the address a
/// connection or packet came from, which some procedures take as the
/// caller's.
struct Caller<'a> {
    programs: &'a Programs,
    from: Addr,
    /// The processor number it called: the server's or a printer's.
    to: [u8; 6],
}

impl Dispatch for Caller<'_> {
    fn call(&self, call: &Call) -> Outcome {
        self.programs.call_from(call, Some(self.from), self.to)
    }
}

/// The calls answered on the Clearinghouse's and the Authentication
/// Service's sockets.
struct NameCalls<'a> {
    programs: &'a Programs,
    from: Addr,
}

impl Dispatch for NameCalls<'_> {
    fn call(&self, call: &Call) -> Outcome {
        match call.program {
            clearinghouse::ACL_PROGRAM => clearinghouse::needs_courier(),
            clearinghouse::PROGRAM if !clearinghouse::may_be_expedited(call.version, call.procedure) => clearinghouse::needs_courier(),
            clearinghouse::PROGRAM => clearinghouse::in_a_packet(self.programs.call_from(call, Some(self.from), self.programs.dir.address.host)),
            _ => self.programs.call_from(call, Some(self.from), self.programs.dir.address.host),
        }
    }
}

/// The calls a Mail Service answers on the mail socket, as SDS 14's
/// `MailTransportServerImpl.ExpeditedCheck` and
/// `InbasketServerImpl.ExpeditedCheck` allow them: MailTransport ServerPoll
/// (0) and the older versions' MailPoll (7), Inbasket 1's MailCheck (6) and
/// Inbasket 2's MailPoll (7).  Any other procedure is told to use
/// Courier.
struct MailPolls<'a>(&'a Programs, Addr);

impl Dispatch for MailPolls<'_> {
    fn call(&self, call: &Call) -> Outcome {
        let answer = || self.0.call_from(call, Some(self.1), self.0.dir.address.host);
        match (call.program, call.procedure) {
            (mail::TRANSPORT, 0 | 7) | (mail::INBASKET, 6 | 7) => answer(),
            (mail::interserver::PROGRAM, p) if mail::interserver::expedited(call.version, p) => answer(),
            (mail::TRANSPORT, _) if (1..=5).contains(&call.version) => mail::transport_needs_courier(),
            (mail::INBASKET, _) if (1..=2).contains(&call.version) => mail::inbasket_needs_courier(),
            (mail::TRANSPORT | mail::INBASKET, _) => answer(),
            (mail::interserver::PROGRAM, _) => Outcome::Reject(Reject::NoSuchProcedure),
            _ => Outcome::Reject(Reject::NoSuchProgram),
        }
    }

    /// ServerPoll while nobody may post (`ExpeditedDispatcher`,
    /// `HandleBroadcast`): the client is to take another Mail Service.
    fn leaves_to_others(&self, call: &Call) -> bool {
        (call.program, call.procedure) == (mail::TRANSPORT, 0) && self.0.mail.as_ref().is_some_and(|m| !m.takes_posts())
    }
}

impl Dispatch for Programs {
    fn call(&self, call: &Call) -> Outcome {
        self.call_from(call, None, self.dir.address.host)
    }
}

impl Programs {
    /// Answer a call to `to`, from `from` when it is known, and trace it.
    fn call_from(&self, call: &Call, from: Option<Addr>, to: [u8; 6]) -> Outcome {
        let mut outcome = self.answer(call, from, to);
        // A call that takes bulk data ends later: trace how, then.
        if let (true, Some(t)) = (matches!(outcome, Outcome::ReceiveBulk(_) | Outcome::ReceiveSpool(_)), &self.traces) {
            outcome = traced_bulk_end(outcome, t.clone(), call);
        }
        if let Some(t) = &self.traces {
            t.write(crate::trace::COURIER, &format!("program {} version {} procedure {}: {}", call.program, call.version, call.procedure, ended(&outcome)));
            if let Some(words) = traced_arguments(call) {
                t.write(crate::trace::COURIER, &format!("  arguments: {words}"));
                let (results, bulk) = match &outcome {
                    Outcome::Return(r) => (r.as_slice(), None),
                    Outcome::ReturnWithBulk { bulk, results } => (results.as_slice(), Some(bulk.as_slice())),
                    Outcome::Abort { args, .. } => (args.as_slice(), None),
                    _ => (&[][..], None),
                };
                if !results.is_empty() {
                    t.write(crate::trace::COURIER, &format!("  results: {}", hex_words(results)));
                }
                if let Some(b) = bulk {
                    t.write(crate::trace::COURIER, &format!("  bulk data: {}", hex_words(b)));
                }
            }
        }
        outcome
    }
}

/// A call taking bulk data, with how it ends written to the Courier
/// trace: how many bytes came, or that the source gave up, and the answer.
fn traced_bulk_end(outcome: Outcome, t: Arc<crate::trace::Traces>, call: &Call) -> Outcome {
    let head = format!("program {} version {} procedure {}", call.program, call.version, call.procedure);
    let took = |got: Result<u64, &courier::Incomplete>| match got {
        Ok(n) => format!("bulk data {n} bytes taken"),
        Err(courier::Incomplete::Aborted) => "bulk data aborted".to_string(),
        Err(courier::Incomplete::DiskFull) => "bulk data given up, the disk is full".to_string(),
    };
    match outcome {
        Outcome::ReceiveBulk(finish) => Finish::outcome(move |got| {
            let took = took(got.as_ref().map(|b| b.len() as u64));
            let end = (finish.0)(got);
            t.write(crate::trace::COURIER, &format!("{head}: {took}; {}", ended(&end)));
            end
        }),
        Outcome::ReceiveSpool(SpoolFinish(spool, finish)) => SpoolFinish::outcome(spool, move |got| {
            let took = took(got.as_ref().map(spool::Spool::len));
            let end = finish(got);
            t.write(crate::trace::COURIER, &format!("{head}: {took}; {}", ended(&end)));
            end
        }),
        other => other,
    }
}

/// The arguments the Courier trace shows, as hexadecimal words (the
/// first 128): Filing calls only, and never Logon, whose credentials
/// stay out of the trace.  Such a call's results and bulk data are shown
/// the same way.
fn traced_arguments(call: &Call) -> Option<String> {
    if call.program != filing::PROGRAM || call.procedure == 0 || call.args.is_empty() {
        return None;
    }
    Some(hex_words(&call.args))
}

/// Bytes as hexadecimal words for the trace: the first 128, then "...".
fn hex_words(b: &[u8]) -> String {
    const SHOWN: usize = 128;
    let mut words: Vec<String> = b.chunks(2).take(SHOWN).map(|c| format!("{:04x}", u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)]))).collect();
    if b.len() > SHOWN * 2 {
        words.push("...".into());
    }
    words.join(" ")
}

/// How a call ended, for the Courier trace.
fn ended(o: &Outcome) -> String {
    match o {
        Outcome::Return(r) => format!("return, {} bytes", r.len()),
        Outcome::ReturnWithBulk { bulk, results } => format!("return, {} bytes, bulk data {} bytes", results.len(), bulk.len()),
        Outcome::ReturnWithFile { source, results, .. } => format!("return, {} bytes, bulk data {} bytes from the file", results.len(), source.len()),
        Outcome::Abort { error, args } => {
            let words: Vec<String> = args.chunks(2).take(8).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)]).to_string()).collect();
            if words.is_empty() { format!("abort {error}") } else { format!("abort {error} [{}]", words.join(", ")) }
        }
        Outcome::Reject(r) => format!("reject {r:?}"),
        Outcome::ReceiveBulk(_) | Outcome::ReceiveSpool(_) => "bulk data to come".into(),
        Outcome::Stream { .. } => "return, stream follows".into(),
        Outcome::Later(_) => "answer to come".into(),
    }
}

impl Programs {
    /// The Courier programs `answer` takes, with their versions, for
    /// Network Management's procedure 5.  "Network Management" is the
    /// name Services gives program 30 in its code; the other names are
    /// Drongo's, from the programs' Courier descriptions.
    pub fn exported(&self) -> Vec<netmgt::Exported> {
        let e = |program, (low, high): (u16, u16), name| netmgt::Exported { program, low, high, name };
        let mut v = vec![];
        if self.is_asked() {
            v.extend([
                e(clearinghouse::PROGRAM, clearinghouse::VERSIONS, "Clearinghouse"),
                e(clearinghouse::ACL_PROGRAM, (clearinghouse::ACL_VERSION, clearinghouse::ACL_VERSION), "CHAccessControl"),
                e(authentication::PROGRAM, authentication::VERSIONS, "Authentication"),
            ]);
        }
        if self.admits_xerox() {
            v.push(e(clearinghouse::replicas::PROGRAM, (clearinghouse::replicas::VERSION, clearinghouse::replicas::VERSION), "ClearinghouseServer"));
        }
        if self.filing.is_some() {
            v.push(e(filing::PROGRAM, filing::VERSIONS, "Filing"));
            v.push(e(filing::SUBSET_PROGRAM, filing::SUBSET_VERSIONS, "FilingSubset"));
        }
        if self.mail.is_some() {
            v.push(e(mail::TRANSPORT, (1, 5), "MailTransport"));
            v.push(e(mail::INBASKET, (1, 2), "Inbasket"));
            v.push(e(mail::interserver::PROGRAM, mail::interserver::VERSIONS, "MailInterserver"));
            v.push(e(mail::netmgt::PROGRAM, mail::netmgt::VERSIONS, "MSNetMgt"));
        }
        v.push(e(gap::PROGRAM, (2, 3), "GAP"));
        if self.executives.is_some() {
            v.push(e(salient::PROGRAM, salient::VERSIONS, "NSDevice"));
        }
        if self.librarian.is_some() {
            v.push(e(librarian::PROGRAM, (librarian::VERSIONS[0], librarian::VERSIONS[1]), "Librarian"));
        }
        if self.adobe.is_some() {
            v.push(e(adobe::PROGRAM, adobe::VERSIONS, "Adobe"));
        }
        if !self.printing.is_empty() {
            v.push(e(printing::PROGRAM, (printing::VERSION, printing::VERSION), "Printing"));
        }
        v.push(e(peers::PROGRAM, (peers::VERSION, peers::VERSION), "Drongo"));
        v.push(e(netmgt::PROGRAM, (netmgt::VERSION, netmgt::VERSION), "Network Management"));
        if self.logwatch.is_some() {
            v.push(e(logwatch::PROGRAM, logwatch::VERSIONS, logwatch::NAME));
        }
        if self.esr.is_some() {
            v.push(e(esr::REGISTRATION, (esr::VERSION, esr::VERSION), "EventRegistration"));
            v.push(e(esr::NOTIFICATION, (esr::VERSION, esr::VERSION), "EventNotification"));
        }
        v.push(e(asyn::PROGRAM, asyn::VERSIONS, "AsynMessages"));
        if self.diagnostics.is_some() {
            v.push(e(diagnostics::PROGRAM, (diagnostics::OLDEST, diagnostics::VERSION), diagnostics::NAME));
        }
        v
    }

    /// How the machine at `from` sends its color canvases
    /// (`Workaround::FixColorCanvas`).
    fn canvas_from(&self, from: Option<Addr>) -> CanvasPixels {
        match from.map(|a| self.dir.db.needs(a.host, Workaround::FixColorCanvas)) {
            Some(Ok(true)) => CanvasPixels::Exchanged,
            _ => CanvasPixels::AsSent,
        }
    }

    /// Whether this server answers for the Clearinghouse and the
    /// Authentication Service, or leaves them to others of its system.
    fn is_asked(&self) -> bool {
        self.dir.db.is_asked(&self.dir.server)
    }

    /// Whether Xerox's own Clearinghouses may ask this server for entries.
    fn admits_xerox(&self) -> bool {
        self.is_asked() && self.dir.db.admits_xerox()
    }

    /// What this server says it is to the machine at `from`
    /// (`Workaround::AdvertiseAsSalient`).
    fn as_server(&self, from: Option<Addr>) -> clearinghouse::AsServer {
        match from.map(|a| self.dir.db.needs(a.host, Workaround::AdvertiseAsSalient)) {
            Some(Ok(true)) => clearinghouse::AsServer::Salient,
            _ => clearinghouse::AsServer::Services,
        }
    }

    fn answer(&self, call: &Call, from: Option<Addr>, to: [u8; 6]) -> Outcome {
        // Other servers are told and tell the real time; anyone else, time
        // by their own clock.
        let dir = match call.program {
            clearinghouse::replicas::PROGRAM | peers::PROGRAM | mail::interserver::PROGRAM => self.dir.clone(),
            _ => from.map_or_else(|| self.dir.clone(), |a| self.dir.for_caller(a.host)),
        };
        match (call.program, &self.filing) {
            (clearinghouse::PROGRAM | clearinghouse::ACL_PROGRAM | authentication::PROGRAM, _) if !self.is_asked() => Outcome::Reject(Reject::NoSuchProgram),
            (clearinghouse::replicas::PROGRAM, _) if self.admits_xerox() => clearinghouse::replicas::call(&self.dir, call.version, call.procedure, &call.args),
            (peers::PROGRAM, _) => peers::call(&self.dir, call.version, call.procedure, &call.args),
            (clearinghouse::PROGRAM, _) => clearinghouse::call(&dir, self.as_server(from), call.version, call.procedure, &call.args),
            (clearinghouse::ACL_PROGRAM, _) => clearinghouse::call_acl(&dir, call.version, call.procedure, &call.args),
            (authentication::PROGRAM, _) => authentication::call(&dir, call.version, call.procedure, &call.args),
            (filing::PROGRAM, Some(f)) => f.for_caller(&dir).call(call.version, call.procedure, &call.args),
            (filing::SUBSET_PROGRAM, Some(f)) => f.for_caller(&dir).call_subset(call.version, call.procedure, &call.args),
            (mail::TRANSPORT, _) if self.mail.is_some() => self.mail.as_ref().map_or(Outcome::Reject(Reject::NoSuchProgram), |m| m.for_caller(&dir).call_transport(call.version, call.procedure, &call.args)),
            (mail::INBASKET, _) if self.mail.is_some() => self.mail.as_ref().map_or(Outcome::Reject(Reject::NoSuchProgram), |m| m.for_caller(&dir).call_inbasket(call.version, call.procedure, &call.args)),
            (mail::interserver::PROGRAM, _) if self.mail.is_some() => self.mail.as_ref().map_or(Outcome::Reject(Reject::NoSuchProgram), |m| m.call_interserver(call.version, call.procedure, &call.args)),
            (mail::netmgt::PROGRAM, _) if self.mail.is_some() => self.mail.as_ref().map_or(Outcome::Reject(Reject::NoSuchProgram), |m| m.for_caller(&dir).call_netmgt(call.version, call.procedure, &call.args)),
            (gap::PROGRAM, _) => for_clock(dir.shift, || gap::call(&dir, self.gateway.as_deref(), call.version, call.procedure, &call.args)),
            (salient::PROGRAM, _) => match (&self.executives, from) {
                (Some(x), Some(from)) => for_clock(dir.shift, || salient::call(x.as_ref(), from, call.version, call.procedure, &call.args)),
                _ => Outcome::Reject(Reject::NoSuchProgram),
            },
            (librarian::PROGRAM, _) if self.librarian.is_some() => self.librarian.as_ref().map_or(Outcome::Reject(Reject::NoSuchProgram), |l| l.for_caller(&dir).call(call.version, call.procedure, &call.args)),
            (adobe::PROGRAM, _) if self.adobe.is_some() => self.adobe.as_ref().map_or(Outcome::Reject(Reject::NoSuchProgram), |a| a.call(dir.shift, call.version, call.procedure, &call.args)),
            (printing::PROGRAM, _) => self.printing.at(to).map_or(Outcome::Reject(Reject::NoSuchProgram), |p| p.call(self.canvas_from(from), dir.shift, call.version, call.procedure, &call.args)),
            (netmgt::PROGRAM, _) => {
                let exported = self.exported();
                let cx = netmgt::Context { started: self.started, now: self.dir.server_now(), clock: dir.shift, programs: &exported, host: self.netmgt.as_deref() };
                netmgt::call(&cx, call.version, call.procedure, &call.args)
            }
            (esr::REGISTRATION, _) if self.esr.is_some() => self.esr.as_ref().map_or(Outcome::Reject(Reject::NoSuchProgram), |e| esr::call(&dir, e, from, call.version, call.procedure, &call.args)),
            (esr::NOTIFICATION, _) if self.esr.is_some() => esr::notify(self.events.as_deref(), from, dir.shift, call.version, call.procedure, &call.args),
            (asyn::PROGRAM, _) => asyn::call(self.events.as_deref(), from, call.version, call.procedure, &call.args),
            (logwatch::PROGRAM, _) if self.logwatch.is_some() => self.logwatch.as_ref().map_or(Outcome::Reject(Reject::NoSuchProgram), |l| logwatch::call(l, from, dir.shift, self.mail.is_some(), call.version, call.procedure, &call.args)),
            (diagnostics::PROGRAM, _) => self.diagnostics.as_ref().map_or(Outcome::Reject(Reject::NoSuchProgram), |d| diagnostics::call(d, from, dir.now(), call.version, call.procedure, &call.args)),
            _ => Outcome::Reject(Reject::NoSuchProgram),
        }
    }
}

/// A Courier session as an SPP connection's client.
struct Courier {
    session: Session,
    programs: Arc<Programs>,
    /// The other end of the connection.
    remote: Addr,
    /// The processor number it was opened to.
    local: [u8; 6],
}

impl spp::Client for Courier {
    fn data(&mut self, sst: u8, data: &[u8], eom: bool) -> Vec<spp::Out> {
        self.session.data(sst, data, eom, &Caller { programs: self.programs.as_ref(), from: self.remote, to: self.local })
    }

    fn attention(&mut self, byte: u8) -> Vec<spp::Out> {
        self.session.attention(byte)
    }

    fn poll(&mut self) -> Vec<spp::Out> {
        self.session.poll()
    }

    fn unfinished(&self) -> Option<u64> {
        self.session.receiving()
    }
}

/// The user object's name for a configured account: a Grapevine name's
/// registry is dropped ("Smith.pa" is Smith), a three-part name keeps its
/// object.
pub fn user_object(account: &str) -> String {
    let a = account.split(':').next().unwrap_or("");
    if account.contains(':') { a.to_string() } else { a.rsplit_once('.').map_or(a, |(n, _)| n).to_string() }
}

pub struct Xns {
    programs: Arc<Programs>,
    /// The Courier socket's connections.
    courier: Listener<Courier>,
    /// Calls from other Mail Gateways.
    gateways: Listener<mail::gateway::Incoming>,
    pcfs: Option<Arc<crate::pcfs::service::Service>>,
    /// The PCs' connections.
    pcs: Listener<wire::Connection>,
}

impl Xns {
    /// The services `s` turns on, if any.
    pub fn for_services(s: &Services) -> Option<Xns> {
        // The Clearinghouse is how workstations find every other service,
        // so it is served with any of them.
        if !s.clearinghouse && !s.xns_filing && s.spooler.is_none() && s.mail.is_none() && s.gateway.is_none() && s.librarian.is_none() && s.adobe.is_none() && s.pcfs.is_none() && !s.in_system() {
            return None;
        }
        let address = Addr { net: s.here.net, host: s.here.host, socket: COURIER_SOCKET };
        let object = if s.server_object.is_empty() { crate::services::DEFAULT_SERVER } else { &s.server_object };
        // The volumes are file services: the server is one if a volume is
        // named as it is (or, with no volumes yet, as Dunnock's are).
        let mut volumes: Vec<&str> = Vec::new();
        for v in &s.online_volumes {
            if !volumes.iter().any(|x| x.eq_ignore_ascii_case(v)) {
                volumes.push(v);
            }
        }
        for sh in &s.shares {
            if !volumes.iter().any(|v| v.eq_ignore_ascii_case(&sh.server)) {
                volumes.push(&sh.server);
            }
        }
        let serves = |v: &&str| v.split(':').next().unwrap_or("").eq_ignore_ascii_case(object);
        // The printer named as the server is, is its own print service.
        let printers = s.spooler.as_ref().and_then(|sp| sp.printers().ok()).unwrap_or_default();
        let offered = Offered {
            filing: s.xns_filing && (volumes.is_empty() || volumes.iter().any(serves)),
            printing: printers.iter().any(|p| serves(&p.name.as_str())),
            mail: s.mail.is_some(),
            communication: s.external_communication,
            routing: s.router.is_some(),
            terminal: s.interactive_terminal,
        };
        let or = |v: &str, d: &str| if v.trim().is_empty() { d.to_string() } else { v.to_string() };
        let domain = or(&s.xns_domain, crate::services::DEFAULT_DOMAIN);
        let organization = or(&s.xns_organization, crate::services::DEFAULT_ORGANIZATION);
        let server = Name::new(object, &domain, &organization);
        let db = match &s.directory {
            Some(db) => db.clone(),
            None => {
                // The machine's own accounts, in a database of its own.
                let db = Arc::new(chs::Database::memory(Name::new("", &domain, &organization)));
                for a in s.accounts.iter().filter(|a| a.on && !a.user.trim().is_empty()) {
                    let user = Name::new(&user_object(a.user.trim()), &domain, &organization);
                    let _ = register(&db, &server, address, offered, "", "").and_then(|()| add_user(&db, &user, &a.password, s.xns_filing.then_some(&server), &user.object));
                }
                db
            }
        };
        // A failed registration leaves the database as it was; calls are
        // answered from what is there.
        let counters = s.directory_counters.clone().unwrap_or_default();
        // The server's own services may still be registered where it was.
        let mut hosts = vec![address.host];
        match holder(&db, &server, property::SERVER, &hosts) {
            Holder::Alias => counters.refusals.tell(&format!("{server} is not registered: Server name already exists as alias.")),
            Holder::InUse => counters.refusals.tell(&format!("{server} is not registered: Entry already exists in Clearinghouse.")),
            Holder::Free | Holder::Own => {
                hosts.extend(registered_host(&db, &server));
                let _ = register(&db, &server, address, offered, &format!("{} Clearinghouse", server.object), &s.server_description);
            }
        }
        let enter = |name: &str, at: Addr, prop: u32, kind: &str| {
            let n = Name::parse(name, &server);
            if is_another_object(&db, &n, &server, prop, &hosts) {
                counters.refusals.tell(&format!("{n} is not registered as a {kind}: the Clearinghouse has another object of that name."));
            } else {
                let _ = register_service(&db, &n, at, prop);
            }
        };
        if s.xns_filing {
            for v in volumes.iter().filter(|v| !serves(v)) {
                enter(v, address, property::FILE_SERVICE, "file service");
            }
        }
        for p in &printers {
            if !serves(&p.name.as_str()) {
                enter(&p.name, printing::address(&printers, p, &server, address), property::PRINT_SERVICE, "print service");
            }
            let _ = set_print_color(&db, &Name::parse(&p.name, &server), p.model.has_color());
        }
        let printing = s.spooler.as_ref().map(|sp| printing::Printers::new(sp, &printers, &server, address.host)).unwrap_or_default();
        let dir = Arc::new(Directory { db, server, address, clock_offset: crate::server_clock_offset(s.time_offset), shift: Shift::NONE, counters });
        let filing = s.xns_filing.then(|| {
            let service = filing::Service::new(filing::tree::Tree::new(s.shares.clone()).with_volumes(&s.online_volumes).with_policy(&s.drawer_policy), dir.clone());
            Arc::new(match &s.filing_activity {
                Some(a) => service.with_activity(a.clone()),
                None => service,
            })
        });
        let mail = s.mail.clone().map(|store| Arc::new(mail::Service::new(store, dir.clone())));
        let librarian = s.librarian.clone().map(|store| {
            let logger = s.logger.clone();
            Arc::new(librarian::Service::new(store, dir.clone(), Arc::new(move |what| {
                if let Some(log) = &logger {
                    log(crate::catalog::Service::Librarian.name(), LogLine::Event(what.into()));
                }
            })))
        });
        let adobe = s.adobe.clone().map(|store| Arc::new(adobe::Service::new(store)));
        Some(Xns { programs: Arc::new(Programs { dir, filing, printing, mail, gateway: s.gateway.clone(), executives: s.executives.clone(), librarian, adobe, started: s.started, traces: s.traces.clone(), events: s.events.clone(), esr: s.esr.clone(), netmgt: s.netmgt.clone(), logwatch: s.logwatch.clone(), diagnostics: s.diagnostics.clone() }), courier: Listener::new("Network"), gateways: Listener::new(crate::catalog::Service::Mail.name()), pcfs: s.pcfs.clone(), pcs: Listener::new(crate::catalog::Service::PcFile.name()) })
    }

    /// Where the services were reached by a packet: at `here`, or at a
    /// printer's own processor number, which answers as itself.
    pub fn reached_at(&self, here: idp::Here, p: &Packet) -> idp::Here {
        if self.programs.printing.has(p.dst.host) { idp::Here { host: p.dst.host, ..here } } else { here }
    }

    /// An XNS frame for these services: answer it and say so.
    pub fn receive(&self, net: &PupNet, f: &[u8]) -> bool {
        let Some(p) = f.get(14..).and_then(Packet::parse) else { return false };
        let Ok(mac) = <[u8; 6]>::try_from(&f[6..12]) else { return false };
        let here = self.reached_at(net.here, &p);
        match (p.ptype, p.dst.socket) {
            (idp::PEX, CLEARINGHOUSE_SOCKET | AUTHENTICATION_SOCKET) if !self.programs.is_asked() || self.hidden_from(p.src.host) => true,
            (idp::PEX, CLEARINGHOUSE_SOCKET | AUTHENTICATION_SOCKET | MAIL_SOCKET) => {
                if let Some(body) = self.expedited(p.dst.socket, p.src, p.data) {
                    net.frame(mac, ET_XNS, &idp::reply(&p, here, idp::PEX, true, &body));
                }
                true
            }
            (idp::PEX, binding::SOCKET) => {
                let broadcast = p.dst.host[0] & 1 == 1;
                if let Some(body) = binding::answer(p.data, here.host, broadcast, &self.programs.exported()) {
                    net.frame(mac, ET_XNS, &idp::reply(&p, here, idp::PEX, true, &body));
                }
                true
            }
            (idp::PEX, wsinfo::SOCKET) => {
                let pr = &self.programs;
                let dir = pr.dir.for_caller(p.src.host);
                let user = self.programs.netmgt.as_ref().and_then(|h| h.logged_on()).unwrap_or_default();
                let info = wsinfo::Info { host: here.host, now: dir.now(), started: dir.shift.unix_out(pr.started), built: dir.shift.unix_out(netmgt::build_time(pr.started)), name: &pr.dir.server.object, version: env!("CARGO_PKG_VERSION"), user: &user };
                if let Some(body) = wsinfo::answer(p.data, &info) {
                    net.frame(mac, ET_XNS, &idp::reply(&p, here, idp::PEX, true, &body));
                }
                true
            }
            (idp::SPP, COURIER_SOCKET) => {
                for pkt in self.spp(net, &p, &f[14..]) {
                    net.frame(mac, ET_XNS, &pkt);
                }
                true
            }
            (idp::ERROR, COURIER_SOCKET) => {
                self.courier.refused(net, &p);
                true
            }
            (idp::SPP, mail::gateway::SOCKET) => {
                let Some(service) = self.programs.mail.as_ref().filter(|m| m.store.is_gateway()) else { return false };
                for pkt in self.gateways.receive(net, here, &p, &f[14..], |from| mail::gateway::Incoming::new(service.clone(), from)) {
                    net.frame(mac, ET_XNS, &pkt);
                }
                true
            }
            (idp::ERROR, mail::gateway::SOCKET) => {
                self.gateways.refused(net, &p);
                true
            }
            (idp::PEX, wire::NAME_SOCKET | wire::CALL_SOCKET) => {
                let Some(pcfs) = &self.pcfs else { return false };
                let answer = if p.dst.socket == wire::NAME_SOCKET { wire::name_asked(pcfs, p.data) } else { wire::called(pcfs, here, p.src.host, p.data) };
                if let Some(body) = answer {
                    net.frame(mac, ET_XNS, &idp::reply(&p, here, idp::PEX, true, &body));
                }
                true
            }
            (idp::SPP, wire::SOCKET) => {
                let Some(pcfs) = &self.pcfs else { return false };
                for pkt in self.pcs.receive(net, here, &p, &f[14..], |from| wire::Connection::new(pcfs.clone(), from)) {
                    net.frame(mac, ET_XNS, &pkt);
                }
                true
            }
            (idp::ERROR, wire::SOCKET) => {
                self.pcs.refused(net, &p);
                true
            }
            // Another type of packet to a Packet Exchange socket or to the
            // Courier listener: invalidPacketType (Services 11.2 Pilot
            // PacketExchangeImpl, NetworkStreamMgr.12).
            (t, CLEARINGHOUSE_SOCKET | AUTHENTICATION_SOCKET | MAIL_SOCKET | wsinfo::SOCKET | binding::SOCKET) if t != idp::PEX => {
                self.reject(net, here, mac, &f[14..], error::INVALID_PACKET_TYPE);
                true
            }
            (t, COURIER_SOCKET) if t != idp::SPP => {
                self.reject(net, here, mac, &f[14..], error::INVALID_PACKET_TYPE);
                true
            }
            _ => false,
        }
    }

    /// Whether the machine's entry says to leave its searches for a
    /// Clearinghouse unanswered (`Workaround::HideClearinghouse`).
    fn hidden_from(&self, host: [u8; 6]) -> bool {
        self.programs.dir.db.needs(host, Workaround::HideClearinghouse).unwrap_or(false)
    }

    /// The reply to an expedited call (a PEX body) arriving on `socket`:
    /// the Clearinghouse and Authentication sockets answer the expanding
    /// ring broadcast for servers, and the mail socket, while there is a
    /// Mail Service, its polls.
    fn expedited(&self, socket: u16, from: Addr, pex: &[u8]) -> Option<Vec<u8>> {
        match socket {
            CLEARINGHOUSE_SOCKET | AUTHENTICATION_SOCKET => courier::expedited(pex, &NameCalls { programs: self.programs.as_ref(), from }),
            MAIL_SOCKET if self.programs.mail.is_some() => courier::expedited(pex, &MailPolls(self.programs.as_ref(), from)),
            _ => None,
        }
    }

    /// An Error Protocol packet back to a packet's sender, when one goes.
    fn reject(&self, net: &PupNet, here: idp::Here, mac: [u8; 6], pkt: &[u8], code: u16) {
        if let Some(e) = error::report(pkt, here, code, 0) {
            net.frame(mac, ET_XNS, &e);
        }
    }

    fn spp(&self, net: &PupNet, p: &Packet, raw: &[u8]) -> Vec<Vec<u8>> {
        let here = self.reached_at(net.here, p);
        self.courier.receive(net, here, p, raw, |remote| Courier { session: Session::default(), programs: self.programs.clone(), remote, local: here.host })
    }

    /// Resend what went unacknowledged, and forget quiet connections.
    pub fn tick(&self, net: &PupNet) {
        self.courier.tick(net);
        self.gateways.tick(net);
        self.pcs.tick(net);
    }
}

#[cfg(test)]
mod tests;
