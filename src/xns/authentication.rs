//! The Authentication service, program 14 (XSIS 098404; Authentication2.cr):
//! simple credentials (a name, and a hashed password as the verifier) and
//! strong credentials (DES: a conversation key and the initiator's name,
//! sealed with the recipient's strong key, each call's verifier a time
//! stamp sealed with the conversation key), and the keys themselves, kept
//! in the Clearinghouse database.
//!
//! Versions 1 to 3 are answered alike but for CheckSimpleCredentials, which
//! in version 3 also tells the caller's distinguished name (SDS 14
//! `Authentication3_CheckSimpleCredentialsResults`); version 1 defines the
//! types only.

use super::courier::{Malformed, Outcome, Reader, Reject, Writer};
use super::Directory;
use crate::chs::crypto::{self, Block};
use crate::chs::Name;

pub const PROGRAM: u32 = 14;
pub const VERSIONS: (u16, u16) = (1, 3);

/// Remote errors.
const CALL_ERROR: u16 = 1;
const AUTHENTICATION_ERROR: u16 = 2;

/// Authentication.Problem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    CredentialsInvalid = 0,
    VerifierInvalid = 1,
    VerifierExpired = 2,
    VerifierReused = 3,
    CredentialsExpired = 4,
    InappropriateCredentials = 5,
}

/// Authentication.CallProblem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallProblem {
    TooBusy = 0,
    AccessRightsInsufficient = 1,
    KeysUnavailable = 2,
    StrongKeyDoesNotExist = 3,
    SimpleKeyDoesNotExist = 4,
    StrongKeyAlreadyRegistered = 5,
    SimpleKeyAlreadyRegistered = 6,
    DomainForNewKeyUnavailable = 7,
    DomainForNewKeyUnknown = 8,
    BadKey = 9,
    BadName = 10,
    DatabaseFull = 11,
    Other = 12,
}

/// Authentication.Which.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhichArg {
    NotApplicable = 0,
    Initiator = 1,
    Recipient = 2,
    Client = 3,
}

/// How long strong credentials last: a day (Services 11.2
/// AuthServerOpsImpl adds AuthInternal's lifetime, 86400 s set by
/// AuthInternalImpl's main body, to now). How far a verifier's time may
/// be from the server's: ten minutes either way (AuthRecipientImpl, a
/// global of 600 s set by its main body).
const CREDENTIALS_LIFE: u32 = 24 * 3600;
const VERIFIER_WINDOW: i64 = 600;
/// A verifier more than two days off is not a late one but a wrong one.
const VERIFIER_NONSENSE: i64 = 2 * 24 * 3600;

/// The farthest a time zone is from GMT (UTC+14).
const MAX_ZONE: i64 = 14 * 3600;

/// A verifier off by whole hours (up to 14) and otherwise inside the
/// window is taken as in time.  Services compares GMT with GMT; a
/// workstation that keeps its clock in local time (as Dunnock's machines
/// start) seals its zone's offset into every verifier, and
/// Services refuses them all.  Drongo forgives the zone, not the
/// lateness: what is left over must still be inside the ten-minute
/// window.  The File Service's ten hours behind already covers most
/// zones and is left as SDS has it.  A Drongo addition.
fn zone_forgiven(off: i64, fresh: Freshness) -> i64 {
    let Freshness::Around(w) = fresh else { return off };
    if off.abs() <= w || off.abs() > MAX_ZONE + w {
        return off;
    }
    let rest = off - (off + 1800).div_euclid(3600) * 3600;
    if rest.abs() <= w {
        rest
    } else {
        off
    }
}

/// How far a strong verifier's time may be from the server's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freshness {
    /// Within this many seconds either way (Services 11.2
    /// AuthRecipientImpl): later than that is verifierInvalid, earlier
    /// verifierExpired, and more than two days either way verifierInvalid.
    Around(i64),
    /// No more than this many seconds behind; any time ahead is taken
    /// (the SDS File Service: 36000 s, ProcessStrongAuth).
    NotOlderThan(i64),
}

/// A password's simple key (XNSAuthImpl.SimpleKeyFromPassword): letters
/// folded to lower case, each character taken into a remainder mod 65357.
pub fn hash(password: &str) -> u16 {
    super::xchar::folded(password).fold(0, |h, c| ((u32::from(h) << 16 | u32::from(c)) % 65357) as u16)
}

