//! The X.400 half of the gateway (Services 11.2 `MGWX400*Impl`): mail
//! between this internetwork and others' mail systems.  A partner is a
//! message transfer agent this one exchanges mail with; a message domain
//! is a part of the X.400 world reached through a partner.  Mail for
//! someone in a message domain waits on the gateway queue until its
//! partner takes it, and what the partner's side says of it comes back as
//! a report.
//!
//! Services has its partners on X.25 or 802.2; here they are on TCP (RFC
//! 1006), and an NSAP is a `host:port`.  Only this Mail Service's own users
//! reach X.400: its domains aren't registered in the Clearinghouse.

mod agent;
pub mod ber;
mod convert;
mod names;
pub mod p1;
pub mod p2;
pub mod rts;
pub mod session;
mod transport;

pub use agent::send_due;
pub(super) use agent::answer;

use super::Transfers;
use crate::chs::Name;
use crate::mail::rname::Gateway;
use crate::mail::routing::Report;
use crate::mail::{Result, Store};
use p1::Domain;
use rts::Agent;
use rusqlite::{params, OptionalExtension, Row};

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS x400_partners (
    code TEXT PRIMARY KEY COLLATE NOCASE,
    selector TEXT NOT NULL, address TEXT NOT NULL, agent TEXT NOT NULL, password TEXT NOT NULL,
    last_attempt INTEGER, last_success INTEGER, failure TEXT
);
CREATE TABLE IF NOT EXISTS x400_domains (
    code TEXT PRIMARY KEY COLLATE NOCASE,
    partner TEXT NOT NULL COLLATE NOCASE,
    kind INTEGER NOT NULL, country TEXT NOT NULL COLLATE NOCASE, administration TEXT NOT NULL COLLATE NOCASE, name TEXT NOT NULL COLLATE NOCASE
);
CREATE TABLE IF NOT EXISTS x400_names (id INTEGER PRIMARY KEY, name BLOB NOT NULL UNIQUE);
CREATE TABLE IF NOT EXISTS x400_sent (
    id TEXT NOT NULL, partner TEXT NOT NULL COLLATE NOCASE, number INTEGER NOT NULL,
    message INTEGER NOT NULL REFERENCES messages(id),
    recipient TEXT NOT NULL, user_number INTEGER NOT NULL, report INTEGER NOT NULL, sent INTEGER NOT NULL,
    PRIMARY KEY (id, partner, number)
);
CREATE TABLE IF NOT EXISTS x400_taken (id TEXT PRIMARY KEY, taken INTEGER NOT NULL);
";

/// What this gateway is in X.400, from Add Mail Gateway Info.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Own {
    pub selector: String,
    pub address: String,
    pub country: String,
    pub private: String,
    pub agent: Agent,
}

/// The settings `Own` is kept as.
const OWN: [&str; 6] = ["x400 selector", "x400 address", "x400 country", "x400 private domain", "x400 agent", "x400 password"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Partner {
    pub code: String,
    pub selector: String,
    pub address: String,
    pub agent: Agent,
    pub transfers: Transfers,
}

impl Partner {
    /// How its mail is marked on the gateway queue.
    pub fn line(&self) -> String {
        line(&self.code)
    }
}

/// What part of a country's mail systems a message domain is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reach {
    Administration(String),
    /// A private domain, and the administration domain it is behind, if any.
    Private { administration: String, private: String },
    Organization(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageDomain {
    pub code: String,
    /// The code name of the partner its mail goes through.
    pub partner: String,
    pub country: String,
    pub reach: Reach,
}

impl MessageDomain {
    /// How closely the domain fits a name in it: an organization best, the
    /// administration domain least.
    fn fits(&self, g: &Gateway) -> Option<u8> {
        let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
        if !same(&self.country, &g.country) {
            return None;
        }
        match &self.reach {
            Reach::Organization(o) => same(o, &g.organization).then_some(3),
            Reach::Private { administration, private } => (same(private, &g.private) && (administration.trim().is_empty() || g.administration.trim().is_empty() || same(administration, &g.administration))).then_some(2),
            Reach::Administration(a) => same(a, &g.administration).then_some(1),
        }
    }
}

/// Why a change was refused, in the message texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    CodeKnown,
    NoSuchCode,
    NoSuchPartner,
    NoSuchDomain,
    AdministrationExists,
    PrivateExists,
    OrganizationExists,
    ServedHere,
}

impl Refused {
    pub fn text(self) -> &'static str {
        match self {
            Refused::CodeKnown => "Code name already known to this Mail Service.",
            Refused::NoSuchCode => "Cannot find existing code name.",
            Refused::NoSuchPartner => "No such partner is known to this mail service.",
            Refused::NoSuchDomain => "No such message domain is known to this mail service.",
            Refused::AdministrationExists => "An Administration Management Domain already exists.",
            Refused::PrivateExists => "This Private Management Domain already exists.",
            Refused::OrganizationExists => "This Foreign Organization already exists.",
            Refused::ServedHere => "Message domain is served locally.",
        }
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.text())
    }
}

