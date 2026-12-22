//! The Server Monitor Service context (SMS): its commands and texts are
//! those of Services 11.2 (`SMS.messages`), its procedures those of the
//! Server Monitor Service 10.0 booklet.

use super::{format, Access, Command, Outcome, Session, Stop};
use super::remote::Unreached;
use crate::catalog::Service;
use crate::chs::Name;
use crate::server::{Run, Server};
use crate::esr::Recipient;
use crate::xns::client::Who;
use crate::sms::{Notification, Watched, BACKUP_FILE, MAX_RATE};
use crate::xns::esr::{self, Failure};

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::ServerMonitor), access, when, run }
}

fn always(_: &Session) -> bool {
    true
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Monitored Server", Access::Enabled, always, add_server),
    cmd("Add User Notification", Access::Enabled, always, add_user),
    cmd("Backup Server Monitor", Access::Enabled, always, backup),
    cmd("Change Sampling Rate", Access::Enabled, always, change_rate),
    cmd("Delete Remote Server's Event Recipient", Access::Enabled, always, delete_recipient),
    cmd("List Monitored Servers", Access::Anyone, always, list_servers),
    cmd("List Remote Server's Event Recipients", Access::Anyone, always, list_recipients),
    cmd("List User Notifications", Access::Anyone, always, list_users),
    cmd("Remove Monitored Server", Access::Enabled, always, remove_server),
    cmd("Remove User Notification", Access::Enabled, always, remove_user),
    cmd("Show Monitored Server Statistics", Access::Anyone, always, statistics),
    cmd("Show Server Monitor Configuration", Access::Anyone, always, configuration),
    cmd("Start", Access::Enabled, stopped, start),
    cmd("Stop", Access::Enabled, started, stop),
    cmd("Verify Monitored Server", Access::Enabled, started, verify),
];

fn started(s: &Session) -> bool {
    s.server.state(Service::ServerMonitor) == Some(Run::Started)
}

fn stopped(s: &Session) -> bool {
    s.server.state(Service::ServerMonitor) == Some(Run::Stopped)
}

fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

/// What a typed name names, for the message about a part too long: its
/// `<1>` is the kind's word (SMS.messages 91-93), not the name (Services
/// 11.2 SMOperatorSupport entry 9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameKind {
    Server,
    User,
    Workstation,
}

impl NameKind {
    fn word(self) -> &'static str {
        match self {
            NameKind::Server => "Server",
            NameKind::User => "User",
            NameKind::Workstation => "Workstation",
        }
    }
}

/// A name as typed, in this server's domain and organization unless it
/// gives its own; Err is the message for a part that is too long.
fn full_name(s: &Session, typed: &str, kind: NameKind) -> Result<Name, String> {
    full_name_at(&s.server, typed, kind)
}

/// The same, for the server itself (the management API).  The local name
/// is checked first, then the domain, then the organization
/// (SMOperatorSupport entry 9).
pub fn full_name_at(server: &Server, typed: &str, kind: NameKind) -> Result<Name, String> {
    let (d, o) = server.domain();
    let n = Name::parse(typed.trim(), &Name::new("", &d, &o));
    let kind = kind.word();
    if n.object.len() > crate::chs::MAX_OBJECT {
        return Err(format!("Failed. {kind} local name is too long."));
    }
    if n.domain.len() > crate::chs::MAX_DOMAIN {
        return Err(format!("Failed. {kind} domain name is too long."));
    }
    if n.organization.len() > crate::chs::MAX_ORGANIZATION {
        return Err(format!("Failed. {kind} organization name is too long."));
    }
    Ok(n)
}

pub fn text(n: &Name) -> String {
    format!("{}:{}:{}", n.object, n.domain, n.organization)
}

