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
use crate::mail::stats::{percent, DELAYS, FATES, LENGTHS};
use crate::server::Server;
use crate::xns::mail::moving::{self, NotMade};
use super::format;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::Mail), access, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Mailboxes", Access::Enabled, add_mailboxes),
    cmd("Delete Mailboxes", Access::Enabled, delete_mailboxes),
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

/// A name typed in full, or None (and why) for none or a pattern.
fn name(s: &mut Session, default: &str) -> Result<Option<Name>, Stop> {
    let typed = s.ask_default("Name", default)?;
    if typed.is_empty() {
        return Ok(None);
    }
    if typed.contains('*') {
        s.say("Name cannot be a pattern.")?;
        return Ok(None);
    }
    Ok(Some(Name::parse(&s.server.qualify(&typed), &Name::default())))
}

/// The user a typed name stands for, or a message saying why not.
fn user(s: &mut Session) -> Result<Option<Name>, Stop> {
    let Some(n) = name(s, "")? else { return Ok(None) };
    match s.server.chs.lookup(&n) {
        Ok(u) => Ok(Some(u)),
        // Its user may have been deleted: the mailbox can be still.
        Err(_) if s.server.mail.has_mailbox(&n.to_string()) => Ok(Some(n)),
        Err(_) => {
            s.say("No such user in Clearinghouse.")?;
            Ok(None)
        }
    }
}

/// The Mail Service a typed name stands for, or a message saying why not.
fn mail_service(s: &mut Session, which: &str, default: &str) -> Result<Option<Name>, Stop> {
    s.say(which)?;
    let Some(n) = name(s, default)? else { return Ok(None) };
    let here = here(&s.server);
    if registration::same_server(&s.server.chs, &n, &here) {
        return Ok(Some(here));
    }
    let found = match s.server.chs.lookup(&n) {
        Ok(d) => s.server.chs.retrieve_item(&d, property::MAIL_SERVICE).is_ok().then_some(d),
        Err(_) => crate::xns::client::clearinghouse::locate(&s.server.client, &s.server.chs, &n, None).map(|(d, _)| d),
    };
    if found.is_none() {
        s.say("Not a valid MS name.")?;
    }
    Ok(found)
}

fn here(server: &Server) -> Name {
    Name::parse(&server.name(), &Name::default())
}

fn trouble(t: Trouble) -> String {
    match t {
        Trouble::Clearinghouse(e) => super::chs::problem(&e),
        Trouble::Store(e) => e.to_string(),
    }
}

/// Give a registered user (by distinguished name) a mailbox on this server.
pub(crate) fn give_mailbox(server: &Server, user: &Name) -> Result<(), String> {
    registration::give(&server.mail, &server.chs, &here(server), user).map_err(trouble)
}

/// Take a user's mailbox on this server away.
pub(crate) fn take_mailbox(server: &Server, user: &Name) -> Result<(), String> {
    registration::take(&server.mail, &server.chs, &here(server), user).map(|_| ()).map_err(trouble)
}

const PLACES: [&str; 2] = ["Primary", "Secondary"];

/// Add Mailboxes, as Services 11.2 asks: the Mail Services to hold the
/// user's primary and, if wanted, secondary mailbox, either of which may
/// be another one.
fn add_mailboxes(s: &mut Session) -> Outcome {
    let Some(u) = user(s)? else { return Ok(()) };
    let srv = s.server.clone();
    s.say(&format!("Adding mailbox {u}"))?;
    let was = registration::servers_of(&srv.chs, &u);
    if was.is_empty() {
        s.say("No such mailboxes exist.")?;
    }
    for (place, server) in PLACES.iter().zip(&was) {
        s.say(&format!("{place} Mail Service: {server}"))?;
    }
    let default = was.first().cloned().unwrap_or_else(|| here(&srv)).to_string();
    let Some(primary) = mail_service(s, "Specify primary Mail Service: ", &default)? else { return Ok(()) };
    if was.first().is_some_and(|w| !registration::same_server(&srv.chs, w, &primary)) {
        s.say("Warning: Mailbox already exists.")?;
        if !s.confirm("Do you want the mailbox moved to the above Mail Service")? {
            return s.say("Command Cancelled").map_err(Stop::from);
        }
    }
    let mut servers = vec![primary];
    if s.confirm("Secondary mailbox desired")? {
        let Some(secondary) = mail_service(s, "Specify secondary Mail Service: ", &was.get(1).map_or_else(String::new, Name::to_string))? else { return Ok(()) };
        if registration::same_server(&srv.chs, &servers[0], &secondary) {
            return s.say("A user's primary and secondary mailboxes cannot both be on the same Mail Service.").map_err(Stop::from);
        }
        servers.push(secondary);
    }
    if let Err(e) = registration::record(&srv.chs, &u, &servers) {
        return s.say(&trouble(e)).map_err(Stop::from);
    }
    for (place, server) in ["primary", "secondary"].iter().zip(&servers) {
        s.term.put(&format!("Creating {place} mailbox... "))?;
        let made = if registration::same_server(&srv.chs, server, &here(&srv)) {
            srv.mail.add_mailbox(&u.to_string()).map(|_| ()).map_err(|_| NotMade::Refused)
        } else {
            moving::create_elsewhere(&srv, server, &u)
        };
        s.say(match made {
            Ok(()) => "Mailbox created.",
            Err(NotMade::Refused) => "Mailbox NOT created.",
            Err(NotMade::Unreachable) => {
                "\nWarning: Cannot contact remote Mail Service.\nClearinghouse entry was updated.\nBut remote mailbox was not created."
            }
        })?;
    }
    match registration::moved(&srv.mail, &srv.chs, &here(&srv), &u, &was) {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(e) => s.say(&e.to_string()).map_err(Stop::from),
    }
}

