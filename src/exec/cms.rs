//! The Communications Monitoring Service context (CMS), with the commands
//! of the Communications Monitoring Service 10.0 booklet (610E02870),
//! its prompts and messages.  No CMS code survives to check against, and
//! the booklet's example screens are pictures: where it gives no words
//! (Show Active Log, Show Monitoring Profile, Help, Set Remote Log
//! Handling's last message), the words are Drongo's.

use super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::cms::{Banner, Format, Level, Profile, Protocol, Remote, BYTES, ENTRIES, LOCAL_LINE, MAX_COMMENT};
use crate::server::{Run, Server};

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::CommunicationsMonitoring), access, when, run }
}

fn started(s: &Session) -> bool {
    s.server.state(Service::CommunicationsMonitoring) == Some(Run::Started)
}

fn stopped(s: &Session) -> bool {
    s.server.state(Service::CommunicationsMonitoring) == Some(Run::Stopped)
}

/// Show Statistics is there only while the profile monitors SNA.
fn sna(s: &Session) -> bool {
    started(s) && s.server.cms.profile().protocol == Protocol::Sna
}

pub static COMMANDS: &[Command] = &[
    cmd("Help", Access::Anyone, super::always, help),
    cmd("Register Communications Monitoring Service", Access::Enabled, stopped, register_service),
    cmd("Rename Communications Monitoring Service", Access::Enabled, stopped, rename_service),
    cmd("Save Log", Access::Enabled, started, save_log),
    cmd("Set Log Attributes", Access::Enabled, started, set_log_attributes),
    cmd("Set Log Name", Access::Enabled, started, set_log_name),
    cmd("Set Monitoring Profile", Access::Enabled, started, set_monitoring_profile),
    cmd("Set Protocol", Access::Enabled, started, set_protocol),
    cmd("Set Remote Log Handling", Access::Enabled, started, set_remote_log_handling),
    cmd("Show Active Log", Access::Enabled, started, show_active_log),
    cmd("Show Log", Access::Enabled, started, show_log),
    cmd("Show Monitoring Profile", Access::Enabled, started, show_monitoring_profile),
    cmd("Show Statistics", Access::Enabled, sna, show_statistics),
    cmd("Start Communications Monitoring Service", Access::Enabled, stopped, start),
    cmd("Start Logging", Access::Enabled, started, start_logging),
    cmd("Stop Communications Monitoring Service", Access::Enabled, started, stop),
    cmd("Stop Logging", Access::Enabled, started, stop_logging),
];

fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

const HELP: &str = "The Communications Monitoring Service captures the data crossing one RS-232C
port of a communication service on this server and writes it to a log.
Set Monitoring Profile chooses the protocol, the port, the size of log
entries and files, the display format, the log name and auto-logging; the
other Set commands change parts of it.  Start Logging and Stop Logging
start and stop monitoring.  Two working logs take turns: when one is full
it is written to the local log file in the working directory and, with
auto-logging, copied to a remote directory.  Show Log displays a working
log; Save Log stores one in a remote directory.  All commands but Help
need you to be logged on and enabled.
";

fn help(s: &mut Session) -> Outcome {
    s.term.put(HELP).map_err(Stop::from)
}

/// A numbered menu; RETURN keeps `cur`.
fn menu(s: &mut Session, title: &str, labels: &[&str], cur: usize) -> Result<usize, Stop> {
    s.choose_default(title, labels, Some(cur))
}

/// A number in `lo..=hi`; RETURN keeps `cur`.
fn number(s: &mut Session, prompt: &str, cur: u32, lo: u32, hi: u32) -> Result<u32, Stop> {
    loop {
        let t = s.ask_default(prompt, &cur.to_string())?;
        match t.trim().parse::<u32>() {
            Ok(n) if (lo..=hi).contains(&n) => return Ok(n),
            _ => s.say("Please try again.")?,
        }
    }
}

