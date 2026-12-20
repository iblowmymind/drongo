//! The Remote Batch Service context (RBS), with the prompts and screens
//! of the Services Maintenance Guide and Installation and Setup Guide
//! (May 1988, chapter 13).  No RBS code survives to check against.
//! Drongo adds one question to Add/Change Port: where the line is
//! (`Enter line address (host:port):`), since its RS-232-C port is a TCP
//! connection.

use super::{format, Access, Command, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{property, Name};
use crate::rbs::{self, Bid, Device, Duplex, FileType, Interp, Interpretation, LineUsage, Partner, Peer, Port, Speed, Spooler, StationType};
use crate::server::Run;

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::RemoteBatch), access, when, run }
}

fn started(s: &Session) -> bool {
    s.server.state(Service::RemoteBatch) == Some(Run::Started)
}

fn has_partner(s: &Session) -> bool {
    started(s) && !s.server.rbs.partners().is_empty()
}

fn has_port(s: &Session) -> bool {
    started(s) && s.server.rbs.port().is_some()
}

fn no_port(s: &Session) -> bool {
    started(s) && s.server.rbs.port().is_none()
}

pub static COMMANDS: &[Command] = &[
    cmd("Add Partner", Access::Enabled, started, add_partner),
    cmd("Add Port", Access::Enabled, no_port, add_port),
    cmd("Change Partner", Access::Enabled, has_partner, change_partner),
    cmd("Change Port", Access::Enabled, has_port, change_port),
    cmd("Delete Partner", Access::Enabled, has_partner, delete_partner),
    cmd("Delete Port", Access::Enabled, has_port, delete_port),
    cmd("List Contents", Access::LoggedOn, has_partner, list_contents),
    cmd("Rename Service", Access::Enabled, started, rename_service),
    cmd("Set Interpretation", Access::Enabled, has_partner, set_interpretation),
    cmd("Show Interpretation", Access::LoggedOn, has_partner, show_interpretation),
    cmd("Show Partner", Access::LoggedOn, has_partner, show_partner),
    cmd("Show Port", Access::Anyone, has_port, show_port),
    cmd("Show Statistics", Access::LoggedOn, started, show_statistics),
];

fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

fn done(s: &mut Session) -> Outcome {
    say(s, "RBS: ... Done")
}

/// A line, RETURN keeping `cur`.
fn text(s: &mut Session, prompt: &str, cur: &str) -> Result<String, Stop> {
    Ok(s.ask_default(prompt, cur)?.trim().to_string())
}

/// A line that must not be empty.
fn needed(s: &mut Session, prompt: &str, cur: &str) -> Result<String, Stop> {
    loop {
        let t = text(s, prompt, cur)?;
        if !t.is_empty() {
            return Ok(t);
        }
    }
}

fn number(s: &mut Session, prompt: &str, lo: u32, hi: u32, cur: Option<u32>) -> Result<u32, Stop> {
    let d = cur.map(|n| n.to_string()).unwrap_or_default();
    loop {
        match text(s, prompt, &d)?.parse::<u32>() {
            Ok(n) if (lo..=hi).contains(&n) => return Ok(n),
            _ => s.say("Please try again.")?,
        }
    }
}

/// `question (Y/N):`, RETURN keeping `cur`.
fn yes(s: &mut Session, question: &str, cur: Option<bool>) -> Result<bool, Stop> {
    let d = match cur {
        Some(true) => "Y",
        Some(false) => "N",
        None => "",
    };
    loop {
        match text(s, &format!("{question} (Y/N)"), d)?.to_ascii_lowercase().as_str() {
            "y" | "yes" => return Ok(true),
            "n" | "no" => return Ok(false),
            _ => {}
        }
    }
}

/// A numbered menu, RETURN keeping `cur` (an index).
fn menu(s: &mut Session, title: &str, labels: &[&str], cur: Option<usize>) -> Result<usize, Stop> {
    let items: Vec<String> = labels.iter().map(|l| (*l).to_string()).collect();
    loop {
        match s.choose(title, &items)? {
            Some(i) => return Ok(i),
            None => {
                if let Some(c) = cur {
                    return Ok(c);
                }
            }
        }
    }
}

fn time(s: &mut Session, prompt: &str, cur: Option<u16>) -> Result<u16, Stop> {
    let d = cur.map(|t| format!("{:02}:{:02}", t / 60, t % 60)).unwrap_or_default();
    loop {
        if let Some(t) = rbs::parse_time(&text(s, prompt, &d)?) {
            return Ok(t);
        }
        s.say("Please try again.")?;
    }
}

