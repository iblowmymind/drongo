//! The Clearinghouse Service context (CHS): the commands of the
//! Clearinghouse Service booklet and the Services 11 messages.

use super::{Access, Command, Context, Echo, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{self, property, AccessList, ArgumentProblem, Error, Name, Scope, UpdateProblem, Which};
use crate::chs::workstation::{Workaround, Workstation};
use crate::server::peers::Reach;
use crate::time::ClockOffset;
use crate::xns;
use super::remote::Unreached;
use groups::*;
use show::{kind_of, name_of_kind};

mod groups;
mod show;

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::Clearinghouse)), access, when, run }
}

/// What Services 11.2 says once the service has started and stopped
/// (`ChSvcTop` entries 8 and 89).
pub(super) const AVAILABLE: &str = "Clearinghouse Service functions are now available to network.";
pub(super) const UNAVAILABLE: &str = "Clearinghouse Service functions are now unavailable to the network.";

fn any(_: &Session) -> bool {
    true
}

/// After Enable Manual Registration, for one command that registers
/// something with an address (Services 11.2 `ChSvcAddOrChangeMisc` entry 1).
fn manual(s: &Session) -> bool {
    s.manual_registration
}

pub static COMMANDS: &[Command] = &[
    cmd("Backup", Access::Enabled, any, backup),
    cmd("Enable Manual Registration", Access::Enabled, |s| !s.manual_registration, enable_manual_registration),
    cmd("Restore", Access::LoggedOn, any, restore),
    cmd("Add Alias", Access::Enabled, any, add_alias),
    cmd("Add Domain", Access::Enabled, any, add_domain),
    cmd("Add Group", Access::Enabled, any, add_group),
    cmd("Add Member", Access::LoggedOn, any, add_member),
    cmd("Add Moderator", Access::LoggedOn, any, add_moderator),
    cmd("Add Boot Service", Access::Enabled, manual, add_service::<{ property::BOOT_SERVICE }>),
    cmd("Add Communications Monitoring Service", Access::Enabled, manual, add_service::<{ property::COMMUNICATIONS_MONITORING_SERVICE }>),
    cmd("Add External Communication Service", Access::Enabled, manual, add_service::<{ property::EXTERNAL_COMMUNICATIONS_SERVICE }>),
    cmd("Add File Service", Access::Enabled, manual, add_service::<{ property::FILE_SERVICE }>),
    cmd("Add Gateway Service", Access::Enabled, manual, add_service::<{ property::GATEWAY_SERVICE }>),
    cmd("Add Interactive Terminal Service", Access::Enabled, manual, add_service::<{ property::INTERACTIVE_TERMINAL_SERVICE }>),
    cmd("Add Internetwork Routing Service", Access::Enabled, manual, add_service::<{ property::INTERNETWORK_ROUTING_SERVICE }>),
    cmd("Add Mail Service", Access::Enabled, manual, add_service::<{ property::MAIL_SERVICE }>),
    cmd("Add Print Service", Access::Enabled, manual, add_service::<{ property::PRINT_SERVICE }>),
    cmd("Add Remote Batch Service", Access::Enabled, manual, add_service::<{ property::REMOTE_BATCH_SERVICE }>),
    cmd("Add User", Access::Enabled, any, add_user),
    cmd("Add Workstation", Access::Enabled, any, add_workstation),
    cmd("Change Default", Access::LoggedOn, any, change_default),
    cmd("Compare Databases", Access::Enabled, any, compare_databases),
    cmd("Change Domain Access", Access::Enabled, any, change_domain_access),
    cmd("Change Group Access", Access::LoggedOn, any, change_group_access),
    cmd("Change Group Moderation", Access::LoggedOn, any, change_group_moderation),
    cmd("Change Organization Access", Access::Enabled, any, change_organization_access),
    cmd("Change Password", Access::LoggedOn, any, change_password),
    cmd("Change Boot Service", Access::Enabled, manual, change_service::<{ property::BOOT_SERVICE }>),
    cmd("Change Communications Monitoring Service", Access::Enabled, manual, change_service::<{ property::COMMUNICATIONS_MONITORING_SERVICE }>),
    cmd("Change External Communication Service", Access::Enabled, manual, change_service::<{ property::EXTERNAL_COMMUNICATIONS_SERVICE }>),
    cmd("Change File Service", Access::Enabled, manual, change_service::<{ property::FILE_SERVICE }>),
    cmd("Change Gateway Service", Access::Enabled, manual, change_service::<{ property::GATEWAY_SERVICE }>),
    cmd("Change Interactive Terminal Service", Access::Enabled, manual, change_service::<{ property::INTERACTIVE_TERMINAL_SERVICE }>),
    cmd("Change Internetwork Routing Service", Access::Enabled, manual, change_service::<{ property::INTERNETWORK_ROUTING_SERVICE }>),
    cmd("Change Mail Service", Access::Enabled, manual, change_service::<{ property::MAIL_SERVICE }>),
    cmd("Change Print Service", Access::Enabled, manual, change_service::<{ property::PRINT_SERVICE }>),
    cmd("Change Remote Batch Service", Access::Enabled, manual, change_service::<{ property::REMOTE_BATCH_SERVICE }>),
    cmd("Change User", Access::Enabled, any, change_user),
    cmd("Change Workstation", Access::Enabled, any, change_workstation),
    cmd("Delete", Access::Enabled, any, delete),
    cmd("Delete Alias", Access::Enabled, any, delete_alias),
    cmd("Delete Domain", Access::Enabled, any, delete_domain),
    cmd("Delete Member", Access::LoggedOn, any, delete_member),
    cmd("Delete Moderator", Access::LoggedOn, any, delete_moderator),
    cmd("List Aliases", Access::LoggedOn, any, show::list_aliases),
    cmd("List Domains", Access::LoggedOn, any, list_domains),
    cmd("List Local Domains", Access::LoggedOn, any, list_local_domains),
    cmd("List Local Organizations", Access::LoggedOn, any, list_organizations),
    cmd("List Members", Access::LoggedOn, any, list_members),
    cmd("List Moderators", Access::LoggedOn, any, list_moderators),
    cmd("List Organizations", Access::LoggedOn, any, list_organizations),
    cmd("List Groups", Access::LoggedOn, any, show::list::<{ property::USER_GROUP }>),
    cmd("List Users", Access::LoggedOn, any, show::list::<{ property::USER }>),
    cmd("List Workstations", Access::LoggedOn, any, show::list::<{ property::WORKSTATION }>),
    cmd("List Servers", Access::Anyone, any, show::list::<{ property::SERVER }>),
    cmd("List Clearinghouse Services", Access::Anyone, any, show::list::<{ property::CLEARINGHOUSE_SERVICE }>),
    cmd("List File Services", Access::Anyone, any, show::list::<{ property::FILE_SERVICE }>),
    cmd("List Print Services", Access::Anyone, any, show::list::<{ property::PRINT_SERVICE }>),
    cmd("List Mail Services", Access::Anyone, any, show::list::<{ property::MAIL_SERVICE }>),
    cmd("List External Communication Services", Access::Anyone, any, show::list::<{ property::EXTERNAL_COMMUNICATIONS_SERVICE }>),
    cmd("List Internetwork Routing Services", Access::Anyone, any, show::list::<{ property::INTERNETWORK_ROUTING_SERVICE }>),
    cmd("List Interactive Terminal Services", Access::Anyone, any, show::list::<{ property::INTERACTIVE_TERMINAL_SERVICE }>),
    cmd("List Boot Services", Access::Anyone, any, show::list::<{ property::BOOT_SERVICE }>),
    cmd("List Communications Monitoring Services", Access::Anyone, any, show::list::<{ property::COMMUNICATIONS_MONITORING_SERVICE }>),
    cmd("List Gateway Services", Access::Anyone, any, show::list::<{ property::GATEWAY_SERVICE }>),
    cmd("List Data Base Services", Access::Anyone, any, show::list::<{ property::DATA_BASE_SERVICE }>),
    cmd("List Output Services", Access::Anyone, any, show::list::<{ property::OUTPUT_SERVICE }>),
    cmd("List PassThru Print Services", Access::Anyone, any, show::list::<{ property::PASSTHRU_PRINT_SERVICE }>),
    cmd("List Teletex Gateway Services", Access::Anyone, any, show::list::<{ property::TELETEX_GATEWAY_SERVICE }>),
    cmd("List Remote Batch Services", Access::Anyone, any, show::list::<{ property::REMOTE_BATCH_SERVICE }>),
    cmd("List Communication Interface Units", Access::Anyone, any, show::list::<{ property::COMMUNICATIONS_INTERFACE_UNIT }>),
    cmd("List RS232C Ports", Access::Anyone, any, show::list::<{ property::RS232C_PORT }>),
    cmd("List IBM 3270 Hosts", Access::Anyone, any, show::list::<{ property::IBM3270_HOST }>),
    cmd("List Siemens 9750 Hosts", Access::Anyone, any, show::list::<{ property::SIEMENS_9750_HOST }>),
    cmd("List Fujitsu 6650 Hosts", Access::Anyone, any, show::list::<{ property::FUJITSU_6650_HOST }>),
    cmd("List Hitachi 560 Hosts", Access::Anyone, any, show::list::<{ property::HITACHI_560_HOST }>),
    cmd("List Nec 6300 Hosts", Access::Anyone, any, show::list::<{ property::NEC_6300_HOST }>),
    cmd("List Univac 50 Hosts", Access::Anyone, any, show::list::<{ property::UNIVAC_50_HOST }>),
    cmd("Show Default", Access::LoggedOn, any, show_default),
    cmd("Join Network", Access::Enabled, any, join_network),
    cmd("Show Domain", Access::LoggedOn, any, show_domain),
    cmd("Show Group", Access::LoggedOn, any, show_group),
    cmd("Show Group Access", Access::LoggedOn, any, show_group_access),
    cmd("Show Organization", Access::LoggedOn, any, show_organization),
    cmd("Show Status", Access::Anyone, any, show_status),
    cmd("Show User", Access::LoggedOn, any, show_user),
    cmd("Show RS232C Port", Access::LoggedOn, any, show::show_rs232c_port),
    cmd("Show Workstation", Access::LoggedOn, any, show::show::<{ property::WORKSTATION }>),
    cmd("Show Server", Access::LoggedOn, any, show::show::<{ property::SERVER }>),
    cmd("Show Clearinghouse Service", Access::LoggedOn, any, show::show::<{ property::CLEARINGHOUSE_SERVICE }>),
    cmd("Show File Service", Access::LoggedOn, any, show::show::<{ property::FILE_SERVICE }>),
    cmd("Show Print Service", Access::LoggedOn, any, show::show::<{ property::PRINT_SERVICE }>),
    cmd("Show Mail Service", Access::LoggedOn, any, show::show::<{ property::MAIL_SERVICE }>),
    cmd("Show External Communication Service", Access::LoggedOn, any, show::show::<{ property::EXTERNAL_COMMUNICATIONS_SERVICE }>),
    cmd("Show Internetwork Routing Service", Access::LoggedOn, any, show::show::<{ property::INTERNETWORK_ROUTING_SERVICE }>),
    cmd("Show Interactive Terminal Service", Access::LoggedOn, any, show::show::<{ property::INTERACTIVE_TERMINAL_SERVICE }>),
    cmd("Show Boot Service", Access::LoggedOn, any, show::show::<{ property::BOOT_SERVICE }>),
    cmd("Show Communications Monitoring Service", Access::LoggedOn, any, show::show::<{ property::COMMUNICATIONS_MONITORING_SERVICE }>),
    cmd("Show Gateway Service", Access::LoggedOn, any, show::show::<{ property::GATEWAY_SERVICE }>),
    cmd("Show Data Base Service", Access::LoggedOn, any, show::show::<{ property::DATA_BASE_SERVICE }>),
    cmd("Show Output Service", Access::LoggedOn, any, show::show::<{ property::OUTPUT_SERVICE }>),
    cmd("Show PassThru Print Service", Access::LoggedOn, any, show::show::<{ property::PASSTHRU_PRINT_SERVICE }>),
    cmd("Show Teletex Gateway Service", Access::LoggedOn, any, show::show::<{ property::TELETEX_GATEWAY_SERVICE }>),
    cmd("Show Remote Batch Service", Access::LoggedOn, any, show::show::<{ property::REMOTE_BATCH_SERVICE }>),
    cmd("Show Communication Interface Unit", Access::LoggedOn, any, show::show::<{ property::COMMUNICATIONS_INTERFACE_UNIT }>),
    cmd("Show IBM 3270 Host", Access::LoggedOn, any, show::show_host::<0>),
    cmd("Show Siemens 9750 Host", Access::LoggedOn, any, show::show_host::<1>),
    cmd("Show Fujitsu 6650 Host", Access::LoggedOn, any, show::show_host::<2>),
    cmd("Show Hitachi 560 Host", Access::LoggedOn, any, show::show_host::<3>),
    cmd("Show Nec 6300 Host", Access::LoggedOn, any, show::show_host::<4>),
    cmd("Show Univac 50 Host", Access::LoggedOn, any, show::show_host::<5>),
];