/// Credentials and verifier as a call carries them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Credentials {
    /// Simple credentials: the name (empty for nobody) and the verifier's
    /// hashed password, if it has one.
    Simple { name: Name, verifier: Option<u16> },
    /// Strong credentials as sent: sealed for the recipient.
    Strong { value: Vec<u16>, verifier: Vec<u16> },
}

/// Who is calling, once their credentials check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    /// None for nobody (simple credentials with an empty name).
    pub name: Option<Name>,
    /// The conversation key of strong credentials.
    pub conversation: Option<Block>,
    /// A strong verifier's time and ticks, unsealed.
    pub stamp: Option<Block>,
}

impl Agent {
    /// The verifier a server returns for strong credentials: the
    /// client's ticks plus one, carrying into its time, sealed again
    /// with the conversation key (SDS ProcessStrongAuth); None for
    /// simple credentials.
    pub fn reply_verifier(&self, dir: &Directory) -> Option<Vec<u16>> {
        let (ck, mut stamp) = (self.conversation?, self.stamp?);
        let ticks = u64::from_be_bytes(stamp).wrapping_add(1);
        stamp = ticks.to_be_bytes();
        for (s, p) in stamp.iter_mut().zip(dir.address.host) {
            *s ^= p;
        }
        let sealed = crypto::ecb_encrypt(&ck, stamp);
        Some(sealed.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect())
    }
}

/// The verifier to return for a later call of a session `agent` opened:
/// for strong credentials, the call's own verifier unsealed with the
/// conversation key and answered as `reply_verifier` does; empty for
/// simple credentials or a verifier that does not unseal.
pub fn reply_to(dir: &Directory, agent: &Agent, verifier: &[u16]) -> Vec<u16> {
    let Some(ck) = agent.conversation else { return Vec::new() };
    let Some(v) = verifier.get(..4).and_then(block) else { return Vec::new() };
    let mut stamp = crypto::ecb_decrypt(&ck, v);
    for (s, p) in stamp.iter_mut().zip(dir.address.host) {
        *s ^= p;
    }
    Agent { stamp: Some(stamp), ..agent.clone() }.reply_verifier(dir).unwrap_or_default()
}

fn bytes(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_be_bytes()).collect()
}

fn block(words: &[u16]) -> Option<Block> {
    bytes(words).try_into().ok()
}

#[cfg(test)]
fn block_words(b: Block) -> [u16; 4] {
    std::array::from_fn(|i| u16::from_be_bytes([b[2 * i], b[2 * i + 1]]))
}

impl Credentials {
    /// Credentials then a verifier, as most calls carry them.
    pub fn read(r: &mut Reader) -> Result<Credentials, Malformed> {
        let kind = r.word()?;
        let value = r.words()?;
        let verifier = r.words()?;
        Credentials::from_parts(kind, &value, &verifier)
    }

    /// Credentials from their type, value and the verifier with them.
    pub fn from_parts(kind: u16, value: &[u16], verifier: &[u16]) -> Result<Credentials, Malformed> {
        match kind {
            0 if value.is_empty() => Ok(Credentials::Simple { name: Name::default(), verifier: verifier.first().copied() }),
            0 => Ok(Credentials::Simple { name: Name::read(&mut Reader::new(&bytes(value)))?, verifier: verifier.first().copied() }),
            1 => Ok(Credentials::Strong { value: value.to_vec(), verifier: verifier.to_vec() }),
            _ => Err(Malformed),
        }
    }
}

/// The caller's clock in XNS time (seconds since 1901): the one its
/// verifiers are by, and its credentials end by.
fn now(dir: &Directory) -> i64 {
    dir.now() + crate::xns::filing::tree::XEROX_EPOCH
}

/// Check credentials: who is calling, or why not.
pub fn check(dir: &Directory, c: &Credentials) -> Result<Agent, Problem> {
    check_among(dir, c, &[dir.server.clone(), well_known(), clearinghouse_well_known(), mail_well_known()], Freshness::Around(VERIFIER_WINDOW))
}

