//! A service's name of its own and the Clearinghouse entry under it, with
//! the questions and texts of Services 11.2's `SelfRegImpl` (its message
//! table, `SelfRegMessagesImpl`), which the services that have a name of
//! their own share.

use super::{Naming, Outcome, Session, Stop};
use crate::chs::{self, property, ArgumentProblem, Name, PropertyProblem, UpdateProblem};
use crate::server::Server;
use crate::xns::Holder;

/// The most characters of a description.
const MAX_DESCRIPTION: usize = 80;

/// What entering a service did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entered {
    Created,
    Updated,
    /// The entry was right as it was.
    Same,
}

/// Why a service was not entered.
#[derive(Debug)]
pub enum Refused {
    /// The name is an alias.
    Alias,
    /// The name is another object's, or that of a service elsewhere.
    InUse,
    Clearinghouse(chs::Error),
}

impl From<chs::Error> for Refused {
    fn from(e: chs::Error) -> Refused {
        Refused::Clearinghouse(e)
    }
}

/// Services 11.2's words for a Clearinghouse's refusal outside the
/// Clearinghouse's own commands (`MsgOpsAImpl` entry 3).
pub fn clearinghouse_problem(e: &chs::Error) -> &'static str {
    const UNEXPECTED: &str = "Unexpected system error";
    match e {
        chs::Error::Argument(p, _) => match p {
            ArgumentProblem::IllegalOrganizationName => "Illegal organization name.",
            ArgumentProblem::IllegalDomainName => "Illegal domain name.",
            ArgumentProblem::IllegalObjectName => "Illegal local name.",
            ArgumentProblem::NoSuchOrganization => "No such organization.",
            ArgumentProblem::NoSuchDomain => "No such domain.",
            ArgumentProblem::NoSuchObject => "Name not found in that domain.",
            ArgumentProblem::IllegalProperty => UNEXPECTED,
        },
        chs::Error::Property(PropertyProblem::Missing, _) => "Name not registered with correct property.",
        chs::Error::Update { problem: UpdateProblem::DatabaseOverflow, .. } => "Clearinghouse data base full.",
        chs::Error::Access => "Insufficient access for Clearinghouse operation.",
        chs::Error::Property(PropertyProblem::WrongType, _) | chs::Error::Update { .. } | chs::Error::Other(_) => UNEXPECTED,
    }
}

/// What the Executive says of a refusal.
impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Alias => f.write_str("Clearinghouse entry already in use as an alias."),
            Refused::InUse => f.write_str("Clearinghouse entry appears to be in use."),
            Refused::Clearinghouse(chs::Error::Argument(..)) => f.write_str("Invalid service name."),
            Refused::Clearinghouse(chs::Error::Other(why)) => write!(f, "Unexpected system error: {why}"),
            Refused::Clearinghouse(e) => f.write_str(clearinghouse_problem(e)),
        }
    }
}

/// Whether an entry in use is taken over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InUse {
    Refuse,
    Overwrite,
}

/// Enter a service of this server's: its object, its address, the
/// authentication levels, a key, and `prop` with its description.
pub fn enter(server: &Server, n: &Name, description: &str, prop: u32, in_use: InUse) -> Result<Entered, Refused> {
    let db = &server.chs;
    let me = Name::parse(&server.name(), &Name::default());
    let holder = if n.same(&me) { Holder::Own } else { crate::xns::holder(db, n, prop, &[server.processor()]) };
    match (holder, in_use) {
        (Holder::Alias, _) => return Err(Refused::Alias),
        (Holder::InUse, InUse::Refuse) => return Err(Refused::InUse),
        (Holder::InUse, InUse::Overwrite) | (Holder::Free | Holder::Own, _) => {}
    }
    let at = server.service_address(n, prop);
    let (address, item) = (crate::xns::address_item(at), chs::string_item(description));
    let has = |p: u32| db.retrieve_item(n, p).ok().map(|(_, i)| i);
    let (now_at, said) = (has(property::ADDRESS_LIST), has(prop));
    if now_at.as_ref() == Some(&address) && said.as_ref() == Some(&item) {
        return Ok(Entered::Same);
    }
    if holder == Holder::Free {
        db.create_object(n)?;
    }
    crate::xns::enter_service(db, n, at, prop, description)?;
    Ok(if holder == Holder::InUse || said.is_some() { Entered::Updated } else { Entered::Created })
}

/// Take a service's entry away: its property on the server's own entry, or
/// its own object.
pub fn delete(server: &Server, n: &Name, prop: u32) {
    let me = Name::parse(&server.name(), &Name::default());
    let _ = if n.same(&me) { server.chs.delete_property(n, prop) } else { server.chs.delete_object(n) };
}

/// Rename's first half: the old entry goes.
pub fn unregister(s: &mut Session, n: &Name, prop: u32) -> Outcome {
    s.indented(&format!("Deleting Clearinghouse entry for: {n}"))?;
    delete(&s.server, n, prop);
    s.indented("Done").map_err(Stop::from)
}

/// Ask for a service's name and description until they are confirmed.
pub fn ask_name(s: &mut Session) -> Result<(Name, String), Stop> {
    s.indented("Service name and description unknown.")?;
    loop {
        let n = s.ask_name("  Enter service name", Naming::New)?;
        let description: String = s.ask("  Enter service description")?.trim().chars().take(MAX_DESCRIPTION).collect();
        if s.confirm("Confirm?")? {
            return Ok((n, description));
        }
    }
}

/// Register a service under the name it `has`, or one asked for.  A name
/// that will not do is said to be so and another one asked for; one in use
/// may be taken over.  The name it is registered under, or None when the
/// Clearinghouse failed.
pub fn register(s: &mut Session, has: Option<(String, String)>, prop: u32) -> Result<Option<(Name, String)>, Stop> {
    let (mut n, description) = match has {
        Some((n, d)) => (Name::parse(&n, &Name::default()), d),
        None => ask_name(s)?,
    };
    s.indented(&format!("Validating Clearinghouse entry for: {n}"))?;
    let mut in_use = InUse::Refuse;
    loop {
        let why = match enter(&s.server, &n, &description, prop, in_use) {
            Ok(did) => {
                match did {
                    Entered::Created => s.indented("A new Clearinghouse entry was created.")?,
                    Entered::Updated => s.indented("Existing Clearinghouse entry was updated.")?,
                    Entered::Same => {}
                }
                s.indented("Done")?;
                return Ok(Some((n, description)));
            }
            Err(why) => why,
        };
        s.indented(&why.to_string())?;
        in_use = InUse::Refuse;
        match why {
            Refused::InUse if s.confirm("Should the current entry be overwritten?")? && s.confirm("Are you sure?")? => {
                in_use = InUse::Overwrite;
                continue;
            }
            Refused::InUse | Refused::Alias | Refused::Clearinghouse(chs::Error::Argument(..)) => {}
            Refused::Clearinghouse(_) => {
                s.indented("Operation Aborted. No changes made.")?;
                return Ok(None);
            }
        }
        n = loop {
            let n = s.ask_name("  Enter service name", Naming::New)?;
            if s.confirm("Confirm?")? {
                break n;
            }
        };
    }
}

#[cfg(test)]
mod tests;
