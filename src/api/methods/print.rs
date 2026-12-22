//! The Print Service's methods.

use super::more::{base64, payload, MAX_PAYLOAD};
use super::{bad, refused, Call, Fault};
use crate::print::spooler::{NoPreview, Preview, Banner, Detail, Document, ErrorPage, Folder, Model, OnRun, Plex, Power, Printer, Priority, Release, RemoteDirectory, Settings, Stat, Status, Switch, MAX_PAPERS};
use crate::print::Paper;
use serde_json::{json, Value};

type Answer = Result<Value, Fault>;

fn fail(e: crate::prefix::Error) -> Fault {
    refused(e.to_string())
}

/// The printer a parameter names.
fn printer(c: &Call, key: &str) -> Result<Printer, Fault> {
    let name = c.name(key)?.to_string();
    c.server.spool.printer(&name).map_err(fail)?.ok_or_else(|| refused(format!("No printer {name}.")))
}

fn document(c: &Call) -> Result<Document, Fault> {
    let id = c.number("id")?.and_then(|i| i64::try_from(i).ok()).ok_or_else(|| bad("\"id\" (a document number) is required"))?;
    c.server.spool.document(id).map_err(fail)?.ok_or_else(|| refused(format!("No document {id}.")))
}

fn folder(c: &Call) -> Result<Folder, Fault> {
    Folder::parse(c.text("folder")?).ok_or_else(|| bad("\"folder\" is BP, FNT, FRM, IMG, LIB, LGO, SEQ, SPL, TP or XCS"))
}

fn switch(s: &Switch) -> Value {
    match s {
        Switch::Started => json!({"state": "started"}),
        Switch::Stopped { by, reason } => json!({"state": "stopped", "by": by, "reason": reason}),
    }
}

fn codes(papers: impl IntoIterator<Item = Paper>) -> Vec<String> {
    papers.into_iter().map(|p| p.code()).collect()
}

pub fn printers(c: &Call) -> Answer {
    let sp = &c.server.spool;
    let printers = sp.printers().map_err(fail)?;
    Ok(printers
        .iter()
        .map(|p| {
            let waiting = sp.documents(&p.name, false).unwrap_or_default();
            let x = &p.settings;
            let paper = |p: &Option<Paper>| p.map_or(String::new(), |p| p.code());
            let directory = sp.remote_directory(&p.name).ok().flatten().map(|d| json!({"path": d.path, "user": d.user}));
            let target = sp.target(&p.name).ok().flatten().map(|t| json!({"name": t.name, "address": crate::exec::format::host_address(t.net, t.host, 0), "forwarding": t.forwarding}));
            json!({
                "name": p.name,
                "queuing": switch(&p.queuing),
                "printing": switch(&p.printing),
                "power": if p.power == Power::Low { "low" } else { "full" },
                "model": p.model.code(),
                "paper": x.paper.code(),
                "papers": codes(x.papers.iter().copied()),
                "substitution": x.substitution,
                "banner": x.banner.code(),
                "bannerDetail": x.banner_detail.code(),
                "bannerMaster": x.banner_master.clone().unwrap_or_default(),
                "bannerPaper": paper(&x.banner_paper),
                "errorPage": x.error_page.code(),
                "errorPaper": paper(&x.error_paper),
                "plex": x.plex.code(),
                "onRun": if x.on_run == OnRun::Wait { "wait" } else { "start" },
                "directory": directory,
                "target": target,
                "sizes": codes(p.model.papers()),
                "families": sp.families(&p.name),
                "pending": waiting.len(),
                "oldest": waiting.iter().map(|d| d.submitted).min(),
            })
        })
        .collect())
}

