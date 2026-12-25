//! RNames, the names mail knows people by (PARC `MailTransport5.cr`, SDS 14
//! `RNameImpl`): a Clearinghouse name, or the name an X.400 gateway gives
//! someone in a foreign mail system.

use crate::chs::Name;
use crate::xns::courier::{Malformed, Reader};

const MAX_UNITS: u16 = 20;
const MAX_PAIRS: u16 = 10;
/// The longest organization or domain, and object, a gateway name becomes.
const MAX_PLACE: usize = 20;
const MAX_OBJECT: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RName {
    Xns(Name),
    Gateway(Box<Gateway>),
}

/// An X.400 originator/recipient name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gateway {
    pub country: String,
    pub administration: String,
    pub private: String,
    pub organization: String,
    pub units: Vec<String>,
    pub person: Person,
    /// What only the gateway understands: each a type and its value.
    pub specific: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Person {
    Free(String),
    /// As sent; the surname is the third.
    Parts([String; 4]),
}

impl Default for Person {
    fn default() -> Person {
        Person::Free(String::new())
    }
}

impl Person {
    /// Given name, initials, surname and generation; a free name's last
    /// word is the surname (`MGWUtilitiesImpl` entry 19).
    pub fn parts(&self) -> [String; 4] {
        match self {
            Person::Parts(p) => p.clone(),
            Person::Free(s) => {
                let (given, surname) = s.trim().rsplit_once(' ').unwrap_or(("", s.trim()));
                [given.trim().into(), String::new(), surname.into(), String::new()]
            }
        }
    }
}

impl RName {
    /// A heading's list of names, of any length; one that ends early counts
    /// as empty (SDS 14 `ReplaceWithNullPrimaryValue`).
    pub fn read_list(v: &[u8]) -> Vec<RName> {
        let mut r = Reader::new(v);
        let n = r.word().unwrap_or(0);
        (0..n).map(|_| RName::read(&mut r)).collect::<Result<_, _>>().unwrap_or_default()
    }

    pub fn read(r: &mut Reader) -> Result<RName, Malformed> {
        match r.word()? {
            0 => Ok(RName::Xns(Name::read(r)?)),
            1 => Ok(RName::Gateway(Box::new(Gateway::read(r)?))),
            _ => Err(Malformed),
        }
    }

    pub fn xns(self) -> Option<Name> {
        match self {
            RName::Xns(n) => Some(n),
            RName::Gateway(_) => None,
        }
    }

    /// The Clearinghouse name mail for this name goes to
    /// (`MakeXNSNameFromGatewayName`): a gateway name with one unit may be
    /// that of a user here, their organization, the unit as the domain and
    /// their free name, or given name and surname.
    pub fn addressee(self) -> Option<Name> {
        let g = match self {
            RName::Xns(n) => return Some(n),
            RName::Gateway(g) => g,
        };
        let [domain] = g.units.as_slice() else { return None };
        let fits = |s: &str| !s.is_empty() && s.chars().count() <= MAX_OBJECT;
        let object = match &g.person {
            Person::Free(s) => s.clone(),
            Person::Parts([given, _, surname, _]) => {
                let full = format!("{given} {surname}");
                if given.is_empty() || !fits(&full) { surname.clone() } else { full }
            }
        };
        (!g.organization.is_empty() && fits(&object)).then(|| Name { organization: g.organization.clone(), domain: domain.clone(), object })
    }

    /// The Clearinghouse name an old client is given (`ConvertToXName`).
    pub fn to_name(&self) -> Name {
        match self {
            RName::Xns(n) => n.clone(),
            RName::Gateway(g) => g.to_name(),
        }
    }
}

/// `AppendRName`.
impl std::fmt::Display for RName {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            RName::Xns(n) => n.fmt(f),
            RName::Gateway(g) => g.fmt(f),
        }
    }
}

impl Gateway {
    fn read(r: &mut Reader) -> Result<Gateway, Malformed> {
        let [country, administration, private, organization] = [r.string()?, r.string()?, r.string()?, r.string()?];
        let units = r.word()?;
        if units > MAX_UNITS {
            return Err(Malformed);
        }
        let units = (0..units).map(|_| r.string()).collect::<Result<_, _>>()?;
        let person = match r.word()? {
            0 => Person::Free(r.string()?),
            1 => Person::Parts([r.string()?, r.string()?, r.string()?, r.string()?]),
            _ => return Err(Malformed),
        };
        let pairs = r.word()?;
        if pairs > MAX_PAIRS {
            return Err(Malformed);
        }
        let specific = (0..pairs).map(|_| Ok((r.string()?, r.string()?))).collect::<Result<_, Malformed>>()?;
        Ok(Gateway { country, administration, private, organization, units, person, specific })
    }

