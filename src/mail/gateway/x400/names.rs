//! Names across the gateway.  A user here is known in X.400 by this
//! domain's country and management domains, their organization, their
//! domain as its unit, and their name, as Services 11.2 gives them
//! (`MGWMessageConversionImplC`).  Someone in X.400 has a name here that a
//! workstation can type and show, which Services has none of: with `%`
//! between its parts, `Ann Lee:Acme%Sales:US%ATTMAIL%ACME`.

use super::p1::Domain;
use crate::chs::Name;
use crate::mail::internet::letters::to_unicode;
use crate::mail::rname::{Gateway, Person, RName};
use unicode_normalization::UnicodeNormalization;

/// Between the parts of a name.
const APART: char = '%';
/// Characters a printable string has none of, and what stands for them
/// (RFC 987).
const STANDS_FOR: [(char, &str); 5] = [('@', "(a)"), ('%', "(p)"), ('!', "(b)"), ('"', "(q)"), ('_', "(u)")];

/// Text as a printable string: accents are left out.
pub fn printable(s: &str) -> String {
    let mut out = String::new();
    for c in to_unicode(s).nfd() {
        match c {
            ' ' | '\'' | '(' | ')' | '+' | ',' | '-' | '.' | '/' | ':' | '=' | '?' => out.push(c),
            c if c.is_ascii_alphanumeric() => out.push(c),
            '\u{300}'..='\u{36F}' => {}
            c => out.push_str(STANDS_FOR.iter().find(|s| s.0 == c).map_or("?", |s| s.1)),
        }
    }
    out
}

fn from_printable(s: &str) -> String {
    STANDS_FOR.iter().fold(s.to_string(), |s, (c, stands)| s.replace(stands, &c.to_string()))
}

/// A user here, as X.400 knows them.
pub fn abroad(n: &Name, own: &Domain) -> Gateway {
    Gateway {
        country: own.country.clone(),
        administration: own.administration.clone(),
        private: own.private.clone(),
        organization: printable(&n.organization),
        units: vec![printable(&n.domain)],
        person: Person::Parts(Person::Free(printable(&n.object)).parts()),
        specific: Vec::new(),
    }
}

/// The user here a name in X.400 is, if it is in this domain.
pub fn here(g: &Gateway, own: &Domain) -> Option<Name> {
    let agrees = |theirs: &str, ours: &str| theirs.trim().is_empty() || theirs.trim().eq_ignore_ascii_case(ours.trim());
    if !agrees(&g.country, &own.country) || !agrees(&g.private, &own.private) || (g.private.is_empty() && !agrees(&g.administration, &own.administration)) {
        return None;
    }
    let mut g = g.clone();
    g.organization = from_printable(&g.organization);
    g.units = g.units.iter().map(|u| from_printable(u)).collect();
    g.person = match g.person {
        Person::Free(s) => Person::Free(from_printable(&s)),
        Person::Parts(p) => Person::Parts(p.map(|s| from_printable(&s))),
    };
    RName::Gateway(Box::new(g)).addressee()
}

/// One way to write each name: its person in parts, and a blank for no
/// administration domain.
fn plain(g: &Gateway) -> Gateway {
    let administration = if g.administration.trim().is_empty() { " ".into() } else { g.administration.clone() };
    Gateway { administration, person: Person::Parts(g.person.parts()), ..g.clone() }
}

/// How a name in X.400 is written here, unless a workstation couldn't take
/// it or it would be read as another.
pub fn write(g: &Gateway) -> Option<Name> {
    let g = plain(g);
    let join = |parts: &[&str]| parts.join("%");
    let units: Vec<&str> = std::iter::once(g.organization.as_str()).chain(g.units.iter().map(String::as_str)).collect();
    let Person::Parts([given, initials, surname, generation]) = &g.person else { return None };
    let mut object = match (given.is_empty(), initials.is_empty() && generation.is_empty() && !surname.contains(' ')) {
        (true, true) => surname.clone(),
        (false, true) => format!("{given} {surname}"),
        _ => join(&[given, initials, surname, generation]),
    };
    for (kind, value) in &g.specific {
        object.push_str(&format!("{APART}{kind}={value}"));
    }
    let n = Name { organization: join(&[&g.country, g.administration.trim(), &g.private]), domain: if units == [""] { APART.into() } else { join(&units) }, object };
    let typed = [&n.organization, &n.domain, &n.object].iter().all(|p| !p.contains([':', '*']));
    (typed && !n.too_long() && read(&n).as_ref() == Some(&g)).then_some(n)
}

