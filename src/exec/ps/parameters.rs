//! How a printer is set to print: Set Parameters and Set Banner as
//! Services 10 has them, and SDS 14's Change Interpress Parameters
//! (`PSExecChangeIPParms`) and Service Profile (`PSExecSvcProfileImpl`).

use super::{changed, problem, select_printer, Outcome, Session, Stop};
use crate::exec::remote::{credentials, resolve_for, Unreached};
use crate::exec::{Echo, User};
use crate::print::spooler::{Banner, Detail, ErrorPage, Folder, Model, OnRun, Plex, Printer, RemoteDirectory, Settings, MAX_PAPERS};
use crate::print::Paper;

/// Set Default Substitution Font (Services 11.0 `PSExecCImpl` entry 15),
/// from the printer's own faces.  Only when printing is stopped.
pub fn set_substitution(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    if p.printing.is_started() {
        return s.say("Please Stop Printing to Set Default Substitution Font and Start Printing when done.").map_err(Stop::from);
    }
    let faces = s.server.spool.families(&p.name);
    let texts: Vec<&str> = faces.iter().map(String::as_str).collect();
    let now = faces.iter().position(|f| f.eq_ignore_ascii_case(&p.settings.substitution));
    let face = faces[s.choose_default("Select default substitution font", &texts, now)?].clone();
    changed(s, &p, &format!("Default substitution font = {face}"), |x| x.substitution = face.clone())
}

pub fn set_banner(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    choose_banner(s, &p)
}

/// The banner sheet option (`PSExecCImpl` entries 2, 3, 11, 12 and 14).
fn choose_banner(s: &mut Session, p: &Printer) -> Outcome {
    let now = Banner::ALL.iter().position(|b| *b == p.settings.banner);
    let banner = Banner::ALL[s.choose_default("Select banner sheet option", &Banner::ALL.map(Banner::text), now)?];
    changed(s, p, &format!("    Banner = {}", banner.text()), |x| x.banner = banner)
}

/// The paper handling parameters, a menu shown until Exit.
pub fn set_parameters(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    loop {
        let Some(now) = s.server.spool.printer(&p.name).ok().flatten() else { return Ok(()) };
        let set = &now.settings;
        let others: Vec<String> = set.papers.iter().map(Paper::text).collect();
        let items = vec![
            format!("Paper size ({})", set.paper.text()),
            format!("Banner ({})", set.banner.text()),
            format!("Printer ({})", now.model.text()),
            format!("Other papers ({})", if others.is_empty() { "None".to_string() } else { others.join("; ") }),
            format!("Plex ({})", set.plex.text()),
            "Exit".to_string(),
        ];
        match s.choose("Select parameter", &items)? {
            Some(0) => {
                let paper = choose_paper(s, "Select paper size", now.model, set.paper)?;
                changed(s, &now, "", |x| x.paper = paper)?;
            }
            Some(1) => choose_banner(s, &now)?,
            Some(2) => choose_model(s, &now)?,
            Some(3) => choose_papers(s, &now)?,
            Some(4) => {
                let texts = Plex::ALL.map(Plex::text);
                let plex = Plex::ALL[s.choose_default("Plex", &texts, Plex::ALL.iter().position(|x| *x == set.plex))?];
                changed(s, &now, "", |x| x.plex = plex)?;
            }
            _ => return Ok(()),
        }
    }
}

/// One of the papers the printer takes, or one of its own size.
fn choose_paper(s: &mut Session, title: &str, model: Model, now: Paper) -> Result<Paper, Stop> {
    let papers = model.papers();
    let mut items: Vec<&str> = papers.iter().map(|p| p.name).collect();
    items.push("Other");
    let at = papers.iter().position(|p| *p == now).unwrap_or(papers.len());
    let i = s.choose_default(title, &items, Some(at))?;
    if let Some(p) = papers.get(i) {
        return Ok(*p);
    }
    let inches = s.choose_default("Units", &["millimeters", "inches"], Some(0))? == 1;
    loop {
        let mut side = |prompt| {
            s.ask_until(prompt, "", |t| match t.trim().parse::<f32>() {
                Ok(n) if n > 0.0 => Ok(if inches { n * 25.4 } else { n }),
                _ => Err("Type a number."),
            })
        };
        let (w, h) = (side("Width")?, side("Length")?);
        match Paper::other(w, h).filter(|p| model.takes(p)) {
            Some(p) => return Ok(p),
            None => s.say("The printer does not take that size.")?,
        }
    }
}

