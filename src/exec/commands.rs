//! The server commands, available in every context, and each service's
//! context commands.

use super::{always, format, INDENT, Access, Command, Echo, Logon, Naming, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::Name;
use crate::prefix::profile::{self, Kind};
use crate::server::{self, Refused, Registration, Run, Server, ServiceStartup};
use crate::time::{ClockOffset, DateTime, HostZone};

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: None, access, when, run }
}

/// Every command, server commands first.
pub static ALL: &[Command] = &[
    cmd("Activate Service", Access::Enabled, always, activate),
    cmd("Change Profile", Access::Enabled, always, change_profile),
    cmd("Deactivate Service", Access::Enabled, always, deactivate),
    cmd("Copy Volume", Access::Enabled, always, copy_volume),
    cmd("Delete Scavenger Log", Access::Enabled, always, delete_scavenger_log),
    cmd("Disable", Access::LoggedOn, is_enabled, disable),
    cmd("Enable", Access::LoggedOn, is_not_enabled, enable),
    cmd("Expunge Service", Access::Enabled, is_held, expunge_service),
    cmd("Install Service", Access::Enabled, always, install_service),
    cmd("List Executives", Access::Anyone, always, list_executives),
    cmd("List Scavenger Logs", Access::Enabled, always, list_scavenger_logs),
    cmd("List Services", Access::Anyone, always, list_services),
    cmd("List Stations", Access::Anyone, always, list_stations),
    cmd("Logoff", Access::LoggedOn, is_logged_on, logoff),
    cmd("Logon", Access::LoggedOff, always, logon),
    cmd("Proceed", Access::Anyone, is_held, proceed),
    cmd("Quit Connection", Access::Anyone, is_remote, quit),
    cmd("Register Server", Access::Enabled, always, register_server),
    cmd("Reset Context", Access::Anyone, in_context, reset_context),
    cmd("Run Scavenger", Access::Enabled, is_held, scavenge),
    cmd("Run Service", Access::Enabled, always, run_service),
    cmd("Scavenge", Access::Enabled, always, scavenge),
    cmd("Show Backstop Log", Access::Enabled, always, show_backstop_log),
    cmd("Show Connection Statistics", Access::Anyone, always, show_connection_statistics),
    cmd("Show Logged On User", Access::Anyone, always, show_logged_on_user),
    cmd("Show Network", Access::Anyone, always, show_network),
    cmd("Show Profile", Access::Enabled, always, show_profile),
    cmd("Stop Server", Access::Enabled, always, stop_server),
    cmd("Show Scavenger Log", Access::Enabled, always, show_scavenger_log),
    cmd("Show Server Log", Access::Enabled, always, show_server_log),
    cmd("Show Time", Access::Anyone, always, show_time),
    cmd("Start Service", Access::Enabled, always, start_service),
    cmd("Stop Service", Access::Enabled, always, stop_service),
    cmd("Unload Service", Access::Enabled, always, unload_service),
];

fn is_enabled(s: &Session) -> bool {
    matches!(s.logon, Logon::Enabled(_))
}

fn is_not_enabled(s: &Session) -> bool {
    !is_enabled(s)
}

fn is_logged_on(s: &Session) -> bool {
    s.logon != Logon::Off
}

/// At the interrupt before running services, until Proceed.
fn is_held(s: &Session) -> bool {
    s.server.held()
}

fn is_remote(s: &Session) -> bool {
    s.remote
}

fn in_context(s: &Session) -> bool {
    s.context.is_some()
}

// --- Logon status ---

fn logon(s: &mut Session) -> Outcome {
    let name = s.ask_name("User name", Naming::Known)?.to_string();
    let password = s.ask_with("Password", Echo::Hidden)?;
    match s.server.logon(&name, &password) {
        Ok(u) => {
            s.info.set_user(Some(u.clone()), false);
            s.logon = Logon::On(u);
            s.did("logged on");
            Ok(())
        }
        Err(why) => s.indented(why).map_err(Stop::from),
    }
}

fn logoff(s: &mut Session) -> Outcome {
    if let Some(u) = s.user().cloned() {
        s.indented(&format!("{} logged off", u.name)).map_err(Stop::from)?;
        s.did("logged off");
    }
    s.logon = Logon::Off;
    s.info.set_user(None, false);
    Ok(())
}

/// Enable asks the Clearinghouse again (SDS 14 `SCImpl` EnableUser): the
/// list may have changed since the logon.  Who came by the
/// management API has no key and keeps what they were given.
fn enable(s: &mut Session) -> Outcome {
    if let Logon::On(u) = &mut s.logon {
        if u.key.is_some() {
            u.admin = s.server.administered_by(&crate::chs::Name::parse(&u.name, &crate::chs::Name::default()));
        }
    }
    match s.logon.clone() {
        Logon::On(u) if u.admin => {
            s.info.set_user(Some(u.clone()), true);
            s.logon = Logon::Enabled(u);
            Ok(())
        }
        _ => {
            let (d, o) = s.server.domain();
            s.indented(&format!("You are not a domain administrator for {d}:{o}")).map_err(Stop::from)
        }
    }
}