pub fn jobs(c: &Call) -> Answer {
    let docs = c.server.spool.documents(&c.name("printer")?.to_string(), c.flag("done")?.unwrap_or(false)).map_err(fail)?;
    Ok(docs
        .iter()
        .map(|d| json!({"id": d.id, "name": d.name, "sender": d.sender, "submitted": d.submitted, "status": d.status.text(), "message": d.message, "pages": d.pages, "copies": d.copies.unwrap_or(1), "priority": d.options.priority.text()}))
        .collect())
}

/// The documents a call names by their printer: all it has that `pick` takes.
fn every(c: &Call, pick: impl Fn(&Document) -> bool) -> Result<Option<Vec<Document>>, Fault> {
    if c.params.get("printer").is_none() {
        return Ok(None);
    }
    let docs = c.server.spool.documents(&printer(c, "printer")?.name, true).map_err(fail)?;
    Ok(Some(docs.into_iter().filter(pick).collect()))
}

pub fn cancel(c: &Call) -> Answer {
    if let Some(docs) = every(c, |d| !d.status.is_final())? {
        for d in docs {
            c.server.spool.cancel(d.id).map_err(fail)?;
        }
        return Ok(Value::Null);
    }
    let d = document(c)?;
    if !c.server.spool.cancel(d.id).map_err(fail)? {
        return Err(refused(format!("Document {} cannot be canceled.", d.id)));
    }
    Ok(Value::Null)
}

pub fn job_delete(c: &Call) -> Answer {
    if let Some(docs) = every(c, |d| d.status.is_final())? {
        for d in docs {
            c.server.spool.delete(d.id).map_err(fail)?;
        }
        return Ok(Value::Null);
    }
    let d = document(c)?;
    if !c.server.spool.delete(d.id).map_err(fail)? {
        return Err(refused(format!("{} is still in the queue.", d.name)));
    }
    Ok(Value::Null)
}

pub fn job_priority(c: &Call) -> Answer {
    let d = document(c)?;
    let p = Priority::parse(c.text("priority")?).ok_or_else(|| bad("\"priority\" is SALow, Low, Normal, High or SAHigh"))?;
    if !c.server.spool.set_priority(d.id, p).map_err(fail)? {
        return Err(refused(format!("{} is no longer waiting.", d.name)));
    }
    Ok(Value::Null)
}

pub fn job_release(c: &Call) -> Answer {
    let d = document(c)?;
    match c.server.spool.release(d.id, c.text("password")?).map_err(fail)? {
        Release::Released => Ok(Value::Null),
        Release::WrongPassword => Err(refused(format!("Password incorrect. {} not released.", d.name))),
        Release::NotHeld => Err(refused(format!("{} is no longer held.", d.name))),
    }
}

/// A choice among the codes of a setting; None if it is left out.
fn choice<T>(c: &Call, key: &str, allowed: &str, parse: impl Fn(&str) -> Option<T>) -> Result<Option<T>, Fault> {
    match c.params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_str().and_then(parse).map(Some).ok_or_else(|| bad(format!("\"{key}\" is {allowed}"))),
    }
}

const SIZE: &str = "a size the printer takes: a name such as A4, or width x length in millimeters";