/// A port that can be monitored: the local port and the External
/// Communication Service's.
pub struct PortChoice {
    pub line: u16,
    pub label: String,
    /// The banner's words: `LocalPort name` or `CIUPort CIU-A1`.
    pub banner: String,
}

/// The ports Set Monitoring Profile offers, the local port first.
pub fn ports(server: &Server) -> Vec<PortChoice> {
    let server_object = Name::parse(&server.name(), &Name::default()).object;
    let mut v = vec![PortChoice { line: LOCAL_LINE, label: format!("LocalPort, Line # {LOCAL_LINE}"), banner: format!("LocalPort {server_object}LocalPort") }];
    for p in server.ecs.ports().unwrap_or_default() {
        let object = Name::parse(&p.name, &Name::default()).object;
        let banner = match (crate::ecs::ciu_slot(p.line), server.ecs.ciu_of(p.line)) {
            (Some((_, slot)), Some(ciu)) => format!("CIUPort {}-{}", Name::parse(&ciu.name, &Name::default()).object, crate::ecs::CIU_PORTS[usize::from(slot)]),
            _ => format!("LocalPort {object}"),
        };
        let label = format!("{object}, Line # {}", p.line);
        if let Some(local) = v.iter_mut().find(|c| c.line == p.line) {
            *local = PortChoice { line: p.line, label, banner };
        } else {
            v.push(PortChoice { line: p.line, label, banner });
        }
    }
    v
}

fn choose_port(s: &mut Session, cur: u16) -> Result<u16, Stop> {
    let v = ports(&s.server);
    let labels: Vec<&str> = v.iter().map(|p| p.label.as_str()).collect();
    let at = v.iter().position(|p| p.line == cur).unwrap_or(0);
    let i = menu(s, "Choose RS232C port to monitor", &labels, at)?;
    Ok(v.get(i).map_or(LOCAL_LINE, |p| p.line))
}

/// The display formats a protocol allows: SNA and X.25 only HEX.
fn choose_format(s: &mut Session, p: Protocol, cur: Format) -> Result<Format, Stop> {
    if p != Protocol::Rs232c {
        menu(s, "Specify display format", &Format::LABELS[..1], 0)?;
        return Ok(Format::Hex);
    }
    Ok(Format::at(menu(s, "Specify display format", Format::LABELS, cur.index())?).unwrap_or_default())
}

/// The protocol questions: the protocol, and for SNA its product option
/// and level.
fn ask_protocol(s: &mut Session, p: &mut Profile) -> Result<(), Stop> {
    let was = p.protocol;
    p.protocol = Protocol::at(menu(s, "Select protocol to be monitored", Protocol::LABELS, p.protocol.index())?).unwrap_or_default();
    if p.protocol == Protocol::Sna {
        menu(s, "Possible product option(s)", &["3270"], 0)?;
        p.level = Level::at(menu(s, "Select protocol level", Level::LABELS, p.level.index())?).unwrap_or_default();
    }
    if p.protocol != Protocol::Rs232c {
        p.format = Format::Hex;
    }
    if p.protocol != was && p.log_name == crate::cms::default_log_name(was, p.line) {
        p.log_name = crate::cms::default_log_name(p.protocol, p.line);
    }
    Ok(())
}

/// Bytes per entry, entries per log and the comment.
fn ask_sizes(s: &mut Session, p: &mut Profile) -> Result<(), Stop> {
    p.bytes = number(s, "Amount of data bytes to record per log entry (40 - 600)", u32::from(p.bytes), u32::from(*BYTES.start()), u32::from(*BYTES.end()))? as u16;
    p.entries = number(s, "Maximum number of entries (100 - 200)", u32::from(p.entries), u32::from(*ENTRIES.start()), u32::from(*ENTRIES.end()))? as u16;
    p.comment = loop {
        let c = s.ask_default("Log file comment", &p.comment)?;
        if c.chars().count() <= MAX_COMMENT {
            break c;
        }
        s.say("A comment is at most 100 characters.")?;
    };
    Ok(())
}

