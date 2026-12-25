//! Who calls the management API, and how far they may go.

use crate::chs::{Keys, Name};
use std::collections::HashMap;
use std::sync::Mutex;

/// What a caller may do; each scope includes the ones before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    /// See the configuration, the services and their statistics.
    Read,
    /// Also run, start and stop services and cancel print jobs.
    Operate,
    /// Also change the profile, the Clearinghouse, ports and volumes, and
    /// run Executive commands.
    Admin,
}

impl Scope {
    pub const fn name(self) -> &'static str {
        match self {
            Scope::Read => "read",
            Scope::Operate => "operate",
            Scope::Admin => "admin",
        }
    }
}

/// Who made a call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    /// A user's full name, or the program that runs the server.
    pub name: String,
    pub scope: Scope,
    /// The session it came with.
    pub session: u64,
}

/// Who a session is of.
pub(super) enum Who {
    /// What they may do is asked of the server at each request; with the
    /// keys of the password they logged on with.
    User(Name, Keys),
    /// The program that runs the server, which may do as much as it likes
    /// with it anyway.
    Program(String, Scope),
}

/// A session's person, with their sessions at other servers that they log
/// on to through this one (`X-Drongo-Server`), by address.
pub struct Person {
    pub(super) who: Who,
    pub(super) elsewhere: Mutex<HashMap<String, String>>,
}

impl Person {
    pub(super) fn new(who: Who) -> Person {
        Person { who, elsewhere: Mutex::default() }
    }
}