/// Check credentials meant for `recipient` (strong ones are sealed with
/// its key): a volume is a file service of its own.
pub fn check_for(dir: &Directory, c: &Credentials, recipient: &Name, fresh: Freshness) -> Result<Agent, Problem> {
    check_among(dir, c, std::slice::from_ref(recipient), fresh)
}

/// Check credentials meant for any of `recipients`: strong ones are for
/// the first whose key opens them.
fn check_among(dir: &Directory, c: &Credentials, recipients: &[Name], fresh: Freshness) -> Result<Agent, Problem> {
    let mut recipient = &recipients[0];
    let mut r = check_credentials(dir, c, recipient, fresh);
    for other in &recipients[1..] {
        if !matches!((c, &r), (Credentials::Strong { .. }, Err(Problem::CredentialsInvalid))) {
            break;
        }
        match check_credentials(dir, c, other, fresh) {
            Err(Problem::CredentialsInvalid) => {}
            found => (recipient, r) = (other, found),
        }
    }
    let counter = if r.is_ok() { &dir.counters.credentials_accepted } else { &dir.counters.credentials_refused };
    counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if let Err(p) = r {
        let kind = match c {
            Credentials::Simple { name, .. } => format!("Simple credentials of {name}"),
            Credentials::Strong { .. } => "Strong credentials".to_string(),
        };
        let clock = match (c, p) {
            (Credentials::Strong { verifier, .. }, Problem::VerifierExpired | Problem::VerifierInvalid) => verifier_offset(dir, c, recipient, verifier).map_or(String::new(), |off| format!(" (the workstation's clock is {} this server's)", offset_words(off))),
            _ => String::new(),
        };
        dir.counters.refusals.tell(&format!("{kind} for {recipient} were refused: {}{clock}.", p.name()));
    }
    r
}

fn check_credentials(dir: &Directory, c: &Credentials, recipient: &Name, fresh: Freshness) -> Result<Agent, Problem> {
    match c {
        Credentials::Simple { name, .. } if name.object.is_empty() => Ok(Agent { name: None, conversation: None, stamp: None }),
        Credentials::Simple { name, verifier } => {
            let n = dir.db.complete(name);
            match dir.db.simple_key(&n) {
                None => Err(Problem::CredentialsInvalid),
                Some(k) if Some(k) == *verifier => Ok(Agent { name: Some(dir.db.distinguished(&n).unwrap_or(n)), conversation: None, stamp: None }),
                Some(_) => Err(Problem::VerifierInvalid),
            }
        }
        Credentials::Strong { value, verifier } => {
            let key = dir.db.strong_key(recipient).ok_or(Problem::CredentialsInvalid)?;
            let plain = crypto::cbcc_decrypt(&key, &bytes(value)).ok_or(Problem::CredentialsInvalid)?;
            let mut r = Reader::new(&plain);
            let conversation = block(&[r.word(), r.word(), r.word(), r.word()].map(|w| w.unwrap_or(0))).ok_or(Problem::CredentialsInvalid)?;
            // A conversation key is of odd parity: another shows credentials
            // sealed with some other key (DESSoft.CryptData, CryptError; SDS
            // ProcessStrongAuth).
            if !odd_parity(&conversation) {
                return Err(Problem::CredentialsInvalid);
            }
            let expires = r.long().map_err(|_| Problem::CredentialsInvalid)?;
            let initiator = Name::read(&mut r).map_err(|_| Problem::CredentialsInvalid)?;
            let t = now(dir);
            let expired = match fresh {
                Freshness::Around(_) => i64::from(expires) <= t,
                Freshness::NotOlderThan(_) => i64::from(expires) < t,
            };
            if expired {
                return Err(Problem::CredentialsExpired);
            }
            let v = block(verifier.get(..4).ok_or(Problem::VerifierInvalid)?).ok_or(Problem::VerifierInvalid)?;
            let mut stamp = crypto::ecb_decrypt(&conversation, v);
            for (s, p) in stamp.iter_mut().zip(dir.address.host) {
                *s ^= p;
            }
            let at = u32::from_be_bytes([stamp[0], stamp[1], stamp[2], stamp[3]]);
            let off = zone_forgiven(i64::from(at) - t, fresh);
            match fresh {
                Freshness::Around(w) if off.abs() > w && (off > 0 || -off > VERIFIER_NONSENSE) => return Err(Problem::VerifierInvalid),
                Freshness::Around(w) if off.abs() > w => return Err(Problem::VerifierExpired),
                Freshness::NotOlderThan(w) if off < -w => return Err(Problem::VerifierExpired),
                _ => {}
            }
            Ok(Agent { name: Some(dir.db.complete(&initiator)), conversation: Some(conversation), stamp: Some(stamp) })
        }
    }
}