fn disable(s: &mut Session) -> Outcome {
    if let Logon::Enabled(u) = s.logon.clone() {
        s.info.set_user(Some(u.clone()), false);
        s.logon = Logon::On(u);
    }
    Ok(())
}

/// Show Logged On User (Services 11.2 ServerCmdsImpl entry 19): eight
/// blanks, "User:  " and the name or "None".  A status line follows only
/// once enabled: Services gives a user the System Administrator's
/// privileges at Enable, not at Logon (NSExecCImpl entry 17).
fn show_logged_on_user(s: &mut Session) -> Outcome {
    let mut text = format!("{INDENT}User:  {}", s.user().map_or("None", |u| u.name.as_str()));
    if is_enabled(s) {
        text.push_str(&format!("\n{INDENT}Status: System Administrator, Enabled"));
    }
    s.say(&text).map_err(Stop::from)
}

/// Quit Connection (ServerCmdsImpl entry 17): "Executive disconnected.",
/// then the connection ends.
fn quit(s: &mut Session) -> Outcome {
    s.say("Executive disconnected.")?;
    Err(Stop::Hangup)
}

fn reset_context(s: &mut Session) -> Outcome {
    s.context = None;
    Ok(())
}

// --- Server information ---

/// The server's clock as people read it: the host's local time moved by the
/// Time Service's offset.
fn server_now(s: &Session) -> DateTime {
    let offset = ClockOffset::parse(&s.server.profile(profile::TIME, "Clock Offset")).unwrap_or_default();
    DateTime::from_unix(format::clock().unix_out(offset.apply(DateTime::now().unix_seconds())))
}

pub(super) fn local_date(unix: i64) -> String {
    format::local_date(unix)
}

fn show_time(s: &mut Session) -> Outcome {
    let line = format::show_time(server_now(s), HostZone::at(crate::store::now_unix()));
    s.indented(&line).map_err(Stop::from)
}

/// The names List Services shows a service by.  Each service gives its
/// own: the Clearinghouse (ChSvcTop entry 92), External Communication
/// (ECSOperator entry 29), Print (Services 11.0 PSExecInitBImpl entry 4)
/// and Internetwork Routing (a Services 10.0 screen) the local name
/// alone; Mail (MSExtInterfaceImpl entry 43) and the rest the full one.
fn names_listed(srv: &Server, svc: Service) -> Vec<String> {
    let local = |n: &str| Name::parse(n, &Name::default()).object;
    let own = |n: Option<(String, String)>| vec![n.map_or_else(|| srv.name(), |(n, _)| n)];
    match svc {
        Service::Clearinghouse | Service::ExternalCommunication | Service::InternetworkRouting => vec![local(&srv.name())],
        Service::Print => srv.spool.printers().unwrap_or_default().iter().map(|p| local(&p.name)).collect(),
        // Every volume is a file service (Services 11.0 FSCommandImpl entry 13).
        Service::File => srv.fs.online(),
        // SMOperatorImpl entry 51 gives message 1.
        Service::ServerMonitor => vec![svc.name().into()],
        Service::InteractiveTerminal => own(srv.its.name()),
        Service::RemoteBatch => own(srv.rbs.name()),
        Service::Gateway => own(srv.gws.name()),
        Service::PcFile => vec![srv.pcfs.name().unwrap_or_else(|| srv.name())],
        Service::CommunicationsMonitoring => own(srv.cms.name()),
        Service::Librarian => own(srv.librarian.name()),
        Service::Adobe => own(srv.adobe.name()),
        Service::Mail | Service::Boot | Service::Time | Service::Pup | Service::Web | Service::Manager => vec![srv.name()],
    }
}

fn list_services(s: &mut Session) -> Outcome {
    let srv = s.server.clone();
    let mut out = format!(
        "{}\nNetwork: {}, Processor: {}\nServer Name: {}\n",
        server::version(),
        format::number(u64::from(srv.network_number())),
        format::processor(srv.processor()),
        srv.name()
    );
    let names = |v: &[Service]| v.iter().map(|s| s.name()).collect::<Vec<_>>().join(", ");
    out.push_str(&format!("Installed services: {}\n", names(&Service::ALL)));
    let active = srv.prefix.active();
    out.push_str(&format!("Activated services: {}\n", if active.is_empty() { "None".into() } else { names(&active) }));
    out.push('\n');
    let running = srv.contexts();
    if running.is_empty() {
        out.push_str("No services running\n");
    }
    for svc in running {
        let status = match srv.state(svc) {
            Some(Run::Started) => "Started",
            Some(Run::Stopped) | None => "Stopped",
        };
        out.push_str(&format!("{}: {} Status: {status}\n", svc.name(), names_listed(&srv, svc).join(" ")));
    }
    s.term.put(&out).map_err(Stop::from)
}

