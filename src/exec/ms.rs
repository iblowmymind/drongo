//! The Mail Service context (MS): mailboxes, as the Mail Service booklet
//! and the Services Maintenance Guide show them.  Adding a mailbox also
//! records it in the user's Clearinghouse entry (mailboxes, 31), which is
//! how workstations find the Mail Service that holds their mail: GlobalView
//! puts the Inbasket in the Directory's Workspace divider only when
//! MailTransport GetLocations finds that property and an address for each
//! mail service it names (MailStubConfig `GetLocations`, Mail `MailboxExists`).

use super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::mail::forward::Contact;
use crate::mail::policy::Op;
use crate::mail::registration::{self, Trouble};
use crate::mail::stats::{DELAYS, FATES, LENGTHS};
use crate::server::Server;
use super::format;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::Mail), access, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Mailbox", Access::Enabled, add_mailbox),
    cmd("Delete Mailbox", Access::Enabled, delete_mailbox),
    cmd("Force Backup", Access::Enabled, force_backup),
    cmd("List Mailboxes", Access::LoggedOn, list_mailboxes),
    cmd("Restore Mail Service", Access::Enabled, restore),
    cmd("Set Backup Parameters", Access::Enabled, set_backup_parameters),
    cmd("Show Activity", Access::LoggedOn, show_activity),
    cmd("Show Backup Parameters", Access::LoggedOn, show_backup_parameters),
    cmd("Show Delays", Access::LoggedOn, show_delays),
    cmd("Show History", Access::LoggedOn, show_history),
    cmd("Show Message Lengths", Access::LoggedOn, show_message_lengths),
    cmd("Show Other Servers", Access::LoggedOn, show_other_servers),
    cmd("Show Status", Access::LoggedOn, show_status),
    cmd("Show Usage", Access::LoggedOn, show_usage),
    cmd("Shutdown Mail Service", Access::Enabled, shutdown),
];

/// The user a typed name stands for, or a message saying why not.
fn user(s: &mut Session) -> Result<Option<Name>, Stop> {
    let typed = s.ask("Name")?;
    if typed.is_empty() {
        return Ok(None);
    }
    let n = Name::parse(&s.server.qualify(&typed), &Name::default());
    match s.server.chs.lookup(&n) {
        Ok(u) => Ok(Some(u)),
        Err(_) => {
            s.say(&format!("{n} is not registered."))?;
            Ok(None)
        }
    }
}

fn trouble(t: Trouble) -> String {
    match t {
        Trouble::Clearinghouse(e) => super::chs::problem(&e),
        Trouble::Store(e) => e.to_string(),
    }
}

/// Give a registered user (by distinguished name) a mailbox on this server.
pub(crate) fn give_mailbox(server: &Server, user: &Name) -> Result<(), String> {
    let here = Name::parse(&server.name(), &Name::default());
    registration::give(&server.mail, &server.chs, &here, user).map_err(trouble)
}

/// Take a user's mailbox away as Delete Mailbox does.
pub(crate) fn take_mailbox(server: &Server, user: &Name) -> Result<(), String> {
    registration::take(&server.mail, &server.chs, user).map_err(trouble)
}

fn add_mailbox(s: &mut Session) -> Outcome {
    let Some(u) = user(s)? else { return Ok(()) };
    s.say(&format!("Adding Mailbox {u}"))?;
    if !s.confirm("Confirm?")? {
        return Ok(());
    }
    let elsewhere = s.server.chs.retrieve_item(&u, property::MAILBOXES).is_ok() && !s.server.mail.has_mailbox(&u.to_string());
    if elsewhere {
        s.say("Warning: Mailbox is registered on another server.")?;
        if !s.confirm("Do you want the mailbox moved to this server?")? {
            return Ok(());
        }
    }
    match give_mailbox(&s.server, &u) {
        Ok(()) => s.say("Done").map_err(Stop::from),
        Err(e) => s.say(&e).map_err(Stop::from),
    }
}

