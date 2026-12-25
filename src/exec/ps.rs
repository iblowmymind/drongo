//! The Print Service context (PS): the queue, queuing and printing, and
//! the printer's fonts, as the Print Service booklet and the Services
//! Maintenance Guide show them.  Install Font is Drongo's own: a font
//! comes from a file on the server's host, not from a file service.

use super::{Access, Command, Context, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{property::PRINT_SERVICE, Name};
use crate::print::spooler::{Count, DataFile, Folder, Power, Printer, Settings, Stat, Status, Switch};
use crate::server::Server;
use crate::xns::service_description;

mod files;
mod jobs;
mod parameters;

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::Print)), access, when: super::always, run }
}

/// A command available only at times.
const fn cmd_when(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::Print)), access, when, run }
}

fn started(s: &Session) -> bool {
    s.server.state(Service::Print) == Some(crate::server::Run::Started)
}

fn not_started(s: &Session) -> bool {
    !started(s)
}

/// Whether the service is started and one of its printers is as `is` says:
/// Services offers a command that starts or stops something only when there
/// is something to start or stop (Services 11.0 `PSExecInitAImpl`).
fn some(s: &Session, is: fn(&Printer) -> bool) -> bool {
    started(s) && s.server.spool.printers().is_ok_and(|v| v.iter().any(is))
}

fn all_going(s: &Session) -> bool {
    some(s, |p| p.queuing.is_started() && p.printing.is_started())
}

fn all_stopped(s: &Session) -> bool {
    some(s, |p| !p.queuing.is_started() && !p.printing.is_started())
}

fn printing(s: &Session) -> bool {
    some(s, |p| p.printing.is_started())
}

fn printing_stopped(s: &Session) -> bool {
    some(s, |p| !p.printing.is_started())
}

fn queuing(s: &Session) -> bool {
    some(s, |p| p.queuing.is_started())
}

fn queuing_stopped(s: &Session) -> bool {
    some(s, |p| !p.queuing.is_started())
}

fn low_power(s: &Session) -> bool {
    some(s, |p| p.power == Power::Low)
}

fn full_power(s: &Session) -> bool {
    some(s, |p| p.power == Power::Full)
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Data Files", Access::Enabled, files::add),
    cmd("Cancel All Jobs", Access::LoggedOn, jobs::cancel_all),
    cmd("Cancel All Documents", Access::Enabled, jobs::cancel_all_documents),
    cmd("Cancel Document", Access::Anyone, jobs::cancel_document),
    cmd("Change Interpress Parameters", Access::Enabled, parameters::change_interpress),
    cmd("Change Job Priority", Access::LoggedOn, jobs::change_priority),
    cmd("Change Service Profile", Access::Enabled, parameters::change_profile),
    cmd("Delete All Jobs", Access::LoggedOn, jobs::delete_all),
    cmd("Delete Data Files", Access::Enabled, files::delete),
    cmd("Delete Font", Access::Enabled, files::delete_font),
    cmd("Delete Job", Access::LoggedOn, jobs::delete_job),
    cmd_when("Delete Target Print Service", Access::Enabled, started, delete_target),
    cmd("Delete Test Pattern", Access::Enabled, files::delete_test_pattern),
    cmd("Install Font", Access::Enabled, files::install_font),
    cmd("Install Fonts And Test Patterns", Access::Enabled, files::install_both),
    cmd("Install Test Pattern", Access::Enabled, files::install_test_pattern),
    cmd("List Data Files", Access::Anyone, files::list),
    cmd("List Documents", Access::Anyone, jobs::list_documents),
    cmd("List Fonts", Access::Anyone, files::list_fonts),
    cmd("List Jobs", Access::Anyone, jobs::list_jobs),
    cmd("List Test Patterns", Access::Anyone, files::list_test_patterns),
    cmd_when("Print Test Pattern", Access::Anyone, started, files::print_test_pattern),
    cmd_when("Query Target Print Service", Access::Anyone, started, query_target),
    cmd("Release Job", Access::LoggedOn, jobs::release_job),
    cmd_when("Rename Print Service", Access::Enabled, not_started, rename_print_service),
    cmd("Reset Statistics", Access::Enabled, reset_statistics),
    cmd("Set Banner", Access::Enabled, parameters::set_banner),
    cmd("Set Default Substitution Font", Access::Enabled, parameters::set_substitution),
    cmd("Set Parameters", Access::Enabled, parameters::set_parameters),
    cmd_when("Set Target Print Service", Access::Enabled, started, set_target),
    cmd("Show Service Profile", Access::Anyone, parameters::show_profile),
    cmd("Show Statistics", Access::Anyone, show_statistics),
    cmd("Show Status", Access::Anyone, show_status),
    cmd_when("Shutdown Printer", Access::Enabled, full_power, shutdown_printer),
    cmd_when("Start", Access::LoggedOn, all_stopped, start_both),
    cmd("Start Diagnostic", Access::Anyone, start_diagnostic),
    cmd_when("Start Printing", Access::LoggedOn, printing_stopped, start_printing),
    cmd_when("Start Queuing", Access::LoggedOn, queuing_stopped, start_queuing),
    cmd_when("Stop", Access::Enabled, all_going, stop_both),
    cmd_when("Stop Printing", Access::Enabled, printing, stop_printing),
    cmd_when("Stop Queuing", Access::Enabled, queuing, stop_queuing),
    cmd_when("Wakeup Printer", Access::Enabled, low_power, wakeup_printer),
];

