//! A Filing client (Filing 5, or 4 for a server without 5): what Drongo
//! uses to reach a File Service on another server — the Executive's
//! remote directories, and the Clearinghouse's and the Mail Service's
//! backups there.

use super::{simple_credentials, Courier, Endpoint, Error, Reply, Who};
use crate::chs::Name;
use crate::xns::courier::{Reader, Writer};
use crate::xns::filing::attributes::{from_v4, read_sequence, string_value, to_v4, write_sequence, Attribute, NAME, PATHNAME, VERSION};
use crate::xns::idp::Addr;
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
    /// The call was rejected or its answer was not understood.
    Protocol,
}

impl From<Error> for Failure {
    fn from(e: Error) -> Failure {
        Failure::Net(e)
    }
}

impl Failure {
    /// The Services Executive's message for it (ServerCmdsImpl).
    pub fn message(&self) -> &'static str {
        match self {
            Failure::Net(Error::NoAnswer | Error::Detached | Error::Busy) => "Service unavailable.",
            Failure::Net(_) | Failure::Protocol => "Communication error.",
            Failure::Remote { error: 6, problem: 5 } => "File not found.",
            Failure::Remote { error: 6, .. } => "Access rights insufficient.",
            Failure::Remote { error: 7, .. } => "Invalid name and password.",
            Failure::Remote { error: 9, problem: 2 } => "A directory is required for that operation.",
            Failure::Remote { error: 10, .. } => "A file by that name already exists in the directory.",
            Failure::Remote { error: 11, .. } => "Service unavailable or unknown.",
            Failure::Remote { error: 13, .. } => "Insufficient space.",
            Failure::Remote { .. } => "Unexpected problem.",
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
    /// The session as calls carry it: token and verifier.
    session: Vec<u8>,
}

fn answer(r: Reply) -> Result<(Vec<u8>, Option<Vec<u8>>)> {
    match r {
        Reply::Return { results, bulk } => Ok((results, bulk)),
        Reply::Abort { error, args } => Err(Failure::Remote { error, problem: Reader::new(&args).word().unwrap_or(0) }),
        Reply::Reject { .. } => Err(Failure::Protocol),
    }
}

impl Filing {
    /// Log on to the File Service `service` at `at` as `who`.
    pub fn logon(ep: &Arc<Endpoint>, at: Addr, service: &Name, who: Option<&Who>) -> Result<Filing> {
        let mut credentials = Writer::default();
        simple_credentials(&mut credentials, who);
        Self::logon_with(ep, at, service, &credentials.done())
    }

    /// Log on with `credentials` and their verifier, as a call carries
    /// them.
    pub fn logon_with(ep: &Arc<Endpoint>, at: Addr, service: &Name, credentials: &[u8]) -> Result<Filing> {
        let mut courier = Courier::open(ep, at)?;
        let mut args = Writer::default();
        service.write(&mut args);
        let args = args.bytes(credentials).done();
        for version in [5, 4] {
            match courier.call(PROGRAM, version, 0, &args, None)? {
                Reply::Reject { reason: 1, .. } => continue,
                r => {
                    let (session, _) = answer(r)?;
                    return Ok(Filing { courier, version, session });
                }
            }
        }
        Err(Failure::Protocol)
    }

    fn call(&mut self, procedure: u16, args: &mut Writer, source: Option<&[u8]>) -> Result<(Vec<u8>, Option<Vec<u8>>)> {
        args.bytes(&self.session);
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
        let got = read_sequence(&mut Reader::new(&results)).map_err(|_| Failure::Protocol)?;
        Ok(if self.version == 4 { got.into_iter().map(from_v4).collect() } else { got })
    }

    /// Change `attributes` (as Filing 5 has them) of an open file.
    pub fn change(&mut self, file: Handle, attributes: Vec<Attribute>) -> Result<()> {
        let given: Vec<Attribute> = if self.version == 4 { attributes.into_iter().map(to_v4).collect() } else { attributes };
        let mut w = Writer::default();
        w.long(file);
        write_sequence(&mut w, &given);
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
        let bulk = bulk.unwrap_or_default();
        let mut r = Reader::new(&bulk);
        let mut all = Vec::new();
        for _ in 0..MAX_SEGMENTS {
            let last = r.word().map_err(|_| Failure::Protocol)? == 1;
            let n = r.word().map_err(|_| Failure::Protocol)?;
            for _ in 0..n {
                all.push(read_sequence(&mut r).map_err(|_| Failure::Protocol)?);
            }
            if last {
                return Ok(all);
            }
        }
        Err(Failure::Protocol)
    }

    /// A file's content.
    pub fn retrieve(&mut self, file: Handle) -> Result<Vec<u8>> {
        let (_, bulk) = self.call(13, Writer::default().long(file).word(1), None)?;
        Ok(bulk.unwrap_or_default())
    }

    /// A file with everything in it, serialized (Serialize).
    pub fn serialize(&mut self, file: Handle) -> Result<Vec<u8>> {
        let (_, bulk) = self.call(15, Writer::default().long(file).word(1), None)?;
        Ok(bulk.unwrap_or_default())
    }

    /// Make a serialized file in `dir` (Deserialize).
    pub fn deserialize(&mut self, dir: Handle, attributes: &[Attribute], data: &[u8]) -> Result<Handle> {
        let mut w = Writer::default();
        w.long(dir);
        write_sequence(&mut w, attributes);
        w.word(0).word(1);
        let (results, _) = self.call(16, &mut w, Some(data))?;
        Self::handle(&results)
    }

    /// Store `data` as a new file in `dir` with `attributes`.
    pub fn store(&mut self, dir: Handle, attributes: &[Attribute], data: &[u8]) -> Result<Handle> {
        let mut w = Writer::default();
        w.long(dir);
        write_sequence(&mut w, attributes);
        w.word(0).word(1);
        let (results, _) = self.call(12, &mut w, Some(data))?;
        Self::handle(&results)
    }

    pub fn logoff(mut self) {
        let _ = self.call(1, &mut Writer::default(), None);
        self.courier.close();
    }
}