fn delete_mailbox(s: &mut Session) -> Outcome {
    let Some(u) = user(s)? else { return Ok(()) };
    if !s.server.mail.has_mailbox(&u.to_string()) {
        return s.say(&format!("{u} has no mailbox on this server.")).map_err(Stop::from);
    }
    let n = s.server.mail.deliveries(&u.to_string()).map_or(0, |d| d.len());
    s.say(&format!("Deleting Mailbox {u} ({n} message(s))"))?;
    if !s.confirm("Confirm?")? {
        return Ok(());
    }
    match take_mailbox(&s.server, &u) {
        Ok(()) => s.say("Done").map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

fn list_mailboxes(s: &mut Session) -> Outcome {
    let typed = s.ask("Pattern")?;
    let pattern = if typed.is_empty() { "*".to_string() } else { typed };
    let mut out = String::new();
    for m in s.server.mail.mailboxes().unwrap_or_default() {
        let object = m.split(':').next().unwrap_or("");
        if crate::chs::matches(&pattern, object) || crate::chs::matches(&pattern, &m) {
            let d = s.server.mail.deliveries(&m).unwrap_or_default();
            out.push_str(&format!("{m}  {} message(s), {} new\n", d.len(), d.iter().filter(|d| !d.known).count()));
        }
    }
    if out.is_empty() {
        return s.say("No mailboxes.").map_err(Stop::from);
    }
    s.term.put(&out).map_err(Stop::from)
}

fn show_status(s: &mut Session) -> Outcome {
    let srv = s.server.clone();
    let m = &srv.mail;
    let c = m.stats.snapshot();
    let state = if srv.state(Service::Mail) == Some(crate::server::Run::Started) { "started" } else { "stopped" };
    let now = crate::store::now_unix();
    let pages = m.pages();
    let disk = crate::volumes::pages_under(&srv.prefix.root).max(pages).max(1);
    let mut out = format!("Mail Service name is {}.  Mail Service {state}.\n", srv.name());
    out.push_str(&format!("Booted: {}\nUptime: {}\n", super::commands::local_date(srv.started), format::duration(now - srv.started)));
    out.push_str(&format!("Messages Received: {}\nLocal Deliveries: {}\n", c.received, c.local_deliveries));
    out.push_str(&format!("Mailboxes: {}\n;   Messages: {}\n", m.mailboxes().unwrap_or_default().len(), m.messages()));
    out.push_str(&format!("Database Used: {pages} disk pages used out of {disk} ({}% full)\n", pages * 100 / disk));
    out.push_str(&format!("Queue Status:\n  Input: {}\n  Forward: {}\n  Pending: {}\n", c.input.current, c.forward.current, c.pending.current));
    if m.is_gateway() {
        out.push_str(&format!("  Gateway: {}\n", m.gateway_queue_length()));
    }
    out.push_str("Backup Status:\n");
    out.push_str(&backup_status(m));
    if m.is_gateway() {
        out.push_str("Gateway Status:\n");
        for phone in m.foreign_gateways().unwrap_or_default() {
            if let Ok(Some(f)) = m.foreign_gateway(&phone) {
                out.push_str(&format!("  Mail Gateway to {phone}:\n"));
                for l in gateway::transfer_text(m, &f).lines() {
                    out.push_str(&format!("    {}\n", l.trim_start()));
                }
            }
        }
    }
    s.term.put(&out).map_err(Stop::from)
}

fn backup_status(m: &crate::mail::Store) -> String {
    let b = m.backup_status();
    let when = |t: Option<i64>| t.map_or_else(|| "None".to_string(), super::commands::local_date);
    let mut out = format!("  Last Successful Backup: {}\n  Last Attempted Backup: {}\n", when(b.last_success), when(b.last_attempt));
    if let Some(f) = b.failure {
        out.push_str(&format!("  Failure Reason: {f}\n"));
    }
    out
}

/// The operations Show Usage lists, in SDS 14's order, as it names them.
const USAGE: [(Op, &str); 8] = [
    (Op::SlotPoll, "Slot Poll"),
    (Op::InbasketPoll, "Inbasket Poll"),
    (Op::ClientInput, "Post"),
    (Op::Delivery, "Deliver"),
    (Op::Logon, "Logon"),
    (Op::Listing, "List"),
    (Op::Retrieval, "Retrieve"),
    (Op::ServerInput, "Interserver Forward"),
];

fn show_usage(s: &mut Session) -> Outcome {
    let mut out = format!("{:<22}{:>10}{:>10}{:>10}{:>10}\n", "", "CURR.", "MAX.", "REJECTED", "TOTAL");
    for (op, name) in USAGE {
        let c = s.server.mail.policy.read(op);
        out.push_str(&format!("{name:<22}{:>10}{:>10}{:>10}{:>10}\n", c.current, c.max, c.refused, c.total));
    }
    s.term.put(&out).map_err(Stop::from)
}

fn show_activity(s: &mut Session) -> Outcome {
    let a = s.server.mail.sessions.active();
    let mut out = String::from("Outstanding Mail Service sessions:\n");
    if a.is_empty() {
        out.push_str("  None\n");
    }
    for x in a {
        out.push_str(&format!("  {:<10}{:<40}{}\n", x.kind, x.mailbox, super::commands::local_date(x.since)));
    }
    s.term.put(&out).map_err(Stop::from)
}

fn show_delays(s: &mut Session) -> Outcome {
    let percents = s.server.mail.stats.snapshot().delay_percents();
    let mut out = format!("{:<14}", "TIME UNTIL ...");
    for f in FATES {
        out.push_str(&format!("{:>11}", f.text()));
    }
    out.push('\n');
    for ((_, caption), row) in DELAYS.iter().zip(percents) {
        out.push_str(&format!("{caption:<14}"));
        for n in row {
            out.push_str(&format!("{:>11}", format!("{n}%")));
        }
        out.push('\n');
    }
    s.term.put(&out).map_err(Stop::from)
}

fn show_history(s: &mut Session) -> Outcome {
    let c = s.server.mail.stats.snapshot();
    let mut out = format!("Queue History:\n{:<10}{:>8}{:>8}{:>8}\n", "", "CURR.", "MIN.", "MAX.");
    for (name, q) in [("Input", c.input), ("Forward", c.forward), ("Pending", c.pending)] {
        out.push_str(&format!("{name:<10}{:>8}{:>8}{:>8}\n", q.current, q.min, q.max));
    }
    s.term.put(&out).map_err(Stop::from)
}

fn show_message_lengths(s: &mut Session) -> Outcome {
    let percents = s.server.mail.stats.snapshot().length_percents();
    let out: String = LENGTHS.iter().zip(percents).map(|(caption, n)| format!("{caption:<18}{:>8}\n", format!("{n}%"))).collect();
    s.term.put(&out).map_err(Stop::from)
}

/// The other Mail Services this one has called since boot, and whether each
/// answered the last time.
fn show_other_servers(s: &mut Session) -> Outcome {
    let found = s.server.mail.contacted();
    if found.is_empty() {
        return s.say("None found.").map_err(Stop::from);
    }
    s.term.put(&found
        .iter()
        .map(|(n, how)| {
            let how = match how {
                Contact::Up => "Up",
                Contact::Down => "Down",
            };
            format!("{n}: {how}\n")
        })
        .collect::<String>()).map_err(Stop::from)
}

fn show_backup_parameters(s: &mut Session) -> Outcome {
    let Some(p) = s.server.mail.backup_parameters() else { return s.say("Backup parameters are not set.").map_err(Stop::from) };
    let mut out = format!("File Service: {}\nFile Drawer: {}\n", p.file_service, p.drawer);
    match p.automatic {
        Some((days, hour)) => out.push_str(&format!("Automatic backups: Yes\nFrequency (in days) of backup: {days}\nHour of the Day: {hour}\n")),
        None => out.push_str("Automatic backups: No\n"),
    }
    s.term.put(&out).map_err(Stop::from)
}

fn set_backup_parameters(s: &mut Session) -> Outcome {
    let was = s.server.mail.backup_parameters().unwrap_or_default();
    let file_service = s.ask_default("File Service", &was.file_service)?;
    if file_service.is_empty() {
        return Ok(());
    }
    let drawer = s.ask_default("File Drawer", &was.drawer)?;
    if drawer.is_empty() {
        return Ok(());
    }
    if let Err(why) = s.server.drawer_path(&file_service, &drawer) {
        s.say(&format!("Warning: {why}"))?;
    }
    let automatic = if s.confirm("Automatic backups")? {
        let days = number(s, "Frequency (in days) of backup", was.automatic.map_or(1, |a| a.0), 1..=99)?;
        let hour = number(s, "Hour of the Day", was.automatic.map_or(2, |a| a.1), 0..=23)?;
        Some((days, hour))
    } else {
        None
    };
    let p = crate::mail::backup::Parameters { file_service: s.server.qualify(&file_service), drawer, automatic };
    match s.server.mail.set_backup_parameters(&p) {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(_) => s.say("Database too full to store parameters.").map_err(Stop::from),
    }
}

fn number(s: &mut Session, prompt: &str, default: u8, range: std::ops::RangeInclusive<u8>) -> Result<u8, Stop> {
    loop {
        let typed = s.ask_default(prompt, &default.to_string())?;
        match typed.trim().parse::<u8>() {
            Ok(n) if range.contains(&n) => return Ok(n),
            _ => s.say(&format!("Type a number from {} to {}.", range.start(), range.end()))?,
        }
    }
}

fn force_backup(s: &mut Session) -> Outcome {
    let Some(p) = s.server.mail.backup_parameters() else { return s.say("Backup parameters are not set.").map_err(Stop::from) };
    s.say(&format!("File Service: {}\nFile Drawer: {}", p.file_service, p.drawer))?;
    if !s.confirm("Confirm")? {
        return s.say("Command Cancelled").map_err(Stop::from);
    }
    s.say("Backup started")?;
    let srv = s.server.clone();
    let r = backup_now(&srv);
    match r {
        Ok(()) => s.say("Backup finished").map_err(Stop::from),
        Err(why) => s.say(&format!("Failed\nFailure Reason: {why}")).map_err(Stop::from),
    }
}

/// Back the Mail Service up as its parameters say: or why it failed.
pub fn backup_now(srv: &crate::server::Server) -> Result<(), String> {
    let Some(p) = srv.mail.backup_parameters() else { return Err("Backup parameters are not set.".into()) };
    let dir = srv.drawer_path(&p.file_service, &p.drawer).map_err(str::to_string)?;
    let Ok(_running) = srv.mail.policy.begin(Op::Backup) else { return Err("Backup in progress".into()) };
    let r = srv.mail.backup_to(&dir).map_err(|e| e.to_string());
    match &r {
        Ok(()) => srv.log("Mail Service", &format!("Backup to {} <{}> finished", p.file_service, p.drawer)),
        Err(e) => srv.log_failure("Mail Service", &format!("Backup to {} <{}> failed: {e}", p.file_service, p.drawer)),
    }
    r
}

/// The Mail Service's restore option (in the Services, a choice when the
/// service starts): put back the last backup.
fn restore(s: &mut Session) -> Outcome {
    if s.server.state(Service::Mail) == Some(crate::server::Run::Started) {
        return s.say("Stop the Mail Service first.").map_err(Stop::from);
    }
    let Some(p) = s.server.mail.backup_parameters() else { return s.say("Backup parameters are not set.").map_err(Stop::from) };
    s.say(&format!("Restore old database from {} <{}>", p.file_service, p.drawer))?;
    s.say("Warning: the mail now held is replaced.")?;
    if !s.confirm("Confirm")? {
        return s.say("Command Cancelled").map_err(Stop::from);
    }
    s.say("Restoring Mail Service database.")?;
    let r = s.server.drawer_path(&p.file_service, &p.drawer).map_err(str::to_string).and_then(|d| s.server.mail.restore_from(&d).map_err(|e| e.to_string()));
    match r {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(e) => s.say(&format!("Restore failed. {e}")).map_err(Stop::from),
    }
}

/// Shutdown Mail Service: the queues are forwarded to another Mail
/// Service and the service stops, ready to be expunged.  Mail here is
/// delivered as it is posted, so the queues are empty.
fn shutdown(s: &mut Session) -> Outcome {
    let c = s.server.mail.stats.snapshot();
    let queued = c.input.current + c.forward.current + c.pending.current;
    if queued > 0 {
        s.say(&format!("There are queued messages which must be moved to another MS ({queued})"))?;
        let _ = s.ask("Name of a MS that this mail can be sent to")?;
    }
    if !s.confirm("Confirm")? {
        return s.say("Shutdown aborted!").map_err(Stop::from);
    }
    s.say("Stopping the Mail Service processes")?;
    let _ = s.server.stop_service(Service::Mail);
    s.say("Mail Service has stopped.")?;
    s.say("MS Shutdown finished.  Reboot and Expunge.").map_err(Stop::from)
}

pub mod gateway;

#[cfg(test)]
mod tests;
