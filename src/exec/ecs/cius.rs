//! The 873 Communication Interface Units' commands (Services 11.2
//! ECSOperatorCommandImpl1).

use super::super::{Outcome, Session, Stop};
use super::{pick, short};
use crate::ecs::Ciu;

const CIU: &str = "Communication Interface Unit";

fn ask_ciu_name(s: &mut Session, offered: &str) -> Result<String, Stop> {
    loop {
        let typed = s.ask_needed("Name", offered)?;
        let name = s.server.qualify(&typed);
        if s.server.chs.lookup(&crate::chs::Name::parse(&name, &crate::chs::Name::default())).is_err() {
            return Ok(name);
        }
        s.say("Duplicate name.  Try again.")?;
    }
}

/// All but the name, which Change does not ask.  `was` is what is offered;
/// the processor number is always to be typed.
fn ask_rest(s: &mut Session, name: String, was: Option<&Ciu>) -> Result<Ciu, Stop> {
    let described = was.map_or("", |c| c.description.as_str());
    let description = s.ask_needed("Description", if described.is_empty() { "None" } else { described })?;
    let boards = pick(s, "Type of Communication Interface Unit", &["One Board", "Two Board"], was.map(|c| c.boards.saturating_sub(1)))? + 1;
    Ok(Ciu { name, description, number: was.map_or(0, |c| c.number), boards, processor: String::new() })
}

fn ask_processor(s: &mut Session) -> Result<String, Stop> {
    s.ask_until("Processor number of Communication Interface Unit", "", |a| crate::prefix::profile::parse_processor(a).map(|_| a.to_string()).ok_or("Please try again."))
}

fn confirmed(s: &mut Session) -> Result<bool, Stop> {
    s.confirm(&format!("Confirm this {CIU} information"))
}

fn save(s: &mut Session, was: Option<&str>, c: &Ciu, done: &str) -> Outcome {
    match s.server.put_ciu(was, c) {
        Err(e) => return s.say(&e.to_string()).map_err(Stop::from),
        Ok(Err(e)) => s.indented(&super::not_updated(&e))?,
        Ok(Ok(())) => {}
    }
    s.say(&format!("Done.  {CIU} {} has been {done}.", short(&c.name))).map_err(Stop::from)
}

pub(super) fn add(s: &mut Session) -> Outcome {
    loop {
        let mut answered: Option<Ciu> = None;
        let c = loop {
            let name = ask_ciu_name(s, answered.as_ref().map_or("", |c| short(&c.name)))?;
            let mut c = ask_rest(s, name, answered.as_ref())?;
            c.processor = ask_processor(s)?;
            if confirmed(s)? {
                break c;
            }
            answered = Some(c);
        };
        save(s, None, &c, "added")?;
        if !s.confirm(&format!("Add another {CIU}"))? {
            return Ok(());
        }
    }
}

fn choose(s: &mut Session, title: &str) -> Result<Option<Ciu>, Stop> {
    let mut cius = s.server.ecs.cius().unwrap_or_default();
    if cius.is_empty() {
        s.say("None")?;
        return Ok(None);
    }
    let names: Vec<&str> = cius.iter().map(|c| short(&c.name)).collect();
    let i = s.choose_default(title, &names, None)?;
    Ok(Some(cius.swap_remove(i)))
}

pub(super) fn change(s: &mut Session) -> Outcome {
    let Some(was) = choose(s, "Choose Communication Interface Unit to change")? else { return Ok(()) };
    let mut c = ask_rest(s, was.name.clone(), Some(&was))?;
    if was.boards == 2 && c.boards == 1 {
        s.say("Warning,  RS232C ports, if any, assigned to board B will be ignored.")?;
    }
    c.processor = ask_processor(s)?;
    if confirmed(s)? {
        save(s, Some(&was.name), &c, "changed")?;
    }
    Ok(())
}

/// The unit goes at once; Drongo keeps Services' booklet rule that its
/// ports go first, which the code of Services 11.2 no longer checks.
pub(super) fn delete(s: &mut Session) -> Outcome {
    let Some(c) = choose(s, "Choose Communication Interface Unit to delete")? else { return Ok(()) };
    let name = short(&c.name);
    if s.server.ecs.ports().unwrap_or_default().iter().any(|p| crate::ecs::ciu_slot(p.line).is_some_and(|(n, _)| n == c.number)) {
        return s.say(&format!("Delete all RS232C ports assigned to {name} before deleting {CIU}.")).map_err(Stop::from);
    }
    let _ = s.server.ecs.delete_ciu(&c.name);
    let _ = s.server.chs.delete_object(&crate::chs::Name::parse(&c.name, &crate::chs::Name::default()));
    s.say(&format!("Done.  {CIU} {name} has been deleted.")).map_err(Stop::from)
}

pub(super) fn list(s: &mut Session) -> Outcome {
    let cius = s.server.ecs.cius().unwrap_or_default();
    if cius.is_empty() {
        return s.say("None").map_err(Stop::from);
    }
    let net = super::super::format::number(u64::from(u32::from_be_bytes(s.server.here().net)));
    for c in cius {
        let processor = crate::prefix::profile::parse_processor(&c.processor).map_or_else(|| c.processor.clone(), super::super::format::processor);
        s.say(&format!(" {}  Net {net}, Processor {processor}, {}", short(&c.name), c.description))?;
    }
    Ok(())
}