/// The monitored server a typed name names, or None (said why).
fn monitored(s: &mut Session, prompt: &str) -> Result<Option<Watched>, Stop> {
    if s.server.sms.servers().unwrap_or_default().is_empty() {
        s.say("This Server Monitor does not have a configuration of servers to monitor.")?;
        return Ok(None);
    }
    let typed = s.ask(prompt)?;
    if typed.trim().is_empty() {
        return Ok(None);
    }
    let name = match full_name(s, &typed, NameKind::Server) {
        Ok(n) => text(&n),
        Err(why) => {
            s.say(&why)?;
            return Ok(None);
        }
    };
    match s.server.sms.server(&name) {
        Some(w) => Ok(Some(w)),
        None => {
            s.say(&format!("\"{name}\" is not being monitored by this Server Monitor."))?;
            Ok(None)
        }
    }
}

fn rate(s: &mut Session, prompt: &str, default: u32) -> Result<u32, Stop> {
    loop {
        let a = s.ask_default(prompt, &default.to_string())?;
        match a.trim().parse::<u32>() {
            Ok(n) if (1..=MAX_RATE).contains(&n) => return Ok(n),
            _ => s.say(&format!("Type a number of minutes from 1 to {MAX_RATE}."))?,
        }
    }
}

fn add_server(s: &mut Session) -> Outcome {
    loop {
        let typed = s.ask("Server name")?;
        if typed.trim().is_empty() {
            return Ok(());
        }
        match full_name(s, &typed, NameKind::Server) {
            Err(why) => s.say(&why)?,
            Ok(n) => {
                let name = text(&n);
                if s.server.sms.server(&name).is_some() {
                    s.say(&format!("\"{name}\" is already being monitored by this Server Monitor."))?;
                } else {
                    let who = who(s);
                    match crate::xns::client::clearinghouse::locate(&s.server.client, &s.server.chs, &n, who.as_ref()) {
                        None => s.say(&format!("Cannot find \"{name}\" in the Clearinghouse."))?,
                        Some((found, at)) => {
                            let rate = rate(s, "Sampling rate in minutes", 5)?;
                            let w = Watched { name: text(&found), net: u32::from_be_bytes(at.net), host: at.host, rate };
                            match add_located(&s.server, &w, who.as_ref()) {
                                Ok(None) => {}
                                Ok(Some(warning)) | Err(warning) => s.say(&warning)?,
                            }
                        }
                    }
                }
            }
        }
        if !s.confirm("Add another monitored server?")? {
            return say(s, "Done");
        }
    }
}

fn remove_server(s: &mut Session) -> Outcome {
    let Some(w) = monitored(s, "Server name")? else { return Ok(()) };
    if !s.confirm("Are you sure?")? {
        return Ok(());
    }
    let who = who(s);
    if let Some(warning) = remove_monitored(&s.server, &w, who.as_ref()) {
        s.say(&warning)?;
    }
    say(s, "Done")
}

/// Add a server found in the Clearinghouse and register this server as
/// its event recipient, as Add Monitored Server does: Ok(None) when both
/// went through, Ok(Some) what the Executive says when the server was
/// added but registering failed, Err why it was not added.
pub fn add_located(server: &Server, w: &Watched, who: Option<&Who>) -> Result<Option<String>, String> {
    match server.sms.add(w, crate::store::now_unix()) {
        Ok(true) => Ok(match register(server, w, who) {
            Ok(()) => None,
            Err(Failure::NoProgram) => Some("Added but register failed. Server does not have event reporting service, but SMS will monitor it.".into()),
            Err(f) => Some(format!("Added but register failed. {} Retry later with Verify Monitored Server commmand.", failure_text(&f))),
        }),
        Ok(false) => Err(format!("\"{}\" is already being monitored by this Server Monitor.", w.name)),
        Err(_) => Err("Unexpected Server Monitor problem. Please try again.".into()),
    }
}

/// Stop monitoring a server, as Remove Monitored Server does once
/// confirmed: unregister from it, then remove it and its notifications.
/// Some when unregistering failed (the server is removed all the same).
pub fn remove_monitored(server: &Server, w: &Watched, who: Option<&Who>) -> Option<String> {
    let warning = match unregister(server, w, &me(server), who) {
        Ok(()) | Err(Failure::NoProgram) => None,
        Err(f) => Some(format!("Removing but unregister failed. {}", failure_text(&f))),
    };
    let _ = server.sms.remove(&w.name);
    warning
}