/// An enabled user, or anyone while the server is being set up.
fn started_by_admin(s: &Session) -> bool {
    matches!(s.logon, super::Logon::Enabled(_)) || s.genesis()
}

fn problem(s: &mut Session, why: impl std::fmt::Display) -> Outcome {
    s.say(&format!("Problem: {why}")).map_err(Stop::from)
}

/// Change how a printer is set, and say `done` (nothing if empty).
fn changed(s: &mut Session, p: &Printer, done: &str, change: impl FnOnce(&mut Settings)) -> Outcome {
    match s.server.spool.change(&p.name, change) {
        Ok(()) if done.is_empty() => Ok(()),
        Ok(()) => s.say(done).map_err(Stop::from),
        Err(e) => problem(s, e),
    }
}

/// The printer to work on: the only one, or one chosen.
fn select_printer(s: &mut Session) -> Result<Option<Printer>, Stop> {
    select_one(s, |_| true)
}

/// The same among those that are as `is` says.
fn select_one(s: &mut Session, is: fn(&Printer) -> bool) -> Result<Option<Printer>, Stop> {
    let mut v = s.server.spool.printers().unwrap_or_default();
    v.retain(is);
    match v.len() {
        0 => {
            s.say("No printers.")?;
            Ok(None)
        }
        1 => Ok(v.into_iter().next()),
        _ => {
            let names: Vec<String> = v.iter().map(|p| p.name.split(':').next().unwrap_or("").to_string()).collect();
            Ok(s.choose("Select Print Service", &names)?.map(|i| v[i].clone()))
        }
    }
}

fn who(s: &Session) -> String {
    s.user().map_or_else(|| "System Administrator".to_string(), |u| u.name.split(':').next().unwrap_or("").to_string())
}

/// Which switches Start and Stop turn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Printing,
    Queuing,
    Both,
}

impl Part {
    fn queuing(self) -> bool {
        self != Part::Printing
    }

    fn printing(self) -> bool {
        self != Part::Queuing
    }
}

fn stop(s: &mut Session, part: Part) -> Outcome {
    let going: fn(&Printer) -> bool = match part {
        Part::Printing => |p| p.printing.is_started(),
        Part::Queuing => |p| p.queuing.is_started(),
        Part::Both => |p| p.queuing.is_started() && p.printing.is_started(),
    };
    let Some(p) = select_one(s, going)? else { return Ok(()) };
    let reason = s.ask("  Please enter reason")?;
    let to = Switch::Stopped { by: who(s), reason };
    // With a document in hand, SDS 14 asks whether it is to finish
    // (`PSExecAImpl.StopPrinting`).
    let busy = part != Part::Queuing && s.server.spool.documents(&p.name, false).is_ok_and(|v| v.iter().any(|d| d.status == Status::InProgress));
    let now = busy && s.choose_default("Stop printing?", &["Immediately", "After Current Job Completes"], Some(1))? == 0;
    let spool = s.server.spool.clone();
    if part.queuing() {
        s.say("  Stopping Queuing...")?;
        if let Err(e) = spool.set_queuing(&p.name, &to) {
            return problem(s, e);
        }
        s.say("  Done.")?;
    }
    if part.printing() {
        s.say("  Stopping Printing...")?;
        if let Err(e) = if now { spool.stop_printing_now(&p.name, to) } else { spool.set_printing(&p.name, &to) } {
            return problem(s, e);
        }
        s.say("  Done.")?;
    }
    Ok(())
}

