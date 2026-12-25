//! The Print Service's documents: listing, canceling, deleting, releasing
//! and reordering them (the Job commands are SDS 14's `PSExecCImpl`, its
//! texts from `PSExecutive.messages`; the Document commands are Services
//! 11.0's `PSExecAImpl`).

use super::{select_printer, started_by_admin, Outcome, Session, Stop};
use crate::print::spooler::{Document, Priority, Printer, Release, Status};

/// Whether the user may touch a document: an enabled user any, others
/// their own.
fn may(s: &Session, d: &Document) -> bool {
    started_by_admin(s) || s.user().is_some_and(|u| d.sender.eq_ignore_ascii_case(&u.name) || u.name.split(':').next() == Some(d.sender.as_str()))
}

/// The printer's documents that `pick` takes and the user may touch;
/// says so (`none`, "There are no jobs to cancel.", with the user's name
/// for one who sees only their own) if there are none.
fn jobs(s: &mut Session, p: &Printer, what: &str, pick: impl Fn(&Document) -> bool) -> Result<Vec<Document>, Stop> {
    let all = s.server.spool.documents(&p.name, true).unwrap_or_default();
    let v: Vec<Document> = all.into_iter().filter(|d| pick(d) && may(s, d)).collect();
    if v.is_empty() {
        let who = if started_by_admin(s) { String::new() } else { s.user().map_or(String::new(), |u| format!(" for {}", u.name.split(':').next().unwrap_or(""))) };
        s.say(&format!("There are no jobs{who} to {what}."))?;
    }
    Ok(v)
}

fn names(v: &[Document]) -> Vec<String> {
    v.iter().map(|d| format!("{}  {}  {}", d.name, d.sender, d.status.text())).collect()
}

/// A document's status as Services 11.0 says it (`PSExecAImpl` entry 5):
/// which step failed or was canceled, and whether the printer prints or
/// forwards.
fn status(d: &Document, forwards: bool) -> &'static str {
    match d.status {
        // Pending again after a try the Target Print Service refused.
        Status::Pending if forwards && !d.message.is_empty() => "Being forwarded",
        Status::Pending => "Queued",
        Status::InProgress if forwards => "Being forwarded",
        Status::InProgress => "Being printed",
        Status::Completed | Status::CompletedWithWarning if forwards => "Forwarded",
        Status::Completed | Status::CompletedWithWarning => "Printed",
        Status::Aborted if forwards => "Forwarding failure",
        Status::Aborted => "Format failure",
        Status::Canceled if d.message == "Canceled at printer" => "Canceled at printer",
        Status::Canceled => "Canceled in queue",
        Status::Held => "Held",
        Status::Unknown => "Unknown",
    }
}

/// "name (status)", the status asked again.
fn told(s: &Session, d: &Document, forwards: bool) -> String {
    let now = s.server.spool.document(d.id).ok().flatten();
    format!("{} ({})", d.name, status(now.as_ref().unwrap_or(d), forwards))
}

fn forwards(s: &Session, p: &Printer) -> bool {
    s.server.spool.target(&p.name).ok().flatten().is_some()
}

