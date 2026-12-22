//! The Server Monitor Service context (SMS): its commands, questions and
//! texts are those of Services 11.2 (`SMOperatorImpl`,
//! `SMOperatorSupport`, `SMS.messages`).

use super::{format, Access, Command, Context, Outcome, Session, Stop};
use super::remote::Unreached;
use super::test::Whereabouts;
use crate::catalog::Service;
use crate::chs::Name;
use crate::server::{Run, Server};
use crate::esr::Recipient;
use crate::xns::client::clearinghouse::{ask_others, Answer};
use crate::xns::client::Who;
use crate::sms::notice::{place, statistics as statistics_lines};
use crate::sms::{Notification, Watched, Workstation, BACKUP_FILE, RATES, USUAL_RATE};
use crate::xns::esr::{self, Failure};
use crate::xns::idp::Addr;

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::ServerMonitor)), access, when, run }
}

/// Every command but Start is there only while the service is started
/// (`SMOperatorImpl` entries 4, 6, 31 and 53), and Start only while it is
/// stopped.
pub static COMMANDS: &[Command] = &[
    cmd("Add Monitored Server", Access::Enabled, started, add_server),
    cmd("Add User Notification", Access::Enabled, started, add_user),
    cmd("Backup Server Monitor", Access::Enabled, started, backup),
    cmd("Change Sampling Rate", Access::Enabled, started, change_rate),
    cmd("Delete Remote Server's Event Recipient", Access::Enabled, started, delete_recipient),
    cmd("List Monitored Servers", Access::Anyone, started, list_servers),
    cmd("List Remote Server's Event Recipients", Access::Anyone, started, list_recipients),
    cmd("List User Notifications", Access::Anyone, started, list_users),
    cmd("Remove Monitored Server", Access::Enabled, started, remove_server),
    cmd("Remove User Notification", Access::Enabled, started, remove_user),
    cmd("Show Monitored Server Statistics", Access::Anyone, started, statistics),
    cmd("Show Server Monitor Configuration", Access::Anyone, started, configuration),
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
/// gives its own; Err is the message for a part that is too long.  The
/// local name is checked first, then the domain, then the organization
/// (SMOperatorSupport entry 9).
fn full_name(server: &Server, typed: &str, kind: NameKind) -> Result<Name, String> {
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

fn text(n: &Name) -> String {
    format!("{}:{}:{}", n.object, n.domain, n.organization)
}

/// Where a name or address typed for a server or workstation is
/// (`SMOperatorSupport` entry 13): what it is called and its address, or
/// the message for one that can't be found.
pub fn locate(server: &Server, typed: &str, kind: NameKind, who: Option<&Who>) -> Result<Workstation, String> {
    let typed = typed.trim();
    let at = |name: String, a: Addr| Workstation { name, net: u32::from_be_bytes(a.net), host: a.host };
    match super::test::whereabouts(server, typed).map_err(|_| format!("\"{typed}\" is in an bad format."))? {
        Whereabouts::At(a) => Ok(at(typed.to_string(), a)),
        Whereabouts::Named { net, .. } => {
            let n = full_name(server, typed, kind)?;
            let (found, a) = crate::xns::client::clearinghouse::locate(&server.client, &server.chs, &n, who).ok_or_else(|| {
                if server.chs.lookup(&n).is_ok() {
                    format!("Found \"{typed}\" but cannot get its address.")
                } else {
                    format!("Cannot find \"{typed}\" in the Clearinghouse.")
                }
            })?;
            Ok(at(text(&found), Addr { net: net.unwrap_or(a.net), ..a }))
        }
    }
}

/// A user to be told, by the name the Clearinghouse gives them
/// (`SMOperatorSupport` entry 14), or the message for one it doesn't know.
pub fn user(server: &Server, typed: &str, who: Option<&Who>) -> Result<String, String> {
    let n = full_name(server, typed, NameKind::User)?;
    if let Ok(found) = server.chs.lookup(&n) {
        return Ok(text(&found));
    }
    let known = if server.chs.domain_exists(&n.organization, &n.domain) {
        Some(false)
    } else {
        ask_others(&server.client, who, |c| match c.ok()?.known(&n).ok()? {
            Answer::Known(_) => Some(true),
            Answer::NoSuchName => Some(false),
            Answer::Other => None,
        })
    };
    match known {
        Some(true) => Ok(text(&n)),
        Some(false) => Err(format!("Cannot find \"{}\" in the Clearinghouse.", typed.trim())),
        None => Err("The Clearinghouse Server is down.".into()),
    }
}

/// The monitored server a typed name or address names, or None (said why).
fn monitored(s: &mut Session, typed: &str) -> Result<Option<Watched>, Stop> {
    match find_monitored(&s.server, typed) {
        Ok(w) => Ok(Some(w)),
        Err(why) => {
            s.say(&why)?;
            Ok(None)
        }
    }
}

/// The same, for the server itself (the management API).
pub fn find_monitored(server: &Server, typed: &str) -> Result<Watched, String> {
    let typed = typed.trim();
    let name = match format::place(typed) {
        Ok(format::Place::Address { .. }) => typed.to_string(),
        Ok(format::Place::Named { .. }) | Err(_) => text(&full_name(server, typed, NameKind::Server)?),
    };
    if let Some(w) = server.sms.server(&name) {
        return Ok(w);
    }
    if server.sms.servers().unwrap_or_default().is_empty() {
        return Err(NO_SERVERS.into());
    }
    Err(format!("\"{typed}\" is not being monitored by this Server Monitor."))
}

const NO_SERVERS: &str = "This Server Monitor does not have a configuration of servers to monitor.";

fn ask_server(s: &mut Session) -> Result<String, Stop> {
    s.ask_needed("Server name", "")
}

/// A user as asked for: the name, and the workstation to tell at once
/// (`SMOperatorSupport` entry 25).
struct Asked {
    user: String,
    workstation: Option<String>,
}

fn ask_user(s: &mut Session) -> Result<Asked, Stop> {
    let user = s.ask_needed("User's name", "")?;
    let workstation = if s.confirm("Immediate Notification?")? { Some(s.ask_needed("Workstation name (or address)", "")?) } else { None };
    Ok(Asked { user, workstation })
}

/// Put a user on a server's list, as they were asked for.
pub fn notify(server: &Server, w: &Watched, who: Option<&Who>, name: &str, workstation: Option<&str>) -> Result<String, String> {
    let user = user(server, name, who)?;
    let workstation = workstation.map(|t| locate(server, t, NameKind::Workstation, who)).transpose()?;
    server.sms.add_notification(&Notification { server: w.name.clone(), user: user.clone(), workstation }).map_err(|_| UNEXPECTED)?;
    Ok(user)
}

const UNEXPECTED: &str = "Unexpected Server Monitor problem. Please try again.";

/// Entry 46: everything is asked first, and the server is added with the
/// first user that can be told, so one without any is not.
fn add_server(s: &mut Session) -> Outcome {
    loop {
        let typed = ask_server(s)?;
        let rate = s.ask_number("Sampling rate in minutes", RATES, Some(USUAL_RATE))?;
        let mut users = vec![ask_user(s)?];
        while s.confirm_default("Notify another user?", false)? {
            users.push(ask_user(s)?);
        }
        let who = who(s);
        match locate(&s.server, &typed, NameKind::Server, who.as_ref()) {
            Err(why) => s.say(&why)?,
            Ok(at) => add_asked(s, &Watched { name: at.name, net: at.net, host: at.host, rate }, &users, who.as_ref())?,
        }
        if !s.confirm_default("Add another monitored server?", false)? {
            return Ok(());
        }
    }
}

fn add_asked(s: &mut Session, w: &Watched, users: &[Asked], who: Option<&Who>) -> Outcome {
    if s.server.sms.server(&w.name).is_some() {
        return say(s, &already(w));
    }
    let mut told = 0;
    for u in users {
        match notify(&s.server, w, who, &u.user, u.workstation.as_deref()) {
            Ok(_) => told += 1,
            Err(why) => s.say(&why)?,
        }
    }
    if told == 0 {
        return Ok(());
    }
    match add_located(&s.server, w, who) {
        Ok(None) => {}
        Ok(Some(warning)) | Err(warning) => s.say(&warning)?,
    }
    say(s, "Done")
}

fn already(w: &Watched) -> String {
    format!("\"{}\" is already being monitored by this Server Monitor.", w.name)
}

/// Entry 47.
fn remove_server(s: &mut Session) -> Outcome {
    let typed = ask_server(s)?;
    if !s.confirm("Confirm")? || !s.confirm("Are you sure?")? {
        return Ok(());
    }
    let Some(w) = monitored(s, &typed)? else { return Ok(()) };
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
    match server.sms.add(w) {
        Ok(true) => Ok(match register(server, w, who) {
            Ok(()) => None,
            Err(Failure::NoProgram) => Some("Added but register failed. Server does not have event reporting service, but SMS will monitor it.".into()),
            Err(f) => Some(format!("Added but register failed. {} Retry later with Verify Monitored Server commmand.", failure_text(&f))),
        }),
        Ok(false) => Err(already(w)),
        Err(_) => Err(UNEXPECTED.into()),
    }
}

/// Stop monitoring a server, as Remove Monitored Server does once
/// confirmed: unregister from it, then remove it and its notifications.
/// Some when unregistering failed (the server is removed all the same).
pub fn remove_monitored(server: &Server, w: &Watched, who: Option<&Who>) -> Option<String> {
    let warning = if server.sms.registered(&w.name) {
        unregister(server, w, &me(server), who).err().map(|f| format!("Removing but unregister failed. {}", failure_text(&f)))
    } else {
        None
    };
    let _ = server.sms.remove(&w.name);
    warning
}

/// The logged-on user, for the credentials a call to another server
/// falls back on.
fn who(s: &Session) -> Option<Who> {
    s.user().and_then(|u| u.key.map(|key| Who { name: Name::parse(&u.name, &Name::default()), key }))
}

/// Entry 25.
fn change_rate(s: &mut Session) -> Outcome {
    let typed = ask_server(s)?;
    let rate = s.ask_number("New sampling rate in minutes", RATES, None)?;
    if !s.confirm("Confirm")? {
        return Ok(());
    }
    let Some(w) = monitored(s, &typed)? else { return Ok(()) };
    let _ = s.server.sms.set_rate(&w.name, rate);
    say(s, "Done")
}

/// Entry 23.
fn add_user(s: &mut Session) -> Outcome {
    let typed = ask_server(s)?;
    loop {
        let asked = ask_user(s)?;
        if s.confirm("Confirm")? {
            let Some(w) = monitored(s, &typed)? else { return Ok(()) };
            let who = who(s);
            match notify(&s.server, &w, who.as_ref(), &asked.user, asked.workstation.as_deref()) {
                Ok(_) => s.say("Done")?,
                Err(why) => s.say(&why)?,
            }
        }
        if !s.confirm_default("Notify another user?", false)? {
            return Ok(());
        }
    }
}

/// Entry 32.
fn remove_user(s: &mut Session) -> Outcome {
    let typed = ask_server(s)?;
    let name = s.ask_needed("User's name", "")?;
    if !s.confirm("Confirm")? || !s.confirm("Are you sure?")? {
        return Ok(());
    }
    let Some(w) = monitored(s, &typed)? else { return Ok(()) };
    match find_told(&s.server, &w, &name) {
        Ok(n) => {
            let _ = s.server.sms.remove_notification(&n);
            say(s, "Done")
        }
        Err(why) => say(s, &why),
    }
}

/// The user of a server's list a typed name names.
pub fn find_told(server: &Server, w: &Watched, typed: &str) -> Result<Notification, String> {
    let name = text(&full_name(server, typed, NameKind::User)?);
    server.sms.notifications(&w.name).unwrap_or_default().into_iter().find(|n| n.user.eq_ignore_ascii_case(&name)).ok_or_else(|| "No user notification.".into())
}

/// A server with a star when this one is an event recipient of it
/// (`SMOperatorSupport` entry 15).
fn server_line(s: &Session, w: &Watched) -> String {
    let star = if s.server.sms.registered(&w.name) { "*" } else { " " };
    format!("{} {star}", place(&w.name, w.net, w.host))
}

/// The servers, or None (said there are none).
fn servers(s: &mut Session) -> Result<Option<Vec<Watched>>, Stop> {
    let all = s.server.sms.servers().unwrap_or_default();
    if all.is_empty() {
        s.say(NO_SERVERS)?;
        return Ok(None);
    }
    Ok(Some(all))
}

/// Entry 24.
fn list_servers(s: &mut Session) -> Outcome {
    let Some(all) = servers(s)? else { return Ok(()) };
    let out: String = all.iter().map(|w| server_line(s, w) + "\n").collect();
    s.term.put(&out).map_err(Stop::from)
}

/// Entry 29: the users by name alone.
fn list_users(s: &mut Session) -> Outcome {
    let typed = ask_server(s)?;
    let Some(w) = monitored(s, &typed)? else { return Ok(()) };
    let users = s.server.sms.notifications(&w.name).unwrap_or_default();
    if users.is_empty() {
        return say(s, "No user notification.");
    }
    let out: String = users.iter().map(|n| format!("{}\n", n.user)).collect();
    s.term.put(&out).map_err(Stop::from)
}

/// Put `lines` under a server's line, eight blanks in.
fn put_under(out: &mut String, lines: impl IntoIterator<Item = String>) {
    for l in lines {
        out.push_str(&format!("        {l}\n"));
    }
}

/// Entry 33.
fn configuration(s: &mut Session) -> Outcome {
    let Some(all) = servers(s)? else { return Ok(()) };
    let mut out = String::new();
    for w in &all {
        out.push_str(&bracketed(s, w));
        put_under(&mut out, [format!("Sampling rate (in minutes): {}", w.rate)]);
        for n in s.server.sms.notifications(&w.name).unwrap_or_default() {
            put_under(&mut out, [format!("User's name: {}", n.user)]);
            put_under(&mut out, n.workstation.map(|t| format!("Workstation address: {}", place(&t.name, t.net, t.host))));
        }
    }
    s.term.put(&out).map_err(Stop::from)
}

/// "[<name> (Net <net>,  Processor <processor>)] *", over what is said of
/// the server.
fn bracketed(s: &Session, w: &Watched) -> String {
    let star = if s.server.sms.registered(&w.name) { "*" } else { " " };
    format!("[{}] {star}\n", place(&w.name, w.net, w.host))
}

/// The server chosen for a command, or every one (entries 34 and 41):
/// None when there is none (said why).
enum Chosen {
    One(Watched),
    All(Vec<Watched>),
}

fn choose_servers(s: &mut Session) -> Result<Option<Chosen>, Stop> {
    match s.choose_default("Choose option", &["Specified monitored server", "All monitored servers"], Some(1))? {
        0 => {
            let typed = ask_server(s)?;
            Ok(monitored(s, &typed)?.map(Chosen::One))
        }
        _ => Ok(servers(s)?.map(Chosen::All)),
    }
}

fn statistics(s: &mut Session) -> Outcome {
    let chosen = match choose_servers(s)? {
        None => return Ok(()),
        Some(Chosen::One(w)) => vec![w],
        Some(Chosen::All(all)) => all,
    };
    let mut out = String::new();
    for w in &chosen {
        out.push_str(&bracketed(s, w));
        put_under(&mut out, statistics_lines(w, &s.server.sms.record(&w.name).unwrap_or_default()));
    }
    s.term.put(&out).map_err(Stop::from)
}

/// Ask for the backup location, offering the last one, and find its
/// directory; None when it isn't confirmed or can't be reached (said why).
fn location(s: &mut Session) -> Result<Option<(String, super::remote::Place)>, Stop> {
    let path = s.ask_needed("Backup location", &s.server.sms.backup_location())?;
    if !s.confirm("Confirm")? {
        return Ok(None);
    }
    match super::remote::resolve(s, &path) {
        Ok(p) => Ok(Some((path, p))),
        Err(why) => {
            let why = if matches!(why, Unreached::Malformed(_)) { "The pathname is incorrectly specified." } else { why.message() };
            s.say(why)?;
            Ok(None)
        }
    }
}

/// Entry 36.
fn backup(s: &mut Session) -> Outcome {
    let Some((path, mut place)) = location(s)? else { return Ok(()) };
    let data = match s.server.sms.backup() {
        Ok(d) => d,
        Err(_) => return say(s, "Backup failed. Unexpected error."),
    };
    let who = super::remote::filing_user(s);
    let r = place.store_version(BACKUP_FILE, &data, s.server.file_time(), who, 1);
    place.finish();
    match r {
        Ok(()) => {
            let _ = s.server.sms.set_backup_location(&path);
            say(s, "Done")
        }
        Err(why) => say(s, &format!("Backup failed. {why}")),
    }
}

/// Entry 12: a configuration that can't be restored leaves the service to
/// start with its own.
fn start(s: &mut Session) -> Outcome {
    let restored = s.confirm_default("Restore configuration from backup?", false)? && restore(s)?;
    let _ = s.server.start_service(Service::ServerMonitor);
    s.say(if restored { "Starting Server Monitor with backup configuration." } else { "Starting Server Monitor with local configuration." })?;
    if s.server.sms.servers().unwrap_or_default().is_empty() {
        s.say(NO_SERVERS)?;
    }
    say(s, "This Server Monitor is now started.")
}

/// Whether the configuration was restored (said why not).
fn restore(s: &mut Session) -> Result<bool, Stop> {
    let Some((path, mut place)) = location(s)? else { return Ok(false) };
    let r = match place.highest(BACKUP_FILE) {
        None => Err("The file is not found.".to_string()),
        Some(e) => place.read(&e),
    };
    place.finish();
    match r.and_then(|data| s.server.sms.restore(&data)) {
        Ok(()) => {
            let _ = s.server.sms.set_backup_location(&path);
            Ok(true)
        }
        Err(why) => {
            s.say(&format!("Restore failed. {why}"))?;
            Ok(false)
        }
    }
}

fn stop(s: &mut Session) -> Outcome {
    let _ = s.server.stop_service(Service::ServerMonitor);
    say(s, "This Server Monitor is now stopped.")
}

/// Verify registers this server as an event recipient again (entry 41).
/// Services verifies every server in the background, its lines going to
/// whoever is at the console; Drongo says them where they were asked for.
fn verify(s: &mut Session) -> Outcome {
    let who = who(s);
    match choose_servers(s)? {
        None => Ok(()),
        Some(Chosen::One(w)) => {
            let line = verify_one(&s.server, &w, who.as_ref());
            say(s, &line)
        }
        Some(Chosen::All(all)) => {
            s.say("Verify all monitored servers - begin ... Command may take awhile.")?;
            for w in &all {
                let line = verify_one(&s.server, w, who.as_ref());
                s.say(&line)?;
            }
            say(s, "Verify all monitored servers - end.")
        }
    }
}

/// Verify one server: what the Executive says of it (entry 14).
pub fn verify_one(server: &Server, w: &Watched, who: Option<&Who>) -> String {
    match register(server, w, who) {
        Ok(()) => format!("Verified {}.", w.name),
        Err(Failure::NoProgram) => format!("Verify {} failed. Server does not have event reporting service, but SMS monitors it.", w.name),
        // Registered already: the one answer Verify takes as no failure.
        Err(ALREADY) => "Server is already verified.".into(),
        Err(f) => format!("Verify {} failed. {}", w.name, failure_text(&f)),
    }
}

/// A monitored server's Courier address.
fn courier_at(w: &Watched) -> Addr {
    Addr { net: w.net.to_be_bytes(), host: w.host, socket: crate::xns::COURIER_SOCKET }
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
    let r = if is_me(server, w) {
        let mut r = me(server);
        let (d, o) = server.domain();
        r.privileged = u16::from(server.chs.administers(&r.name, &o, &d));
        local(server.esr.register(esr::SERVER_MONITOR_ENTITY, &r)).map(|_| ())
    } else {
        esr::register(&server.client, courier_at(w), &credentials(server, w, who), esr::SERVER_MONITOR_ENTITY, &me(server))
    };
    if matches!(r, Ok(()) | Err(ALREADY)) {
        let _ = server.sms.set_registered(&w.name, true);
    }
    r
}

/// The answer of a server this one is an event recipient of already.
const ALREADY: Failure = Failure::Error { error: esr::ESR_ERROR, problem: 0 };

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

/// Ask for a server, monitored or not, for the commands about its event
/// recipients (`SMOperatorImpl` entry 11); None if it can't be found (said
/// why).
fn remote_server(s: &mut Session) -> Result<Option<Watched>, Stop> {
    let typed = ask_server(s)?;
    let who = who(s);
    match locate(&s.server, &typed, NameKind::Server, who.as_ref()) {
        Ok(at) => Ok(Some(Watched { name: at.name, net: at.net, host: at.host, rate: USUAL_RATE })),
        Err(why) => {
            s.say(&why)?;
            Ok(None)
        }
    }
}

/// The Server Monitor's event recipients at a server (entity 2,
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

/// Entry 26.
fn list_recipients(s: &mut Session) -> Outcome {
    let Some(w) = remote_server(s)? else { return Ok(()) };
    let Some(all) = remote_recipients(s, &w)? else { return Ok(()) };
    let mut out = String::new();
    for r in &all {
        out.push_str(&place(&r.server_name.to_string(), u32::from_be_bytes(r.address.net), r.address.host));
        out.push('\n');
    }
    out.push_str(&format!("Total SMS Event Recipients: {}\n", all.len()));
    s.term.put(&out).map_err(Stop::from)
}

/// Entry 19.
fn delete_recipient(s: &mut Session) -> Outcome {
    let Some(w) = remote_server(s)? else { return Ok(()) };
    let Some(all) = remote_recipients(s, &w)? else { return Ok(()) };
    if all.is_empty() {
        return say(s, "There are no SMS Event Recipients.");
    }
    let names: Vec<String> = all.iter().map(|r| r.server_name.to_string()).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let i = s.choose_default("Choose Server Monitor Service", &names, None)?;
    let who = who(s);
    match unregister(&s.server, &w, &all[i], who.as_ref()) {
        Ok(()) => say(s, "Done"),
        Err(f) => say(s, failure_text(&f)),
    }
}

#[cfg(test)]
mod tests;
