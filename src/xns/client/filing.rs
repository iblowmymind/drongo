//! A Filing client (Filing 5, or 4 for a server without 5): what Drongo
//! uses to reach a File Service on another server — the Executive's
//! remote directories, and the Clearinghouse's and the Mail Service's
//! backups there.

use super::{Courier, Endpoint, Error, Reply, Who};
use crate::chs::Name;
use crate::xns::authentication::Conversation;
use crate::xns::courier::{Reader, Writer};
use crate::xns::filing::attributes::{from_v4, read_sequence, string_value, to_v4, write_sequence, Attribute, NAME, PATHNAME, VERSION};
use crate::xns::filing::serial::for_filing_4;
use crate::xns::idp::Addr;
use crate::xns::spool::Spool;
use std::sync::Arc;

pub const PROGRAM: u32 = 10;
/// The most segments of one listing read: an SDS server sends each file
/// in a segment of its own.
const MAX_SEGMENTS: usize = 100_000;

/// Why a Filing call failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The connection failed.
    Net(Error),
    /// A Filing error: its number and its problem.
    Remote { error: u16, problem: u16 },
    /// The call was refused before it began.
    Refused(Refusal),
    /// The answer was not understood.
    Protocol,
}

/// Courier's reasons to refuse a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The program is not there, or not in a version asked for.
    NoSuchProgram,
    NoSuchProcedure,
    InvalidArguments,
}

impl From<Error> for Failure {
    fn from(e: Error) -> Failure {
        Failure::Net(e)
    }
}

/// The message for what has none of its own.
const UNEXPECTED: &str = "Unexpected system error";

impl Failure {
    /// The Services Executive's message for it (Services 11.2
    /// `MsgOpsBImpl` for a Filing error, `MsgOpsCImpl` for Courier's). Real
    /// Services puts the error's name in its program after "Unexpected
    /// system error".
    pub fn message(&self) -> &'static str {
        match self {
            Failure::Net(Error::Detached) => "Problem with communication medium.",
            Failure::Net(Error::NoAnswer | Error::Lost) => "Server not responding.",
            Failure::Net(Error::Busy) => "Server is busy.",
            Failure::Refused(Refusal::NoSuchProgram) => "Configuration problem with server being accessed (program not available).",
            Failure::Refused(Refusal::NoSuchProcedure) => "Configuration problem with server being accessed (procedure not available).",
            Failure::Remote { error: 6, problem } => match problem {
                0 => "Access rights insufficient.",
                1 => "Access rights indeterminate.",
                3 => "File damaged.",
                4 | 6 => "File in use.",
                5 => "File not found.",
                7 => "That operation is illegal for remote files.",
                _ => UNEXPECTED,
            },
            // The verifier's faults and old credentials end the session,
            // which has no message.
            Failure::Remote { error: 7, problem } => match problem {
                0 => "Invalid name and password.",
                1..=4 => UNEXPECTED,
                _ => "Unexpected authentication problem.",
            },
            Failure::Remote { error: 8, problem } => match problem {
                0 | 1 | 3 | 12 => "Server not responding.",
                2 => "Problem with communication medium.",
                4 | 5 => "Server is busy.",
                6 => "Configuration problem with server being accessed (Courier not available).",
                7 => "Configuration problem with server being accessed (program not available).",
                8 => "Configuration problem with server being accessed (procedure not available).",
                9 => "Configuration problem with server being accessed (incompatible protocol).",
                _ => UNEXPECTED,
            },
            Failure::Remote { error: 9, problem: 1 } => "No file was specified.",
            Failure::Remote { error: 9, problem: 2 } => "A directory is required for that operation.",
            Failure::Remote { error: 10, problem: 1 } => "A file by that name already exists in the directory.",
            Failure::Remote { error: 10, problem: 2 } => "That file may not be inserted into the specified directory.",
            Failure::Remote { error: 11, problem } => match problem {
                0 => "Cannot reach Authentication Service.",
                1 => "Service is busy.",
                2 => "Service unavailable.",
                4 => "Service unavailable or unknown.",
                _ => UNEXPECTED,
            },
            Failure::Remote { error: 13, problem: 0 } => "Page allocation exceeded.",
            Failure::Remote { error: 13, problem: 2 } => "Volume full.",
            Failure::Remote { error: 14, problem: 0 } => "Transfer aborted.",
            Failure::Remote { error: 14, problem: 1 } => "File damaged.",
            Failure::Net(Error::Protocol(_) | Error::TooLong | Error::Unreadable | Error::Unwritable(_)) | Failure::Refused(Refusal::InvalidArguments) | Failure::Remote { .. } | Failure::Protocol => UNEXPECTED,
        }
    }
}