fn ask_remote(s: &mut Session, cur: Option<&Remote>) -> Result<Remote, Stop> {
    let dir = loop {
        let d = s.ask_default("Remote Directory", cur.map_or("", |r| r.dir.as_str()))?.trim().to_string();
        if d.starts_with('(') && d.contains(')') {
            break d;
        }
        s.say("Illegal pathname specified.")?;
    };
    let max_logs = number(s, "Maximum number of logs stored", cur.map_or(10, |r| r.max_logs), 1, 9999)?;
    let every = number(s, "Store every Nth log", cur.map_or(1, |r| r.every), 1, 9999)?;
    Ok(Remote { dir, max_logs, every })
}

/// The logged-on user, who sets the profile.
fn administrator(s: &Session) -> String {
    s.user().map(|u| u.name.clone()).unwrap_or_default()
}

/// Commands that change the profile wait for no filing in progress.
fn filing_busy(s: &mut Session) -> Result<bool, Stop> {
    if s.server.cms.filing_busy() {
        s.say("Monitoring profile information may not be changed at this time until outstanding file operation completes.")?;
        return Ok(true);
    }
    Ok(false)
}

fn save(s: &mut Session, p: &Profile, done: &str) -> Outcome {
    if let Err(e) = s.server.cms.set_profile(p) {
        return say(s, &format!("Failed: {e}"));
    }
    say(s, done)
}

fn set_monitoring_profile(s: &mut Session) -> Outcome {
    if filing_busy(s)? {
        return Ok(());
    }
    let mut p = s.server.cms.profile();
    ask_protocol(s, &mut p)?;
    ask_sizes(s, &mut p)?;
    if p.protocol == Protocol::Sna {
        p.statistics = s.confirm("Include Statistics in log?")?;
    }
    p.format = choose_format(s, p.protocol, p.format)?;
    let was_line = p.line;
    p.line = choose_port(s, p.line)?;
    let default_name = crate::cms::default_log_name(p.protocol, p.line);
    let cur_name = if p.log_name == crate::cms::default_log_name(p.protocol, was_line) { default_name } else { p.log_name.clone() };
    p.log_name = ask_log_name(s, &cur_name)?;
    let auto = s.confirm("Backup log automatically?")?;
    p.remote = if auto { Some(ask_remote(s, p.remote.as_ref())?) } else { None };
    p.filed = 0;
    p.threshold = false;
    p.set_by = administrator(s);
    if !s.confirm("Confirm this monitoring profile?")? {
        return Ok(());
    }
    save(s, &p, "Monitoring Profile Set.")
}

fn ask_log_name(s: &mut Session, cur: &str) -> Result<String, Stop> {
    loop {
        let n = s.ask_default("Log name", cur)?.trim().to_string();
        if !n.is_empty() && n.len() <= 100 && !n.contains(['/', '\\', '!']) && !n.starts_with('.') {
            return Ok(n);
        }
        s.say("Illegal file name specified.")?;
    }
}

fn set_protocol(s: &mut Session) -> Outcome {
    if filing_busy(s)? {
        return Ok(());
    }
    let mut p = s.server.cms.profile();
    ask_protocol(s, &mut p)?;
    if !s.confirm("Confirm this protocol information?")? {
        return Ok(());
    }
    save(s, &p, "Protocol information set.")
}

fn set_log_attributes(s: &mut Session) -> Outcome {
    if filing_busy(s)? {
        return Ok(());
    }
    let mut p = s.server.cms.profile();
    ask_sizes(s, &mut p)?;
    p.format = choose_format(s, p.protocol, p.format)?;
    p.line = choose_port(s, p.line)?;
    if !s.confirm("Confirm these log attributes?")? {
        return Ok(());
    }
    save(s, &p, "Log attributes set.")
}

