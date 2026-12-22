//! The External Mail Gateway's commands in the Mail Service context: Add,
//! Change, Delete, List and Show Foreign Gateway(s), Add, Delete and List
//! Foreign Domain(s), Change RS232C Port, Show RS232C Port Statistics and
//! Expunge Mail Gateway, as the Mail Service 10.0 booklet (610E02820)
//! describes them, with the Services 11.2 MailGateway message texts
//! (prompts, interval messages, transfer states).  A phone number is a
//! `host:port` in Drongo.

use super::super::{Access, Command, Context, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{MAX_DOMAIN, MAX_ORGANIZATION};
use crate::mail::gateway::{intervals, registration, parse_time, time_text, Foreign, Interval, Refused};
use crate::server::Run;
use std::sync::atomic::Ordering;

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::Mail)), access, when, run }
}

fn stopped(s: &Session) -> bool {
    s.server.state(Service::Mail) == Some(Run::Stopped)
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Foreign Domain", Access::Enabled, super::super::always, add_foreign_domain),
    cmd("Add Foreign Gateway", Access::Enabled, super::super::always, add_foreign_gateway),
    cmd("Change Foreign Gateway", Access::Enabled, super::super::always, change_foreign_gateway),
    cmd("Change RS232C Port", Access::Enabled, super::super::always, change_port),
    cmd("Delete Foreign Domain", Access::Enabled, super::super::always, delete_foreign_domain),
    cmd("Delete Foreign Gateway", Access::Enabled, super::super::always, delete_foreign_gateway),
    cmd("Expunge Mail Gateway", Access::Enabled, stopped, expunge),
    cmd("List Foreign Domains", Access::LoggedOn, super::super::always, list_foreign_domains),
    cmd("List Foreign Gateways", Access::LoggedOn, super::super::always, list_foreign_gateways),
    cmd("Show Foreign Gateway", Access::LoggedOn, super::super::always, show_foreign_gateway),
    cmd("Show RS232C Port Statistics", Access::LoggedOn, super::super::always, show_port_statistics),
];

fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

fn failed(s: &mut Session, e: &crate::prefix::Error) -> Outcome {
    say(s, &format!("Unexpected problem. ({e})"))
}

/// A phone number: Drongo dials and answers `host:port`.
fn ask_phone(s: &mut Session, prompt: &str) -> Result<Option<String>, Stop> {
    loop {
        let t = s.ask(prompt)?.trim().to_string();
        if t.is_empty() {
            return Ok(None);
        }
        if crate::rbs::run::dial_address(&t).is_some() {
            return Ok(Some(t));
        }
        s.say("Invalid address")?;
    }
}

/// A known foreign gateway's number, or why not.
fn known(s: &mut Session, prompt: &str) -> Result<Option<Foreign>, Stop> {
    let typed = s.ask(prompt)?.trim().to_string();
    if typed.is_empty() {
        return Ok(None);
    }
    match s.server.mail.foreign_gateway(&typed) {
        Ok(Some(f)) => Ok(Some(f)),
        Ok(None) => {
            s.say("No such foreign gateway is known to this Mail Service.")?;
            Ok(None)
        }
        Err(e) => {
            failed(s, &e)?;
            Ok(None)
        }
    }
}

fn ask_time(s: &mut Session, prompt: &str) -> Result<Option<u32>, Stop> {
    loop {
        let t = s.ask(prompt)?;
        if t.trim().is_empty() {
            return Ok(None);
        }
        if let Some(m) = parse_time(&t) {
            return Ok(Some(m));
        }
        s.say("Illegal Interval")?;
    }
}

/// A new interval's start and stop; split at midnight when it runs past.
fn ask_interval(s: &mut Session, start_prompt: &str, stop_prompt: &str) -> Result<Option<Vec<Interval>>, Stop> {
    let Some(start) = ask_time(s, start_prompt)? else { return Ok(None) };
    let Some(stop) = ask_time(s, stop_prompt)? else { return Ok(None) };
    let Some(v) = intervals(start, stop) else {
        s.say("Illegal Interval")?;
        return Ok(None);
    };
    if v.len() == 2 {
        s.say("Interval had to be split in two at midnight.")?;
    }
    Ok(Some(v))
}

