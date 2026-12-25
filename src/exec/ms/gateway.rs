//! The External Mail Gateway's commands in the Mail Service context: Add,
//! Change, Delete, List and Show Foreign Gateway(s), Add, Delete and List
//! Foreign Domain(s), Change RS232C Port, Show RS232C Port Statistics and
//! Expunge Mail Gateway.  Their dialogues are those of Services 11.0's
//! `MGWExtInterfaceImpl`, which are the Mail Service 10.0 booklet's
//! (610E02820), with its MailGateway message texts; that the domain is this
//! server's own and the dialer are Services 11.2's.  A phone number is a
//! `host:port` in Drongo, or `!name` for a gateway reached over the
//! internetwork.

use super::super::{Access, Command, Context, Outcome, Session, Stop};
use super::{started, stopped};
use crate::catalog::Service;
use crate::chs::{MAX_DOMAIN, MAX_ORGANIZATION};
use crate::mail::gateway::{intervals, registration, time_text, Foreign, Interval, Refused, Transfers, NETWORK_MARK};
use crate::server::Run;
use crate::xns::mail::gateway as network;
use std::sync::atomic::Ordering;

pub(super) const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::Mail)), access, when, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Foreign Domain", Access::Enabled, started, add_foreign_domain),
    cmd("Add Foreign Gateway", Access::Enabled, started, add_foreign_gateway),
    cmd("Change Foreign Gateway", Access::Enabled, started, change_foreign_gateway),
    cmd("Change RS232C Port", Access::Enabled, started, change_port),
    cmd("Delete Foreign Domain", Access::Enabled, started, delete_foreign_domain),
    cmd("Delete Foreign Gateway", Access::Enabled, started, delete_foreign_gateway),
    cmd("Expunge Mail Gateway", Access::Enabled, stopped, expunge),
    cmd("List Foreign Domains", Access::LoggedOn, super::super::always, list_foreign_domains),
    cmd("List Foreign Gateways", Access::LoggedOn, super::super::always, list_foreign_gateways),
    cmd("Show Foreign Gateway", Access::LoggedOn, super::super::always, show_foreign_gateway),
    cmd("Show RS232C Port Statistics", Access::LoggedOn, super::super::always, show_port_statistics),
];

const NOT_KNOWN: &str = "No such Foreign Gateway is known to this Mail Service.";
const NONE_FOUND: &str = "None found.";

pub(super) fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

pub(super) fn error(s: &mut Session, text: &str) -> Outcome {
    say(s, &format!("ERROR: {text}"))
}

/// How a change went, as the last line of its command.
pub(super) fn told<R: std::fmt::Display>(s: &mut Session, r: crate::mail::Result<Result<(), R>>) -> Outcome {
    match r {
        Ok(Ok(())) => say(s, "Done."),
        Ok(Err(r)) => error(s, &r.to_string()),
        Err(e) => error(s, &format!("Unexpected problem. ({e})")),
    }
}

/// A question whose No gives the command up.
pub(super) fn confirm(s: &mut Session, question: &str) -> Outcome {
    if s.confirm(question)? { Ok(()) } else { Err(Stop::Cancel) }
}

/// A phone number as it is kept: Drongo dials and answers `host:port`;
/// `!` before a name or a network address goes over the internetwork.
fn ask_phone(s: &mut Session, prompt: &str, default: &str) -> Result<String, Stop> {
    let typed = s.ask_until(prompt, default, |t| match t {
        t if t.starts_with(NETWORK_MARK) || crate::rbs::run::dial_address(t).is_some() => Ok(t.to_string()),
        _ => Err("Invalid address"),
    })?;
    let Some(name) = typed.strip_prefix(NETWORK_MARK) else { return Ok(typed) };
    if let Err(why) = network::address(&s.server, name) {
        s.say(why)?;
        return Err(Stop::Cancel);
    }
    Ok(network::number(&s.server, name))
}

/// The number of a gateway that should be known, and it if it is.
fn ask_known(s: &mut Session, prompt: &str) -> Result<Option<Foreign>, Stop> {
    let typed = s.ask_needed(prompt, "")?;
    let phone = typed.strip_prefix(NETWORK_MARK).map(|n| network::number(&s.server, n)).unwrap_or(typed);
    Ok(s.server.mail.foreign_gateway(&phone).ok().flatten())
}

fn known(s: &mut Session, prompt: &str) -> Result<Option<Foreign>, Stop> {
    let f = ask_known(s, prompt)?;
    known_or(s, f, NOT_KNOWN)
}

