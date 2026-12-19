//! List, Show and Set Software Options, with the Services 11.2 words.

use super::{format, Access, Command, Echo, Outcome, Session, Stop};
use crate::prefix::options::{self, GROUPS, LOCKED, SECTION};
use crate::time::{host_utc_offset, DateTime};

const fn cmd(words: &'static str, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: None, access: Access::Enabled, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[cmd("List Software Options", list), cmd("Set Software Options", set), cmd("Show Software Options", list)];

/// A group's Software Serial Number: Drongo makes one from the group and
/// the processor number, as each Xerox server had its own.
fn serial(group: usize, processor: [u8; 6]) -> String {
    let n = processor.iter().fold(u64::try_from(group).unwrap_or(0) + 1, |a, &b| a.wrapping_mul(131).wrapping_add(u64::from(b)));
    format!("{:04}-{:04}-{:04}", n % 10_000, n / 10_000 % 10_000, n / 100_000_000 % 10_000)
}

/// What List Software Options shows: the serial numbers, when the
/// options were locked, the processor number, then each group's options
/// that are on.
pub fn listing(s: &Session) -> String {
    let p = &s.server.prefix;
    let processor = s.server.processor();
    let mut out = "The Software Serial Numbers for this machine are:\n".to_string();
    for (i, g) in GROUPS.iter().enumerate() {
        out.push_str(&format!("   {}: {}\n", g.name, serial(i, processor)));
    }
    if let Some(t) = p.get(SECTION, LOCKED).and_then(|v| v.parse::<i64>().ok()) {
        out.push_str(&format!("Software locked on {}\n", format::date(DateTime::from_unix(t + host_utc_offset()))));
    }
    out.push_str(&format!("The processor number is {}\n", format::processor(processor)));
    let mut any = false;
    for g in GROUPS {
        let on: Vec<&str> = g.options.iter().copied().filter(|o| p.option_enabled(o)).collect();
        if !on.is_empty() {
            any = true;
            out.push_str(&format!("\n{}\n", g.name));
            for o in on {
                out.push_str(&format!("   {o}\n"));
            }
        }
    }
    if !any {
        out.push_str("There are no software options enabled on this machine.\n");
    }
    out
}

fn list(s: &mut Session) -> Outcome {
    let text = listing(s);
    s.term.put(&text).map_err(Stop::from)
}

fn set(s: &mut Session) -> Outcome {
    let text = listing(s);
    s.term.put(&text)?;
    s.say("The software to be configured on this machine is provided under\na prearranged agreement with Xerox.  Attempts to configure any\nsoftware not authorized by Xerox will be in violation of the agreement.")?;
    if !s.confirm("Confirm?")? {
        return Ok(());
    }
    s.say("Product groups to be configured")?;
    let names: Vec<String> = GROUPS.iter().map(|g| g.name.to_string()).collect();
    let groups = s.choose_many(&names)?;
    if groups.is_empty() {
        return Ok(());
    }
    s.say(match groups.len() {
        1 => "One password is required to configure options in that product group.",
        2 => "Two passwords are required to configure options in those product groups.",
        _ => "Three passwords are required to configure options in those product groups.",
    })?;
    for &g in &groups {
        // Drongo takes any password: there is no Software Control Center
        // left to give one.
        loop {
            let pw = s.ask_with(&format!("Enter password for {}", GROUPS[g].name), Echo::Hidden)?;
            if !pw.is_empty() {
                break;
            }
            s.say("Invalid number or set of chars in password")?;
        }
    }
    s.say("For each option listed, type Y to select the\noption for this machine.  Type N to omit the option.")?;
    let mut chosen: Vec<(&str, bool)> = Vec::new();
    for &g in &groups {
        for o in GROUPS[g].options {
            chosen.push((o, s.confirm(o)?));
        }
    }
    for (o, on) in &chosen {
        if *on {
            s.say(&format!("   {o}"))?;
        }
    }
    if !s.confirm("OK to lock this Software now?")? {
        return Ok(());
    }
    s.say("Locking...")?;
    let p = &s.server.prefix;
    for (o, on) in chosen {
        if p.set_option(o, on).is_err() {
            return s.say("Unable to access the PF file (Probably a software error)").map_err(Stop::from);
        }
    }
    let _ = p.set(SECTION, LOCKED, &DateTime::now().unix_seconds().to_string());
    s.say("Configuration completed.").map_err(Stop::from)
}

/// Why a service can't be activated or run, if its option is off.
pub fn refused(s: &Session, svc: crate::catalog::Service) -> Option<String> {
    (!s.server.prefix.licensed(svc)).then(|| format!("{}: This product is not currently valid", options::option_of(svc).unwrap_or_default()))
}

#[cfg(test)]
mod tests;