fn interp(s: &mut Session, title: &str, cur: Option<Interp>) -> Result<Interp, Stop> {
    let i = menu(s, title, Interp::LABELS, cur.map(Interp::index))?;
    Ok(Interp::at(i).unwrap_or_default())
}

/// The interpretation questions (Add/Change Partner and Set
/// Interpretation ask the same).
fn ask_interpretation(s: &mut Session, cur: Option<&Interpretation>) -> Result<Interpretation, Stop> {
    let default = interp(s, "Select default interpretation of data received", cur.map(|c| c.default))?;
    let mut file_type = cur.map_or(FileType::Unspecified, |c| c.file_type);
    if default == Interp::Uninterpreted {
        let c = cur.map(|c| match c.file_type {
            FileType::Text => 0,
            FileType::Unspecified => 1,
            FileType::User(_) => 2,
        });
        file_type = match menu(s, "Select File Type for file received", &["Text (tText)", "Unspecified (tUnspecified)", "User defined (numeric value)"], c)? {
            0 => FileType::Text,
            1 => FileType::Unspecified,
            _ => {
                let was = match file_type {
                    FileType::User(n) => Some(n),
                    _ => None,
                };
                FileType::User(number(s, "Enter Numeric value for fileType:(0 .. 2147483647)", 0, 2_147_483_647, was)?)
            }
        };
    }
    let dcn = if yes(s, "Expect component selection code (DCn) to precede data received?", cur.map(|c| c.dcn.is_some()))? {
        let was = cur.and_then(|c| c.dcn);
        let print = interp(s, "Select interpretation of print (DC1) data", was.map(|d| d.0))?;
        let punch = interp(s, "Select interpretation of punch (DC2) data", was.map(|d| d.1))?;
        Some((print, punch))
    } else {
        None
    };
    let etx = yes(s, "Allow to insert ETX at end of each sending file?", cur.map(|c| c.etx))?;
    Ok(Interpretation { default, file_type, dcn, etx })
}

