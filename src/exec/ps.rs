//! The Print Service context (PS): the queue, queuing and printing, and
//! the printer's fonts, as the Print Service booklet and the Services
//! Maintenance Guide show them.  Install Font is Drongo's own: a font
//! comes from a file on the server's host, not from a file service.

use super::{Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::print::interpress::font::font_files;
use crate::print::spooler::{Printer, Status, Switch};

const fn cmd(words: &'static str, access: Access, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::Print), access, when: super::always, run }
}

pub static COMMANDS: &[Command] = &[
    cmd("Cancel Document", Access::LoggedOn, cancel_document),
    cmd("Delete Font", Access::Enabled, delete_font),
    cmd("Install Font", Access::Enabled, install_font),
    cmd("List Documents", Access::LoggedOn, list_documents),
    cmd("List Fonts", Access::LoggedOn, list_fonts),
    cmd("Set Default Substitution Font", Access::Enabled, set_substitution),
    cmd("Show Status", Access::LoggedOn, show_status),
    cmd("Start Printing", Access::Enabled, start_printing),
    cmd("Start Queuing", Access::Enabled, start_queuing),
    cmd("Stop Printing", Access::Enabled, stop_printing),
    cmd("Stop Queuing", Access::Enabled, stop_queuing),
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
    let text = format!(
        "Print Service \"{}\" {state}\n{}\n{}\nLast booted {}\nQueue disk pages allocated = {pages}\nFont directory disk pages allocated = {font_pages}\nDefault substitution font = {}\nPrinting option: 4045 Laser CP\nPaper size = {}\nPrinter {}; Status: Okay.\n{} document(s) queued.\n",
        p.name.split(':').next().unwrap_or(""),
        switch_text("Queuing", &p.queuing),
        switch_text("Printing", &p.printing),
        super::format::date(crate::time::DateTime::from_unix(s.server.started + crate::time::host_utc_offset())),
        p.substitution,
        p.paper,
        if busy { "Busy" } else { "Idle" },
        queue.len()
    );
    s.term.put(&text).map_err(Stop::from)
}

fn list_documents(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let docs = s.server.spool.documents(&p.name, false).unwrap_or_default();
    if docs.is_empty() {
        return s.say("No documents in the queue.").map_err(Stop::from);
    }
    let mut out = String::new();
    for d in docs {
        let when = super::format::date(crate::time::DateTime::from_unix(d.submitted + crate::time::host_utc_offset()));
        out.push_str(&format!("{} ({})  sent by {}  {when}\n", d.name, d.status.text(), if d.sender.is_empty() { "?" } else { &d.sender }));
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

/// "Xerox/XC1-1-1/Modern" as the Print Service lists it: "Xerox.XC1-1-1.Modern".
fn listed(name: &str) -> String {
    name.replace('/', ".")
}

fn list_fonts(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let files = font_files(&s.server.spool.fonts_dir(&p.name));
    if files.is_empty() {
        return s.say("No fonts installed.").map_err(Stop::from);
    }
    let out: String = files.iter().map(|(n, _)| format!("{}\n", listed(n))).collect();
    s.term.put(&out).map_err(Stop::from)
}

fn delete_font(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let (mut files, mut pages) = (0, 0);
    for (n, f) in font_files(&s.server.spool.fonts_dir(&p.name)) {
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
    if let Err(e) = crate::print::interpress::font_vector(&data) {
        return s.say(&format!("Problem: Not an Interpress font: {e}")).map_err(Stop::from);
    }
    let default = std::path::Path::new(&path).file_name().and_then(|f| f.to_str()).unwrap_or("Font").to_string();
    let typed = s.ask(&format!("Font name (as Xerox.XC1-1-1.Modern) [{default}]"))?;
    let name = if typed.is_empty() { default } else { format!("{typed}.ip") };
    if name.contains(['/', '\\']) || name.starts_with('.') {
        return s.say("Problem: Malformed font name").map_err(Stop::from);
    }
    let dir = s.server.spool.fonts_dir(&p.name);
    let r = std::fs::create_dir_all(&dir).and_then(|()| crate::fs::write_atomic(&dir.join(&name), &data));
    match r {
        Ok(()) => s.say(&format!("Installed {}, {} disk pages.", name.trim_end_matches(".ip"), (data.len() as u64).div_ceil(512))).map_err(Stop::from),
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

#[cfg(test)]
mod tests;