fn set_log_name(s: &mut Session) -> Outcome {
    if filing_busy(s)? {
        return Ok(());
    }
    let mut p = s.server.cms.profile();
    p.log_name = ask_log_name(s, &p.log_name)?;
    save(s, &p, "Log Name Set.")
}

fn set_remote_log_handling(s: &mut Session) -> Outcome {
    if filing_busy(s)? {
        return Ok(());
    }
    let mut p = s.server.cms.profile();
    p.remote = Some(ask_remote(s, p.remote.as_ref())?);
    p.filed = 0;
    p.threshold = false;
    if !s.confirm("Confirm this log handling information?")? {
        return Ok(());
    }
    save(s, &p, "Remote Log Handling Set.")
}

/// Show Monitoring Profile's screen.
pub fn profile_text(p: &Profile) -> String {
    let yn = |b: bool| if b { "Yes" } else { "No" };
    let mut t = format!("Protocol: {}\n", p.protocol.label());
    if p.protocol == Protocol::Sna {
        t.push_str(&format!("Product option: 3270\nProtocol level: {}\n", p.level.label()));
    }
    t.push_str(&format!("Data bytes per log entry: {}\nMaximum number of entries: {}\nLog file comment: {}\n", p.bytes, p.entries, p.comment));
    if p.protocol == Protocol::Sna {
        t.push_str(&format!("Include statistics: {}\n", yn(p.statistics)));
    }
    t.push_str(&format!("Display format: {}\nLine number: {}\nLog name: {}\nBackup log automatically: {}\n", p.format.label(), p.line, p.log_name, yn(p.remote.is_some())));
    if let Some(r) = &p.remote {
        t.push_str(&format!("Remote Directory: {}\nMaximum number of logs stored: {}\nStore every Nth log: {}\nLogs stored: {}\nFiling Threshold Reached: {}\n", r.dir, r.max_logs, r.every, p.filed, yn(p.threshold)));
    }
    if !p.set_by.is_empty() {
        t.push_str(&format!("Set by: {}\n", p.set_by));
    }
    t
}

fn show_monitoring_profile(s: &mut Session) -> Outcome {
    let t = profile_text(&s.server.cms.profile());
    s.term.put(&t).map_err(Stop::from)
}

fn show_statistics(s: &mut Session) -> Outcome {
    // Drongo has no SNA software to keep statistics.
    say(s, "SNA software not loaded.")
}

fn show_active_log(s: &mut Session) -> Outcome {
    match s.server.cms.active() {
        Some((n, true)) => say(s, &format!("Log # {} is active.", n + 1)),
        Some((n, false)) => say(s, &format!("Log # {} is not active.", n + 1)),
        None => say(s, "No log has been used since the server was started."),
    }
}

/// The banner of logs made now.
fn banner(server: &Server, line: u16) -> Banner {
    let here = server.here();
    let service = cms_name(server);
    let port = ports(server).into_iter().find(|p| p.line == line).map_or_else(|| format!("Port {line}"), |p| p.banner);
    Banner {
        version: crate::server::version(),
        service,
        server: server.name(),
        network: super::format::number(u64::from(u32::from_be_bytes(here.net))),
        processor: super::format::processor(here.host),
        port,
    }
}

/// What Start Logging did: whether the profile's port had gone (the
/// local port was used instead), and the working log started, with when,
/// or why logging did not start.
pub struct Began {
    pub line_reset: bool,
    pub log: Result<(usize, String), crate::cms::NotStarted>,
}

/// Start Logging: the profile's port checked, then logging started into
/// the next working log.
pub fn begin_logging(server: &Server) -> Result<Began, crate::prefix::Error> {
    let mut p = server.cms.profile();
    let line_reset = p.protocol == Protocol::Rs232c && !ports(server).iter().any(|c| c.line == p.line);
    if line_reset {
        // The port named in the profile has gone: the local port is used.
        if p.log_name == crate::cms::default_log_name(p.protocol, p.line) {
            p.log_name = crate::cms::default_log_name(p.protocol, LOCAL_LINE);
        }
        p.line = LOCAL_LINE;
        server.cms.set_profile(&p)?;
    }
    let log = server.cms.start_logging(banner(server, p.line)).map(|n| {
        let when = super::format::local_date(crate::store::now_unix());
        server.log(crate::cms::SOURCE, &format!("Log # {} started at {when}.", n + 1));
        (n, when)
    });
    Ok(Began { line_reset, log })
}