/// List Executives (ServerCmdsImpl entries 32 and 48): a blank line,
/// then each open Executive: "User:  " and the status (System
/// Administrator once enabled, Non System Administrator before) only when
/// someone is logged on, "Host address: "
/// except for the server's own terminal, when it was created and its last
/// activity, and a blank line.
fn list_executives(s: &mut Session) -> Outcome {
    let mut out = String::from("\n");
    for e in s.server.executives() {
        if let Some((u, enabled)) = e.user() {
            let st = if enabled { "System Administrator" } else { "Non System Administrator" };
            out.push_str(&format!("User:  {}\nStatus: {st}\n", u.name));
        }
        if e.host != server::LOCAL {
            out.push_str(&format!("Host address: {}\n", e.host));
        }
        out.push_str(&format!("Executive created: {}\nLast activity: {}\n\n", local_date(e.created), local_date(e.last_activity())));
    }
    s.term.put(&out).map_err(Stop::from)
}

/// Show Connection Statistics (Services 10): every Executive session
/// since the server started, with who logged on to it.
fn show_connection_statistics(s: &mut Session) -> Outcome {
    let mut out = String::new();
    for e in s.server.executive_sessions() {
        let users = e.users();
        out.push_str(&format!("\nHost address: {}\nExecutive created: {}\n", e.host, local_date(e.created)));
        match e.ended() {
            Some(t) => out.push_str(&format!("Executive disconnected: {}\n", local_date(t))),
            None => out.push_str(&format!("Last activity: {}\n", local_date(e.last_activity()))),
        }
        out.push_str(&format!("Users: {}\n", if users.is_empty() { "None".to_string() } else { users.join(", ") }));
    }
    s.term.put(&out).map_err(Stop::from)
}

/// Copy Volume: copy one volume onto another; neither may be online.
/// ServerCmdsImpl entry 28: the source, then the destination, asked
/// again after "Destination must differ from source."; the warning;
/// "Confirm" (Y offered) and "Are you sure?", either answered N being
/// "Command Cancelled"; "Copying..." and "done"; then the counts.
/// Services asks for drives; Drongo's volumes are folders, so it asks
/// for volumes.
fn copy_volume(s: &mut Session) -> Outcome {
    let vols: Vec<String> = s.server.fs.volumes().unwrap_or_default().into_iter().filter(|v| v.state != crate::volumes::State::Online).map(|v| v.name).collect();
    if vols.len() < 2 {
        return s.say(if vols.is_empty() { "No open volumes." } else { "Destination must differ from source." }).map_err(Stop::from);
    }
    let Some(from) = s.choose("Enter source volume", &vols)? else { return Ok(()) };
    let to = loop {
        let Some(to) = s.choose("Enter destination volume", &vols)? else { return Ok(()) };
        if to != from {
            break to;
        }
        s.indented("Destination must differ from source.")?;
    };
    s.say("WARNING: This operation will destroy all previous contents of the destination volume.")?;
    if !s.confirm_default("Confirm", true)? || !s.confirm("Are you sure?")? {
        return s.say("Command Cancelled").map_err(Stop::from);
    }
    let start = crate::store::now_unix();
    s.say(&format!("Copy Volume started at {}", local_date(start)))?;
    s.term.put("Copying...")?;
    match s.server.fs.copy_volume(&vols[from], &vols[to]) {
        Ok(c) => {
            let end = crate::store::now_unix();
            s.say("done")?;
            s.say(&format!("{} files copied.   {} total pages.   Elapsed time to complete copy: {}", c.files, c.bytes.div_ceil(512), format::elapsed(end - start, format::Finest::Seconds)))?;
            s.say(&format!("Copy volume finished at {}", local_date(end)))?;
            s.server.log("Server", &format!("{} copied to {}.", vols[from], vols[to]));
        }
        Err(e) => {
            s.say("")?;
            s.say("Unexpected Error.  Command aborted.")?;
            s.server.log_failure("Server", &format!("Copy Volume failed: {e}"));
        }
    }
    Ok(())
}

// --- The scavenger ---

/// A date as scavenger logs give it.
fn log_date(unix: i64) -> String {
    format::local_date(unix)
}

