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
//! (610E00220, chapter 2) and of ParseSystemDescriptionImpl.
//! Everything is kept in `adobe/config.db`; a field list is kept as its
//! Courier standard representation.

use crate::prefix::{Db, Error, SETTINGS};
use crate::xns::courier::{Malformed, Reader, Writer};
use rusqlite::{params, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

/// The Adobe Courier program and its versions: XDE 5.0's service and
/// tools speak 1, PARC's Cedar client 2.
pub const PROGRAM: u32 = 75;
pub const VERSIONS: (u16, u16) = (1, 2);

/// The key standing for no item: the one every set of values ends with
/// in the service (its "Nil" item), and an independent set's.
pub const NIL: u16 = 0xFFFF;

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

    /// A tool by its name or the beginning of it.  Whatever is none of
    /// the first five is the query list, as in ParseSystemDescriptionImpl.
    pub fn parse(s: &str) -> Tool {
        let s = s.trim().to_ascii_lowercase();
        let named = |t: &Tool| t.name().eq_ignore_ascii_case(&s);
        let begins = |t: &Tool| !s.is_empty() && t.name().to_ascii_lowercase().starts_with(&s);
        Tool::ALL.into_iter().find(named).or_else(|| Tool::ALL.into_iter().find(begins)).unwrap_or(Tool::QueryList)
    }
}

/// A field's information for one tool: its SystemMust default, and where
/// the tool puts it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub default: String,
    pub required: bool,
    pub ord: i16,
    pub co: i16,
    pub width: u16,
}

/// Nowhere yet: the place a new field has until a tool is given one.
impl Default for Info {
    fn default() -> Info {
        Info { default: String::new(), required: false, ord: 0, co: -2, width: 0 }
    }
}

/// One value of an enumerated field, and the number standing for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub key: u16,
}

/// The values an enumerated field may take while the field it depends on
/// holds the item keyed `key` (`NIL` for an independent field).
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
    /// `depends_on` is the place in the field list, from 0, of the field
    /// it depends on.
    Enumerated { depends_on: Option<u16>, possibilities: Vec<Possibility> },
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
    /// What an AR without a value for the field counts as in a lookup.
    pub fn missing(kind: &Kind) -> Option<Value> {
        Some(match kind {
            Kind::ArId => Value::Ar(0),
            Kind::DateTime => Value::Time(0),
            Kind::Numeric => Value::Numeric(0),
            Kind::Bounded(_) => Value::Bounded(String::new()),
            Kind::Enumerated { .. } => Value::Enumerated(NIL),
            Kind::Unbounded => return None,
        })
    }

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
            Value::Time(t) => {
                let unix = i64::from(*t) - crate::xns::filing::tree::XEROX_EPOCH;
                crate::exec::format::zoneless(crate::time::DateTime::from_unix(unix + crate::time::HostZone::at(unix).east))
            }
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