impl Problem {
    /// The problem's name, as Authentication.cr gives it.
    pub fn name(self) -> &'static str {
        match self {
            Problem::CredentialsInvalid => "credentialsInvalid",
            Problem::VerifierInvalid => "verifierInvalid",
            Problem::VerifierExpired => "verifierExpired",
            Problem::VerifierReused => "verifierReused",
            Problem::CredentialsExpired => "credentialsExpired",
            Problem::InappropriateCredentials => "inappropriateCredentials",
        }
    }
}

/// How far a strong verifier's time is from this server's clock, in
/// seconds (positive: ahead), if the credentials can be opened.
fn verifier_offset(dir: &Directory, c: &Credentials, recipient: &Name, verifier: &[u16]) -> Option<i64> {
    let Credentials::Strong { value, .. } = c else { return None };
    let key = dir.db.strong_key(recipient)?;
    let plain = crypto::cbcc_decrypt(&key, &bytes(value))?;
    let mut r = Reader::new(&plain);
    let conversation = block(&[r.word(), r.word(), r.word(), r.word()].map(|w| w.unwrap_or(0)))?;
    let mut stamp = crypto::ecb_decrypt(&conversation, block(verifier.get(..4)?)?);
    for (s, p) in stamp.iter_mut().zip(dir.address.host) {
        *s ^= p;
    }
    Some(i64::from(u32::from_be_bytes([stamp[0], stamp[1], stamp[2], stamp[3]])) - now(dir))
}

/// "3 hours ahead of", "11 hours 20 minutes behind", "40 seconds behind":
/// whole hours are a time zone, so the minutes past them are told too.
fn offset_words(off: i64) -> String {
    let words = match off.unsigned_abs() {
        s if s < 120 => format!("{s} seconds"),
        s if s < 7200 => format!("{} minutes", s / 60),
        s if s < 172_800 && s % 3600 < 60 => format!("{} hours", s / 3600),
        s if s < 172_800 => format!("{} hours {} minutes", s / 3600, s % 3600 / 60),
        s => format!("{} days", s / 86_400),
    };
    format!("{words} {}", if off >= 0 { "ahead of" } else { "behind" })
}

pub fn auth_error(p: Problem) -> Outcome {
    Outcome::Abort { error: AUTHENTICATION_ERROR, args: Writer::default().word(p as u16).done() }
}

fn call_error(p: CallProblem, which: WhichArg) -> Outcome {
    Outcome::Abort { error: CALL_ERROR, args: Writer::default().word(p as u16).word(which as u16).done() }
}

/// A random conversation key, with odd parity.
fn conversation_key() -> Block {
    crypto::odd_parity(crate::prefix::secret::random::<8>().unwrap_or_else(|_| {
        let t = crate::store::now_unix() as u64;
        t.to_be_bytes()
    }))
}

/// GetStrongCredentials: the package for `initiator`, sealed with their
/// key, holding credentials sealed with `recipient`'s key.
fn strong_credentials(dir: &Directory, initiator: &Name, recipient: &Name, nonce: u32) -> Outcome {
    let i = dir.db.strongly_keyed(initiator);
    let r = dir.db.strongly_keyed(recipient);
    let Some(ikey) = dir.db.strong_key(&i) else {
        dir.counters.refusals.tell(&format!("Strong credentials for {i} to use at {r} were refused: {i} has no strong key."));
        return call_error(CallProblem::StrongKeyDoesNotExist, WhichArg::Initiator);
    };
    let Some(rkey) = dir.db.strong_key(&r) else {
        dir.counters.refusals.tell(&format!("Strong credentials for {i} to use at {r} were refused: {r} has no strong key."));
        return call_error(CallProblem::StrongKeyDoesNotExist, WhichArg::Recipient);
    };
    let ck = conversation_key();
    let mut sc = Writer::default();
    sc.bytes(&ck).long((now(dir) as u32).wrapping_add(CREDENTIALS_LIFE));
    dir.db.distinguished(&i).unwrap_or(i).write(&mut sc);
    let sealed = crypto::cbcc_encrypt(&rkey, &sc.done());
    let mut pkg = Writer::default();
    pkg.word(1).word((sealed.len() / 2) as u16).bytes(&sealed).long(nonce);
    r.write(&mut pkg);
    pkg.bytes(&ck);
    let sealed_pkg = crypto::cbcc_encrypt(&ikey, &pkg.done());
    let mut w = Writer::default();
    w.word((sealed_pkg.len() / 2) as u16).bytes(&sealed_pkg);
    Outcome::Return(w.done())
}

