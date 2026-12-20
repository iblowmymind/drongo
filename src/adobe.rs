//! The Adobe Service: the databases ("AR systems") of XDE's Adobe
//! action-request tools, as the XDE 5.0 AdobeService.bcd serves them.
//!
//! An AR system is a system description (its name, where its ARs are
//! kept, its field list), a few parameters (the next submit number, the
//! hours of the daily accelerator update), a default `.user` file, and
//! accelerators: each AR's value of each field but the unbounded strings,
//! so that queries need not read every AR.  The ARs themselves are text
//! files `nnnnn.AR` on a File Service, which the Adobe tools read and
//! write directly; the service only reads them to rebuild accelerators
//! and edits them when the field list changes.
//!
//! The system description file's syntax and its error texts are those of
//! the Project Management Services System Administrator's Guide
//! (610E00220, chapter 2) and of ParseSystemDescriptionImpl's strings.
//! Everything is kept in `adobe/config.db`; a field list is kept as its
//! Courier standard representation.

use crate::prefix::{Db, Error};
use crate::xns::courier::{Malformed, Reader, Writer};
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

/// The Adobe Courier program and its one version.
pub const PROGRAM: u32 = 75;
pub const VERSION: u16 = 2;

/// The longest bounded string ("MaxLength (1..512)").
pub const MAX_LENGTH: u16 = 512;
/// The most fields, enumerated items and ARs Drongo takes in a list.
pub const MAX_FIELDS: usize = 200;
pub const MAX_ITEMS: usize = 500;
pub const MAX_STRING: usize = 4000;
/// The highest submit number ("Enter Next Submit Number: (1..2147483647)").
pub const MAX_SUBMIT: u32 = 2_147_483_647;
/// An AR the updater heard was about to be stored, and never heard was
/// stored, is updated after five minutes (the guide, 2.4.2).
pub const LOST_UPDATE: i64 = 300;
/// The most bytes of a default `.user` file.
pub const MAX_USER_FILE: usize = 1 << 20;

/// The six tools a field's defaults and places are given for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Edit,
    Submit,
    Report,
    Query,
    Sort,
    QueryList,
}

impl Tool {
    pub const ALL: [Tool; 6] = [Tool::Edit, Tool::Submit, Tool::Report, Tool::Query, Tool::Sort, Tool::QueryList];

    pub const fn name(self) -> &'static str {
        match self {
            Tool::Edit => "Edit",
            Tool::Submit => "Submit",
            Tool::Report => "Report",
            Tool::Query => "Query",
            Tool::Sort => "Sort",
            Tool::QueryList => "QueryList",
        }
    }

    pub fn parse(s: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|t| t.name().eq_ignore_ascii_case(s.trim()))
    }
}

/// A field's information for one tool: its SystemMust default, and where
/// the tool puts it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Info {
    pub default: String,
    pub required: bool,
    pub ord: i16,
    pub co: i16,
    pub width: u16,
}

/// One value of an enumerated field, and the number standing for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub key: u16,
}

/// The values an enumerated field may take while the field it depends on
/// holds the item keyed `key` (0 for an independent field).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Possibility {
    pub key: u16,
    pub items: Vec<Item>,
}

/// A field's type and its type's attributes; the ordinals are Adobe2.cr's
/// FieldType.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    ArId,
    DateTime,
    Numeric,
    Bounded(u16),
    /// `depends_on` is the 1-based number of the field it depends on, 0
    /// for none.
    Enumerated { depends_on: u16, possibilities: Vec<Possibility> },
    Unbounded,
}

impl Kind {
    pub const fn ordinal(&self) -> u16 {
        match self {
            Kind::ArId => 0,
            Kind::DateTime => 1,
            Kind::Numeric => 2,
            Kind::Bounded(_) => 3,
            Kind::Enumerated { .. } => 4,
            Kind::Unbounded => 5,
        }
    }

    /// The type's name in a description file.
    pub const fn label(&self) -> &'static str {
        match self {
            Kind::ArId => "ARId",
            Kind::DateTime => "DateTime",
            Kind::Numeric => "Numeric",
            Kind::Bounded(_) => "BoundedString",
            Kind::Enumerated { .. } => "Enumerated",
            Kind::Unbounded => "UnboundedString",
        }
    }

    /// Every item of every possibility.
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        let ps: &[Possibility] = match self {
            Kind::Enumerated { possibilities, .. } => possibilities,
            _ => &[],
        };
        ps.iter().flat_map(|p| p.items.iter())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub tools: [Info; 6],
    pub kind: Kind,
}

impl Field {
    pub fn new(name: &str, kind: Kind) -> Field {
        Field { name: name.to_string(), tools: Default::default(), kind }
    }

    /// Whether it has an accelerator (all but unbounded strings).
    pub fn accelerated(&self) -> bool {
        self.kind != Kind::Unbounded
    }
}

/// A field's value, as accelerators keep it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Ar(u32),
    /// Xerox time; 0 for none.
    Time(u32),
    Numeric(u32),
    Bounded(String),
    Enumerated(u16),
}

impl Value {
    fn sql(&self) -> rusqlite::types::Value {
        match self {
            Value::Ar(n) | Value::Time(n) | Value::Numeric(n) => rusqlite::types::Value::Integer(i64::from(*n)),
            Value::Enumerated(n) => rusqlite::types::Value::Integer(i64::from(*n)),
            Value::Bounded(s) => rusqlite::types::Value::Text(s.clone()),
        }
    }