// --- Helpers ---

/// The default domain and organization for names typed here.
fn default(s: &Session) -> Name {
    s.chs_default.clone().unwrap_or_else(|| s.server.chs.default.clone())
}

fn parse(s: &Session, typed: &str) -> Name {
    Name::parse(typed, &default(s))
}

/// The logged-on user's name, if any.
fn me(s: &Session) -> Option<Name> {
    s.user().map(|u| Name::parse(&u.name, &Name::default()))
}

/// Whether the user may administer `org`/`domain` (always in Genesis).
fn may(s: &Session, org: &str, domain: &str) -> bool {
    s.genesis() || me(s).is_some_and(|m| s.server.chs.administers(&m, org, domain))
}

/// A problem users have no words for, by the name programs know it by.
fn code(name: &str, which: Which) -> String {
    let which = match which {
        Which::First => "first",
        Which::Second => "second",
    };
    format!("Clearinghouse problem.  Code = [{name}, {which}]")
}

/// The Services 11 text for a Clearinghouse problem (`ChSvcUtilities`
/// entries 23 and 50).
pub fn problem(e: &Error) -> String {
    match e {
        Error::Argument(p, which) => match p {
            ArgumentProblem::IllegalProperty => code("illegalPropertyID", *which),
            ArgumentProblem::IllegalOrganizationName => "Problem: Malformed Organization name".into(),
            ArgumentProblem::IllegalDomainName => "Problem: Malformed Domain name".into(),
            ArgumentProblem::IllegalObjectName => "Problem: Malformed name".into(),
            ArgumentProblem::NoSuchOrganization => "Problem: No such Organization".into(),
            ArgumentProblem::NoSuchDomain => "Problem: No such Domain".into(),
            ArgumentProblem::NoSuchObject => "Problem: No such registered object".into(),
        },
        Error::Property(chs::PropertyProblem::Missing, _) => code("propertyIDNotFound", Which::First),
        Error::Property(chs::PropertyProblem::WrongType, _) => code("wrongPropertyType", Which::First),
        Error::Update { problem: UpdateProblem::DatabaseOverflow, .. } => "Problem: The database is full".into(),
        Error::Update { problem: UpdateProblem::OutOfDate, which, .. } => code("outOfDate", *which),
        Error::Update { problem: UpdateProblem::ObjectOverflow, which, .. } => code("overflowOfName", *which),
        Error::Update { problem: UpdateProblem::NoChange, .. } => "Database unchanged".into(),
        Error::Access => "Problem: Insufficient access privileges".into(),
        Error::Other(why) => format!("Clearinghouse problem.  Code = [{why}]"),
    }
}

