//! What PCs say to the PC File Service: the core dialect of the IBM PC
//! Network Program 1.0 (Server Message Blocks), as Services 11.0
//! `PCProtocolMessageServerAImpl` and `BImpl` read and answer it.  Numbers
//! are in the PC's byte order, unlike all else on the network.

/// The dialect the service speaks.
const DIALECT: &[u8] = b"PC NETWORK PROGRAM 1.0";
const HEADER: usize = 32;
/// The longest path a request may name.
const MAX_PATH: usize = 128;
/// The most bytes one read or write may move.
const MAX_MOVED: u16 = 65_534;
/// A message no longer than this is all a PC may send.
pub const MAX_MESSAGE: usize = HEADER + 3 + 2 * 255 + 65_535;
/// The largest message a PC is told to send.
const MAX_BUFFER: u16 = 0x4000;
pub const ENTRY: usize = 43;
/// The most bytes of entries one search may ask for.
const MAX_FOUND: usize = 16_384;

/// A file's attributes as DOS has them.
pub mod attributes {
    pub const READ_ONLY: u8 = 1;
    pub const HIDDEN: u8 = 2;
    pub const SYSTEM: u8 = 4;
    pub const VOLUME: u8 = 8;
    pub const DIRECTORY: u8 = 16;
    pub const ARCHIVE: u8 = 32;
}

/// Why a request fails, as the PC is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fail {
    NotFound,
    BadPath,
    /// The file, or the PC's way of opening it, does not allow that.
    AccessDenied,
    BadHandle,
    NoMoreFiles,
    /// Somebody has the file open in a way that does not allow that.
    Sharing,
    /// Somebody has locked those bytes.
    Locked,
    /// The same, for a file opened in the compatible mode.
    LockedCompatible,
    Exists,
    CannotMake,
    BadPassword,
    /// The net share does not allow that.
    NotAllowed,
    BadTree,
    NoSuchShare,
    /// The net share is no longer offered, or is of another kind.
    BadDevice,
    /// What failed has no name of its own.
    Other,
    DiskFull,
}

impl Fail {
    /// The error class and code.
    fn code(self) -> (u8, u16) {
        match self {
            Fail::NotFound => (1, 2),
            Fail::BadPath => (1, 3),
            Fail::AccessDenied => (1, 5),
            Fail::BadHandle => (1, 6),
            Fail::NoMoreFiles => (1, 18),
            Fail::Sharing => (1, 32),
            Fail::Locked => (1, 33),
            Fail::Exists => (1, 80),
            Fail::CannotMake => (1, 82),
            Fail::Other => (2, 1),
            Fail::BadPassword => (2, 2),
            Fail::NotAllowed => (2, 4),
            Fail::BadTree => (2, 5),
            Fail::NoSuchShare => (2, 6),
            Fail::BadDevice => (2, 7),
            Fail::DiskFull => (3, 28),
            Fail::LockedCompatible => (3, 33),
        }
    }
}

/// What a file is opened for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
    Both,
}

impl Access {
    pub fn reads(self) -> bool {
        self != Access::Write
    }

    pub fn writes(self) -> bool {
        self != Access::Read
    }
}

/// What others may do with a file while it is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sharing {
    /// As before DOS had sharing: many readers, or one PC.
    Compatible,
    DenyAll,
    DenyWrite,
    DenyRead,
    DenyNone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Of(Access, Sharing),
    /// Through a file control block: whatever the file allows.
    ControlBlock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Creation {
    /// In place of what is there.
    Over,
    /// Under a name of the service's making, in a directory.
    Temporary,
    /// Only if there is none.
    New,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    Start,
    Here,
    End,
}

/// Where a search goes on: what the last entry it was given began with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resume {
    /// The pattern, eight characters and three.
    pub pattern: [u8; 11],
    pub attributes: u8,
    pub index: u16,
    pub search: u16,
    /// The PC's own.
    pub client: [u8; 5],
}

impl Resume {
    pub const LENGTH: usize = 21;