    fn from_sql(kind: &Kind, v: rusqlite::types::Value) -> Option<Value> {
        use rusqlite::types::Value as V;
        let n = |v: V| match v {
            V::Integer(n) => u32::try_from(n).ok(),
            _ => None,
        };
        Some(match kind {
            Kind::ArId => Value::Ar(n(v)?),
            Kind::DateTime => Value::Time(n(v)?),
            Kind::Numeric => Value::Numeric(n(v)?),
            Kind::Enumerated { .. } => Value::Enumerated(u16::try_from(n(v)?).ok()?),
            Kind::Bounded(_) => match v {
                V::Text(s) => Value::Bounded(s),
                _ => return None,
            },
            Kind::Unbounded => return None,
        })
    }

    /// The value as the Adobe tools show it.
    pub fn text(&self, kind: &Kind) -> String {
        match self {
            Value::Ar(n) | Value::Numeric(n) => n.to_string(),
            Value::Time(0) => String::new(),
            Value::Time(t) => crate::exec::format::local_date(i64::from(*t) - crate::xns::filing::tree::XEROX_EPOCH),
            Value::Bounded(s) => s.clone(),
            Value::Enumerated(k) => kind.items().find(|i| i.key == *k).map_or_else(String::new, |i| i.name.clone()),
        }
    }

    /// A value from an AR's text; None for an empty or NIL one.
    pub fn parse(kind: &Kind, text: &str) -> Option<Value> {
        let t = text.trim();
        if t.is_empty() || t.eq_ignore_ascii_case("NIL") {
            return None;
        }
        Some(match kind {
            Kind::ArId => Value::Ar(t.parse().ok()?),
            Kind::Numeric => Value::Numeric(t.parse().ok()?),
            Kind::DateTime => Value::Time(parse_datetime(t)?),
            Kind::Bounded(max) => Value::Bounded(t.chars().take(usize::from(*max)).collect()),
            Kind::Enumerated { .. } => Value::Enumerated(kind.items().find(|i| i.name.eq_ignore_ascii_case(t))?.key),
            Kind::Unbounded => return None,
        })
    }
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A DateTime field's text, `dd-mmm-yy` and optionally `hh:mm:ss` (the
/// guide, 2.3.1), in the server's local time, as Xerox time.
pub fn parse_datetime(s: &str) -> Option<u32> {
    let mut it = s.split_whitespace();
    let mut p = it.next()?.split('-');
    let d: u32 = p.next()?.parse().ok()?;
    let mon = p.next()?;
    let m = MONTHS.iter().position(|x| mon.get(..3).is_some_and(|mon| x.eq_ignore_ascii_case(mon)))? as u32 + 1;
    let mut y: i64 = p.next()?.parse().ok()?;
    if y < 100 {
        y += 1900;
    }
    if !(1..=31).contains(&d) || !(1901..=2100).contains(&y) {
        return None;
    }
    let (mut hh, mut mm, mut ss) = (0, 0, 0);
    if let Some(hms) = it.next() {
        let mut t = hms.split(':').map(str::parse::<i64>);
        hh = t.next()?.ok()?;
        mm = t.next().unwrap_or(Ok(0)).ok()?;
        ss = t.next().unwrap_or(Ok(0)).ok()?;
        if hh > 23 || mm > 59 || ss > 59 {
            return None;
        }
    }
    let unix = crate::store::days_from_civil(y, m, d) * 86_400 + hh * 3600 + mm * 60 + ss - crate::time::host_utc_offset();
    u32::try_from(unix + crate::xns::filing::tree::XEROX_EPOCH).ok()
}

/// `hh:mm` or `hh:mm:ss` on the 24-hour clock, as seconds since midnight
/// (Set Start Time, Set Stop Time).
pub fn parse_clock(s: &str) -> Option<u32> {
    let mut t = s.trim().split(':').map(|p| p.trim().parse::<u32>());
    let h = t.next()?.ok()?;
    let m = t.next()?.ok()?;
    let sec = t.next().unwrap_or(Ok(0)).ok()?;
    if t.next().is_some() || h > 23 || m > 59 || sec > 59 {
        return None;
    }
    Some(h * 3600 + m * 60 + sec)
}

/// Seconds since midnight as `hh:mm:ss`.
pub fn show_clock(t: u32) -> String {
    format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}

/// A field list in Courier's standard representation (Adobe2.cr's
/// FieldList).
pub fn write_fields(w: &mut Writer, fields: &[Field]) {
    w.word(fields.len() as u16);
    for f in fields {
        write_field(w, f);
    }
}

pub fn write_field(w: &mut Writer, f: &Field) {
    w.word(f.kind.ordinal()).string(&f.name);
    for t in &f.tools {
        w.string(&t.default).bool(t.required).word(t.ord as u16).word(t.co as u16).word(t.width);
    }
    match &f.kind {
        Kind::Bounded(n) => {
            w.word(*n);
        }
        Kind::Enumerated { depends_on, possibilities } => {
            w.word(*depends_on).word(possibilities.len() as u16);
            for p in possibilities {
                w.word(p.key).word(p.items.len() as u16);
                for i in &p.items {
                    w.string(&i.name).word(i.key);
                }
            }
        }
        _ => {}
    }
}

pub fn read_fields(r: &mut Reader) -> Result<Vec<Field>, Malformed> {
    let n = usize::from(r.word()?);
    if n > MAX_FIELDS {
        return Err(Malformed);
    }
    (0..n).map(|_| read_field(r)).collect()
}

fn bounded_string(r: &mut Reader) -> Result<String, Malformed> {
    let s = r.string()?;
    if s.len() > MAX_STRING {
        return Err(Malformed);
    }
    Ok(s)
}

pub fn read_field(r: &mut Reader) -> Result<Field, Malformed> {
    let tag = r.word()?;
    let name = bounded_string(r)?;
    let mut tools: [Info; 6] = Default::default();
    for t in &mut tools {
        *t = Info { default: bounded_string(r)?, required: r.bool()?, ord: r.word()? as i16, co: r.word()? as i16, width: r.word()? };
    }
    let kind = match tag {
        0 => Kind::ArId,
        1 => Kind::DateTime,
        2 => Kind::Numeric,
        3 => Kind::Bounded(r.word()?),
        4 => {
            let depends_on = r.word()?;
            let n = usize::from(r.word()?);
            if n > MAX_ITEMS {
                return Err(Malformed);
            }
            let mut possibilities = Vec::with_capacity(n);
            for _ in 0..n {
                let key = r.word()?;
                let m = usize::from(r.word()?);
                if m > MAX_ITEMS {
                    return Err(Malformed);
                }
                let items = (0..m).map(|_| Ok(Item { name: bounded_string(r)?, key: r.word()? })).collect::<Result<_, Malformed>>()?;
                possibilities.push(Possibility { key, items });
            }
            Kind::Enumerated { depends_on, possibilities }
        }
        5 => Kind::Unbounded,
        _ => return Err(Malformed),
    };
    Ok(Field { name, tools, kind })
}

/// A system description, as a description file gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Description {
    pub name: String,
    pub host: String,
    pub directory: String,
    pub version: u32,
    pub fields: Vec<Field>,
}

