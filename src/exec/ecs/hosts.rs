//! The External Communication Service's host commands: Add, Change,
//! Delete, List and Assign for each emulated host family (IBM 3270,
//! Siemens 9750, Fujitsu 6650, Hitachi 560, NEC 6300, Univac 50), and
//! Start and Stop of each family's emulation.  The words are the
//! Services 11.2 ECServiceConfig messages', typos and all ("Emurated");
//! the order, the limits and the answers offered are its
//! IBMHostSvcUserInterfaceImpl's, SiemensHostSvcUserInterfaceImpl's and
//! FujiHostPrivateImpl's.  A family's hosts are configured while its
//! emulation is stopped, and its emulation runs only while the service
//! does.

use super::short;
use super::super::input::Naming;
use super::super::{Access, Command, Context, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::ecs::hosts::{self, Controller, Family, Host, BSC_BUFFERS, BUFFERS, LANGUAGES, PORTS, SIEMENS_ADDRESSES, SIEMENS_BUFFER};
use crate::ecs::Port;
use crate::server::Run;

fn family<const F: u8>() -> Family {
    Family::at(F).unwrap_or(Family::Ibm3270)
}

fn ecs_started(s: &Session) -> bool {
    s.server.state(Service::ExternalCommunication) == Some(Run::Started)
}

/// A family's emulation is running: the service is started and the
/// emulation is too.
fn running(s: &Session, f: Family) -> bool {
    ecs_started(s) && s.server.ecs.emulating(f)
}

/// A family's emulation was stopped without disconnecting its users and
/// some are still on (Services' quiescing state, 2): Stop may be given
/// again, and neither Start nor the configuration commands are offered
/// (ECSOperator entries 14 and 44, the families' state compared with 4,
/// stopped).
fn quiescing(s: &Session, f: Family) -> bool {
    ecs_started(s) && !s.server.ecs.emulating(f) && s.server.ecs.sessions(f).active() > 0
}

fn configurable<const F: u8>(s: &Session) -> bool {
    !running(s, family::<F>()) && !quiescing(s, family::<F>())
}

fn startable<const F: u8>(s: &Session) -> bool {
    ecs_started(s) && !s.server.ecs.emulating(family::<F>()) && !quiescing(s, family::<F>())
}

fn stoppable<const F: u8>(s: &Session) -> bool {
    running(s, family::<F>()) || quiescing(s, family::<F>())
}

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::ExternalCommunication)), access, when, run }
}

/// One family's seven commands, with its own words for Assign and List.
macro_rules! family_commands {
    ($f:literal, $name:literal, $assign:literal, $list:literal) => {
        [
            cmd(concat!("Add ", $name, " Host"), Access::Enabled, configurable::<$f>, add::<$f>),
            cmd($assign, Access::Enabled, configurable::<$f>, assign::<$f>),
            cmd(concat!("Change ", $name, " Host"), Access::Enabled, configurable::<$f>, change::<$f>),
            cmd(concat!("Delete ", $name, " Host"), Access::Enabled, configurable::<$f>, delete::<$f>),
            cmd($list, Access::LoggedOn, super::super::always, list::<$f>),
            cmd(concat!("Start ", $name, " Emulation"), Access::Enabled, startable::<$f>, start::<$f>),
            cmd(concat!("Stop ", $name, " Emulation"), Access::Enabled, stoppable::<$f>, stop::<$f>),
        ]
    };
}

const IBM: [Command; 7] = family_commands!(0, "IBM 3270", "Assign IBM 3270 Default Host", "List IBM 3270 Hosts");
const SIEMENS: [Command; 7] = family_commands!(1, "Siemens 9750", "Assign Siemens 9750 Default Host", "List Siemens 9750 Hosts");
const FUJITSU: [Command; 7] = family_commands!(2, "Fujitsu 6650", "Assign Fujitsu 6650 Host", "List Fujitsu 6650 Host");
const HITACHI: [Command; 7] = family_commands!(3, "Hitachi 560", "Assign Hitachi 560 Host", "List Hitachi 560 Host");
const NEC: [Command; 7] = family_commands!(4, "NEC 6300", "Assign NEC 6300 Host", "List NEC 6300 Host");
const UNIVAC: [Command; 7] = family_commands!(5, "Univac 50", "Assign Univac 50 Host", "List Univac 50 Host");

