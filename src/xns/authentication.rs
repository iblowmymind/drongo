//! The Authentication service, program 14 version 2 (XSIS 098404;
//! Authentication2.cr): simple credentials, a user's three-part name with
//! a hashed password as the verifier. Strong (DES) credentials are not
//! offered: the directory says so in every authenticationLevel property.

use super::clearinghouse::{Directory, Name};
use super::courier::{Malformed, Outcome, Reader, Reject, Writer};

pub const PROGRAM: u32 = 14;
pub const VERSION: u16 = 2;

/// Remote errors.
const CALL_ERROR: u16 = 1;
const AUTHENTICATION_ERROR: u16 = 2;
/// Authentication.Problem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    CredentialsInvalid = 0,
    VerifierInvalid = 1,
}
/// CallProblem accessRightsInsufficient and strongKeyDoesNotExist; Which
/// notApplicable and initiator.
const ACCESS_RIGHTS_INSUFFICIENT: u16 = 1;
const STRONG_KEY_DOES_NOT_EXIST: u16 = 3;
const NOT_APPLICABLE: u16 = 0;
const INITIATOR: u16 = 1;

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
    Strong,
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
            0 => {
                let bytes: Vec<u8> = value.iter().flat_map(|w| w.to_be_bytes()).collect();
                Ok(Credentials::Simple { name: Name::read(&mut Reader::new(&bytes))?, verifier: verifier.first().copied() })
            }
            1 => Ok(Credentials::Strong),
            _ => Err(Malformed),
        }
    }
}

/// Check simple credentials: Ok for a known user with the right password,
/// and for nobody (an empty name).
pub fn check(dir: &Directory, c: &Credentials) -> Result<(), Problem> {
    match c {
        Credentials::Strong => Ok(()),
        Credentials::Simple { name, .. } if name.object.is_empty() => Ok(()),
        Credentials::Simple { name, verifier } => match dir.password(name) {
            None => Err(Problem::CredentialsInvalid),
            Some(p) if Some(hash(p)) == *verifier => Ok(()),
            Some(_) => Err(Problem::VerifierInvalid),
        },
    }
}

pub fn auth_error(p: Problem) -> Outcome {
    Outcome::Abort { error: AUTHENTICATION_ERROR, args: Writer::default().word(p as u16).done() }
}

pub fn call(dir: &Directory, version: u16, procedure: u16, args: &[u8]) -> Outcome {
    if version != VERSION {
        return Outcome::Reject(Reject::NoSuchVersion { low: VERSION, high: VERSION });
    }
    let mut r = Reader::new(args);
    match procedure {
        // The expanding ring broadcast asks every program for procedure 0.
        0 => Outcome::Return(dir.addresses()),
        1 => Outcome::Abort { error: CALL_ERROR, args: Writer::default().word(STRONG_KEY_DOES_NOT_EXIST).word(INITIATOR).done() },
        2 => match Credentials::read(&mut r) {
            Err(Malformed) => Outcome::Reject(Reject::InvalidArguments),
            Ok(Credentials::Strong) => auth_error(Problem::CredentialsInvalid),
            Ok(c @ Credentials::Simple { .. }) => match check(dir, &c) {
                Ok(()) => Outcome::Return(Writer::default().bool(true).done()),
                Err(p) => auth_error(p),
            },
        },
        3..=8 => Outcome::Abort { error: CALL_ERROR, args: Writer::default().word(ACCESS_RIGHTS_INSUFFICIENT).word(NOT_APPLICABLE).done() },
        _ => Outcome::Reject(Reject::NoSuchProcedure),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_simple_key_folds_case_and_takes_the_remainder_mod_65357() {
        assert_eq!(hash(""), 0);
        assert_eq!(hash("a"), 97);
        assert_eq!(hash("A"), 97);
        // ("a" << 16 | 'b') mod 65357 = 6357058 mod 65357.
        assert_eq!(u32::from(hash("ab")), (97u32 << 16 | 98) % 65357);
    }
}
