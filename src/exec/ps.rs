//! The Print Service context (PS): the queue, queuing and printing, and
//! the printer's fonts, as the Print Service booklet and the Services
//! Maintenance Guide show them.  Install Font is Drongo's own: a font
//! comes from a file on the server's host, not from a file service.

use super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::print::interpress::font::font_files;
use crate::print::spooler::{Banner, Model, Power, Printer, Stat, Status, Switch};

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::Print), access, when: super::always, run }
}

/// A command available only while the Print Service is started.
const fn started_cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::Print), access, when: started, run }
}

fn started(s: &Session) -> bool {
    s.server.state(Service::Print) == Some(crate::server::Run::Started)
}

pub static COMMANDS: &[Command] = &[
    cmd("Cancel Document", Access::LoggedOn, cancel_document),
    cmd("Delete Font", Access::Enabled, delete_font),
    started_cmd("Delete Target Print Service", Access::Enabled, delete_target),
    cmd("Delete Test Pattern", Access::Enabled, delete_test_pattern),
    cmd("Install Font", Access::Enabled, install_font),
    cmd("Install From Floppy", Access::Enabled, install_from_floppy),
    cmd("Install Test Pattern", Access::Enabled, install_test_pattern),
    cmd("List Documents", Access::Anyone, list_documents),
    cmd("List Fonts", Access::Anyone, list_fonts),
    cmd("List Test Patterns", Access::Anyone, list_test_patterns),
    cmd("Print Test Pattern", Access::Anyone, print_test_pattern),
    started_cmd("Query Target Print Service", Access::Anyone, query_target),
    cmd("Release Job", Access::LoggedOn, release_job),
    cmd("Rename Print Service", Access::Enabled, rename_print_service),
    cmd("Reset Statistics", Access::Enabled, reset_statistics),
    cmd("Set Banner", Access::Enabled, set_banner),
    cmd("Set Default Substitution Font", Access::Enabled, set_substitution),
    cmd("Set Parameters", Access::Enabled, set_parameters),
    started_cmd("Set Target Print Service", Access::Enabled, set_target),
    cmd("Show Status", Access::Anyone, show_status),
    cmd("Shutdown Printer", Access::Enabled, shutdown_printer),
    cmd("Start", Access::LoggedOn, start_both),
    cmd("Start Diagnostic", Access::Anyone, start_diagnostic),
    cmd("Start Printing", Access::LoggedOn, start_printing),
    cmd("Start Queuing", Access::LoggedOn, start_queuing),
    cmd("Stop", Access::Enabled, stop_both),
    cmd("Stop Printing", Access::Enabled, stop_printing),
    cmd("Stop Queuing", Access::Enabled, stop_queuing),
    cmd("Wakeup Printer", Access::Enabled, wakeup_printer),
];