/// Add Partner's and Change Partner's questions, from `base`; `change`
/// keeps what RETURN skips.
fn ask_partner(s: &mut Session, base: &Partner, change: bool) -> Result<Partner, Stop> {
    let k = |b: bool| change.then_some(b);
    let mut p = base.clone();
    loop {
        let name = needed(s, "Enter name of communication partner", &base.name)?;
        let taken = s.server.rbs.partner(&name).is_some_and(|o| !(change && o.name.eq_ignore_ascii_case(&base.name)));
        if taken {
            s.say("Failed: a communication partner by that name already exists.")?;
            continue;
        }
        p.name = name;
        break;
    }
    p.description = text(s, "Enter descriptive comment", &base.description)?;
    p.file_service = needed(s, "Enter name of file service", &base.file_service)?;
    p.submission = needed(s, "Enter name of file drawer for job submission", &base.submission)?;
    p.check = number(s, "Enter minutes between checks of job submission file drawer (1 .. 59)", 1, 59, change.then_some(u32::from(base.check)))? as u8;
    p.output = needed(s, "Enter name of file drawer for output retrieval", &base.output)?;
    p.usage = LineUsage::at(menu(s, "Select line usage", LineUsage::LABELS, k(true).map(|_| base.usage.index()))?).unwrap_or_default();
    p.hours = if yes(s, "Restrict hours of operation?", k(base.hours.is_some()))? {
        let a = time(s, "Enter time of day when service begins operation (hh:mm)", base.hours.map(|h| h.0))?;
        let b = time(s, "Enter time of day when service ends operation (hh:mm)", base.hours.map(|h| h.1))?;
        Some((a, b))
    } else {
        None
    };
    let dialing = p.usage != LineUsage::Dedicated;
    if dialing {
        let jobs = number(s, "Re-create connection when how many jobs are waiting (1 .. 32767)", 1, 32767, k(true).map(|_| u32::from(base.recreate.0)))?;
        let minutes = number(s, "Re-create connection after how many minutes (1 .. 59)", 1, 59, k(true).map(|_| u32::from(base.recreate.1)))?;
        p.recreate = (jobs as u16, minutes as u8);
    }
    let question = if change { "Terminate connection if inactive for specified duration?" } else { "Terminate connection if inactive for specified period?" };
    p.inactivity = if yes(s, question, k(base.inactivity.is_some()))? {
        Some(number(s, "Enter number of seconds of inactivity (15-32767)", 15, 32767, base.inactivity.map(u32::from))? as u16)
    } else {
        None
    };
    if p.usage == LineUsage::AutomaticDialing {
        loop {
            let phone = needed(s, "Enter phone number to dial", &base.phone)?;
            if crate::rbs::run::dial_address(&phone).is_some() {
                p.phone = phone;
                break;
            }
            // Drongo dials TCP: a number is host:port, or Hercules'
            // ip*ip*ip*ip*port.
            s.say("Please give the number as host:port or ip*ip*ip*ip*port.")?;
        }
    }
    p.ids = if dialing && yes(s, "Specify terminal and user security identification?", k(base.ids.is_some()))? {
        let (t0, u0) = base.ids.clone().unwrap_or_default();
        let t = text(s, "Enter terminal identification", &t0)?;
        let u = text(s, "Enter user security identification", &u0)?;
        Some((t, u))
    } else if dialing {
        None
    } else {
        base.ids.clone()
    };
    p.station = StationType::at(menu(s, "Select station type", StationType::LABELS, k(true).map(|_| base.station.index()))?).unwrap_or_default();
    p.device = Device::at(menu(s, "Select device being emulated", Device::LABELS, k(true).map(|_| base.device.index()))?).unwrap_or_default();
    p.peer = Peer::at(menu(s, "Select device with which we are communicating", Peer::LABELS, k(true).map(|_| base.peer.index()))?).unwrap_or_default();
    if p.peer == Peer::Mainframe {
        p.spooler = Spooler::at(menu(s, "Select mainframe spooling program", Spooler::LABELS, k(true).map(|_| base.spooler.index()))?).unwrap_or_default();
        p.signon = if yes(s, "Send SIGNON and SIGNOFF?", k(base.signon.is_some()))? {
            let (on0, off0) = base.signon.clone().unwrap_or_default();
            let on = text(s, "Enter SIGNON statement", &on0)?;
            let off = text(s, "Enter SIGNOFF statement", &off0)?;
            Some((on, off))
        } else {
            None
        };
        p.bid = Bid::at(menu(s, "Select initial bid response", Bid::LABELS, k(true).map(|_| base.bid.index()))?).unwrap_or_default();
    } else {
        p.signon = None;
    }
    p.block = if p.device == Device::D2770 && p.peer == Peer::Mainframe {
        let sizes = [128u16, 256, 512];
        let cur = sizes.iter().position(|&b| b == base.block);
        sizes[menu(s, "Select maximum block size", &["128", "256", "512"], if change { cur } else { None })?]
    } else {
        p.device.block()
    };
    p.interpretation = ask_interpretation(s, change.then_some(&base.interpretation))?;
    p.default_option = yes(s, "Default partner option?", k(base.default_option))?;
    p.modified = crate::store::now_unix();
    Ok(p)
}

/// Which partner (only one: that one).
fn which(s: &mut Session) -> Result<Option<Partner>, Stop> {
    let v = s.server.rbs.partners();
    if v.len() == 1 {
        return Ok(v.into_iter().next());
    }
    let names: Vec<String> = v.iter().map(|p| p.name.clone()).collect();
    let i = s.choose("More than one communication partner exists. Select one of them.", &names)?;
    Ok(i.and_then(|i| v.into_iter().nth(i)))
}

fn add_partner(s: &mut Session) -> Outcome {
    let existing = s.server.rbs.partners();
    let base = if !existing.is_empty() && s.confirm("Use existing partners to supply default values?")? {
        let mut b = which(s)?.unwrap_or_default();
        b.default_option = false;
        b
    } else {
        Partner::default()
    };
    // Defaults from another partner are offered as typed answers.
    let p = ask_partner(s, &base, !base.name.is_empty())?;
    if let Err(e) = s.server.rbs.put_partner(None, &p) {
        return say(s, &format!("RBS: Failed: {e}"));
    }
    done(s)
}

fn change_partner(s: &mut Session) -> Outcome {
    let Some(base) = which(s)? else { return Ok(()) };
    let p = ask_partner(s, &base, true)?;
    if let Err(e) = s.server.rbs.put_partner(Some(&base.name), &p) {
        return say(s, &format!("RBS: Failed: {e}"));
    }
    done(s)
}

fn delete_partner(s: &mut Session) -> Outcome {
    let Some(p) = which(s)? else { return Ok(()) };
    if let Err(e) = s.server.rbs.delete_partner(&p.name) {
        return say(s, &format!("RBS: Failed: {e}"));
    }
    done(s)
}

