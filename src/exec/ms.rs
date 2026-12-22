//! The Mail Service context (MS): mailboxes, as the Mail Service booklet
//! and the Services Maintenance Guide show them.  Adding a mailbox also
//! records it in the user's Clearinghouse entry (mailboxes, 31), which is
//! how workstations find the Mail Service that holds their mail: GlobalView
//! puts the Inbasket in the Directory's Workspace divider only when
//! MailTransport GetLocations finds that property and an address for each
//! mail service it names (MailStubConfig `GetLocations`, Mail `MailboxExists`).

use super::term::Term;
use super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::mail::backup::{Automatic, Why};
use crate::mail::forward::Contact;
use crate::mail::policy::Op;
use crate::mail::registration::{self, Trouble};
use crate::mail::stats::{percent, DELAYS, FATES, LENGTHS};
use crate::server::{Run, Server};
use crate::xns::mail::backup;
use crate::xns::mail::forward::NotOffloaded;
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
    let found = registered(s, &n);
    if found.is_none() {
        s.say("Not a valid MS name.")?;
    }
    Ok(found)
}

/// A Mail Service's distinguished name, if it is registered.
fn registered(s: &Session, n: &Name) -> Option<Name> {
    match s.server.chs.lookup(n) {
        Ok(d) => s.server.chs.retrieve_item(&d, property::MAIL_SERVICE).is_ok().then_some(d),
        Err(_) => crate::xns::client::clearinghouse::locate(&s.server.client, &s.server.chs, n, None).map(|(d, _)| d),
    }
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
    out.push_str(&format!("Booted: {}\nUptime: {}\n", super::commands::local_date(srv.started), format::uptime(crate::store::now_unix() - srv.started)));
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

/// `MSBackup.PutStatus`: since when one is being made, how the last backup
/// went, and when one last did.
fn backup_status(m: &crate::mail::Store) -> String {
    let b = m.backup_status();
    let attempt = match (b.last_attempt, b.failure) {
        (None, _) => "None".to_string(),
        (Some(_), None) => "Succeeded".to_string(),
        (Some(_), Some(why)) => format!("Failed\n    Failure Reason: {why}"),
    };
    let success = b.last_success.map_or_else(|| "None".to_string(), super::commands::local_date);
    let running = b.started.map_or_else(String::new, |at| format!("    Backup in progress\n    Start Time: {}\n", super::commands::local_date(at)));
    format!("{running}    Last Attempted Backup: {attempt}\n    Last Successful Backup: {success}\n")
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
        Some(Automatic { days, hour }) => out.push_str(&format!("Automatic backups: Yes\nHour of the Day: {hour}\nFrequency (in days) of backup: {days}\n")),
        None => out.push_str("Automatic backups: No\n"),
    }
    s.term.put(&out).map_err(Stop::from)
}

/// `MSBackup.SetParameters`.  A "no" to Confirm asks everything again, with
/// the answers just given offered (11.2 entry 16).
fn set_backup_parameters(s: &mut Session) -> Outcome {
    let mut p = s.server.mail.backup_parameters().unwrap_or_default();
    let mut times = p.automatic.unwrap_or(Automatic { days: 1, hour: 0 });
    loop {
        let file_service = s.ask_default("File Service", &p.file_service)?;
        if file_service.is_empty() {
            return Ok(());
        }
        p.file_service = s.server.qualify(&file_service);
        p.drawer = s.ask_default("File Drawer", &p.drawer)?;
        if p.drawer.is_empty() {
            return Ok(());
        }
        p.automatic = if s.confirm_default("Automatic backups", p.automatic.is_some())? {
            times.hour = small(s.ask_number("Hour of the Day", 0..=23, Some(times.hour.into()))?);
            times.days = small(s.ask_number("Frequency (in days) of backup", 1..=30, Some(times.days.into()))?);
            Some(times)
        } else {
            None
        };
        if s.confirm("Confirm")? {
            break;
        }
    }
    s.say("Changing Backup Parameters...")?;
    if let Err(why) = backup::admit(&s.server, s.user(), &p) {
        return s.say(why.text()).map_err(Stop::from);
    }
    match s.server.mail.set_backup_parameters(&p) {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(_) => s.say("Database too full to store parameters.").map_err(Stop::from),
    }
}