    fn to_name(&self) -> Name {
        let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>();
        let person = match &self.person {
            Person::Free(s) | Person::Parts([_, _, s, _]) => s,
        };
        let place = if self.private.is_empty() { &self.administration } else { &self.private };
        let organization = format!("{}%{place}", self.country);
        let object = [Some(person), self.specific.first().map(|(_, v)| v)].into_iter().flatten().find(|s| !s.is_empty()).map_or_else(|| organization.clone(), |s| cut(s, MAX_OBJECT));
        let mut domain = cut(&self.organization, MAX_PLACE);
        if let (Some(unit), true) = (self.units.first(), domain.chars().count() < MAX_PLACE - 2) {
            domain = cut(&format!("{domain}%{unit}"), MAX_PLACE);
        }
        if domain.is_empty() {
            domain.clone_from(&organization);
        }
        Name { organization, domain, object }
    }
}

/// The separators owed before the next field that is not empty: fields are
/// a colon apart, the parts of one field a semicolon.
struct Fields {
    text: String,
    major: usize,
    minor: usize,
}

impl Fields {
    fn append(&mut self, s: &str) {
        for c in s.chars() {
            if matches!(c, ':' | ';' | '\'') {
                self.text.push('\'');
            }
            self.text.push(c);
        }
    }

    fn separate(&mut self, by: char, times: usize) {
        self.text.extend(std::iter::repeat_n(by, times));
    }

    fn major(&mut self, s: &str) {
        if s.is_empty() {
            self.major += 1;
            return;
        }
        self.separate(':', self.major);
        self.append(s);
        self.major = 1;
    }

    fn minor(&mut self, s: &str, last: bool) {
        if s.is_empty() {
            self.minor += 1;
            return;
        }
        if self.minor == 0 {
            self.separate(':', self.major);
            self.major = 0;
        }
        self.separate(';', self.minor);
        self.append(s);
        (self.major, self.minor) = if last { (1, 0) } else { (self.major, 1) };
    }
}

/// `AppendGatewayRName`: every field in order, the surname first in a
/// person's name, and a quote before a separator that is part of the name.
impl std::fmt::Display for Gateway {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let mut t = Fields { text: String::new(), major: 0, minor: 0 };
        for s in [&self.country, &self.administration, &self.private, &self.organization] {
            t.major(s);
        }
        if self.units.is_empty() {
            t.major += 1;
        }
        for (i, u) in self.units.iter().enumerate() {
            t.minor(u, i + 1 == self.units.len());
        }
        match &self.person {
            Person::Free(s) => t.major(s),
            Person::Parts([a, b, surname, d]) => {
                for (s, last) in [(surname, false), (a, false), (b, false), (d, true)] {
                    t.minor(s, last);
                }
            }
        }
        for (kind, value) in &self.specific {
            t.minor(kind, false);
            t.minor(value, true);
        }
        f.write_str(&t.text)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::xns::courier::Writer;

    pub fn write_gateway(w: &mut Writer) {
        w.word(1);
        for s in ["US", "ATT", "", "Acme"] {
            w.string(s);
        }
        w.word(1).string("R:D").word(1);
        for s in ["Ann", "", "Lee", ""] {
            w.string(s);
        }
        w.word(1).string("TTY").string("7");
    }

    #[test]
    fn a_gateway_name_is_shown_field_by_field_and_named_for_an_old_client() {
        let mut w = Writer::default();
        write_gateway(&mut w);
        let bytes = w.done();
        let mut r = Reader::new(&bytes);
        let n = RName::read(&mut r).unwrap();
        assert!(r.rest().is_empty());
        assert_eq!(n.to_string(), "US:ATT::Acme:R':D:Lee;Ann;;;TTY;7");
        assert_eq!(n.to_name(), Name::new("Lee", "Acme%R:D", "US%ATT"));
        assert_eq!(n.xns(), None);
    }

    #[test]
    fn a_gateway_name_with_one_unit_reaches_the_user_it_names_here() {
        let gateway = |units: &[&str], person| {
            RName::Gateway(Box::new(Gateway { organization: "Acme".into(), units: units.iter().map(ToString::to_string).collect(), person, ..Gateway::default() }))
        };
        let ann = || Person::Parts(["Ann".into(), "B".into(), "Lee".into(), String::new()]);
        assert_eq!(gateway(&["Sales"], ann()).addressee(), Some(Name::new("Ann Lee", "Sales", "Acme")));
        assert_eq!(gateway(&["Sales"], Person::Free("Ann".into())).addressee(), Some(Name::new("Ann", "Sales", "Acme")));
        assert_eq!(gateway(&["Sales"], Person::Free("A".repeat(41))).addressee(), None);
        assert_eq!(gateway(&["Sales"], Person::default()).addressee(), None);
        assert_eq!(gateway(&["Sales", "West"], ann()).addressee(), None);
    }

    #[test]
    fn a_gateway_name_with_too_many_units_is_malformed() {
        let mut w = Writer::default();
        w.word(1);
        for _ in 0..4 {
            w.string("");
        }
        w.word(21);
        assert!(RName::read(&mut Reader::new(&w.done())).is_err());
    }
}