type Change = Result<std::result::Result<(), Refused>>;

/// A recipient of a message that went out, whose fate its sender wants to
/// know.
struct Sent {
    message: i64,
    recipient: crate::mail::routing::Recipient,
}

/// How a partner's mail is marked on the gateway queue.
pub(super) fn line(code: &str) -> String {
    format!("X.400 {code}")
}

fn partner(r: &Row) -> rusqlite::Result<Partner> {
    Ok(Partner { code: r.get(0)?, selector: r.get(1)?, address: r.get(2)?, agent: Agent { name: r.get(3)?, password: r.get(4)? }, transfers: Transfers { last_attempt: r.get(5)?, last_success: r.get(6)?, failure: r.get(7)? } })
}

fn message_domain(r: &Row) -> rusqlite::Result<MessageDomain> {
    let (administration, name): (String, String) = (r.get(4)?, r.get(5)?);
    let reach = match r.get::<_, i64>(2)? {
        1 => Reach::Administration(name),
        2 => Reach::Private { administration, private: name },
        _ => Reach::Organization(name),
    };
    Ok(MessageDomain { code: r.get(0)?, partner: r.get(1)?, country: r.get(3)?, reach })
}

impl Store {
    /// What this gateway is in X.400, once that was set.
    pub fn x400_own(&self) -> Option<Own> {
        let [selector, address, country, private, name, password] = OWN.map(|k| self.gateway_setting(k));
        Some(Own { selector: selector?, address: address?, country: country?, private: private?, agent: Agent { name: name?, password: password? } })
    }

    pub fn set_x400_own(&self, own: Option<&Own>) -> Result<()> {
        let Some(o) = own else {
            return OWN.iter().try_for_each(|k| self.db.lock().execute("DELETE FROM gateway WHERE key = ?1", [k]).map(|_| ())).map_err(Into::into);
        };
        OWN.iter().zip([&o.selector, &o.address, &o.country, &o.private, &o.agent.name, &o.agent.password]).try_for_each(|(k, v)| self.set_gateway_setting(k, v))
    }

    /// This gateway's own management domain: it is in the administration
    /// domain it knows, if it knows one.
    pub fn x400_domain(&self, own: &Own) -> Domain {
        let administration = self.x400_domains().unwrap_or_default().into_iter().find_map(|d| if let Reach::Administration(a) = d.reach { Some(a) } else { None });
        Domain { country: own.country.clone(), administration: administration.unwrap_or_else(|| " ".into()), private: own.private.clone() }
    }

    pub fn x400_partners(&self) -> Result<Vec<Partner>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT code, selector, address, agent, password, last_attempt, last_success, failure FROM x400_partners ORDER BY code LIMIT 1000")?;
        let v = q.query_map([], partner)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub fn x400_partner(&self, code: &str) -> Result<Option<Partner>> {
        Ok(self.x400_partners()?.into_iter().find(|p| p.code.eq_ignore_ascii_case(code)))
    }