fn start_logging(s: &mut Session) -> Outcome {
    let began = match begin_logging(&s.server) {
        Ok(b) => b,
        Err(e) => {
            say(s, "Profile ERROR found in <Line Number> entry.")?;
            say(s, "Illegal line number specified.")?;
            say(s, "Default line number being used.")?;
            return say(s, &format!("Failed: {e}"));
        }
    };
    if began.line_reset {
        say(s, "Profile ERROR found in <Line Number> entry.")?;
        say(s, "Illegal line number specified.")?;
        say(s, "Default line number being used.")?;
    }
    match began.log {
        Ok((n, when)) => say(s, &format!("Log # {} started at {when}.", n + 1)),
        Err(why) => {
            say(s, why.text())?;
            say(s, "Logging NOT started.")
        }
    }
}

fn stop_logging(s: &mut Session) -> Outcome {
    s.server.cms.stop_logging();
    say(s, "Logging Stopped.")
}

fn choose_log(s: &mut Session) -> Result<Option<usize>, Stop> {
    let items = vec!["Log # 1".to_string(), "Log # 2".to_string()];
    s.choose("", &items)
}

fn show_log(s: &mut Session) -> Outcome {
    s.server.cms.stop_logging();
    let Some(i) = choose_log(s)? else { return Ok(()) };
    let p = s.server.cms.profile();
    let f = if p.protocol == Protocol::Rs232c { Format::at(menu(s, "Specify display format", Format::LABELS, p.format.index())?).unwrap_or_default() } else { Format::Hex };
    let entries = s.server.cms.log(i);
    let text = crate::cms::render(&s.server.cms.banner(), &p, &entries, f, "(not filed)");
    s.term.put(&text).map_err(Stop::from)
}

fn save_log(s: &mut Session) -> Outcome {
    let p = s.server.cms.profile();
    let remote = ask_remote_dir(s, p.remote.as_ref().map(|r| r.dir.as_str()))?;
    let comment = s.ask_default("Log file comment", &p.comment)?;
    let Some(i) = choose_log(s)? else { return Ok(()) };
    if s.server.cms.filing_busy() {
        s.term.put("Completing outstanding file operation ...")?;
        s.server.cms.complete_filing();
        say(s, "Done.")?;
    }
    s.server.cms.stop_logging();
    let entries = s.server.cms.log(i);
    let r = Remote { dir: remote, max_logs: u32::MAX, every: 1 };
    match crate::cms::file_remote(&s.server, &p, &r, &s.server.cms.banner(), &entries, Some(&comment)) {
        Ok(file) => say(s, &format!("{file}... stored.")),
        Err(why) => say(s, &why),
    }
}

fn ask_remote_dir(s: &mut Session, cur: Option<&str>) -> Result<String, Stop> {
    loop {
        let d = s.ask_default("Remote Directory", cur.unwrap_or(""))?.trim().to_string();
        if d.starts_with('(') && d.contains(')') {
            return Ok(d);
        }
        s.say("Illegal pathname specified.")?;
    }
}

/// The name the CMS goes by: its own, else the server's.
pub fn cms_name(server: &crate::server::Server) -> String {
    server.cms.name().map_or_else(|| server.name(), |(n, _)| n)
}