fn say_problem(s: &mut Session, e: &Error) -> Outcome {
    s.say(&problem(e)).map_err(Stop::from)
}

/// How a typed name is checked (Services 11.2 `ChSvcQueries` entries 6
/// and 7, which every Clearinghouse command's name prompt goes through).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Typed {
    /// A full name, `object:domain:organization` or less.
    Name,
    /// A name that may have `*` in its first part.
    Pattern,
    /// One part on its own (a user's first or last name): no `:` either.
    Part,
    /// A name for a member or access list, any part of which may be or start
    /// with `*` (Services 11.2 `ChSvcGroups` entry 2).
    Member,
    /// The name of something new, whose first part may not begin or end
    /// with a blank (SDS 14 `VerifyNameForAdd`).  SDS refuses characters
    /// beyond ASCII too; the Executive's line editor takes no such keys.
    New,
}

/// Why a typed name is refused, if it is.
fn refusal(typed: &str, how: Typed) -> Option<&'static str> {
    if how == Typed::New {
        let object = typed.split(':').next().unwrap_or_default();
        if object.starts_with(' ') || object.ends_with(' ') {
            return Some("Leading or trailing blanks are not allowed for the name.");
        }
    }
    (!legal_name(typed, how)).then_some(REFUSED)
}

/// Whether a typed name has none of the characters the Executive refuses:
/// controls, `[ ] < > # , ;`, `*` but where a pattern or a member may have
/// it, `:` in a part on its own, and a member's third `:`.
fn legal_name(typed: &str, how: Typed) -> bool {
    let mut parts = 1;
    let mut starts = true;
    typed.chars().all(|c| {
        let first = std::mem::replace(&mut starts, c == ':');
        match c {
            c if (c as u32) < 32 => false,
            '[' | ']' | '<' | '>' | '#' | ',' | ';' => false,
            '*' => match how {
                Typed::Pattern => parts == 1,
                Typed::Member => first,
                Typed::Name | Typed::Part | Typed::New => false,
            },
            ':' => {
                parts += 1;
                match how {
                    Typed::Part => false,
                    Typed::Member => parts <= 3,
                    Typed::Name | Typed::Pattern | Typed::New => true,
                }
            }
            _ => true,
        }
    })
}

const REFUSED: &str = "Name may not contain any of these characters:  * [ ] < > # , ; :";

/// Ask for a name until one without refused characters is typed.
fn ask_name(s: &mut Session, prompt: &str, how: Typed) -> Result<String, Stop> {
    ask_name_default(s, prompt, how, "")
}

/// The same with an answer already typed.
fn ask_name_default(s: &mut Session, prompt: &str, how: Typed, default: &str) -> Result<String, Stop> {
    loop {
        let typed = s.ask_default(prompt, default)?;
        match refusal(&typed, how) {
            None => return Ok(typed),
            Some(why) => s.say(why)?,
        }
    }
}

/// Ask for a name until it names an object (an alias is followed); RETURN
/// alone leaves.
fn ask_object(s: &mut Session, prompt: &str) -> Result<Option<Name>, Stop> {
    loop {
        let typed = ask_name(s, prompt, Typed::Name)?;
        if typed.is_empty() {
            return Ok(None);
        }
        let n = parse(s, &typed);
        match s.server.chs.lookup(&n) {
            Ok(found) => return Ok(Some(found)),
            Err(Error::Argument(ArgumentProblem::NoSuchObject, _)) => s.say(&format!("{n} is not registered."))?,
            Err(e) => say_problem(s, &e)?,
        }
    }
}

/// Ask for a name until it is an object of the kind `property` makes one
/// (Services 11.2 `ChSvcQueries` entry 3); anything else, and a name
/// nothing has, is no such object registered.  RETURN alone leaves.
fn ask_kind(s: &mut Session, prompt: &str, property: u32) -> Result<Option<Name>, Stop> {
    loop {
        let typed = ask_name(s, prompt, Typed::Name)?;
        if typed.is_empty() {
            return Ok(None);
        }
        if let Some(found) = find_kind(s, &parse(s, &typed), property)? {
            return Ok(Some(found));
        }
    }
}

/// Ask for the name of something new until nothing has it; RETURN alone
/// leaves.
fn ask_new(s: &mut Session, prompt: &str) -> Result<Option<Name>, Stop> {
    loop {
        let typed = ask_name(s, prompt, Typed::New)?;
        if typed.is_empty() {
            return Ok(None);
        }
        let n = parse(s, &typed);
        if !taken(s, &n)? {
            return Ok(Some(n));
        }
    }
}

/// The object of a kind a name stands for, or the warning that there is none.
fn find_kind(s: &mut Session, n: &Name, property: u32) -> Result<Option<Name>, Stop> {
    match s.server.chs.properties(n) {
        Ok((found, p)) if p.contains(&property) => return Ok(Some(found)),
        Ok(_) | Err(Error::Argument(ArgumentProblem::NoSuchObject, _)) => {
            s.say(&format!("Warning:  No {} named {n} is registered.", name_of_kind(property)))?;
        }
        Err(e) => say_problem(s, &e)?,
    }
    Ok(None)
}