    pub fn x400_domains(&self) -> Result<Vec<MessageDomain>> {
        let c = self.db.lock();
        let mut q = c.prepare("SELECT code, partner, kind, country, administration, name FROM x400_domains ORDER BY code LIMIT 10000")?;
        let v = q.query_map([], message_domain)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    fn x400_code_is_known(&self, code: &str) -> Result<bool> {
        Ok(self.x400_partner(code)?.is_some() || self.x400_domains()?.iter().any(|d| d.code.eq_ignore_ascii_case(code)))
    }

    pub fn add_x400_partner(&self, p: &Partner) -> Change {
        if self.x400_code_is_known(&p.code)? {
            return Ok(Err(Refused::CodeKnown));
        }
        self.db.lock().execute("INSERT INTO x400_partners (code, selector, address, agent, password) VALUES (?1, ?2, ?3, ?4, ?5)", params![p.code, p.selector, p.address, p.agent.name, p.agent.password])?;
        Ok(Ok(()))
    }

    /// Change a partner's address and who it says it is.
    pub fn change_x400_partner(&self, p: &Partner) -> Change {
        let n = self.db.lock().execute("UPDATE x400_partners SET selector = ?2, address = ?3, agent = ?4, password = ?5 WHERE code = ?1", params![p.code, p.selector, p.address, p.agent.name, p.agent.password])?;
        Ok(if n == 0 { Err(Refused::NoSuchPartner) } else { Ok(()) })
    }

    /// Delete a partner and the message domains behind it.
    pub fn delete_x400_partner(&self, code: &str) -> Change {
        self.db.lock().execute("DELETE FROM x400_domains WHERE partner = ?1", [code])?;
        self.gateway_to_pending(&line(code), 0)?;
        let n = self.db.lock().execute("DELETE FROM x400_partners WHERE code = ?1", [code])?;
        Ok(if n == 0 { Err(Refused::NoSuchPartner) } else { Ok(()) })
    }

    pub fn add_x400_domain(&self, d: &MessageDomain) -> Change {
        if self.x400_code_is_known(&d.code)? {
            return Ok(Err(Refused::CodeKnown));
        }
        let Some(p) = self.x400_partner(&d.partner)? else { return Ok(Err(Refused::NoSuchPartner)) };
        let (kind, administration, name) = match &d.reach {
            Reach::Administration(a) => (1, "", a),
            Reach::Private { administration, private } => (2, administration.as_str(), private),
            Reach::Organization(o) => (3, "", o),
        };
        let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
        if self.x400_own().is_some_and(|o| kind == 2 && same(&o.country, &d.country) && same(&o.private, name)) {
            return Ok(Err(Refused::ServedHere));
        }
        for other in self.x400_domains()? {
            match (&other.reach, &d.reach) {
                // A gateway is in one administration domain.
                (Reach::Administration(_), Reach::Administration(_)) => return Ok(Err(Refused::AdministrationExists)),
                (Reach::Private { administration: a, private: p }, Reach::Private { administration: b, private: q }) if same(&other.country, &d.country) && same(a, b) && same(p, q) => return Ok(Err(Refused::PrivateExists)),
                (Reach::Organization(p), Reach::Organization(q)) if same(&other.country, &d.country) && same(p, q) => return Ok(Err(Refused::OrganizationExists)),
                _ => {}
            }
        }
        self.db.lock().execute("INSERT INTO x400_domains (code, partner, kind, country, administration, name) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![d.code, p.code, kind, d.country, administration, name])?;
        Ok(Ok(()))
    }

    /// Delete a message domain.  What waits for its partner is routed anew,
    /// so that senders hear of what can't go any more.
    pub fn delete_x400_domain(&self, code: &str) -> Change {
        let Some(d) = self.x400_domains()?.into_iter().find(|d| d.code.eq_ignore_ascii_case(code)) else { return Ok(Err(Refused::NoSuchDomain)) };
        self.db.lock().execute("DELETE FROM x400_domains WHERE code = ?1", [code])?;
        self.gateway_to_pending(&line(&d.partner), 0)?;
        Ok(Ok(()))
    }

    /// Give a partner or a message domain a new code name.
    pub fn rename_x400(&self, code: &str, new: &str) -> Change {
        if !self.x400_code_is_known(code)? {
            return Ok(Err(Refused::NoSuchCode));
        }
        if !code.eq_ignore_ascii_case(new) && self.x400_code_is_known(new)? {
            return Ok(Err(Refused::CodeKnown));
        }
        let c = self.db.lock();
        c.execute("UPDATE x400_partners SET code = ?2 WHERE code = ?1", [code, new])?;
        c.execute("UPDATE x400_domains SET code = ?2 WHERE code = ?1", [code, new])?;
        c.execute("UPDATE x400_domains SET partner = ?2 WHERE partner = ?1", [code, new])?;
        c.execute("UPDATE x400_sent SET partner = ?2 WHERE partner = ?1", [code, new])?;
        c.execute("UPDATE gateway_queue SET phone = ?2 WHERE phone = ?1", [line(code), line(new)])?;
        Ok(Ok(()))
    }

    /// Forget all of X.400 but the mail in the mailboxes.
    pub fn expunge_x400(&self) -> Result<()> {
        self.set_x400_own(None)?;
        for p in self.x400_partners()? {
            let _ = self.delete_x400_partner(&p.code)?;
        }
        self.forget_x400_sent(i64::MAX).map(|_| ())
    }

    /// The name in X.400 a name stands for: as it says, or as kept for one
    /// too long to say.
    fn x400_named(&self, n: &Name) -> Option<Gateway> {
        if let Some(number) = names::number(n) {
            let kept: Vec<u8> = self.db.lock().query_row("SELECT name FROM x400_names WHERE id = ?1", [number], |r| r.get(0)).optional().ok().flatten()?;
            return p1::read_name(&ber::read(&kept).ok()?).ok();
        }
        names::read(n)
    }

    /// The partner mail for `n` goes through, if `n` is in a message domain.
    pub(super) fn x400_route(&self, n: &Name) -> Option<(Gateway, String)> {
        let g = self.x400_named(n)?;
        let domains = self.x400_domains().ok()?;
        let best = |g: &Gateway| domains.iter().filter_map(|d| Some((d.fits(g)?, d))).max_by_key(|(fit, _)| *fit).map(|(_, d)| d.partner.clone());
        if let Some(partner) = best(&g) {
            return Some((g, partner));
        }
        // `US%ATTMAIL` may name an administration domain just as well.
        let g = Gateway { administration: g.private.clone(), private: String::new(), ..g };
        best(&g).filter(|_| n.organization.matches('%').count() == 1).map(|p| (g, p))
    }

    /// The name people here know someone in X.400 by.
    fn x400_name(&self, g: &Gateway) -> Name {
        if let Some(n) = names::write(g) {
            return n;
        }
        let whole = p1::name(ber::SEQUENCE, g);
        let kept = || -> Result<i64> {
            let c = self.db.lock();
            c.execute("INSERT OR IGNORE INTO x400_names (name) VALUES (?1)", [&whole])?;
            Ok(c.query_row("SELECT id FROM x400_names WHERE name = ?1", [&whole], |r| r.get(0))?)
        };
        names::short(g, kept().unwrap_or(0))
    }

    fn note_x400_attempt(&self, code: &str, now: i64, failure: Option<&str>) -> Result<()> {
        self.db.lock().execute("UPDATE x400_partners SET last_attempt = ?2, failure = ?3, last_success = CASE WHEN ?3 IS NULL THEN ?2 ELSE last_success END WHERE code = ?1", params![code, now, failure])?;
        Ok(())
    }

    fn note_x400_sent(&self, id: &str, partner: &str, number: u32, s: &Sent, now: i64) -> Result<()> {
        self.db.lock().execute(
            "INSERT OR REPLACE INTO x400_sent (id, partner, number, message, recipient, user_number, report, sent) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![id, partner, number, s.message, s.recipient.name.to_string(), s.recipient.id, s.recipient.report as u16, now],
        )?;
        Ok(())
    }

    /// The recipient a report is about, who is then heard of no more.
    fn settle_x400_sent(&self, id: &str, partner: &str, number: u32) -> Result<Option<Sent>> {
        let c = self.db.lock();
        Ok(c.query_row("DELETE FROM x400_sent WHERE id = ?1 AND partner = ?2 AND number = ?3 RETURNING message, recipient, user_number, report", params![id, partner, number], |r| {
            let recipient = crate::mail::routing::Recipient { name: Name::parse(&r.get::<_, String>(1)?, &Name::default()), id: r.get(2)?, report: Report::from_word(r.get(3)?) };
            Ok(Sent { message: r.get(0)?, recipient })
        })
        .optional()?)
    }

    /// Wait no longer for reports of what was sent before `then`: how many.
    fn forget_x400_sent(&self, then: i64) -> Result<usize> {
        let messages: Vec<i64> = {
            let c = self.db.lock();
            let mut q = c.prepare("DELETE FROM x400_sent WHERE sent < ?1 RETURNING message")?;
            let v = q.query_map([then], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
            v
        };
        messages.iter().try_for_each(|m| self.collect(*m))?;
        Ok(messages.len())
    }

    /// Whether a message that came was taken before.  A partner sends one
    /// again when it didn't hear that it arrived.
    fn x400_taken(&self, id: &str) -> Result<bool> {
        Ok(self.db.lock().query_row("SELECT 1 FROM x400_taken WHERE id = ?1", [id], |_| Ok(())).optional()?.is_some())
    }

    fn note_x400_taken(&self, id: &str, now: i64) -> Result<()> {
        let c = self.db.lock();
        c.execute("INSERT OR IGNORE INTO x400_taken (id, taken) VALUES (?1, ?2)", params![id, now])?;
        c.execute("DELETE FROM x400_taken WHERE taken < ?1", [now - agent::REMEMBERED])?;
        Ok(())
    }
}

/// Read what came as a transfer or a message, for the tests with damaged
/// ones.
#[cfg(test)]
pub fn made_of(b: &[u8]) {
    let content = match p1::decode(b) {
        Ok(p1::Mpdu::User(e, content)) => {
            let _ = names::write(&e.originator);
            content
        }
        _ => b.to_vec(),
    };
    if let Ok(p2::Content::Message(m)) = p2::decode(&content) {
        let _ = convert::incoming(&m, "Ann", "Jim", &|g| names::write(g).map_or_else(String::new, |n| n.to_string()));
    }
}

#[cfg(test)]
mod tests;