pub static COMMANDS: [Command; 42] = {
    let mut all = [IBM[0]; 42];
    let families = [IBM, SIEMENS, FUJITSU, HITACHI, NEC, UNIVAC];
    let mut i = 0;
    while i < 42 {
        all[i] = families[i / 7][i % 7];
        i += 1;
    }
    all
};

fn say(s: &mut Session, text: &str) -> Outcome {
    s.say(text).map_err(Stop::from)
}

/// What the host commands say stands eight blanks in
/// (IBMHostSvcUtilitiesImpl entry 1 and its Siemens and Fuji kin).
fn tell(s: &mut Session, text: &str) -> Outcome {
    s.indented(text).map_err(Stop::from)
}

/// "IBM 3270 Host".
fn kind(f: Family) -> String {
    format!("{} Host", f.name())
}

/// The family's message when a host is already in the configuration.
fn exists(f: Family, name: &str) -> String {
    if f.western() {
        format!("The {} named {name} already exists in configuration data file.", kind(f))
    } else {
        format!("The {} Named {name} is already exists in configuration data file.", kind(f))
    }
}

fn none_found(f: Family) -> String {
    format!("No {} Hosts found.", f.name())
}

/// "Emulated 3276 Controller", or the later families' "Emurated".
fn controller(f: Family) -> String {
    format!("Emulated {} Controller", f.controller())
}

fn another_controller(f: Family) -> String {
    if f.western() {
        format!("Add another {} to this {}", controller(f), kind(f))
    } else {
        format!("Add Another Emurated {} Controller to this {}", f.controller(), kind(f))
    }
}

fn another_host(f: Family) -> String {
    format!("Add Another {}", kind(f))
}

fn language_title(f: Family) -> String {
    if f.western() {
        format!("Language supported by this {} is", controller(f))
    } else {
        format!("Language supported by this {}", controller(f))
    }
}

/// The ports a family's hosts can be reached through.
fn family_ports(s: &Session, f: Family) -> Vec<Port> {
    s.server.ecs.ports().unwrap_or_default().into_iter().filter(|p| p.family() == Some(f)).collect()
}

fn choose_port(s: &mut Session, f: Family, current: Option<&str>) -> Result<Option<Port>, Stop> {
    let ports = family_ports(s, f);
    if ports.is_empty() {
        s.indented("No RS232C ports found.")?;
        return Ok(None);
    }
    let names: Vec<String> = ports.iter().map(|p| short(&p.name).to_string()).collect();
    let keep = current.and_then(|c| ports.iter().position(|p| p.name.eq_ignore_ascii_case(c)));
    let chosen = s.choose("Choose the RS232C port name through which the Host is accessed", &names)?.or(keep);
    Ok(chosen.map(|i| ports[i].clone()))
}

/// A number in a range, the current one kept on RETURN.
fn number<T: TryFrom<u32> + Into<u32> + Copy>(s: &mut Session, prompt: &str, range: std::ops::RangeInclusive<T>, current: T) -> Result<T, Stop> {
    let n = s.ask_number(prompt, (*range.start()).into()..=(*range.end()).into(), Some(current.into()))?;
    Ok(T::try_from(n).unwrap_or(current))
}

/// How a host's port reaches it: what its controllers are asked for.
#[derive(Clone, Copy)]
struct Line {
    family: Family,
    bsc: bool,
    dial_up: bool,
}