/// One attribute line, `Name: value`.
fn attribute(line: &str) -> Option<(String, &str)> {
    let (k, v) = line.split_once(':')?;
    let k: String = k.chars().filter(|c| !c.is_whitespace()).collect();
    (!k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric())).then_some((k, v.trim()))
}

/// A value: quoted (`"Personnel Records"`) or bare to the end.
fn unquote(v: &str) -> &str {
    let v = v.trim();
    v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v)
}

/// A bracketed record value, `[field: Section, item: "Other"]`, as its
/// pairs.
fn record(v: &str) -> Option<Vec<(String, String)>> {
    let v = v.trim();
    let inner = v.strip_prefix('[')?.strip_suffix(']')?;
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in inner.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                cur.push(c);
            }
            ',' if !quoted => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    parts.push(cur);
    parts
        .iter()
        .map(|p| {
            let (k, v) = p.split_once(':')?;
            Some((k.trim().to_ascii_lowercase(), unquote(v).to_string()))
        })
        .collect()
}

/// A field section as read, before its dependency is resolved.
struct Section {
    name: String,
    kind: Option<String>,
    max: Option<u16>,
    /// DependsOn's field and item, None for NIL.
    depends: Option<(String, String)>,
    items: Vec<(String, Option<u16>)>,
    defaults: Vec<(Tool, String)>,
    lines: usize,
}

