//! Network binding (Services 11.2 Pilot `NetworkBindingServer`): which
//! machines on a network export a Courier program, asked by broadcast on
//! socket 28.  Tools that list a network's machines use it (GlobalView's
//! `SurveyBF` through `NetworkBinding.BindToAllOnNet`).
//!
//! A request is a Packet Exchange packet of client type 3 whose body is an
//! expedited Courier call: protocol range [3, 3], call (0), transaction 0,
//! program 1503, version 1 or 2, procedure 1, then
//! - hosts: SEQUENCE OF host, sorted: this server answers when its own is
//!   within the first and last and none of them (those have answered);
//! - program: LONG CARDINAL, version: CARDINAL; both 0 for any machine;
//! - test: LONG CARDINAL, which of the exporters' own tests of the data
//!   must hold, 0 for none; data: SEQUENCE OF UNSPECIFIED.
//!
//! The answer is [3, 3], return (2), transaction 0, this server's host and,
//! in version 2, what the test returned (SEQUENCE OF UNSPECIFIED, here
//! always empty).  A machine that does not fit stays quiet to a broadcast
//! and otherwise answers with abort (3), transaction 0, error 1.

use super::courier::{Reader, Writer, ABORT, CALL, RETURN, VERSION};
use super::netmgt::Exported;

pub const SOCKET: u16 = 28;
const PEX_BINDING: u16 = 3;
const PROGRAM: u32 = 1503;
const PROCEDURE: u16 = 1;
const NO_BINDING: u16 = 1;

/// The Packet Exchange body that answers `pex`, None when nothing goes
/// back.
pub fn answer(pex: &[u8], host: [u8; 6], broadcast: bool, exported: &[Exported]) -> Option<Vec<u8>> {
    let mut r = Reader::new(pex);
    let id = r.long().ok()?;
    let mut w = Writer::default();
    w.long(id).word(PEX_BINDING).word(VERSION).word(VERSION);
    match fits(&mut r, host, exported) {
        Some(version) => {
            w.word(RETURN).word(0).bytes(&host);
            if version == 2 {
                w.word(0);
            }
        }
        None if broadcast => return None,
        None => {
            w.word(ABORT).word(0).word(NO_BINDING);
        }
    }
    Some(w.done())
}

/// The version of a request, after its exchange ID, that this machine
/// fits.
fn fits(r: &mut Reader, host: [u8; 6], exported: &[Exported]) -> Option<u16> {
    let mut word = || r.word().ok();
    if [word()?, word()?, word()?, word()?, word()?] != [PEX_BINDING, VERSION, VERSION, CALL, 0] {
        return None;
    }
    let (program, version, procedure) = (r.long().ok()?, r.word().ok()?, r.word().ok()?);
    if program != PROGRAM || !(1..=2).contains(&version) || procedure != PROCEDURE {
        return None;
    }
    let count = usize::from(r.word().ok()?);
    let hosts = r.take(count * 6).ok()?.as_chunks::<6>().0;
    if !(*hosts.first()?..=*hosts.last()?).contains(&host) || hosts.contains(&host) {
        return None;
    }
    let (wanted, wanted_version, test) = (r.long().ok()?, r.word().ok()?, r.long().ok()?);
    let any = wanted == 0 && wanted_version == 0;
    // Drongo's programs have no tests of their own.
    (test == 0 && (any || exported.iter().any(|e| e.program == wanted && (e.low..=e.high).contains(&wanted_version)))).then_some(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: [u8; 6] = [2, 0, 0xAA, 0, 0, 5];
    const FIRST: [u8; 6] = [0; 6];
    const LAST: [u8; 6] = [0xff; 6];

    fn request(version: u16, hosts: &[[u8; 6]], program: u32, program_version: u16, test: u32) -> Vec<u8> {
        let mut w = Writer::default();
        w.long(77).word(3).word(3).word(3).word(0).word(0).long(1503).word(version).word(1);
        w.word(hosts.len() as u16);
        for h in hosts {
            w.bytes(h);
        }
        w.long(program).word(program_version).long(test).word(0);
        w.done()
    }

    fn ask(pex: &[u8], broadcast: bool) -> Option<Vec<u8>> {
        let filing = Exported { program: 10, low: 4, high: 6, name: "Filing" };
        answer(pex, ME, broadcast, &[filing])
    }

    #[test]
    fn a_machine_answers_a_search_for_any_machine_or_a_program_it_exports() {
        let head = [0, 0, 0, 77, 0, 3, 0, 3, 0, 3, 0, 2, 0, 0];
        let found = [&head[..], &ME].concat();
        assert_eq!(ask(&request(1, &[FIRST, LAST], 0, 0, 0), true), Some(found.clone()), "any machine");
        assert_eq!(ask(&request(2, &[FIRST, LAST], 0, 0, 0), true), Some([&found[..], &[0, 0]].concat()), "version 2 carries data");
        assert_eq!(ask(&request(1, &[FIRST, LAST], 10, 5, 0), true), Some(found), "a program");
        // A request of another kind, a program or version not exported, and
        // a machine that has answered or is out of the range stay quiet.
        for quiet in [
            request(3, &[FIRST, LAST], 0, 0, 0),
            request(1, &[FIRST, LAST], 11, 5, 0),
            request(1, &[FIRST, LAST], 10, 3, 0),
            request(1, &[FIRST, LAST], 10, 5, 9),
            request(1, &[FIRST, ME, LAST], 0, 0, 0),
            request(1, &[FIRST, [1; 6]], 0, 0, 0),
            request(1, &[], 0, 0, 0),
        ] {
            assert_eq!(ask(&quiet, true), None);
        }
        // Asked by itself it says that nothing is bound.
        assert_eq!(ask(&request(1, &[FIRST, LAST], 11, 5, 0), false), Some(vec![0, 0, 0, 77, 0, 3, 0, 3, 0, 3, 0, 3, 0, 0, 0, 1]));
    }
}