/// One controller's information, `c`'s answers offered
/// (IBMHostSvcUserInterfaceImpl entries 18 and 19, their Siemens kin 18
/// and 19 and FujiHostPrivateImpl entries 11 and 12, which ask the same
/// of a new controller and of one being changed).
fn ask_controller(s: &mut Session, line: Line, c: &mut Controller) -> Outcome {
    let f = line.family;
    // A switched SDLC line names its controller by XID.  The later
    // families share FujiHostPrivateImpl's prompt (entry 5), which is
    // the Fujitsu 6651's for all four.
    if line.dial_up {
        let named = if f.western() { f } else { Family::Fujitsu6650 };
        c.xid = s.ask_until(&format!("Enter {}'s XID", controller(named)), &c.xid, |x| {
            let x = x.trim();
            hosts::xid_ok(x).then(|| x.to_ascii_uppercase()).ok_or("        Illegal XID. Only Hex digits are allowed.")
        })?;
    } else {
        c.xid.clear();
    }
    // A Siemens 8171 is addressed 0-7, a BSC controller 0-31, an SDLC one
    // 1-255; an address outside is offered as the nearest one inside.
    let (range, text) = match (f, line.bsc) {
        (Family::Siemens9750, _) => (SIEMENS_ADDRESSES, "0-7"),
        (_, true) => (0..=31, "0-31"),
        (_, false) => (1..=255, "1-255"),
    };
    let address = c.address.clamp(*range.start(), *range.end());
    c.address = number(s, &format!("Enter the {}'s address ({text})", controller(f)), range, address)?;
    // The buffers: Siemens offers one size, BSC three, SDLC any number
    // from 60 to 512.
    c.buffer = if f == Family::Siemens9750 {
        s.choose_default(&format!("Size of buffers to {}", kind(f)), &["256"], Some(0))?;
        SIEMENS_BUFFER
    } else if line.bsc {
        let sizes = BSC_BUFFERS.map(|b| b.to_string());
        let sizes: Vec<&str> = sizes.iter().map(String::as_str).collect();
        let i = s.choose_default(&format!("Size of buffers to {}", kind(f)), &sizes, BSC_BUFFERS.iter().position(|b| *b == c.buffer))?;
        BSC_BUFFERS[i]
    } else {
        // The later families' SDLC prompt names the Hitachi 560 host for
        // all four (FujiHostPrivateImpl entries 11 and 12).
        let named = if f.western() { f } else { Family::Hitachi560 };
        number(s, &format!("Enter the size of buffers to {} (60-512)", kind(named)), BUFFERS, c.buffer)?
    };
    c.ports = number(s, &format!("Enter the number of ports on the emulated {} Controller (1-8)", f.controller()), PORTS, c.ports)?;
    ask_access(s, f, c)?;
    // Siemens' list ends before Japanese (Kanji).
    let languages = if f == Family::Siemens9750 { &LANGUAGES[..LANGUAGES.len() - 1] } else { &LANGUAGES[..] };
    let was = Some(usize::from(c.language)).filter(|l| *l < languages.len());
    c.language = s.choose_default(&language_title(f), languages, was)? as u8;
    Ok(())
}

/// The groups allowed on a controller's ports (IBM's entry 5, Siemens'
/// and Fuji's 6 and 4): access control is offered as desired, but not for
/// Siemens, and as different from port to port.
fn ask_access(s: &mut Session, f: Family, c: &mut Controller) -> Outcome {
    let groups = if !s.confirm_default("Is access control desired?", f != Family::Siemens9750)? {
        vec![String::new(); usize::from(c.ports)]
    } else if s.confirm_default("Is the access control the same for all ports?", false)? {
        let g = s.ask_default("Enter the name of the group allowed to access all ports", c.group(0))?;
        vec![g.trim().to_string(); usize::from(c.ports)]
    } else {
        (0..c.ports)
            .map(|n| Ok(s.ask_default(&format!("Enter the name of the group allowed access to port {n}"), c.group(n))?.trim().to_string()))
            .collect::<Result<_, Stop>>()?
    };
    c.access = groups;
    Ok(())
}

/// A new controller: asked again, its answers offered, until its
/// information is said to be correct.  The buffer size and the language
/// are offered afresh each time.
fn new_controller(s: &mut Session, line: Line) -> Result<Controller, Stop> {
    let mut c = Controller::offered(line.family, line.bsc);
    loop {
        ask_controller(s, line, &mut c)?;
        if s.confirm(&format!("Is all the {} information correct?", controller(line.family)))? {
            return Ok(c);
        }
        let fresh = Controller::offered(line.family, line.bsc);
        (c.buffer, c.language) = (fresh.buffer, fresh.language);
    }
}