/// The logged-on user, for the credentials a call to another server
/// falls back on.
fn who(s: &Session) -> Option<Who> {
    s.user().and_then(|u| u.key.map(|key| Who { name: Name::parse(&u.name, &Name::default()), key }))
}

fn change_rate(s: &mut Session) -> Outcome {
    let Some(w) = monitored(s, "Server name")? else { return Ok(()) };
    let r = rate(s, "New sampling rate in minutes", w.rate)?;
    let _ = s.server.sms.set_rate(&w.name, r);
    say(s, "Done")
}

fn add_user(s: &mut Session) -> Outcome {
    let Some(w) = monitored(s, "Server name")? else { return Ok(()) };
    loop {
        let typed = s.ask("User's name")?;
        if typed.trim().is_empty() {
            return Ok(());
        }
        match full_name(s, &typed, NameKind::User) {
            Err(why) => s.say(&why)?,
            Ok(n) => {
                let workstation = if s.confirm("Immediate Notification?")? { s.ask("Workstation name (or address)")? } else { String::new() };
                let _ = s.server.sms.add_notification(&Notification { server: w.name.clone(), user: text(&n), workstation: workstation.trim().to_string() });
            }
        }
        if !s.confirm("Notify another user?")? {
            return say(s, "Done");
        }
    }
}

fn remove_user(s: &mut Session) -> Outcome {
    let Some(w) = monitored(s, "Server name")? else { return Ok(()) };
    let users = s.server.sms.notifications(&w.name).unwrap_or_default();
    if users.is_empty() {
        return say(s, "No user notification.");
    }
    let labels: Vec<String> = users.iter().map(|n| n.user.clone()).collect();
    let Some(i) = s.choose("User's name", &labels)? else { return Ok(()) };
    let _ = s.server.sms.remove_notification(&users[i]);
    say(s, "Done")
}

/// "<name> (Net <net>,  Processor <processor>) <state>", as SMS lists a
/// server.
fn server_line(s: &Session, w: &Watched) -> String {
    let state = s.server.sms.record(&w.name).map(|r| r.health).unwrap_or_default();
    format!("{} (Net {},  Processor {}) {}", w.name, format::number(u64::from(w.net)), format::processor(w.host), state.text())
}

fn list_servers(s: &mut Session) -> Outcome {
    let all = s.server.sms.servers().unwrap_or_default();
    if all.is_empty() {
        return say(s, "This Server Monitor does not have a configuration of servers to monitor.");
    }
    let mut out = String::new();
    for w in &all {
        out.push_str(&server_line(s, w));
        out.push('\n');
    }
    s.term.put(&out).map_err(Stop::from)
}

fn users_text(s: &Session, w: &Watched) -> String {
    let users = s.server.sms.notifications(&w.name).unwrap_or_default();
    if users.is_empty() {
        return "No user notification.\n".into();
    }
    let mut out = String::new();
    for n in users {
        out.push_str(&format!("User's name: {}\n", n.user));
        if !n.workstation.is_empty() {
            out.push_str(&format!("Workstation address: {}\n", n.workstation));
        }
    }
    out
}

fn list_users(s: &mut Session) -> Outcome {
    let Some(w) = monitored(s, "Server name")? else { return Ok(()) };
    let out = users_text(s, &w);
    s.term.put(&out).map_err(Stop::from)
}

fn configuration(s: &mut Session) -> Outcome {
    let all = s.server.sms.servers().unwrap_or_default();
    if all.is_empty() {
        return say(s, "This Server Monitor does not have a configuration of servers to monitor.");
    }
    let mut out = String::new();
    for w in &all {
        out.push_str(&server_line(s, w));
        out.push('\n');
        out.push_str(&format!("Sampling rate (in minutes): {}\n", w.rate));
        out.push_str(&users_text(s, w));
    }
    s.term.put(&out).map_err(Stop::from)
}

fn when(t: Option<i64>) -> String {
    t.map_or_else(|| "unknown".into(), format::local_date)
}