/// An hour or a number of days, which `ask_number` kept in range.
fn small(n: u32) -> u8 {
    u8::try_from(n).unwrap_or(u8::MAX)
}

fn force_backup(s: &mut Session) -> Outcome {
    let Some(p) = s.server.mail.backup_parameters() else { return s.say("Backup parameters are not set.").map_err(Stop::from) };
    s.say(&format!("File Service: {}\nFile Drawer: {}", p.file_service, p.drawer))?;
    if !s.confirm("Confirm")? {
        return s.say("Command Cancelled").map_err(Stop::from);
    }
    s.say("Backup started")?;
    let srv = s.server.clone();
    match backup::back_up(&srv, Why::Forced) {
        Some(Ok(())) => s.say("Backup finished").map_err(Stop::from),
        Some(Err(why)) => s.say(&format!("Failed\nFailure Reason: {}", why.text())).map_err(Stop::from),
        None => s.say("Backup in progress").map_err(Stop::from),
    }
}

/// The Mail Service's restore option (in the Services, a choice when the
/// service starts): put back the last backup, of this Mail Service or of
/// one it takes the place of, from any File Service.  The parameters may
/// be lost with the database, so it asks where.
fn restore(s: &mut Session) -> Outcome {
    if s.server.state(Service::Mail) == Some(Run::Started) {
        return s.say("Stop the Mail Service first.").map_err(Stop::from);
    }
    let here = Name::parse(&s.server.name(), &Name::default());
    let was = s.server.mail.backup_parameters().unwrap_or_default();
    let typed = s.ask_default("Name of this Mail Service", &here.to_string())?;
    let service = Name::parse(&typed, &here);
    let file_service = s.ask_default("File Service", &was.file_service)?;
    let drawer = s.ask_default("File Drawer", &was.drawer)?;
    if typed.is_empty() || file_service.is_empty() || drawer.is_empty() {
        return Ok(());
    }
    let p = crate::mail::backup::Parameters { file_service: s.server.qualify(&file_service), drawer, automatic: None };
    s.say("Local database will be erased immediately.")?;
    if !s.confirm("Confirm to continue")? {
        return s.say("Command Cancelled").map_err(Stop::from);
    }
    s.say("Restoring Mail Service database.")?;
    match backup::restore(&s.server, s.user(), &service, &p) {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(e) => s.say(&format!("Restore failed. {}", e.text())).map_err(Stop::from),
    }
}

/// What `close_down` closes first: no one new may log on, retrieve or
/// forward mail here.
const CLOSED_FIRST: [Op; 3] = [Op::Logon, Op::Delivery, Op::ServerInput];

/// Stop the Mail Service, at once or when its sessions have ended
/// (`MSExtInterfaceImpl.CloseDownMS`); false when the user thinks better
/// of it.
pub(super) fn close_down(s: &mut Session, immediately: bool) -> Result<bool, Stop> {
    if s.server.state(Service::Clearinghouse) == Some(Run::Started) {
        s.say("The local Clearinghouse will suffer if the Mail Service is stopped for any length of time")?;
        if !s.confirm("Continue")? {
            return Ok(false);
        }
    }
    let mail = s.server.mail.clone();
    let allow = |allowed: bool| CLOSED_FIRST.map(|op| mail.policy.set(op, allowed, mail.policy.read(op).limit));
    if !immediately {
        s.say("Press BREAK To Abort")?;
        allow(false);
        match wait_for_sessions(s) {
            Ok(()) => {}
            Err(Stop::Cancel) => {
                allow(true);
                return Ok(false);
            }
            Err(Stop::Hangup) => {
                allow(true);
                return Err(Stop::Hangup);
            }
        }
    }
    s.say("Stopping the Mail Service processes")?;
    if mail.is_gateway() {
        s.say("Stopping the Mail Gateway")?;
    }
    let _ = s.server.stop_service(Service::Mail);
    Ok(true)
}