/// A DateTime field's text, `dd-mmm-yy` and optionally `hh:mm:ss` (the
/// guide, 2.3.1), in the server's local time, as Xerox time.
pub fn parse_datetime(s: &str) -> Option<u32> {
    let unix = crate::xtime::parse(s, crate::time::host_utc_offset())?;
    u32::try_from(unix + crate::xns::filing::tree::XEROX_EPOCH).ok()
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

/// A set of values as it is sent: the "Nil" item after the others.
pub fn with_nil(items: &[Item]) -> Vec<(&str, u16)> {
    items.iter().map(|i| (i.name.as_str(), i.key)).chain([("Nil", NIL)]).collect()
}

/// The place of the field depended on, as it is sent.
pub const fn dependency(n: u16) -> Option<u16> {
    if n == NIL {
        None
    } else {
        Some(n)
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
            w.word(depends_on.unwrap_or(NIL)).word(possibilities.len() as u16);
            for p in possibilities {
                let items = with_nil(&p.items);
                w.word(p.key).word(items.len() as u16);
                for (name, key) in items {
                    w.string(name).word(key);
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
            let depends_on = dependency(r.word()?);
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
                let mut items = (0..m).map(|_| Ok(Item { name: bounded_string(r)?, key: r.word()? })).collect::<Result<Vec<_>, Malformed>>()?;
                items.retain(|i| i.key != NIL);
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

/// A value: in single or double quotes (`"Personnel Records"`) or bare to
/// the end.
fn unquote(v: &str) -> &str {
    let v = v.trim();
    let within = |q: char| v.strip_prefix(q).and_then(|v| v.strip_suffix(q));
    within('"').or_else(|| within('\'')).unwrap_or(v)
}

/// A bracketed record value, `[field: Section, item: "Other"]`, as its
/// pairs.
fn record(v: &str) -> Option<Vec<(String, String)>> {
    let v = v.trim();
    let inner = v.strip_prefix('[')?.strip_suffix(']')?;
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut quoted = None;
    for c in inner.chars() {
        match c {
            // A quotation begins a value; a mark within a bare one is part of it.
            '"' | '\'' if quoted.map_or_else(|| cur.trim_end().ends_with(':'), |q| q == c) => {
                quoted = if quoted.is_none() { Some(c) } else { None };
                cur.push(c);
            }
            ',' if quoted.is_none() => parts.push(std::mem::take(&mut cur)),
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

/// What is wrong with a description file; it shows as
/// ParseSystemDescriptionImpl's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Empty,
    Duplicated(String),
    /// The section whose DependsOn names no item there is.
    DependentItem(String),
    FieldCount,
    Attribute { name: &'static str, section: String },
    /// `nth` is the place, from 0, of an EnumeratedItem among its set's.
    Value { name: &'static str, nth: Option<usize>, section: String },
    NoArId,
    SecondArId(String),
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Empty => f.write_str("Error - Empty Description!"),
            Fault::Duplicated(x) => write!(f, "Error - {x} is duplicated!"),
            Fault::DependentItem(x) => write!(f, "Error - Dependent item not found for section {x}"),
            Fault::FieldCount => f.write_str("Error - Not as many fields as described!"),
            Fault::Attribute { name, section } => write!(f, "Error - Missing or bad attribute  {name} in {section}"),
            Fault::Value { name, nth: None, section } => write!(f, "Error - Missing or bad attribute value for {name} in {section}"),
            Fault::Value { name, nth: Some(n), section } => write!(f, "Error - Missing or bad attribute value for {name} ({n}th field) in {section}"),
            Fault::NoArId => f.write_str("Error - No ARId field specified!"),
            Fault::SecondArId(x) => write!(f, "Error - {x}: has type ARId but an ARId field has already been defined!"),
        }
    }
}

/// A `[Section]` of a description file and its attributes in order.
struct Section<'a> {
    name: String,
    attributes: std::iter::Peekable<std::vec::IntoIter<(String, &'a str)>>,
}

impl<'a> Section<'a> {
    /// The value of the next attribute if it is `name`.
    fn next_if(&mut self, name: &str) -> Option<&'a str> {
        self.attributes.next_if(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v)
    }

    fn need(&mut self, name: &'static str) -> Result<&'a str, Fault> {
        self.next_if(name).ok_or_else(|| Fault::Attribute { name, section: self.name.clone() })
    }

    fn bad(&self, name: &'static str) -> Fault {
        Fault::Value { name, nth: None, section: self.name.clone() }
    }
}

/// A description file's sections.  A line that is neither a section nor
/// an attribute is passed over.
fn sections(text: &str) -> Vec<Section<'_>> {
    let mut found: Vec<(String, Vec<(String, &str)>)> = Vec::new();
    for line in text.split(['\r', '\n']).map(str::trim) {
        if line.starts_with("--") {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            found.push((name.trim().to_string(), Vec::new()));
        } else if let (Some(a), Some((_, attributes))) = (attribute(line), found.last_mut()) {
            attributes.push(a);
        }
    }
    found.into_iter().map(|(name, attributes)| Section { name, attributes: attributes.into_iter().peekable() }).collect()
}

/// The one of a record's values named `key`, or by a beginning of it.
fn of<'r>(record: &'r [(String, String)], key: &str) -> Option<&'r str> {
    record.iter().find(|(k, _)| !k.is_empty() && key.starts_with(k.as_str())).map(|(_, v)| v.as_str())
}

/// The first part of a system's name: the service keeps its systems
/// without domain and organization.
pub fn first_part(name: &str) -> &str {
    name.split(':').next().unwrap_or(name).trim()
}

/// A field section's attributes: its type (and what that type takes), its
/// set of values with the field and item they depend on, and its defaults.
type FieldSection = (Kind, Option<(String, String)>, [Info; 6]);

fn field_section(s: &mut Section) -> Result<FieldSection, Fault> {
    const TYPES: [&str; 6] = ["ARID", "DateTime", "Numeric", "BoundedString", "Enumerated", "UnboundedString"];
    let typed = unquote(s.need("Type")?).to_ascii_uppercase();
    let begins = |t: &&str| !typed.is_empty() && t.to_ascii_uppercase().starts_with(&typed);
    let mut depends = None;
    let kind = match TYPES.iter().position(begins) {
        Some(0) => Kind::ArId,
        Some(1) => Kind::DateTime,
        Some(2) => Kind::Numeric,
        Some(3) => {
            let max = unquote(s.need("MaxLength")?).parse().ok().filter(|n| (1..=MAX_LENGTH).contains(n));
            Kind::Bounded(max.ok_or_else(|| s.bad("MaxLength"))?)
        }
        Some(4) => {
            let on = record(s.need("DependsOn")?).ok_or_else(|| s.bad("DependsOn"))?;
            let (Some(field), Some(item)) = (of(&on, "field"), of(&on, "item")) else { return Err(s.bad("DependsOn")) };
            if !field.eq_ignore_ascii_case("NIL") || !item.eq_ignore_ascii_case("NIL") {
                depends = Some((field.to_string(), item.to_string()));
            }
            let mut items = Vec::new();
            let mut value = s.need("EnumeratedItem")?;
            loop {
                let read = record(value).and_then(|r| Some(Item { name: of(&r, "name")?.to_string(), key: of(&r, "key")?.parse().ok().filter(|&k| k != NIL)? }));
                let bad = Fault::Value { name: "EnumeratedItem", nth: Some(items.len()), section: s.name.clone() };
                items.push(read.filter(|_| items.len() < MAX_ITEMS).ok_or(bad)?);
                match s.next_if("EnumeratedItem") {
                    Some(v) => value = v,
                    None => break,
                }
            }
            Kind::Enumerated { depends_on: None, possibilities: vec![Possibility { key: NIL, items }] }
        }
        Some(_) => Kind::Unbounded,
        None => return Err(s.bad("Type")),
    };
    let mut tools: [Info; 6] = Default::default();
    while let Some(v) = s.next_if("Default") {
        let r = record(v).ok_or_else(|| s.bad("Default"))?;
        let (Some(tool), Some(default)) = (of(&r, "tool"), of(&r, "default")) else { return Err(s.bad("Default")) };
        tools[Tool::parse(tool) as usize] = Info { default: default.to_string(), required: true, ..Info::default() };
    }
    Ok((kind, depends, tools))
}

/// Read a system description file, section by section as
/// ParseSystemDescriptionImpl does: the first section is the system's
/// whatever it is called, each other one a field's, and only an enumerated
/// field may have several (one for each item it depends on).  What follows
/// a field's defaults is passed over.  Three liberties: attribute names in
/// any case, a field that depends on a later one, and MaxLength held to
/// the guide's 512.
pub fn parse_description(text: &str) -> Result<Description, Fault> {
    let mut sections = sections(text).into_iter();
    let mut system = sections.next().ok_or(Fault::Empty)?;
    let params: HashMap<String, &str> = system.attributes.by_ref().map(|(k, v)| (k.to_ascii_lowercase(), unquote(v))).collect();
    let param = |name: &'static str| params.get(&name.to_ascii_lowercase()).copied().ok_or_else(|| Fault::Attribute { name, section: system.name.clone() });
    let name = first_part(param("SystemName")?).to_string();
    let host = param("Host")?.to_string();
    let directory = param("Directory")?.to_string();
    let version: u32 = param("Version")?.parse().map_err(|_| system.bad("Version"))?;
    let count: usize = param("NumberOfFields")?.parse().map_err(|_| system.bad("NumberOfFields"))?;

    let mut fields: Vec<Field> = Vec::new();
    // Each field's sets of values, by what they depend on.
    let mut dependencies: Vec<Vec<Option<(String, String)>>> = Vec::new();
    for mut s in sections {
        let (kind, depends, tools) = field_section(&mut s)?;
        if let Some(i) = fields.iter().position(|f| f.name.eq_ignore_ascii_case(&s.name)) {
            let (Kind::Enumerated { possibilities, .. }, Kind::Enumerated { possibilities: more, .. }) = (&mut fields[i].kind, kind) else {
                return Err(Fault::Duplicated(s.name));
            };
            possibilities.extend(more);
            fields[i].tools = tools;
            dependencies[i].push(depends);
            continue;
        }
        if kind == Kind::ArId && fields.iter().any(|f| f.kind == Kind::ArId) {
            return Err(Fault::SecondArId(s.name));
        }
        if fields.len() == MAX_FIELDS {
            return Err(Fault::FieldCount);
        }
        fields.push(Field { name: s.name, tools, kind });
        dependencies.push(vec![depends]);
    }
    if fields.len() != count {
        return Err(Fault::FieldCount);
    }
    if !fields.iter().any(|f| f.kind == Kind::ArId) {
        return Err(Fault::NoArId);
    }
    // Find each set's field and item.
    let all = fields.clone();
    for (i, on) in dependencies.iter().enumerate() {
        let Kind::Enumerated { depends_on, possibilities } = &mut fields[i].kind else { continue };
        for (p, d) in possibilities.iter_mut().zip(on) {
            let Some((field, item)) = d else { continue };
            let missing = || Fault::DependentItem(all[i].name.clone());
            let at = all.iter().position(|f| f.name.eq_ignore_ascii_case(field)).filter(|&j| j != i).ok_or_else(missing)?;
            p.key = all[at].kind.items().find(|it| it.name.eq_ignore_ascii_case(item)).ok_or_else(missing)?.key;
            *depends_on = Some(at as u16);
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
                    let on = depends_on.and_then(|j| d.fields.get(usize::from(j)));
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

/// What a backup keeps of a system's description: the description file and
/// the next submit number, which the parser passes over.
pub fn render_backup(x: &System) -> String {
    render_description(&x.description()).replacen("NumberOfFields:", &format!("{NEXT_SUBMIT}: {}\nNumberOfFields:", x.next_submit), 1)
}

const NEXT_SUBMIT: &str = "NextSubmitNumber";

/// The next submit number a backup keeps.
pub fn next_submit_in(text: &str) -> Option<u32> {
    let (_, n) = text.lines().filter_map(attribute).find(|(k, _)| k == NEXT_SUBMIT)?;
    n.parse().ok().filter(|n| (1..=MAX_SUBMIT).contains(n))
}

/// An AR file's fields and values: `Field: value`, each value ended by two
/// CRs, a `'` quoting the character after it (AdobeSetUpdateImpl).  One CR
/// is taken for two, and line feeds are let go.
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
        put(v, &mut out);
        out.extend_from_slice(b"\r\r");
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
    /// The hours of the round of updates, in seconds since local midnight;
    /// the same time twice for none.
    pub start: u32,
    pub stop: u32,
    pub fields: Vec<Field>,
    pub registered: bool,
}

impl System {
    pub fn description(&self) -> Description {
        Description { name: self.name.clone(), host: self.host.clone(), directory: self.directory.clone(), version: self.version, fields: self.fields.clone() }
    }

    /// The last AR number given out, 0 for none.
    pub const fn last_ar(&self) -> u32 {
        self.next_submit.saturating_sub(1)
    }

    /// Whether the round of updates runs at `clock` (seconds since local
    /// midnight).  Its hours may pass midnight (23:00 to 4:00).
    pub const fn updates_at(&self, clock: u32) -> bool {
        if self.start <= self.stop {
            self.start <= clock && clock < self.stop
        } else {
            clock >= self.start || clock < self.stop
        }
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
CREATE TABLE IF NOT EXISTS ar_systems (
    name TEXT PRIMARY KEY COLLATE NOCASE,
    host TEXT NOT NULL,
    directory TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    next_submit INTEGER NOT NULL DEFAULT 1,
    start_time INTEGER NOT NULL DEFAULT 0,
    stop_time INTEGER NOT NULL DEFAULT 0,
    fields BLOB NOT NULL,
    default_user BLOB,
    registered INTEGER NOT NULL DEFAULT 0,
    last_updated INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS accelerators (
    system TEXT NOT NULL COLLATE NOCASE,
    ar INTEGER NOT NULL,
    field TEXT NOT NULL COLLATE NOCASE,
    value,
    PRIMARY KEY (system, ar, field)
);
CREATE TABLE IF NOT EXISTS ar_updates (
    system TEXT NOT NULL COLLATE NOCASE,
    ar INTEGER NOT NULL,
    ready INTEGER NOT NULL,
    PRIMARY KEY (system, ar)
);
";

pub struct Store {
    db: Db,
    /// Clients in a call now (Show Client Activity).
    clients: AtomicU32,
    /// Systems whose field list is being changed.
    changing: Mutex<HashSet<String>>,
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
    pub(crate) fn db(&self) -> &Db {
        &self.db
    }

    pub fn open(dir: &Path) -> Result<Store, Error> {
        std::fs::create_dir_all(dir)?;
        Ok(Store { db: Db::open(&dir.join("config.db"), &format!("{SCHEMA}{SETTINGS}"))?, clients: AtomicU32::new(0), changing: Mutex::default(), activity: Mutex::default(), locator: std::sync::OnceLock::new() })
    }

    /// The name and description the service is registered under.
    pub fn name(&self) -> Option<(String, String)> {
        self.db.service_name()
    }

    pub fn set_name(&self, name: &str, description: &str) -> Result<(), Error> {
        self.db.set_service_name(name, description)
    }

    fn row(r: &rusqlite::Row) -> rusqlite::Result<System> {
        let fields: Vec<u8> = r.get(7)?;
        Ok(System {
            name: r.get(0)?,
            host: r.get(1)?,
            directory: r.get(2)?,
            version: r.get(3)?,
            next_submit: r.get(4)?,
            start: r.get(5)?,
            stop: r.get(6)?,
            fields: read_fields(&mut Reader::new(&fields)).unwrap_or_default(),
            registered: r.get(8)?,
        })
    }

    const COLUMNS: &str = "name, host, directory, version, next_submit, start_time, stop_time, fields, registered";

    pub fn systems(&self) -> Vec<System> {
        let c = self.db.lock();
        let Ok(mut q) = c.prepare(&format!("SELECT {} FROM ar_systems ORDER BY name COLLATE NOCASE", Self::COLUMNS)) else { return Vec::new() };
        q.query_map([], Store::row).map(|rows| rows.flatten().collect()).unwrap_or_default()
    }

    /// A system by its name; a domain and organization after it are let go.
    pub fn system(&self, name: &str) -> Option<System> {
        let c = self.db.lock();
        c.query_row(&format!("SELECT {} FROM ar_systems WHERE name = ?1", Self::COLUMNS), params![first_part(name)], Store::row).ok()
    }

    /// Put a system description: false if a system of that name exists.
    pub fn put(&self, d: &Description) -> Result<bool, Error> {
        if self.system(&d.name).is_some() {
            return Ok(false);
        }
        self.db.lock().execute(
            "INSERT INTO ar_systems (name, host, directory, version, fields) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![first_part(&d.name), d.host, d.directory, d.version, blob(&d.fields)],
        )?;
        Ok(true)
    }

    /// Destroy a system: everything the service keeps about it.
    pub fn destroy(&self, name: &str) -> Result<(), Error> {
        let c = self.db.lock();
        for table in ["ar_systems", "accelerators", "ar_updates"] {
            let column = if table == "ar_systems" { "name" } else { "system" };
            c.execute(&format!("DELETE FROM {table} WHERE {column} = ?1"), params![name])?;
        }
        Ok(())
    }

    fn set(&self, name: &str, column: &str, value: &dyn rusqlite::ToSql) -> Result<(), Error> {
        self.db.lock().execute(&format!("UPDATE ar_systems SET {column} = ?2 WHERE name = ?1"), params![name, value])?;
        Ok(())
    }

    fn bump(&self, name: &str) -> Result<(), Error> {
        self.db.lock().execute("UPDATE ar_systems SET version = version + 1 WHERE name = ?1", params![name])?;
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
            "INSERT INTO ar_systems (name, host, directory, version, fields) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(name) DO UPDATE SET host = ?2, directory = ?3, version = ?4, fields = ?5",
            params![first_part(&d.name), d.host, d.directory, d.version, blob(&d.fields)],
        )?;
        Ok(())
    }

    pub fn set_next_submit(&self, name: &str, n: u32) -> Result<(), Error> {
        self.set(name, "next_submit", &n)
    }

    /// The next submit number, taken: it goes up by one.
    pub fn take_submit(&self, name: &str) -> Result<Option<u32>, Error> {
        let c = self.db.lock();
        let n: Option<u32> = c.query_row("SELECT next_submit FROM ar_systems WHERE name = ?1", params![name], |r| r.get(0)).optional()?;
        if let Some(n) = n {
            c.execute("UPDATE ar_systems SET next_submit = ?2 WHERE name = ?1", params![name, n.saturating_add(1).min(MAX_SUBMIT)])?;
        }
        Ok(n)
    }

    pub fn set_time(&self, name: &str, start: bool, t: u32) -> Result<(), Error> {
        self.set(name, if start { "start_time" } else { "stop_time" }, &t)
    }

    pub fn set_registered(&self, name: &str, registered: bool) -> Result<(), Error> {
        self.set(name, "registered", &registered)
    }

    pub fn default_user(&self, name: &str) -> Option<Vec<u8>> {
        self.db.lock().query_row("SELECT default_user FROM ar_systems WHERE name = ?1", params![name], |r| r.get(0)).ok().flatten()
    }

    pub fn set_default_user(&self, name: &str, data: &[u8]) -> Result<(), Error> {
        self.set(name, "default_user", &data)
    }

    /// AboutToStore: should the client never say that it stored the AR,
    /// the updater reads it five minutes from `now`.
    pub fn about_to_store(&self, name: &str, ar: u32, now: i64) -> Result<(), Error> {
        self.want(name, ar..=ar, now + LOST_UPDATE)
    }

    /// CompletedUpdate: the AR and its accelerators are stored.
    pub fn completed(&self, name: &str, ar: u32) -> Result<(), Error> {
        self.updated(name, ar)
    }

    /// SubmitFailed: nothing was stored.  If the number was the last one
    /// given out, it is given out again.
    pub fn submit_failed(&self, name: &str, ar: u32) -> Result<(), Error> {
        self.updated(name, ar)?;
        self.db.lock().execute("UPDATE ar_systems SET next_submit = ?2 WHERE name = ?1 AND next_submit = ?2 + 1", params![name, ar])?;
        Ok(())
    }

    fn want(&self, name: &str, ars: std::ops::RangeInclusive<u32>, ready: i64) -> Result<(), Error> {
        let mut c = self.db.lock();
        let t = c.transaction()?;
        for ar in ars {
            t.execute("INSERT INTO ar_updates (system, ar, ready) VALUES (?1, ?2, ?3) ON CONFLICT(system, ar) DO UPDATE SET ready = ?3", params![name, ar, ready])?;
        }
        t.commit()?;
        Ok(())
    }

    /// Put ARs on the update list, to be updated at once.
    pub fn queue(&self, name: &str, ars: std::ops::RangeInclusive<u32>) -> Result<(), Error> {
        self.want(name, ars, 0)
    }

    /// The update list, in order: the ARs to update and those about to be
    /// stored.
    pub fn update_list(&self, name: &str) -> Vec<u32> {
        self.ready_updates(name, i64::MAX, u32::MAX)
    }

    /// The first `most` ARs of the update list that are ready at `now`.
    pub fn ready_updates(&self, name: &str, now: i64, most: u32) -> Vec<u32> {
        let c = self.db.lock();
        let Ok(mut q) = c.prepare("SELECT ar FROM ar_updates WHERE system = ?1 AND ready <= ?2 ORDER BY ar LIMIT ?3") else { return Vec::new() };
        q.query_map(params![name, now, most], |r| r.get(0)).map(|rows| rows.flatten().collect()).unwrap_or_default()
    }

    pub fn updated(&self, name: &str, ar: u32) -> Result<(), Error> {
        self.db.lock().execute("DELETE FROM ar_updates WHERE system = ?1 AND ar = ?2", params![name, ar])?;
        Ok(())
    }

    /// The next AR of the round of updates, which goes over every AR again
    /// and again while its hours last: the one after the last it did.
    pub fn next_in_round(&self, s: &System) -> Option<u32> {
        let last: u32 = self.db.lock().query_row("SELECT last_updated FROM ar_systems WHERE name = ?1", params![s.name], |r| r.get(0)).unwrap_or(0);
        (s.last_ar() > 0).then_some(if last >= s.last_ar() { 1 } else { last + 1 })
    }

    pub fn set_last_updated(&self, name: &str, ar: u32) -> Result<(), Error> {
        self.set(name, "last_updated", &ar)
    }

    /// Whether a system's field list is being changed, when most calls
    /// about it are refused.
    pub fn changing(&self, name: &str) -> bool {
        self.changing.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains(&first_part(name).to_ascii_lowercase())
    }

    /// Change a system's field list for as long as the guard is held.
    pub fn change<'a>(&'a self, name: &str) -> Changing<'a> {
        let key = first_part(name).to_ascii_lowercase();
        self.changing.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(key.clone());
        Changing { store: self, key }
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

/// A system's field list being changed.
pub struct Changing<'a> {
    store: &'a Store,
    key: String,
}

impl Drop for Changing<'_> {
    fn drop(&mut self) {
        self.store.changing.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&self.key);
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

/// The update list as Examine Update List shows it: `4 - 24, 50`.
pub fn show_runs(ars: &[u32]) -> String {
    runs(ars).iter().map(|&(s, n)| if n == 1 { s.to_string() } else { format!("{s} - {}", s + n - 1) }).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
pub(crate) mod tests;
