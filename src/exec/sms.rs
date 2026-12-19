//! The Server Monitor Service context (SMS): its commands and texts are
//! those of Services 11.2 (`SMS.messages`), its procedures those of the
//! Server Monitor Service 10.0 booklet.

use super::{format, Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::Name;
use crate::server::Run;
use crate::sms::{Notification, Watched, BACKUP_FILE, MAX_RATE};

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
    cmd("Delete Remote Server's Event Recipient", Access::Enabled, always, event_recipients),
    cmd("List Monitored Servers", Access::Anyone, always, list_servers),
    cmd("List Remote Server's Event Recipients", Access::Anyone, always, event_recipients),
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

/// A name as typed, in this server's domain and organization unless it
/// gives its own; Err is the message for a part that is too long.
fn full_name(s: &Session, typed: &str) -> Result<Name, String> {
    let (d, o) = s.server.domain();
    let n = Name::parse(typed.trim(), &Name::new("", &d, &o));
    let typed = typed.trim();
    if n.object.len() > crate::chs::MAX_OBJECT {
        return Err(format!("Failed. {typed} local name is too long."));
    }
    if n.domain.len() > crate::chs::MAX_DOMAIN {
        return Err(format!("Failed. {typed} domain name is too long."));
    }
    if n.organization.len() > crate::chs::MAX_ORGANIZATION {
        return Err(format!("Failed. {typed} organization name is too long."));
    }
    Ok(n)
}

fn text(n: &Name) -> String {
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
    let name = match full_name(s, &typed) {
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
        match full_name(s, &typed) {
            Err(why) => s.say(&why)?,
            Ok(n) => {
                let name = text(&n);
                if s.server.sms.server(&name).is_some() {
                    s.say(&format!("\"{name}\" is already being monitored by this Server Monitor."))?;
                } else {
                    let who = s.user().and_then(|u| u.key.map(|key| crate::xns::client::Who { name: Name::parse(&u.name, &Name::default()), key }));
                    match crate::xns::client::clearinghouse::locate(&s.server.client, &s.server.chs, &n, who.as_ref()) {
                        None => s.say(&format!("Cannot find \"{name}\" in the Clearinghouse."))?,
                        Some((found, at)) => {
                            let rate = rate(s, "Sampling rate in minutes", 5)?;
                            let w = Watched { name: text(&found), net: u32::from_be_bytes(at.net), host: at.host, rate };
                            match s.server.sms.add(&w, crate::store::now_unix()) {
                                Ok(true) => s.say("Added but register failed. Server does not have event reporting service, but SMS will monitor it.")?,
                                Ok(false) => s.say(&format!("\"{}\" is already being monitored by this Server Monitor.", w.name))?,
                                Err(_) => s.say("Unexpected Server Monitor problem. Please try again.")?,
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
    let _ = s.server.sms.remove(&w.name);
    say(s, "Done")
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
        match full_name(s, &typed) {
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
        out.push_str(&format!("Total up time: {}\n", format::duration(up)));
        out.push_str(&format!("Total down time: {}\n", format::duration(down)));
        out.push_str(&format!("Last response: {}\n", when(r.last_response)));
        out.push_str(&format!("Last checked: {}\n", when(r.last_checked)));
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
            let why = if why.starts_with("Illegal") { "The pathname is incorrectly specified." } else { why };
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
    let r = place.store_version(BACKUP_FILE, &data, crate::xns::filing::tree::now(), who, 1);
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

/// Verify polls the server now; it has no event reporting service to
/// register with (see `crate::sms`).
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
    for w in &chosen {
        let to = crate::xns::idp::Addr { net: w.net.to_be_bytes(), host: w.host, socket: 0 };
        let answered = (0..3).any(|_| s.server.client.echo(to, std::time::Duration::from_secs(2)));
        if let Some(c) = s.server.sms.polled(&w.name, answered, crate::store::now_unix()) {
            s.server.notify_monitor_change(&c);
        }
        s.say(&format!("Verify {} failed. Server does not have event reporting service, but SMS monitors it.", w.name))?;
    }
    if i == 0 {
        s.say("Verify all monitored servers - end.")?;
    }
    Ok(())
}

/// A monitored server's event recipients: Drongo has no event
/// reporting service to ask, so it has none to list or delete.
fn event_recipients(s: &mut Session) -> Outcome {
    let Some(w) = monitored(s, "Server name")? else { return Ok(()) };
    let _ = w;
    say(s, "Not implemented.")
}

#[cfg(test)]
mod tests;