    fn read(b: &[u8; 21]) -> Resume {
        let word = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        let (mut pattern, mut client) = ([0; 11], [0; 5]);
        pattern.copy_from_slice(&b[1..12]);
        client[..4].copy_from_slice(&b[17..]);
        client[4] = b[0];
        Resume { pattern, attributes: b[12], index: word(13), search: word(15), client }
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.push(self.client[4]);
        out.extend(self.pattern);
        out.push(self.attributes);
        out.extend(self.index.to_le_bytes());
        out.extend(self.search.to_le_bytes());
        out.extend(&self.client[..4]);
    }
}

/// A request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request<'a> {
    /// The dialect of those a PC offers that is spoken.
    Negotiate(Option<u16>),
    Connect { share: &'a [u8], password: &'a [u8], device: Device },
    Disconnect,
    MakeDirectory(&'a [u8]),
    RemoveDirectory(&'a [u8]),
    CheckDirectory(&'a [u8]),
    Open { mode: Mode, attributes: u8, path: &'a [u8] },
    Create { how: Creation, attributes: u8, time: u32, path: &'a [u8] },
    Close { file: u16, time: u32 },
    Flush,
    Delete { attributes: u8, path: &'a [u8] },
    Rename { attributes: u8, from: &'a [u8], to: &'a [u8] },
    GetAttributes(&'a [u8]),
    SetAttributes { attributes: u8, time: u32, path: &'a [u8] },
    Read { file: u16, count: u16, at: u32 },
    Write { file: u16, count: u16, at: u32, data: &'a [u8] },
    Lock { file: u16, count: u32, at: u32 },
    Unlock { file: u16, count: u32, at: u32 },
    Seek { file: u16, from: From, by: u32 },
    Exit,
    DiskSpace,
    Search { count: u16, attributes: u8, path: &'a [u8], resume: Option<Resume> },
    /// Something for a print queue, which a net share of files is not.
    Print,
    /// Something for a messenger, which the service is not.
    Message,
}

/// What a PC connects a net share to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Disk,
    /// A printer, or nothing known.
    Other,
}

/// A request with what its answer repeats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message<'a> {
    pub request: Request<'a>,
    header: [u8; HEADER],
}

impl Message<'_> {
    /// The program of the PC's that asks.
    pub fn process(&self) -> u16 {
        u16::from_le_bytes([self.header[26], self.header[27]])
    }

    pub fn tree(&self) -> u16 {
        u16::from_le_bytes([self.header[24], self.header[25]])
    }

    pub fn command(&self) -> u8 {
        self.header[4]
    }

    /// The whole answer.
    pub fn answer(&self, answer: Result<Answer, Fail>) -> Vec<u8> {
        let mut out = self.header.to_vec();
        let (class, code) = answer.as_ref().err().map_or((0, 0), |f| f.code());
        out[5] = class;
        out[7..9].copy_from_slice(&code.to_le_bytes());
        let (words, bytes) = answer.map_or_else(|_| self.nothing(), Answer::parts);
        out.push(words.len() as u8);
        out.extend(words.iter().flat_map(|w| w.to_le_bytes()));
        out.extend((bytes.len() as u16).to_le_bytes());
        out.extend(bytes);
        out
    }

    /// What a failed request's answer has after its header: a search says
    /// that it found none.
    fn nothing(&self) -> (Vec<u16>, Vec<u8>) {
        match self.request {
            Request::Search { .. } => Answer::Found(Vec::new()).parts(),
            _ => Answer::Done.parts(),
        }
    }
}

/// What a request gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Done,
    Dialect(u16),
    Connected(u16),
    Opened { file: u16, attributes: u8, time: u32, size: u32, access: Access },
    Created(u16),
    CreatedTemporary { file: u16, name: Vec<u8> },
    Attributes { attributes: u8, time: u32, size: u32 },
    Data(Vec<u8>),
    Written(u16),
    At(u32),
    Space { units: u16, free: u16 },
    Found(Vec<Entry>),
}

/// A file as a search tells of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub resume: Resume,
    pub attributes: u8,
    /// Seconds since 1970 by the server's clock on the wall.
    pub time: u32,
    pub size: u32,
    pub name: Vec<u8>,
}

fn halves(v: u32) -> [u16; 2] {
    [v as u16, (v >> 16) as u16]
}

fn counted(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![kind];
    out.extend((data.len() as u16).to_le_bytes());
    out.extend(data);
    out
}

impl Answer {
    fn parts(self) -> (Vec<u16>, Vec<u8>) {
        match self {
            Answer::Done => (Vec::new(), Vec::new()),
            Answer::Dialect(n) | Answer::Created(n) | Answer::Written(n) => (vec![n], Vec::new()),
            Answer::Connected(tree) => (vec![MAX_BUFFER, tree], Vec::new()),
            Answer::Opened { file, attributes, time, size, access } => {
                let ([t0, t1], [s0, s1]) = (halves(time), halves(size));
                (vec![file, attributes.into(), t0, t1, s0, s1, access as u16], Vec::new())
            }
            Answer::CreatedTemporary { file, name } => (vec![file], [&[4], &name[..], &[0]].concat()),
            Answer::Attributes { attributes, time, size } => {
                let ([t0, t1], [s0, s1]) = (halves(time), halves(size));
                (vec![attributes.into(), t0, t1, s0, s1, 0, 0, 0, 0, 0], vec![4, 0])
            }
            Answer::Data(data) => (vec![data.len() as u16, 0, 0, 0, 0], counted(1, &data)),
            Answer::At(at) => (halves(at).to_vec(), Vec::new()),
            // Sixteen sectors of 512 bytes make a unit.
            Answer::Space { units, free } => (vec![units, 16, 512, free, 0xF8], Vec::new()),
            Answer::Found(entries) => {
                let mut data = Vec::new();
                for e in &entries {
                    e.resume.write(&mut data);
                    data.push(e.attributes);
                    let (date, time) = dos_time(e.time);
                    data.extend(time.to_le_bytes());
                    data.extend(date.to_le_bytes());
                    data.extend(e.size.to_le_bytes());
                    let mut name = [b' '; 13];
                    let end = e.name.len().min(12);
                    name[..end].copy_from_slice(&e.name[..end]);
                    name[end] = 0;
                    name[12] = 0;
                    data.extend(name);
                }
                (vec![entries.len() as u16], counted(5, &data))
            }
        }
    }
}

/// A date and a time as a directory of a PC's disk has them.
fn dos_time(seconds: u32) -> (u16, u16) {
    let t = crate::time::DateTime::from_unix(seconds.into());
    let year = (t.year as i64 - 1980).clamp(0, 127) as u16;
    (year << 9 | (t.month as u16) << 5 | t.day as u16, (t.hour as u16) << 11 | (t.minute as u16) << 5 | (t.second as u16 / 2))
}

/// The rest of a request's bytes.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    /// A string marked `kind`, up to its zero.
    fn string(&mut self, kind: u8, longest: usize) -> Option<&'a [u8]> {
        let rest = self.0.strip_prefix(&[kind])?;
        let end = rest.iter().position(|&b| b == 0)?;
        self.0 = &rest[end + 1..];
        (end <= longest).then(|| &rest[..end])
    }

    fn path(&mut self) -> Option<&'a [u8]> {
        self.string(4, MAX_PATH)
    }

    /// A block marked `kind`, its length before it.
    fn block(&mut self, kind: u8) -> Option<&'a [u8]> {
        let [k, l0, l1, rest @ ..] = self.0 else { return None };
        let (block, rest) = rest.split_at_checked(u16::from_le_bytes([*l0, *l1]).into())?;
        self.0 = rest;
        (*k == kind).then_some(block)
    }
}