/// Take the settings a call names into `x`.
fn settings(c: &Call, p: &Printer, model: Model, x: &mut Settings) -> Result<(), Fault> {
    let size = |s: &str| Paper::parse(s).filter(|p| model.takes(p));
    // A paper of its own, or none for the document's.
    let own = |s: &str| if s.is_empty() { Some(None) } else { size(s).map(Some) };
    let sp = &c.server.spool;
    if let Some(v) = choice(c, "paper", SIZE, size)? {
        x.paper = v;
    }
    if let Some(v) = c.params.get("papers") {
        let papers = v.as_array().filter(|a| a.len() <= MAX_PAPERS).and_then(|a| a.iter().map(|v| v.as_str().and_then(size)).collect());
        x.papers = papers.ok_or_else(|| bad(format!("\"papers\" is a list of up to {MAX_PAPERS} sizes the printer takes")))?;
    }
    if let Some(v) = choice(c, "substitution", "a family the printer has", |s| sp.families(&p.name).into_iter().find(|f| f.eq_ignore_ascii_case(s)))? {
        x.substitution = v;
    }
    if let Some(v) = choice(c, "banner", "copy, set or none", Banner::parse)? {
        x.banner = v;
    }
    if let Some(v) = choice(c, "bannerDetail", "terse or verbose", Detail::parse)? {
        x.banner_detail = v;
    }
    let design = |s: &str| if s.is_empty() { Some(None) } else { sp.data_files(&p.name, Folder::BreakPages).into_iter().find(|f| f.name.eq_ignore_ascii_case(s)).map(|f| Some(f.name)) };
    if let Some(v) = choice(c, "bannerMaster", "a file of the BP folder, or empty", design)? {
        x.banner_master = v;
    }
    if let Some(v) = choice(c, "bannerPaper", SIZE, own)? {
        x.banner_paper = v;
    }
    if let Some(v) = choice(c, "errorPage", "terse, verbose or none", ErrorPage::parse)? {
        x.error_page = v;
    }
    if let Some(v) = choice(c, "errorPaper", SIZE, own)? {
        x.error_paper = v;
    }
    if let Some(v) = choice(c, "plex", "simplex, duplex or tumble", Plex::parse)? {
        x.plex = v;
    }
    let on_run = |s: &str| match s {
        "start" => Some(OnRun::Start),
        "wait" => Some(OnRun::Wait),
        _ => None,
    };
    if let Some(v) = choice(c, "onRun", "start or wait", on_run)? {
        x.on_run = v;
    }
    Ok(())
}

/// What a call asks of a printer's queuing or printing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    Start,
    Stop,
    StopNow,
}

impl Turn {
    fn parse(s: &str) -> Option<Turn> {
        match s {
            "start" => Some(Turn::Start),
            "stop" => Some(Turn::Stop),
            "stopNow" => Some(Turn::StopNow),
            _ => None,
        }
    }
}

/// Everything is checked before anything is changed.
pub fn printer_set(c: &Call) -> Answer {
    let p = printer(c, "name")?;
    let sp = &c.server.spool;
    let stopped = Switch::Stopped { by: c.token.name.clone(), reason: c.text_or("reason", "")?.to_string() };
    let queuing = choice(c, "queuing", "start or stop", |s| Turn::parse(s).filter(|t| *t != Turn::StopNow))?;
    let printing = choice(c, "printing", "start, stop or stopNow", Turn::parse)?;
    let model = choice(c, "model", "4045 or color", Model::parse)?;
    let power = choice(c, "power", "full or low", |s| match s {
        "full" => Some(Power::Full),
        "low" => Some(Power::Low),
        _ => None,
    })?;
    if power == Some(Power::Low) && p.power != Power::Low && sp.documents(&p.name, false).map_err(fail)?.iter().any(|d| d.status == Status::InProgress) {
        return Err(refused("A document is being printed; try again when it is done."));
    }
    let mut x = p.settings.clone();
    settings(c, &p, model.unwrap_or(p.model), &mut x)?;
    if let Some(m) = model {
        sp.set_model(&p.name, m).map_err(fail)?;
        let server = crate::chs::Name::parse(&c.server.name(), &crate::chs::Name::default());
        let _ = crate::xns::set_print_color(&c.server.chs, &crate::chs::Name::parse(&p.name, &server), m.has_color());
    }
    if x != p.settings {
        sp.change(&p.name, |now| *now = x).map_err(fail)?;
    }
    if let Some(power) = power {
        sp.set_power(&p.name, power).map_err(fail)?;
    }
    match queuing {
        None => {}
        Some(Turn::Start) => sp.set_queuing(&p.name, &Switch::Started).map_err(fail)?,
        Some(_) => sp.set_queuing(&p.name, &stopped).map_err(fail)?,
    }
    match printing {
        None => {}
        Some(Turn::Start) => sp.set_printing(&p.name, &Switch::Started).map_err(fail)?,
        Some(Turn::Stop) => sp.set_printing(&p.name, &stopped).map_err(fail)?,
        Some(Turn::StopNow) => sp.stop_printing_now(&p.name, stopped).map_err(fail)?,
    }
    Ok(Value::Null)
}