/// The printer to work on: the only one, or one chosen.
fn select_printer(s: &mut Session) -> Result<Option<Printer>, Stop> {
    let v = s.server.spool.printers().unwrap_or_default();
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

fn stop(s: &mut Session, printing: bool) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let reason = s.ask("Please enter reason")?;
    let to = Switch::Stopped { by: who(s), reason };
    s.say(if printing { "Stopping printing ..." } else { "Stopping queuing ..." })?;
    let r = if printing { s.server.spool.set_printing(&p.name, &to) } else { s.server.spool.set_queuing(&p.name, &to) };
    match r {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

fn start(s: &mut Session, printing: bool) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let (what, now) = if printing { ("Printing", &p.printing) } else { ("Queuing", &p.queuing) };
    if let Switch::Stopped { by, reason } = now {
        s.say(&format!("{what} stopped by: {by}     Reason: {reason}"))?;
    } else {
        return s.say(&format!("{what} already started.")).map_err(Stop::from);
    }
    if !s.confirm(&format!("Please confirm Start {what}"))? {
        return Ok(());
    }
    if printing {
        s.say("Starting printing ...")?;
        s.say("PS:Cataloging fonts (this may take a while) ...")?;
        s.server.spool.set_printing(&p.name, &Switch::Started).map_err(|e| Stop::from(std::io::Error::other(e.to_string())))?;
        s.say("Done.").map_err(Stop::from)
    } else {
        s.server.spool.set_queuing(&p.name, &Switch::Started).map_err(|e| Stop::from(std::io::Error::other(e.to_string())))?;
        s.say("Queuing started.").map_err(Stop::from)
    }
}

fn stop_printing(s: &mut Session) -> Outcome {
    stop(s, true)
}

fn stop_queuing(s: &mut Session) -> Outcome {
    stop(s, false)
}

fn start_printing(s: &mut Session) -> Outcome {
    start(s, true)
}

fn start_queuing(s: &mut Session) -> Outcome {
    start(s, false)
}

fn switch_text(what: &str, sw: &Switch) -> String {
    match sw {
        Switch::Started => format!("{what} started"),
        Switch::Stopped { by, reason } => format!("{what} stopped by: {by}     Reason: {reason}"),
    }
}

fn show_status(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let queue = s.server.spool.documents(&p.name, false).unwrap_or_default();
    let busy = queue.iter().any(|d| d.status == Status::InProgress);
    let pages: u64 = std::fs::read_dir(s.server.spool.dir(&p.name).join("spool")).map_or(0, |r| r.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len().div_ceil(512)).sum());
    let font_pages: u64 = font_files(&s.server.spool.fonts_dir(&p.name)).iter().filter_map(|(_, f)| std::fs::metadata(f).ok()).map(|m| m.len().div_ceil(512)).sum();
    let state = if s.server.state(Service::Print) == Some(crate::server::Run::Started) { "started" } else { "stopped" };
    let target = s.server.spool.target(&p.name).ok().flatten();
    let option = match &target {
        None => format!("Printing option: {}\nPaper size = {}\nPrinter {}; Status: Okay.\n", p.model.text(), p.paper, if busy { "Busy" } else { "Idle" }),
        Some(t) => format!(
            "Printing option: Formatting Print Service\nTarget Print Service: {}{}\n{}Forwarder {}; Forwarding status = {}\n",
            if t.name.is_empty() { String::new() } else { format!("{} ", t.name) },
            target_address(t),
            paper_handling(t),
            if busy { "Busy" } else { "Idle" },
            t.forwarding
        ),
    };
    let text = format!(
        "Print Service \"{}\" {state}\n{}\n{}\nLast booted {}\nQueue disk pages allocated = {pages}\nFont directory disk pages allocated = {font_pages}\nDefault substitution font = {}\n{option}{} document(s) queued.\n",
        p.name.split(':').next().unwrap_or(""),
        switch_text("Queuing", &p.queuing),
        switch_text("Printing", &p.printing),
        super::format::date(crate::time::DateTime::from_unix(s.server.started + crate::time::host_utc_offset())),
        p.substitution,
        queue.len()
    );
    let mut text = text;
    text.push_str(&format!("Banner page: {}\n", p.banner.text()));
    if p.power == Power::Low {
        text.push_str("Printer is in low power mode.\n");
    }
    if matches!(s.logon, super::Logon::Enabled(_)) || s.genesis() {
        text.push_str(&format!("{:<32}{:>12}{:>12}\n", "Statistics", "Since boot", "Total"));
        for st in Stat::ALL {
            let (boot, total) = s.server.spool.stat(&p.name, st);
            text.push_str(&format!("{:<32}{boot:>12}{total:>12}\n", st.text()));
        }
    }
    s.term.put(&text).map_err(Stop::from)
}