/// A strong conversation this server starts with another service: its
/// credentials, and a verifier for each call.
pub struct Conversation {
    key: [u8; 8],
    /// The credentials as a call carries them.
    credentials: Vec<u8>,
    recipient_host: [u8; 6],
    clock_offset: i64,
    /// The time and ticks of the last verifier.
    last: (u32, u32),
}

impl Conversation {
    /// The conversation of `initiator` with `recipient` (at processor
    /// `host`), made here from the recipient's strong key in this server's
    /// own database as this server's Authentication Service would make it:
    /// how Drongo calls another server of a domain it keeps as itself.
    /// None when the database has no strong key for the recipient.
    pub fn own(db: &crate::chs::Database, initiator: &Name, recipient: &Name, host: [u8; 6], clock_offset: i64) -> Option<Conversation> {
        let rkey = db.strong_key(&db.complete(recipient))?;
        let key = conversation_key();
        let mut sc = Writer::default();
        sc.bytes(&key).long(xerox_now(clock_offset).wrapping_add(CREDENTIALS_LIFE));
        initiator.write(&mut sc);
        let sealed = crypto::cbcc_encrypt(&rkey, &sc.done());
        let mut w = Writer::default();
        w.word(1).word((sealed.len() / 2) as u16).bytes(&sealed);
        Some(Conversation { key, credentials: w.done(), recipient_host: host, clock_offset, last: (0, 0) })
    }

    pub fn credentials(&self) -> &[u8] {
        &self.credentials
    }

    /// The verifier of the next call, as the call carries it: later than
    /// the one before, since a recipient refuses one it has seen
    /// (Services 11.2 AuthInitiatorImpl.11).
    pub fn verifier(&mut self) -> Vec<u8> {
        let now = xerox_now(self.clock_offset);
        self.last = if now > self.last.0 { (now, 0) } else { (self.last.0, self.last.1.wrapping_add(1)) };
        let mut stamp = [0u8; 8];
        stamp[..4].copy_from_slice(&self.last.0.to_be_bytes());
        stamp[4..].copy_from_slice(&self.last.1.to_be_bytes());
        for (s, h) in stamp.iter_mut().zip(self.recipient_host) {
            *s ^= h;
        }
        let mut w = Writer::default();
        w.word(4).bytes(&crypto::ecb_encrypt(&self.key, stamp));
        w.done()
    }
}

fn xerox_now(clock_offset: i64) -> u32 {
    (crate::store::now_unix() + clock_offset + crate::xns::filing::tree::XEROX_EPOCH) as u32
}

/// The credentials and verifier of a single call in a conversation of this
/// server's own ([`Conversation::own`]).
pub fn own_credentials(db: &crate::chs::Database, initiator: &Name, recipient: &Name, host: [u8; 6], clock_offset: i64) -> Option<Vec<u8>> {
    let mut c = Conversation::own(db, initiator, recipient, host, clock_offset)?;
    let verifier = c.verifier();
    Some([c.credentials(), &verifier].concat())
}

/// The Authentication Service's well-known name.
pub fn well_known() -> Name {
    Name::new("Authentication Service", "CHServers", "CHServers")
}

/// The Clearinghouse Service's well-known name: ViewPoint 2.0's Installer
/// asks for strong credentials to it after checking the user's password.
pub fn clearinghouse_well_known() -> Name {
    Name::new("Clearinghouse Service", "CHServers", "CHServers")
}

/// The Mail Service's well-known name.
pub fn mail_well_known() -> Name {
    Name::new("Mail Service", "CHServers", "CHServers")
}