/// Read a system description file.  The errors are
/// ParseSystemDescriptionImpl's texts.
pub fn parse_description(text: &str) -> Result<Description, String> {
    let mut params: HashMap<String, String> = HashMap::new();
    let mut sections: Vec<Section> = Vec::new();
    let mut in_params = false;
    let mut seen_params = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("--") {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') && attribute(line).is_none() {
            let name = line[1..line.len() - 1].trim().to_string();
            if name.eq_ignore_ascii_case("SystemParams") {
                if seen_params {
                    return Err("Error - Duplicate Section!".into());
                }
                seen_params = true;
                in_params = true;
            } else {
                in_params = false;
                sections.push(Section { name, kind: None, max: None, depends: None, items: Vec::new(), defaults: Vec::new(), lines: 0 });
            }
            continue;
        }
        let Some((key, value)) = attribute(line) else {
            return Err("Error - Missing or bad attribute!".into());
        };
        if in_params {
            params.insert(key.to_ascii_lowercase(), unquote(value).to_string());
            continue;
        }
        let Some(s) = sections.last_mut() else {
            return Err("Error - Missing or bad attribute!".into());
        };
        s.lines += 1;
        let bad = |s: &Section| format!("Error - Missing or bad attribute value for {}", s.name);
        match key.to_ascii_lowercase().as_str() {
            "type" => s.kind = Some(unquote(value).to_string()),
            "maxlength" => s.max = Some(unquote(value).parse().ok().filter(|n| (1..=MAX_LENGTH).contains(n)).ok_or_else(|| bad(s))?),
            "dependson" => {
                let r = record(value).ok_or_else(|| bad(s))?;
                let get = |k: &str| r.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
                let (f, i) = (get("field").ok_or_else(|| bad(s))?, get("item").ok_or_else(|| bad(s))?);
                s.depends = (!f.eq_ignore_ascii_case("NIL")).then_some((f, i));
            }
            "enumerateditem" => {
                let r = record(value).ok_or_else(|| bad(s))?;
                let name = r.iter().find(|(n, _)| n == "name").map(|(_, v)| v.clone()).ok_or_else(|| bad(s))?;
                let key = match r.iter().find(|(n, _)| n == "key") {
                    Some((_, v)) => Some(v.parse::<u16>().map_err(|_| bad(s))?),
                    None => None,
                };
                if s.items.len() >= MAX_ITEMS {
                    return Err(bad(s));
                }
                s.items.push((name, key));
            }
            "default" => {
                let r = record(value).ok_or_else(|| bad(s))?;
                let tool = r.iter().find(|(n, _)| n == "tool").and_then(|(_, v)| Tool::parse(v)).ok_or_else(|| bad(s))?;
                let d = r.iter().find(|(n, _)| n == "default").map(|(_, v)| v.clone()).ok_or_else(|| bad(s))?;
                s.defaults.push((tool, d));
            }
            _ => return Err(format!("Error - Missing or bad attribute  {}", s.name)),
        }
    }
    if !seen_params && sections.is_empty() {
        return Err("Error - Empty Description!".into());
    }
    let param = |k: &str| params.get(k).cloned().ok_or_else(|| "Error - Missing or bad attribute!".to_string());
    let name = param("systemname")?;
    let host = param("host")?;
    let directory = param("directory")?;
    let version: u32 = param("version")?.parse().map_err(|_| "Error - Missing or bad attribute value!".to_string())?;
    let count: usize = param("numberoffields")?.parse().map_err(|_| "Error - Missing or bad attribute value!".to_string())?;

    // Merge the sections of a dependent enumerated field, then make the
    // fields in the order they first appear.
    let mut fields: Vec<Field> = Vec::new();
    let mut dependencies: Vec<Vec<(String, String)>> = Vec::new();
    let mut next_key = sections.iter().flat_map(|s| s.items.iter().filter_map(|i| i.1)).max().unwrap_or(0);
    for s in &sections {
        if s.lines == 0 {
            return Err(format!("Error - {} has an empty description!", s.name));
        }
        let mut items: Vec<Item> = Vec::new();
        for (n, k) in &s.items {
            let key = k.unwrap_or_else(|| {
                next_key += 1;
                next_key
            });
            items.push(Item { name: n.clone(), key });
        }
        if let Some(i) = fields.iter().position(|f| f.name.eq_ignore_ascii_case(&s.name)) {
            let merges = matches!(fields[i].kind, Kind::Enumerated { .. }) && s.kind.as_deref().is_none_or(|k| k.eq_ignore_ascii_case("Enumerated")) && s.depends.is_some() && !dependencies[i].is_empty();
            if !merges {
                return Err(format!("Error - {} is duplicated!", s.name));
            }
            if let Kind::Enumerated { possibilities, .. } = &mut fields[i].kind {
                possibilities.push(Possibility { key: 0, items });
            }
            dependencies[i].extend(s.depends.clone());
            continue;
        }
        let kind = match s.kind.as_deref().map(str::to_ascii_lowercase).as_deref() {
            Some("arid") => Kind::ArId,
            Some("datetime") => Kind::DateTime,
            Some("numeric") => Kind::Numeric,
            Some("boundedstring") => Kind::Bounded(s.max.ok_or_else(|| format!("Error - Missing or bad attribute value for {}", s.name))?),
            Some("enumerated") => Kind::Enumerated { depends_on: 0, possibilities: vec![Possibility { key: 0, items }] },
            Some("unboundedstring") => Kind::Unbounded,
            _ => return Err(format!("Error - Missing or bad attribute value for {}", s.name)),
        };
        if kind == Kind::ArId && fields.iter().any(|f| f.kind == Kind::ArId) {
            return Err("Error - More than one ARId field specified!".into());
        }
        let mut f = Field::new(&s.name, kind);
        for (t, d) in &s.defaults {
            f.tools[*t as usize] = Info { default: d.clone(), required: true, ..Info::default() };
        }
        fields.push(f);
        dependencies.push(s.depends.clone().into_iter().collect());
        if fields.len() > MAX_FIELDS {
            return Err("Error - Not as many fields as described!".into());
        }
    }
    if !fields.iter().any(|f| f.kind == Kind::ArId) {
        return Err("Error - No ARId field specified!".into());
    }
    if fields.len() != count {
        return Err("Error - Not as many fields as described!".into());
    }
    // Resolve each dependent possibility to its field and item.
    let snapshot = fields.clone();
    for (i, deps) in dependencies.iter().enumerate() {
        let Kind::Enumerated { depends_on, possibilities } = &mut fields[i].kind else { continue };
        for (p, (field, item)) in possibilities.iter_mut().zip(deps) {
            let missing = || format!("Error - Dependent item not found for section {}", snapshot[i].name);
            let at = snapshot.iter().position(|f| f.name.eq_ignore_ascii_case(field)).filter(|&j| j != i).ok_or_else(missing)?;
            if !matches!(snapshot[at].kind, Kind::Enumerated { .. }) {
                return Err(missing());
            }
            p.key = snapshot[at].kind.items().find(|it| it.name.eq_ignore_ascii_case(item)).ok_or_else(missing)?.key;
            *depends_on = at as u16 + 1;
        }
    }
    Ok(Description { name, host, directory, version, fields })
}

fn quote(s: &str) -> String {
    format!("\"{s}\"")
}