pub type Result<T> = std::result::Result<T, Failure>;

/// A file handle; 0 is the null handle (the root).
pub type Handle = u32;

/// A Filing session on another server.
pub struct Filing {
    courier: Courier,
    version: u16,
    /// The session's token.
    token: [u8; TOKEN],
    identity: Identity,
}

/// The bytes of a session's token.
const TOKEN: usize = 4;

/// Who a session's calls are from.  Each call carries the caller's own
/// verifier beside the session's token: Services 11.2 checks it against
/// the credentials of Logon on every call (NSFileCourierServerImpl
/// CheckSessionAndVerifier), and an SDS server looks at the token alone.
pub enum Identity {
    /// Simple credentials; None is nobody.
    Simple(Option<Who>),
    Strong(Box<Conversation>),
}

impl Identity {
    /// The credentials Logon carries, without their verifier.
    fn credentials(&self) -> Vec<u8> {
        match self {
            Identity::Simple(who) => {
                let mut w = Writer::default();
                super::simple_claim(&mut w, who.as_ref());
                w.done()
            }
            Identity::Strong(c) => c.credentials().to_vec(),
        }
    }

    /// The verifier of the next call.
    fn verifier(&mut self) -> Vec<u8> {
        match self {
            Identity::Simple(who) => {
                let mut w = Writer::default();
                super::simple_verifier(&mut w, who.as_ref());
                w.done()
            }
            Identity::Strong(c) => c.verifier(),
        }
    }
}

fn answer(r: Reply) -> Result<(Vec<u8>, Option<Vec<u8>>)> {
    match r {
        Reply::Return { results, bulk } => Ok((results, bulk)),
        Reply::Abort { error, args } => Err(Failure::Remote { error, problem: Reader::new(&args).word().unwrap_or(0) }),
        Reply::Reject { reason, .. } => Err(match reason {
            0 | 1 => Failure::Refused(Refusal::NoSuchProgram),
            2 => Failure::Refused(Refusal::NoSuchProcedure),
            3 => Failure::Refused(Refusal::InvalidArguments),
            _ => Failure::Protocol,
        }),
    }
}

/// Attributes as calls of `version` carry them: a Filing 4 server counts
/// stored sizes in pages and has access lists of its own form.
fn write_attributes(w: &mut Writer, version: u16, attributes: &[Attribute]) {
    if version == 4 {
        let theirs: Vec<Attribute> = attributes.iter().cloned().map(to_v4).collect();
        write_sequence(w, &theirs);
    } else {
        write_sequence(w, attributes);
    }
}

/// Attributes from a server of `version`, as Filing 5 has them.
fn read_attributes(r: &mut Reader, version: u16) -> Result<Vec<Attribute>> {
    let got = read_sequence(r).map_err(|_| Failure::Protocol)?;
    Ok(if version == 4 { got.into_iter().map(from_v4).collect() } else { got })
}

/// The files of a listing: segments of attribute sequences, the last one
/// marked.
fn read_listing(bulk: &[u8], version: u16) -> Result<Vec<Vec<Attribute>>> {
    let mut r = Reader::new(bulk);
    let mut all = Vec::new();
    for _ in 0..MAX_SEGMENTS {
        let last = match r.word() {
            Ok(0) => false,
            Ok(1) => true,
            _ => return Err(Failure::Protocol),
        };
        let n = r.word().map_err(|_| Failure::Protocol)?;
        for _ in 0..n {
            all.push(read_attributes(&mut r, version)?);
        }
        if last {
            return Ok(all);
        }
    }
    Err(Failure::Protocol)
}

impl Filing {
    /// Log on to the File Service `service` at `at`.
    pub fn logon(ep: &Arc<Endpoint>, at: Addr, service: &Name, mut identity: Identity) -> Result<Filing> {
        let mut courier = Courier::open(ep, at)?;
        for version in [5, 4] {
            let mut args = Writer::default();
            service.write(&mut args);
            let args = args.bytes(&identity.credentials()).bytes(&identity.verifier()).done();
            match courier.call(PROGRAM, version, 0, &args, None)? {
                Reply::Reject { reason: 1, .. } => continue,
                r => {
                    let (session, _) = answer(r)?;
                    let token = session.first_chunk().copied().ok_or(Failure::Protocol)?;
                    return Ok(Filing { courier, version, token, identity });
                }
            }
        }
        Err(Failure::Protocol)
    }