/// The options of a non-normal startup.  Services also offered the kind of
/// printer and its paging files; Change Service Profile and the spooler do
/// for those.
pub fn ask_startup_options(s: &mut Session) -> Outcome {
    if s.choose_many_as("Specify non-normal startup options", &["Stop queuing and printing".to_string()])?.is_empty() {
        return Ok(());
    }
    let to = Switch::Stopped { by: who(s), reason: "Non-normal startup".into() };
    let spool = s.server.spool.clone();
    for p in spool.printers().unwrap_or_default() {
        if let Err(e) = spool.set_queuing(&p.name, &to).and_then(|()| spool.set_printing(&p.name, &to)) {
            problem(s, e)?;
        }
    }
    Ok(())
}

fn stop_printing(s: &mut Session) -> Outcome {
    stop(s, Part::Printing)
}

fn stop_queuing(s: &mut Session) -> Outcome {
    stop(s, Part::Queuing)
}

fn stop_both(s: &mut Session) -> Outcome {
    stop(s, Part::Both)
}

/// Start what is stopped: who stopped it and why, a confirmation, and each
/// of the two started (Services 11.0 `PSExecAImpl` entries 21, 26 and 28).
fn start(s: &mut Session, part: Part) -> Outcome {
    let (command, stopped): (_, fn(&Printer) -> bool) = match part {
        Part::Printing => ("Start Printing", |p| !p.printing.is_started()),
        Part::Queuing => ("Start Queuing", |p| !p.queuing.is_started()),
        Part::Both => ("Start", |p| !p.queuing.is_started() && !p.printing.is_started()),
    };
    let Some(p) = select_one(s, stopped)? else { return Ok(()) };
    if part.queuing() {
        s.say(&switch_line("Queuing", &p.queuing))?;
    }
    if part.printing() {
        s.say(&switch_line("Printing", &p.printing))?;
    }
    if !s.confirm_default(&format!("Please confirm {command}"), true)? {
        return Ok(());
    }
    let to = Switch::Started { by: who(s) };
    if part.queuing() {
        if let Err(e) = s.server.spool.set_queuing(&p.name, &to) {
            return problem(s, e);
        }
        s.say("  Queuing Started.")?;
    }
    if part.printing() {
        s.say("  Starting Printing...")?;
        if let Err(e) = s.server.spool.set_printing(&p.name, &to) {
            return problem(s, e);
        }
        s.say("  Done.")?;
    }
    Ok(())
}

fn start_both(s: &mut Session) -> Outcome {
    start(s, Part::Both)
}

fn start_printing(s: &mut Session) -> Outcome {
    start(s, Part::Printing)
}

fn start_queuing(s: &mut Session) -> Outcome {
    start(s, Part::Queuing)
}

fn reset_statistics(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    if !s.confirm_default("Please confirm", true)? {
        return Ok(());
    }
    match s.server.spool.reset_statistics(&p.name) {
        Ok(()) => s.say("  Done.").map_err(Stop::from),
        Err(e) => problem(s, e),
    }
}

/// Show Statistics (SDS 14 `PSExecDImpl.ShowStatistics`), without the jams
/// a printer of Drongo's never has.
fn show_statistics(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let spool = &s.server.spool;
    let counts = |st| {
        let c = spool.stat(&p.name, st);
        format!("since last reset: {}, since last boot: {}, total: {}", c.since_reset, c.since_boot, c.total)
    };
    let reset = spool.statistics_reset(&p.name).map_or_else(|| "not available".to_string(), super::format::local_date);
    let text = format!(
        "Date: {}\nPrint Service: {}\nStatistics Reset: {reset}\nJobs Printed: {}\nPages Printed: {}\n",
        super::format::local_date(crate::store::now_unix() + s.server.clock_offset()),
        p.name.split(':').next().unwrap_or(""),
        counts(Stat::Printed),
        counts(Stat::Pages)
    );
    s.term.put(&text).map_err(Stop::from)
}

