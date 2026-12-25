//! The X.400 half of the External Mail Gateway's commands, with the
//! dialogues of Services 11.2 (`MGWExtInterfaceImplA` to `C`): the
//! gateway's own info, the partners mail is exchanged with, and the message
//! domains that are reached through them.  The telephone half of these
//! commands is `gateway`'s Foreign Gateways and Domains.
//!
//! Services asks whether a partner is reached by X.25 or a local area
//! network, and for the network addresses these need.  Drongo has TCP
//! alone, so an NSAP is a `host:port` and those questions are left out.

use super::gateway::{cmd, confirm, error, known_or, say, section, told, transfers_text};
use super::{started, stopped};
use crate::exec::input::Echo;
use crate::exec::{always, Access, Command, Outcome, Session, Stop};
use crate::mail::gateway::x400::rts::Agent;
use crate::mail::gateway::x400::{MessageDomain, Own, Partner, Reach, Refused};
use std::ops::RangeInclusive;

pub static COMMANDS: &[Command] = &[
    cmd("Add Mail Gateway Info", Access::Enabled, stopped, add_info),
    cmd("Add Message Domain", Access::Enabled, started, add_domain),
    cmd("Add Partner", Access::Enabled, started, add_partner),
    cmd("Change Code Name", Access::Enabled, started, change_code_name),
    cmd("Change Mail Gateway Info", Access::Enabled, stopped, change_info),
    cmd("Change Partner", Access::Enabled, started, change_partner),
    cmd("Delete Mail Gateway Info", Access::Enabled, stopped, delete_info),
    cmd("Delete Message Domain", Access::Enabled, always, delete_domain),
    cmd("Delete Partner", Access::Enabled, always, delete_partner),
    cmd("List Partners", Access::LoggedOn, always, list_partners),
    cmd("Show Mail Gateway Info", Access::LoggedOn, always, show_info),
    cmd("Show Message Domain", Access::LoggedOn, always, show_domain),
    cmd("Show Partner", Access::LoggedOn, always, show_partner),
];

const NO_INFO: &str = "No mail gateway initialized.";
const ADMINISTRATION: &str = "Administration Management Domain";
const PRIVATE: &str = "Private Management Domain";
const ORGANIZATION: &str = "Foreign Organization";

/// The longest answers each question takes.
const CODE: RangeInclusive<usize> = 1..=86;
const SELECTOR: RangeInclusive<usize> = 0..=74;
const COUNTRY: RangeInclusive<usize> = 1..=3;
const DOMAIN: RangeInclusive<usize> = 1..=16;
const ORGANIZATION_NAME: RangeInclusive<usize> = 1..=64;
const AGENT: RangeInclusive<usize> = 0..=32;
const PASSWORD: usize = 64;

fn ask(s: &mut Session, prompt: &str, length: RangeInclusive<usize>, default: &str) -> Result<String, Stop> {
    s.ask_until(prompt, default, |t| match t.chars().count() {
        n if n < *length.start() => Err("Minimum number of characters is 1"),
        n if n > *length.end() => Err("Too many characters"),
        _ => Ok(t.to_string()),
    })
}

fn ask_address(s: &mut Session, prompt: &str, default: &str) -> Result<String, Stop> {
    s.ask_until(prompt, default, |t| crate::rbs::run::dial_address(t).ok_or("Invalid address"))
}

fn ask_password(s: &mut Session, prompt: &str) -> Result<String, Stop> {
    loop {
        let t = s.ask_with(prompt, Echo::Hidden)?;
        if t.chars().count() <= PASSWORD {
            return Ok(t);
        }
        s.say("Too many characters")?;
    }
}

/// This gateway's own info; the command ends when there is none.
fn own(s: &mut Session) -> Result<Option<Own>, Stop> {
    let own = s.server.mail.x400_own();
    known_or(s, own, NO_INFO)
}

/// The partner whose code name is typed.
fn ask_partner(s: &mut Session, prompt: &str) -> Result<Option<Partner>, Stop> {
    let code = ask(s, prompt, CODE, "")?;
    let p = s.server.mail.x400_partner(&code).ok().flatten();
    known_or(s, p, Refused::NoSuchPartner.text())
}

fn find_domain(s: &Session, code: &str) -> Option<MessageDomain> {
    s.server.mail.x400_domains().unwrap_or_default().into_iter().find(|d| d.code.eq_ignore_ascii_case(code))
}

fn ask_info(s: &mut Session, old: &Own) -> Result<Own, Stop> {
    Ok(Own {
        selector: ask(s, "Enter local TSAP selector (CR for NULL)", SELECTOR, &old.selector)?,
        address: ask_address(s, "Enter local NSAP", &old.address)?,
        country: ask(s, "Enter your Country name", COUNTRY, &old.country)?,
        private: ask(s, "Enter your Private Management Domain name", DOMAIN, &old.private)?,
        agent: Agent { name: ask(s, "Enter your MTA name (CR for NULL)", AGENT, &old.agent.name)?, password: ask_password(s, "Enter your MTA password (CR for NULL)")? },
    })
}