fn ask_port(s: &mut Session, base: Option<&Port>) -> Result<Port, Stop> {
    let b = base.cloned().unwrap_or_default();
    let change = base.is_some();
    let k = |x: usize| change.then_some(x);
    let name = needed(s, "Enter RS-232-C port name", &b.name)?;
    let description = text(s, "Description", &b.description)?;
    let duplex = Duplex::at(menu(s, "The equipment connected to this port is", Duplex::LABELS, k(b.duplex.index()))?).unwrap_or_default();
    let autodialer = yes(s, "Does this equipment have autodialer hardware", change.then_some(b.autodialer))?;
    let speed = Speed::at(menu(s, "Select line speed", Speed::LABELS, k(b.speed.index()))?).unwrap_or_default();
    let autostart = yes(s, "Should this line be autostarted", change.then_some(b.autostart))?;
    let address = loop {
        let a = needed(s, "Enter line address (host:port)", &b.address)?;
        if crate::rbs::run::dial_address(&a).is_some() {
            break a;
        }
        s.say("Please try again.")?;
    };
    Ok(Port { name, description, duplex, autodialer, speed, autostart, address })
}

fn add_port(s: &mut Session) -> Outcome {
    let p = ask_port(s, None)?;
    if p.autostart && autostarted_elsewhere(s, &p.name) {
        return say(s, "Failed: another service is auto-starting local RS232C port. New entry not added to profile file (but old entry was deleted).");
    }
    if let Err(e) = s.server.rbs.set_port(Some(&p)) {
        return say(s, &format!("RBS: Failed: {e}"));
    }
    done(s)
}

/// Whether the External Communication Service has a port of that name
/// (its ports are always started with it), or the 850/860 Gateway
/// Service holds the local port.
fn autostarted_elsewhere(s: &Session, name: &str) -> bool {
    s.server.ecs.port(name).ok().flatten().is_some() || s.server.gws.config().is_some()
}

fn change_port(s: &mut Session) -> Outcome {
    let cur = s.server.rbs.port();
    let p = ask_port(s, cur.as_ref())?;
    if p.autostart && autostarted_elsewhere(s, &p.name) {
        let _ = s.server.rbs.set_port(None);
        return say(s, "Failed: another service is auto-starting local RS232C port. New entry not added to profile file (but old entry was deleted).");
    }
    if let Err(e) = s.server.rbs.set_port(Some(&p)) {
        return say(s, &format!("RBS: Failed: {e}"));
    }
    done(s)
}

fn delete_port(s: &mut Session) -> Outcome {
    if let Err(e) = s.server.rbs.set_port(None) {
        return say(s, &format!("RBS: Failed: {e}"));
    }
    done(s)
}

fn show_port(s: &mut Session) -> Outcome {
    let Some(p) = s.server.rbs.port() else { return Ok(()) };
    let text = format!(
        "Name: {}\n    Description: {}\n          Port use: RBS, Autostarted: {}.\n          Port duplex: {}, Line speed: {}.\n          Autodialer: {}\n          Line address: {}\n",
        p.name,
        p.description,
        if p.autostart { "Yes" } else { "No" },
        p.duplex.label(),
        p.speed.label(),
        if p.autodialer { "RS366" } else { "None" },
        p.address
    );
    s.term.put(&text).map_err(Stop::from)?;
    done(s)
}

/// The words Show Partner and the start use for the partner's device.
fn peer_words(p: &Partner, ibm: bool) -> &'static str {
    match (p.peer, ibm) {
        (Peer::Mainframe, true) => "IBM mainframe",
        (Peer::Mainframe, false) => "mainframe",
        (Peer::WordProcessor, _) => "word processor",
        (Peer::Ibm5520, _) => "IBM 5520 Processor",
    }
}