/// Who started or stopped queuing or printing, as Show Status and the
/// Start commands say it.
fn switch_line(what: &str, sw: &Switch) -> String {
    match sw {
        // Never stopped, so nobody started it.
        Switch::Started { by } if by.is_empty() => format!("  {what} started"),
        Switch::Started { by } => format!("  {what} started by: {by}"),
        Switch::Stopped { by, reason } if reason.is_empty() => format!("  {what} stopped by: {by}"),
        Switch::Stopped { by, reason } => format!("  {what} stopped by: {by}  Reason: {reason}"),
    }
}

/// Show Status (Services 11.0 `PSExecDImpl` entries 4 to 7): the service,
/// what is started, the printer and how it is set, and its counts.  An
/// enabled user also sees the dates and the counts since the last reset.
fn show_status(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let manager = started_by_admin(s);
    let date = super::format::local_date;
    let spool = s.server.spool.clone();
    let mut out = vec![
        format!("  Print Service \"{}\" {}", p.name.split(':').next().unwrap_or(""), if started(s) { "started" } else { "stopped" }),
        switch_line("Queuing", &p.queuing),
        switch_line("Printing", &p.printing),
    ];
    if manager {
        out.push(format!("  Last booted {}", date(s.server.started)));
        out.extend(spool.statistics_reset(&p.name).map(|at| format!("  Statistics reset {}", date(at))));
        out.extend(spool.last_activity(&p.name).map(|at| format!("  Last activity {}", date(at))));
    }
    let queued: u64 = std::fs::read_dir(spool.dir(&p.name).join("spool")).map_or(0, |r| r.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len().div_ceil(512)).sum());
    let fonts: u64 = spool.data_files(&p.name, Folder::Fonts).iter().map(DataFile::disk_pages).sum();
    out.push(format!("  Queue disk pages allocated = {queued}"));
    out.push(format!("  Font directory disk pages allocated = {fonts}"));
    out.push(format!("  Default substitution font = {}", p.settings.substitution));
    let busy = spool.documents(&p.name, false).is_ok_and(|v| v.iter().any(|d| d.status == Status::InProgress));
    match spool.target(&p.name).ok().flatten() {
        Some(t) => {
            out.push("  Printing option: Formatting Print Service".into());
            out.push(format!("  Target Print Service: {}{}", if t.name.is_empty() { String::new() } else { format!("{} ", t.name) }, target_address(&t)));
            out.extend(paper_handling(&t).lines().map(|l| format!("      {l}")));
            out.push(format!("  Forwarding activity: {}; Status = {}", if busy { "In progress" } else { "Idle" }, t.forwarding));
        }
        None => {
            let status = if p.power == Power::Low { "Low power mode" } else { "Okay" };
            out.push(format!("  Printing option: {}", p.model.text()));
            out.push(format!("  Printer {}; Status: {status}", if busy { "Busy" } else { "Idle" }));
            out.push("  Operational parameters: ".into());
            out.push(format!("      Paper size = {}", p.settings.paper.text()));
            out.push("      Print order = First page printed first".into());
        }
    }
    out.push(format!("      Banner = {}", p.settings.banner.text()));
    out.extend(Stat::SHOWN.iter().filter_map(|&st| count_line(st, spool.stat(&p.name, st), manager)));
    s.term.put(&(out.join("\n") + "\n")).map_err(Stop::from)
}

/// A count of Show Status: the documents printed always, the others for an
/// enabled user and only once there are any.
fn count_line(st: Stat, c: Count, manager: bool) -> Option<String> {
    let line = format!("  {}: {}", st.text(), c.since_boot);
    match (st, manager) {
        (Stat::Printed, false) => Some(line),
        (_, true) if st == Stat::Printed || c.since_reset > 0 => Some(format!("{line};  Total since reset: {}", c.since_reset)),
        _ => None,
    }
}