fn statistics(s: &mut Session) -> Outcome {
    let options = ["All monitored servers".to_string(), "Specified monitored server".to_string()];
    let Some(i) = s.choose("Choose option", &options)? else { return Ok(()) };
    let chosen = if i == 0 {
        let all = s.server.sms.servers().unwrap_or_default();
        if all.is_empty() {
            return say(s, "This Server Monitor does not have a configuration of servers to monitor.");
        }
        all
    } else {
        match monitored(s, "Server name")? {
            Some(w) => vec![w],
            None => return Ok(()),
        }
    };
    let now = crate::store::now_unix();
    let mut out = String::new();
    for w in &chosen {
        let r = s.server.sms.record(&w.name).unwrap_or_default();
        let (up, down) = r.totals(now);
        out.push_str(&server_line(s, w));
        out.push('\n');
        out.push_str(&format!("Monitoring session start time: {}\n", format::local_date(r.session_start)));
        out.push_str(&format!("Sampling rate (in minutes): {}\n", w.rate));
        out.push_str(&format!("Server state: {}\n", r.health.text()));
        out.push_str(&format!("Up-down count: {}\n", r.up_down_count));
        out.push_str(&format!("Total up time: {}\n", format::elapsed(up, format::Finest::Minutes)));
        out.push_str(&format!("Total down time: {}\n", format::elapsed(down, format::Finest::Minutes)));
        out.push_str(&format!("Last response: {}\n", when(r.last_response)));
        out.push_str(&format!("Last checked: {}\n", when(r.last_checked)));
        out.push_str(&format!("Last restart: {}\n", when(r.last_restart)));
    }
    s.term.put(&out).map_err(Stop::from)
}

/// The backup location's directory, or None (said why).
fn location(s: &mut Session) -> Result<Option<super::remote::Place>, Stop> {
    let path = s.ask("Backup location")?;
    if path.trim().is_empty() {
        return Ok(None);
    }
    match super::remote::resolve(s, &path) {
        Ok(p) => Ok(Some(p)),
        Err(why) => {
            let why = if matches!(why, Unreached::Malformed(_)) { "The pathname is incorrectly specified." } else { why.message() };
            s.say(why)?;
            Ok(None)
        }
    }
}

fn backup(s: &mut Session) -> Outcome {
    let data = match s.server.sms.backup() {
        Ok(d) => d,
        Err(_) => return say(s, "Backup failed. Unexpected error."),
    };
    let Some(mut place) = location(s)? else { return Ok(()) };
    let who = super::remote::filing_user(s);
    let r = place.store_version(BACKUP_FILE, &data, s.server.file_time(), who, 1);
    place.finish();
    match r {
        Ok(()) => say(s, "Done"),
        Err(why) => say(s, &format!("Backup failed. {why}")),
    }
}

fn start(s: &mut Session) -> Outcome {
    if s.confirm("Restore configuration from backup?")? {
        let Some(mut place) = location(s)? else { return Ok(()) };
        let r = match place.highest(BACKUP_FILE) {
            None => Err("The file is not found.".to_string()),
            Some(e) => place.read(&e),
        };
        place.finish();
        match r.and_then(|data| s.server.sms.restore(&data, crate::store::now_unix())) {
            Ok(()) => s.say("Starting Server Monitor with backup configuration.")?,
            Err(why) => return say(s, &format!("Restore failed. {why}")),
        }
    } else {
        s.say("Starting Server Monitor with local configuration.")?;
    }
    let _ = s.server.start_service(Service::ServerMonitor);
    say(s, "This Server Monitor is now started.")
}

fn stop(s: &mut Session) -> Outcome {
    let _ = s.server.stop_service(Service::ServerMonitor);
    say(s, "This Server Monitor is now stopped.")
}

/// Verify polls the server now and registers this server as its event
/// recipient again (`SMOperatorImpl`, `ServerMonitorImpl` entry 32).
fn verify(s: &mut Session) -> Outcome {
    let options = ["All monitored servers".to_string(), "Specified monitored server".to_string()];
    let Some(i) = s.choose("Choose option", &options)? else { return Ok(()) };
    let chosen = if i == 0 {
        s.say("Verify all monitored servers - begin ... Command may take awhile.")?;
        s.server.sms.servers().unwrap_or_default()
    } else {
        match monitored(s, "Server name")? {
            Some(w) => vec![w],
            None => return Ok(()),
        }
    };
    let who = who(s);
    for w in &chosen {
        let line = verify_one(&s.server, w, who.as_ref());
        s.say(&line)?;
    }
    if i == 0 {
        s.say("Verify all monitored servers - end.")?;
    }
    Ok(())
}