    /// The session as the next call carries it: the token, and the
    /// caller's own verifier.
    pub(super) fn session(&mut self) -> Vec<u8> {
        [&self.token[..], &self.identity.verifier()].concat()
    }

    fn call(&mut self, procedure: u16, args: &mut Writer, source: Option<&[u8]>) -> Result<(Vec<u8>, Option<Vec<u8>>)> {
        let session = self.session();
        args.bytes(&session);
        let r = self.courier.call(PROGRAM, self.version, procedure, &args.done(), source)?;
        answer(r)
    }

    fn handle(results: &[u8]) -> Result<Handle> {
        Reader::new(results).long().map_err(|_| Failure::Protocol)
    }

    /// Open the file at `pathname` (from the root).
    pub fn open(&mut self, pathname: &str) -> Result<Handle> {
        let mut w = Writer::default();
        write_sequence(&mut w, &[Attribute { kind: PATHNAME, value: string_value(pathname.as_bytes()) }]);
        w.long(0).word(0);
        let (results, _) = self.call(2, &mut w, None)?;
        Self::handle(&results)
    }

    /// Open version `version` of the file `name` in `dir`.
    pub fn open_in(&mut self, dir: Handle, name: &str, version: u16) -> Result<Handle> {
        let mut w = Writer::default();
        write_sequence(&mut w, &[Attribute { kind: NAME, value: string_value(name.as_bytes()) }, Attribute { kind: VERSION, value: vec![version] }]);
        w.long(dir).word(0);
        let (results, _) = self.call(2, &mut w, None)?;
        Self::handle(&results)
    }

    pub fn close(&mut self, file: Handle) -> Result<()> {
        self.call(3, Writer::default().long(file), None).map(|_| ())
    }

    /// The attributes `types` of an open file, as Filing 5 has them.
    pub fn attributes(&mut self, file: Handle, types: &[u32]) -> Result<Vec<Attribute>> {
        let mut w = Writer::default();
        w.long(file).word(types.len() as u16);
        for &t in types {
            w.long(t);
        }
        let (results, _) = self.call(8, &mut w, None)?;
        read_attributes(&mut Reader::new(&results), self.version)
    }

    /// Change `attributes` (as Filing 5 has them) of an open file.
    pub fn change(&mut self, file: Handle, attributes: Vec<Attribute>) -> Result<()> {
        let mut w = Writer::default();
        w.long(file);
        write_attributes(&mut w, self.version, &attributes);
        self.call(9, &mut w, None).map(|_| ())
    }

    pub fn delete(&mut self, file: Handle) -> Result<()> {
        self.call(5, Writer::default().long(file), None).map(|_| ())
    }

    /// The children of `dir`, each with the attributes `types`.
    pub fn list(&mut self, dir: Handle, types: &[u32]) -> Result<Vec<Vec<Attribute>>> {
        let mut w = Writer::default();
        w.long(dir).word(types.len() as u16);
        for &t in types {
            w.long(t);
        }
        // No scope (the directory's children, in its order); immediate sink.
        w.word(0).word(1);
        let (_, bulk) = self.call(18, &mut w, None)?;
        read_listing(&bulk.unwrap_or_default(), self.version)
    }

    /// A file's content.
    pub fn retrieve(&mut self, file: Handle) -> Result<Vec<u8>> {
        let (_, bulk) = self.call(13, Writer::default().long(file).word(1), None)?;
        Ok(bulk.unwrap_or_default())
    }

    /// A file's content, written to `to` as it comes.
    pub fn retrieve_to(&mut self, file: Handle, to: &mut Spool) -> Result<()> {
        let args = Writer::default().long(file).word(1).bytes(&self.session()).done();
        let r = self.courier.call_into(PROGRAM, self.version, 13, &args, to)?;
        answer(r).map(|_| ())
    }

    /// A file with everything in it, serialized (Serialize).
    pub fn serialize(&mut self, file: Handle) -> Result<Vec<u8>> {
        let (_, bulk) = self.call(15, Writer::default().long(file).word(1), None)?;
        Ok(bulk.unwrap_or_default())
    }