pub fn printer_rename(c: &Call) -> Answer {
    let p = printer(c, "name")?;
    if c.server.state(crate::catalog::Service::Print) == Some(crate::server::Run::Started) {
        return Err(refused("The Print Service must be stopped first."));
    }
    let new = c.name("newName")?.to_string();
    if new.eq_ignore_ascii_case(&p.name) {
        return Err(refused("The new name is the same as the current name."));
    }
    crate::exec::ps::rename(c.server, &p.name, &new).map_err(refused)?;
    Ok(Value::Null)
}

pub fn printer_directory(c: &Call) -> Answer {
    let p = printer(c, "name")?;
    let sp = &c.server.spool;
    let path = c.text_or("path", "")?;
    if path.is_empty() {
        sp.set_remote_directory(&p.name, None).map_err(fail)?;
        return Ok(Value::Null);
    }
    let user = c.text_or("user", "")?;
    let user = if user.is_empty() { String::new() } else { c.server.qualify(user) };
    let password = c.text_or("password", "")?;
    let had = sp.remote_directory(&p.name).map_err(fail)?.filter(|d| d.user.eq_ignore_ascii_case(&user));
    let kept = had.and_then(|d| d.key).filter(|_| password.is_empty());
    let key = match kept {
        None if !user.is_empty() => Some(crate::exec::remote::credentials(c.server, &user, password).map_err(refused)?),
        kept => kept,
    };
    let who = (!user.is_empty()).then(|| crate::exec::User { name: user.clone(), admin: false, key });
    match crate::exec::remote::resolve_for(c.server, who.as_ref(), path) {
        Ok(place) => place.finish(),
        Err(why) => return Err(refused(why.message())),
    }
    sp.set_remote_directory(&p.name, Some(&RemoteDirectory { path: path.to_string(), user, key })).map_err(fail)?;
    Ok(Value::Null)
}

pub fn printer_target(c: &Call) -> Answer {
    let p = printer(c, "name")?;
    let target = c.text_or("target", "")?;
    if target.is_empty() {
        c.server.spool.set_target(&p.name, None).map_err(fail)?;
        return Ok(json!({"reached": true}));
    }
    let reached = crate::exec::ps::make_target(c.server, &p.name, target, None).map_err(refused)?;
    Ok(json!({"reached": reached == crate::exec::ps::Reached::Yes}))
}

pub fn printer_diagnostic(c: &Call) -> Answer {
    printer(c, "name")?;
    if !crate::print::laser4045::interface_test() {
        return Err(refused("Interface test failed."));
    }
    Ok(Value::Null)
}

pub fn printer_add(c: &Call) -> Answer {
    let name = c.name("name")?.to_string();
    if !c.server.spool.add_printer(&name).map_err(fail)? {
        return Err(refused(format!("Printer {name} already exists.")));
    }
    c.server.refresh_services();
    Ok(Value::Null)
}

pub fn printer_delete(c: &Call) -> Answer {
    let p = printer(c, "name")?;
    c.server.spool.delete_printer(&p.name).map_err(fail)?;
    c.server.refresh_services();
    Ok(Value::Null)
}

pub fn statistics(c: &Call) -> Answer {
    let p = printer(c, "printer")?;
    let sp = &c.server.spool;
    let counts: Vec<Value> = Stat::ALL
        .into_iter()
        .chain([Stat::Pages])
        .map(|st| {
            let n = sp.stat(&p.name, st);
            json!({"name": st.text(), "sinceReset": n.since_reset, "sinceStart": n.since_boot, "total": n.total})
        })
        .collect();
    Ok(json!({"reset": sp.statistics_reset(&p.name), "counts": counts}))
}