fn list_documents(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let docs = s.server.spool.documents(&p.name, false).unwrap_or_default();
    if docs.is_empty() {
        return s.say("No documents in the queue.").map_err(Stop::from);
    }
    let forwarding = s.server.spool.target(&p.name).ok().flatten().is_some();
    let mut out = String::new();
    for d in docs {
        let when = super::format::date(crate::time::DateTime::from_unix(d.submitted + crate::time::host_utc_offset()));
        // A Formatting Print Service forwards rather than prints.
        let status = match d.status {
            Status::InProgress if forwarding => "Being forwarded",
            // Pending again after a try the Target Print Service refused.
            Status::Pending if forwarding && !d.message.is_empty() => "Being forwarded",
            Status::Completed if forwarding => "Forwarded",
            st => st.text(),
        };
        out.push_str(&format!("{} ({status})  sent by {}  {when}\n", d.name, if d.sender.is_empty() { "?" } else { &d.sender }));
    }
    s.term.put(&out).map_err(Stop::from)
}

fn cancel_document(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let docs = s.server.spool.documents(&p.name, false).unwrap_or_default();
    // A user who is not enabled cancels only their own documents.
    let mine = |d: &&crate::print::spooler::Document| {
        matches!(s.logon, super::Logon::Enabled(_)) || s.genesis() || s.user().is_some_and(|u| d.sender.eq_ignore_ascii_case(&u.name) || u.name.split(':').next() == Some(d.sender.as_str()))
    };
    let docs: Vec<_> = docs.iter().filter(mine).cloned().collect();
    if docs.is_empty() {
        return s.say("No documents to cancel.").map_err(Stop::from);
    }
    let names: Vec<String> = docs.iter().map(|d| format!("{} ({})", d.name, d.status.text())).collect();
    let picked = s.choose_many(&names)?;
    if picked.is_empty() || !s.confirm("Please confirm")? {
        return Ok(());
    }
    let mut n = 0;
    for i in picked {
        let d = &docs[i];
        if s.server.spool.cancel(d.id).unwrap_or(false) {
            s.say(&format!("{} (Canceled)", d.name))?;
            n += 1;
        }
    }
    s.say(&format!("{n} document(s) canceled.")).map_err(Stop::from)
}

/// Release Job (SDS 14 GVDS PS Executive, `PSExecCImpl.ReleaseJob`, its
/// texts from `PSExecutive.messages`): only at the print server's own
/// console; pick a held job, type the password that hashes to its release
/// key.
fn release_job(s: &mut Session) -> Outcome {
    if s.remote {
        return s.say("Jobs may only be released at the Print Server").map_err(Stop::from);
    }
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let held: Vec<_> = s.server.spool.documents(&p.name, false).unwrap_or_default().into_iter().filter(|d| d.status == crate::print::spooler::Status::Held).collect();
    if held.is_empty() {
        return s.say("There are no jobs to release.").map_err(Stop::from);
    }
    let names: Vec<String> = held.iter().map(|d| format!("{} \t\t {}", d.name, d.sender)).collect();
    let Some(i) = s.choose("Jobs which require a password", &names)? else { return Ok(()) };
    if !s.confirm("Release selected job?")? {
        return Ok(());
    }
    let password = s.ask_with("Enter password to release selected job.", super::Echo::Hidden)?;
    let d = &held[i];
    match s.server.spool.release(d.id, &password) {
        Ok(crate::print::spooler::Release::Released) => s.say(&format!("Password correct.  {} released.", d.name)),
        Ok(crate::print::spooler::Release::WrongPassword) => s.say(&format!("Password incorrect.  {} not released.", d.name)),
        _ => s.say(&format!("{} is no longer held", d.name)),
    }
    .map_err(Stop::from)
}

/// "Xerox/XC1-1-1/Modern" as the Print Service lists it: "Xerox.XC1-1-1.Modern".
fn listed(name: &str) -> String {
    name.replace('/', ".")
}

fn list_fonts(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let files = s.server.spool.fonts(&p.name);
    if files.is_empty() {
        return s.say("No fonts installed.").map_err(Stop::from);
    }
    let out: String = files.iter().map(|(n, _)| format!("{}\n", listed(n))).collect();
    s.term.put(&out).map_err(Stop::from)
}

