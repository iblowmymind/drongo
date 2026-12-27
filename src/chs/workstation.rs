//! A workstation's entry: where the machine is, and the workarounds its
//! software needs.
//!
//! Some Xerox software goes wrong when a service treats it as it treats
//! everyone else.  The administrator names such a machine on its own entry
//! (`property::WORKAROUNDS`), and the services look it up by the machine's
//! processor number.

use super::{blob_item, item_string, property, string_item, Database, Error, Name, PropertyProblem, Result};
use crate::time::{ClockOffset, Shift};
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
    /// Its clock is kept some way from the server's (`Clock`), for software
    /// that goes wrong after 1999: every time it is told is moved by that
    /// much, and every time it tells is moved back.
    ClockOffset,
}

impl Workaround {
    pub const ALL: &'static [Workaround] = &[Workaround::HideClearinghouse, Workaround::FixColorCanvas, Workaround::AdvertiseAsSalient, Workaround::ClockOffset];

    /// Its name in the entry, the Executive and the API.
    pub fn name(self) -> &'static str {
        match self {
            Workaround::HideClearinghouse => "Hide Clearinghouse",
            Workaround::FixColorCanvas => "Fix Color Canvas",
            Workaround::AdvertiseAsSalient => "Advertise as Salient",
            Workaround::ClockOffset => "Clock Offset",
        }
    }

    pub fn parse(s: &str) -> Option<Workaround> {
        Workaround::ALL.iter().copied().find(|w| w.name().eq_ignore_ascii_case(s.trim()))
    }
}

/// How far a workstation's clock is from the server's
/// (`Workaround::ClockOffset`), over and above the offset the server's own
/// clock may have from the host's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    /// As the administrator gave it.
    pub offset: ClockOffset,
    /// What it came to that day.  Kept, so that a time comes back from the
    /// machine as it went there whatever the day: only an offset in years or
    /// months is not always as long, and setting it again counts it afresh.
    pub shift: Shift,
}

impl Clock {
    /// The offset for a machine whose server's clock shows `now` (Unix
    /// time); None if no Xerox time is that far away.
    pub fn new(offset: ClockOffset, now: i64) -> Option<Clock> {
        Some(Clock { offset, shift: offset.shift(now)? })
    }

    /// The seconds in four words, then the offset in words ("-28y").
    fn item(&self) -> Vec<u16> {
        let seconds = self.shift.as_seconds().to_be_bytes();
        let mut item: Vec<u16> = seconds.as_chunks::<2>().0.iter().map(|b| u16::from_be_bytes(*b)).collect();
        item.extend(string_item(&self.offset.to_string()));
        item
    }

    fn read(item: &[u16]) -> Option<Clock> {
        let (seconds, text) = item.split_first_chunk::<4>()?;
        let seconds = seconds.iter().fold(0u64, |n, w| n << 16 | u64::from(*w)) as i64;
        Some(Clock { offset: ClockOffset::parse(&item_string(text)?)?, shift: Shift::seconds(seconds) })
    }
}

/// What a workstation's entry says beside its description.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Workstation {
    pub processor: Option<[u8; 6]>,
    pub workarounds: Vec<Workaround>,
    /// Its clock, with `Workaround::ClockOffset` only.
    pub clock: Option<Clock>,
}

impl Workstation {
    /// Its clock, while the workaround for it is on.
    fn clock(&self) -> Option<Clock> {
        self.clock.filter(|_| self.workarounds.contains(&Workaround::ClockOffset))
    }

    /// Give its clock this offset from the server's, which shows `now`.  The
    /// one it has already stays as it was counted.  False if it is too far.
    pub fn set_offset(&mut self, offset: ClockOffset, now: i64) -> bool {
        if self.clock.is_none_or(|c| c.offset != offset) {
            let Some(clock) = Clock::new(offset, now) else { return false };
            self.clock = Some(clock);
        }
        true
    }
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
        let w = Workstation { processor: hosts(&item(property::ADDRESS_LIST)).next(), workarounds: workarounds(&item(property::WORKAROUNDS)), clock: Clock::read(&item(property::CLOCK_OFFSET)) };
        Ok(Workstation { clock: w.clock(), ..w })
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
        self.set_or_delete(&name, property::CLOCK_OFFSET, w.clock().map(|c| c.item()))?;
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