pub fn statistics_reset(c: &Call) -> Answer {
    c.server.spool.reset_statistics(&printer(c, "printer")?.name).map_err(fail)?;
    Ok(Value::Null)
}

pub fn files(c: &Call) -> Answer {
    let p = printer(c, "printer")?;
    let folder = folder(c)?;
    let encrypted = |f| folder == Folder::Fonts && c.server.spool.is_encrypted(f);
    Ok(c.server.spool.data_files(&p.name, folder).iter().map(|f| json!({"name": f.name, "bytes": f.bytes, "created": f.created, "encrypted": encrypted(f)})).collect())
}

pub fn file_add(c: &Call) -> Answer {
    let p = printer(c, "printer")?;
    let data = payload(c, "data")?;
    let name = c.server.spool.add_data_file(&p.name, folder(c)?, c.text("name")?, &data).map_err(refused)?;
    Ok(json!({"name": name}))
}

pub fn file_delete(c: &Call) -> Answer {
    let p = printer(c, "printer")?;
    let name = c.text("name")?;
    if !c.server.spool.delete_data_file(&p.name, folder(c)?, name).map_err(fail)? {
        return Err(refused(format!("No file {name}.")));
    }
    Ok(Value::Null)
}

pub fn test_pattern(c: &Call) -> Answer {
    let p = printer(c, "printer")?;
    let name = c.text("name")?;
    let copies = c.number("copies")?.unwrap_or(1);
    let copies = u32::try_from(copies).ok().filter(|n| (1..=100).contains(n)).ok_or_else(|| bad("\"copies\" is from 1 to 100"))?;
    if c.server.spool.data_file(&p.name, Folder::TestPatterns, name).is_none() {
        return Err(refused(format!("No test pattern {name}.")));
    }
    Ok(json!({"id": c.server.spool.print_test_pattern(&p.name, name, copies).map_err(fail)?}))
}

/// print.document.pdf {id}: a printed document's PDF, base64.
pub fn document_pdf(c: &Call) -> Answer {
    let d = document(c)?;
    let data = std::fs::read(c.server.spool.history_file(&d)).map_err(|_| refused(format!("Document {} has no printed copy.", d.id)))?;
    if data.len() > MAX_PAYLOAD {
        return Err(refused(format!("The PDF is over {MAX_PAYLOAD} bytes.")));
    }
    Ok(json!({"id": d.id, "name": d.name, "pdf": base64(&data)}))
}

fn preview(answer: Result<Preview, NoPreview>) -> Answer {
    let p = answer.map_err(|e| refused(e.to_string()))?;
    Ok(json!({"page": p.page, "pages": p.pages, "png": base64(&p.png)}))
}

/// The page asked for, counted from 1; the first when none is.
fn page(c: &Call) -> Result<usize, Fault> {
    let n = c.number("page")?.unwrap_or(1);
    usize::try_from(n).ok().filter(|n| *n > 0).ok_or_else(|| bad("\"page\" counts from 1"))
}

pub fn document_preview(c: &Call) -> Answer {
    preview(c.server.spool.preview_document(&document(c)?, page(c)?))
}

pub fn file_preview(c: &Call) -> Answer {
    /// The sides a font's sheet may have, in points.
    const SIDES: std::ops::RangeInclusive<u64> = 72..=1440;
    let side = |key: &str, letter: u64| c.number(key)?.map_or(Ok(letter), |n| if SIDES.contains(&n) { Ok(n) } else { Err(bad(format!("\"{key}\" is from {} to {}", SIDES.start(), SIDES.end()))) });
    let sheet = (side("width", 612)? as f64, side("height", 792)? as f64);
    let p = printer(c, "printer")?;
    preview(c.server.spool.preview_file(&p.name, folder(c)?, c.text("name")?, page(c)?, sheet))
}
