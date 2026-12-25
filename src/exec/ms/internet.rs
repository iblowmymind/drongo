//! Internet mail's commands in the Mail Service context, which real
//! Services has none of.  A user links and unlinks their own account; an
//! administrator does so for everyone, and turns it all on and off.

use super::super::input::Echo;
use super::super::{always, Access, Command, Context, Outcome, Session, Stop};
use super::super::format;
use crate::catalog::Service;
use crate::chs::Name;
use crate::mail::internet::{provider, sync, Account, Link, Provider, Server, READ_PORT, SEND_PORT};

const fn cmd(words: &'static str, access: Access, when: fn(&Session) -> bool, run: fn(&mut Session) -> Outcome) -> Command {
    Command { words, context: Some(Context::Service(Service::Mail)), access, when, run }
}

fn on(s: &Session) -> bool {
    s.server.mail.internet_allowed()
}

pub static COMMANDS: &[Command] = &[
    cmd("Link Internet Account", Access::LoggedOn, on, link),
    cmd("List Internet Accounts", Access::LoggedOn, always, list),
    cmd("Set Internet Mail", Access::Enabled, always, set),
    cmd("Unlink Internet Account", Access::LoggedOn, always, unlink),
];

fn problem(s: &mut Session, text: &str) -> Outcome {
    s.say(&format!("Problem: {text}")).map_err(Stop::from)
}

/// Whether the user manages everyone's accounts.
fn manages(s: &Session) -> bool {
    s.allowed(Access::Enabled)
}

/// The name of the user logged on.
fn own(s: &Session) -> String {
    let name = s.user().map(|u| Name::parse(&u.name, &Name::default())).unwrap_or_default();
    s.server.chs.lookup(&name).unwrap_or(name).to_string()
}

/// Whose account it is about: the user's own unless they manage them all.
fn whose(s: &mut Session) -> Result<Option<String>, Stop> {
    let mine = own(s);
    let name = if manages(s) {
        let typed = s.ask_default("Name", &mine)?;
        if typed.is_empty() {
            return Ok(None);
        }
        let n = Name::parse(&s.server.qualify(&typed), &Name::default());
        s.server.chs.lookup(&n).unwrap_or(n).to_string()
    } else {
        mine
    };
    if s.server.mail.has_mailbox(&name) {
        return Ok(Some(name));
    }
    problem(s, "No such mailbox exists.")?;
    Ok(None)
}

fn set(s: &mut Session) -> Outcome {
    let was = on(s);
    let now = s.confirm_default("Allow internet mail", was)?;
    match s.server.mail.allow_internet(now) {
        Ok(()) => {
            s.did(if now { "turned internet mail on" } else { "turned internet mail off" });
            s.say("Done.").map_err(Stop::from)
        }
        Err(e) => problem(s, &e.to_string()),
    }
}

fn ask_server(s: &mut Session, prompt: &str, port: u16) -> Result<Server, Stop> {
    s.ask_until(prompt, "", |t| Server::parse(t, port).ok_or("Invalid address"))
}

fn link(s: &mut Session) -> Outcome {
    let Some(mailbox) = whose(s)? else { return Ok(()) };
    let address = s.ask_needed("Email address", "")?;
    let at = match provider(&address) {
        Some(at) => at,
        None => Provider { read: ask_server(s, "Incoming mail server (IMAP)", READ_PORT)?, send: ask_server(s, "Outgoing mail server (SMTP)", SEND_PORT)? },
    };
    let login = s.ask_default("Account name", &address)?;
    let password = s.ask_with("Password", Echo::Hidden)?;
    let days = s.ask_until("Days of earlier mail to bring in", "0", |t| t.parse::<u32>().map_err(|_| "Invalid number"))?;
    s.say("Trying the account...")?;
    let what = format!("linked {address} to mailbox {mailbox}");
    match sync::link(&s.server, &mailbox, Link { address, login, password, at, days }) {
        Ok(()) => {
            s.did(&what);
            s.say("Done.").map_err(Stop::from)
        }
        Err(why) => problem(s, &why),
    }
}

fn unlink(s: &mut Session) -> Outcome {
    let Some(mailbox) = whose(s)? else { return Ok(()) };
    let Ok(Some(a)) = s.server.mail.account(&mailbox) else { return problem(s, "No internet account is linked.") };
    if !s.confirm(&format!("Unlink {}", a.address))? {
        return Ok(());
    }
    match s.server.mail.unlink(&mailbox) {
        Ok(_) => {
            s.did(&format!("unlinked {} from mailbox {mailbox}", a.address));
            s.say("Done.").map_err(Stop::from)
        }
        Err(e) => problem(s, &e.to_string()),
    }
}

fn list(s: &mut Session) -> Outcome {
    let mut all: Vec<Account> = match s.server.mail.accounts() {
        Ok(a) => a,
        Err(e) => return problem(s, &e.to_string()),
    };
    if !manages(s) {
        let mine = own(s);
        all.retain(|a| a.mailbox.eq_ignore_ascii_case(&mine));
    }
    s.say(if on(s) { "Internet mail is allowed." } else { "Internet mail is not allowed." })?;
    if all.is_empty() {
        s.say("No internet accounts are linked.")?;
    }
    for a in all {
        let checked = a.checked.map_or_else(|| "never".to_string(), format::local_date);
        s.say(&format!("{};   {}  checked: {checked}", a.mailbox, a.address))?;
        s.say(&format!("    IMAP: {}  SMTP: {}", a.at.read, a.at.send))?;
        if let Some(why) = &a.failure {
            s.say(&format!("    {why}"))?;
        }
    }
    Ok(())
}