/// List the open sessions, then each as it ends.
fn wait_for_sessions(s: &mut Session) -> Outcome {
    s.say("Mail Service will stop when last user logs off")?;
    s.say("Outstanding Mail Service sessions:")?;
    let mail = s.server.mail.clone();
    let open = || -> Vec<(u32, String)> { mail.sessions.active().into_iter().map(|a| (a.token, a.user.to_string())).collect() };
    let mut waiting = open();
    if waiting.is_empty() {
        return s.say("None found.").map_err(Stop::from);
    }
    for (_, user) in &waiting {
        s.say(&format!("  {user}"))?;
    }
    s.say("Sessions ended:")?;
    while !waiting.is_empty() {
        if s.term.key_within(std::time::Duration::from_secs(3))? == Some(super::term::CTRL_C) {
            return Err(Stop::Cancel);
        }
        let still = open();
        for (_, user) in waiting.iter().filter(|w| !still.contains(w)) {
            s.say(&format!("  {user}"))?;
        }
        waiting = still;
    }
    Ok(())
}

/// Shutdown Mail Service, before it is expunged: the service stops, and
/// the mail on its queues goes to another Mail Service.
fn shutdown(s: &mut Session) -> Outcome {
    if s.server.state(Service::Mail) != Some(Run::Started) {
        return s.say("Mail Service NOT started.").map_err(Stop::from);
    }
    let immediately = s.confirm("Stop immediately")?;
    s.say("Preparing for Mail Service Expunge")?;
    if !s.confirm("Confirm")? {
        return s.say("Command Cancelled").map_err(Stop::from);
    }
    // The dead letter box goes with the service.
    let own = crate::xns::mail::routing::postmaster(&here(&s.server)).to_string();
    let left = s.server.mail.mailboxes().unwrap_or_default().into_iter().filter(|m| !m.eq_ignore_ascii_case(&own)).count();
    if left > 0 {
        s.say(&format!("There are still mailboxes on this server ({left} of them)."))?;
        if !s.confirm("Continue")? {
            return s.say("Command Cancelled").map_err(Stop::from);
        }
    }
    if !close_down(s, immediately)? {
        return s.say("Command Cancelled").map_err(Stop::from);
    }
    s.say("Mail Service has stopped.")?;
    loop {
        let queued = s.server.mail.forward_queue_length() + s.server.mail.pending_queue_length();
        if queued == 0 {
            break;
        }
        s.say(&format!("There are queued messages which must be moved to another MS ({queued})"))?;
        // BREAK is disabled in the Services, which leaves no way out when
        // no other Mail Service can be reached; here it leaves the mail.
        let typed = match s.ask("Name of a MS that this mail can be sent to") {
            Err(Stop::Cancel) => return s.say("Shutdown failed. Mail Service stopped.").map_err(Stop::from),
            other => other?,
        };
        if typed.is_empty() {
            continue;
        }
        let n = Name::parse(&s.server.qualify(&typed), &Name::default());
        let Some(them) = registered(s, &n).filter(|d| !registration::same_server(&s.server.chs, d, &here(&s.server))) else {
            s.say("Not a valid MS name.")?;
            continue;
        };
        if let Err(why) = crate::xns::mail::forward::offload(&s.server, &them) {
            s.say(match why {
                NotOffloaded::Unavailable => "The specified MS is no longer available",
                NotOffloaded::Busy => "The specified MS is too busy",
                NotOffloaded::NoRoom => "Not enough disk space on the specified MS",
                NotOffloaded::Trouble => "Unexpected problem",
            })?;
        }
    }
    s.say("MS Shutdown finished.  Reboot and Expunge.").map_err(Stop::from)
}

pub mod gateway;

#[cfg(test)]
mod tests;
