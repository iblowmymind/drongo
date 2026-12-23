//! A workstation's entry: where the machine is, and the workarounds its
//! software needs.
//!
//! Some Xerox software goes wrong when a service treats it as it treats
//! everyone else.  The administrator names such a machine on its own entry
//! (`property::WORKAROUNDS`), and the services look it up by the machine's
//! processor number.

use super::{blob_item, item_string, property, string_item, Database, Error, Name, PropertyProblem, Result};
use rusqlite::params;

/// What a service does differently for one machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Workaround {
    /// Its searches for Clearinghouse and Authentication Services go
    /// unanswered.  Tajo 11 on a Dolphin calls its debugger when it closes
    /// a connection to one: Pilot's `Process.Abort` requeues with
    /// interrupts disabled, which the Klamath microcode traps.
    HideClearinghouse,
    /// A color canvas it prints has its pixels put back in order.  GlobalView
    /// for Windows sends one with every two neighbouring pixels exchanged
    /// (`print::interpress::CanvasPixels`).
    FixColorCanvas,
    /// It is told this is an SDS server (property salientServer), so
    /// GlobalView opens Service Executives from its Network Directory as
    /// forms (`xns::salient`) and not as a terminal; the icon can only
    /// have one kind.
    AdvertiseAsSalient,
}

impl Workaround {
    pub const ALL: &'static [Workaround] = &[Workaround::HideClearinghouse, Workaround::FixColorCanvas, Workaround::AdvertiseAsSalient];

    /// Its name in the entry, the Executive and the API.
    pub fn name(self) -> &'static str {
        match self {
            Workaround::HideClearinghouse => "Hide Clearinghouse",
            Workaround::FixColorCanvas => "Fix Color Canvas",
            Workaround::AdvertiseAsSalient => "Advertise as Salient",
        }
    }

    pub fn parse(s: &str) -> Option<Workaround> {
        Workaround::ALL.iter().copied().find(|w| w.name().eq_ignore_ascii_case(s.trim()))
    }
}

/// What a workstation's entry says beside its description.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Workstation {
    pub processor: Option<[u8; 6]>,
    pub workarounds: Vec<Workaround>,
}

/// The item is a sequence of names; names from elsewhere are passed over.
fn workarounds(item: &[u16]) -> Vec<Workaround> {
    let Some((&count, mut rest)) = item.split_first() else { return Vec::new() };
    let mut out = Vec::new();
    for _ in 0..count {
        let Some(name) = item_string(rest) else { break };
        out.extend(Workaround::parse(&name));
        let words = 1 + usize::from(rest[0]).div_ceil(2);
        let Some(next) = rest.get(words..) else { break };
        rest = next;
    }
    out
}

/// The hosts of an address list: a sequence of network (two words), host
/// (three) and socket.
fn hosts(item: &[u16]) -> impl Iterator<Item = [u8; 6]> + '_ {
    item.get(1..).unwrap_or_default().as_chunks::<6>().0.iter().map(|a| {
        let [b0, b1] = a[2].to_be_bytes();
        let [b2, b3] = a[3].to_be_bytes();
        let [b4, b5] = a[4].to_be_bytes();
        [b0, b1, b2, b3, b4, b5]
    })
}

impl Database {
    /// The workstation `name`: an error if it isn't one.
    pub fn workstation(&self, name: &Name) -> Result<Workstation> {
        let (name, _) = self.retrieve_item(name, property::WORKSTATION)?;
        let item = |p| self.retrieve_item(&name, p).map(|(_, w)| w).unwrap_or_default();
        Ok(Workstation { processor: hosts(&item(property::ADDRESS_LIST)).next(), workarounds: workarounds(&item(property::WORKAROUNDS)) })
    }

    /// Say where the workstation is, on network `net`, and what it needs.
    pub fn set_workstation(&self, name: &Name, net: [u8; 4], w: &Workstation) -> Result<Name> {
        let (name, _) = self.retrieve_item(name, property::WORKSTATION)?;
        let address = w.processor.map(|host| crate::xns::address_item(crate::xns::idp::Addr { net, host, socket: 0 }));
        self.set_or_delete(&name, property::ADDRESS_LIST, address)?;
        let needs = (!w.workarounds.is_empty()).then(|| {
            let mut item = vec![w.workarounds.len() as u16];
            item.extend(w.workarounds.iter().flat_map(|w| string_item(w.name())));
            item
        });
        self.set_or_delete(&name, property::WORKAROUNDS, needs)?;
        Ok(name)
    }

    fn set_or_delete(&self, name: &Name, prop: u32, item: Option<Vec<u16>>) -> Result<()> {
        let r = match item {
            Some(item) => self.set_item(name, prop, &item),
            None => self.delete_property(name, prop),
        };
        match r {
            Err(Error::Property(PropertyProblem::Missing, _)) => Ok(()),
            r => r.map(drop),
        }
    }

    /// Whether the machine with processor number `host` needs `what`.
    pub fn needs(&self, host: [u8; 6], what: Workaround) -> Result<bool> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT a.item, w.item FROM properties w JOIN properties a ON a.object = w.object AND a.property = ?1 WHERE w.property = ?2")?;
        let rows = q.query_map(params![property::ADDRESS_LIST, property::WORKAROUNDS], |r| Ok((r.get::<_, Option<Vec<u8>>>(0)?, r.get::<_, Option<Vec<u8>>>(1)?)))?;
        for row in rows {
            let (Some(address), Some(needs)) = row? else { continue };
            if hosts(&blob_item(&address)).any(|h| h == host) && workarounds(&blob_item(&needs)).contains(&what) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workaround_list_from_elsewhere_is_read_as_far_as_it_goes() {
        let known = string_item("Hide Clearinghouse");
        let list = |count: u16, names: &[Vec<u16>]| [vec![count], names.concat()].concat();
        assert_eq!(workarounds(&list(1, std::slice::from_ref(&known))), [Workaround::HideClearinghouse]);
        assert_eq!(workarounds(&list(2, &[string_item("Unknown"), known.clone()])), [Workaround::HideClearinghouse]);
        assert_eq!(workarounds(&list(u16::MAX, std::slice::from_ref(&known))), [Workaround::HideClearinghouse]);
        assert_eq!(workarounds(&[]), []);
        assert_eq!(workarounds(&[1]), []);
        for cut in 1..known.len() {
            assert_eq!(workarounds(&list(1, &[known[..cut].to_vec()])), []);
        }
        assert_eq!(workarounds(&[1, u16::MAX]), []);
    }
}