fn add_foreign_gateway(s: &mut Session) -> Outcome {
    let Some(phone) = ask_phone(s, "Phone number")? else { return Ok(()) };
    let Some(v) = ask_interval(s, "Start time of calling interval", "Stop time of calling interval")? else { return say(s, "No Change Was Made") };
    if !s.confirm("Confirm")? {
        return say(s, "No Change Was Made");
    }
    match s.server.mail.add_foreign_gateway(&phone, &v) {
        Ok(Ok(())) => say(s, "Done."),
        Ok(Err(r)) => say(s, r.text()),
        Err(e) => failed(s, &e),
    }
}

const CHANGES: &[&str] = &["Add calling interval", "Change calling interval", "Delete calling interval", "Change foreign gateway phone number"];

fn change_foreign_gateway(s: &mut Session) -> Outcome {
    let Some(f) = known(s, "Phone number")? else { return Ok(()) };
    let items: Vec<String> = CHANGES.iter().map(|c| (*c).to_string()).collect();
    let Some(choice) = s.choose("Select one of the following", &items)? else { return say(s, "No Change Was Made") };
    let m = s.server.mail.clone();
    let r = match choice {
        0 => {
            let Some(v) = ask_interval(s, "Start time of new calling interval", "Stop time of new calling interval")? else { return say(s, "No Change Was Made") };
            if !s.confirm("Confirm")? {
                return say(s, "No Change Was Made");
            }
            m.add_intervals(&f.phone, &v)
        }
        1 => {
            let Some(start) = ask_time(s, "Start time of existing calling interval")? else { return say(s, "No Change Was Made") };
            if !f.intervals.iter().any(|i| i.start == start) {
                return say(s, "No such calling interval exists.");
            }
            let Some(v) = ask_interval(s, "Start time of new calling interval", "Stop time of new calling interval")? else { return say(s, "No Change Was Made") };
            if !s.confirm("Confirm")? {
                return say(s, "No Change Was Made");
            }
            // The old interval goes first so the new one may overlap it.
            match m.delete_interval(&f.phone, start) {
                Ok(Ok(())) => match m.add_intervals(&f.phone, &v) {
                    Ok(Err(r)) => {
                        let old = f.intervals.iter().filter(|i| i.start == start).copied().collect::<Vec<_>>();
                        let _ = m.add_intervals(&f.phone, &old);
                        Ok(Err(r))
                    }
                    other => other,
                },
                other => other,
            }
        }
        2 => {
            let Some(start) = ask_time(s, "Start time of existing calling interval")? else { return say(s, "No Change Was Made") };
            if !f.intervals.iter().any(|i| i.start == start) {
                return say(s, "No such calling interval exists.");
            }
            let last = f.intervals.len() == 1;
            if !s.confirm(if last { "Delete final calling interval.  Confirm" } else { "Confirm" })? {
                return say(s, "No Change Was Made");
            }
            m.delete_interval(&f.phone, start)
        }
        _ => {
            let Some(new) = ask_phone(s, "New number")? else { return say(s, "No Change Was Made") };
            if !s.confirm("Confirm")? {
                return say(s, "No Change Was Made");
            }
            m.renumber_foreign_gateway(&f.phone, &new)
        }
    };
    match r {
        Ok(Ok(())) => say(s, "Done."),
        Ok(Err(r)) => say(s, r.text()),
        Err(e) => failed(s, &e),
    }
}

fn delete_foreign_gateway(s: &mut Session) -> Outcome {
    let Some(f) = known(s, "Foreign Gateway (phone number)")? else { return Ok(()) };
    if !s.confirm("Confirm")? {
        return say(s, "No Change Was Made");
    }
    if !f.domains.is_empty() {
        s.say(&format!("Warning: {} foreign domain(s) are reached through this gateway and will be deleted.", f.domains.len()))?;
        if !s.confirm("Confirm")? {
            return say(s, "No Change Was Made");
        }
    }
    unregister(s, &f.domains);
    match s.server.mail.delete_foreign_gateway(&f.phone) {
        Ok(()) => say(s, "Done."),
        Err(e) => failed(s, &e),
    }
}