fn add_info(s: &mut Session) -> Outcome {
    if s.server.mail.x400_own().is_some() {
        return error(s, "No Change Was Made");
    }
    let new = ask_info(s, &Own::default())?;
    let r = s.server.mail.set_x400_own(Some(&new));
    told(s, r.map(Ok::<_, Refused>))
}

fn change_info(s: &mut Session) -> Outcome {
    let Some(old) = own(s)? else { return Ok(()) };
    let new = ask_info(s, &old)?;
    let r = s.server.mail.set_x400_own(Some(&new));
    told(s, r.map(Ok::<_, Refused>))
}

fn delete_info(s: &mut Session) -> Outcome {
    if own(s)?.is_none() {
        return Ok(());
    }
    s.say("Warning: The associated partners and domains will be deleted.")?;
    confirm(s, "Confirm")?;
    let r = s.server.mail.expunge_x400();
    told(s, r.map(Ok::<_, Refused>))
}

/// A name, or that it is empty.
fn or_null(t: &str) -> &str {
    if t.trim().is_empty() { "(NULL)" } else { t }
}

/// What this gateway or a partner is reached and known by.  The password
/// isn't shown, which Services does.
fn agent_text(selector: &str, address: &str, agent: &Agent) -> String {
    let password = if agent.password.is_empty() { "(NULL)".into() } else { "*".repeat(agent.password.chars().count()) };
    format!("TSAP Selector: {}\nNSAP: {address}\nMTA name: {}\nMTA password: {password}\n", or_null(selector), or_null(&agent.name))
}

fn show_info(s: &mut Session) -> Outcome {
    let Some(o) = own(s)? else { return Ok(()) };
    let administration = s.server.mail.x400_domain(&o).administration;
    let t = format!("Country name: {}\n{ADMINISTRATION} name: {}\n{PRIVATE} name: {}\n", o.country, or_null(&administration), o.private);
    s.term.put(&(t + &agent_text(&o.selector, &o.address, &o.agent)))?;
    say(s, "Done.")
}

fn add_partner(s: &mut Session) -> Outcome {
    if own(s)?.is_none() {
        return Ok(());
    }
    let p = Partner {
        code: ask(s, "Enter code name", CODE, "")?,
        selector: ask(s, "Enter remote TSAP selector (CR for NULL)", SELECTOR, "")?,
        address: ask_address(s, "Enter remote NSAP", "")?,
        agent: Agent { name: ask(s, "Enter remote MTA name (CR for NULL)", AGENT, "")?, password: ask_password(s, "Enter remote MTA password (CR for NULL)")? },
        ..Partner::default()
    };
    let r = s.server.mail.add_x400_partner(&p);
    told(s, r)
}

fn change_partner(s: &mut Session) -> Outcome {
    let Some(mut p) = ask_partner(s, "Enter code name")? else { return Ok(()) };
    if s.choose_default("Select one of the following", &["Change remote address", "Change MTA name"], None)? == 0 {
        p.selector = ask(s, "Enter remote TSAP selector (CR for NULL)", SELECTOR, &p.selector)?;
        p.address = ask_address(s, "New remote NSAP", &p.address)?;
    } else {
        p.agent = Agent { name: ask(s, "New MTA name (CR for NULL)", AGENT, &p.agent.name)?, password: ask_password(s, "New MTA password (CR for NULL)")? };
    }
    let r = s.server.mail.change_x400_partner(&p);
    told(s, r)
}

fn change_code_name(s: &mut Session) -> Outcome {
    let old = ask(s, "Enter existing code name", CODE, "")?;
    let new = ask(s, "Enter new code name", CODE, "")?;
    let r = s.server.mail.rename_x400(&old, &new);
    told(s, r)
}

fn delete_partner(s: &mut Session) -> Outcome {
    let code = ask(s, "Enter code name", CODE, "")?;
    confirm(s, "Confirm")?;
    if find_domain(s, &code).is_some() {
        return error(s, "Code name must be a partner.");
    }
    if s.server.mail.x400_domains().unwrap_or_default().iter().any(|d| d.partner.eq_ignore_ascii_case(&code)) {
        s.say("Warning: There are still message domains attached.")?;
        confirm(s, "Confirm")?;
    }
    let r = s.server.mail.delete_x400_partner(&code);
    told(s, r)
}

