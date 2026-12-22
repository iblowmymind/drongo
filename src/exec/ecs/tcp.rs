//! The TCP-IP Services entry's commands, Drongo's own: Services had none
//! (see `crate::ecs::tcp`).  As with ports, the entry is changed while the
//! service is stopped.

use super::super::{Access, Command, Context, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::ecs::tcp::Entry;
use crate::server::Run;

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::ExternalCommunication)), access, when, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Delete TCP-IP Services Entry", Access::Enabled, removable, delete),
    cmd("Set TCP-IP Services Entry", Access::Enabled, stopped, set),
    cmd("Show TCP-IP Services Entry", Access::LoggedOn, super::super::always, show),
];

fn stopped(s: &Session) -> bool {
    s.server.state(Service::ExternalCommunication) != Some(Run::Started)
}

fn entry(s: &Session) -> Option<Entry> {
    s.server.ecs.tcp_entry().ok().flatten()
}

fn removable(s: &Session) -> bool {
    stopped(s) && entry(s).is_some()
}

fn set(s: &mut Session) -> Outcome {
    let was = entry(s);
    let name = s.ask_default("Name", was.as_ref().map_or("", |e| e.name.split(':').next().unwrap_or("")))?;
    if name.is_empty() {
        return Ok(());
    }
    let description = s.ask_default("Description", was.as_ref().map_or("", |e| &e.description))?;
    if !s.confirm("Confirm this TCP-IP Services entry")? {
        return Ok(());
    }
    let e = Entry { name: s.server.qualify(&name), description };
    match s.server.put_tcp_entry(&e) {
        Ok(()) => s.say(&format!("Done.  TCP-IP Services entry {} has been set.", e.name))?,
        Err(why) => s.say(&why)?,
    }
    Ok(())
}

fn delete(s: &mut Session) -> Outcome {
    let Some(e) = entry(s) else { return Ok(()) };
    if !s.confirm(&format!("Delete {}", e.name))? {
        return Ok(());
    }
    match s.server.delete_tcp_entry() {
        Ok(()) => s.say(&format!("Done.  TCP-IP Services entry {} has been deleted.", e.name))?,
        Err(why) => s.say(&why)?,
    }
    Ok(())
}

fn show(s: &mut Session) -> Outcome {
    let text = entry(s).map_or("No TCP-IP Services entry.".to_string(), |e| format!("Name: {}\nDescription: {}", e.name, e.description));
    s.say(&text).map_err(Stop::from)
}

#[cfg(test)]
mod tests;
