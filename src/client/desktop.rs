//! A desktop as GlobalView stores it at logoff ("Move to File Service"):
//! one file whose content is the whole desktop as a serialized file.  What
//! is in it is reached by its number in its folder, and only read.

use super::files::{Problem, Result, MAX_WRAPPED};
use crate::pcfa::Item;
use crate::xns::courier::FileSource;
use crate::xns::filing::attributes::{self as fa, Attribute};
use crate::xns::filing::serial;

/// The type of a stored desktop.
pub const DESKTOP: u32 = 4352;

/// A file or folder in it, the desktop itself included.
pub struct Held {
    pub key: String,
    /// Serialized, with every attribute.
    file: Vec<u8>,
}

impl Held {
    pub fn desktop(key: &str, source: FileSource) -> Result<Held> {
        if source.len() > MAX_WRAPPED {
            return Err(Problem::TooLarge);
        }
        let file = source.read_all(MAX_WRAPPED as usize).ok_or(Problem::Failed)?;
        Ok(Held { key: key.to_string(), file })
    }

    pub fn within(&self) -> Result<Vec<Held>> {
        let all = serial::children(&self.file).ok_or(Problem::Damaged)?;
        Ok(all.into_iter().enumerate().map(|(n, file)| Held { key: n.to_string(), file }).collect())
    }

    pub fn child(&self, key: &str) -> Result<Held> {
        self.within()?.into_iter().find(|h| h.key == key).ok_or(Problem::NotFound)
    }

    pub fn item(&self) -> Result<Item> {
        serial::read(&self.file).ok_or(Problem::Damaged)
    }

    pub fn attributes(&self) -> Result<Vec<Attribute>> {
        serial::attributes(&self.file).ok_or(Problem::Damaged)
    }

    /// As it is, to be put in a folder.
    pub fn serialized(&self) -> &[u8] {
        &self.file
    }
}

/// The value of attribute `kind`.
pub fn value(of: &[Attribute], kind: u32) -> Option<&[u16]> {
    of.iter().find(|a| a.kind == kind).map(|a| a.value.as_slice())
}

pub fn long(of: &[Attribute], kind: u32) -> u32 {
    value(of, kind).and_then(|v| fa::read_long(v).ok()).unwrap_or(0)
}