/// A system description as a description file (Backup Systems' copy).
pub fn render_description(d: &Description) -> String {
    let mut t = format!(
        "[SystemParams]\nSystemName: {}\nHost: {}\nDirectory: {}\nVersion: {}\nNumberOfFields: {}\n",
        quote(&d.name),
        quote(&d.host),
        quote(&d.directory),
        d.version,
        d.fields.len()
    );
    for f in &d.fields {
        let defaults: String = Tool::ALL
            .iter()
            .zip(&f.tools)
            .filter(|(_, i)| !i.default.is_empty())
            .map(|(tool, i)| format!("Default: [tool: {}, default: {}]\n", tool.name(), quote(&i.default)))
            .collect();
        match &f.kind {
            Kind::Enumerated { depends_on, possibilities } => {
                for p in possibilities {
                    t.push_str(&format!("\n[{}]\nType: Enumerated\n", f.name));
                    let on = usize::from(*depends_on).checked_sub(1).and_then(|j| d.fields.get(j));
                    match on {
                        Some(g) => {
                            let item = g.kind.items().find(|i| i.key == p.key).map_or("NIL", |i| i.name.as_str());
                            t.push_str(&format!("DependsOn: [field: {}, item: {}]\n", quote(&g.name), quote(item)));
                        }
                        None => t.push_str("DependsOn: [field: NIL, item: NIL]\n"),
                    }
                    for i in &p.items {
                        t.push_str(&format!("EnumeratedItem: [name: {}, key: {}]\n", quote(&i.name), i.key));
                    }
                    t.push_str(&defaults);
                }
            }
            k => {
                t.push_str(&format!("\n[{}]\nType: {}\n", f.name, k.label()));
                if let Kind::Bounded(n) = k {
                    t.push_str(&format!("MaxLength: {n}\n"));
                }
                t.push_str(&defaults);
            }
        }
    }
    t
}

/// An AR file's fields and values: `Field: value` lines ending in CR, a
/// `'` quoting the character after it (ARAccessImpl's CopyAR).  A line
/// feed after the CR is let go.
pub fn parse_ar(data: &[u8]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut it = data.iter().map(|&b| char::from(b)).peekable();
    'ar: while it.peek().is_some() {
        let mut field = String::new();
        loop {
            match it.next() {
                None => break 'ar,
                Some(':') => break,
                Some('\'') => field.extend(it.next()),
                Some('\r' | '\n') if field.is_empty() => {}
                Some(c) => field.push(c),
            }
        }
        if it.peek() == Some(&' ') {
            it.next();
        }
        let mut value = String::new();
        loop {
            match it.next() {
                None | Some('\r') => break,
                Some('\'') => value.extend(it.next()),
                Some(c) => value.push(c),
            }
        }
        if it.peek() == Some(&'\n') {
            it.next();
        }
        if out.len() < MAX_FIELDS * 4 {
            out.push((field.trim().to_string(), value));
        }
    }
    out
}

/// An AR file from its fields and values.
pub fn write_ar(fields: &[(String, String)]) -> Vec<u8> {
    let mut out = Vec::new();
    let put = |s: &str, out: &mut Vec<u8>| {
        for c in s.chars() {
            if matches!(c, '\'' | '\r' | ':') {
                out.push(b'\'');
            }
            out.push(u8::try_from(u32::from(c)).unwrap_or(b'?'));
        }
    };
    for (f, v) in fields {
        put(f, &mut out);
        out.extend_from_slice(b": ");
        let mut value = Vec::new();
        put(v, &mut value);
        // A colon needs no quote in a value.
        let mut i = 0;
        while i < value.len() {
            if value[i] == b'\'' && value.get(i + 1) == Some(&b':') {
                value.remove(i);
            }
            i += 1;
        }
        out.extend_from_slice(&value);
        out.push(b'\r');
    }
    out
}

/// An AR's file name: its number in five digits (the guide, 2.1).
pub fn ar_file(n: u32) -> String {
    format!("{n:05}.AR")
}

/// An AR system's parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct System {
    pub name: String,
    pub host: String,
    pub directory: String,
    pub version: u32,
    pub next_submit: u32,
    pub last_ar: u32,
    pub start: Option<u32>,
    pub stop: Option<u32>,
    pub fields: Vec<Field>,
    pub registered: bool,
}

impl System {
    pub fn description(&self) -> Description {
        Description { name: self.name.clone(), host: self.host.clone(), directory: self.directory.clone(), version: self.version, fields: self.fields.clone() }
    }

    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name.eq_ignore_ascii_case(name))
    }

    /// The remote directory its ARs are in.
    pub fn location(&self) -> String {
        format!("({}){}", self.host, self.directory)
    }
}

/// Who is using a system's accelerators (Show Accelerator Activity).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Activity {
    pub readers: u32,
    pub writer: bool,
    pub writers_waiting: u32,
}