/// The controllers a changed host had, each asked for in turn
/// (IBMHostSvcUserInterfaceImpl entry 19): one that is not correct is
/// asked again, or ignored altogether, which drops it (the last takes its
/// place, entry 13) and leaves those after it as they were.
fn changed_controllers(s: &mut Session, line: Line, was: &[Controller]) -> Result<Vec<Controller>, Stop> {
    let mut all = was.to_vec();
    let name = controller(line.family);
    for i in 0..all.len() {
        loop {
            ask_controller(s, line, &mut all[i])?;
            if s.confirm(&format!("Is all the {name} information correct?"))? {
                break;
            }
            if s.confirm(&format!("Do you wish to ignore this {name} information altogether?"))? {
                all.swap_remove(i);
                return Ok(all);
            }
        }
    }
    Ok(all)
}

/// A host's controllers: at least one, asked for without a question, and
/// two at most.  A Siemens host is never offered a second
/// (SiemensHostSvcUserInterfaceImpl entry 5).
fn ask_controllers(s: &mut Session, line: Line, was: &[Controller]) -> Result<Vec<Controller>, Stop> {
    let mut all = changed_controllers(s, line, was)?;
    if all.is_empty() {
        all.push(new_controller(s, line)?);
    }
    while line.family != Family::Siemens9750 && all.len() < hosts::MAX_CONTROLLERS && s.confirm_default(&format!("{}?", another_controller(line.family)), false)? {
        all.push(new_controller(s, line)?);
    }
    Ok(all)
}

/// A new host's name (IBMHostSvcUserInterfaceImpl entry 21, Siemens'
/// 21, Fuji's 8), asked again while another host or anything else in the
/// Clearinghouse has it.
fn ask_name(s: &mut Session, f: Family) -> Result<String, Stop> {
    loop {
        let name = s.ask_name("Name", Naming::New)?.to_string();
        if s.server.ecs.any_host(&name).ok().flatten().is_some() {
            let said = exists(f, short(&name));
            s.indented(&said)?;
        } else if !super::appropriated(s, &name, f.property())? {
            return Ok(name);
        }
    }
}

/// A host's information; `was` gives the answers to keep.  Add asks for
/// a name; Change keeps the chosen host's (IBMHostSvcUserInterfaceImpl
/// entry 7 asks for one only when adding), so a host is never renamed.
/// None when there is no port to reach it through.
fn ask_host(s: &mut Session, f: Family, was: Option<&Host>) -> Result<Option<Host>, Stop> {
    let name = match was {
        Some(w) => w.name.clone(),
        None => ask_name(s, f)?,
    };
    let description = s.ask_default("Description", was.map_or("", |h| h.description.as_str()))?;
    let Some(port) = choose_port(s, f, was.map(|h| h.port.as_str()))? else { return Ok(None) };
    let bsc = port.bsc();
    // Siemens asks no dial-up question (SiemensHostSvcUserInterfaceImpl
    // entry 5 goes from the port to the controllers), nor does a BSC line.
    // A changed host's old answer is offered.
    let dial_up = !bsc
        && f != Family::Siemens9750
        && match was {
            Some(h) => s.confirm_default("Is this a dial-up line?", h.controllers.first().is_some_and(|c| !c.xid.is_empty()))?,
            None => s.confirm("Is this a dial-up line?")?,
        };
    let phone = if dial_up {
        s.ask_until("Enter the phone number to be dialed", was.map_or("", |h| h.phone.as_str()), |p| {
            let p = p.trim();
            hosts::phone_ok(p).then(|| p.to_string()).ok_or("        Illegal phone number.\n    \tLegal characters are 0..9 # * = less-than greater-than")
        })?
    } else {
        String::new()
    };
    let controllers = ask_controllers(s, Line { family: f, bsc, dial_up }, was.map_or(&[], |h| h.controllers.as_slice()))?;
    // Drongo's: where the host's sessions go.
    let address = if f == Family::Ibm3270 { s.ask_default("TN3270 host address (host:port)", was.map_or("", |h| h.address.as_str()))?.trim().to_string() } else { String::new() };
    Ok(Some(Host { family: f, name, description, port: port.name, phone, controllers, address }))
}