fn choose_papers(s: &mut Session, p: &Printer) -> Outcome {
    let all: Vec<Paper> = p.model.papers().into_iter().filter(|x| *x != p.settings.paper).collect();
    let items: Vec<String> = all.iter().map(Paper::text).collect();
    let picked = s.choose_many_as("Other papers:", &items)?;
    if picked.len() > MAX_PAPERS {
        return s.say(&format!("A printer holds no more than {MAX_PAPERS} other papers.")).map_err(Stop::from);
    }
    changed(s, p, "", |x| x.papers = picked.iter().map(|&i| all[i]).collect())
}

/// The printer the Print Service prints on (Drongo's: Services chose
/// it at installation).  A color printer's Clearinghouse entry says
/// it has color, so GlobalView offers color printing on it.
fn choose_model(s: &mut Session, p: &Printer) -> Outcome {
    let items: Vec<String> = Model::ALL.iter().map(|m| m.text().to_string()).collect();
    let Some(i) = s.choose("Select printer", &items)? else { return Ok(()) };
    let m = Model::ALL[i];
    if let Err(e) = s.server.set_printer_model(&p.name, m) {
        return problem(s, e);
    }
    s.say(&format!("Printer: {}", m.text())).map_err(Stop::from)
}

/// A yes or no as two choices, the first yes.
fn either(s: &mut Session, title: &str, choices: [&str; 2], first: bool) -> Result<bool, Stop> {
    Ok(s.choose_default(title, &choices, Some(usize::from(!first)))? == 0)
}

fn choose_detail(s: &mut Session, title: &str, now: Detail) -> Result<Detail, Stop> {
    Ok(if either(s, title, Detail::ALL.map(Detail::text), now == Detail::Terse)? { Detail::Terse } else { Detail::Verbose })
}

/// A paper for a page of its own; None prints it on the document's.
fn choose_own_paper(s: &mut Session, title: &str, model: Model, now: Option<Paper>) -> Result<Option<Paper>, Stop> {
    if either(s, title, ["As the document", "A paper of its own"], now.is_none())? {
        return Ok(None);
    }
    choose_paper(s, "Medium", model, now.unwrap_or(Paper::LETTER)).map(Some)
}

/// Change Interpress Parameters: every setting in SDS 14's order, the
/// present one offered.  A directory that cannot be used is left as it
/// was, and the rest is changed.
pub fn change_interpress(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let mut x: Settings = p.settings.clone();
    let faces = s.server.spool.families(&p.name);
    let texts: Vec<&str> = faces.iter().map(String::as_str).collect();
    x.substitution = faces[s.choose_default("Substitution Font", &texts, faces.iter().position(|f| f.eq_ignore_ascii_case(&x.substitution)))?].clone();
    x.paper = choose_paper(s, "Substitution Medium", p.model, x.paper)?;
    if either(s, "Break Page", ["Printed", "Suppressed"], x.banner != Banner::Suppressed)? {
        x.banner = if either(s, "Break Page", ["Per Job", "Per Copy"], x.banner != Banner::EveryCopy)? { Banner::EverySet } else { Banner::EveryCopy };
        x.banner_detail = choose_detail(s, "Break Page", x.banner_detail)?;
        x.banner_paper = choose_own_paper(s, "Break Page Medium", p.model, x.banner_paper)?;
        let designs: Vec<String> = s.server.spool.data_files(&p.name, Folder::BreakPages).into_iter().map(|f| f.name).collect();
        if designs.is_empty() {
            x.banner_master = None;
        } else {
            let items: Vec<&str> = std::iter::once("None").chain(designs.iter().map(String::as_str)).collect();
            let now = x.banner_master.as_ref().and_then(|m| designs.iter().position(|d| d.eq_ignore_ascii_case(m))).map_or(0, |i| i + 1);
            x.banner_master = s.choose_default("Break Page Master", &items, Some(now))?.checked_sub(1).map(|i| designs[i].clone());
        }
    } else {
        x.banner = Banner::Suppressed;
    }
    if either(s, "Error Page", ["Printed", "Suppressed"], x.error_page != ErrorPage::Suppressed)? {
        let now = if let ErrorPage::Printed(d) = x.error_page { d } else { Detail::Verbose };
        x.error_page = ErrorPage::Printed(choose_detail(s, "Error Page", now)?);
        x.error_paper = choose_own_paper(s, "Error Page Medium", p.model, x.error_paper)?;
    } else {
        x.error_page = ErrorPage::Suppressed;
    }
    let had = s.server.spool.remote_directory(&p.name).ok().flatten();
    let directory = if either(s, "Printer Data Directory", ["Local Only", "Remote Alternate"], had.is_none())? {
        Some(None)
    } else {
        match ask_directory(s, had)? {
            Some(d) if valid(s, &d)? => Some(Some(d)),
            _ => None,
        }
    };
    if let Some(d) = directory {
        if let Err(e) = s.server.spool.set_remote_directory(&p.name, d.as_ref()) {
            return problem(s, e);
        }
    }
    changed(s, &p, "Interpress parameters changed.", |now| *now = x.clone())
}