/// Read a name written so.  Of an organization in two parts, the second is
/// the private domain.
pub fn read(n: &Name) -> Option<Gateway> {
    let (country, administration, private) = match n.organization.split(APART).collect::<Vec<_>>().as_slice() {
        [c, p] => (*c, "", *p),
        [c, a, p] => (*c, *a, *p),
        _ => return None,
    };
    let mut domain = n.domain.split(APART).map(str::to_string);
    let organization = domain.next().unwrap_or_default();
    let (specific, person): (Vec<&str>, Vec<&str>) = n.object.split(APART).partition(|p| p.contains('='));
    let person = match person.as_slice() {
        [] => Person::default(),
        [free] => Person::Free((*free).into()),
        [given, initials, surname, generation] => Person::Parts([given, initials, surname, generation].map(|p| (*p).into())),
        _ => return None,
    };
    Some(plain(&Gateway {
        country: country.into(),
        administration: administration.into(),
        private: private.into(),
        organization,
        units: domain.filter(|u| !u.is_empty()).collect(),
        person,
        specific: specific.into_iter().filter_map(|s| s.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect(),
    }))
}

/// A name for one that can't be written here, with the number the store
/// keeps the whole of it by.
pub fn short(g: &Gateway, number: i64) -> Name {
    let cut = |s: &str, n: usize| s.replace([':', '*', APART], "-").chars().take(n).collect::<String>();
    let [given, _, surname, _] = g.person.parts();
    let place = if g.private.is_empty() { &g.administration } else { &g.private };
    let end = format!("%%{number}");
    Name {
        organization: format!("{}{APART}{}", cut(&g.country, 3), cut(place.trim(), 16)),
        domain: format!("{}{end}", cut(&g.organization, crate::chs::MAX_DOMAIN.saturating_sub(end.len()))),
        object: cut(format!("{given} {surname}").trim(), crate::chs::MAX_OBJECT),
    }
}

/// The number in such a name.
pub fn number(n: &Name) -> Option<i64> {
    n.domain.rsplit_once("%%").filter(|_| n.organization.contains(APART))?.1.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own() -> Domain {
        Domain { country: "US".into(), administration: " ".into(), private: "XEROX".into() }
    }

    #[test]
    fn a_user_here_is_the_same_user_when_mail_comes_back() {
        for name in ["Ann Lee:Sales:Acme", "Ann B Lee:Sales:Acme", "Ann:Sales:Acme", "a_b%c:R_D:Acme"] {
            let n = Name::parse(name, &Name::default());
            let g = abroad(&n, &own());
            assert_eq!(here(&g, &own()), Some(n), "{g}");
        }
        let accent = Name::new("Ren\u{C2}e Lee", "Sales", "Acme");
        assert_eq!(abroad(&accent, &own()).person.parts()[0], "Rene");
        let elsewhere = Gateway { private: "OTHER".into(), ..abroad(&accent, &own()) };
        assert_eq!(here(&elsewhere, &own()), None);
    }

    #[test]
    fn a_name_in_x400_is_written_so_that_a_workstation_can_answer_it() {
        let mut g = Gateway { country: "US".into(), administration: "ATTMAIL".into(), private: "ACME".into(), organization: "Acme".into(), units: vec!["Sales".into()], person: Person::Parts(["Ann".into(), String::new(), "Lee".into(), String::new()]), specific: Vec::new() };
        let written = |g: &Gateway| write(g).map(|n| n.to_string());
        assert_eq!(written(&g).as_deref(), Some("Ann Lee:Acme%Sales:US%ATTMAIL%ACME"));
        g.administration = " ".into();
        g.person = Person::Parts(["Jan".into(), "P".into(), "van Dam".into(), "Jr".into()]);
        g.specific = vec![("RFC-822".into(), "jan".into())];
        assert_eq!(written(&g).as_deref(), Some("Jan%P%van Dam%Jr%RFC-822=jan:Acme%Sales:US%%ACME"));
        assert_eq!(read(&write(&g).unwrap()), Some(g.clone()));
        g.units.push("A unit with a long name".into());
        assert_eq!(written(&g), None);
        let n = short(&g, 12);
        assert_eq!((n.to_string().as_str(), number(&n)), ("Jan van Dam:Acme%%12:US%ACME", Some(12)));
    }

    #[test]
    fn a_name_that_would_be_read_as_another_is_not_written() {
        let g = |s: &str| Gateway { country: "US".into(), private: "A".into(), organization: "O".into(), person: Person::Free(s.into()), ..Gateway::default() };
        assert!(write(&g("Ann")).is_some());
        for odd in ["a%b", "a=b", "a:b"] {
            assert_eq!(write(&g(odd)), None, "{odd}");
        }
    }
}