/// Whether the host's information is to be kept: "Confirm this ...
/// information?" (IBMHostSvcUtilitiesImpl entry 18, Fuji entry 23); on No
/// Services starts the command over.
fn confirmed(s: &mut Session, f: Family) -> Result<bool, Stop> {
    s.confirm(&format!("Confirm this {} information?", kind(f)))
}

/// Keep a host and register it.
fn save(s: &mut Session, was: Option<&Host>, h: &Host, done: &str) -> Outcome {
    let f = h.family;
    if let Err(e) = s.server.ecs.put_host(was.map(|w| w.name.as_str()), h) {
        s.indented(&format!("Not enough room in configuration data file to add {}.", kind(f)))?;
        s.server.log("External Communication Service", &e.to_string());
        return Ok(());
    }
    let bsc = s.server.ecs.port(&h.port).ok().flatten().is_some_and(|p| p.bsc());
    match hosts::register(&s.server.chs, h, bsc, s.server.courier_address()) {
        Ok(()) => s.indented("Clearinghouse update complete")?,
        Err(e) => s.indented(&format!("Name could not be updated in Clearinghouse: Clearinghouse reports {}", super::super::chs::problem(&e)))?,
    }
    tell(s, &format!("Done.  {} ({}) {done}.", short(&h.name), kind(f)))
}

fn add<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    loop {
        let Some(h) = ask_host(s, f, None)? else { return Ok(()) };
        if !confirmed(s, f)? {
            continue;
        }
        save(s, None, &h, "added")?;
        if !s.confirm(&format!("{}?", another_host(f)))? {
            return Ok(());
        }
    }
}

/// Choose one of a family's hosts, as Change and Delete do.
fn choose_host(s: &mut Session, f: Family, none: &str) -> Result<Option<Host>, Stop> {
    let all = s.server.ecs.hosts(f).unwrap_or_default();
    pick_host(s, f, &all, none)
}

/// Choose one of `all` from the list ("Possible ... Hosts are"); `none`
/// is said when there are none.
fn pick_host(s: &mut Session, f: Family, all: &[Host], none: &str) -> Result<Option<Host>, Stop> {
    if all.is_empty() {
        s.indented(none)?;
        return Ok(None);
    }
    let names: Vec<String> = all.iter().map(|h| short(&h.name).to_string()).collect();
    Ok(s.choose(&format!("Possible {} Hosts are", f.name()), &names)?.map(|i| all[i].clone()))
}

/// Change ... Host: the host is chosen from the family's list, its
/// answers offered again; on No to the confirmation the command starts
/// over at the list.
fn change<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    loop {
        let Some(was) = choose_host(s, f, &none_found(f))? else { return Ok(()) };
        let Some(h) = ask_host(s, f, Some(&was))? else { return Ok(()) };
        if confirmed(s, f)? {
            return save(s, Some(&was), &h, "changed");
        }
    }
}

/// Delete ... Host (ECServiceConfig's IBMHostSvcUserInterfaceImpl entry
/// 9, SiemensHostSvcUserInterfaceImpl entry 7, FujiHostSvcUserInterfaceImpl
/// entries 18, 15, 12 and 22): the host is chosen from the family's list
/// (the "Enter the name of the ... Host to delete" texts are never used);
/// its Clearinghouse entry is deleted first, then the configuration's,
/// which asks before deleting a port's default host.  When the
/// Clearinghouse entry cannot be deleted, IBM and Siemens ask whether to
/// delete the configuration's anyway, and the later families ask with
/// their warning.  Siemens says "No RS232C ports found." when it has no
/// hosts, as its catch phrase does.
fn delete<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    let none = if f == Family::Siemens9750 { "No RS232C ports found.".to_string() } else { none_found(f) };
    let Some(h) = choose_host(s, f, &none)? else { return Ok(()) };
    let name = short(&h.name).to_string();
    let n = crate::chs::Name::parse(&h.name, &crate::chs::Name::default());
    if s.server.chs.delete_object(&n).is_err() && s.server.chs.lookup(&n).is_ok() {
        let anyway = if f.western() {
            format!("{name} can't be deleted from Clearinghouse. Delete from configuration data file anyway?")
        } else {
            format!("Warning: The {} Host entry for {name} could not be deleted from the Clearinghouse", f.name().split(' ').next().unwrap_or(""))
        };
        if !s.confirm(&anyway)? {
            return Ok(());
        }
    }
    if s.server.ecs.is_default_host(&h.name).unwrap_or(false) && !s.confirm(&format!("Warning: {name} is the default host for a port. Delete it?"))? {
        return Ok(());
    }
    let _ = s.server.ecs.delete_host(&h.name);
    let period = if f.western() || f == Family::Fujitsu6650 { "." } else { "" };
    tell(s, &format!("The {} named {name} has been deleted{period}", kind(f)))
}