fn add_domain(s: &mut Session) -> Outcome {
    let Some(own) = own(s)? else { return Ok(()) };
    let code = ask(s, "Enter code name", CODE, "")?;
    let kind = s.choose_default("Select one of the following", &[ADMINISTRATION, PRIVATE, ORGANIZATION], None)?;
    if kind == 0 && s.server.mail.x400_domains().unwrap_or_default().iter().any(|d| matches!(d.reach, Reach::Administration(_))) {
        return error(s, Refused::AdministrationExists.text());
    }
    let Some(partner) = ask_partner(s, "Enter code name of partner through which mail will be routed")? else { return Ok(()) };
    // A foreign organization is one of this gateway's own private domain.
    let country = if kind == 2 { own.country } else { ask(s, "Enter remote country name", COUNTRY, "")? };
    let reach = match kind {
        0 => Reach::Administration(ask(s, "Enter remote Administration Management Domain", DOMAIN, "")?),
        1 => Reach::Private {
            administration: ask(s, "Enter remote Administration Management Domain (CR for NULL)", 0..=*DOMAIN.end(), "")?,
            private: ask(s, "Enter remote Private Management Domain", DOMAIN, "")?,
        },
        _ => Reach::Organization(ask(s, "Enter remote Foreign Organization", ORGANIZATION_NAME, "")?),
    };
    let first = matches!(reach, Reach::Administration(_));
    let r = s.server.mail.add_x400_domain(&MessageDomain { code, partner: partner.code, country, reach });
    if first && matches!(r, Ok(Ok(()))) {
        s.say("The local gateway Administration Management Domain has been replaced.")?;
    }
    told(s, r)
}

fn delete_domain(s: &mut Session) -> Outcome {
    let code = ask(s, "Enter code name", CODE, "")?;
    confirm(s, "Confirm")?;
    if s.server.mail.x400_partner(&code).is_ok_and(|p| p.is_some()) {
        return error(s, "Code name must be a message domain.");
    }
    let r = s.server.mail.delete_x400_domain(&code);
    told(s, r)
}

fn list_partners(s: &mut Session) -> Outcome {
    let pattern = ask(s, "Pattern", CODE, "")?;
    let m = &s.server.mail;
    let domains = m.x400_domains().unwrap_or_default();
    let mut t = String::new();
    for p in m.x400_partners().unwrap_or_default().iter().filter(|p| crate::store::pattern(&pattern, &p.code)) {
        t.push_str(&format!("{}:\n        Message domains served:\n", p.code));
        let behind: Vec<_> = domains.iter().filter(|d| d.partner.eq_ignore_ascii_case(&p.code)).collect();
        for d in &behind {
            let kind = match d.reach {
                Reach::Administration(_) => ADMINISTRATION,
                Reach::Private { .. } => PRIVATE,
                Reach::Organization(_) => ORGANIZATION,
            };
            t.push_str(&format!("             {}:  {kind}\n", d.code));
        }
        if behind.is_empty() {
            t.push_str("             None\n");
        }
    }
    s.term.put(if t.is_empty() { "None found.\n" } else { &t })?;
    say(s, "Done.")
}

fn show_domain(s: &mut Session) -> Outcome {
    let code = ask(s, "Enter code name", CODE, "")?;
    let d = find_domain(s, &code);
    let Some(d) = known_or(s, d, Refused::NoSuchDomain.text())? else { return Ok(()) };
    let own = s.server.mail.x400_own().unwrap_or_default();
    let mut t = match &d.reach {
        Reach::Administration(a) => format!("{ADMINISTRATION} name: {a}\n\n"),
        Reach::Private { administration, private } => format!("{PRIVATE} name: {private}\n\n{ADMINISTRATION} name: {}\n", or_null(administration)),
        Reach::Organization(o) => format!("{ORGANIZATION} name: {o}\n\n{PRIVATE} name: {}\n{ADMINISTRATION} name: {}\n", own.private, or_null(&s.server.mail.x400_domain(&own).administration)),
    };
    t.push_str(&format!("Country name: {}\nServed by: {}\n", d.country, d.partner));
    s.term.put(&t)?;
    say(s, "Done.")
}

/// A partner's transfers are Drongo's addition: Services shows those of a
/// partner by telephone only.
fn show_partner(s: &mut Session) -> Outcome {
    let Some(p) = ask_partner(s, "Enter code name")? else { return Ok(()) };
    let m = &s.server.mail;
    let domains = m.x400_domains().unwrap_or_default().into_iter().filter(|d| d.partner.eq_ignore_ascii_case(&p.code)).map(|d| d.code);
    let t = agent_text(&p.selector, &p.address, &p.agent) + &section("Message domains served:", domains) + &transfers_text(m.waits_for(&p.line()), &p.transfers);
    s.term.put(&t)?;
    say(s, "Done.")
}

#[cfg(test)]
mod tests;