/// What was looked up, saying so when there is none.
pub(super) fn known_or<T>(s: &mut Session, found: Option<T>, none: &str) -> Result<Option<T>, Stop> {
    if found.is_none() {
        error(s, none)?;
    }
    Ok(found)
}

/// A time of day, or a length of time, in minutes.
fn ask_minutes(s: &mut Session, prompt: &str) -> Result<u32, Stop> {
    s.ask_until(prompt, "", |a| crate::xtime::parse_clock(a).map(|t| t / 60).ok_or("Invalid time"))
}

/// A calling interval's start and length.
fn ask_interval(s: &mut Session) -> Result<(u32, u32), Stop> {
    Ok((ask_minutes(s, "Start time of calling interval")?, ask_minutes(s, "Length of calling interval")?))
}

/// The calling intervals that a start and a length make, saying so when
/// they are two.
fn made(s: &mut Session, (start, length): (u32, u32)) -> Result<Option<Vec<Interval>>, Stop> {
    let v = intervals(start, length);
    match v.as_deref() {
        None => error(s, "Illegal Interval")?,
        Some([_, _]) => say(s, "Interval had to be split in two at midnight.")?,
        Some(_) => {}
    }
    Ok(v)
}

fn add_foreign_gateway(s: &mut Session) -> Outcome {
    let phone = ask_phone(s, "Phone number", "")?;
    if s.server.mail.foreign_gateway(&phone).is_ok_and(|f| f.is_some()) {
        return error(s, Refused::Known.text());
    }
    let typed = ask_interval(s)?;
    let Some(v) = made(s, typed)? else { return Ok(()) };
    let r = s.server.mail.add_foreign_gateway(&phone, &v);
    told(s, r)
}

const CHANGES: &[&str] = &["Add, change or delete calling interval", "Change foreign gateway phone number"];

fn change_foreign_gateway(s: &mut Session) -> Outcome {
    let Some(f) = known(s, "Phone number")? else { return Ok(()) };
    s.term.put(&intervals_text(&f))?;
    if s.choose_default("Select one of the following", CHANGES, None)? == 0 {
        return change_interval(s, &f);
    }
    let new = ask_phone(s, "New number", &f.phone)?;
    if new.eq_ignore_ascii_case(&f.phone) {
        s.say("No Change Was Made")?;
        return Err(Stop::Cancel);
    }
    confirm(s, "Change phone number.  Confirm")?;
    let r = s.server.mail.renumber_foreign_gateway(&f.phone, &new);
    told(s, r)
}

/// What a start and a length ask for: an interval that starts then goes
/// with a length of 0, and changes with another.
fn change_interval(s: &mut Session, f: &Foreign) -> Outcome {
    let (start, length) = ask_interval(s)?;
    let m = s.server.mail.clone();
    let old = f.intervals.iter().find(|i| i.start == start);
    match (old, length) {
        (None, 0) => return error(s, Refused::NoSuchInterval.text()),
        (None, _) => confirm(s, "Add calling interval.  Confirm")?,
        (Some(_), 0) => {
            confirm(s, "Delete calling interval.  Confirm")?;
            return told(s, m.delete_interval(&f.phone, start));
        }
        (Some(_), _) => confirm(s, "Change calling interval.  Confirm")?,
    }
    let Some(new) = made(s, (start, length))? else { return Ok(()) };
    // The old interval goes first so that the new one may overlap it, and
    // comes back if the new one can't be had.
    if old.is_some() {
        if let Err(e) = m.delete_interval(&f.phone, start) {
            return told::<Refused>(s, Err(e));
        }
    }
    let r = m.add_intervals(&f.phone, &new);
    if let (Some(old), Ok(Err(_)) | Err(_)) = (old, &r) {
        let _ = m.add_intervals(&f.phone, &[*old]);
    }
    told(s, r)
}

fn delete_foreign_gateway(s: &mut Session) -> Outcome {
    let f = ask_known(s, "Phone number")?;
    confirm(s, "Confirm")?;
    let Some(f) = f else { return error(s, NOT_KNOWN) };
    if !f.domains.is_empty() {
        s.say("Warning: Foreign Gateway still has Foreign Domain Attached.")?;
        confirm(s, "Confirm")?;
    }
    unregister(s, &f.domains);
    let r = s.server.mail.delete_foreign_gateway(&f.phone);
    told(s, r.map(Ok::<_, Refused>))
}

