//! The Clearinghouse Service context (CHS): the commands of the
//! Clearinghouse Service booklet and the Services 11 messages.

use super::{Access, Command, Echo, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{self, property, AccessList, ArgumentProblem, Error, Name, Scope, UpdateProblem};
use crate::chs::workstation::{Workaround, Workstation};
use crate::xns;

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
    cmd("Add Print Service", Access::Enabled, manual, add_print_service),
    cmd("Add User", Access::Enabled, any, add_user),
    cmd("Add Workstation", Access::Enabled, any, add_workstation),
    cmd("Change Default", Access::LoggedOn, any, change_default),
    cmd("Compare Databases", Access::Enabled, any, compare_databases),
    cmd("Change Domain Access", Access::Enabled, any, change_domain_access),
    cmd("Change Group Access", Access::LoggedOn, any, change_group_access),
    cmd("Change Organization Access", Access::Enabled, any, change_organization_access),
    cmd("Change Password", Access::LoggedOn, any, change_password),
    cmd("Change Print Service", Access::Enabled, manual, change_print_service),
    cmd("Change User", Access::Enabled, any, change_user),
    cmd("Change Workstation", Access::Enabled, any, change_workstation),
    cmd("Delete", Access::Enabled, any, delete),
    cmd("Delete Alias", Access::Enabled, any, delete_alias),
    cmd("Delete Domain", Access::Enabled, any, delete_domain),
    cmd("Delete Member", Access::LoggedOn, any, delete_member),
    cmd("List Aliases", Access::LoggedOn, any, list_aliases),
    cmd("List Domains", Access::LoggedOn, any, list_domains),
    cmd("List Local Domains", Access::LoggedOn, any, list_local_domains),
    cmd("List Local Organizations", Access::LoggedOn, any, list_organizations),
    cmd("List Groups", Access::LoggedOn, any, list_groups),
    cmd("List Members", Access::LoggedOn, any, list_members),
    cmd("List Organizations", Access::LoggedOn, any, list_organizations),
    cmd("List Users", Access::LoggedOn, any, list_users),
    cmd("List Workstations", Access::LoggedOn, any, list_workstations),
    cmd("List Servers", Access::Anyone, any, list_servers),
    cmd("List Clearinghouse Services", Access::Anyone, any, list_clearinghouses),
    cmd("List File Services", Access::Anyone, any, list_file_services),
    cmd("List Print Services", Access::Anyone, any, list_print_services),
    cmd("List Mail Services", Access::Anyone, any, list_mail_services),
    cmd("List External Communication Services", Access::Anyone, any, list_ecs),
    cmd("List Internetwork Routing Services", Access::Anyone, any, list_irs),
    cmd("List Interactive Terminal Services", Access::Anyone, any, list_its),
    cmd("Show Default", Access::LoggedOn, any, show_default),
    cmd("Show Domain", Access::LoggedOn, any, show_domain),
    cmd("Show Group Access", Access::LoggedOn, any, show_group_access),
    cmd("Show Organization", Access::LoggedOn, any, show_organization),
    cmd("Show Status", Access::Anyone, any, show_status),
    cmd("Show User", Access::LoggedOn, any, show_user),
    cmd("Show Workstation", Access::LoggedOn, any, show_workstation),
    cmd("Show File Service", Access::LoggedOn, any, show_file_service),
    cmd("Show Print Service", Access::LoggedOn, any, show_print_service),
    cmd("Show Mail Service", Access::LoggedOn, any, show_mail_service),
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

/// Ask for a name until one without refused characters is typed.
fn ask_name(s: &mut Session, prompt: &str, how: Typed) -> Result<String, Stop> {
    loop {
        let typed = s.ask(prompt)?;
        if legal_name(&typed, how) {
            return Ok(typed);
        }
        s.say("Name may not contain any of these characters:  * [ ] < > # , ; :")?;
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

fn denied(s: &mut Session) -> Outcome {
    s.say("Problem: Insufficient access privileges").map_err(Stop::from)
}

fn kind_of(s: &Session, n: &Name) -> &'static str {
    let props = s.server.chs.properties(n).map(|(_, p)| p).unwrap_or_default();
    let has = |p| props.contains(&p);
    if has(property::USER) {
        "User"
    } else if has(property::USER_GROUP) {
        "Group"
    } else if has(property::WORKSTATION) {
        "Workstation"
    } else if has(property::CLEARINGHOUSE_SERVICE) || has(property::FILE_SERVICE) || has(property::PRINT_SERVICE) || has(property::MAIL_SERVICE) {
        "Server"
    } else {
        "object"
    }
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
    let objects = db.list_objects(&Name::new("*", &n.domain, &n.organization), property::ALL).map(|v| v.len()).unwrap_or(0);
    let admins = db.acl(&Scope::Domain(n.organization.clone(), n.domain.clone()), AccessList::Administrators).unwrap_or_default();
    let text = format!(
        "Size = {} pages.\nAdministered by:\n{}Served by CHSs:\n    {} (UP)",
        objects.div_ceil(4).max(1),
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

/// Grant or revoke administrators of a domain or organization.
fn change_access(s: &mut Session, scope: Scope, what: String) -> Outcome {
    let Some(who) = ask_object(s, "Name")? else { return Ok(()) };
    let admin = s.confirm("Admin Access?")?;
    match s.server.chs.set_acl(&scope, AccessList::Administrators, &who, admin) {
        Ok(_) if admin => s.say(&format!("Done. {who} granted Admin access to {what}.")).map_err(Stop::from),
        Ok(_) => s.say(&format!("Done. {who} revoked Admin access to {what}.")).map_err(Stop::from),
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
    change_access(s, Scope::Domain(n.organization.clone(), n.domain.clone()), format!("{}:{}", n.domain, n.organization))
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
    change_access(s, Scope::Organization(org.clone()), org)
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
        if let Ok(existing) = s.server.chs.lookup(&user) {
            s.say(&format!("{existing} is already a registered {}.", kind_of(s, &existing)))?;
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
            let registered = s.server.chs.retrieve_item(h, property::FILE_SERVICE).is_ok();
            if !registered {
                s.say(&format!("Warning:  No File Service named {h} is registered."))?;
            }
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

fn change_user(s: &mut Session) -> Outcome {
    let Some(user) = ask_object(s, "Name")? else { return Ok(()) };
    if !may(s, &user.organization, &user.domain) {
        return denied(s);
    }
    s.say(&format!("Changing User: {user}."))?;
    let db = s.server.chs.clone();
    let description = s.ask("Description")?;
    if !description.is_empty() {
        if let Err(e) = db.set_item(&user, property::USER, &chs::string_item(&description)) {
            return say_problem(s, &e);
        }
    }
    let home = ask_name(s, "\"Home\" File Service", Typed::Name)?;
    if !home.is_empty() {
        let h = parse(s, &home);
        if let Err(e) = xns::set_home(&db, &user, Some(&h)) {
            return say_problem(s, &e);
        }
    }
    s.say(&format!("Done.  {user} (User) changed.")).map_err(Stop::from)
}

fn change_password(s: &mut Session) -> Outcome {
    let mine = me(s);
    let typed = ask_name(s, "Name", Typed::Name)?;
    let user = if typed.is_empty() {
        match &mine {
            Some(m) => m.clone(),
            None => return Ok(()),
        }
    } else {
        match s.server.chs.lookup(&parse(s, &typed)) {
            Ok(u) => u,
            Err(e) => return say_problem(s, &e),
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
    let Some(user) = ask_object(s, "Name")? else { return Ok(()) };
    let db = s.server.chs.clone();
    let mut out = format!("Full name: {user}\n");
    if let Some(d) = db.retrieve_item(&user, property::USER).ok().and_then(|(_, w)| chs::item_string(&w)) {
        out.push_str(&format!("Description: {d}\n"));
    }
    if let Ok((_, w)) = db.retrieve_item(&user, property::USER_DATA) {
        if let Some(h) = home_of(&w).filter(|h| !h.object.is_empty()) {
            out.push_str(&format!("Home File Service: {h}\n"));
        }
    }
    if let Ok((_, aliases)) = db.aliases_of(&user) {
        for a in aliases {
            out.push_str(&format!("Alias: {a}\n"));
        }
    }
    s.term.put(&out).map_err(Stop::from)
}

/// The file service a UserDataValue names.
pub(crate) fn home_of(w: &[u16]) -> Option<Name> {
    let bytes: Vec<u8> = w.get(1..)?.iter().flat_map(|x| x.to_be_bytes()).collect();
    Name::read(&mut xns::courier::Reader::new(&bytes)).ok()
}

fn add_workstation(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Name", Typed::Name)?;
    let n = parse(s, &typed);
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    let description = s.ask("Description")?;
    match xns::add_workstation(&s.server.chs, &n, &description) {
        Ok(_) => s.say(&format!("Done.  {n} (Workstation) added.")).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

/// Change Workstation (Drongo's own): the machine's processor number,
/// which services know it by, and each workaround it may need.
fn change_workstation(s: &mut Session) -> Outcome {
    let Some(n) = ask_object(s, "Name")? else { return Ok(()) };
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    let db = s.server.chs.clone();
    let Ok(old) = db.workstation(&n) else { return not_a_workstation(s, &n) };
    let shown = old.processor.map(super::format::processor).unwrap_or_default();
    let processor = loop {
        let typed = s.ask_default("Processor Number", &shown)?;
        if typed.trim().is_empty() {
            break None;
        }
        match crate::prefix::profile::parse_processor(&typed) {
            Some(p) => break Some(p),
            None => s.say("Invalid processor number.")?,
        }
    };
    let mut workarounds = Vec::new();
    if processor.is_some() {
        for &w in Workaround::ALL {
            if s.confirm_default(&format!("{}?", w.name()), old.workarounds.contains(&w))? {
                workarounds.push(w);
            }
        }
    }
    match db.set_workstation(&n, s.server.here().net, &Workstation { processor, workarounds }) {
        Ok(_) => s.say(&format!("Done.  {n} (Workstation) changed.")).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

/// Show Workstation (Drongo's own).
fn show_workstation(s: &mut Session) -> Outcome {
    let Some(n) = ask_object(s, "Name")? else { return Ok(()) };
    let db = s.server.chs.clone();
    let (Ok(w), Ok((_, d))) = (db.workstation(&n), db.retrieve_item(&n, property::WORKSTATION)) else { return not_a_workstation(s, &n) };
    let mut out = format!("Full Name: {n}\nDescription: {}\n", chs::item_string(&d).unwrap_or_default());
    if let Some(p) = w.processor {
        out.push_str(&format!("Processor Number: {}\n", super::format::processor(p)));
    }
    for w in w.workarounds {
        out.push_str(&format!("Workaround: {}\n", w.name()));
    }
    s.term.put(&out).map_err(Stop::from)
}

fn not_a_workstation(s: &mut Session, n: &Name) -> Outcome {
    s.say(&format!("Warning:  No Workstation named {n} is registered.")).map_err(Stop::from)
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
        match db.create_alias(&a, &target) {
            Ok(_) => s.say(&format!("Done. {a} now stands for {target}."))?,
            Err(Error::Update { name, .. }) => s.say(&format!("{a} is already an alias for {name}."))?,
            Err(e) => say_problem(s, &e)?,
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
    let Ok(target) = db.lookup(&a) else { return s.say(&format!("Warning:  {a} is not registered.")).map_err(Stop::from) };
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

// --- Groups ---

fn add_group(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Name", Typed::Name)?;
    let n = parse(s, &typed);
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    let description = s.ask("Description")?;
    match xns::add_group(&s.server.chs, &n, &description) {
        Ok(n) => s.say(&format!("Done. {n} (Group) added.")).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

/// Whether the user may change a group's members (for themself alone, `myself`).
fn may_change_group(s: &Session, group: &Name, myself: bool) -> bool {
    if may(s, &group.organization, &group.domain) {
        return true;
    }
    let Some(m) = me(s) else { return false };
    let scope = Scope::Property(group.clone(), property::MEMBERS);
    s.server.chs.in_acl(&scope, AccessList::Administrators, &m) || (myself && s.server.chs.in_acl(&scope, AccessList::SelfControl, &m))
}

fn add_member(s: &mut Session) -> Outcome {
    let Some(group) = ask_object(s, "Group")? else { return Ok(()) };
    loop {
        let typed = ask_name(s, "Member", Typed::Pattern)?;
        if typed.is_empty() {
            return Ok(());
        }
        let typed_name = parse(s, &typed);
        // A pattern is kept as typed; a name is the object it names.
        let member = if typed.contains('*') { typed_name } else { s.server.chs.lookup(&typed_name).unwrap_or(typed_name) };
        let myself = me(s).is_some_and(|m| m.same(&member));
        if !may_change_group(s, &group, myself) {
            s.say(&format!("Problem:  Incorrect access rights to add {member} to {group} group."))?;
        } else {
            match s.server.chs.add_member(&group, property::MEMBERS, &member) {
                Ok(_) => s.say(&format!("Done. {member} added to {group}."))?,
                Err(e) => say_problem(s, &e)?,
            }
        }
        if !s.confirm("Add another Member?")? {
            return Ok(());
        }
    }
}

fn delete_member(s: &mut Session) -> Outcome {
    let Some(group) = ask_object(s, "Group")? else { return Ok(()) };
    let typed = ask_name(s, "Member", Typed::Pattern)?;
    let typed_name = parse(s, &typed);
    let member = if typed.contains('*') { typed_name } else { s.server.chs.lookup(&typed_name).unwrap_or(typed_name) };
    let myself = me(s).is_some_and(|m| m.same(&member));
    if !may_change_group(s, &group, myself) {
        return s.say(&format!("Problem:  Incorrect access rights to delete {member} from {group} group.")).map_err(Stop::from);
    }
    s.say(&format!("Deleting {member} from {group}."))?;
    if !s.confirm("Confirm?")? {
        return Ok(());
    }
    match s.server.chs.delete_member(&group, property::MEMBERS, &member) {
        Ok(_) => s.say("Done.").map_err(Stop::from),
        Err(Error::Update { .. }) => s.say(&format!("Warning: {member} is not a member of group {group}")).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

fn list_members(s: &mut Session) -> Outcome {
    let Some(group) = ask_object(s, "Group")? else { return Ok(()) };
    match s.server.chs.retrieve_members(&group, property::MEMBERS) {
        Ok((_, v)) if v.is_empty() => s.say(&format!("{group} has no members.")).map_err(Stop::from),
        Ok((_, v)) => s.term.put(&v.iter().map(|m| format!("{m}\n")).collect::<String>()).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

fn change_group_access(s: &mut Session) -> Outcome {
    let Some(group) = ask_object(s, "Group")? else { return Ok(()) };
    if !may_change_group(s, &group, false) {
        return s.say("Incorrect access rights.").map_err(Stop::from);
    }
    let scope = Scope::Property(group.clone(), property::MEMBERS);
    loop {
        let typed = ask_name(s, "Access by", Typed::Pattern)?;
        let who = parse(s, &typed);
        let who = if typed.contains('*') { who } else { s.server.chs.lookup(&who).unwrap_or(who) };
        let admin = s.confirm("Admin Access?")?;
        let own = s.confirm("Self Access?")?;
        if me(s).is_some_and(|m| m.same(&who)) && !admin && !s.genesis() && !may(s, &group.organization, &group.domain) {
            s.say("Problem:  Cannot delete self from access list.")?;
        } else {
            let db = s.server.chs.clone();
            let r = db.set_acl(&scope, AccessList::Administrators, &who, admin).and_then(|_| db.set_acl(&scope, AccessList::SelfControl, &who, own));
            if let Err(e) = r {
                say_problem(s, &e)?;
            }
        }
        if !s.confirm("Change another Access List entry?")? {
            return s.say("Done. Access List Changed").map_err(Stop::from);
        }
    }
}

fn show_group_access(s: &mut Session) -> Outcome {
    let Some(group) = ask_object(s, "Group")? else { return Ok(()) };
    let scope = Scope::Property(group.clone(), property::MEMBERS);
    let db = s.server.chs.clone();
    let mut out = "Access List:\n".to_string();
    for (list, label) in [(AccessList::Administrators, "Admin access"), (AccessList::SelfControl, "Self access")] {
        for n in db.acl(&scope, list).unwrap_or_default() {
            out.push_str(&format!("    {n}  ({label})\n"));
        }
    }
    s.term.put(&out).map_err(Stop::from)
}

// --- Listing ---

fn ask_pattern(s: &mut Session) -> Result<Name, Stop> {
    let typed = ask_name(s, "Pattern", Typed::Pattern)?;
    Ok(parse(s, if typed.is_empty() { "*" } else { &typed }))
}

/// List objects with `prop` matching a pattern, as `what` (singular).
fn list_with(s: &mut Session, prop: u32, what: &str) -> Outcome {
    let p = ask_pattern(s)?;
    match s.server.chs.list_objects(&p, prop) {
        Ok(v) if v.is_empty() => s.say(&format!("No {what} matching {p} is registered.")).map_err(Stop::from),
        Ok(v) => s.term.put(&v.iter().map(|o| format!("{o}:{}:{}\n", p.domain, p.organization)).collect::<String>()).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

fn list_users(s: &mut Session) -> Outcome {
    list_with(s, property::USER, "User")
}

fn list_groups(s: &mut Session) -> Outcome {
    list_with(s, property::USER_GROUP, "Group")
}

fn list_workstations(s: &mut Session) -> Outcome {
    list_with(s, property::WORKSTATION, "Workstation")
}

fn list_servers(s: &mut Session) -> Outcome {
    list_with(s, property::SERVER, "Server")
}

fn list_clearinghouses(s: &mut Session) -> Outcome {
    list_with(s, property::CLEARINGHOUSE_SERVICE, "Clearinghouse Service")
}

fn list_file_services(s: &mut Session) -> Outcome {
    list_with(s, property::FILE_SERVICE, "File Service")
}

fn list_print_services(s: &mut Session) -> Outcome {
    list_with(s, property::PRINT_SERVICE, "Print Service")
}

fn list_mail_services(s: &mut Session) -> Outcome {
    list_with(s, property::MAIL_SERVICE, "Mail Service")
}

fn list_ecs(s: &mut Session) -> Outcome {
    list_with(s, property::EXTERNAL_COMMUNICATIONS_SERVICE, "External Communication Service")
}

fn list_irs(s: &mut Session) -> Outcome {
    list_with(s, property::INTERNETWORK_ROUTING_SERVICE, "Internetwork Routing Service")
}

fn list_its(s: &mut Session) -> Outcome {
    list_with(s, property::INTERACTIVE_TERMINAL_SERVICE, "Interactive Terminal Service")
}

fn list_aliases(s: &mut Session) -> Outcome {
    let p = ask_pattern(s)?;
    let db = s.server.chs.clone();
    match db.list_aliases(&p) {
        Ok(v) if v.is_empty() => s.say(&format!("No Alias matching {p} is registered.")).map_err(Stop::from),
        Ok(v) => {
            let mut out = String::new();
            for a in v {
                let n = Name::new(&a, &p.domain, &p.organization);
                let target = db.lookup(&n).map(|t| t.to_string()).unwrap_or_default();
                out.push_str(&format!("{n} stands for {target} ({}).\n", kind_of(s, &n)));
            }
            s.term.put(&out).map_err(Stop::from)
        }
        Err(e) => say_problem(s, &e),
    }
}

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
    let mut out = format!(
        "Database: {pages} disk pages used\nBooted: {}\nUptime: {}:{:02}:{:02}\nDomains served:\n",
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

fn show_service(s: &mut Session, prop: u32, what: &str) -> Outcome {
    let Some(n) = ask_object(s, "Name")? else { return Ok(()) };
    let db = s.server.chs.clone();
    let Ok((_, d)) = db.retrieve_item(&n, prop) else { return s.say(&format!("Warning:  No {what} named {n} is registered.")).map_err(Stop::from) };
    let mut out = format!("Full Name: {n}\nDescription: {}\n", chs::item_string(&d).unwrap_or_default());
    if let Ok((_, a)) = db.retrieve_item(&n, property::ADDRESS_LIST) {
        // A sequence of (network: 2 words, host: 3 words, socket).
        if a.len() >= 7 {
            let net = u32::from(a[1]) << 16 | u32::from(a[2]);
            let host: Vec<u8> = a[3..6].iter().flat_map(|w| w.to_be_bytes()).collect();
            out.push_str(&format!("Network Number: {}\n", super::format::number(u64::from(net))));
            out.push_str(&format!("Processor Number: {}\n", super::format::processor(host.try_into().unwrap_or([0; 6]))));
        }
    }
    if let Ok((_, l)) = db.retrieve_item(&n, property::AUTHENTICATION_LEVEL) {
        let yes = |w: Option<&u16>| if w.copied().unwrap_or(0) != 0 { "Yes" } else { "No" };
        out.push_str(&format!("Simple Authentication Supported: {}\nStrong Authentication Supported: {}\n", yes(l.first()), yes(l.get(1))));
    }
    s.term.put(&out).map_err(Stop::from)
}

fn show_file_service(s: &mut Session) -> Outcome {
    show_service(s, property::FILE_SERVICE, "File Service")
}

fn show_print_service(s: &mut Session) -> Outcome {
    show_service(s, property::PRINT_SERVICE, "Print Service")
}

fn show_mail_service(s: &mut Session) -> Outcome {
    show_service(s, property::MAIL_SERVICE, "Mail Service")
}

// --- Manual registration ---

fn enable_manual_registration(s: &mut Session) -> Outcome {
    s.manual_registration = true;
    s.say("Done.").map_err(Stop::from)
}

/// Ask for a service's description, network and processor numbers (the
/// current ones offered), confirm and register it as a Print Service.
fn register_print_service(s: &mut Session, n: &Name, verb: &str) -> Outcome {
    s.manual_registration = false;
    let db = s.server.chs.clone();
    let description = db.retrieve_item(n, property::PRINT_SERVICE).ok().and_then(|(_, d)| chs::item_string(&d)).unwrap_or_default();
    let (net, host) = db
        .retrieve_item(n, property::ADDRESS_LIST)
        .ok()
        .filter(|(_, a)| a.len() >= 7)
        .map(|(_, a)| (super::format::number(u64::from(u32::from(a[1]) << 16 | u32::from(a[2]))), super::format::processor(a[3..6].iter().flat_map(|w| w.to_be_bytes()).collect::<Vec<u8>>().try_into().unwrap_or([0; 6]))))
        .unwrap_or_default();
    let description = s.ask_default("Description", &description)?;
    let net = loop {
        let t = s.ask_default("Network Number", &net)?;
        match crate::genesis::parse_network(&t) {
            Ok(v) => break v,
            Err(why) => s.say(why)?,
        }
    };
    let host = loop {
        let t = s.ask_default("Processor Number", &host)?;
        match crate::prefix::profile::parse_processor(&t) {
            Some(h) => break h,
            None => s.say("Invalid processor number.")?,
        }
    };
    if !s.confirm("Confirm this Print Service information?")? {
        return s.say("Database unchanged").map_err(Stop::from);
    }
    let addr = crate::xns::idp::Addr { net: net.to_be_bytes(), host, socket: crate::xns::COURIER_SOCKET };
    match xns::add_print_service(&db, n, &description, addr) {
        Ok(_) => s.say(&format!("Done.  {n} (Print Service) {verb}.")).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

/// Add Print Service: register a printer that cannot register itself
/// (a 9700 Electronic Printing System), after Enable Manual Registration.
fn add_print_service(s: &mut Session) -> Outcome {
    let typed = ask_name(s, "Name", Typed::Name)?;
    if typed.is_empty() {
        s.manual_registration = false;
        return Ok(());
    }
    let n = parse(s, &typed);
    if !may(s, &n.organization, &n.domain) {
        s.manual_registration = false;
        return denied(s);
    }
    if s.server.chs.distinguished(&n).is_some() {
        s.manual_registration = false;
        return s.say(&format!("{n} is already a registered {}.", kind_of(s, &n))).map_err(Stop::from);
    }
    register_print_service(s, &n, "added")
}

fn change_print_service(s: &mut Session) -> Outcome {
    let Some(n) = ask_object(s, "Name")? else {
        s.manual_registration = false;
        return Ok(());
    };
    if !may(s, &n.organization, &n.domain) {
        s.manual_registration = false;
        return denied(s);
    }
    if s.server.chs.retrieve_item(&n, property::PRINT_SERVICE).is_err() {
        s.manual_registration = false;
        return s.say(&format!("Warning:  No Print Service named {n} is registered.")).map_err(Stop::from);
    }
    register_print_service(s, &n, "changed")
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
        .and_then(|data| f.store_version(&service_name(s), &data, crate::xns::filing::tree::now(), who, 2));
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