/// The directory typed; None, and the reason said, if there are no
/// credentials for it.
fn ask_directory(s: &mut Session, had: Option<RemoteDirectory>) -> Result<Option<RemoteDirectory>, Stop> {
    let path = s.ask_needed("Remote Alternate Directory", had.as_ref().map_or("", |d| &d.path))?;
    s.say("Credentials used for remote filing operations")?;
    let user = s.ask_default("Name", had.as_ref().map_or("", |d| &d.user))?;
    if user.is_empty() {
        return Ok(Some(RemoteDirectory { path, user, key: None }));
    }
    let user = s.server.qualify(&user);
    let password = s.ask_with("Password", Echo::Hidden)?;
    // Nothing typed keeps the same user's password.
    let kept = had.filter(|d| password.is_empty() && d.user.eq_ignore_ascii_case(&user)).and_then(|d| d.key);
    let key = match kept {
        Some(k) => k,
        None => match credentials(&s.server, &user, &password) {
            Ok(k) => k,
            Err(why) => {
                s.say(why)?;
                return Ok(None);
            }
        },
    };
    Ok(Some(RemoteDirectory { path, user, key: Some(key) }))
}

/// Whether the directory can be reached, saying what came of it.
fn valid(s: &mut Session, d: &RemoteDirectory) -> Result<bool, Stop> {
    s.term.put(&format!("Validating remote directory: {}...", d.path))?;
    let user = (!d.user.is_empty()).then(|| User { name: d.user.clone(), admin: false, key: d.key });
    let r = resolve_for(&s.server, user.as_ref(), &d.path);
    let ok = r.is_ok();
    s.say(match r {
        Ok(place) => {
            place.finish();
            "directory valid."
        }
        Err(Unreached::NotFound) => "this directory is not found.",
        Err(Unreached::NotADirectory) => "this is not a directory.",
        Err(Unreached::Filing(f)) => f.message(),
        Err(_) => "unable to connect to this directory.",
    })?;
    Ok(ok)
}

pub fn change_profile(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let start = s.confirm_default("Start Service After Running?", p.settings.on_run == OnRun::Start)?;
    let on_run = if start { OnRun::Start } else { OnRun::Wait };
    changed(s, &p, on_run_text(on_run), |x| x.on_run = on_run)
}

fn on_run_text(o: OnRun) -> &'static str {
    match o {
        OnRun::Start => "The service will start after running.",
        OnRun::Wait => "The service will not start after running.",
    }
}

pub fn show_profile(s: &mut Session) -> Outcome {
    let Some(p) = select_printer(s)? else { return Ok(()) };
    let x = &p.settings;
    let own = |p: &Option<Paper>| p.map_or(String::new(), |p| format!(", {}", p.text()));
    let banner = match x.banner {
        Banner::Suppressed => "Suppressed".to_string(),
        b => format!("Printed, {}, {}{}{}", if b == Banner::EveryCopy { "Per Copy" } else { "Per Job" }, x.banner_detail.text(), own(&x.banner_paper), x.banner_master.as_ref().map_or(String::new(), |m| format!(", {m}"))),
    };
    let errors = match x.error_page {
        ErrorPage::Suppressed => "Suppressed".to_string(),
        ErrorPage::Printed(d) => format!("Printed, {}{}", d.text(), own(&x.error_paper)),
    };
    let directory = s.server.spool.remote_directory(&p.name).ok().flatten().map_or_else(|| "Local Only".to_string(), |d| format!("Remote Alternate, {}", d.path));
    let papers: Vec<String> = p.papers().iter().map(Paper::text).collect();
    let text = format!(
        "Print Service: {}\n{}\nInterpress Property Settings:\nSubstitution Font = {}\nSubstitution Medium = {}\nMedium = {}\nPlex = {}\nBreak Page = {banner}\nError Page = {errors}\nPrinter Data Directory = {directory}\n",
        p.name.split(':').next().unwrap_or(""),
        on_run_text(x.on_run),
        x.substitution,
        x.paper.text(),
        papers.join("; "),
        x.plex.text(),
    );
    s.term.put(&text).map_err(Stop::from)
}