/// Make a host the one a port reaches by default, in place of the one it
/// had: one of the hosts that name the port as theirs
/// (IBMHostSvcUtilitiesImpl entries 19 and 36), or for the later families
/// any of the family's (FujiHostSvcUtilitiesImpl entry 29 leaves none
/// out).  "Port and host line types are different." is never said: a
/// Drongo host's line type is its port's.
fn assign<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    let Some(port) = choose_port(s, f, None)? else { return Ok(()) };
    let mut all = s.server.ecs.hosts(f).unwrap_or_default();
    if f.western() {
        all.retain(|h| h.port.eq_ignore_ascii_case(&port.name));
    }
    let none = if f.western() { format!("No {} lists {} as the RS232C port through which it is accessed.", kind(f), short(&port.name)) } else { none_found(f) };
    let Some(host) = pick_host(s, f, &all, &none)? else { return Ok(()) };
    if let Err(e) = s.server.ecs.set_default_host(&port.name, f, &host.name) {
        return tell(s, &e.to_string());
    }
    // IBM 3270 text 276, "Done", has no period (IBMHostSvcUserInterfaceImpl
    // entry 23).
    tell(s, "Done")
}

/// List ... Host(s) (IBMHostSvcUserInterfaceImpl entries 17 and 25, and
/// the Siemens and Fuji kin): each of the family's hosts on a line, its
/// name and its description ("<1>   <2>"); "None" when there are none
/// (CommunicationServicesArea text 0x2317, mapped to "None" from its
/// uses, not from the message module).
fn list<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    let all = s.server.ecs.hosts(f).unwrap_or_default();
    if all.is_empty() {
        return tell(s, "None");
    }
    for h in all {
        s.indented(&format!("{}   {}", short(&h.name), h.description))?;
    }
    Ok(())
}

/// What the service says when a family's emulation has started: IBM's and
/// Siemens' "... Emulation is started."; the later families say the
/// Start command's own words (ECSOperatorSupportImpl6 entry 8 puts
/// "Start Fujitsu 6650 Emulation", there being no "is started" text).
fn started_text(f: Family) -> String {
    if f.western() {
        format!("{} Emulation is started.", f.name())
    } else {
        format!("Start {} Emulation", f.name())
    }
}

/// And when it has stopped (ECSOperatorSupportImpl2 entry 12, Impl4's,
/// Impl6 entry 11 with the Stop command's words).
fn stopped_text(f: Family) -> String {
    if f.western() {
        format!("{} Emulation is stopped.", f.name())
    } else {
        format!("Stop {} Emulation", f.name())
    }
}

fn start<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    if let Err(e) = s.server.ecs.set_emulating(f, true) {
        return say(s, &e.to_string());
    }
    say(s, &started_text(f))
}

/// Stop ... Emulation (ECSOperator entry 45 and its kin): "Disconnect
/// active users"; No says the emulation is quiescing before the stop is
/// begun, whether or not anyone is on, and the stop is said once the last
/// user is off.  New sessions are refused at once either way.
fn stop<const F: u8>(s: &mut Session) -> Outcome {
    let f = family::<F>();
    let disconnect = s.confirm("Disconnect active users?")?;
    let sessions = s.server.ecs.sessions(f);
    if let Err(e) = s.server.ecs.set_emulating(f, false) {
        return say(s, &e.to_string());
    }
    if disconnect {
        sessions.stop();
    } else {
        s.say(&format!("{} Emulation is quiescing.", f.name()))?;
        if sessions.active() > 0 {
            return Ok(());
        }
    }
    say(s, &stopped_text(f))
}

#[cfg(test)]
mod tests;