fn is_name_part(part: &str, longest: usize) -> bool {
    !part.is_empty() && part.len() <= longest && !part.contains([':', '*'])
}

/// `Domain:Organization`, each a name the Clearinghouse can hold.
fn ask_domain(s: &mut Session) -> Result<(String, String), Stop> {
    loop {
        let t = s.ask_needed("Foreign Domain name", "")?;
        match t.split_once(':').map(|(d, o)| (d.trim(), o.trim())) {
            Some((d, o)) if is_name_part(d, MAX_DOMAIN) && is_name_part(o, MAX_ORGANIZATION) => return Ok((d.into(), o.into())),
            _ => {
                s.say("NSName error")?;
                s.say("Must be of the form Domain:Organization")?;
            }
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
    let (d, o) = ask_domain(s)?;
    let domain = format!("{d}:{o}");
    let Some(f) = known(s, "Foreign Gateway (phone number)")? else { return Ok(()) };
    if s.server.chs.domain_exists(&o, &d) {
        return error(s, "Message domain is served locally.");
    }
    if s.server.mail.foreign_domain(&domain).is_some() {
        return error(s, Refused::DomainServed.text());
    }
    if registration::gateways(&s.server.chs, &d, &o).is_some() {
        s.say("Warning: Foreign domain already served by some mail service")?;
        confirm(s, "Add foreign domain.  Confirm")?;
    }
    let mut r = s.server.mail.add_foreign_domain(&domain, &f.phone);
    if matches!(r, Ok(Ok(()))) && registration::add(&s.server.chs, &d, &o, &super::here(&s.server)).is_err() {
        r = s.server.mail.delete_foreign_domain(&domain).map(|_| Err(Refused::Clearinghouse));
    }
    told(s, r)
}

fn delete_foreign_domain(s: &mut Session) -> Outcome {
    let (d, o) = ask_domain(s)?;
    let domain = format!("{d}:{o}");
    confirm(s, "Confirm")?;
    if s.server.mail.foreign_domain(&domain).is_none() {
        return error(s, "No such foreign domain is served by this mail service.");
    }
    unregister(s, std::slice::from_ref(&domain));
    let r = s.server.mail.delete_foreign_domain(&domain);
    told(s, r.map(|_| Ok::<_, Refused>(())))
}

/// A listing, or that there is nothing to list.
fn listed(s: &mut Session, lines: impl Iterator<Item = String>) -> Outcome {
    let t: String = lines.map(|l| l + "\n").collect();
    if t.is_empty() {
        return say(s, NONE_FOUND);
    }
    s.term.put(&t).map_err(Stop::from)
}

fn list_foreign_domains(s: &mut Session) -> Outcome {
    let v = s.server.mail.foreign_domains().unwrap_or_default();
    listed(s, v.into_iter().map(|(d, phone)| format!("{d};  Foreign Gateway: {phone}")))
}

fn list_foreign_gateways(s: &mut Session) -> Outcome {
    let v = s.server.mail.foreign_gateways().unwrap_or_default();
    listed(s, v.into_iter())
}

fn when(t: Option<i64>) -> String {
    t.map_or_else(|| "None".into(), super::super::commands::local_date)
}

/// Lines indented by eight under a title, "None found." when there are
/// none.
pub(super) fn section(title: &str, lines: impl Iterator<Item = String>) -> String {
    let mut t: String = lines.map(|l| format!("        {l}\n")).collect();
    if t.is_empty() {
        t = format!("        {NONE_FOUND}\n");
    }
    format!("{title}\n{t}")
}

fn intervals_text(f: &Foreign) -> String {
    section("Calling intervals:", f.intervals.iter().map(|i| format!("Start time: {};  Length: {}", time_text(i.start), time_text(i.stop - i.start))))
}

/// Show Status's lines on the gateway's transfers (`MailGatewayImpl`
/// entry 31): the last of all foreign gateways' and X.400 partners'.
pub fn status_text(m: &crate::mail::Store) -> String {
    let foreign = m.foreign_gateways().unwrap_or_default().into_iter().filter_map(|p| Some((m.foreign_gateway(&p).ok()??.transfers, p)));
    let partners = m.x400_partners().unwrap_or_default().into_iter().map(|p| (p.line(), p.transfers)).map(|(line, t)| (t, line));
    let (all, lines): (Vec<Transfers>, Vec<String>) = foreign.chain(partners).unzip();
    let calling = lines.iter().any(|l| m.calling(l));
    let mut lines = Vec::new();
    if calling {
        lines.push("Transfer in progress.".to_string());
    }
    let last = all.iter().filter(|f| f.last_attempt.is_some()).max_by_key(|f| f.last_attempt);
    lines.push(format!("Last attempted transfer: {}", last.map_or("None", |f| if f.failure.is_some() { "Failed" } else { "Succeeded" })));
    lines.extend(last.and_then(|f| f.failure.as_ref()).map(|why| format!("Failure reason: {why}")));
    lines.push(format!("Last Successful Transfer: {}", when(all.iter().filter_map(|f| f.last_success).max())));
    section("Gateway Status:", lines.into_iter())
}

/// Show Foreign Gateway's screen.
fn foreign_text(m: &crate::mail::Store, f: &Foreign) -> String {
    let mut t = intervals_text(f) + &section("Foreign Domains:", f.domains.iter().cloned());
    t.push_str(&transfers_text(m.waits_for(&f.phone), &f.transfers));
    t
}

pub(super) fn transfers_text(waits: bool, of: &Transfers) -> String {
    let mut t = String::new();
    if waits {
        t.push_str("Outgoing mail queued for transfer.\n");
    }
    t.push_str(&format!("Last attempted transfer: {}\n", when(of.last_attempt)));
    if let Some(why) = &of.failure {
        t.push_str(&format!("Last attempted transfer failed: {why}\n"));
    }
    t.push_str(&format!("Last Successful Transfer: {}\n", when(of.last_success)));
    t
}

fn show_foreign_gateway(s: &mut Session) -> Outcome {
    let Some(f) = known(s, "Phone number")? else { return Ok(()) };
    let t = foreign_text(&s.server.mail, &f);
    s.term.put(&t).map_err(Stop::from)
}

const DIALERS: &[&str] = &["RS366", "Hayes command set"];

fn change_port(s: &mut Session) -> Outcome {
    let cur = s.server.mail.local_gateway();
    let phone = s.ask_until("Local gateway phone number", cur.as_ref().map_or("", |c| c.0.as_str()), |t| {
        if crate::rbs::run::dial_address(t).is_some() { Ok(t.to_string()) } else { Err("Invalid address") }
    })?;
    let at = cur.as_ref().and_then(|c| DIALERS.iter().position(|d| *d == c.1)).unwrap_or(0);
    let dialer = s.choose_default("Select dialer type", DIALERS, Some(at))?;
    confirm(s, "Confirm the above changes")?;
    let r = s.server.mail.set_local_gateway(&phone, DIALERS[dialer]);
    if r.is_ok() && s.server.state(Service::Mail) == Some(Run::Started) {
        crate::mail::gateway::listen(&s.server);
    }
    told(s, r.map(Ok::<_, Refused>))
}

/// The counts in the order of `MGWStreamImpl` entry 45.  Drongo's line is
/// TCP, where a message goes as one packet and none of a serial line's
/// errors can happen.
fn show_port_statistics(s: &mut Session) -> Outcome {
    let g = &s.server.mail.gateway;
    let n = |a: &std::sync::atomic::AtomicU64| a.load(Ordering::Relaxed);
    let counts = [
        (n(&g.messages_sent), "packets sent"),
        (n(&g.bytes_sent), "bytes sent"),
        (n(&g.messages_received), "packets received"),
        (n(&g.bytes_received), "bytes received"),
        (0, "send error, bad status"),
        (0, "congestion count"),
        (0, "receive error, data lost"),
        (0, "transmission timeouts"),
        (n(&g.link_failures), "link timeouts"),
        (0, "receive frame timeouts"),
        (0, "receive checksum errors"),
        (0, "receive device errors"),
        (0, "other receive errors"),
        (0, "times out of transmit buffers"),
        (0, "times out of receive buffers"),
    ];
    let t: String = counts.iter().map(|(n, what)| format!("{n} {what}\n")).collect();
    s.term.put(&format!("Mail Gateway RS232C Port Statistics:\n{t}")).map_err(Stop::from)
}

fn expunge(s: &mut Session) -> Outcome {
    if !s.confirm("Expunge Mail Gateway.  Confirm")? {
        return Ok(());
    }
    let domains: Vec<String> = s.server.mail.foreign_domains().unwrap_or_default().into_iter().map(|(d, _)| d).collect();
    unregister(s, &domains);
    match s.server.mail.expunge_gateway() {
        Ok(()) => Ok(()),
        Err(e) => told::<Refused>(s, Err(e)),
    }
}

#[cfg(test)]
pub(super) mod tests;