/// Register the CMS in the Clearinghouse: its description and the
/// server's address, and a password of its own for filing remote logs as
/// itself.  True if the entry was created.
pub fn register(server: &crate::server::Server, name: &Name, description: &str) -> crate::chs::Result<bool> {
    let db = &server.chs;
    let created = db.distinguished(name).is_none();
    if created {
        db.create_object(name)?;
    }
    db.set_item(name, property::ADDRESS_LIST, &crate::xns::address_item(server.courier_address()))?;
    db.set_item(name, property::COMMUNICATIONS_MONITORING_SERVICE, &crate::chs::string_item(description))?;
    if db.simple_key(name).is_none() {
        let secret = crate::prefix::secret::random::<12>().map_err(|e| crate::chs::Error::Other(e.to_string()))?;
        let password: String = secret.iter().map(|b| format!("{b:02x}")).collect();
        db.set_password(name, &password)?;
    }
    Ok(created)
}

/// Name and description, asked until confirmed.
fn ask_name(s: &mut Session) -> Result<Option<(Name, String)>, Stop> {
    let (d, o) = s.server.domain();
    loop {
        let typed = s.ask("Enter service name")?;
        let n = Name::parse(typed.trim(), &Name::new("", &d, &o));
        if n.object.is_empty() {
            continue;
        }
        let description = s.ask("Enter service description")?.trim().to_string();
        if s.confirm("Confirm")? {
            return Ok(Some((n, description)));
        }
        return Ok(None);
    }
}

fn register_and_say(s: &mut Session, n: &Name, description: &str) -> Outcome {
    match register(&s.server, n, description) {
        Ok(_) => say(s, "A new Clearinghouse entry was created."),
        Err(e) => {
            say(s, &super::chs::problem(&e))?;
            say(s, "A new Clearinghouse entry was not created.")
        }
    }
}

/// The start screens: the first time, the service's name and description
/// and its registration.
pub fn on_start(s: &mut Session) -> Outcome {
    if s.server.cms.name().is_none() {
        let Some((n, description)) = ask_name(s)? else {
            // Without a name the service cannot register; it stays
            // unnamed until it is started again.
            return say(s, "CMS: Communications Monitoring Service is started.");
        };
        if let Err(e) = s.server.cms.set_name(&n.to_string(), &description) {
            return say(s, &format!("Failed: {e}"));
        }
        register_and_say(s, &n, &description)?;
    }
    say(s, "CMS: Communications Monitoring Service is started.")
}

fn register_service(s: &mut Session) -> Outcome {
    let Some((name, description)) = s.server.cms.name() else { return say(s, "That service is not registered correctly.") };
    let n = Name::parse(&name, &Name::default());
    register_and_say(s, &n, &description)
}

fn rename_service(s: &mut Session) -> Outcome {
    let Some((n, description)) = ask_name(s)? else { return Ok(()) };
    if let Some((old, _)) = s.server.cms.name() {
        let old = Name::parse(&old, &Name::default());
        let me = Name::parse(&s.server.name(), &Name::default());
        if old.same(&me) {
            let _ = s.server.chs.delete_property(&me, property::COMMUNICATIONS_MONITORING_SERVICE);
        } else if !old.same(&n) {
            let _ = s.server.chs.delete_object(&old);
        }
    }
    if let Err(e) = s.server.cms.set_name(&n.to_string(), &description) {
        return say(s, &format!("Failed: {e}"));
    }
    register_and_say(s, &n, &description)
}

fn start(s: &mut Session) -> Outcome {
    if let Err(e) = s.server.start_service(Service::CommunicationsMonitoring) {
        return say(s, super::commands::refusal(e));
    }
    on_start(s)
}

fn stop(s: &mut Session) -> Outcome {
    say(s, "Communications Monitoring Service is stopping.")?;
    if s.server.cms.filing_busy() {
        s.term.put("Completing outstanding file operation ...")?;
        s.server.cms.complete_filing();
        say(s, "Done.")?;
    }
    if let Err(e) = s.server.stop_service(Service::CommunicationsMonitoring) {
        return say(s, super::commands::refusal(e));
    }
    say(s, "Communications Monitoring Service is stopped.")
}

#[cfg(test)]
mod tests;
