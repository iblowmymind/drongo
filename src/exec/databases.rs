//! What the Librarian and Adobe Services have in common in the
//! Clearinghouse: Services 11.2's and XDE 5.0's `AccessCHImpl`, the same
//! in both.  Each service has an entry of its own, with a group (members,
//! property 3) of the databases it keeps; each database registered has an
//! entry with a property saying what it is, and a group with the service
//! that keeps it.

use super::{selfreg, Outcome, Session, Stop};
use crate::catalog::Service;
use crate::chs::{self, property, Error, Name, UpdateProblem};
use crate::server::Server;

/// One of the two services.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeper {
    Librarian,
    Adobe,
}

impl Keeper {
    pub fn of(s: Service) -> Option<Keeper> {
        match s {
            Service::Librarian => Some(Keeper::Librarian),
            Service::Adobe => Some(Keeper::Adobe),
            _ => None,
        }
    }

    /// What the service's own entry has.
    pub fn property(self) -> u32 {
        match self {
            Keeper::Librarian => property::LIBRARIAN_SERVICE,
            Keeper::Adobe => property::ADOBE_SERVICE,
        }
    }

    /// What the entries of its databases have.
    fn database(self) -> u32 {
        match self {
            Keeper::Librarian => property::LIBRARIAN_DATABASE,
            Keeper::Adobe => property::ADOBE_DATABASE,
        }
    }

    /// The name and description the service was given.
    pub fn given(self, server: &Server) -> Option<(String, String)> {
        match self {
            Keeper::Librarian => server.librarian.name(),
            Keeper::Adobe => server.adobe.name(),
        }
    }

    pub(super) fn give(self, server: &Server, name: &str, description: &str) -> Result<(), crate::prefix::Error> {
        match self {
            Keeper::Librarian => server.librarian.set_name(name, description),
            Keeper::Adobe => server.adobe.set_name(name, description),
        }
    }

    /// The name the service goes by: its own, else the server's.
    pub fn name(self, server: &Server) -> Name {
        Name::parse(&self.given(server).map_or_else(|| server.name(), |(n, _)| n), &Name::default())
    }

    /// As the service starts at an Executive: its name and description,
    /// asked the first time, and its registration.
    pub fn on_start(self, s: &mut Session) -> Outcome {
        let has = self.given(&s.server);
        let Some((n, description)) = selfreg::register(s, has, self.property())? else { return Ok(()) };
        if let Err(e) = self.give(&s.server, &n.to_string(), &description) {
            return s.say(&format!("Failed: {e}")).map_err(Stop::from);
        }
        Ok(())
    }

    /// Enter a database, kept by this service (entry 14).  One that is
    /// there already is an error; one that can't be entered whole is
    /// taken out again.
    pub fn register(self, server: &Server, database: &Name) -> chs::Result<()> {
        let db = &server.chs;
        db.create_object(database)?;
        let me = self.name(server);
        let entered = db
            .add_item(database, self.database(), &chs::string_item(""))
            .and_then(|_| add_to_group(db, database, &me))
            .and_then(|()| add_to_group(db, &me, database));
        if entered.is_err() {
            let _ = db.delete_object(database);
        }
        entered
    }

    /// Take a database's entry away, and its name from the service's
    /// group (entry 13).  The entry stays while another service keeps a
    /// database of that name.
    pub fn unregister(self, server: &Server, database: &Name) -> chs::Result<()> {
        let me = self.name(server);
        let _ = server.chs.delete_member(&me, property::MEMBERS, database);
        let _ = server.chs.delete_member(database, property::MEMBERS, &me);
        if server.chs.retrieve_members(database, property::MEMBERS).is_ok_and(|(_, m)| !m.is_empty()) {
            return Ok(());
        }
        server.chs.delete_object(database).map(drop)
    }

    /// The service that keeps a registered database.
    pub fn keeper(self, server: &Server, database: &Name) -> Option<Name> {
        server.chs.retrieve_item(database, self.database()).ok()?;
        server.chs.retrieve_members(database, property::MEMBERS).ok()?.1.into_iter().next()
    }

    /// Both ways at once: the services that keep a database, or the
    /// databases a service keeps.
    pub fn members(self, server: &Server, n: &Name) -> Option<Vec<Name>> {
        server.chs.retrieve_item(n, self.database()).or_else(|_| server.chs.retrieve_item(n, self.property())).ok()?;
        Some(server.chs.retrieve_members(n, property::MEMBERS).map(|(_, m)| m).unwrap_or_default())
    }

    /// The databases registered as a service's.
    pub fn kept(self, server: &Server, service: &Name) -> Option<Vec<Name>> {
        server.chs.retrieve_item(service, self.property()).ok()?;
        Some(server.chs.retrieve_members(service, property::MEMBERS).map(|(_, m)| m).unwrap_or_default())
    }
}

fn add_to_group(db: &chs::Database, n: &Name, member: &Name) -> chs::Result<()> {
    match db.add_member(n, property::MEMBERS, member) {
        Err(Error::Property(..)) => db.add_group(n, property::MEMBERS, std::slice::from_ref(member)).map(drop),
        Err(Error::Update { problem: UpdateProblem::NoChange, .. }) => Ok(()),
        r => r.map(drop),
    }
}

/// What is said of a registration the Clearinghouse refused.
pub fn refusal(e: &Error) -> &'static str {
    match e {
        Error::Update { problem: UpdateProblem::NoChange, .. } => "CH entry already existed",
        e => selfreg::clearinghouse_problem(e),
    }
}