/// Whether a name for something new is an alias or an object's already,
/// which is said.
fn taken(s: &mut Session, n: &Name) -> Result<bool, Stop> {
    let db = s.server.chs.clone();
    if let Ok(target) = db.alias_target(n) {
        s.say(&format!("{n} is already an alias for {target}."))?;
        return Ok(true);
    }
    let Some(existing) = db.distinguished(n) else { return Ok(false) };
    s.say(&format!("{existing} is already a registered {}.", kind_of(s, &existing)))?;
    Ok(true)
}

/// The description an object of a kind has.
fn description(s: &Session, n: &Name, property: u32) -> String {
    s.server.chs.retrieve_item(n, property).ok().and_then(|(_, w)| chs::item_string(&w)).unwrap_or_default()
}

const UNCHANGED: &str = "Warning: Access list was not changed.";

fn denied(s: &mut Session) -> Outcome {
    s.say("Problem: Insufficient access privileges").map_err(Stop::from)
}

// --- Domains and organizations ---

fn add_domain(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Domain Name", Typed::New)?;
    let n = parse(s, &format!("x:{typed}"));
    let db = s.server.chs.clone();
    let new_organization = !db.organization_exists(&n.organization);
    if new_organization {
        s.say(&format!("Organization {} does not exist.", n.organization))?;
        // SDS asks here for a password derived from the organization's
        // name. Drongo deliberately asks for none (owner's instruction).
        if !s.confirm(&format!("Creating new Organization {} on this CHS. Confirm?", n.organization))? {
            return Ok(());
        }
    } else if !s.genesis() && !me(s).is_some_and(|m| db.administers_organization(&m, &n.organization)) {
        return denied(s);
    }
    let here = s.server.full_name();
    if db.domain_exists(&n.organization, &n.domain) {
        if db.keeps(&n.organization, &n.domain, &here) {
            return s.say(&format!("Domain {}:{} is already served by this machine.", n.domain, n.organization)).map_err(Stop::from);
        }
        // Its objects are here already (`chs::system`); this server now
        // answers for them.
        if !s.confirm(&format!("Copying Domain {}:{} to this CHS.  Confirm?", n.domain, n.organization))? {
            return Ok(());
        }
        return match db.add_keeper(&n.organization, &n.domain, &here) {
            Ok(()) => s.say("Done.").map_err(Stop::from),
            Err(e) => say_problem(s, &e),
        };
    }
    s.say(&format!("Domain {}:{} does not exist.", n.domain, n.organization))?;
    if !s.confirm(&format!("Creating new Domain {}:{} on this CHS. Confirm?", n.domain, n.organization))? {
        return Ok(());
    }
    // Nothing is made until both are confirmed, and an organization whose
    // first domain cannot be made goes again (SDS 14 `FlushOrg`).
    let made = || -> chs::Result<()> {
        if new_organization {
            db.create_organization(&n.organization)?;
        }
        if let Err(e) = db.create_domain(&n.organization, &n.domain) {
            if new_organization {
                db.delete_empty_organization(&n.organization)?;
            }
            return Err(e);
        }
        db.add_keeper(&n.organization, &n.domain, &here)?;
        // The user who adds them administers them (SDS 14
        // `ChSvcDatabase.AddOrgAndDomainToDatabase`).
        if let Some(m) = me(s) {
            if new_organization {
                db.set_acl(&Scope::Organization(n.organization.clone()), AccessList::Administrators, &m, true)?;
            }
            db.set_acl(&Scope::Domain(n.organization.clone(), n.domain.clone()), AccessList::Administrators, &m, true)?;
        }
        Ok(())
    };
    match made() {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

fn delete_domain(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Domain Name", Typed::Name)?;
    let n = parse(s, &format!("x:{typed}"));
    let db = s.server.chs.clone();
    let here = s.server.full_name();
    if !db.domain_exists(&n.organization, &n.domain) || !db.keeps(&n.organization, &n.domain, &here) {
        return s.say(&format!("Domain {}:{} is not served by this machine.", n.domain, n.organization)).map_err(Stop::from);
    }
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    if !s.confirm(&format!("Deleting Domain {}:{} from this CHS.  Confirm?", n.domain, n.organization))? {
        return Ok(());
    }
    match db.keepers(&n.organization, &n.domain).map_or(1, |k| k.len()) {
        0 | 1 => {
            s.say(&format!("Warning:  This is the only copy of Domain {}:{}", n.domain, n.organization))?;
            if !s.confirm("Confirm destruction of this domain?")? {
                return Ok(());
            }
        }
        2 => {
            s.say(&format!("Warning:  There is only one other copy of Domain {}:{}", n.domain, n.organization))?;
            if !s.confirm("Confirm?")? {
                return Ok(());
            }
        }
        _ => {}
    }
    match db.stop_keeping(&n.organization, &n.domain, &here) {
        Ok(()) => s.say("Done.").map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

/// Take this server into the Clearinghouse system of the others on its
/// network, which one set up by itself is not in (Services asks at a
/// Clearinghouse's first start whether it is the internet's first).
fn join_network(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Administrator on that network", Typed::Name)?;
    let admin = parse(s, &typed);
    let password = s.ask_with("Password", Echo::Hidden)?;
    if !s.confirm("Join the other servers of this network?  Confirm?")? {
        return Ok(());
    }
    match crate::server::peers::join(&s.server, crate::xns::peers::Admin { name: &admin, password: &password }) {
        Ok(other) => s.say(&format!("Done.  This server is on the network of {other}.")).map_err(Stop::from),
        Err(e) => s.say(&format!("Problem:  {e}")).map_err(Stop::from),
    }
}

fn change_default(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Default Domain", Typed::Name)?;
    if typed.is_empty() {
        return Ok(());
    }
    let n = parse(s, &format!("x:{typed}"));
    if !s.server.chs.domain_exists(&n.organization, &n.domain) {
        s.say(&format!("Warning:  The remote domain {}:{} is unknown to this Clearinghouse.", n.domain, n.organization))?;
    }
    s.chs_default = Some(Name::new("", &n.domain, &n.organization));
    s.say("Done.").map_err(Stop::from)
}

fn show_default(s: &mut Session) -> Outcome {
    let d = default(s);
    s.say(&format!("{}:{}", d.domain, d.organization)).map_err(Stop::from)
}

/// Who administers what is at `scope`, and the Clearinghouse Services
/// that serve it.
fn administration(s: &Session, scope: &Scope) -> String {
    let admins = s.server.chs.acl(scope, AccessList::Administrators).unwrap_or_default();
    let names: String = admins.iter().map(|n| format!("        {n}\n")).collect();
    let served: Vec<String> = s.server.served_by(scope).iter().map(|(n, reach)| format!("        {} ({})", n.object, if *reach == Reach::Up { "UP" } else { "DOWN" })).collect();
    format!("Administered by:\n{names}Served by CHSs:\n{}", served.join("\n"))
}

fn show_domain(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Name", Typed::Name)?;
    let n = parse(s, &format!("x:{typed}"));
    let db = s.server.chs.clone();
    if !db.domain_exists(&n.organization, &n.domain) {
        return s.say(&format!("Warning:  No Domain named {}:{} is registered.", n.domain, n.organization)).map_err(Stop::from);
    }
    // Services counts the domain's own files (5000 bytes) with its objects.
    let pages = db.domain_size(&n.organization, &n.domain).unwrap_or(0).saturating_add(5000).div_ceil(512);
    let text = administration(s, &Scope::Domain(n.organization, n.domain));
    s.say(&format!("Size = {pages} pages.\n{text}")).map_err(Stop::from)
}

fn show_organization(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Name", Typed::Name)?;
    let org = if typed.is_empty() { default(s).organization } else { typed };
    if !s.server.chs.organization_exists(&org) {
        return s.say(&format!("Warning:  No Organization named {org} is registered.")).map_err(Stop::from);
    }
    let text = administration(s, &Scope::Organization(org));
    s.say(&text).map_err(Stop::from)
}

/// Grant or revoke administrators of a domain or organization, shown as
/// `what`.  The name may be a pattern or one not registered (SDS 14
/// `ChangeAccessInternal`), so a deleted user can be taken off.
fn change_access(s: &mut Session, scope: Scope, what: &str) -> Outcome {
    let typed = ask_name(s, "Name", Typed::Member)?;
    if typed.is_empty() {
        return Ok(());
    }
    let who = resolve(s, parse(s, &typed));
    let admin = s.confirm("Admin Access?")?;
    let db = s.server.chs.clone();
    if !admin && !s.genesis() {
        if me(s).is_some_and(|m| m.same(&who)) {
            return s.say("Problem:  Cannot delete self from access list.").map_err(Stop::from);
        }
        let admins = match db.acl(&scope, AccessList::Administrators) {
            Ok(v) => v,
            Err(e) => return say_problem(s, &e),
        };
        if matches!(admins.as_slice(), [last] if last.same(&who)) {
            match scope {
                Scope::Organization(_) => return s.say("Problem: You cannot delete the last administrator for an organization.").map_err(Stop::from),
                // The organization's administrators still have the domain.
                Scope::Domain(..) | Scope::Property(..) => s.say("Warning: The last administrator for this domain has been deleted.")?,
            }
        }
    }
    match db.set_acl(&scope, AccessList::Administrators, &who, admin) {
        Ok(false) => s.say(UNCHANGED).map_err(Stop::from),
        Ok(true) => s.say(&format!("Done. {who} {} Admin access to {what}.", if admin { "granted" } else { "revoked" })).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

fn change_domain_access(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Domain Name", Typed::Name)?;
    let n = parse(s, &format!("x:{typed}"));
    if !s.server.chs.domain_exists(&n.organization, &n.domain) {
        return s.say(&format!("Domain {}:{} does not exist.", n.domain, n.organization)).map_err(Stop::from);
    }
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    change_access(s, Scope::Domain(n.organization.clone(), n.domain.clone()), &format!("{}:{}", n.domain, n.organization))
}

fn change_organization_access(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Organization Name", Typed::Name)?;
    let org = if typed.is_empty() { default(s).organization } else { typed };
    if !s.server.chs.organization_exists(&org) {
        return s.say(&format!("Organization {org} does not exist.")).map_err(Stop::from);
    }
    if !s.genesis() && !me(s).is_some_and(|m| s.server.chs.administers_organization(&m, &org)) {
        return denied(s);
    }
    change_access(s, Scope::Organization(org.clone()), &format!("::{org}"))
}

// --- Users ---

/// The names a user goes by, asked until nobody has them: a new user, or
/// none when both are left empty.
fn ask_new_user(s: &mut Session) -> Result<Option<Name>, Stop> {
    loop {
        let first = ask_name(s, "First Name (and Middle Name, if desired)", Typed::Part)?;
        let last = ask_name(s, "Last Name", Typed::Part)?;
        let full = [first.as_str(), last.as_str()].iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" ");
        if full.is_empty() {
            return Ok(None);
        }
        if full.len() > chs::MAX_OBJECT {
            s.say("First, Middle, and Last names together (including blanks) must total 40 characters or less.")?;
            continue;
        }
        let user = parse(s, &full);
        if !taken(s, &user)? {
            return Ok(Some(user));
        }
    }
}

/// Add User (Services 11.2 `ChSvcAddOrChangeUser`): a No to the
/// information asks for it all again, and the "Home" File Service of the
/// user before is offered to the next.
fn add_user(s: &mut Session) -> Outcome {
    let mut last_home = String::new();
    loop {
        let Some(user) = ask_new_user(s)? else { return Ok(()) };
        if !may(s, &user.organization, &user.domain) {
            return denied(s);
        }
        let password = s.ask_with("Password", Echo::Hidden)?;
        let description = s.ask("Description")?;
        let home = ask_name_default(s, "\"Home\" File Service", Typed::Name, &last_home)?;
        let mut aliases: Vec<Name> = Vec::new();
        while let Some(a) = ask_new(s, "Alias")? {
            aliases.push(a);
        }
        last_home.clone_from(&home);
        let home = (!home.is_empty()).then(|| parse(s, &home));
        if let Some(h) = &home {
            find_kind(s, h, property::FILE_SERVICE)?;
        }
        if !s.confirm("Confirm this User information?")? {
            continue;
        }
        let db = s.server.chs.clone();
        if let Err(e) = xns::add_user(&db, &user, &password, home.as_ref(), &description) {
            return say_problem(s, &e);
        }
        for a in &aliases {
            match db.create_alias(a, &user) {
                // The same alias typed twice is there already.
                Ok(_) | Err(Error::Update { problem: UpdateProblem::NoChange, .. }) => {}
                Err(e) => say_problem(s, &e)?,
            }
        }
        s.say(&format!("Done.  {user} (User) added."))?;
        if !s.confirm("Add another User?")? {
            return Ok(());
        }
    }
}

/// Change User: the description and home File Service it has are offered,
/// and nothing changes until they are confirmed.
fn change_user(s: &mut Session) -> Outcome {
    let Some(user) = ask_kind(s, "Name", property::USER)? else { return Ok(()) };
    if !may(s, &user.organization, &user.domain) {
        return denied(s);
    }
    s.say(&format!("Changing User: {user}."))?;
    let db = s.server.chs.clone();
    let was = description(s, &user, property::USER);
    let new = s.ask_default("Description", &was)?;
    let home = home_file_service(s, &user).map(|h| h.to_string()).unwrap_or_default();
    let typed = ask_name_default(s, "\"Home\" File Service", Typed::Name, &home)?;
    let home = (!typed.is_empty()).then(|| parse(s, &typed));
    if let Some(h) = &home {
        find_kind(s, h, property::FILE_SERVICE)?;
    }
    if !s.confirm("Confirm this User information?")? {
        return Ok(());
    }
    match db.set_item(&user, property::USER, &chs::string_item(&new)).and_then(|_| xns::set_home(&db, &user, home.as_ref())) {
        Ok(_) => s.say(&format!("Done.  {user} (User) changed.")).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

/// Change Password: the user logged on's own when no name is typed.
fn change_password(s: &mut Session) -> Outcome {
    let mine = me(s);
    let user = loop {
        let typed = ask_name(s, "Name", Typed::Name)?;
        let named = if typed.is_empty() { mine.clone() } else { Some(parse(s, &typed)) };
        let Some(named) = named else { return Ok(()) };
        if let Some(user) = find_kind(s, &named, property::USER)? {
            break user;
        }
        if typed.is_empty() {
            return Ok(());
        }
    };
    let own = mine.as_ref().is_some_and(|m| m.same(&user));
    if !own && !may(s, &user.organization, &user.domain) {
        return s.say("Problem: You must be a Domain Administrator to change passwords other than your own.").map_err(Stop::from);
    }
    s.say(&format!("Changing User: {user}."))?;
    let password = s.ask_with("Password", Echo::Hidden)?;
    if !s.confirm("Confirm new password?")? {
        return Ok(());
    }
    match s.server.chs.set_password(&user, &password) {
        Ok(()) => s.say("Done. Password changed.").map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

fn show_user(s: &mut Session) -> Outcome {
    let Some(user) = ask_kind(s, "Name", property::USER)? else { return Ok(()) };
    let db = s.server.chs.clone();
    let mut out = format!("Full Name: {user}\nDescription: {}\n", description(s, &user, property::USER));
    let home = home_file_service(s, &user).map(|h| h.to_string()).unwrap_or_default();
    out.push_str(&format!("Home File Service: {home}\n"));
    for m in crate::mail::registration::servers_of(&db, &user) {
        out.push_str(&format!("Mail Service: {m}\n"));
    }
    for a in db.aliases_of(&user).map(|(_, v)| v).unwrap_or_default() {
        out.push_str(&format!("Alias: {a}\n"));
    }
    s.term.put(&out).map_err(Stop::from)
}

/// The home File Service a user has, if any.
fn home_file_service(s: &Session, user: &Name) -> Option<Name> {
    let (_, w) = s.server.chs.retrieve_item(user, property::USER_DATA).ok()?;
    home_of(&w).filter(|h| !h.object.is_empty())
}

/// The file service a UserDataValue names.
pub(crate) fn home_of(w: &[u16]) -> Option<Name> {
    crate::chs::item_name(w.get(1..)?)
}

/// Add Workstation: a workstation may be entered without its numbers,
/// which Services 11.2 and SDS 14 insist on.
fn add_workstation(s: &mut Session) -> Outcome {
    s.manual_registration = false;
    loop {
        let Some(n) = ask_new(s, "Name")? else { return Ok(()) };
        if !may(s, &n.organization, &n.domain) {
            return denied(s);
        }
        let address = ask_address(s, None, Blank::Allowed)?;
        let description = s.ask("Description")?;
        if !s.confirm("Confirm this Workstation information?")? {
            continue;
        }
        let db = s.server.chs.clone();
        match xns::add_workstation(&db, &n, &description).and_then(|n| set_address(&db, &n, address)) {
            Ok(()) => s.say(&format!("Done.  {n} (Workstation) added."))?,
            Err(e) => return say_problem(s, &e),
        }
        if !s.confirm("Add another Workstation?")? {
            return Ok(());
        }
    }
}

/// What Change Workstation asks after the Clock Offset workaround.
pub(super) const OFFSET_PROMPT: &str = "Offset from the server's clock (y mo d h m s)";

fn change_workstation(s: &mut Session) -> Outcome {
    s.manual_registration = false;
    let Some(n) = ask_kind(s, "Name", property::WORKSTATION)? else { return Ok(()) };
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    s.say(&format!("Changing Workstation: {n}."))?;
    let address = ask_address(s, address_of(s, &n), Blank::Allowed)?;
    let was = description(s, &n, property::WORKSTATION);
    let new = s.ask_default("Description", &was)?;
    let db = s.server.chs.clone();
    // Drongo's own: what its services do differently for the machine, known
    // to them by its processor number.
    let mut w = Workstation::default();
    if let Some((_, host)) = address {
        w = db.workstation(&n).unwrap_or_default();
        w.processor = Some(host);
        let had = std::mem::take(&mut w.workarounds);
        for &a in Workaround::ALL {
            if s.confirm_default(&format!("{}?", a.name()), had.contains(&a))? {
                w.workarounds.push(a);
            }
        }
        if w.workarounds.contains(&Workaround::ClockOffset) {
            let was = w.clock.map_or(ClockOffset::Y2K, |c| c.offset).to_string();
            let now = s.server.now();
            w.clock = s.ask_until(OFFSET_PROMPT, &was, |t| {
                let mut new = w.clone();
                let offset = ClockOffset::parse(t).ok_or("Invalid clock offset")?;
                if new.set_offset(offset, now) { Ok(new.clock) } else { Err("Clock offset is too large") }
            })?;
        }
    }
    if !s.confirm("Confirm this Workstation information?")? {
        return Ok(());
    }
    let changed = || {
        let n = db.set_item(&n, property::WORKSTATION, &chs::string_item(&new))?;
        if let Some((net, _)) = address {
            db.set_workstation(&n, net.to_be_bytes(), &w)?;
        }
        set_address(&db, &n, address)
    };
    match changed() {
        Ok(()) => s.say(&format!("Done.  {n} (Workstation) changed.")).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

/// A network and processor number.
pub(crate) type Address = (u32, [u8; 6]);

/// Whether RETURN may leave an address out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Blank {
    Allowed,
    Refused,
}

/// The first address an object has.
pub(crate) fn address_of(s: &Session, n: &Name) -> Option<Address> {
    let (_, item) = s.server.chs.retrieve_item(n, property::ADDRESS_LIST).ok()?;
    show::addresses(&item).first().copied()
}

/// Give an object its address, or leave it as it is.
fn set_address(db: &chs::Database, n: &Name, address: Option<Address>) -> chs::Result<()> {
    let Some((net, host)) = address else { return Ok(()) };
    let at = xns::idp::Addr { net: net.to_be_bytes(), host, socket: xns::COURIER_SOCKET };
    db.set_item(n, property::ADDRESS_LIST, &xns::address_item(at))?;
    if db.retrieve_item(n, property::AUTHENTICATION_LEVEL).is_err() {
        db.set_item(n, property::AUTHENTICATION_LEVEL, &[1, 0])?;
    }
    Ok(())
}

/// Ask for a network and processor number, the ones it has offered.
fn ask_address(s: &mut Session, was: Option<Address>, blank: Blank) -> Result<Option<Address>, Stop> {
    let (net, host) = was.map(|(n, h)| (super::format::number(u64::from(n)), super::format::processor(h))).unwrap_or_default();
    let net = s.ask_until("Network Number", &net, |t| match t {
        "" if blank == Blank::Allowed => Ok(None),
        t => crate::genesis::parse_network(t).map(Some).map_err(|_| "Invalid network number"),
    })?;
    let Some(net) = net else { return Ok(None) };
    let host = s.ask_until("Processor Number", &host, |t| crate::prefix::profile::parse_processor(t).ok_or("Invalid host number"))?;
    Ok(Some((net, host)))
}

// --- Aliases and deletion ---

fn add_alias(s: &mut Session) -> Outcome {
    let Some(target) = ask_object(s, "Add alias for name")? else { return Ok(()) };
    if !may(s, &target.organization, &target.domain) {
        return denied(s);
    }
    s.say(&format!("Adding Alias for {}", target.object))?;
    let db = s.server.chs.clone();
    let existing = db.aliases_of(&target).map(|(_, v)| v).unwrap_or_default();
    if !existing.is_empty() {
        s.say(&format!("Existing aliases are: {}", existing.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")))?;
    }
    while let Some(a) = ask_new(s, "New alias to be added")? {
        match db.create_alias(&a, &target) {
            Ok(_) => s.say(&format!("Done.  {a} now stands for {target}."))?,
            Err(e) => return say_problem(s, &e),
        }
        if !s.confirm("Add another Alias?")? {
            break;
        }
    }
    Ok(())
}

/// Delete Alias: the name is asked until it is an alias.
fn delete_alias(s: &mut Session) -> Outcome {
    let db = s.server.chs.clone();
    let (a, target) = loop {
        let typed = ask_name(s, "Alias", Typed::Name)?;
        if typed.is_empty() {
            return Ok(());
        }
        let a = parse(s, &typed);
        match db.alias_target(&a) {
            Ok(target) => break (a, target),
            Err(_) => s.say(&format!("Warning:  No Alias named {a} is registered."))?,
        }
    };
    if !may(s, &a.organization, &a.domain) {
        return denied(s);
    }
    s.say(&format!("Deleting alias {}, which stands for {target}.", a.object))?;
    if !s.confirm("Confirm?")? {
        return Ok(());
    }
    match db.delete_alias(&a) {
        Ok(_) => s.say("Done.").map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

/// Delete: the name is asked until an object has it.
fn delete(s: &mut Session) -> Outcome {
    let n = loop {
        let typed = ask_name(s, "Name", Typed::Name)?;
        if typed.is_empty() {
            return Ok(());
        }
        let n = parse(s, &typed);
        match s.server.chs.lookup(&n) {
            Ok(found) => break found,
            Err(Error::Argument(ArgumentProblem::NoSuchObject, _)) => s.say(&format!("Warning:  {n} is not registered."))?,
            Err(e) => say_problem(s, &e)?,
        }
    };
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    s.say(&format!("Deleting {n}.  This {} will no longer be registered.", kind_of(s, &n)))?;
    if !s.confirm("Confirm?")? {
        return Ok(());
    }
    match s.server.chs.delete_object(&n) {
        Ok(_) => s.say("Done.").map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

// --- Listing ---

fn list_domains(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Pattern", Typed::Pattern)?;
    let p = parse(s, &format!("x:{}", if typed.is_empty() { "*" } else { &typed }));
    match s.server.chs.domains(&p.organization, &p.domain) {
        Ok(v) if v.is_empty() => s.say(&format!("No Domain matching {}:{} is registered.", p.domain, p.organization)).map_err(Stop::from),
        Ok(v) => s.term.put(&v.iter().map(|(o, d)| format!("{d}:{o}\n")).collect::<String>()).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

fn list_local_domains(s: &mut Session) -> Outcome {
    let v = s.server.chs.domains_served(&s.server.full_name()).unwrap_or_default();
    s.term.put(&v.iter().map(|(o, d)| format!("{d}:{o}\n")).collect::<String>()).map_err(Stop::from)
}

fn list_organizations(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Pattern", Typed::Pattern)?;
    let p = if typed.is_empty() { "*".to_string() } else { typed };
    // The Clearinghouse's own is hidden (SDS 14 `CHReaderImpl.GotATypeHit`).
    match s.server.chs.organizations(&p).map(|mut v| { v.retain(|o| !chs::system::is_glue(o)); v }) {
        Ok(v) if v.is_empty() => s.say(&format!("No Organization matching {p} is registered.")).map_err(Stop::from),
        Ok(v) => s.term.put(&v.iter().map(|o| format!("{o}\n")).collect::<String>()).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

// --- Status and services ---

fn show_status(s: &mut Session) -> Outcome {
    let pages = std::fs::metadata(s.server.prefix.path("chs/config.db")).map(|m| m.len().div_ceil(512)).unwrap_or(0);
    let running = matches!(s.server.state(Service::Clearinghouse), Some(crate::server::Run::Started));
    let mut out = format!(
        "Service is {}\nDatabase: {pages} disk pages used\nBooted: {}\nUptime: {}\nDomains served:\n",
        if running { "started" } else { "stopped" },
        super::format::local_date(s.server.started),
        super::format::uptime(crate::store::now_unix() - s.server.started)
    );
    for (o, d) in s.server.chs.domains_served(&s.server.full_name()).unwrap_or_default() {
        out.push_str(&format!("        {d}:{o}\n"));
    }
    s.term.put(&out).map_err(Stop::from)
}

// --- Manual registration ---

fn enable_manual_registration(s: &mut Session) -> Outcome {
    s.manual_registration = true;
    s.say("Warning:  Use only according to instructions.").map_err(Stop::from)
}

/// What was done to a service registered by hand.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Registered {
    Yes,
    /// The information was not confirmed, or could not be stored.
    No,
}

/// Ask for a service's network and processor numbers and its description
/// (the current ones offered), confirm and register them.
fn register_service(s: &mut Session, n: &Name, property: u32, verb: &str) -> Result<Registered, Stop> {
    let what = name_of_kind(property);
    let db = s.server.chs.clone();
    let address = ask_address(s, address_of(s, n), Blank::Refused)?;
    let was = description(s, n, property);
    let description = s.ask_default("Description", &was)?;
    if !s.confirm(&format!("Confirm this {what} information?"))? {
        return Ok(Registered::No);
    }
    let made = match db.distinguished(n) {
        Some(n) => Ok(n),
        None => db.create_object(n),
    };
    match made.and_then(|n| db.set_item(&n, property, &chs::string_item(&description))).and_then(|n| set_address(&db, &n, address)) {
        Ok(()) => s.say(&format!("Done.  {n} ({what}) {verb}."))?,
        Err(e) => {
            say_problem(s, &e)?;
            return Ok(Registered::No);
        }
    }
    Ok(Registered::Yes)
}

/// Add Print Service and its kin: register a service that cannot
/// register itself (a 9700 Electronic Printing System), after Enable
/// Manual Registration.
fn add_service<const PROPERTY: u32>(s: &mut Session) -> Outcome {
    s.manual_registration = false;
    while let Some(n) = ask_new(s, "Name")? {
        if !may(s, &n.organization, &n.domain) {
            return denied(s);
        }
        // Not confirmed, it is asked for again.
        if register_service(s, &n, PROPERTY, "added")? == Registered::Yes && !s.confirm(&format!("Add another {}?", name_of_kind(PROPERTY)))? {
            break;
        }
    }
    Ok(())
}

fn change_service<const PROPERTY: u32>(s: &mut Session) -> Outcome {
    s.manual_registration = false;
    let Some(n) = ask_kind(s, "Name", PROPERTY)? else { return Ok(()) };
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    s.say(&format!("Changing {}: {n}.", name_of_kind(PROPERTY)))?;
    register_service(s, &n, PROPERTY, "changed").map(|_| ())
}

// --- Backup and Restore (a single Clearinghouse's database, kept in the
// "Clearinghouse" file drawer of a File Service) ---

/// The drawer backups go in.
const BACKUP_DRAWER: &str = "Clearinghouse";

/// The File Service the user names, asked for until it is one that is known
/// (Services 11.2 `ChSvcBackup` entry 4); None for RETURN alone.
fn ask_file_service(s: &mut Session) -> Result<Option<Name>, Stop> {
    let default = s.server.fs.volumes().unwrap_or_default().first().map(|v| v.name.clone()).unwrap_or_default();
    loop {
        let typed = s.ask_default("File Service", &default)?;
        if typed.is_empty() {
            return Ok(None);
        }
        let n = parse(s, &typed);
        let me = who(s);
        if crate::xns::client::clearinghouse::locate(&s.server.client, &s.server.chs, &n, me.as_ref()).is_some() {
            return Ok(Some(n));
        }
        s.say("Name not found.")?;
    }
}

/// The "Clearinghouse" drawer of a File Service, reached; or None, the
/// reason said.
fn backup_drawer(s: &mut Session, service: &Name) -> Result<Option<super::remote::Place>, Stop> {
    s.term.put("Opening connection to File Service ... ")?;
    match super::remote::resolve(s, &format!("({service}){BACKUP_DRAWER}")) {
        Ok(f) => {
            s.say("Done")?;
            Ok(Some(f))
        }
        Err(why) => {
            let why = if why.message() == Unreached::NotFound.message() { "No \"Clearinghouse\" file drawer." } else { why.message() };
            s.say(&format!("Failed!  {why}"))?;
            Ok(None)
        }
    }
}

/// This Clearinghouse Service's name, which names its backup file.
fn service_name(s: &Session) -> String {
    Name::parse(&s.server.name(), &Name::default()).object
}

/// Compare Databases: reconcile the domains this Clearinghouse shares
/// with another, named or (RETURN) given by network address.
fn compare_databases(s: &mut Session) -> Outcome {
    s.say("Warning:  Use only according to instructions.")?;
    let typed = ask_name(s, "Remote CHS name", Typed::Name)?;
    let at = if typed.is_empty() {
        s.say("        Enter Remote CHS address:")?;
        let Some((net, host)) = ask_address(s, None, Blank::Refused)? else { return Ok(()) };
        crate::xns::idp::Addr { net: net.to_be_bytes(), host, socket: crate::xns::COURIER_SOCKET }
    } else {
        let (d, o) = s.server.domain();
        let n = Name::parse(&typed, &Name::new("", &d, &o));
        match crate::xns::client::clearinghouse::locate(&s.server.client, &s.server.chs, &n, who(s).as_ref()) {
            Some((_, at)) => at,
            None => {
                s.say(&format!("Cannot find \"{n}\" in the Clearinghouse."))?;
                return s.say("Database Compare Aborted.").map_err(Stop::from);
            }
        }
    };
    s.say("Comparing Databases.")?;
    let r = crate::xns::client::clearinghouse::Remote::open(&s.server.client, at, who(s)).and_then(|mut r| {
        let o = crate::chs::compare::compare(&s.server.chs, &mut r);
        r.close();
        o
    });
    match r {
        Ok(o) => {
            s.server.log("Clearinghouse Service", &format!("Compare Databases: {} domain(s), {} copied here, {} copied there, {} differing, {} refused.", o.domains, o.pulled, o.pushed, o.differing, o.refused));
            if o.differing > 0 || o.refused > 0 {
                s.say(&format!("Done. {} entries differ and {} could not be copied.", o.differing, o.refused)).map_err(Stop::from)
            } else {
                s.say("Done. Databases are consistent.").map_err(Stop::from)
            }
        }
        Err(_) => s.say("Database Compare Aborted.").map_err(Stop::from),
    }
}

/// The logged-on user as a Clearinghouse client presents them.
fn who(s: &Session) -> Option<crate::xns::client::Who> {
    s.user().and_then(|u| u.key.map(|key| crate::xns::client::Who { name: Name::parse(&u.name, &Name::default()), key }))
}

fn backup(s: &mut Session) -> Outcome {
    let Some(service) = ask_file_service(s)? else { return Ok(()) };
    let Some(mut f) = backup_drawer(s, &service)? else { return Ok(()) };
    s.term.put("Storing this database on the File Service ... ")?;
    let tmp = s.server.prefix.path("chs/backup.tmp");
    let who = super::remote::filing_user(s);
    // Only the copy just stored is kept (Services 11.2 `ChSvcBackup` entry
    // 22, SDS 14 `DeleteOlderCopies`).
    let r = s
        .server
        .chs
        .backup_to(&tmp)
        .map_err(|e| e.to_string())
        .and_then(|()| std::fs::read(&tmp).map_err(|e| e.to_string()))
        .and_then(|data| f.store_version(&service_name(s), &data, s.server.file_time(), who, 1).map_err(String::from));
    let _ = std::fs::remove_file(&tmp);
    f.finish();
    match r {
        Ok(()) => {
            s.say("Done")?;
            s.server.log("Clearinghouse Service", "Database backed up.");
            s.say("Database backed up.").map_err(Stop::from)
        }
        Err(why) => s.say(&format!("Failed!  {why}")).map_err(Stop::from),
    }
}

/// A restore that got no database: why, and that nothing changed.
fn not_restored(s: &mut Session, why: &str) -> Outcome {
    s.say(&format!("Failed!  {why}"))?;
    s.say("Clearinghouse Service still running with old database.").map_err(Stop::from)
}

fn restore(s: &mut Session) -> Outcome {
    let Some(service) = ask_file_service(s)? else { return Ok(()) };
    s.say("Enter the name of the service to be restored.")?;
    let name = s.ask_default("Service name", &service_name(s))?;
    let Some(mut f) = backup_drawer(s, &service)? else { return Ok(()) };
    s.term.put("Retrieving database from the File Service ... ")?;
    let Some(file) = f.highest(&name) else {
        f.finish();
        return not_restored(s, "No backed up database for this domain on given File Service.");
    };
    let tmp = s.server.prefix.path("chs/restore.tmp");
    let got = f.read_to(&file, &tmp).map_err(|e| e.to_string());
    f.finish();
    if let Err(e) = got {
        return not_restored(s, &e);
    }
    s.say("Done")?;
    s.say("Restarting the Clearinghouse Service with the new database.")?;
    let r = s.server.chs.restore_from(&tmp);
    let _ = std::fs::remove_file(&tmp);
    match r {
        Ok(()) => {
            s.server.log("Clearinghouse Service", "Database restored.");
            s.say("Database restored.").map_err(Stop::from)
        }
        Err(_) => {
            s.say("The database that was restored is corrupt.")?;
            s.say("Clearinghouse Service still running with old database.").map_err(Stop::from)
        }
    }
}

#[cfg(test)]
mod tests;