/// Scavenge (and Run Scavenger at the interrupt): check a volume that is
/// not online and put right what is wrong, keeping a scavenger log.
fn scavenge(s: &mut Session) -> Outcome {
    let vols: Vec<String> = s.server.fs.volumes().unwrap_or_default().into_iter().filter(|v| v.state != crate::volumes::State::Online).map(|v| v.name).collect();
    if vols.is_empty() {
        return s.indented("No open volumes.").map_err(Stop::from);
    }
    // Entry 24: the one volume there is needs no question; of several the
    // first is offered.
    let volume = match vols.as_slice() {
        [one] => one.clone(),
        several => several[s.choose_default("Select Volume", &several.iter().map(String::as_str).collect::<Vec<_>>(), Some(0))?].clone(),
    };
    let (mut page_level, mut extended) = (false, false);
    // NSFileSupportAImpl entry 9: "Normal scavenge?" with Y offered; the
    // options; what will be done; "Confirm" with Y offered, a no ending
    // the command without a word.
    if !s.confirm_default("Normal scavenge?", true)? {
        let opts = ["Extended scavenge".to_string(), "Page-level scavenge".to_string()];
        for o in s.choose_many_as("Additional scavenge option(s) to be applied:", &opts)? {
            match o {
                0 => extended = true,
                _ => page_level = true,
            }
        }
    }
    s.say("The File System will be scavenged.")?;
    match (page_level, extended) {
        (true, true) => s.say("The page-level and extended scavenge options will be applied during this scavenge.")?,
        (false, true) => s.say("The extended scavenge option will be applied during this scavenge.")?,
        (true, false) => s.say("The page-level scavenge option will be applied during this scavenge.")?,
        (false, false) => {}
    }
    if !s.confirm_default("Confirm", true)? {
        return Ok(());
    }
    s.say(&format!("Scavenge started {}", log_date(crate::store::now_unix())))?;
    // Entry 25: a stage ends with "done".
    let stages = ["Scavenging directories...", "Building data structures...", "Rebuilding directories...", "Writing log..."];
    for stage in page_level.then_some("Scavenging each page...").into_iter().chain(stages) {
        s.say(&format!("{stage}done"))?;
    }
    match s.server.fs.scavenge(&volume, page_level, extended, &log_date) {
        Ok(r) => {
            s.say(&format!("{} files found.  ", r.files))?;
            s.say(&format!("Total elapsed time for scavenge: {}", format::elapsed(r.elapsed, format::Finest::Seconds)))?;
            if r.problem_count() > 0 {
                s.say("See scavenger log for problems found.")?;
            }
            s.server.log("Scavenger", &format!("{volume} scavenged: {} problems.", r.problem_count()));
        }
        Err(e) => {
            s.say("The scavenge was incomplete.")?;
            s.server.log_failure("Scavenger", &format!("{volume} not scavenged: {e}"));
        }
    }
    Ok(())
}

fn scavenger_logs(s: &mut Session) -> Result<Option<Vec<crate::volumes::Log>>, Stop> {
    let logs = s.server.fs.scavenger_logs();
    if logs.is_empty() {
        s.say("No scavenger logs exist.")?;
        return Ok(None);
    }
    Ok(Some(logs))
}

fn list_scavenger_logs(s: &mut Session) -> Outcome {
    let Some(logs) = scavenger_logs(s)? else { return Ok(()) };
    for l in logs {
        s.say(&l.title)?;
    }
    Ok(())
}

/// Choose one of the logs, the latest offered (NSFileSupportBImpl entry 6).
fn choose_log(s: &mut Session) -> Result<Option<crate::volumes::Log>, Stop> {
    let Some(mut logs) = scavenger_logs(s)? else { return Ok(None) };
    let titles: Vec<&str> = logs.iter().map(|l| l.title.as_str()).collect();
    let i = s.choose_default("Select Scavenger Log", &titles, Some(titles.len() - 1))?;
    Ok(Some(logs.swap_remove(i)))
}

fn show_scavenger_log(s: &mut Session) -> Outcome {
    let Some(log) = choose_log(s)? else { return Ok(()) };
    match crate::volumes::read_log(&log.path) {
        Ok(text) => s.term.put(&text).map_err(Stop::from),
        Err(_) => s.say("Show Scavenger Log aborted").map_err(Stop::from),
    }
}

/// Delete Scavenger Log (entry 16): the log chosen goes, without a word.
fn delete_scavenger_log(s: &mut Session) -> Outcome {
    let Some(log) = choose_log(s)? else { return Ok(()) };
    match std::fs::remove_file(&log.path) {
        Ok(()) => Ok(()),
        Err(_) => s.say("Command aborted.").map_err(Stop::from),
    }
}

fn show_backstop_log(s: &mut Session) -> Outcome {
    s.say("No Backstop log exists.\ndone").map_err(Stop::from)
}

// --- Drongo's network ---

/// Stop Server (Drongo's): end the server and every session on it, as
/// switching a Services server off did.
fn stop_server(s: &mut Session) -> Outcome {
    if !s.server.request_stop_allowed() {
        return s.say("This server is stopped from the program that runs it.").map_err(Stop::from);
    }
    if !s.confirm("Stop the server and end every session on it?")? {
        return Ok(());
    }
    s.say("Stopping server.")?;
    s.did("stopped the server");
    s.server.request_stop();
    Ok(())
}