/// The first `n` characters.
fn cut(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

/// List Documents (`PSExecAImpl` entries 19 and 33): which, a heading, and
/// a line for each: its sender, status, name and pages in columns.
pub fn list_documents(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let which = s.choose_default("", &["Documents being processed", "All uncompleted documents", "Completed documents", "All documents"], Some(1))?;
    let mut docs = s.server.spool.documents(&p.name, true).unwrap_or_default();
    docs.retain(|d| match which {
        0 => d.status == Status::InProgress,
        1 => !d.status.is_final(),
        2 => d.status.is_final(),
        _ => true,
    });
    let forwards = forwards(s, &p);
    let mut out = format!("{:<23}{:<24}{:<27} Pages\n\n", "Sent By", "Document Status", "Document Name");
    let named = |text: &str, n| if text.is_empty() { "<Anonymous>".to_string() } else { cut(text, n) };
    for d in &docs {
        let line = format!("{:<23}{:<24}{:<28}", named(&d.sender, 22), cut(status(d, forwards), 23), named(&d.name, 27));
        let pages = if d.pages > 0 { d.pages.to_string() } else { String::new() };
        out.push_str(format!("{line}{pages}").trim_end());
        out.push('\n');
    }
    out.push_str(&format!("\n{} document(s) listed.\n", docs.len()));
    s.term.put(&out).map_err(Stop::from)
}

/// List Jobs: which, and in what order.
pub fn list_jobs(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let which = s.choose_default("Jobs To Display", &["All Documents", "Documents Being Processed", "Completed Documents", "All Uncompleted Documents"], Some(3))?;
    let newest = s.choose_default("Display Order", &["Oldest Job First", "Newest Job First"], Some(0))? == 1;
    let mut docs = s.server.spool.documents(&p.name, true).unwrap_or_default();
    docs.retain(|d| match which {
        0 => true,
        1 => d.status == Status::InProgress,
        2 => d.status.is_final(),
        _ => !d.status.is_final(),
    });
    if docs.is_empty() {
        return s.say("There are no jobs to list.").map_err(Stop::from);
    }
    if newest {
        docs.reverse();
    }
    let mut out = String::from("Listing job(s).\n\n");
    for d in &docs {
        out.push_str(&format!("{}\t(Sender: {}\tStatus: {}\tPriority: {})\n", d.name, d.sender, d.status.text(), d.options.priority.text()));
    }
    out.push_str(&format!("\n{} job(s) listed.\n", docs.len()));
    s.term.put(&out).map_err(Stop::from)
}

/// Cancel Document (`PSExecAImpl` entry 24): any of the uncompleted
/// documents, an enabled user everyone's, others their own.
pub fn cancel_document(s: &mut Session) -> Outcome {
    if s.user().is_none() && !started_by_admin(s) {
        return s.say("You must Logon before executing Cancel Document.").map_err(Stop::from);
    }
    let Some(p) = select_printer(s)? else { return Ok(()) };
    // Whose documents are offered: everyone's when None.
    let of = if started_by_admin(s) { None } else { s.user().map(|u| u.name.clone()) };
    let docs: Vec<Document> = s.server.spool.documents(&p.name, false).unwrap_or_default().into_iter().filter(|d| may(s, d)).collect();
    if docs.is_empty() {
        return s.say(&of.map_or("There are no documents to cancel.".to_string(), |u| format!("There are no documents to cancel sent by {u}."))).map_err(Stop::from);
    }
    let forwards = forwards(s, &p);
    let mut items: Vec<String> = docs
        .iter()
        .map(|d| {
            let line = format!("{} ({})", d.name, status(d, forwards));
            cut(&if of.is_none() { format!("{line} sent by {}", d.sender) } else { line }, 66)
        })
        .collect();
    items.push("All of the above".into());
    let title = of.map_or("Select documents to be canceled".to_string(), |u| format!("Select documents sent by {u}"));
    let mut picked = s.choose_many_as(&title, &items)?;
    if picked.contains(&docs.len()) {
        picked = (0..docs.len()).collect();
    }
    if picked.is_empty() {
        return Ok(());
    }
    s.say("        Documents to be canceled:")?;
    for &i in &picked {
        s.say(&format!("             {}", items[i]))?;
    }
    if !s.confirm_default("Please confirm", true)? {
        return Ok(());
    }
    let picked: Vec<Document> = picked.into_iter().map(|i| docs[i].clone()).collect();
    cancel_each(s, &picked, forwards)
}

/// Cancel All Documents (`PSExecAImpl` entries 22 and 36).
pub fn cancel_all_documents(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    if !s.confirm_default("Please confirm cancellation of all documents", true)? {
        return Ok(());
    }
    let docs = s.server.spool.documents(&p.name, false).unwrap_or_default();
    let forwards = forwards(s, &p);
    cancel_each(s, &docs, forwards)
}

/// Cancel documents, say what each has become and how many were canceled.
fn cancel_each(s: &mut Session, docs: &[Document], forwards: bool) -> Outcome {
    let mut canceled = 0;
    for d in docs {
        canceled += usize::from(s.server.spool.cancel(d.id).unwrap_or(false));
        s.say(&told(s, d, forwards))?;
    }
    s.say(&format!("{canceled} document(s) canceled.")).map_err(Stop::from)
}

/// A numbered list of what a command takes all of.
fn show(s: &mut Session, title: &str, v: &[Document]) -> Outcome {
    s.term.put(&crate::exec::input::choice_list(title, &names(v))).map_err(Stop::from)
}

pub fn cancel_all(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let docs = jobs(s, &p, "cancel", |d| !d.status.is_final())?;
    if docs.is_empty() {
        return Ok(());
    }
    show(s, "Jobs to cancel", &docs)?;
    if !s.confirm("Cancel selected jobs?")? {
        return Ok(());
    }
    for d in docs {
        match s.server.spool.cancel(d.id) {
            Ok(true) => s.say(&format!("{} is being canceled.", d.name))?,
            _ => s.say(&format!("Cannot access {} because it is no longer active.", d.name))?,
        }
    }
    Ok(())
}

fn delete(s: &mut Session, docs: &[Document]) -> Outcome {
    if !s.confirm("Delete selected job(s)?")? {
        return Ok(());
    }
    for d in docs {
        match s.server.spool.delete(d.id) {
            Ok(true) => s.say(&format!("{} is being deleted.", d.name))?,
            _ => s.say(&format!("Cannot access {} because it has been deleted.", d.name))?,
        }
    }
    Ok(())
}

pub fn delete_job(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let docs = jobs(s, &p, "delete", |d| d.status.is_final())?;
    if docs.is_empty() {
        return Ok(());
    }
    let picked: Vec<Document> = s.choose_many_as("Jobs to delete", &names(&docs))?.into_iter().map(|i| docs[i].clone()).collect();
    if picked.is_empty() {
        return Ok(());
    }
    delete(s, &picked)
}

pub fn delete_all(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let docs = jobs(s, &p, "delete", |d| d.status.is_final())?;
    if docs.is_empty() {
        return Ok(());
    }
    show(s, "Jobs to delete", &docs)?;
    delete(s, &docs)
}

pub fn change_priority(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let docs = jobs(s, &p, "change priority", |d| matches!(d.status, Status::Pending | Status::Held))?;
    if docs.is_empty() {
        return Ok(());
    }
    let items: Vec<String> = docs.iter().map(|d| format!("{}  {}  {}", d.name, d.sender, d.options.priority.text())).collect();
    let Some(i) = s.choose("Job Name", &items)? else { return Ok(()) };
    let d = &docs[i];
    let offered: &[Priority] = if started_by_admin(s) { &Priority::ALL } else { &Priority::USER };
    let texts: Vec<&str> = offered.iter().map(|p| p.text()).collect();
    let to = offered[s.choose_default("New Job Priority", &texts, offered.iter().position(|x| *x == d.options.priority))?];
    if to == d.options.priority {
        return s.say(&format!("The new priority for {} is the same as the current priority.  Priority not changed.", d.name)).map_err(Stop::from);
    }
    match s.server.spool.set_priority(d.id, to) {
        Ok(true) => s.say(&format!("The job priority for {} has been changed to {}.", d.name, to.text())),
        Ok(false) => s.say(&format!("Cannot access {} because it is no longer active.", d.name)),
        Err(e) => s.say(&format!("Problem: {e}")),
    }
    .map_err(Stop::from)
}

/// Release Job (`PSExecCImpl.ReleaseJob`): only at the print server's own
/// console; pick a held job, type the password that hashes to its release
/// key.
pub fn release_job(s: &mut Session) -> Outcome {
    if s.remote {
        return s.say("Jobs may only be released at the Print Server").map_err(Stop::from);
    }
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let held: Vec<_> = s.server.spool.documents(&p.name, false).unwrap_or_default().into_iter().filter(|d| d.status == Status::Held).collect();
    if held.is_empty() {
        return s.say("There are no jobs to release.").map_err(Stop::from);
    }
    let names: Vec<String> = held.iter().map(|d| format!("{} \t\t {}", d.name, d.sender)).collect();
    let Some(i) = s.choose("Jobs which require a password", &names)? else { return Ok(()) };
    if !s.confirm("Release selected job?")? {
        return Ok(());
    }
    let password = s.ask_with("Enter password to release selected job.", crate::exec::Echo::Hidden)?;
    let d = &held[i];
    match s.server.spool.release(d.id, &password) {
        Ok(Release::Released) => s.say(&format!("Password correct.  {} released.", d.name)),
        Ok(Release::WrongPassword) => s.say(&format!("Password incorrect.  {} not released.", d.name)),
        _ => s.say(&format!("{} is no longer held", d.name)),
    }
    .map_err(Stop::from)
}