fn is_name_part(part: &str, longest: usize) -> bool {
    !part.is_empty() && part.len() <= longest && !part.contains([':', '*'])
}

/// `Domain:Organization`, each a name the Clearinghouse can hold.
fn ask_domain(s: &mut Session) -> Result<Option<String>, Stop> {
    loop {
        let t = s.ask("Foreign Domain name")?.trim().to_string();
        if t.is_empty() {
            return Ok(None);
        }
        match t.split_once(':').map(|(d, o)| (d.trim(), o.trim())) {
            Some((d, o)) if is_name_part(d, MAX_DOMAIN) && is_name_part(o, MAX_ORGANIZATION) => return Ok(Some(format!("{d}:{o}"))),
            _ => s.say("Must be of the form Domain:Organization")?,
        }
    }
}

/// Take this Mail Service off the Clearinghouse entries of foreign domains
/// it no longer is a gateway to.
fn unregister(s: &Session, domains: &[String]) {
    for (d, o) in domains.iter().filter_map(|d| d.split_once(':')) {
        let _ = registration::delete(&s.server.chs, d, o, &super::here(&s.server));
    }
}

fn add_foreign_domain(s: &mut Session) -> Outcome {
    let Some(domain) = ask_domain(s)? else { return Ok(()) };
    let (d, o) = domain.split_once(':').unwrap_or_default();
    if s.server.chs.domain_exists(o, d) {
        return say(s, "Message domain is served locally.");
    }
    if registration::gateways(&s.server.chs, d, o).is_some() {
        return say(s, Refused::DomainServed.text());
    }
    let Some(f) = known(s, "Foreign Gateway (phone number)")? else { return Ok(()) };
    if !s.confirm("Confirm")? {
        return say(s, "No Change Was Made");
    }
    match s.server.mail.add_foreign_domain(&domain, &f.phone) {
        Ok(Ok(())) => match registration::add(&s.server.chs, d, o, &super::here(&s.server)) {
            Ok(()) => say(s, "Done."),
            Err(_) => {
                let _ = s.server.mail.delete_foreign_domain(&domain);
                say(s, "Could not add gateway info to the Clearinghouse.")
            }
        },
        Ok(Err(r)) => say(s, r.text()),
        Err(e) => failed(s, &e),
    }
}

fn delete_foreign_domain(s: &mut Session) -> Outcome {
    let Some(domain) = ask_domain(s)? else { return Ok(()) };
    if s.server.mail.foreign_domain(&domain).is_none() {
        return say(s, "No such message domain is known to this mail service.");
    }
    if !s.confirm("Confirm")? {
        return say(s, "No Change Was Made");
    }
    unregister(s, std::slice::from_ref(&domain));
    match s.server.mail.delete_foreign_domain(&domain) {
        Ok(_) => say(s, "Done."),
        Err(e) => failed(s, &e),
    }
}

fn list_foreign_domains(s: &mut Session) -> Outcome {
    let v = s.server.mail.foreign_domains().unwrap_or_default();
    if v.is_empty() {
        return say(s, "None found.");
    }
    let mut t = String::from("Foreign Domains:\n");
    for (d, phone) in v {
        t.push_str(&format!("        {d}  Phone number: {phone}\n"));
    }
    s.term.put(&t).map_err(Stop::from)
}

fn list_foreign_gateways(s: &mut Session) -> Outcome {
    let v = s.server.mail.foreign_gateways().unwrap_or_default();
    if v.is_empty() {
        return say(s, "None found.");
    }
    let t: String = v.iter().map(|p| format!("Phone number: {p}\n")).collect();
    s.term.put(&t).map_err(Stop::from)
}

/// A gateway's transfer lines: in progress, last attempt, last success.
pub fn transfer_text(m: &crate::mail::Store, f: &Foreign) -> String {
    let when = |t: Option<i64>| t.map_or_else(|| "None".to_string(), super::super::commands::local_date);
    let mut t = String::new();
    if m.calling(&f.phone) {
        t.push_str("Transfer in progress.\n");
    }
    match &f.failure {
        Some(why) => t.push_str(&format!(" Last attempted transfer failed: {}\nFailure reason: {why}\n", when(f.last_attempt))),
        None => t.push_str(&format!("Last attempted transfer: {}\n", when(f.last_attempt))),
    }
    t.push_str(&format!("Last successful transfer: {}\n", when(f.last_success)));
    t
}