fn show_network(s: &mut Session) -> Outcome {
    let text = format!(
        "Attachment: {}\nNetwork: {}, Processor: {}\nExecutive Address: {}",
        s.server.attachment(),
        format::number(u64::from(s.server.network_number())),
        format::processor(s.server.processor()),
        s.server.profile(profile::SERVER, "Executive Address"),
    );
    s.say(&text).map_err(Stop::from)
}

fn list_stations(s: &mut Session) -> Outcome {
    let text = match s.server.stations() {
        None => "This server does not host a NetHub.".to_string(),
        Some(v) => v.iter().map(|st| format!("Station {}: {}", st.id, st.peer)).collect::<Vec<_>>().join("\n"),
    };
    s.say(&text).map_err(Stop::from)
}

fn show_server_log(s: &mut Session) -> Outcome {
    let rows: Vec<(i64, String, String)> = {
        let c = s.server.prefix.config.lock();
        let q = c.prepare("SELECT time, source, message FROM (SELECT * FROM log ORDER BY id DESC LIMIT 50) ORDER BY id");
        match q {
            Ok(mut q) => q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map(|it| it.flatten().collect()).unwrap_or_default(),
            Err(_) => Vec::new(),
        }
    };
    let mut out = String::new();
    for (t, src, msg) in rows {
        out.push_str(&format::log_line(t, &src, &msg));
        out.push('\n');
    }
    out.push_str("End of log.\n");
    s.term.put(&out).map_err(Stop::from)
}

// --- Services ---

fn names(v: &[Service]) -> Vec<String> {
    v.iter().map(|s| s.name().to_string()).collect()
}

/// Choose services from `v`, or say `none` if there are none.
fn pick(s: &mut Session, v: Vec<Service>, none: &str) -> Result<Vec<Service>, Stop> {
    if v.is_empty() {
        s.say(none)?;
        return Ok(Vec::new());
    }
    let chosen = s.choose_many(&names(&v))?;
    Ok(chosen.into_iter().map(|i| v[i]).collect())
}

fn activate(s: &mut Session) -> Outcome {
    let active = s.server.prefix.active();
    let v: Vec<Service> = Service::ALL.into_iter().filter(|x| !active.contains(x) && s.server.prefix.installed(*x)).collect();
    for svc in pick(s, v, "No services are available for activation.")? {
        if s.server.prefix.set_active(svc, true).is_ok() {
            s.did(&format!("added {} to the active list", svc.name()));
            s.say(&format!("{} activated.", svc.name()))?;
        }
    }
    Ok(())
}

fn deactivate(s: &mut Session) -> Outcome {
    let v = s.server.prefix.active();
    for svc in pick(s, v, "No services are available for deactivation.")? {
        if s.server.prefix.set_active(svc, false).is_ok() {
            s.did(&format!("removed {} from the active list", svc.name()));
            s.say(&format!("{} deactivated.", svc.name()))?;
        }
    }
    Ok(())
}

/// Run Service (NSExecDImpl entry 8): `<acronym>: Normal startup?` with Y
/// offered, "Running <1>.", what the service says and asks, "<1> run." and
/// a blank line.
fn run_service(s: &mut Session) -> Outcome {
    let running = s.server.contexts();
    let v: Vec<Service> = Service::ALL.into_iter().filter(|x| !running.contains(x) && s.server.prefix.installed(*x)).collect();
    for svc in pick(s, v, "No services are available to run.")? {
        let startup = if s.confirm_default(&format!("{}: Normal startup?", svc.acronym()), true)? { ServiceStartup::Normal } else { ServiceStartup::NonNormal };
        s.say(&format!("Running {}.", svc.name()))?;
        match s.server.run_service_as(svc, startup) {
            Ok(()) => {
                s.did(&format!("ran {}", svc.name()));
                was_run(s, svc, startup)?;
            }
            Err(_) => s.say(&format!("{} not run.\n", svc.name()))?,
        }
    }
    Ok(())
}

/// What a service says and asks as it is run, then "<1> run." and a blank
/// line.  At a non-normal startup the Interactive Terminal Service asks for
/// its resources and the Print Service for its startup options, and the Clearinghouse
/// Service ("Run, but don't start"), the PC File Service and the circuits of the Internetwork
/// Routing Service wait to be started.
fn was_run(s: &mut Session, svc: Service, startup: ServiceStartup) -> Outcome {
    match (svc, startup) {
        (Service::Mail, _) => s.say("Opening Mail Service database.")?,
        (Service::Clearinghouse, _) => s.say("Done.  Clearinghouse database open.")?,
        (Service::File, _) => s.say("Initializing File Service...")?,
        (Service::PcFile, _) => s.say("Initializing PC File Service...")?,
        _ => {}
    }
    match (svc, startup) {
        (Service::Clearinghouse, ServiceStartup::Normal) => s.say(super::chs::AVAILABLE)?,
        (Service::Clearinghouse, ServiceStartup::NonNormal) => {}
        (Service::PcFile, ServiceStartup::NonNormal) => s.indented(super::pcfs::NOT_STARTED)?,
        (Service::InteractiveTerminal, ServiceStartup::NonNormal) => super::its::ask_resources(s)?,
        _ => begin(s, svc)?,
    }
    if (svc, startup) == (Service::Print, ServiceStartup::NonNormal) {
        super::ps::ask_startup_options(s)?;
    }
    s.say(&format!("{} run.\n", svc.name())).map_err(Stop::from)
}