/// Whether `n` is a service's well-known name.
pub fn is_well_known(n: &Name) -> bool {
    [well_known(), clearinghouse_well_known(), mail_well_known()].iter().any(|w| w.same(n))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Strong,
    Simple,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyOp {
    Create,
    Change,
    Delete,
}

impl KeyOp {
    fn from(procedure: u16) -> KeyOp {
        match procedure % 3 {
            0 => KeyOp::Create,
            1 => KeyOp::Change,
            _ => KeyOp::Delete,
        }
    }
}

/// Whether every byte of a DES key has odd parity (DESFace.CheckKeyParity).
pub fn odd_parity(k: &crate::chs::crypto::Block) -> bool {
    k.iter().all(|b| b.count_ones() % 2 == 1)
}

enum KeyValue {
    Strong(Block),
    Simple(u16),
}

/// Create, change or delete a key, with the errors the SDS 14 key store
/// gives (GVDS `KeyStoreImpl.RaiseCallError` turns the Clearinghouse's
/// answer into one; `AuthRemoteProgramImpl.GenerateCallError` numbers it):
/// - Create: an illegal or unknown name is badName, an unknown domain or
///   organization domainForNewKeyUnknown, a key already there
///   strong/simpleKeyAlreadyRegistered; the change is made with the
///   caller's identity, and a refusal for want of rights comes back as
///   other (the key store does not map the Clearinghouse's
///   accessRightsInsufficient).
/// - Delete: the name must be known (else other); the owner or an
///   administrator of its domain may delete it, anyone else gets
///   accessRightsInsufficient [notApplicable] (AuthenticateCallerForDelete).
/// - Change and Delete of a key that is not there:
///   strong/simpleKeyDoesNotExist [initiator].
fn change_key(dir: &Directory, a: &Agent, name: &Name, kind: Key, op: KeyOp, key: Option<KeyValue>) -> Outcome {
    // A strong key whose bytes are not each of odd parity is badKey, before
    // anything the Clearinghouse says (`KeyStoreImpl.CreateStrongKey` and
    // `ChangeStrongKey` call DESFace's CheckKeyParity first; internal code
    // 5 is badKey in `GenerateCallError`).
    if let Some(KeyValue::Strong(k)) = &key {
        if !odd_parity(k) {
            return call_error(CallProblem::BadKey, WhichArg::NotApplicable);
        }
    }
    let n = dir.db.complete(name);
    let who = a.name.clone().unwrap_or_default();
    let has = match kind {
        Key::Strong => dir.db.strong_key(&n).is_some(),
        Key::Simple => dir.db.simple_key(&n).is_some(),
    };
    let missing = match kind {
        Key::Strong => CallProblem::StrongKeyDoesNotExist,
        Key::Simple => CallProblem::SimpleKeyDoesNotExist,
    };
    match op {
        KeyOp::Create => {
            if is_well_known(&n) || crate::chs::check_name(&n, crate::chs::Which::First).is_err() {
                return call_error(CallProblem::BadName, WhichArg::NotApplicable);
            }
            if !dir.db.domain_exists(&n.organization, &n.domain) {
                return call_error(CallProblem::DomainForNewKeyUnknown, WhichArg::NotApplicable);
            }
            if dir.db.distinguished(&n).is_none() {
                return call_error(CallProblem::BadName, WhichArg::NotApplicable);
            }
            // Told to anyone, before their rights (SDS 14 `KeyStoreImpl.CHCreate`).
            if has {
                let p = if kind == Key::Strong { CallProblem::StrongKeyAlreadyRegistered } else { CallProblem::SimpleKeyAlreadyRegistered };
                return call_error(p, WhichArg::NotApplicable);
            }
            if !dir.db.administers(&who, &n.organization, &n.domain) {
                return call_error(CallProblem::Other, WhichArg::NotApplicable);
            }
        }
        KeyOp::Delete => {
            let Some(d) = dir.db.distinguished(&n) else { return call_error(CallProblem::Other, WhichArg::NotApplicable) };
            if !d.same(&who) && !dir.db.administers(&who, &n.organization, &n.domain) {
                return call_error(CallProblem::AccessRightsInsufficient, WhichArg::NotApplicable);
            }
            if !has {
                return call_error(missing, WhichArg::Initiator);
            }
        }
        KeyOp::Change if !has => return call_error(missing, WhichArg::Initiator),
        KeyOp::Change => {}
    }
    let r = match key {
        Some(KeyValue::Strong(k)) => dir.db.set_strong_key(&n, Some(k)),
        Some(KeyValue::Simple(k)) => dir.db.set_simple_key(&n, Some(k)),
        None if kind == Key::Strong => dir.db.set_strong_key(&n, None),
        None => dir.db.set_simple_key(&n, None),
    };
    match r {
        Ok(()) => Outcome::Return(Vec::new()),
        Err(_) => call_error(CallProblem::Other, WhichArg::NotApplicable),
    }
}

fn serve(dir: &Directory, version: u16, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
    Ok(match procedure {
        // The expanding ring broadcast asks every program for procedure 0.
        0 => Outcome::Return(dir.addresses()),
        1 => {
            let initiator = Name::read(r)?;
            let recipient = Name::read(r)?;
            let nonce = r.long()?;
            strong_credentials(dir, &initiator, &recipient, nonce)
        }
        // CheckSimpleCredentials (SDS 14 `AuthServerOpsImpl`): the key
        // store's failure to find a simple key is CallError
        // [simpleKeyDoesNotExist, initiator]; a wrong password is FALSE.
        2 => match Credentials::read(r)? {
            Credentials::Strong { .. } => auth_error(Problem::InappropriateCredentials),
            Credentials::Simple { name, verifier } => {
                let n = dir.db.complete(&name);
                let Some(key) = dir.db.simple_key(&n) else {
                    dir.counters.credentials_refused.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    dir.counters.refusals.tell(&format!("Simple credentials of {n} were checked: {n} has no simple key."));
                    return Ok(call_error(CallProblem::SimpleKeyDoesNotExist, WhichArg::Initiator));
                };
                let ok = verifier == Some(key);
                let counter = if ok { &dir.counters.credentials_accepted } else { &dir.counters.credentials_refused };
                counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let mut results = Writer::default();
                results.bool(ok);
                if version >= 3 {
                    dir.db.distinguished(&n).unwrap_or(n).write(&mut results);
                }
                Outcome::Return(results.done())
            }
        },
        // CreateStrongKey, ChangeStrongKey, DeleteStrongKey; CreateSimpleKey,
        // ChangeSimpleKey, DeleteSimpleKey.
        3..=8 => {
            let (kind, op) = (if procedure <= 5 { Key::Strong } else { Key::Simple }, KeyOp::from(procedure));
            let c = Credentials::read(r)?;
            // Create and Delete, and a strong key's Change, need strong
            // credentials before anything else is looked at
            // (AuthenticateCallerForCreate, ...ForChange, ...ForDelete).
            if matches!(c, Credentials::Simple { .. }) && (op != KeyOp::Change || kind == Key::Strong) {
                return Ok(auth_error(Problem::InappropriateCredentials));
            }
            let a = match check(dir, &c) {
                Ok(a) => a,
                Err(p) => return Ok(auth_error(p)),
            };
            // Change is always of the caller's own key.
            let name = if op == KeyOp::Change { a.name.clone().unwrap_or_default() } else { Name::read(r)? };
            let key = match (op, kind) {
                (KeyOp::Delete, _) => None,
                (_, Key::Strong) => {
                    let sealed = block(&[r.word()?, r.word()?, r.word()?, r.word()?]).ok_or(Malformed)?;
                    let Some(ck) = a.conversation else { return Ok(auth_error(Problem::InappropriateCredentials)) };
                    Some(KeyValue::Strong(crypto::ecb_decrypt(&ck, sealed)))
                }
                (_, Key::Simple) => Some(KeyValue::Simple(r.word()?)),
            };
            change_key(dir, &a, &name, kind, op, key)
        }
        _ => Outcome::Reject(Reject::NoSuchProcedure),
    })
}

pub fn call(dir: &Directory, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if !(VERSIONS.0..=VERSIONS.1).contains(&version) {
        return Outcome::Reject(Reject::NoSuchVersion { low: VERSIONS.0, high: VERSIONS.1 });
    }
    serve(dir, version, procedure, &mut Reader::new(args)).unwrap_or(Outcome::Reject(Reject::InvalidArguments))
}

#[cfg(test)]
mod tests;
