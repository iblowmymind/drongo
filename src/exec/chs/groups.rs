//! Groups: their members, their moderators, and who may change them.
//!
//! The member commands are Services 11.2's.  The moderator commands are
//! SDS 14's (`ChSvcGroups`), whose Mail Service lets only a moderator
//! mail to a moderated group; a group is moderated while it has a
//! moderators property, even an empty one.

use super::*;

/// One of a group's two lists of names.
#[derive(Clone, Copy, PartialEq, Eq)]
enum List {
    Members,
    Moderators,
}

impl List {
    fn property(self) -> u32 {
        match self {
            List::Members => property::MEMBERS,
            List::Moderators => property::MODERATORS,
        }
    }

    /// What one name on it is called.
    fn one(self) -> &'static str {
        match self {
            List::Members => "Member",
            List::Moderators => "Moderator",
        }
    }

    /// What is said once `who` is on the list of `group`.
    fn added(self, who: &Name, group: &Name) -> String {
        match self {
            List::Members => format!("Done.  {who} added to {group}."),
            List::Moderators => format!("Done.  {who} added to {group} moderators list."),
        }
    }

    fn deleting(self, who: &Name, group: &Name) -> String {
        match self {
            List::Members => format!("Deleting {who} from {group}."),
            List::Moderators => format!("Deleting {who} from {group} moderators list."),
        }
    }

    fn absent(self, who: &Name, group: &Name) -> String {
        match self {
            List::Members => format!("Warning: {who} is not a member of group {group}"),
            List::Moderators => format!("Warning: {who} is not a moderator of group {group}"),
        }
    }

    fn none(self, group: &Name) -> String {
        match self {
            List::Members => format!("{group} has no members."),
            List::Moderators => format!("{group} has no moderators."),
        }
    }
}

