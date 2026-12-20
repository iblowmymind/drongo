//! The Authentication service, program 14 (XSIS 098404; Authentication2.cr):
//! simple credentials (a name, and a hashed password as the verifier) and
//! strong credentials (DES: a conversation key and the initiator's name,
//! sealed with the recipient's strong key, each call's verifier a time
//! stamp sealed with the conversation key), and the keys themselves, kept
//! in the Clearinghouse database.
//!
//! Versions 1 to 3 are answered alike: version 1 defines the types only,
//! and the procedures did not change.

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
    password.chars().fold(0u16, |h, c| {
        let c = c.to_ascii_lowercase() as u32 & 0xffff;
        ((u32::from(h) << 16 | c) % 65357) as u16
    })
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
    /// client's time plus one, sealed again with the conversation key
    /// (SDS FS_Logon); None for simple credentials.
    pub fn reply_verifier(&self, dir: &Directory) -> Option<Vec<u16>> {
        let (ck, mut stamp) = (self.conversation?, self.stamp?);
        let at = u32::from_be_bytes([stamp[0], stamp[1], stamp[2], stamp[3]]).wrapping_add(1);
        stamp[..4].copy_from_slice(&at.to_be_bytes());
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

/// The server's clock in XNS time (seconds since 1901).
fn now(dir: &Directory) -> i64 {
    crate::store::now_unix() + dir.clock_offset + crate::xns::filing::tree::XEROX_EPOCH
}

/// Check credentials: who is calling, or why not.
pub fn check(dir: &Directory, c: &Credentials) -> Result<Agent, Problem> {
    check_for(dir, c, &dir.server, Freshness::Around(VERIFIER_WINDOW))
}

/// Check credentials meant for `recipient` (strong ones are sealed with
/// its key): a volume is a file service of its own.
pub fn check_for(dir: &Directory, c: &Credentials, recipient: &Name, fresh: Freshness) -> Result<Agent, Problem> {
    let r = check_credentials(dir, c, recipient, fresh);
    let counter = if r.is_ok() { &dir.counters.credentials_accepted } else { &dir.counters.credentials_refused };
    counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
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
            let expires = r.long().map_err(|_| Problem::CredentialsInvalid)?;
            let initiator = Name::read(&mut r).map_err(|_| Problem::CredentialsInvalid)?;
            let t = now(dir);
            if i64::from(expires) < t {
                return Err(Problem::CredentialsExpired);
            }
            let v = block(verifier.get(..4).ok_or(Problem::VerifierInvalid)?).ok_or(Problem::VerifierInvalid)?;
            let mut stamp = crypto::ecb_decrypt(&conversation, v);
            for (s, p) in stamp.iter_mut().zip(dir.address.host) {
                *s ^= p;
            }
            let at = u32::from_be_bytes([stamp[0], stamp[1], stamp[2], stamp[3]]);
            let off = i64::from(at) - t;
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
    let i = dir.db.complete(initiator);
    let r = dir.db.complete(recipient);
    let Some(ikey) = dir.db.strong_key(&i) else { return call_error(CallProblem::StrongKeyDoesNotExist, WhichArg::Initiator) };
    let rkey = if r.same(&dir.server) || is_well_known(&r) { dir.db.strong_key(&dir.server) } else { dir.db.strong_key(&r) };
    let Some(rkey) = rkey else { return call_error(CallProblem::StrongKeyDoesNotExist, WhichArg::Recipient) };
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

/// Whether `n` is a service's well-known name, which this server answers
/// for with its own key.
pub fn is_well_known(n: &Name) -> bool {
    [well_known(), clearinghouse_well_known(), mail_well_known()].iter().any(|w| w.same(n))
}

/// Whether `agent` may manage `name`'s keys: the owner (when `owner_may`)
/// or an administrator of its domain.
fn may_manage(dir: &Directory, agent: &Agent, name: &Name, owner_may: bool) -> bool {
    let Some(who) = &agent.name else { return false };
    let n = dir.db.complete(name);
    (owner_may && dir.db.distinguished(&n).is_some_and(|d| d.same(who))) || dir.db.administers(who, &n.organization, &n.domain)
}

fn serve(dir: &Directory, procedure: u16, r: &mut Reader) -> Result<Outcome, Malformed> {
    // Procedures past 2 start with the caller's credentials.
    let agent = |r: &mut Reader| -> Result<Result<Agent, Outcome>, Malformed> { Ok(check(dir, &Credentials::read(r)?).map_err(auth_error)) };
    let denied = || call_error(CallProblem::AccessRightsInsufficient, WhichArg::Client);
    let done = || Outcome::Return(Vec::new());
    Ok(match procedure {
        // The expanding ring broadcast asks every program for procedure 0.
        0 => Outcome::Return(dir.addresses()),
        1 => {
            let initiator = Name::read(r)?;
            let recipient = Name::read(r)?;
            let nonce = r.long()?;
            strong_credentials(dir, &initiator, &recipient, nonce)
        }
        2 => match Credentials::read(r)? {
            Credentials::Strong { .. } => auth_error(Problem::InappropriateCredentials),
            c @ Credentials::Simple { .. } => match check(dir, &c) {
                Ok(_) => Outcome::Return(Writer::default().bool(true).done()),
                Err(p) => auth_error(p),
            },
        },
        // CreateStrongKey, ChangeStrongKey, DeleteStrongKey.
        3..=5 => {
            let a = match agent(r)? {
                Ok(a) => a,
                Err(e) => return Ok(e),
            };
            let name = if procedure == 4 { a.name.clone().unwrap_or_default() } else { Name::read(r)? };
            if !may_manage(dir, &a, &name, procedure != 3) {
                return Ok(denied());
            }
            let key = if procedure == 5 {
                None
            } else {
                let sealed = block(&[r.word()?, r.word()?, r.word()?, r.word()?]).ok_or(Malformed)?;
                // Sent sealed with the conversation key: strong credentials only.
                let Some(ck) = a.conversation else { return Ok(auth_error(Problem::InappropriateCredentials)) };
                Some(crypto::ecb_decrypt(&ck, sealed))
            };
            if procedure == 3 && dir.db.strong_key(&name).is_some() {
                return Ok(call_error(CallProblem::StrongKeyAlreadyRegistered, WhichArg::NotApplicable));
            }
            if procedure == 5 && dir.db.strong_key(&name).is_none() {
                return Ok(call_error(CallProblem::StrongKeyDoesNotExist, WhichArg::NotApplicable));
            }
            match dir.db.set_strong_key(&name, key) {
                Ok(()) => done(),
                Err(_) => call_error(CallProblem::BadName, WhichArg::NotApplicable),
            }
        }
        // CreateSimpleKey, ChangeSimpleKey, DeleteSimpleKey.
        6..=8 => {
            let a = match agent(r)? {
                Ok(a) => a,
                Err(e) => return Ok(e),
            };
            let name = if procedure == 7 { a.name.clone().unwrap_or_default() } else { Name::read(r)? };
            if !may_manage(dir, &a, &name, procedure != 6) {
                return Ok(denied());
            }
            let key = if procedure == 8 { None } else { Some(r.word()?) };
            if procedure == 6 && dir.db.simple_key(&name).is_some() {
                return Ok(call_error(CallProblem::SimpleKeyAlreadyRegistered, WhichArg::NotApplicable));
            }
            if procedure == 8 && dir.db.simple_key(&name).is_none() {
                return Ok(call_error(CallProblem::SimpleKeyDoesNotExist, WhichArg::NotApplicable));
            }
            match dir.db.set_simple_key(&name, key) {
                Ok(()) => done(),
                Err(_) => call_error(CallProblem::BadName, WhichArg::NotApplicable),
            }
        }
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
mod tests;