/// Show Partner's screen.
pub fn partner_text(p: &Partner, enabled: bool) -> String {
    let mut t = format!("Communication Partner: {}\n", p.name);
    t.push_str(&format!("Created/Modified: {}\n", format::local_date(p.modified)));
    t.push_str(&format!("Description: {}\n", p.description));
    t.push_str(&format!("File service: {}\n", p.file_service));
    t.push_str(&format!("      File drawer for job submission: {}\n", p.submission));
    t.push_str(&format!("           Check for new job submissions every {} minutes.\n", p.check));
    t.push_str(&format!("      File drawer for output retrieval: {}\n", p.output));
    match p.hours {
        Some((a, b)) => {
            t.push_str("Service operates only during certain hours.\n");
            t.push_str(&format!("      Start time: {}.             End time: {}.\n", rbs::show_time(a), rbs::show_time(b)));
        }
        None => t.push_str("Service operates at all hours.\n"),
    }
    t.push_str(&format!("Communicating with {} in {} mode.\n", peer_words(p, false), p.device.label()));
    let bid = if p.peer == Peer::Mainframe { format!("          Initial bid response: {}", p.bid.label()) } else { String::new() };
    t.push_str(&format!("      Station type: {}{bid}\n", p.station.label()));
    match p.usage {
        LineUsage::AutomaticDialing => t.push_str(&format!("Line usage: automatic dialing Phone number: {}.\n", p.phone)),
        u => t.push_str(&format!("Line usage: {}.\n", u.label())),
    }
    let dialing = p.usage != LineUsage::Dedicated;
    if dialing || p.inactivity.is_some() {
        t.push_str("      Communication connection will be ...\n");
        if dialing {
            t.push_str(&format!("           created if at least {} jobs are waiting to be transmitted.\n", p.recreate.0));
            t.push_str(&format!("           created every {} minutes to receive data\n", p.recreate.1));
        }
        if let Some(n) = p.inactivity {
            t.push_str(&format!("           terminated by service if it is inactive for {n} seconds.\n"));
        }
    }
    if let Some((tid, usid)) = &p.ids {
        t.push_str(&format!("     Terminal identification: {tid} Security identification: {usid}.\n"));
    }
    t.push_str("Language of communication partner: English (US).\n");
    if p.peer == Peer::Mainframe {
        t.push_str(&format!("Mainframe spooling program: {}.\n", p.spooler.label()));
        if let Some((on, off)) = &p.signon {
            t.push_str("Send SIGNON and SIGNOFF.\n");
            if enabled {
                t.push_str(&format!("      SIGNON statement: {on}\n"));
            } else {
                t.push_str("      Only server administrators allowed to see SIGNON statement\n");
            }
            t.push_str(&format!("      SIGNOFF statement: {off}\n"));
        }
    }
    t.push_str(&interpretation_text(&p.interpretation));
    t.push_str(&format!("Default partner option: {}\n", if p.default_option { "YES" } else { "NO" }));
    t
}

fn interpretation_text(i: &Interpretation) -> String {
    let mut t = format!("Default interpretation of data received: {}\n", i.default.label());
    if i.default == Interp::Uninterpreted {
        t.push_str(&format!("File Type for files received: {}\n", i.file_type.code()));
    }
    if let Some((a, b)) = i.dcn {
        t.push_str(&format!("Interpretation of print (DC1) data: {}\n", a.label()));
        t.push_str(&format!("Interpretation of punch (DC2) data: {}\n", b.label()));
    }
    t.push_str(&format!("Allow to insert ETX at end of each sending file: {}\n", if i.etx { "YES" } else { "NO" }));
    t
}

fn show_partner(s: &mut Session) -> Outcome {
    let enabled = matches!(s.logon, super::Logon::Enabled(_));
    let list = if s.confirm("Current partner?")? { s.server.rbs.current().into_iter().collect() } else { s.server.rbs.partners() };
    for p in list {
        let t = partner_text(&p, enabled);
        s.term.put(&t).map_err(Stop::from)?;
    }
    done(s)
}

fn set_interpretation(s: &mut Session) -> Outcome {
    let cur = s.server.rbs.interpretation();
    let i = ask_interpretation(s, cur.as_ref())?;
    s.server.rbs.set_interpretation(Some(i));
    done(s)
}

fn show_interpretation(s: &mut Session) -> Outcome {
    let i = s.server.rbs.interpretation().or_else(|| s.server.rbs.partners().into_iter().next().map(|p| p.interpretation)).unwrap_or_default();
    s.term.put(&interpretation_text(&i)).map_err(Stop::from)?;
    done(s)
}

/// A file's type as List Contents names it.
fn type_name(e: &crate::exec::remote::Entry) -> String {
    use crate::xns::filing::attributes::{T_TEXT, T_UNSPECIFIED};
    match e.file_type {
        _ if e.is_dir => "8010 folder".into(),
        4353 => "8010 document".into(),
        4361 => "Interpress".into(),
        T_TEXT => "text".into(),
        T_UNSPECIFIED => "unspecified".into(),
        n => n.to_string(),
    }
}