/// Delete Mailboxes: each of the user's, by the Mail Service that holds it.
fn delete_mailboxes(s: &mut Session) -> Outcome {
    let Some(u) = user(s)? else { return Ok(()) };
    let srv = s.server.clone();
    let here = here(&srv);
    let is_here = |n: &Name| registration::same_server(&srv.chs, n, &here);
    let mut was = registration::servers_of(&srv.chs, &u);
    if srv.mail.has_mailbox(&u.to_string()) && !was.iter().any(is_here) {
        was.push(here.clone());
    }
    if was.is_empty() {
        return s.say("No such mailboxes exist.").map_err(Stop::from);
    }
    s.say(&format!("Deleting mailbox {u}"))?;
    if !s.confirm("Confirm")? {
        return s.say("Command Cancelled").map_err(Stop::from);
    }
    let mut keep = Vec::new();
    let mut gone = Vec::new();
    for (i, server) in was.iter().enumerate() {
        let place = PLACES[i.min(1)];
        s.say(&format!("{place} Mail Service: {server}"))?;
        if s.confirm("Confirm delete")? {
            gone.push((place, server));
        } else {
            keep.push(server.clone());
        }
    }
    let messages = srv.mail.deliveries(&u.to_string()).map_or(0, |d| d.len());
    if messages > 0 && gone.iter().any(|(_, g)| is_here(g)) {
        if keep.is_empty() {
            s.say("Warning: Mailbox not empty; mail will be lost.")?;
            if !s.confirm("Are you sure you want to delete this mailbox?")? {
                return s.say("Command Cancelled").map_err(Stop::from);
            }
        } else {
            s.say("Warning: Mailbox not empty; forwarding mail to new mailbox.")?;
        }
    }
    if gone.is_empty() {
        return s.say("Done.").map_err(Stop::from);
    }
    if let Err(e) = registration::keep(&srv.mail, &srv.chs, &here, &u, &was, &keep) {
        return s.say(&trouble(e)).map_err(Stop::from);
    }
    for (place, _) in gone.iter().rev() {
        s.say(&format!("{place} mailbox has been deleted."))?;
    }
    if keep.first().is_some_and(|k| !k.same(&was[0])) {
        s.say("Secondary has been reassigned to primary.")?;
    }
    s.say("Done.").map_err(Stop::from)
}

/// The users' mailboxes: not the server's own, nor a Clearinghouse's.
fn users_mailboxes(server: &Server) -> Vec<Name> {
    let here = here(server);
    let all = server.mail.mailboxes().unwrap_or_default();
    all.iter().map(|m| Name::parse(m, &here)).filter(|n| !n.same(&here) && !n.domain.eq_ignore_ascii_case("CHServers")).collect()
}

/// List Mailboxes, with what they hold if asked.
fn list_mailboxes(s: &mut Session) -> Outcome {
    let typed = s.ask_default("Pattern", "*:*:*")?;
    let srv = s.server.clone();
    let pattern = Name::parse(&srv.qualify(&typed), &Name::default());
    let pattern = srv.chs.lookup(&pattern).unwrap_or(pattern);
    let sizes = s.confirm("Show sizes (this takes longer)")?;
    let mut out = String::new();
    for n in users_mailboxes(&srv) {
        let m = n.to_string();
        let wanted = [(&pattern.object, &n.object), (&pattern.domain, &n.domain), (&pattern.organization, &n.organization)]
            .into_iter()
            .all(|(p, part)| crate::chs::matches(p, part));
        if !wanted {
            continue;
        }
        out.push_str(&m);
        if sizes {
            match srv.mail.deliveries(&m) {
                Ok(d) => {
                    let pages: u64 = d.iter().map(|d| d.message.parts.iter().map(|p| u64::from(p.1)).sum::<u64>().div_ceil(512)).sum();
                    out.push_str(&format!(";   Messages: {}  size: {pages}", d.len()));
                }
                Err(_) => out.push_str("  Cannot access the mailbox."),
            }
        }
        out.push('\n');
    }
    if out.is_empty() {
        return s.say("None found.").map_err(Stop::from);
    }
    s.term.put(&out).map_err(Stop::from)
}