/// What a service asks or says once it is started, by Run Service as by
/// Start Service.
fn begin(s: &mut Session, svc: Service) -> Outcome {
    match svc {
        Service::File => super::fs::on_start(s),
        Service::RemoteBatch => super::rbs::on_start(s),
        Service::Gateway => super::gws::on_start(s),
        Service::PcFile => super::pcfs::on_start(s),
        Service::CommunicationsMonitoring => super::cms::on_start(s),
        Service::Print => super::ps::on_start(s),
        Service::Librarian => super::databases::Keeper::Librarian.on_start(s),
        Service::Adobe => super::databases::Keeper::Adobe.on_start(s),
        Service::Mail => {
            s.say(&format!("Mail Service name is {}.", s.server.name()))?;
            s.say("Mail Service started.").map_err(Stop::from)
        }
        Service::Web | Service::Manager => super::addresses::show(s, svc),
        _ => Ok(()),
    }
}

/// Start Service (NSExecDImpl entry 31): "Starting <1>.", what the service
/// says and asks, and a blank line.
fn start_service(s: &mut Session) -> Outcome {
    let v: Vec<Service> = s.server.contexts().into_iter().filter(|x| s.server.state(*x) == Some(Run::Stopped)).collect();
    for svc in pick(s, v, "No services are available to start.")? {
        s.say(&format!("Starting {}.", svc.name()))?;
        match s.start_service(svc) {
            Ok(()) if svc == Service::Clearinghouse => s.say(super::chs::AVAILABLE)?,
            Ok(()) => begin(s, svc)?,
            Err(e) => s.say(refusal(e))?,
        }
        s.say("")?;
    }
    Ok(())
}

fn stop_service(s: &mut Session) -> Outcome {
    let v: Vec<Service> = s.server.contexts().into_iter().filter(|x| s.server.state(*x) == Some(Run::Started)).collect();
    for svc in pick(s, v, "No services are available to stop.")? {
        // NSExecDImpl entry 31: Y is offered, and the answer only says
        // whether to stop at once or once current work is done; the
        // service stops either way.  Drongo's other services stop at once.
        let immediately = s.confirm_default(&format!("{}: Stop immediately?", svc.acronym()), true)?;
        s.say(&format!("Stopping {}.", svc.name()))?;
        if svc == Service::Mail {
            let stopped = super::ms::close_down(s, immediately)?;
            s.say(if stopped { "Mail Service has stopped." } else { "Command Cancelled" })?;
            s.say("")?;
            continue;
        }
        if svc == Service::File {
            super::fs::before_stop(s)?;
        }
        match s.stop_service(svc) {
            Ok(()) if svc == Service::Clearinghouse => s.say(super::chs::UNAVAILABLE)?,
            Ok(()) if svc == Service::File => s.say("File Service is stopped.")?,
            Ok(()) => {}
            Err(e) => s.say(refusal(e))?,
        }
        s.say("")?;
    }
    Ok(())
}

/// Unload Service (Drongo's): turn a service off for good, as if it
/// were not installed: it is stopped, no longer run and taken off the
/// active list. Activate Service and Run Service bring it back.
fn unload_service(s: &mut Session) -> Outcome {
    let active = s.server.prefix.active();
    let running = s.server.contexts();
    let v: Vec<Service> = Service::ALL.into_iter().filter(|x| active.contains(x) || running.contains(x)).collect();
    for svc in pick(s, v, "No services are available to unload.")? {
        if !s.confirm(&format!("{}: Unload? It will not run until activated and run again.", svc.acronym()))? {
            continue;
        }
        match s.server.disable_service(svc) {
            Ok(()) => {
                s.did(&format!("unloaded {}", svc.name()));
                s.say(&format!("{} unloaded.", svc.name()))?;
            }
            Err(_) => s.say(&format!("{} not unloaded.", svc.name()))?,
        }
    }
    Ok(())
}