fn list_contents(s: &mut Session) -> Outcome {
    let Some(p) = s.server.rbs.current().or_else(|| s.server.rbs.partners().into_iter().next()) else { return Ok(()) };
    let items = ["job submission file drawer", "output retrieval file drawer", "job submission error folder"];
    let i = menu(s, "Select file drawer or folder to be listed", &items, None)?;
    let (path, what) = match i {
        0 => (p.submission.clone(), "job submission file drawer"),
        1 => (p.output.clone(), "output retrieval file drawer"),
        _ => (format!("{}/{}", p.submission, rbs::run::ERROR_FOLDER), "job submission error drawer"),
    };
    let place = crate::exec::remote::resolve_for(&s.server, None, &format!("({}){path}", p.file_service));
    let mut dir = match place {
        Ok(d) => d,
        Err(e) => return say(s, &format!("RBS: Failed: {e}")),
    };
    let entries = dir.entries();
    dir.finish();
    let mut entries = match entries {
        Ok(v) => v,
        Err(e) => return say(s, &format!("RBS: Failed: {e}")),
    };
    entries.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()).then(a.version.cmp(&b.version)));
    let mut t = String::new();
    for e in &entries {
        t.push_str(&format!("{} (file type: {})\n", e.name, type_name(e)));
    }
    t.push_str(&format!("list of {what} is complete\n"));
    s.term.put(&t).map_err(Stop::from)?;
    done(s)
}

/// The name the RBS goes by: its own, else the server's.
pub fn rbs_name(server: &crate::server::Server) -> String {
    server.rbs.name().map_or_else(|| server.name(), |(n, _)| n)
}

/// Register `name` in the Clearinghouse: the RBS's description and the
/// server's address.  True if the entry was created.
pub fn register(server: &crate::server::Server, name: &Name, description: &str) -> crate::chs::Result<bool> {
    let db = &server.chs;
    let created = db.distinguished(name).is_none();
    if created {
        db.create_object(name)?;
    }
    db.set_item(name, property::ADDRESS_LIST, &crate::xns::address_item(server.courier_address()))?;
    db.set_item(name, property::REMOTE_BATCH_SERVICE, &crate::chs::string_item(description))?;
    Ok(created)
}

/// "Service name and description unknown.": ask for both.
fn ask_name(s: &mut Session, confirm: &str) -> Result<(Name, String), Stop> {
    let (d, o) = s.server.domain();
    say(s, "Service name and description unknown.")?;
    loop {
        let typed = s.ask("Enter service name")?;
        let new = Name::parse(typed.trim(), &Name::new("", &d, &o));
        if new.object.is_empty() {
            continue;
        }
        let description = s.ask("Enter service description")?;
        let a = loop {
            match s.ask(&format!("{confirm} (Y/N)"))?.to_ascii_lowercase().as_str() {
                "y" | "yes" => break true,
                "n" | "no" => break false,
                _ => {}
            }
        };
        if a {
            return Ok((new, description.trim().to_string()));
        }
    }
}

fn rename_service(s: &mut Session) -> Outcome {
    let me = Name::parse(&s.server.name(), &Name::default());
    let old = Name::parse(&rbs_name(&s.server), &Name::default());
    say(s, &format!("Deleting Clearinghouse entry for: {old}"))?;
    if old.same(&me) {
        let _ = s.server.chs.delete_property(&me, property::REMOTE_BATCH_SERVICE);
    } else {
        let _ = s.server.chs.delete_object(&old);
    }
    say(s, "Done")?;
    let (new, description) = ask_name(s, "Confirm?")?;
    say(s, &format!("Validating Clearinghouse entry for: {new}"))?;
    match register(&s.server, &new, &description) {
        Ok(created) => {
            if let Err(e) = s.server.rbs.set_name(&new.to_string(), &description) {
                return say(s, &format!("RBS: Failed: {e}"));
            }
            if created {
                say(s, "A new Clearinghouse entry was created.")?;
            }
            done(s)
        }
        Err(e) => say(s, &super::chs::problem(&e)),
    }
}

fn plural_time(seconds: i64) -> String {
    let m = seconds.max(0) / 60;
    format!("{} hours, {} minutes", m / 60, m % 60)
}

