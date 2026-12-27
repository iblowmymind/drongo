//! Show Addresses and Set Addresses, of the services people reach over
//! HTTP or Telnet.  They are Drongo's own: no Xerox service has such an address.

use super::{always, Access, Command, Context, Outcome, Session};
use crate::catalog::Service;
use crate::prefix::profile::{self, ADDRESSES};

const fn cmd(words: &'static str, service: Service, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(service)), access, when: always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Set Addresses", Service::InteractiveTerminal, Access::Enabled, |s| set(s, Service::InteractiveTerminal)),
    cmd("Set Addresses", Service::Manager, Access::Enabled, |s| set(s, Service::Manager)),
    cmd("Set Addresses", Service::Web, Access::Enabled, |s| set(s, Service::Web)),
    cmd("Show Addresses", Service::InteractiveTerminal, Access::Anyone, |s| show(s, Service::InteractiveTerminal)),
    cmd("Show Addresses", Service::Manager, Access::Anyone, |s| show(s, Service::Manager)),
    cmd("Show Addresses", Service::Web, Access::Anyone, |s| show(s, Service::Web)),
];

pub(super) fn show(s: &mut Session, service: Service) -> Outcome {
    for (entry, places) in s.server.addresses(service) {
        s.say(&format!("{entry}:"))?;
        for p in places {
            s.indented(&match p.at {
                Some(Ok(at)) => format!("{} ({}{at})", p.address, service.scheme()),
                Some(Err(why)) => format!("{} (not reached: {why})", p.address),
                None => p.address,
            })?;
        }
    }
    Ok(())
}

fn set(s: &mut Session, service: Service) -> Outcome {
    for e in profile::entries(service.name()).filter(|e| e.kind == profile::Kind::Addresses) {
        let current = s.server.profile(e.section, e.entry);
        let prompt = if e.entry == ADDRESSES { "Addresses (host:port, ...)".to_string() } else { format!("{} (host:port, ...)", e.entry) };
        loop {
            let typed = s.ask_default(&prompt, &current)?;
            match profile::check(e.kind, &typed) {
                Ok(v) => match s.server.set_profile(e, &v) {
                    Ok(()) => break,
                    Err(why) => s.say(&why)?,
                },
                Err(why) => s.say(why)?,
            }
        }
    }
    show(s, service)
}
