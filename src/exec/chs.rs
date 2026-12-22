//! The Clearinghouse Service context (CHS): the commands of the
//! Clearinghouse Service booklet and the Services 11 messages.

use super::{Access, Command, Echo, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{self, property, AccessList, ArgumentProblem, Error, Name, Scope, UpdateProblem};
use crate::chs::workstation::{Workaround, Workstation};
use crate::xns;
use groups::*;
use show::{kind_of, name_of_kind};

mod groups;
mod show;

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Service::Clearinghouse), access, when, run }
}

fn any(_: &Session) -> bool {
    true
}

/// After Enable Manual Registration, for one manual registration command.
fn manual(s: &Session) -> bool {
    s.manual_registration
}

pub static COMMANDS: &[Command] = &[
    cmd("Backup", Access::Enabled, any, backup),
    cmd("Enable Manual Registration", Access::Enabled, any, enable_manual_registration),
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

/// The Services 11 text for a Clearinghouse problem.
pub fn problem(e: &Error) -> String {
    match e {
        Error::Argument(p, _) => match p {
            ArgumentProblem::IllegalProperty => "illegalPropertyID".into(),
            ArgumentProblem::IllegalOrganizationName => "Problem: Malformed Organization name".into(),
            ArgumentProblem::IllegalDomainName => "Problem: Malformed Domain name".into(),
            ArgumentProblem::IllegalObjectName => "Problem: Malformed name".into(),
            ArgumentProblem::NoSuchOrganization => "Problem: No such Organization".into(),
            ArgumentProblem::NoSuchDomain => "Problem: No such Domain".into(),
            ArgumentProblem::NoSuchObject => "Problem: No such registered object".into(),
        },
        Error::Property(chs::PropertyProblem::Missing, _) => "propertyIDNotFound".into(),
        Error::Property(chs::PropertyProblem::WrongType, _) => "wrongPropertyType".into(),
        Error::Update { problem: UpdateProblem::DatabaseOverflow, .. } => "Problem: The database is full".into(),
        Error::Update { problem: UpdateProblem::OutOfDate, .. } => "outOfDate".into(),
        Error::Update { problem: UpdateProblem::ObjectOverflow, .. } => "overflowOfName".into(),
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
}

/// Whether a typed name has none of the characters the Executive refuses:
/// controls, `[ ] < > # , ;`, `*` unless a pattern is asked for (and then
/// only before the first `:`), and `:` in a part on its own.
fn legal_name(typed: &str, how: Typed) -> bool {
    let mut first_part = true;
    typed.chars().all(|c| match c {
        c if (c as u32) < 32 => false,
        '[' | ']' | '<' | '>' | '#' | ',' | ';' => false,
        '*' => how == Typed::Pattern && first_part,
        ':' => {
            first_part = false;
            how != Typed::Part
        }
        _ => true,
    })
}

const REFUSED: &str = "Name may not contain any of these characters:  * [ ] < > # , ; :";

/// Ask for a name until one without refused characters is typed.
fn ask_name(s: &mut Session, prompt: &str, how: Typed) -> Result<String, Stop> {
    loop {
        let typed = s.ask(prompt)?;
        if legal_name(&typed, how) {
            return Ok(typed);
        }
        s.say(REFUSED)?;
    }
}

/// Ask for a name and find the object it names (an alias is followed).
fn ask_object(s: &mut Session, prompt: &str) -> Result<Option<Name>, Stop> {
    let typed = ask_name(s, prompt, Typed::Name)?;
    if typed.is_empty() {
        return Ok(None);
    }
    let n = parse(s, &typed);
    match s.server.chs.lookup(&n) {
        Ok(found) => Ok(Some(found)),
        Err(Error::Argument(ArgumentProblem::NoSuchObject, _)) => {
            s.say(&format!("{n} is not registered."))?;
            Ok(None)
        }
        Err(e) => {
            say_problem(s, &e)?;
            Ok(None)
        }
    }
}

/// Ask for an object of the kind `property` makes one; anything else, and
/// a name nothing has, is no such object registered.
fn ask_kind(s: &mut Session, prompt: &str, property: u32) -> Result<Option<Name>, Stop> {
    let typed = ask_name(s, prompt, Typed::Name)?;
    if typed.is_empty() {
        return Ok(None);
    }
    find_kind(s, &parse(s, &typed), property)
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
    let typed = ask_name(s, "Domain Name", Typed::Name)?;
    let n = parse(s, &format!("x:{typed}"));
    let db = s.server.chs.clone();
    if !db.organization_exists(&n.organization) {
        s.say(&format!("Organization {} does not exist.", n.organization))?;
        if !s.confirm(&format!("Creating new Organization {} on this CHS. Confirm?", n.organization))? {
            return Ok(());
        }
        // SDS asks here for a password derived from the organization's
        // name. Drongo deliberately asks for none (owner's instruction).
        if let Err(e) = db.create_organization(&n.organization) {
            return say_problem(s, &e);
        }
        // The user who adds an organization administers it
        // (SDS 14 `ChSvcDatabase.AddOrgAndDomainToDatabase`).
        if let Some(m) = me(s) {
            if let Err(e) = db.set_acl(&Scope::Organization(n.organization.clone()), AccessList::Administrators, &m, true) {
                return say_problem(s, &e);
            }
        }
    } else if !s.genesis() && !me(s).is_some_and(|m| db.administers_organization(&m, &n.organization)) {
        return denied(s);
    }
    if db.domain_exists(&n.organization, &n.domain) {
        return s.say(&format!("Domain {}:{} is already served by this machine.", n.domain, n.organization)).map_err(Stop::from);
    }
    s.say(&format!("Domain {}:{} does not exist.", n.domain, n.organization))?;
    if !s.confirm(&format!("Creating new Domain {}:{} on this CHS. Confirm?", n.domain, n.organization))? {
        return Ok(());
    }
    match db.create_domain(&n.organization, &n.domain) {
        Ok(_) => {
            // And the domain it adds.
            if let Some(m) = me(s) {
                if let Err(e) = db.set_acl(&Scope::Domain(n.organization.clone(), n.domain.clone()), AccessList::Administrators, &m, true) {
                    return say_problem(s, &e);
                }
            }
            s.say("Done").map_err(Stop::from)
        }
        Err(e) => say_problem(s, &e),
    }
}

fn delete_domain(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Domain Name", Typed::Name)?;
    let n = parse(s, &format!("x:{typed}"));
    let db = s.server.chs.clone();
    if !db.domain_exists(&n.organization, &n.domain) {
        return s.say(&format!("Domain {}:{} is not served by this machine.", n.domain, n.organization)).map_err(Stop::from);
    }
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    if !s.confirm(&format!("Deleting Domain {}:{} from this CHS.  Confirm?", n.domain, n.organization))? {
        return Ok(());
    }
    s.say(&format!("Warning:  This is the only copy of Domain {}:{}", n.domain, n.organization))?;
    if !s.confirm("Confirm destruction of this domain?")? {
        return Ok(());
    }
    match db.delete_domain(&n.organization, &n.domain) {
        Ok(()) => s.say("Done").map_err(Stop::from),
        Err(e) => say_problem(s, &e),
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
    Ok(())
}

fn show_default(s: &mut Session) -> Outcome {
    let d = default(s);
    s.say(&format!("Default Domain: {}:{}", d.domain, d.organization)).map_err(Stop::from)
}

fn names_list(v: &[Name]) -> String {
    v.iter().map(|n| format!("    {n}\n")).collect()
}

fn show_domain(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Name", Typed::Name)?;
    let n = parse(s, &format!("x:{typed}"));
    let db = s.server.chs.clone();
    if !db.domain_exists(&n.organization, &n.domain) {
        return s.say(&format!("Domain {}:{} does not exist.", n.domain, n.organization)).map_err(Stop::from);
    }
    // Services counts the domain's own files (5000 bytes) with its objects.
    let pages = db.domain_size(&n.organization, &n.domain).unwrap_or(0).saturating_add(5000).div_ceil(512);
    let admins = db.acl(&Scope::Domain(n.organization.clone(), n.domain.clone()), AccessList::Administrators).unwrap_or_default();
    let text = format!(
        "Size = {} pages.\nAdministered by:\n{}Served by CHSs:\n    {} (UP)",
        pages,
        names_list(&admins),
        s.server.name().split(':').next().unwrap_or("")
    );
    s.say(&text).map_err(Stop::from)
}

fn show_organization(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Organization Name", Typed::Name)?;
    let org = if typed.is_empty() { default(s).organization } else { typed };
    let db = s.server.chs.clone();
    if !db.organization_exists(&org) {
        return s.say(&format!("Organization {org} does not exist.")).map_err(Stop::from);
    }
    let admins = db.acl(&Scope::Organization(org.clone()), AccessList::Administrators).unwrap_or_default();
    let text = format!("Administered by:\n{}Served by CHSs:\n    {} (UP)", names_list(&admins), s.server.name().split(':').next().unwrap_or(""));
    s.say(&text).map_err(Stop::from)
}

/// Grant or revoke administrators of a domain or organization, shown as
/// `what`.  The name may be a pattern or one not registered (SDS 14
/// `ChangeAccessInternal`), so a deleted user can be taken off.
fn change_access(s: &mut Session, scope: Scope, what: &str) -> Outcome {
    let typed = ask_name(s, "Name", Typed::Pattern)?;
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

fn add_user(s: &mut Session) -> Outcome {
    loop {
        let first = ask_name(s, "First Name (and Middle Name, if desired)", Typed::Part)?;
        let last = ask_name(s, "Last Name", Typed::Part)?;
        let full = [first.trim(), last.trim()].iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join(" ");
        if full.len() > chs::MAX_OBJECT {
            s.say("First, Middle, and Last names together (including blanks) must total 40 characters or less.")?;
            continue;
        }
        let user = parse(s, &full);
        if !may(s, &user.organization, &user.domain) {
            return denied(s);
        }
        if taken(s, &user)? {
            return Ok(());
        }
        let password = s.ask_with("Password", Echo::Hidden)?;
        let description = s.ask("Description")?;
        let home = ask_name(s, "\"Home\" File Service", Typed::Name)?;
        let mut aliases = Vec::new();
        loop {
            let a = ask_name(s, "Alias", Typed::Name)?;
            if a.is_empty() {
                break;
            }
            aliases.push(parse(s, &a));
        }
        let home = (!home.is_empty()).then(|| parse(s, &home));
        if let Some(h) = &home {
            find_kind(s, h, property::FILE_SERVICE)?;
        }
        if s.confirm("Confirm this User information?")? {
            let db = s.server.chs.clone();
            match xns::add_user(&db, &user, &password, home.as_ref(), &description) {
                Ok(()) => {
                    for a in &aliases {
                        if let Err(e) = db.create_alias(a, &user) {
                            say_problem(s, &e)?;
                        }
                    }
                    s.say(&format!("Done.  {user} (User) added."))?;
                }
                Err(e) => say_problem(s, &e)?,
            }
        }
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
    let typed = loop {
        let typed = s.ask_default("\"Home\" File Service", &home)?;
        if legal_name(&typed, Typed::Name) {
            break typed;
        }
        s.say(REFUSED)?;
    };
    let home = (!typed.is_empty()).then(|| parse(s, &typed));
    if let Some(h) = &home {
        find_kind(s, h, property::FILE_SERVICE)?;
    }
    if !s.confirm("Confirm this User information?")? {
        return s.say("Database unchanged").map_err(Stop::from);
    }
    match db.set_item(&user, property::USER, &chs::string_item(&new)).and_then(|_| xns::set_home(&db, &user, home.as_ref())) {
        Ok(_) => s.say(&format!("Done.  {user} (User) changed.")).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

fn change_password(s: &mut Session) -> Outcome {
    let mine = me(s);
    let typed = ask_name(s, "Name", Typed::Name)?;
    let named = if typed.is_empty() { mine.clone() } else { Some(parse(s, &typed)) };
    let Some(named) = named else { return Ok(()) };
    let Some(user) = find_kind(s, &named, property::USER)? else { return Ok(()) };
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
    if let Some(h) = home_file_service(s, &user) {
        out.push_str(&format!("Home File Service: {h}\n"));
    }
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
    let bytes: Vec<u8> = w.get(1..)?.iter().flat_map(|x| x.to_be_bytes()).collect();
    Name::read(&mut xns::courier::Reader::new(&bytes)).ok()
}

/// Add Workstation.  The numbers are what SDS 14's `AddWorkstation` asks
/// for besides; a workstation may be entered without them.
fn add_workstation(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Name", Typed::Name)?;
    if typed.is_empty() {
        return Ok(());
    }
    let n = parse(s, &typed);
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    if taken(s, &n)? {
        return Ok(());
    }
    let description = s.ask("Description")?;
    let address = ask_address(s, None, Blank::Allowed)?;
    let db = s.server.chs.clone();
    match xns::add_workstation(&db, &n, &description).and_then(|n| set_address(&db, &n, address)) {
        Ok(()) => s.say(&format!("Done.  {n} (Workstation) added.")).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

fn change_workstation(s: &mut Session) -> Outcome {
    let Some(n) = ask_kind(s, "Name", property::WORKSTATION)? else { return Ok(()) };
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    s.say(&format!("Changing Workstation: {n}."))?;
    let was = description(s, &n, property::WORKSTATION);
    let new = s.ask_default("Description", &was)?;
    let address = ask_address(s, address_of(s, &n), Blank::Allowed)?;
    let db = s.server.chs.clone();
    // Drongo's own: what its services do differently for the machine, known
    // to them by its processor number.
    let mut workarounds = Vec::new();
    if address.is_some() {
        let had = db.workstation(&n).map(|w| w.workarounds).unwrap_or_default();
        for &w in Workaround::ALL {
            if s.confirm_default(&format!("{}?", w.name()), had.contains(&w))? {
                workarounds.push(w);
            }
        }
    }
    if !s.confirm("Confirm this Workstation information?")? {
        return s.say("Database unchanged").map_err(Stop::from);
    }
    let changed = || {
        let n = db.set_item(&n, property::WORKSTATION, &chs::string_item(&new))?;
        if let Some((net, host)) = address {
            db.set_workstation(&n, net.to_be_bytes(), &Workstation { processor: Some(host), workarounds })?;
        }
        set_address(&db, &n, address)
    };
    match changed() {
        Ok(()) => s.say(&format!("Done.  {n} (Workstation) changed.")).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

/// A network and processor number.
type Address = (u32, [u8; 6]);

/// Whether RETURN may leave an address out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Blank {
    Allowed,
    Refused,
}

/// The first address an object has.
fn address_of(s: &Session, n: &Name) -> Option<Address> {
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
    let net = loop {
        let t = s.ask_default("Network Number", &net)?;
        if t.is_empty() && blank == Blank::Allowed {
            return Ok(None);
        }
        match crate::genesis::parse_network(&t) {
            Ok(v) => break v,
            Err(why) => s.say(why)?,
        }
    };
    loop {
        let t = s.ask_default("Processor Number", &host)?;
        match crate::prefix::profile::parse_processor(&t) {
            Some(h) => return Ok(Some((net, h))),
            None => s.say("Invalid processor number.")?,
        }
    }
}

// --- Aliases and deletion ---

fn add_alias(s: &mut Session) -> Outcome {
    let Some(target) = ask_object(s, "Add alias for name")? else { return Ok(()) };
    if !may(s, &target.organization, &target.domain) {
        return denied(s);
    }
    s.say(&format!("Adding alias for {}", target.object))?;
    let db = s.server.chs.clone();
    let existing = db.aliases_of(&target).map(|(_, v)| v).unwrap_or_default();
    if !existing.is_empty() {
        s.say(&format!("Existing aliases are: {}", existing.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")))?;
    }
    loop {
        let typed = ask_name(s, "New alias to be added", Typed::Name)?;
        if typed.is_empty() {
            return Ok(());
        }
        let a = parse(s, &typed);
        if !taken(s, &a)? {
            match db.create_alias(&a, &target) {
                Ok(_) => s.say(&format!("Done. {a} now stands for {target}."))?,
                Err(e) => say_problem(s, &e)?,
            }
        }
        if !s.confirm("Add another Alias?")? {
            return Ok(());
        }
    }
}

fn delete_alias(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Alias", Typed::Name)?;
    let a = parse(s, &typed);
    let db = s.server.chs.clone();
    let Ok(target) = db.alias_target(&a) else { return s.say(&format!("Warning:  {a} is not registered.")).map_err(Stop::from) };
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

fn delete(s: &mut Session) -> Outcome {
    let Some(n) = ask_object(s, "Name")? else { return Ok(()) };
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
    let v = s.server.chs.all_domains().unwrap_or_default();
    s.term.put(&v.iter().map(|(o, d)| format!("{d}:{o}\n")).collect::<String>()).map_err(Stop::from)
}

fn list_organizations(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Pattern", Typed::Pattern)?;
    let p = if typed.is_empty() { "*".to_string() } else { typed };
    match s.server.chs.organizations(&p) {
        Ok(v) if v.is_empty() => s.say(&format!("No Organization matching {p} is registered.")).map_err(Stop::from),
        Ok(v) => s.term.put(&v.iter().map(|o| format!("{o}\n")).collect::<String>()).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

// --- Status and services ---

fn show_status(s: &mut Session) -> Outcome {
    let up = crate::store::now_unix() - s.server.started;
    let pages = std::fs::metadata(s.server.prefix.path("chs/config.db")).map(|m| m.len().div_ceil(512)).unwrap_or(0);
    let running = matches!(s.server.state(Service::Clearinghouse), Some(crate::server::Run::Started));
    let mut out = format!(
        "Service is {}\nDatabase: {pages} disk pages used\nBooted: {}\nUptime: {}:{:02}:{:02}\nDomains served:\n",
        if running { "started" } else { "stopped" },
        super::format::date(crate::time::DateTime::from_unix(s.server.started + crate::time::host_utc_offset())),
        up / 3600,
        up / 60 % 60,
        up % 60
    );
    for (o, d) in s.server.chs.all_domains().unwrap_or_default() {
        out.push_str(&format!("    {d}:{o}\n"));
    }
    s.term.put(&out).map_err(Stop::from)
}

// --- Manual registration ---

fn enable_manual_registration(s: &mut Session) -> Outcome {
    s.manual_registration = true;
    s.say("Done.").map_err(Stop::from)
}

/// Ask for a service's description, network and processor numbers (the
/// current ones offered), confirm and register them.
fn register_service(s: &mut Session, n: &Name, property: u32, verb: &str) -> Outcome {
    let what = name_of_kind(property);
    let db = s.server.chs.clone();
    let was = description(s, n, property);
    let description = s.ask_default("Description", &was)?;
    let address = ask_address(s, address_of(s, n), Blank::Refused)?;
    if !s.confirm(&format!("Confirm this {what} information?"))? {
        return s.say("Database unchanged").map_err(Stop::from);
    }
    let made = match db.distinguished(n) {
        Some(n) => Ok(n),
        None => db.create_object(n),
    };
    match made.and_then(|n| db.set_item(&n, property, &chs::string_item(&description))).and_then(|n| set_address(&db, &n, address)) {
        Ok(()) => s.say(&format!("Done.  {n} ({what}) {verb}.")).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

/// Add Print Service and its kin: register a service that cannot
/// register itself (a 9700 Electronic Printing System), after Enable
/// Manual Registration.
fn add_service<const PROPERTY: u32>(s: &mut Session) -> Outcome {
    s.manual_registration = false;
    let typed = ask_name(s, "Name", Typed::Name)?;
    if typed.is_empty() {
        return Ok(());
    }
    let n = parse(s, &typed);
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    if taken(s, &n)? {
        return Ok(());
    }
    register_service(s, &n, PROPERTY, "added")
}

fn change_service<const PROPERTY: u32>(s: &mut Session) -> Outcome {
    s.manual_registration = false;
    let Some(n) = ask_kind(s, "Name", PROPERTY)? else { return Ok(()) };
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    register_service(s, &n, PROPERTY, "changed")
}

// --- Backup and Restore (a single Clearinghouse's database, kept in the
// "Clearinghouse" file drawer of a File Service) ---

/// The drawer backups go in.
const BACKUP_DRAWER: &str = "Clearinghouse";

/// The "Clearinghouse" drawer of the File Service the user names, or the
/// reason it cannot be had.
fn backup_drawer(s: &mut Session) -> Result<Option<super::remote::Place>, Stop> {
    let (d, o) = s.server.domain();
    let default = s.server.fs.volumes().unwrap_or_default().first().map(|v| v.name.clone()).unwrap_or_default();
    let typed = s.ask_default("File Service", &default)?;
    if typed.is_empty() {
        return Ok(None);
    }
    let n = Name::parse(&typed, &Name::new("", &d, &o));
    s.term.put("Opening connection to File Service ... ")?;
    match super::remote::resolve(s, &format!("({n}){BACKUP_DRAWER}")) {
        Ok(f) => {
            s.say("Done")?;
            Ok(Some(f))
        }
        Err("File not found.") => {
            s.say("Failed!  No \"Clearinghouse\" file drawer.")?;
            Ok(None)
        }
        Err(why) => {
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
        let a = s.ask("Enter Remote CHS address")?;
        match super::format::parse_address(&a) {
            Some((net, host)) => crate::xns::idp::Addr { net: net.to_be_bytes(), host, socket: crate::xns::COURIER_SOCKET },
            None => return s.say("Database Compare Aborted.").map_err(Stop::from),
        }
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
    let Some(mut f) = backup_drawer(s)? else { return s.say("Could not complete backup.").map_err(Stop::from) };
    s.term.put("Storing this database on the File Service ... ")?;
    let tmp = s.server.prefix.path("chs/backup.tmp");
    let who = super::remote::filing_user(s);
    let r = s
        .server
        .chs
        .backup_to(&tmp)
        .map_err(|e| e.to_string())
        .and_then(|()| std::fs::read(&tmp).map_err(|e| e.to_string()))
        .and_then(|data| f.store_version(&service_name(s), &data, s.server.file_time(), who, 2));
    let _ = std::fs::remove_file(&tmp);
    f.finish();
    match r {
        Ok(()) => {
            s.say("Done")?;
            s.server.log("Clearinghouse Service", "Database backed up.");
            s.say("Database backed up.").map_err(Stop::from)
        }
        Err(why) => {
            s.say(&format!("Failed!  {why}"))?;
            s.say("Could not complete backup.").map_err(Stop::from)
        }
    }
}

fn restore(s: &mut Session) -> Outcome {
    let Some(mut f) = backup_drawer(s)? else { return s.say("Database not restored.").map_err(Stop::from) };
    s.say("Enter the name of the service to be restored.")?;
    let name = s.ask_default("Service name", &service_name(s))?;
    let Some(file) = f.highest(&name) else {
        f.finish();
        s.say("No backed up database for this domain on given File Service.")?;
        return s.say("Database not restored.").map_err(Stop::from);
    };
    s.term.put("Retrieving database from the File Service ... ")?;
    let tmp = s.server.prefix.path("chs/restore.tmp");
    let got = f.read(&file).and_then(|data| crate::fs::write_atomic(&tmp, &data).map_err(|e| e.to_string()));
    f.finish();
    if let Err(e) = got {
        s.say(&format!("Failed!  {e}"))?;
        return s.say("Could not complete restore.").map_err(Stop::from);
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