/// Install Service: put back a service Expunge Service removed.  A
/// Services server copied its files from the installation floppies;
/// Drongo carries every service, so the choices are those not installed.
/// NSExecEImpl entries 15 and 19: refused, in four lines, once any
/// service has been run; "Installing <1>..." and "done"; then
/// "<1>: Activate?" with Y offered, or "<1>: Already activated.".
fn install_service(s: &mut Session) -> Outcome {
    // The Manager Service, which answers at the interrupt too, is no part
    // of Services.
    if s.server.contexts().iter().any(|x| *x != Service::Manager) {
        for line in ["Cannot install any services.", "One or more services have already been run or loaded.", "Please re-boot the server and attempt installation", "before running any services."] {
            s.indented(line)?;
        }
        return Ok(());
    }
    let v: Vec<Service> = Service::ALL.into_iter().filter(|x| !s.server.prefix.installed(*x)).collect();
    if v.is_empty() {
        s.say("Every service is installed.")?;
        return Ok(());
    }
    for i in s.choose_many_as("Installation choices:", &names(&v))? {
        let svc = v[i];
        s.term.put(&format!("Installing {}...", svc.name()))?;
        match s.server.prefix.set_installed(svc, true) {
            Ok(()) => s.say("done")?,
            Err(_) => {
                s.say("")?;
                s.say("Install Service aborted")?;
                continue;
            }
        }
        if s.server.prefix.active().contains(&svc) {
            s.say(&format!("{}: Already activated.", svc.name()))?;
        } else if s.confirm_default(&format!("{}: Activate?", svc.name()), true)? && s.server.prefix.set_active(svc, true).is_ok() {
            s.say(&format!("{} activated.", svc.name()))?;
        }
    }
    Ok(())
}

/// Expunge Service, at the interrupt before running services: remove a
/// service for good, with what it keeps (see `Server::expunge_service`).
fn expunge_service(s: &mut Session) -> Outcome {
    let v: Vec<Service> = Service::ALL.into_iter().filter(|x| s.server.prefix.installed(*x) && s.server.state(*x).is_none()).collect();
    for svc in pick(s, v, "No services are available to expunge.")? {
        // NSExecDImpl entry 32: "Confirm" (no question mark), Y offered.
        if !s.confirm_default(&format!("{}: Confirm", svc.acronym()), true)? {
            continue;
        }
        if svc == Service::Print && !s.confirm("Ready to delete all Print Service data, INCLUDING font files?")? {
            continue;
        }
        if svc == Service::PcFile && !super::pcfs::before_expunge(s)? {
            continue;
        }
        // LibServControl entry 18.
        if svc == Service::Librarian && !(s.confirm_default("Expunge service will delete all databases.  Confirm", false)? && s.confirm_default("Are you sure?", false)?) {
            continue;
        }
        s.say(&format!("Expunging {}.", svc.name()))?;
        if svc == Service::ServerMonitor {
            // SMOperatorImpl entry 42.
            s.say("Deleting the SMS Server Profile information...")?;
            s.say("Deleting the SMS backup configuration...")?;
        }
        let domains = svc == Service::Clearinghouse && {
            let me = crate::chs::Name::parse(&s.server.name(), &crate::chs::Name::default());
            s.say(&format!("Expunging database for Clearinghouse server {}.", me.object))?;
            s.confirm("Verify: DESTROY the domains known only to this server?")?
        };
        if domains {
            s.say("Expunging database ...")?;
        }
        match s.server.expunge_service(svc, domains) {
            Ok(()) => s.say(&format!("{} expunged.\n", svc.name()))?,
            Err(e) => s.say(refusal(e))?,
        }
    }
    Ok(())
}

/// Register Server (NSExecAImpl entries 33 and 75): the server's name and
/// description, then its Clearinghouse entry is verified and registered
/// again if it is wrong.  While the name is an alias or someone else's, a
/// new name and description are asked for and tried.
fn register_server(s: &mut Session) -> Outcome {
    loop {
        let (name, description) = (s.server.name(), s.server.profile(profile::SERVER, "Server Description"));
        s.say(&format!("Server Name: {name}\nServer Description: {description}"))?;
        s.term.put("Validating server registration... ")?;
        let (text, taken) = match s.server.register_server() {
            Registration::Validated => ("Server entry validated", false),
            Registration::Registered => ("Server registered", false),
            Registration::Alias => ("Server name already exists as alias", true),
            Registration::InUse => ("Entry already exists in Clearinghouse", true),
        };
        // NSExecAImpl entry 43: what went well ends the line, what did not
        // has one of its own.
        if !taken {
            return s.say(text).map_err(Stop::from);
        }
        s.indented(text)?;
        let name = s.ask_name("Server Name", Naming::New)?.to_string();
        let description = s.ask_default("Server Description", &description)?;
        let set = |entry, value: &str| s.server.prefix.set(profile::SERVER, entry, value);
        if let Err(e) = set("Server Name", &name).and_then(|()| set("Server Description", description.trim())) {
            return s.say(&format!("Failed: {e}")).map_err(Stop::from);
        }
        s.server.reconfigure();
    }
}

