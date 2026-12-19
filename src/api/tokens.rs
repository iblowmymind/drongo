//! Management tokens: who may use the management API, and how far.  A
//! token's secret is shown once, when it is made; the prefix keeps only
//! its SHA-256 hash.

use crate::prefix::Db;
use rusqlite::{params, OptionalExtension};
use sha2::{Digest, Sha256};

/// What a token may do; each scope includes the ones before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    /// See the configuration, the services and their statistics.
    Read,
    /// Also run, start and stop services and cancel print jobs.
    Operate,
    /// Also change the profile, the Clearinghouse, ports, volumes and
    /// tokens, and run Executive commands.
    Admin,
}

impl Scope {
    pub const ALL: [Scope; 3] = [Scope::Read, Scope::Operate, Scope::Admin];

    pub const fn name(self) -> &'static str {
        match self {
            Scope::Read => "read",
            Scope::Operate => "operate",
            Scope::Admin => "admin",
        }
    }

    pub fn parse(s: &str) -> Option<Scope> {
        Scope::ALL.into_iter().find(|x| x.name().eq_ignore_ascii_case(s.trim()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub name: String,
    pub scope: Scope,
    /// Unix seconds.
    pub created: i64,
    pub last_used: Option<i64>,
}

/// Why a token was not made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Names are 1 to 64 printable characters.
    BadName,
    Exists,
    Failed(String),
}

impl Refusal {
    pub fn message(&self) -> String {
        match self {
            Refusal::BadName => "A token name is 1 to 64 printable characters.".into(),
            Refusal::Exists => "A token by that name already exists.".into(),
            Refusal::Failed(why) => why.clone(),
        }
    }
}

/// Secrets start with this, so they are easy to recognize in a file.
pub const PREFIX: &str = "drongo-";

fn hash(secret: &str) -> Vec<u8> {
    Sha256::digest(secret.as_bytes()).to_vec()
}

/// Make a token; the secret returned is the only copy.
pub fn create(db: &Db, name: &str, scope: Scope) -> Result<String, Refusal> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(Refusal::BadName);
    }
    let raw = crate::prefix::secret::random::<32>().map_err(|e| Refusal::Failed(e.to_string()))?;
    let secret: String = std::iter::once(PREFIX.to_string()).chain(raw.iter().map(|b| format!("{b:02x}"))).collect();
    let c = db.lock();
    let n = c
        .execute("INSERT OR IGNORE INTO api_tokens (name, hash, scope, created) VALUES (?1, ?2, ?3, ?4)", params![name, hash(&secret), scope.name(), crate::store::now_unix()])
        .map_err(|e| Refusal::Failed(e.to_string()))?;
    if n == 0 {
        return Err(Refusal::Exists);
    }
    Ok(secret)
}

/// The token a secret belongs to, noting that it was used.
pub fn check(db: &Db, secret: &str) -> Option<Token> {
    if !secret.starts_with(PREFIX) || secret.len() > 128 {
        return None;
    }
    let c = db.lock();
    let h = hash(secret);
    let row: Option<(String, String, i64)> = c.query_row("SELECT name, scope, created FROM api_tokens WHERE hash = ?1", params![h], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional().ok()?;
    let (name, scope, created) = row?;
    let now = crate::store::now_unix();
    let _ = c.execute("UPDATE api_tokens SET last_used = ?2 WHERE hash = ?1", params![h, now]);
    Some(Token { name, scope: Scope::parse(&scope)?, created, last_used: Some(now) })
}

pub fn list(db: &Db) -> Vec<Token> {
    let c = db.lock();
    let Ok(mut q) = c.prepare("SELECT name, scope, created, last_used FROM api_tokens ORDER BY name") else { return Vec::new() };
    let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<i64>>(3)?)));
    rows.map(|it| it.flatten().filter_map(|(name, scope, created, last_used)| Some(Token { name, scope: Scope::parse(&scope)?, created, last_used })).collect()).unwrap_or_default()
}

/// Take a token away; whether there was one.
pub fn delete(db: &Db, name: &str) -> bool {
    db.lock().execute("DELETE FROM api_tokens WHERE name = ?1", params![name.trim()]).is_ok_and(|n| n > 0)
}