/// Show Statistics' report.
pub fn statistics_text(c: &rbs::Counts, st: &rbs::Statistics, since: i64, now: i64) -> String {
    let rate = |bytes: u64, secs: u64| bytes / secs.max(1);
    let avg = |total: u64, n: u64| total.checked_div(n).unwrap_or(0);
    let mut t = String::from("REMOTE BATCH SERVICE STATISTICS\n");
    t.push_str(&format!("The service was started {}\n", format::local_date(st.started)));
    t.push_str(&format!("The service has been running {}\n", plural_time(now - st.started)));
    t.push_str(&format!("Data collection started {}\n", format::local_date(since)));
    t.push_str(&format!("Data collection ended {}\n", format::local_date(now)));
    t.push_str(&format!("Data were collected over an interval of {}\n", plural_time(now - since)));
    t.push_str("JOB PROCESSING\n");
    for (n, what) in [
        (c.jobs_sent, "total jobs were sent"),
        (c.wp_sent, "WP documents were sent"),
        (c.dp_sent, "DP documents were sent"),
        (c.xns_sent, "XNS documents were sent"),
        (c.raw_sent, "Uninterpreted documents were sent"),
        (c.largest_sent, "bytes was the size of the largest document sent"),
        (c.jobs_received, "total jobs were received"),
        (c.wp_received, "WP documents were received"),
        (c.dp_received, "DP documents were received"),
        (c.xns_received, "XNS documents were received"),
        (c.raw_received, "Uninterpreted documents were received"),
        (c.largest_received, "bytes was the size of the largest document"),
        (c.aborted, "total jobs were aborted"),
        (c.aborted_receiving, "jobs were aborted while receiving"),
        (c.aborted_sending, "jobs were aborted while sending"),
        (c.aborted_filing, "jobs were aborted while filing"),
        (c.aborted_user, "jobs were aborted due to user error"),
    ] {
        t.push_str(&format!("{n} {what}\n"));
    }
    let current = st.connected_since.map_or(0, |at| (now - at).max(0) as u64);
    let connected = c.connect_seconds + current;
    t.push_str("COMMUNICATIONS\n");
    t.push_str(&format!("{connected} seconds total connection time has been logged\n"));
    t.push_str(&format!("{current} seconds have elapsed since the current connection was made\n"));
    t.push_str(&format!("{} connections were established out of {} attempts\n", c.connections, c.attempts));
    t.push_str(&format!("{} bytes were sent at a rate of {} bytes/sec\n", c.bytes_sent, rate(c.bytes_sent, connected)));
    t.push_str(&format!("{} bytes were received at a rate of {} bytes/sec\n", c.bytes_received, rate(c.bytes_received, connected)));
    let interval = (now - since).max(1) as u64;
    t.push_str(&format!("{} % connection utilization was achieved\n", (connected * 100 / interval).min(100)));
    for (n, what) in [
        (c.comm_errors, "communication errors occurred"),
        (c.inactive_closes, "connections were closed due to line inactivity"),
        (c.naks_received, "total send blocks NAK'd by remote"),
        (c.ttds_sent, "TTDs sent"),
        (c.enqs_sent, "ENQs sent"),
        (c.blocks_sent, "total blocks sent"),
        (c.waks_sent, "WAKs sent"),
        (c.enqs_received, "ENQs received"),
        (c.blocks_received, "good data blocks received"),
        (c.checksum_errors, "received checksum errors"),
        (c.garbled, "garbled data errors"),
    ] {
        t.push_str(&format!("{n} {what}\n"));
    }
    t.push_str("REMOTE FILING AND CODE CONVERSION\n");
    t.push_str(&format!("{} bytes were converted & filed remotely at a rate of {} bytes/sec\n", c.converted, rate(c.converted, c.store_seconds)));
    t.push_str(&format!("{} times the remote file service was unavailable\n", c.fs_unavailable));
    t.push_str(&format!("{} remote filing errors occurred\n", c.filing_errors));
    t.push_str("RESOURCE USAGE\n");
    t.push_str(&format!("{} was the average number of jobs in the input bin\n", avg(c.bin_total, c.bin_samples)));
    t.push_str(&format!("{} jobs was the maximum contents of the input bin\n", c.bin_max));
    if let Some(at) = st.bin_max_at {
        t.push_str(&format!("Input bin contents first reached maximum {}\n", format::local_date(at)));
    }
    t.push_str(&format!("{} seconds was the average send queue wait time\n", avg(c.send_wait_seconds, c.send_waits)));
    t.push_str(&format!("{} seconds was the average receive queue wait time\n", avg(c.receive_wait_seconds, c.receive_waits)));
    t.push_str(&format!("{} disk pages of scratch file space was available\n", rbs::run::SCRATCH_PAGES));
    t.push_str(&format!("{} disk pages of scratch file space was the maximum demand\n", c.scratch_max));
    t.push_str(&format!("{} times there was not enough scratch file space\n", c.scratch_short));
    t.push_str("SERVICE PROFILE\n");
    t.push_str(&format!("{} seconds were spent fetching and converting input\n", c.fetch_seconds));
    t.push_str(&format!("{} seconds were spent sending input\n", c.send_seconds));
    t.push_str(&format!("{} seconds were spent receiving output\n", c.receive_seconds));
    t.push_str(&format!("{} seconds were spent converting and storing output\n", c.store_seconds));
    t
}