fn shutdown_printer(s: &mut Session) -> Outcome {
    let Some(p) = select_one(s, |p| p.power == Power::Full)? else { return Ok(()) };
    if s.server.spool.documents(&p.name, false).unwrap_or_default().iter().any(|d| d.status == Status::InProgress) {
        return s.say("A document is being printed; try again when it is done.").map_err(Stop::from);
    }
    if !s.confirm_default("Please confirm", true)? {
        return Ok(());
    }
    match s.server.spool.set_power(&p.name, Power::Low) {
        Ok(()) => s.say("The printer is in low power mode.").map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

fn wakeup_printer(s: &mut Session) -> Outcome {
    let Some(p) = select_one(s, |p| p.power == Power::Low)? else { return Ok(()) };
    match s.server.spool.set_power(&p.name, Power::Full) {
        Ok(()) => s.say("The printer is warming up.").map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

/// The interface test: a page through the 4045 emulation and back.
fn start_diagnostic(s: &mut Session) -> Outcome {
    let Some(_) = select_printer(s)? else { return Ok(()) };
    s.say("Testing the printer interface ...")?;
    s.say(if crate::print::laser4045::interface_test() { "Interface test passed." } else { "Interface test failed." }).map_err(Stop::from)
}

fn rename_print_service(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let typed = s.ask("New Print Service name")?;
    if typed.is_empty() {
        return Ok(());
    }
    let new = s.server.qualify(&typed);
    // SDS 14 `PSExecAImpl.RenameService` says so too, before anything is changed.
    let (old, entry) = (Name::parse(&p.name, &Name::default()), Name::parse(&new, &Name::default()));
    if old.same(&entry) {
        return s.say("The new service name is the same as the current name.  Rename Print Service is aborted.").map_err(Stop::from);
    }
    if !s.confirm(&format!("Rename {} to {new}?", p.name))? {
        return Ok(());
    }
    match rename(&s.server, &p.name, &new) {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(why) => s.say(&why).map_err(Stop::from),
    }
}

/// Rename a printer.  The old name leaves the Clearinghouse and the new
/// one takes its description; its address is entered when the service
/// starts.
pub fn rename(server: &Server, old: &str, new: &str) -> Result<(), String> {
    if !server.spool.rename_printer(old, new).map_err(|e| format!("Problem: {e}"))? {
        return Err(format!("{new} already exists."));
    }
    let (old, new) = (Name::parse(old, &Name::default()), Name::parse(new, &Name::default()));
    if let Some(description) = service_description(&server.chs, &old, PRINT_SERVICE) {
        super::selfreg::delete(server, &old, PRINT_SERVICE);
        super::selfreg::enter(server, &new, &description, PRINT_SERVICE, super::selfreg::InUse::Refuse).map_err(|why| why.to_string())?;
    }
    Ok(())
}

pub use super::format::parse_address;

/// Set Target Print Service: make the printer a Formatting Print
/// Service, sending its documents to a Target Print Service named in
/// the Clearinghouse or by network address.
fn set_target(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let typed = s.ask("Enter Clearinghouse name or network address")?;
    if typed.trim().is_empty() {
        return Ok(());
    }
    let who = s.user().and_then(|u| u.key.map(|key| crate::xns::client::Who { name: Name::parse(&u.name, &Name::default()), key }));
    match make_target(&s.server, &p.name, &typed, who.as_ref()) {
        Ok(Reached::Yes) => s.say("Done.").map_err(Stop::from),
        Ok(Reached::No) => {
            s.say("Warning: Target Print Service unavailable. Use Query Target Print Service later to get its paper handling.")?;
            s.say("Done.").map_err(Stop::from)
        }
        Err(why) => s.say(&why).map_err(Stop::from),
    }
}

/// Whether a Target Print Service answered when it was set.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reached {
    Yes,
    No,
}

/// Make a printer a Formatting Print Service for the Print Service at a
/// Clearinghouse name or a network address.
pub fn make_target(server: &Server, printer: &str, typed: &str, who: Option<&crate::xns::client::Who>) -> Result<Reached, String> {
    let (name, net, host) = match parse_address(typed) {
        Some((net, host)) => (String::new(), net, host),
        None => {
            // A bare name is in the Print Service's domain and organization.
            let n = Name::parse(typed.trim(), &Name::parse(printer, &Name::default()));
            match crate::xns::client::clearinghouse::locate(&server.client, &server.chs, &n, who) {
                Some((found, at)) => (format!("{}:{}:{}", found.object, found.domain, found.organization), u32::from_be_bytes(at.net), at.host),
                None => return Err(format!("Cannot find \"{}:{}:{}\" in the Clearinghouse.", n.object, n.domain, n.organization)),
            }
        }
    };
    let here = server.here();
    if net == u32::from_be_bytes(here.net) && crate::xns::idp::is_servers(here.host, host) {
        return Err("The Target Print Service cannot be this server.".into());
    }
    let mut t = crate::print::spooler::Target { name, net, host, papers: vec![1], staple: false, two_sided: false, forwarding: "Okay.".into() };
    let reached = match server.spool.ask_properties(&t) {
        Ok(pr) => {
            t.papers = pr.papers;
            t.staple = pr.staple;
            t.two_sided = pr.two_sided;
            Reached::Yes
        }
        Err(_) => Reached::No,
    };
    server.spool.set_target(printer, Some(&t)).map_err(|e| format!("Problem: {e}"))?;
    Ok(reached)
}

/// Delete Target Print Service (Drongo's): the printer prints its
/// documents itself again.
fn delete_target(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    if s.server.spool.target(&p.name).ok().flatten().is_none() {
        return s.say("This Print Service has no Target Print Service.").map_err(Stop::from);
    }
    if !s.confirm("Please confirm Delete Target Print Service")? {
        return Ok(());
    }
    match s.server.spool.set_target(&p.name, None) {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

/// The Target Print Service's paper handling, as Show Status and Query
/// Target Print Service give it.
fn paper_handling(t: &crate::print::spooler::Target) -> String {
    let papers: Vec<&str> = t.papers.iter().map(|&n| crate::print::spooler::paper_text(n)).collect();
    let avail = |b: bool| if b { "available" } else { "unavailable" };
    format!("Paper size = {}\nTwo-sided copy = {}\nStapling = {}\n", if papers.is_empty() { "unknown".to_string() } else { papers.join(", ") }, avail(t.two_sided), avail(t.staple))
}

fn target_address(t: &crate::print::spooler::Target) -> String {
    super::format::host_address(t.net, t.host, 0)
}

/// Query Target Print Service: the target's status and paper handling,
/// kept as the Formatting Print Service's.
fn query_target(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let Some(t) = s.server.spool.target(&p.name).ok().flatten() else {
        return s.say("This Print Service has no Target Print Service.").map_err(Stop::from);
    };
    let mut out = String::new();
    if !t.name.is_empty() {
        out.push_str(&format!("Clearinghouse name: {}\n", t.name));
    }
    out.push_str(&format!("Network address: {}\n", target_address(&t)));
    match s.server.spool.query_target(&p.name) {
        Ok((t, st)) => {
            out.push_str(&format!("Spooler: {}\nFormatter: {}\nPrinter: {}\n", st.spooler_text(), st.formatter_text(), st.printer_text()));
            out.push_str(&paper_handling(&t));
        }
        Err(f) => out.push_str(&format!("Problem: {}\n", f.text())),
    }
    s.term.put(&out).map_err(Stop::from)
}

#[cfg(test)]
mod tests;

/// The Print Service run or started on a server with no printer: it is
/// named first, as a Services service with no name is ("Service name
/// and description unknown."), and its printer is made under that name.
pub fn on_start(s: &mut Session) -> Outcome {
    if !s.server.spool.printers().unwrap_or_default().is_empty() {
        return Ok(());
    }
    let (name, description) = super::selfreg::ask_name(s)?;
    s.indented(&format!("Validating Clearinghouse entry for: {name}"))?;
    match s.server.add_printer(&name.to_string(), &description) {
        Ok(()) => s.indented("Done").map_err(Stop::from),
        Err(e) => s.indented(&e.to_string()).map_err(Stop::from),
    }
}