pub(super) fn add_group(s: &mut Session) -> Outcome {
    let Some(n) = ask_new(s, "Name")? else { return Ok(()) };
    if !may(s, &n.organization, &n.domain) {
        return denied(s);
    }
    let description = s.ask("Description")?;
    match xns::add_group(&s.server.chs, &n, &description) {
        Ok(n) => s.say(&format!("Done.  {n} (Group) added.")).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

/// Ask for a group; an object that is not one is refused.
fn ask_group(s: &mut Session, prompt: &str) -> Result<Option<Name>, Stop> {
    ask_kind(s, prompt, property::USER_GROUP)
}

/// Ask for a group that has `list`: every group has members, but only a
/// moderated one moderators.
fn ask_listed(s: &mut Session, list: List) -> Result<Option<Name>, Stop> {
    let Some(group) = ask_group(s, "Group")? else { return Ok(None) };
    if list == List::Moderators && !moderated(s, &group) {
        s.say(&format!("Warning:  Group named {group} is not moderated."))?;
        return Ok(None);
    }
    Ok(Some(group))
}

fn moderated(s: &Session, group: &Name) -> bool {
    s.server.chs.properties(group).is_ok_and(|(_, p)| p.contains(&property::MODERATORS))
}

/// Whether the user may change a list of the group (for themself alone, `myself`).
fn may_change(s: &Session, group: &Name, list: List, myself: bool) -> bool {
    s.genesis() || me(s).is_some_and(|m| s.server.chs.may_change_property(&m, group, list.property(), myself))
}

fn is_me(s: &Session, who: &Name) -> bool {
    me(s).is_some_and(|m| m.same(who))
}

/// A name for a list: a pattern, or a name nothing has, is kept as typed;
/// an alias becomes the object it names.
pub(super) fn resolve(s: &Session, typed: Name) -> Name {
    if [&typed.object, &typed.domain, &typed.organization].iter().any(|p| p.contains('*')) {
        return typed;
    }
    s.server.chs.lookup(&typed).unwrap_or(typed)
}

fn add_to(s: &mut Session, list: List) -> Outcome {
    let Some(group) = ask_listed(s, list)? else { return Ok(()) };
    loop {
        let typed = ask_name(s, list.one(), Typed::Member)?;
        if typed.is_empty() {
            return Ok(());
        }
        let who = resolve(s, parse(s, &typed));
        if !may_change(s, &group, list, is_me(s, &who)) {
            return s.say(&format!("Problem:  Incorrect access rights to add {who} to {group} group.")).map_err(Stop::from);
        }
        match s.server.chs.add_member(&group, list.property(), &who) {
            // One who is there already is added as far as Services says.
            Ok(_) | Err(Error::Update { problem: UpdateProblem::NoChange, .. }) => s.say(&list.added(&who, &group))?,
            Err(e) => return say_problem(s, &e),
        }
        if !s.confirm(&format!("Add another {}?", list.one()))? {
            return Ok(());
        }
    }
}

/// Take a name off a list: a No to the confirmation asks for another
/// name, and RETURN alone leaves.
fn delete_from(s: &mut Session, list: List) -> Outcome {
    let Some(group) = ask_listed(s, list)? else { return Ok(()) };
    let who = loop {
        let typed = ask_name(s, list.one(), Typed::Member)?;
        if typed.is_empty() {
            return Ok(());
        }
        let typed = parse(s, &typed);
        // The name may be on the list as typed though it is an alias now.
        let (_, names) = match s.server.chs.retrieve_members(&group, list.property()) {
            Ok(v) => v,
            Err(e) => return say_problem(s, &e),
        };
        let who = if names.iter().any(|n| n.same(&typed)) { typed } else { resolve(s, typed) };
        s.say(&list.deleting(&who, &group))?;
        if s.confirm("Confirm?")? {
            break who;
        }
    };
    if !may_change(s, &group, list, is_me(s, &who)) {
        return s.say(&format!("Problem:  Incorrect access rights to delete {who} from {group} group.")).map_err(Stop::from);
    }
    match s.server.chs.delete_member(&group, list.property(), &who) {
        Ok(_) => s.say("Done.").map_err(Stop::from),
        Err(Error::Update { .. }) => s.say(&list.absent(&who, &group)).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

fn list_names(s: &mut Session, list: List) -> Outcome {
    let Some(group) = ask_listed(s, list)? else { return Ok(()) };
    match s.server.chs.retrieve_members(&group, list.property()) {
        Ok((_, v)) if v.is_empty() => s.say(&list.none(&group)).map_err(Stop::from),
        Ok((_, v)) => s.term.put(&v.iter().map(|m| format!("{m}\n")).collect::<String>()).map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

pub(super) fn add_member(s: &mut Session) -> Outcome {
    add_to(s, List::Members)
}

pub(super) fn add_moderator(s: &mut Session) -> Outcome {
    add_to(s, List::Moderators)
}

pub(super) fn delete_member(s: &mut Session) -> Outcome {
    delete_from(s, List::Members)
}

pub(super) fn delete_moderator(s: &mut Session) -> Outcome {
    delete_from(s, List::Moderators)
}

pub(super) fn list_members(s: &mut Session) -> Outcome {
    list_names(s, List::Members)
}

pub(super) fn list_moderators(s: &mut Session) -> Outcome {
    list_names(s, List::Moderators)
}

/// Change Group Moderation: give a group a moderators list, or take it
/// away with everyone on it.
pub(super) fn change_group_moderation(s: &mut Session) -> Outcome {
    let Some(group) = ask_group(s, "Group")? else { return Ok(()) };
    if !may_change(s, &group, List::Moderators, false) {
        return s.say("Incorrect access rights.").map_err(Stop::from);
    }
    let was = moderated(s, &group);
    let wanted = s.confirm_default("Moderated?", was)?;
    if !wanted && !was {
        return s.say(&format!("Warning:  Group named {group} is not moderated.")).map_err(Stop::from);
    }
    if wanted && was {
        return s.say("Warning: Group moderation was not changed.").map_err(Stop::from);
    }
    s.say(if wanted { "Confirm adding group moderation." } else { "Confirm removing group moderation.  WARNING: Doing so will permanently remove all moderators!" })?;
    if !s.confirm("Confirm?")? {
        return Ok(());
    }
    let db = s.server.chs.clone();
    let done = if wanted { db.add_group(&group, property::MODERATORS, &[]) } else { db.delete_property(&group, property::MODERATORS) };
    match done {
        Ok(_) => s.say("Done. Group moderation changed.").map_err(Stop::from),
        Err(e) => say_problem(s, &e),
    }
}

/// Change Group Access: who may change the group's members or, for a
/// moderated group, its moderators.
pub(super) fn change_group_access(s: &mut Session) -> Outcome {
    let Some(group) = ask_group(s, "Group")? else { return Ok(()) };
    let list = if moderated(s, &group) && s.confirm_default("Moderators?", false)? { List::Moderators } else { List::Members };
    if !may_change(s, &group, list, false) {
        return s.say("Incorrect access rights.").map_err(Stop::from);
    }
    let scope = Scope::Property(group.clone(), list.property());
    let mut changed = false;
    loop {
        let typed = ask_name(s, "Access by", Typed::Member)?;
        if typed.is_empty() {
            break;
        }
        let who = resolve(s, parse(s, &typed));
        let admin = s.confirm("Admin Access?")?;
        let own = s.confirm("Self Access?")?;
        if is_me(s, &who) && !admin && !s.genesis() && !may(s, &group.organization, &group.domain) {
            s.say("Problem:  Cannot delete self from access list.")?;
        } else {
            let db = s.server.chs.clone();
            for (acl, present) in [(AccessList::Administrators, admin), (AccessList::SelfControl, own)] {
                match db.set_acl(&scope, acl, &who, present) {
                    Ok(c) => changed |= c,
                    Err(e) => say_problem(s, &e)?,
                }
            }
        }
        if !s.confirm("Change another Access List entry?")? {
            break;
        }
    }
    s.say(if changed { "Done. Access List Changed" } else { UNCHANGED }).map_err(Stop::from)
}

/// Everyone on a property's access lists, each with the access they have
/// on the next line: administrators first, then those with self access
/// alone (the Maintenance Guide's screen, SDS 14 `PrintAccessList`).
fn access_lines(s: &Session, group: &Name, list: List) -> String {
    let scope = Scope::Property(group.clone(), list.property());
    let names = |l| s.server.chs.acl(&scope, l).unwrap_or_default();
    let (admins, own) = (names(AccessList::Administrators), names(AccessList::SelfControl));
    let mut out = String::new();
    for n in &admins {
        let both = own.iter().any(|o| o.same(n));
        out.push_str(&format!("        {n}\n                Admin access{}\n", if both { ", Self access" } else { "" }));
    }
    for n in own.iter().filter(|o| !admins.iter().any(|a| a.same(o))) {
        out.push_str(&format!("        {n}\n                Self access\n"));
    }
    out
}

pub(super) fn show_group_access(s: &mut Session) -> Outcome {
    let Some(group) = ask_group(s, "Group")? else { return Ok(()) };
    let out = format!("Access List:\n{}", access_lines(s, &group, List::Members));
    s.term.put(&out).map_err(Stop::from)
}

pub(super) fn show_group(s: &mut Session) -> Outcome {
    let Some(group) = ask_group(s, "Name")? else { return Ok(()) };
    let mut out = format!("Full Name: {group}\nDescription: {}\n", description(s, &group, property::USER_GROUP));
    if moderated(s, &group) {
        out.push_str(&format!("Access List - moderators:\n{}", access_lines(s, &group, List::Moderators)));
    }
    out.push_str(&format!("Access List - members:\n{}", access_lines(s, &group, List::Members)));
    s.term.put(&out).map_err(Stop::from)
}
