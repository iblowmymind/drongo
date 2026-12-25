//! A message as two Xerox Mail Gateways exchange it on a call (Services
//! 11.2 `MGWXNSQueueReaderImpl` entries 4 and 5, `MGWXNSQueueMgtImpl`): a
//! mark, the recipients behind the gateway, the encoded envelope, then the
//! content, which ends where the envelope's table of contents says.  With
//! a gateway of Services 11.0 (`MGWXNSBCImpl`): the recipients' names, the
//! old envelope, and the content in the old form.

use super::super::courier::{Malformed, Reader, Writer};
use super::gateway;
use super::interserver::{self, read_sl_name, Envelope, Forwarded};
use crate::chs::Name;
use crate::mail::gateway::call::{Form, Piece};
use crate::mail::routing::Recipient;
use crate::mail::Message;
use crate::xns::spool::Spool;
use std::io::{Error, ErrorKind, Result, Write};

/// What every message begins with.
const MARK: [u8; 14] = [0, 0, 0, 0, 0, 0, 5, 0xee, 0, 3, 0, 0, 0x63, 0xd4];
/// The most recipients of one message.
pub const MAX_RECIPIENTS: u16 = 1000;
/// Room for the longest item before the content: an envelope item's type,
/// its count and 65,535 words.
const MAX_ITEM: usize = 6 + 2 * 65_535;

/// What goes before the content of a message.
pub fn head(me: &Name, m: &Message, to: &[Recipient]) -> Vec<u8> {
    let mut w = Writer::default();
    w.bytes(&MARK).word(to.len() as u16);
    for r in to {
        w.word(3);
        super::write_rname(&mut w, &r.name);
        w.word(r.id).word(r.report as u16);
    }
    w.bytes(&super::envelope(me, m)).done()
}

/// Whether the old form can say what a message says.
pub fn has_old_form(m: &Message) -> bool {
    !super::old::reports_deliveries(m)
}

/// The whole of a message in the old form, its body parts as they are here,
/// for those in `to` no gateway has sent it to yet.
pub fn old(db: &crate::chs::Database, me: &Name, m: &Message, to: &[Recipient], parts: Vec<Vec<u8>>) -> Vec<u8> {
    let content = super::old::content(db, m, parts).file;
    [gateway::head(me, m, &gateway::unserved(m, to), content.len()), content].concat()
}

/// The packets of one message, read item by item.
struct Pieces<'a> {
    next: &'a mut dyn FnMut() -> Result<Option<Piece>>,
    held: Vec<u8>,
    at: usize,
    /// The packet that came last.
    packet: Piece,
}

impl Pieces<'_> {
    fn more(&mut self) -> Result<()> {
        if self.packet.last {
            return Err(ErrorKind::InvalidData.into());
        }
        self.packet = (self.next)()?.ok_or(ErrorKind::ConnectionAborted)?;
        self.held.drain(..std::mem::take(&mut self.at));
        self.held.extend_from_slice(&self.packet.bytes);
        Ok(())
    }

    /// What `read` makes of the bytes that come next.
    fn item<T>(&mut self, read: impl Fn(&mut Reader) -> std::result::Result<T, Malformed>) -> Result<T> {
        loop {
            // In whole words, as a string may end in a pad byte.
            let left = self.held[self.at..].as_chunks::<2>().0.as_flattened();
            let mut r = Reader::new(left);
            if let Ok(v) = read(&mut r) {
                self.at += left.len() - r.rest().len();
                return Ok(v);
            }
            if left.len() >= MAX_ITEM {
                return Err(ErrorKind::InvalidData.into());
            }
            self.more()?;
        }
    }

    fn count(&mut self, most: u16) -> Result<u16> {
        self.item(|r| r.word()).and_then(|n| if n > most { Err(ErrorKind::InvalidData.into()) } else { Ok(n) })
    }

    /// Copy the content, and take the packet that ends the message when
    /// the content ended with a full one.
    fn content(&mut self, mut len: u64, to: &mut Spool) -> Result<()> {
        loop {
            let there = &self.held[self.at..];
            let n = usize::try_from(len).map_or(there.len(), |l| l.min(there.len()));
            to.write_all(&there[..n])?;
            len -= n as u64;
            self.at += n;
            if len == 0 {
                break;
            }
            self.more()?;
        }
        if self.packet.is_full() && self.at == self.held.len() && !self.packet.last {
            self.more()?;
        }
        if self.at < self.held.len() {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(())
    }
}

fn invalid(Malformed: Malformed) -> Error {
    ErrorKind::InvalidData.into()
}

fn check(size: u64) -> Result<u64> {
    if size > crate::mail::MAX_MESSAGE {
        return Err(Error::new(ErrorKind::FileTooLarge, "a message too long"));
    }
    Ok(size)
}

/// Read a message in `form` whose packets `next` gives, its content into
/// `spool`.  None if the call ends instead of a message; an error of kind
/// `InvalidData` for what is no message.
pub fn read(form: Form, next: &mut dyn FnMut() -> Result<Option<Piece>>, spool: impl FnOnce() -> Result<Spool>) -> Result<Option<Forwarded>> {
    let Some(packet) = next()? else { return Ok(None) };
    let mut pieces = Pieces { next, held: packet.bytes.clone(), at: 0, packet };
    match form {
        Form::New => read_new(&mut pieces, spool),
        Form::Old => read_old(&mut pieces, spool),
    }
    .map(Some)
}

fn read_new(pieces: &mut Pieces, spool: impl FnOnce() -> Result<Spool>) -> Result<Forwarded> {
    if pieces.item(|r| r.take(MARK.len()).map(<[u8]>::to_vec))? != MARK {
        return Err(Error::new(ErrorKind::InvalidData, "not a message"));
    }
    let mut to = Vec::new();
    for _ in 0..pieces.count(MAX_RECIPIENTS)? {
        to.extend(pieces.item(read_sl_name)?);
    }
    let mut envelope = Envelope::default();
    for _ in 0..pieces.count(super::MAX_ITEMS)? {
        let (kind, value) = pieces.item(|r| Ok((r.long()?, r.words()?)))?;
        envelope.take(kind, &value).map_err(invalid)?;
    }
    let size = check(envelope.contents.iter().map(|c| u64::from(c.1)).sum())?;
    let mut spool = spool()?;
    pieces.content(size, &mut spool)?;
    spool.close()?;
    let parts = envelope.parts(&spool.into()).map_err(invalid)?;
    Ok(Forwarded { originator: envelope.originator, return_to: envelope.return_to, contents_type: envelope.contents_type, optional: super::sequence(&envelope.optional), to, parts })
}

fn read_old(pieces: &mut Pieces, spool: impl FnOnce() -> Result<Spool>) -> Result<Forwarded> {
    let mut to = Vec::new();
    for n in 0..pieces.count(gateway::MAX_NAMES)? {
        to.push(pieces.item(|r| interserver::old_recipient(r, usize::from(n)))?);
    }
    let mut envelope = Vec::new();
    for _ in 0..pieces.count(interserver::OLD_ENVELOPE_ITEMS)? {
        envelope.push(pieces.item(interserver::old_item)?);
    }
    let size = check(interserver::old_size(&envelope).map_err(invalid)?.into())?;
    let mut spool = spool()?;
    pieces.content(size, &mut spool)?;
    spool.close()?;
    let content = crate::mail::Body::from(spool).read().map_err(Error::other)?;
    interserver::from_old(to, &envelope, &content).map_err(invalid)
}

#[cfg(test)]
mod tests;