/// Proceed: complete server initialization from the interrupt before
/// running services; the active services run, each telling and asking what
/// it does at Run Service.
fn proceed(s: &mut Session) -> Outcome {
    for svc in s.server.proceed() {
        s.say(&format!("Running {}.", svc.name()))?;
        was_run(s, svc, ServiceStartup::Normal)?;
    }
    Ok(())
}

pub(crate) fn refusal(r: Refused) -> &'static str {
    match r {
        Refused::NotRun => "No services are available to start.",
        Refused::AlreadyRun => "One or more services have already been run or loaded.",
        Refused::AlreadyStarted => "No services are available to start.",
        Refused::AlreadyStopped => "No services are available to stop.",
        Refused::NotInstalled => "No services are available to run.",
    }
}

// --- Profile ---

/// Sections in the order the Executive lists them.
fn sections() -> Vec<String> {
    let mut v: Vec<String> = profile::sections().into_iter().map(String::from).collect();
    v.sort();
    v
}

/// Show Profile (UserProfileNSExecEditorImpl entries 18 and 20): section
/// after section, `[Server]` and a line for each value.
fn show_profile(s: &mut Session) -> Outcome {
    let list = sections();
    while let Some(i) = s.choose("Section to be shown", &list)? {
        let section = &list[i];
        let mut out = format!("[{section}]\n");
        if section == profile::SERVER {
            out.push_str(&format!("Server Version: {}\n", env!("CARGO_PKG_VERSION")));
        }
        for (entry, value) in s.server.prefix.section(section) {
            if entry == EXECUTIVES {
                for svc in s.server.prefix.active() {
                    out.push_str(&format!("Active Service: {}\n", svc.name()));
                }
            }
            if value.is_empty() {
                continue;
            }
            let shown = if entry == "Network Number" { value.parse::<u64>().map(format::number).unwrap_or(value) } else { value };
            out.push_str(&format!("{entry}: {shown}\n"));
        }
        out.push('\n');
        s.term.put(&out)?;
    }
    Ok(())
}

/// The entry of the Server section that its active services come before.
const EXECUTIVES: &str = "Number of Remote Execs";

/// Change Profile (UserProfileNSExecEditorImpl entries 15, 16, 14 and 19):
/// each entry's value is offered to be changed; nothing left of it puts
/// the entry back to what it is without one.
fn change_profile(s: &mut Session) -> Outcome {
    let list = sections();
    let mut changed = false;
    let mut later: Vec<&str> = Vec::new();
    while let Some(i) = s.choose("Section to be changed", &list)? {
        let section = list[i].clone();
        let entries: Vec<&profile::Entry> = profile::entries(&section).collect();
        let labels: Vec<String> = entries.iter().map(|e| e.entry.to_string()).collect();
        while let Some(j) = s.choose("Entry to be changed", &labels)? {
            let e = entries[j];
            let current = s.server.profile(e.section, e.entry);
            let value = match e.kind {
                Kind::Choice(options) => {
                    let opts: Vec<String> = options.iter().map(|o| o.to_string()).collect();
                    let at = options.iter().position(|o| o.eq_ignore_ascii_case(&current));
                    match s.choose_or_none(e.entry, &opts, at)? {
                        Some(k) => opts[k].clone(),
                        None => continue,
                    }
                }
                Kind::Adapter => match crate::net::pcap::adapters() {
                    Ok(list) => {
                        let labels: Vec<String> = list.iter().map(crate::net::pcap::Device::label).collect();
                        let at = list.iter().position(|d| d.name == current);
                        s.choose_or_none(e.entry, &labels, at)?.and_then(|k| list.get(k)).map_or_else(String::new, |d| d.name.clone())
                    }
                    Err(why) => {
                        s.say(&why)?;
                        continue;
                    }
                },
                _ => loop {
                    let typed = s.ask_default(e.entry, &current)?;
                    match profile::check(e.kind, &typed) {
                        Err(_) if typed.trim().is_empty() => break e.default.to_string(),
                        Ok(v) => break v,
                        Err(why) => s.say(why)?,
                    }
                },
            };
            if value == current {
                continue;
            }
            if let Some(risk) = profile::risk(e, &value) {
                s.say(risk)?;
                if !s.confirm("Confirm")? {
                    continue;
                }
            }
            if let Err(why) = s.server.set_profile(e, &value) {
                s.say(&why)?;
            } else {
                changed = true;
                if profile::LISTENS.contains(&(e.section, e.entry)) && e.kind == Kind::Address && !later.contains(&e.entry) {
                    later.push(e.entry);
                }
            }
        }
    }
    if changed {
        s.server.reconfigure();
        for entry in later {
            s.say(&format!("The new {entry} is used when the server is next started."))?;
        }
    }
    Ok(())
}