impl Activity {
    /// The status word AdobeServerControl shows.
    pub const fn status(self) -> &'static str {
        if self.writer {
            "writerIn"
        } else if self.writers_waiting > 0 {
            "writerWaiting"
        } else if self.readers > 0 {
            "readerIn"
        } else {
            "open"
        }
    }
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS systems (
    name TEXT PRIMARY KEY COLLATE NOCASE,
    host TEXT NOT NULL,
    directory TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    next_submit INTEGER NOT NULL DEFAULT 1,
    last_ar INTEGER NOT NULL DEFAULT 0,
    start_time INTEGER,
    stop_time INTEGER,
    fields BLOB NOT NULL,
    default_user BLOB,
    registered INTEGER NOT NULL DEFAULT 0,
    updated_day INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS accelerators (
    system TEXT NOT NULL COLLATE NOCASE,
    ar INTEGER NOT NULL,
    field TEXT NOT NULL COLLATE NOCASE,
    value,
    PRIMARY KEY (system, ar, field)
);
CREATE TABLE IF NOT EXISTS updates (
    system TEXT NOT NULL COLLATE NOCASE,
    ar INTEGER NOT NULL,
    PRIMARY KEY (system, ar)
);
";

pub struct Store {
    db: Db,
    /// Clients in a call now (Show Client Activity).
    clients: AtomicU32,
    /// ARs about to be stored: when AboutToStore said so.
    storing: Mutex<HashMap<(String, u32), i64>>,
    activity: Mutex<HashMap<String, Activity>>,
    /// Finds a directory's file ID on a File Service of this server
    /// (GetLocationOfARs), set by the server.
    locator: std::sync::OnceLock<Box<Locator>>,
}

/// Given a host and a directory, the directory's file ID if it is on a
/// File Service of this server.
pub type Locator = dyn Fn(&str, &str) -> Option<[u16; 5]> + Send + Sync;

fn blob(fields: &[Field]) -> Vec<u8> {
    let mut w = Writer::default();
    write_fields(&mut w, fields);
    w.done()
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store, Error> {
        std::fs::create_dir_all(dir)?;
        Ok(Store { db: Db::open(&dir.join("config.db"), SCHEMA)?, clients: AtomicU32::new(0), storing: Mutex::default(), activity: Mutex::default(), locator: std::sync::OnceLock::new() })
    }

    fn row(r: &rusqlite::Row) -> rusqlite::Result<System> {
        let fields: Vec<u8> = r.get(8)?;
        Ok(System {
            name: r.get(0)?,
            host: r.get(1)?,
            directory: r.get(2)?,
            version: r.get(3)?,
            next_submit: r.get(4)?,
            last_ar: r.get(5)?,
            start: r.get(6)?,
            stop: r.get(7)?,
            fields: read_fields(&mut Reader::new(&fields)).unwrap_or_default(),
            registered: r.get(9)?,
        })
    }

    const COLUMNS: &str = "name, host, directory, version, next_submit, last_ar, start_time, stop_time, fields, registered";

    pub fn systems(&self) -> Vec<System> {
        let c = self.db.lock();
        let Ok(mut q) = c.prepare(&format!("SELECT {} FROM systems ORDER BY name COLLATE NOCASE", Self::COLUMNS)) else { return Vec::new() };
        q.query_map([], Store::row).map(|rows| rows.flatten().collect()).unwrap_or_default()
    }

    /// A system by its full name, or by its first part when only that is
    /// given.
    pub fn system(&self, name: &str) -> Option<System> {
        let all = self.systems();
        let name = name.trim();
        all.iter().find(|s| s.name.eq_ignore_ascii_case(name)).or_else(|| all.iter().find(|s| !name.contains(':') && s.name.split(':').next().is_some_and(|l| l.eq_ignore_ascii_case(name)))).cloned()
    }

    /// Put a system description: false if a system of that name exists.
    pub fn put(&self, d: &Description) -> Result<bool, Error> {
        if self.system(&d.name).is_some() {
            return Ok(false);
        }
        self.db.lock().execute(
            "INSERT INTO systems (name, host, directory, version, fields) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![d.name, d.host, d.directory, d.version.max(1), blob(&d.fields)],
        )?;
        Ok(true)
    }

    /// Destroy a system: everything the service keeps about it.
    pub fn destroy(&self, name: &str) -> Result<(), Error> {
        let c = self.db.lock();
        for table in ["systems", "accelerators", "updates"] {
            let column = if table == "systems" { "name" } else { "system" };
            c.execute(&format!("DELETE FROM {table} WHERE {column} = ?1"), params![name])?;
        }
        Ok(())
    }

    fn set(&self, name: &str, column: &str, value: &dyn rusqlite::ToSql) -> Result<(), Error> {
        self.db.lock().execute(&format!("UPDATE systems SET {column} = ?2 WHERE name = ?1"), params![name, value])?;
        Ok(())
    }

    fn bump(&self, name: &str) -> Result<(), Error> {
        self.db.lock().execute("UPDATE systems SET version = version + 1 WHERE name = ?1", params![name])?;
        Ok(())
    }

    /// Change Location of ARs: a new version.
    pub fn set_location(&self, name: &str, host: &str, directory: &str) -> Result<(), Error> {
        self.set(name, "host", &host)?;
        self.set(name, "directory", &directory)?;
        self.bump(name)
    }

    /// A new field list: a new version.
    pub fn set_fields(&self, name: &str, fields: &[Field]) -> Result<(), Error> {
        self.set(name, "fields", &blob(fields))?;
        self.bump(name)
    }

    /// Restore a system's description as it was, version and all.
    pub fn restore(&self, d: &Description) -> Result<(), Error> {
        self.db.lock().execute(
            "INSERT INTO systems (name, host, directory, version, fields) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(name) DO UPDATE SET host = ?2, directory = ?3, version = ?4, fields = ?5",
            params![d.name, d.host, d.directory, d.version, blob(&d.fields)],
        )?;
        Ok(())
    }

    pub fn set_next_submit(&self, name: &str, n: u32) -> Result<(), Error> {
        self.set(name, "next_submit", &n)
    }

    /// The next submit number, taken: it goes up by one.
    pub fn take_submit(&self, name: &str) -> Result<Option<u32>, Error> {
        let c = self.db.lock();
        let n: Option<u32> = c.query_row("SELECT next_submit FROM systems WHERE name = ?1", params![name], |r| r.get(0)).optional()?;
        if let Some(n) = n {
            c.execute("UPDATE systems SET next_submit = ?2 WHERE name = ?1", params![name, n.saturating_add(1).min(MAX_SUBMIT)])?;
        }
        Ok(n)
    }

    pub fn set_time(&self, name: &str, start: bool, t: Option<u32>) -> Result<(), Error> {
        self.set(name, if start { "start_time" } else { "stop_time" }, &t)
    }

    pub fn set_registered(&self, name: &str, registered: bool) -> Result<(), Error> {
        self.set(name, "registered", &registered)
    }

    pub fn default_user(&self, name: &str) -> Option<Vec<u8>> {
        self.db.lock().query_row("SELECT default_user FROM systems WHERE name = ?1", params![name], |r| r.get(0)).ok().flatten()
    }

    pub fn set_default_user(&self, name: &str, data: &[u8]) -> Result<(), Error> {
        self.set(name, "default_user", &data)
    }

    /// An AR was stored: the last AR number follows it.
    fn stored(&self, name: &str, ar: u32) -> Result<(), Error> {
        self.db.lock().execute("UPDATE systems SET last_ar = MAX(last_ar, ?2) WHERE name = ?1", params![name, ar])?;
        Ok(())
    }

    /// AboutToStore: the updater waits five minutes to hear it was.
    pub fn about_to_store(&self, name: &str, ar: u32, now: i64) {
        self.storing.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert((name.to_ascii_lowercase(), ar), now);
    }

    /// CompletedUpdate: the AR and its accelerators are stored.
    pub fn completed(&self, name: &str, ar: u32) -> Result<(), Error> {
        self.storing.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&(name.to_ascii_lowercase(), ar));
        self.stored(name, ar)
    }

    /// SubmitFailed: nothing was stored.
    pub fn submit_failed(&self, name: &str, ar: u32) {
        self.storing.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&(name.to_ascii_lowercase(), ar));
    }

    /// ARs whose store was announced over five minutes ago and never
    /// finished go on the update list.
    pub fn lost_updates(&self, now: i64) -> Result<(), Error> {
        let lost: Vec<(String, u32)> = {
            let mut m = self.storing.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let lost: Vec<(String, u32)> = m.iter().filter(|(_, &t)| now - t >= LOST_UPDATE).map(|(k, _)| k.clone()).collect();
            for k in &lost {
                m.remove(k);
            }
            lost
        };
        for (system, ar) in lost {
            self.stored(&system, ar)?;
            self.queue(&system, ar..=ar)?;
        }
        Ok(())
    }

    /// Put ARs on the update list.
    pub fn queue(&self, name: &str, ars: std::ops::RangeInclusive<u32>) -> Result<(), Error> {
        let mut c = self.db.lock();
        let t = c.transaction()?;
        for ar in ars {
            t.execute("INSERT OR IGNORE INTO updates (system, ar) VALUES (?1, ?2)", params![name, ar])?;
        }
        t.commit()?;
        Ok(())
    }

    /// The update list, in order.
    pub fn update_list(&self, name: &str) -> Vec<u32> {
        let c = self.db.lock();
        let Ok(mut q) = c.prepare("SELECT ar FROM updates WHERE system = ?1 ORDER BY ar") else { return Vec::new() };
        q.query_map(params![name], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
    }

    pub fn updated(&self, name: &str, ar: u32) -> Result<(), Error> {
        self.db.lock().execute("DELETE FROM updates WHERE system = ?1 AND ar = ?2", params![name, ar])?;
        Ok(())
    }

    /// The daily update's window: whether it is open at `clock` (seconds
    /// since local midnight) on `day`, and not done yet that day.  A
    /// window may run past midnight (23:00 to 4:00).
    pub fn update_due(&self, s: &System, day: i64, clock: u32) -> bool {
        let (Some(a), Some(b)) = (s.start, s.stop) else { return false };
        let open = if a <= b { (a..b).contains(&clock) } else { clock >= a || clock < b };
        let done: i64 = self.db.lock().query_row("SELECT updated_day FROM systems WHERE name = ?1", params![s.name], |r| r.get(0)).unwrap_or(0);
        open && done != day
    }

    pub fn set_updated_day(&self, name: &str, day: i64) -> Result<(), Error> {
        self.set(name, "updated_day", &day)
    }

    pub fn set_value(&self, system: &str, ar: u32, field: &str, v: Option<&Value>) -> Result<(), Error> {
        let c = self.db.lock();
        match v {
            Some(v) => c.execute("INSERT INTO accelerators (system, ar, field, value) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(system, ar, field) DO UPDATE SET value = ?4", params![system, ar, field, v.sql()])?,
            None => c.execute("DELETE FROM accelerators WHERE system = ?1 AND ar = ?2 AND field = ?3", params![system, ar, field])?,
        };
        Ok(())
    }

    /// Every AR's value of a field, by AR.
    pub fn values(&self, system: &System, field: &str) -> Vec<(u32, Value)> {
        let Some(f) = system.field(field) else { return Vec::new() };
        let c = self.db.lock();
        let Ok(mut q) = c.prepare("SELECT ar, value FROM accelerators WHERE system = ?1 AND field = ?2 ORDER BY ar") else { return Vec::new() };
        q.query_map(params![system.name, field], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, rusqlite::types::Value>(1)?)))
            .map(|rows| rows.flatten().filter_map(|(ar, v)| Some((ar, Value::from_sql(&f.kind, v)?))).collect())
            .unwrap_or_default()
    }

    pub fn value(&self, system: &System, ar: u32, field: &str) -> Option<Value> {
        let f = system.field(field)?;
        let v = self.db.lock().query_row("SELECT value FROM accelerators WHERE system = ?1 AND ar = ?2 AND field = ?3", params![system.name, ar, field], |r| r.get(0)).ok()?;
        Value::from_sql(&f.kind, v)
    }

    /// Drop a field's accelerator (Remove), or move it to a new name.
    pub fn rename_values(&self, system: &str, from: &str, to: Option<&str>) -> Result<(), Error> {
        let c = self.db.lock();
        match to {
            Some(to) => c.execute("UPDATE accelerators SET field = ?3 WHERE system = ?1 AND field = ?2", params![system, from, to])?,
            None => c.execute("DELETE FROM accelerators WHERE system = ?1 AND field = ?2", params![system, from])?,
        };
        Ok(())
    }

    /// Every accelerator entry of a system, for a backup: `ar`, field,
    /// value text, tab-separated.
    pub fn dump_accelerators(&self, system: &System) -> String {
        let mut out = String::new();
        for f in system.fields.iter().filter(|f| f.accelerated()) {
            for (ar, v) in self.values(system, &f.name) {
                let text = match &v {
                    Value::Ar(n) | Value::Time(n) | Value::Numeric(n) => n.to_string(),
                    Value::Enumerated(n) => n.to_string(),
                    Value::Bounded(s) => s.replace(['\t', '\n'], " "),
                };
                out.push_str(&format!("{ar}\t{}\t{text}\n", f.name));
            }
        }
        out
    }

    pub fn load_accelerators(&self, system: &System, text: &str) -> Result<(), Error> {
        for line in text.lines().take(10_000_000) {
            let mut p = line.splitn(3, '\t');
            let (Some(ar), Some(field), Some(v)) = (p.next().and_then(|a| a.parse::<u32>().ok()), p.next(), p.next()) else { continue };
            let Some(f) = system.field(field) else { continue };
            let n = v.parse::<u32>().ok();
            let value = match f.kind {
                Kind::ArId => n.map(Value::Ar),
                Kind::DateTime => n.map(Value::Time),
                Kind::Numeric => n.map(Value::Numeric),
                Kind::Enumerated { .. } => n.and_then(|n| u16::try_from(n).ok()).map(Value::Enumerated),
                Kind::Bounded(_) => Some(Value::Bounded(v.to_string())),
                Kind::Unbounded => None,
            };
            if let Some(v) = value {
                self.set_value(&system.name, ar, &f.name, Some(&v))?;
            }
        }
        Ok(())
    }

    pub fn set_locator(&self, f: Box<Locator>) {
        let _ = self.locator.set(f);
    }

    /// The file ID of a system's AR directory, when this server holds it.
    pub fn locate(&self, host: &str, directory: &str) -> Option<[u16; 5]> {
        self.locator.get().and_then(|f| f(host, directory))
    }

    /// A client's call begins and ends (Show Client Activity).
    pub fn client(&self, on: bool) {
        if on {
            self.clients.fetch_add(1, Ordering::Relaxed);
        } else {
            // Down by one, never below none.
            let mut n = self.clients.load(Ordering::Relaxed);
            while n > 0 {
                match self.clients.compare_exchange_weak(n, n - 1, Ordering::Relaxed, Ordering::Relaxed) {
                    Ok(_) => break,
                    Err(now) => n = now,
                }
            }
        }
    }

    pub fn client_count(&self) -> u32 {
        self.clients.load(Ordering::Relaxed)
    }

    pub fn activity(&self, system: &str) -> Activity {
        self.activity.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&system.to_ascii_lowercase()).copied().unwrap_or_default()
    }

    /// Read (or write) a system's accelerators for the length of `f`.
    pub fn with_accelerators<T>(&self, system: &str, write: bool, f: impl FnOnce() -> T) -> T {
        let key = system.to_ascii_lowercase();
        let change = |d: &dyn Fn(&mut Activity)| {
            let mut m = self.activity.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            d(m.entry(key.clone()).or_default());
        };
        change(&|a| if write { a.writer = true } else { a.readers += 1 });
        let r = f();
        change(&|a| if write { a.writer = false } else { a.readers = a.readers.saturating_sub(1) });
        r
    }
}

/// ARs as runs `(first, count)`, in order.
pub fn runs(ars: &[u32]) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for &a in ars {
        match out.last_mut() {
            Some((s, n)) if s.checked_add(*n) == Some(a) => *n += 1,
            _ => out.push((a, 1)),
        }
    }
    out
}

/// A set of runs as the ARs in it, at most `limit`.
pub fn expand(runs: &[(u32, u32)], limit: usize) -> Vec<u32> {
    runs.iter().flat_map(|&(s, n)| (0..n).map_while(move |i| s.checked_add(i))).take(limit).collect()
}

/// The update list as Examine Update List shows it: `4-24,50`.
pub fn show_runs(ars: &[u32]) -> String {
    runs(ars).iter().map(|&(s, n)| if n == 1 { s.to_string() } else { format!("{s}-{}", s + n - 1) }).collect::<Vec<_>>().join(",")
}

#[cfg(test)]
pub(crate) mod tests;