/// A number of disk pages with commas ("15,400").
fn pages_text(n: u64) -> String {
    let d = n.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The pages the mail takes, and all that are the prefix's.
fn database(srv: &Server) -> (u64, u64) {
    let pages = srv.mail.pages();
    srv.mail.stats.database(pages);
    (pages, crate::volumes::pages_under(&srv.prefix.root).max(pages).max(1))
}

/// Show Status, line by line as Services 11.2 shows it.
fn show_status(s: &mut Session) -> Outcome {
    let srv = s.server.clone();
    let m = &srv.mail;
    let c = m.stats.snapshot();
    let (pages, all) = database(&srv);
    let mut out = format!("Database: {} disk pages used out of {} total; {}% full\n", pages_text(pages), pages_text(all), percent(pages, all));
    out.push_str(&format!("Booted: {}\nUptime: {}\n", super::commands::local_date(srv.started), format::duration(crate::store::now_unix() - srv.started)));
    out.push_str(&format!("Messages Received: {}\nLocal Deliveries: {}\nMailboxes: {}\n", c.received, c.local_deliveries, users_mailboxes(&srv).len()));
    out.push_str(&format!("Queue Status:\n    Input: {}\n    Forward: {}\n    Pending: {}\n", c.input.current, c.forward.current, c.pending.current));
    if m.is_gateway() {
        out.push_str(&format!("    Gateway: {}\nGateway Status:\n", m.gateway_queue_length()));
        for phone in m.foreign_gateways().unwrap_or_default() {
            if let Ok(Some(f)) = m.foreign_gateway(&phone) {
                out.push_str(&format!("  Mail Gateway to {phone}:\n"));
                for l in gateway::transfer_text(m, &f).lines() {
                    out.push_str(&format!("    {}\n", l.trim_start()));
                }
            }
        }
    }
    out.push_str("Backup Status:\n");
    out.push_str(&backup_status(m));
    s.term.put(&out).map_err(Stop::from)
}

/// `MSBackup.PutStatus`: how the last backup went, and when one last did.
fn backup_status(m: &crate::mail::Store) -> String {
    let b = m.backup_status();
    let attempt = match (b.last_attempt, b.failure) {
        (None, _) => "None".to_string(),
        (Some(_), None) => "Succeeded".to_string(),
        (Some(_), Some(why)) => format!("Failed\n    Failure Reason: {why}"),
    };
    let success = b.last_success.map_or_else(|| "None".to_string(), super::commands::local_date);
    format!("    Last Attempted Backup: {attempt}\n    Last Successful Backup: {success}\n")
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
    let mut out = format!("{:<22}{:>10}{:>10}{:>10}{:>10}\n", "", "CURR.", "HIGH", "REJECTED", "TOTAL");
    for (op, name) in USAGE {
        let c = s.server.mail.policy.read(op);
        out.push_str(&format!("{:<22}{:>10}{:>10}{:>10}{:>10}\n", format!("{name}: "), c.current, c.max, c.refused, c.total));
    }
    s.term.put(&out).map_err(Stop::from)
}

fn show_activity(s: &mut Session) -> Outcome {
    let sessions = s.server.mail.sessions.active();
    if sessions.is_empty() {
        return s.say("None found.").map_err(Stop::from);
    }
    let mut out = format!("{:<44}{:<20}{}\n", "User Name", "Start Time", "Last Action");
    for x in sessions {
        let [start, last] = [x.since, x.last_action].map(super::commands::local_date);
        out.push_str(&format!("{:<43} {start:<19} {last}\n", x.user.to_string()));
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
    let srv = s.server.clone();
    let (_, all) = database(&srv);
    let c = srv.mail.stats.snapshot();
    let row = |name: &str, [a, b, c]: [String; 3]| format!("{name:<20}{a:>8}{b:>8}{c:>8}\n");
    let mut out = row("", ["CURR.", "MIN.", "MAX."].map(str::to_string));
    let d = c.database.unwrap_or_default();
    let d = [d.current, d.min, d.max];
    out.push_str(&row("Database Used: ", d.map(|n| n.to_string())));
    out.push_str(&row("% Database Used: ", d.map(|n| format!("{}%", percent(n, all)))));
    out.push_str("Queue History:\n");
    for (name, q) in [("Input", c.input), ("Forward", c.forward), ("Pending", c.pending)] {
        out.push_str(&row(&format!("    {name}: "), [q.current, q.min, q.max].map(|n| n.to_string())));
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