    /// The machines whose clocks are not the server's, and how far each is
    /// from it (`Workaround::ClockOffset`).
    fn clocks(&self) -> Result<Vec<([u8; 6], Shift)>> {
        let c = self.db.lock();
        let mut q = c.prepare_cached("SELECT a.item, w.item, t.item FROM properties t JOIN properties w ON w.object = t.object AND w.property = ?2 JOIN properties a ON a.object = t.object AND a.property = ?1 WHERE t.property = ?3")?;
        let rows = q.query_map(params![property::ADDRESS_LIST, property::WORKAROUNDS, property::CLOCK_OFFSET], |r| Ok([r.get::<_, Option<Vec<u8>>>(0)?, r.get(1)?, r.get(2)?]))?;
        let mut out = Vec::new();
        for row in rows {
            let [Some(address), Some(needs), Some(clock)] = row? else { continue };
            if !workarounds(&blob_item(&needs)).contains(&Workaround::ClockOffset) {
                continue;
            }
            if let Some(clock) = Clock::read(&blob_item(&clock)) {
                out.extend(hosts(&blob_item(&address)).map(|h| (h, clock.shift)));
            }
        }
        Ok(out)
    }

    /// How far the clock of the machine with processor number `host` is
    /// from the server's.
    pub fn clock_of(&self, host: [u8; 6]) -> Shift {
        self.clocks().unwrap_or_default().iter().find(|c| c.0 == host).map_or(Shift::NONE, |c| c.1)
    }

    /// The same for a machine known only by its Pup host number, which is
    /// the last byte of its processor number: none if two have that one.
    pub fn clock_of_pup(&self, host: u8) -> Shift {
        let all = self.clocks().unwrap_or_default();
        let mut found = all.iter().filter(|c| c.0[5] == host);
        match (found.next(), found.next()) {
            (Some(c), None) => c.1,
            _ => Shift::NONE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XEROX_1970: i64 = 2_177_452_800;

    #[test]
    fn a_clock_is_kept_as_it_was_counted_while_its_workaround_is_on() {
        let db = Database::memory(Name::new("", "Drongo", "Xerox"));
        db.create_organization("Xerox").unwrap();
        db.create_domain("Xerox", "Drongo").unwrap();
        let n = crate::xns::add_workstation(&db, &Name::new("Star", "Drongo", "Xerox"), "").unwrap();
        let now = 1_766_800_000;
        let years = |years| ClockOffset { years, ..ClockOffset::default() };
        let mut w = Workstation { processor: Some([0, 0, 0xaa, 0, 1, 2]), workarounds: vec![Workaround::ClockOffset], clock: None };
        assert!(w.set_offset(years(-28), now));
        db.set_workstation(&n, [0, 0, 0, 1], &w).unwrap();
        assert_eq!(db.workstation(&n).unwrap(), w);
        assert_eq!(db.clock_of([0, 0, 0xaa, 0, 1, 2]).as_seconds(), -10_227 * 86_400);
        assert_eq!(db.clock_of([0, 0, 0xaa, 0, 1, 3]), Shift::NONE, "another machine");
        assert_eq!(db.clock_of_pup(2), w.clock.unwrap().shift);
        // The same offset another day is not counted again; another is.
        let was = w.clock;
        assert!(w.set_offset(years(-28), now + 1_000_000_000));
        assert_eq!(w.clock, was);
        assert!(w.set_offset(years(-29), now));
        assert_ne!(w.clock, was);
        assert!(!w.set_offset(years(-4000), now), "no Xerox time is that far");
        // Without the workaround there is none.
        w.workarounds.clear();
        db.set_workstation(&n, [0, 0, 0, 1], &w).unwrap();
        assert_eq!(db.workstation(&n).unwrap().clock, None);
        assert_eq!(db.clock_of([0, 0, 0xaa, 0, 1, 2]), Shift::NONE);
        assert!(db.retrieve_item(&n, property::CLOCK_OFFSET).is_err());
    }

    #[test]
    fn two_machines_with_one_pup_number_keep_the_servers_clock() {
        let db = Database::memory(Name::new("", "Drongo", "Xerox"));
        db.create_organization("Xerox").unwrap();
        db.create_domain("Xerox", "Drongo").unwrap();
        for (n, h) in [("One", 1), ("Two", 2)] {
            let n = crate::xns::add_workstation(&db, &Name::new(n, "Drongo", "Xerox"), "").unwrap();
            let clock = Clock::new(ClockOffset::Y2K, XEROX_1970);
            db.set_workstation(&n, [0, 0, 0, 1], &Workstation { processor: Some([0, 0, 0xaa, 0, h, 7]), workarounds: vec![Workaround::ClockOffset], clock }).unwrap();
        }
        assert_eq!(db.clock_of_pup(7), Shift::NONE);
        assert_ne!(db.clock_of([0, 0, 0xaa, 0, 2, 7]), Shift::NONE);
    }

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