fn delete_font(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let (mut files, mut pages) = (0, 0);
    for (n, f) in s.server.spool.fonts(&p.name) {
        if s.confirm(&format!("Delete {}?", listed(&n)))? {
            let size = std::fs::metadata(&f).map_or(0, |m| m.len().div_ceil(512));
            s.term.put(&format!("Deleting {} ... ", listed(&n)))?;
            if std::fs::remove_file(&f).is_ok() {
                s.say("done")?;
                files += 1;
                pages += size;
            } else {
                s.say("failed")?;
            }
        }
    }
    s.say(&format!("{files} file{}, {pages} disk pages deleted.", if files == 1 { "" } else { "s" })).map_err(Stop::from)
}

fn install_font(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let path = s.ask("Font file")?;
    if path.is_empty() {
        return Ok(());
    }
    let data = match std::fs::metadata(&path) {
        Ok(m) if m.len() as usize > crate::print::interpress::font::MAX_FONT_BYTES => return s.say("Problem: The font file is too large.").map_err(Stop::from),
        Ok(_) => std::fs::read(&path),
        Err(e) => Err(e),
    };
    let data = match data {
        Ok(d) => d,
        Err(e) => return s.say(&format!("Problem: {e}")).map_err(Stop::from),
    };
    let default = std::path::Path::new(&path).file_name().and_then(|f| f.to_str()).unwrap_or("Font").to_string();
    let typed = s.ask(&format!("Font name (as Xerox.XC1-1-1.Modern) [{default}]"))?;
    let name = if typed.is_empty() { default } else { typed };
    match s.server.spool.install_font(&p.name, &name, &data) {
        Ok(installed) => s.say(&format!("Installed {installed}, {} disk pages.", (data.len() as u64).div_ceil(512))).map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

fn set_substitution(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let faces = ["Modern".to_string(), "Classic".to_string()];
    let Some(i) = s.choose("Select default substitution font", &faces)? else { return Ok(()) };
    match s.server.spool.set_substitution(&p.name, &faces[i]) {
        Ok(()) => s.say(&format!("Default substitution font = {}", faces[i])).map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

fn start_both(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    if p.printing == Switch::Started && p.queuing == Switch::Started {
        return s.say("Printing and queuing already started.").map_err(Stop::from);
    }
    if !s.confirm("Please confirm Start")? {
        return Ok(());
    }
    let r = s.server.spool.set_queuing(&p.name, &Switch::Started).and_then(|()| s.server.spool.set_printing(&p.name, &Switch::Started));
    match r {
        Ok(()) => s.say("Printing and queuing started.").map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

fn stop_both(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let reason = s.ask("Please enter reason")?;
    let to = Switch::Stopped { by: who(s), reason };
    s.say("Stopping queuing and printing ...")?;
    let r = s.server.spool.set_queuing(&p.name, &to).and_then(|()| s.server.spool.set_printing(&p.name, &to));
    match r {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

fn list_test_patterns(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let v = s.server.spool.test_patterns(&p.name);
    if v.is_empty() {
        return s.say("No test patterns installed.").map_err(Stop::from);
    }
    let mut out = String::new();
    for (name, f) in v {
        let m = std::fs::metadata(&f).ok();
        let pages = m.as_ref().map_or(0, |m| m.len().div_ceil(512));
        let when = m.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
        out.push_str(&format!("{name:<32}{pages:>6} pages  {}\n", super::commands::local_date(when)));
    }
    s.term.put(&out).map_err(Stop::from)
}

fn print_test_pattern(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let names: Vec<String> = s.server.spool.test_patterns(&p.name).into_iter().map(|(n, _)| n).collect();
    if names.is_empty() {
        return s.say("No test patterns installed.").map_err(Stop::from);
    }
    let Some(i) = s.choose("Select test pattern", &names)? else { return Ok(()) };
    // From 1 to 100 copies (SDS 14 `PSExecTestPatternImpl.PrintTestPattern`).
    let copies = loop {
        let typed = s.ask_default("Number of copies", "1")?;
        match typed.trim().parse::<u32>() {
            Ok(n) if (1..=100).contains(&n) => break n,
            _ => s.say("Type a number from 1 to 100.")?,
        }
    };
    let spool = s.server.spool.clone();
    match spool.print_test_pattern(&p.name, &names[i], copies) {
        Ok(_) => s.say(&format!("{} sent to the printer.", names[i])).map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

fn delete_test_pattern(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let (mut files, mut pages) = (0, 0);
    for (n, f) in s.server.spool.test_patterns(&p.name) {
        if s.confirm(&format!("Delete {n}?"))? {
            let size = std::fs::metadata(&f).map_or(0, |m| m.len().div_ceil(512));
            if std::fs::remove_file(&f).is_ok() {
                files += 1;
                pages += size;
            }
        }
    }
    s.say(&format!("{files} file{}, {pages} disk pages deleted.", if files == 1 { "" } else { "s" })).map_err(Stop::from)
}

/// Drongo: install an Interpress master from the host as a test pattern.
fn install_test_pattern(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let path = s.ask("Test pattern file")?;
    if path.is_empty() {
        return Ok(());
    }
    let data = match std::fs::metadata(&path) {
        Ok(m) if m.len() as usize > crate::print::spooler::MAX_MASTER => return s.say("Problem: The file is too large.").map_err(Stop::from),
        Ok(_) => std::fs::read(&path),
        Err(e) => Err(e),
    };
    let data = match data {
        Ok(d) => d,
        Err(e) => return s.say(&format!("Problem: {e}")).map_err(Stop::from),
    };
    if crate::print::interpress::header(&data).is_none() {
        return s.say("Problem: Not an Interpress master.").map_err(Stop::from);
    }
    let default = std::path::Path::new(&path).file_stem().and_then(|f| f.to_str()).unwrap_or("Test Pattern").to_string();
    let name = s.ask_default("Test pattern name", &default)?;
    store_test_pattern(s, &p, &name, &data)
}

fn store_test_pattern(s: &mut Session, p: &Printer, name: &str, data: &[u8]) -> Outcome {
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') || name.len() > 100 {
        return s.say("Problem: Malformed test pattern name").map_err(Stop::from);
    }
    let dir = s.server.spool.test_patterns_dir(&p.name);
    let r = std::fs::create_dir_all(&dir).and_then(|()| crate::fs::write_atomic(&dir.join(format!("{name}.ip")), data));
    match r {
        Ok(()) => s.say(&format!("Installed {name}, {} disk pages.", (data.len() as u64).div_ceil(512))).map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

/// Install fonts and test patterns from the floppy in the drive: each
/// file that is an Interpress font goes to the fonts, each other
/// Interpress master to the test patterns.  Printing must be stopped.
fn install_from_floppy(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    if p.printing == Switch::Started {
        return s.say("Printing must be stopped first (Stop Printing).").map_err(Stop::from);
    }
    let Some(f) = super::bs::floppy(s)? else { return Ok(()) };
    s.say(&format!("Floppy: {}", f.label))?;
    let (mut fonts, mut patterns) = (0, 0);
    for file in &f.files {
        let Ok(data) = f.read(file) else {
            s.say(&format!("{}: cannot be read.", file.name))?;
            continue;
        };
        if crate::print::interpress::header(&data).is_none() {
            continue;
        }
        if matches!(crate::print::interpress::font_vector(&data), Ok(_) | Err(crate::print::interpress::Error::Encrypted)) && data.len() <= crate::print::interpress::font::MAX_FONT_BYTES {
            let dir = s.server.spool.fonts_dir(&p.name);
            let name = crate::xns::filing::tree::host_name(file.name.as_bytes());
            let name = if name.ends_with(".ip") { name } else { format!("{name}.ip") };
            if std::fs::create_dir_all(&dir).and_then(|()| crate::fs::write_atomic(&dir.join(&name), &data)).is_ok() {
                s.say(&format!("Installing font {} ... done", file.name))?;
                fonts += 1;
            }
        } else {
            let name = file.name.trim_end_matches(".ip").replace(['/', '\\'], "-");
            store_test_pattern(s, &p, &name, &data)?;
            patterns += 1;
        }
    }
    s.say(&format!("{fonts} font(s) and {patterns} test pattern(s) installed.")).map_err(Stop::from)
}

fn reset_statistics(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    if !s.confirm("Please confirm Reset Statistics")? {
        return Ok(());
    }
    match s.server.spool.reset_statistics(&p.name) {
        Ok(()) => s.say("Statistics reset.").map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

fn set_banner(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    s.say(&format!("Banner page: {}", p.banner.text()))?;
    choose_banner(s, &p)
}

fn choose_banner(s: &mut Session, p: &Printer) -> Outcome {
    let items: Vec<String> = Banner::ALL.iter().map(|b| b.text().to_string()).collect();
    let Some(i) = s.choose("Select banner page option", &items)? else { return Ok(()) };
    match s.server.spool.set_banner(&p.name, Banner::ALL[i]) {
        Ok(()) => s.say(&format!("Banner page: {}", Banner::ALL[i].text())).map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

/// The paper handling parameters, a menu shown until Exit.
fn set_parameters(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    loop {
        let Some(now) = s.server.spool.printer(&p.name).ok().flatten() else { return Ok(()) };
        let items = vec![format!("Paper size ({})", now.paper), format!("Banner ({})", now.banner.text()), format!("Printer ({})", now.model.text()), "Exit".to_string()];
        match s.choose("Select parameter", &items)? {
            Some(0) => {
                let sizes = ["Letter".to_string(), "Legal".to_string(), "A4".to_string()];
                if let Some(i) = s.choose("Select paper size", &sizes)? {
                    if let Err(e) = s.server.spool.set_paper(&p.name, &sizes[i]) {
                        s.say(&format!("Problem: {e}"))?;
                    }
                }
            }
            Some(1) => choose_banner(s, &now)?,
            Some(2) => choose_model(s, &now)?,
            _ => return Ok(()),
        }
    }
}

/// The printer the Print Service prints on (Drongo's: Services chose
/// it at installation).  A highlight color printer's Clearinghouse entry
/// says it has color, so GlobalView offers color printing on it.
fn choose_model(s: &mut Session, p: &Printer) -> Outcome {
    let items: Vec<String> = Model::ALL.iter().map(|m| m.text()).collect();
    let Some(i) = s.choose("Select printer", &items)? else { return Ok(()) };
    let m = Model::ALL[i];
    if let Err(e) = s.server.spool.set_model(&p.name, m) {
        return s.say(&format!("Problem: {e}")).map_err(Stop::from);
    }
    let server = crate::chs::Name::parse(&s.server.name(), &crate::chs::Name::default());
    let _ = crate::xns::set_print_color(&s.server.chs, &crate::chs::Name::parse(&p.name, &server), m.has_color());
    s.say(&format!("Printer: {}", m.text())).map_err(Stop::from)
}

fn shutdown_printer(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    if p.power == Power::Low {
        return s.say("The printer is already in low power mode.").map_err(Stop::from);
    }
    if s.server.spool.documents(&p.name, false).unwrap_or_default().iter().any(|d| d.status == Status::InProgress) {
        return s.say("A document is being printed; try again when it is done.").map_err(Stop::from);
    }
    if !s.confirm("Please confirm Shutdown Printer")? {
        return Ok(());
    }
    match s.server.spool.set_power(&p.name, Power::Low) {
        Ok(()) => s.say("The printer is in low power mode.").map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

fn wakeup_printer(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    if p.power == Power::Full {
        return s.say("The printer is not in low power mode.").map_err(Stop::from);
    }
    match s.server.spool.set_power(&p.name, Power::Full) {
        Ok(()) => s.say("The printer is warming up.").map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
}

/// The interface test: a page through the 4045 emulation and back.
fn start_diagnostic(s: &mut Session) -> Outcome {
    let Some(_) = select_printer(s)? else { return Ok(()) };
    s.say("Testing the printer interface ...")?;
    let (w, h) = (2560, 3300);
    let mut bits = vec![0u8; w / 8 * h];
    for (i, b) in bits.iter_mut().enumerate() {
        *b = if (i / (w / 8)) % 64 < 32 { 0xAA } else { 0x55 };
    }
    let mut engine = crate::print::laser4045::Laser4045::keeping("Diagnostic");
    engine.write(&crate::print::laser4045::bitmap_stream(&[(w, h, &bits)]));
    let jobs = engine.take_jobs();
    if jobs.len() == 1 && jobs[0].pages.len() == 1 {
        s.say("Interface test passed.").map_err(Stop::from)
    } else {
        s.say("Interface test failed.").map_err(Stop::from)
    }
}

fn rename_print_service(s: &mut Session) -> Outcome {
    if s.server.state(Service::Print) == Some(crate::server::Run::Started) {
        return s.say("The Print Service must be stopped first (Stop Service).").map_err(Stop::from);
    }
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let typed = s.ask("New Print Service name")?;
    if typed.is_empty() {
        return Ok(());
    }
    let new = s.server.qualify(&typed);
    if !s.confirm(&format!("Rename {} to {new}?", p.name))? {
        return Ok(());
    }
    match s.server.spool.rename_printer(&p.name, &new) {
        Ok(true) => {}
        Ok(false) => return s.say(&format!("{new} already exists.")).map_err(Stop::from),
        Err(e) => return s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
    // The old name leaves the Clearinghouse; the new one is registered
    // when the service starts.
    let old = crate::chs::Name::parse(&p.name, &crate::chs::Name::default());
    if s.server.chs.retrieve_item(&old, crate::chs::property::PRINT_SERVICE).is_ok() && !old.same(&crate::chs::Name::parse(&s.server.name(), &crate::chs::Name::default())) {
        let _ = s.server.chs.delete_object(&old);
    }
    s.say("Done.").map_err(Stop::from)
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
    let (name, net, host) = match parse_address(&typed) {
        Some((net, host)) => (String::new(), net, host),
        None => {
            // A bare name is in the Print Service's domain and organization.
            let n = crate::chs::Name::parse(typed.trim(), &crate::chs::Name::parse(&p.name, &crate::chs::Name::default()));
            let who = s.user().and_then(|u| u.key.map(|key| crate::xns::client::Who { name: crate::chs::Name::parse(&u.name, &crate::chs::Name::default()), key }));
            match crate::xns::client::clearinghouse::locate(&s.server.client, &s.server.chs, &n, who.as_ref()) {
                Some((found, at)) => (format!("{}:{}:{}", found.object, found.domain, found.organization), u32::from_be_bytes(at.net), at.host),
                None => return s.say(&format!("Cannot find \"{}:{}:{}\" in the Clearinghouse.", n.object, n.domain, n.organization)).map_err(Stop::from),
            }
        }
    };
    let here = s.server.here();
    if net == u32::from_be_bytes(here.net) && host == here.host {
        return s.say("The Target Print Service cannot be this server.").map_err(Stop::from);
    }
    let mut t = crate::print::spooler::Target { name, net, host, papers: vec![1], staple: false, two_sided: false, forwarding: "Okay.".into() };
    match s.server.spool.ask_properties(&t) {
        Ok(pr) => {
            t.papers = pr.papers;
            t.staple = pr.staple;
            t.two_sided = pr.two_sided;
        }
        Err(_) => s.say("Warning: Target Print Service unavailable. Use Query Target Print Service later to get its paper handling.")?,
    }
    match s.server.spool.set_target(&p.name, Some(&t)) {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(e) => s.say(&format!("Problem: {e}")).map_err(Stop::from),
    }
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
    let (name, _description) = super::rbs::ask_name(s, "Confirm")?;
    s.say(&format!("Validating Clearinghouse entry for: {name}"))?;
    match s.server.spool.add_printer(&name.to_string()) {
        Ok(_) => {
            s.server.refresh_services();
            s.say("Done.").map_err(Stop::from)
        }
        Err(e) => s.say(&format!("Failed: {e}")).map_err(Stop::from),
    }
}