/// The names a PC offers, one after another.
fn dialects(mut b: Bytes) -> Option<Request> {
    let mut spoken = None;
    let mut n = 0;
    while !b.0.is_empty() {
        if b.string(2, MAX_PATH)? == DIALECT {
            spoken = spoken.or(Some(n));
        }
        n += 1;
    }
    Some(Request::Negotiate(spoken))
}

/// Read a message; None if it is none, or not one the service knows: then
/// the connection ends.
pub fn read(message: &[u8]) -> Option<Message<'_>> {
    let (header, rest) = message.split_first_chunk::<HEADER>()?;
    if !header.starts_with(b"\xFFSMB") {
        return None;
    }
    let (&count, rest) = rest.split_first()?;
    let (words, rest) = rest.split_at_checked(2 * usize::from(count))?;
    let (length, bytes) = rest.split_first_chunk::<2>()?;
    let bytes = bytes.get(..u16::from_le_bytes(*length).into())?;
    let words: Vec<u16> = words.as_chunks().0.iter().map(|&w| u16::from_le_bytes(w)).collect();
    let long = |at: usize| u32::from(words[at]) | u32::from(words[at + 1]) << 16;
    let mut b = Bytes(bytes);
    let request = match (header[4], words.as_slice()) {
        (0x00, []) => Request::MakeDirectory(b.path()?),
        (0x01, []) => Request::RemoveDirectory(b.path()?),
        (0x02, &[mode, attributes]) => Request::Open { mode: open_mode(mode)?, attributes: attributes as u8, path: b.path()? },
        (0x03, &[attributes, ..]) if words.len() == 3 => Request::Create { how: Creation::Over, attributes: attributes as u8, time: long(1), path: b.path()? },
        (0x0E, &[attributes, ..]) if words.len() == 3 => Request::Create { how: Creation::Temporary, attributes: attributes as u8, time: long(1), path: b.path()? },
        (0x0F, &[attributes, ..]) if words.len() == 3 => Request::Create { how: Creation::New, attributes: attributes as u8, time: long(1), path: b.path()? },
        (0x04, &[file, ..]) if words.len() == 3 => Request::Close { file, time: long(1) },
        (0x05, &[_]) => Request::Flush,
        (0x06, &[attributes]) => Request::Delete { attributes: attributes as u8, path: b.path()? },
        (0x07, &[attributes]) => Request::Rename { attributes: attributes as u8, from: b.path()?, to: b.path()? },
        (0x08, []) => Request::GetAttributes(b.path()?),
        (0x09, &[attributes, ..]) if words.len() == 8 => Request::SetAttributes { attributes: attributes as u8, time: long(1), path: b.path()? },
        (0x0A, &[file, count, ..]) if words.len() == 5 && count <= MAX_MOVED => Request::Read { file, count, at: long(2) },
        (0x0B, &[file, count, ..]) if words.len() == 5 && count <= MAX_MOVED => {
            let data = b.block(1)?;
            if data.len() != usize::from(count) {
                return None;
            }
            Request::Write { file, count, at: long(2), data }
        }
        (0x0C, &[file, ..]) if words.len() == 5 => Request::Lock { file, count: long(1), at: long(3) },
        (0x0D, &[file, ..]) if words.len() == 5 => Request::Unlock { file, count: long(1), at: long(3) },
        (0x10, []) => Request::CheckDirectory(b.path()?),
        (0x11, []) => Request::Exit,
        (0x12, &[file, from, ..]) if words.len() == 4 => {
            let from = match from {
                0 => From::Start,
                1 => From::Here,
                2 => From::End,
                _ => return None,
            };
            Request::Seek { file, from, by: long(2) }
        }
        (0x70, []) => {
            let (share, password, device) = (b.string(4, 146)?, b.string(4, 8)?, b.string(4, 9)?);
            Request::Connect { share, password, device: if device.eq_ignore_ascii_case(b"A:") { Device::Disk } else { Device::Other } }
        }
        (0x71, []) => Request::Disconnect,
        (0x72, []) => dialects(b)?,
        (0x80, []) => Request::DiskSpace,
        (0x81, &[count, attributes]) if usize::from(count) * ENTRY <= MAX_FOUND => {
            let path = b.path()?;
            let resume = match b.block(5)? {
                [] => None,
                key => Some(Resume::read(key.try_into().ok()?)),
            };
            Request::Search { count: count.max(1), attributes: attributes as u8, path, resume }
        }
        (0xC0..=0xC3 | 0xFF, _) => Request::Print,
        (0xD0..=0xD7, _) => Request::Message,
        _ => return None,
    };
    Some(Message { request, header: *header })
}

fn open_mode(mode: u16) -> Option<Mode> {
    if mode & 0xFF == 0xFF {
        return Some(Mode::ControlBlock);
    }
    let access = match mode & 7 {
        0 => Access::Read,
        1 => Access::Write,
        2 => Access::Both,
        _ => return None,
    };
    let sharing = match mode >> 4 & 7 {
        0 => Sharing::Compatible,
        1 => Sharing::DenyAll,
        2 => Sharing::DenyWrite,
        3 => Sharing::DenyRead,
        4 => Sharing::DenyNone,
        _ => return None,
    };
    Some(Mode::Of(access, sharing))
}