fn show_statistics(s: &mut Session) -> Outcome {
    let items = ["Statistics since service started", "Incremental statistics since reset", "Incremental statistics since reset and reset"];
    let i = menu(s, "Select type of statistics", &items, None)?;
    let now = crate::store::now_unix();
    let (c, st) = s.server.rbs.statistics(i > 0, i == 2, now);
    let since = if i == 0 { st.started } else { st.reset_at };
    let t = statistics_text(&c, &st, since, now);
    s.term.put(&t).map_err(Stop::from)?;
    say(s, "Done.")
}

/// After Run Service or Start Service: the screens of the Setup and
/// Maintenance Guides (initializing, validating the Clearinghouse
/// entry, the port and partners, and which partner to run with).
pub fn on_start(s: &mut Session) -> Outcome {
    match s.server.rbs.name() {
        None => {
            say(s, "Initializing Remote Batch Service.")?;
            let (name, description) = ask_name(s, "Confirm")?;
            say(s, &format!("Validating Clearinghouse entry for: {name}"))?;
            match register(&s.server, &name, &description) {
                Ok(created) => {
                    if let Err(e) = s.server.rbs.set_name(&name.to_string(), &description) {
                        return say(s, &format!("RBS: Failed: {e}"));
                    }
                    if created {
                        say(s, "A new Clearinghouse entry was created.")?;
                    }
                    say(s, "Done.")?;
                }
                Err(e) => return say(s, &super::chs::problem(&e)),
            }
        }
        Some((name, description)) => {
            let n = Name::parse(&name, &Name::default());
            say(s, &format!("Validating Clearinghouse entry for: {n}"))?;
            if let Err(e) = register(&s.server, &n, &description) {
                return say(s, &super::chs::problem(&e));
            }
            say(s, "Done")?;
        }
    }
    say(s, &format!("RBS: {} disk pages of scratch file space was available.", rbs::run::SCRATCH_PAGES))?;
    let port = s.server.rbs.port();
    let partners = s.server.rbs.partners();
    if port.is_none() {
        say(s, "RBS: Failed: no RS232C port entry in profile file.")?;
    }
    if partners.is_empty() {
        say(s, "Failed - no communication partner entry in profile file.")?;
    }
    let Some(port) = port.filter(|_| !partners.is_empty()) else {
        s.server.rbs.end(true);
        say(s, "RBS: Remote Batch Service needs profile information.")?;
        return say(s, "RBS: Remote Batch Service is idle.");
    };
    if !port.autostart {
        say(s, "WARNING - The port is not dedicated to RBS, conflicts may arise")?;
    }
    let mut chosen = None;
    match partners.iter().find(|p| p.default_option) {
        Some(d) => {
            say(s, "Default partner option:YES")?;
            say(s, &format!("Communication partner: {}", d.name))?;
            say(s, &format!("Communicating with {} in {} mode.", peer_words(d, true), d.device.label()))?;
            if yes(s, "Default partner option (answer within 30 sec.)?", Some(true))? {
                chosen = Some(d.clone());
            }
        }
        None => say(s, "Default partner option:NO")?,
    }
    let p = match chosen {
        Some(p) => p,
        None => match which(s)? {
            Some(p) => p,
            None => {
                s.server.rbs.end(true);
                return say(s, "RBS: Remote Batch Service is idle.");
            }
        },
    };
    say(s, &format!("Communication partner: {}", p.name))?;
    say(s, &format!("Communicating with {} in {} mode.", peer_words(&p, false), p.device.label()))?;
    say(s, &format!("File service: {}", p.file_service))?;
    say(s, &format!("File drawer for job submission: {}", p.submission))?;
    say(s, &format!("File drawer for output retrieval: {}", p.output))?;
    say(s, "RBS: Deleting temporary files from local file system")?;
    s.server.rbs.begin(s.server.clone(), p);
    say(s, "RBS: Remote Batch Service is started.")
}

#[cfg(test)]
mod tests;