/// Verify one server: poll it now and register again; what the Executive
/// says of it.
pub fn verify_one(server: &Server, w: &Watched, who: Option<&Who>) -> String {
    let booted = server.poll(w);
    if let Some(c) = server.sms.polled(&w.name, booted, crate::store::now_unix()) {
        server.notify_monitor_change(&c);
    }
    match register(server, w, who) {
        Ok(()) => format!("Verified {}.", w.name),
        Err(Failure::NoProgram) => format!("Verify {} failed. Server does not have event reporting service, but SMS monitors it.", w.name),
        // Registered already: the one answer Verify takes as no failure.
        Err(Failure::Error { error: esr::ESR_ERROR, problem: 0 }) => "Server is already verified.".into(),
        Err(f) => format!("Verify {} failed. {}", w.name, failure_text(&f)),
    }
}

/// A monitored server's Courier address.
fn courier_at(w: &Watched) -> crate::xns::idp::Addr {
    crate::xns::idp::Addr { net: w.net.to_be_bytes(), host: w.host, socket: crate::xns::COURIER_SOCKET }
}

/// This server as an event recipient (`ServerMonitorImpl` entry 32): its
/// name twice, not privileged (the monitored server decides that), and
/// its Courier address.
fn me(server: &Server) -> Recipient {
    let n = Name::parse(&server.name(), &Name::default());
    Recipient { name: n.clone(), privileged: 0, server_name: n, address: server.courier_address() }
}

/// The credentials the Server Monitor calls a monitored server's Event
/// Site Registration with: this server's own strong credentials when its
/// Clearinghouse keeps the monitored server's key (as Services, which
/// calls with the server's own identity), otherwise the logged-on user's
/// simple credentials, otherwise none.
fn credentials(server: &Server, w: &Watched, who: Option<&Who>) -> Vec<u8> {
    let me = Name::parse(&server.name(), &Name::default());
    let them = Name::parse(&w.name, &Name::default());
    if let Some(c) = crate::xns::authentication::own_credentials(&server.chs, &me, &them, w.host, server.clock_offset()) {
        return c;
    }
    let mut b = crate::xns::courier::Writer::default();
    crate::xns::client::simple_credentials(&mut b, who);
    b.done()
}

/// Whether a monitored server is this server itself, which its own
/// network connections do not reach: its Event Site Registration is then
/// called here, as the call over the network would have it.
fn is_me(server: &Server, w: &Watched) -> bool {
    let here = server.courier_address();
    here.net == w.net.to_be_bytes() && here.host == w.host
}

fn local<T>(r: crate::esr::Result<T>) -> Result<T, Failure> {
    r.map_err(|f| match f {
        crate::esr::Failed::Problem(p) => Failure::Error { error: esr::ESR_ERROR, problem: p as u16 },
        crate::esr::Failed::Store(_) => Failure::Error { error: esr::ACCESS_ERROR, problem: esr::Access::AccessRightsIndeterminate as u16 },
    })
}

/// Register this server with a monitored server for the Server Monitor's
/// events (entity 2).
fn register(server: &Server, w: &Watched, who: Option<&Who>) -> Result<(), Failure> {
    if is_me(server, w) {
        let mut r = me(server);
        let (d, o) = server.domain();
        r.privileged = u16::from(server.chs.administers(&r.name, &o, &d));
        return local(server.esr.register(esr::SERVER_MONITOR_ENTITY, &r)).map(|_| ());
    }
    esr::register(&server.client, courier_at(w), &credentials(server, w, who), esr::SERVER_MONITOR_ENTITY, &me(server))
}

fn unregister(server: &Server, w: &Watched, r: &Recipient, who: Option<&Who>) -> Result<(), Failure> {
    if is_me(server, w) {
        return local(server.esr.unregister(esr::SERVER_MONITOR_ENTITY, &r.address));
    }
    esr::unregister(&server.client, courier_at(w), &credentials(server, w, who), esr::SERVER_MONITOR_ENTITY, r)
}