    /// Make a serialized file in `dir` (Deserialize): a Filing 4 server
    /// gets it in version 2.
    pub fn deserialize(&mut self, dir: Handle, attributes: &[Attribute], data: &[u8]) -> Result<Handle> {
        let mut w = Writer::default();
        w.long(dir);
        write_attributes(&mut w, self.version, attributes);
        w.word(0).word(1);
        let old = if self.version == 4 { Some(for_filing_4(data).ok_or(Failure::Protocol)?) } else { None };
        let (results, _) = self.call(16, &mut w, Some(old.as_deref().unwrap_or(data)))?;
        Self::handle(&results)
    }

    /// Store `data` as a new file in `dir` with `attributes`.
    pub fn store(&mut self, dir: Handle, attributes: &[Attribute], data: &[u8]) -> Result<Handle> {
        let mut w = Writer::default();
        w.long(dir);
        write_attributes(&mut w, self.version, attributes);
        w.word(0).word(1);
        let (results, _) = self.call(12, &mut w, Some(data))?;
        Self::handle(&results)
    }

    /// Put `data` in place of a file's content (Replace).
    pub fn replace(&mut self, file: Handle, data: &[u8]) -> Result<()> {
        let mut w = Writer::default();
        w.long(file);
        write_attributes(&mut w, self.version, &[]);
        w.word(1);
        self.call(14, &mut w, Some(data)).map(|_| ())
    }

    pub fn logoff(mut self) {
        let _ = self.call(1, &mut Writer::default(), None);
        self.courier.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xns::filing::attributes::{long_value, STORED_SIZE};

    #[test]
    fn a_failure_is_told_in_the_words_of_services_for_its_error_and_problem() {
        let said = |error, problem| Failure::Remote { error, problem }.message();
        assert_eq!(said(6, 4), "File in use.");
        assert_eq!(said(6, 1), "Access rights indeterminate.");
        assert_eq!(said(7, 0), "Invalid name and password.");
        assert_eq!(said(7, 2), "Unexpected system error", "an expired verifier ends the session");
        assert_eq!(said(8, 5), "Server is busy.");
        assert_eq!(said(9, 1), "No file was specified.");
        assert_eq!(said(10, 2), "That file may not be inserted into the specified directory.");
        assert_eq!(said(11, 1), "Service is busy.");
        assert_eq!(said(13, 0), "Page allocation exceeded.");
        assert_eq!(said(13, 2), "Volume full.");
        assert_eq!(said(14, 1), "File damaged.");
        assert_eq!(said(15, 0), "Unexpected system error");
        let refused = |reason| answer(Reply::Reject { reason, args: Vec::new() }).unwrap_err().message();
        assert_eq!(refused(1), "Configuration problem with server being accessed (program not available).");
        assert_eq!(refused(2), "Configuration problem with server being accessed (procedure not available).");
        assert_eq!(Failure::Net(Error::Lost).message(), "Server not responding.");
    }

    #[test]
    fn a_filing_4_servers_stored_sizes_are_pages_in_listings_and_in_what_it_is_given() {
        let size = |n: u32| vec![Attribute { kind: STORED_SIZE, value: long_value(n) }];
        let mut w = Writer::default();
        w.word(1).word(1);
        write_sequence(&mut w, &size(3));
        let bulk = w.done();
        assert_eq!(read_listing(&bulk, 4), Ok(vec![size(1536)]));
        assert_eq!(read_listing(&bulk, 5), Ok(vec![size(3)]));
        let sent = |version| {
            let mut w = Writer::default();
            write_attributes(&mut w, version, &size(1025));
            read_sequence(&mut Reader::new(&w.done())).ok()
        };
        assert_eq!((sent(4), sent(5)), (Some(size(3)), Some(size(1025))));
    }

    #[test]
    fn a_listing_cut_short_is_refused() {
        assert_eq!(read_listing(&[0, 0, 0, 0], 5), Err(Failure::Protocol));
        assert_eq!(read_listing(&[0, 1, 0, 2, 0, 0], 5), Err(Failure::Protocol));
        assert_eq!(read_listing(&[0, 2, 0, 0, 0, 1, 0, 0], 5), Err(Failure::Protocol), "neither a next nor a last segment");
    }
}