/// Show Foreign Gateway's screen.
pub fn foreign_text(m: &crate::mail::Store, f: &Foreign) -> String {
    let mut t = format!("Phone number: {}\nCalling intervals:\n", f.phone);
    if f.intervals.is_empty() {
        t.push_str("None\n");
    }
    for i in &f.intervals {
        t.push_str(&format!("Start time: {};  Stop time: {}\n", time_text(i.start), time_text(i.stop)));
    }
    t.push_str("Foreign Domains:\n");
    if f.domains.is_empty() {
        t.push_str("None\n");
    }
    for d in &f.domains {
        t.push_str(&format!("        {d}\n"));
    }
    t.push_str(&transfer_text(m, f));
    t
}

fn show_foreign_gateway(s: &mut Session) -> Outcome {
    let Some(f) = known(s, "Foreign Gateway (phone number)")? else { return Ok(()) };
    let t = foreign_text(&s.server.mail, &f);
    s.term.put(&t).map_err(Stop::from)
}

const DIALERS: &[&str] = &["RS366", "Hayes command set"];

fn change_port(s: &mut Session) -> Outcome {
    let cur = s.server.mail.local_gateway();
    let phone = loop {
        let t = s.ask_default("Local gateway phone number", cur.as_ref().map_or("", |c| c.0.as_str()))?.trim().to_string();
        if t.is_empty() {
            return say(s, "No Change Was Made");
        }
        if crate::rbs::run::dial_address(&t).is_some() {
            break t;
        }
        s.say("Invalid address")?;
    };
    let items: Vec<String> = DIALERS.iter().map(|d| (*d).to_string()).collect();
    let at = cur.as_ref().and_then(|c| DIALERS.iter().position(|d| *d == c.1)).unwrap_or(0);
    let dialer = s.choose("Select dialer type", &items)?.unwrap_or(at);
    if !s.confirm("Confirm the above changes")? {
        return say(s, "No Change Was Made");
    }
    if let Err(e) = s.server.mail.set_local_gateway(&phone, DIALERS[dialer]) {
        return failed(s, &e);
    }
    if s.server.state(Service::Mail) == Some(Run::Started) {
        crate::mail::gateway::listen(&s.server);
    }
    say(s, "Done.")
}

fn show_port_statistics(s: &mut Session) -> Outcome {
    let items = vec!["Mail Gateway Statistics".to_string(), "HDLC Statistics".to_string()];
    let Some(choice) = s.choose("Select type of statistics", &items)? else { return Ok(()) };
    let g = &s.server.mail.gateway;
    let n = |a: &std::sync::atomic::AtomicU64| a.load(Ordering::Relaxed);
    let t = if choice == 0 {
        let port = s.server.mail.local_gateway().map_or_else(|| "None".to_string(), |(p, d)| format!("{p} ({d})"));
        format!(
            "Mail Gateway forwarding port\nLocal gateway phone number: {port}\n{} messages sent\n{} messages received\n",
            n(&g.messages_sent),
            n(&g.messages_received)
        )
    } else {
        // Drongo's line is TCP: no HDLC frames, so only the counts a TCP
        // line has.
        format!("{} link timeouts\n{} bytes sent\n{} bytes received\n", n(&g.link_failures), n(&g.bytes_sent), n(&g.bytes_received))
    };
    s.term.put(&t).map_err(Stop::from)
}

fn expunge(s: &mut Session) -> Outcome {
    if !s.confirm("Expunge Mail Gateway.  Confirm")? {
        return say(s, "No Change Was Made");
    }
    let domains: Vec<String> = s.server.mail.foreign_domains().unwrap_or_default().into_iter().map(|(d, _)| d).collect();
    unregister(s, &domains);
    match s.server.mail.expunge_gateway() {
        Ok(()) => say(s, "The local gateway has been expunged."),
        Err(e) => failed(s, &e),
    }
}

#[cfg(test)]
mod tests;