/// What the Server Monitor says of a failed call (`SMS.messages`
/// 126-149, matched to the errors by their order: the findings' Q6).
pub fn failure_text(f: &Failure) -> &'static str {
    const ESR: [&str; 7] = ["Server is already verified.", "Invalid client entity id.", "No such event recipient.", "No such client entity.", "Too many event recipients.", "Too many client entities.", "Invalid address."];
    const ACCESS: [&str; 3] = ["Credentials invalid.", "Access rights insufficient.", "Access rights indeterminate."];
    const AUTH: [&str; 7] = ["Authenication Service is too busy.", "Cannot reach Authenication Service.", "Keys unavailable.", "Strong key does not exist.", "Simple key does not exist.", "Bad password in identity.", "Other error reason."];
    let pick = |table: &[&'static str], i: u16| table.get(usize::from(i)).copied();
    match f {
        Failure::Error { error: esr::ESR_ERROR, problem } => pick(&ESR, *problem),
        Failure::Error { error: esr::ACCESS_ERROR, problem } => pick(&ACCESS, *problem),
        Failure::Error { error: esr::AUTH_CALL_ERROR, problem } => Some(pick(&AUTH, *problem).unwrap_or("Other error reason.")),
        Failure::Rejected(1) => Some("Protocol version mismatch."),
        Failure::Rejected(2) => Some("Procedure is not available."),
        Failure::NoProgram => Some("Not implemented."),
        _ => None,
    }
    .unwrap_or("Unknown error reason.")
}

/// A recipient as the Server Monitor lists it: "<server> (Net <net>,
/// Processor <processor>)".
fn recipient_line(r: &Recipient) -> String {
    format!("{} (Net {},  Processor {})", r.server_name, format::number(u64::from(u32::from_be_bytes(r.address.net))), format::processor(r.address.host))
}

/// The Server Monitor's event recipients at a monitored server (entity 2,
/// procedure 4), or None (said why).
fn remote_recipients(s: &mut Session, w: &Watched) -> Result<Option<Vec<Recipient>>, Stop> {
    let who = who(s);
    let got = if is_me(&s.server, w) { local(s.server.esr.recipients(esr::SERVER_MONITOR_ENTITY)) } else { esr::recipients(&s.server.client, courier_at(w), &credentials(&s.server, w, who.as_ref()), esr::SERVER_MONITOR_ENTITY) };
    match got {
        Ok(all) => Ok(Some(all)),
        // No slot for the entity: nobody registered.
        Err(Failure::Error { error: esr::ESR_ERROR, problem: 3 }) => Ok(Some(Vec::new())),
        Err(f) => {
            s.say(failure_text(&f))?;
            Ok(None)
        }
    }
}

fn list_recipients(s: &mut Session) -> Outcome {
    let Some(w) = monitored(s, "Server name")? else { return Ok(()) };
    let Some(all) = remote_recipients(s, &w)? else { return Ok(()) };
    if all.is_empty() {
        return say(s, "There are no SMS Event Recipients.");
    }
    let mut out = String::new();
    for r in &all {
        out.push_str(&recipient_line(r));
        out.push('\n');
    }
    out.push_str(&format!("Total SMS Event Recipients: {}\n", all.len()));
    s.term.put(&out).map_err(Stop::from)
}

fn delete_recipient(s: &mut Session) -> Outcome {
    let Some(w) = monitored(s, "Server name")? else { return Ok(()) };
    let Some(all) = remote_recipients(s, &w)? else { return Ok(()) };
    if all.is_empty() {
        return say(s, "There are no SMS Event Recipients.");
    }
    let labels: Vec<String> = all.iter().map(recipient_line).collect();
    let Some(i) = s.choose("Choose option", &labels)? else { return Ok(()) };
    if !s.confirm("Are you sure?")? {
        return Ok(());
    }
    let who = who(s);
    match unregister(&s.server, &w, &all[i], who.as_ref()) {
        Ok(()) => say(s, "Done"),
        Err(f) => say(s, failure_text(&f)),
    }
}

#[cfg(test)]
mod tests;
